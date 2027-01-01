//! 清华公共日历与交付前的实时页面身份校验。正文只驻留内存，不实现 Debug。

use std::io::Read;
use std::time::Duration;

use super::frames::{FrameCaptureResult, FrameCaptureStatus};

pub const CALENDAR_BODY_CAP: usize = 2 * 1024 * 1024;
pub const CALENDAR_TASK_TIMEOUT_MS: i64 = 45_000;
pub const VERIFICATION_TIMEOUT_MS: i64 = 5_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThuCaptureError {
    MissingSemester,
    CalendarFailed,
    InvalidCalendar,
    ResponseTooLarge,
    PageChanged,
    Timeout,
}

impl ThuCaptureError {
    pub fn resource_key(self) -> &'static str {
        match self {
            Self::MissingSemester => "jw_nav_hint_thu",
            Self::CalendarFailed | Self::InvalidCalendar | Self::ResponseTooLarge => {
                "jw_thu_calendar_failed"
            }
            Self::PageChanged => "jw_thu_capture_changed",
            Self::Timeout => "jw_thu_capture_timeout",
        }
    }
}

/// 地址来自 WebView::url 的即时读取；两个代次分别标识窗口和抓取。
#[derive(Clone, PartialEq, Eq)]
pub struct ThuPageIdentity {
    pub window_generation: u32,
    pub capture_generation: u32,
    pub url: String,
}

pub struct ThuCaptureGuard {
    identity: ThuPageIdentity,
    html: String,
    selected_path: Option<Vec<String>>,
}

impl ThuCaptureGuard {
    pub fn new(
        identity: ThuPageIdentity,
        html: String,
        selected_path: Option<Vec<String>>,
    ) -> Self {
        Self {
            identity,
            html,
            selected_path,
        }
    }

    pub fn matches_page(&self, current: &ThuPageIdentity) -> bool {
        !current.url.is_empty() && self.identity == *current
    }

    pub fn verify(
        &self,
        current: &ThuPageIdentity,
        sampled_url: &str,
        result: &FrameCaptureResult,
    ) -> bool {
        self.matches_page(current)
            && sampled_url == current.url
            && matches!(
                result.status,
                FrameCaptureStatus::Ok | FrameCaptureStatus::EmptySemester
            )
            && self
                .selected_path
                .as_ref()
                .is_none_or(|path| result.selected_frame_path.as_ref() == Some(path))
            && sleepy_jw::calendar::thu::same_semester(&self.html, &result.html)
    }
}

/// 可注入加载器的生产接缝；无唯一学期时不发出任何请求。
pub fn capture_with(
    html: &str,
    load: impl FnOnce(&str) -> Result<String, ThuCaptureError>,
) -> Result<String, ThuCaptureError> {
    let target =
        sleepy_jw::calendar::thu::calendar_url(html).ok_or(ThuCaptureError::MissingSemester)?;
    let calendar = load(&target)?;
    if calendar.len() > CALENDAR_BODY_CAP {
        return Err(ThuCaptureError::ResponseTooLarge);
    }
    sleepy_jw::calendar::thu::wrap(html, &calendar).map_err(|_| ThuCaptureError::InvalidCalendar)
}

pub(super) fn capture(html: &str) -> Result<String, ThuCaptureError> {
    capture_with(html, load_public_calendar)
}

fn load_public_calendar(url: &str) -> Result<String, ThuCaptureError> {
    // 单独的无 Cookie 客户端，不复用教务传输层，不附学校 Referer，不跟随重定向。
    let builder = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .referer(false)
        .connect_timeout(Duration::from_secs(15))
        .read_timeout(Duration::from_secs(15));
    let client = reqwest::blocking::ClientBuilder::from(builder)
        .timeout(None)
        .build()
        .map_err(|_| ThuCaptureError::CalendarFailed)?;
    let response = client
        .get(url)
        .header(reqwest::header::ACCEPT, "application/json")
        .send()
        .map_err(|_| ThuCaptureError::CalendarFailed)?;
    if response.status() != reqwest::StatusCode::OK {
        return Err(ThuCaptureError::CalendarFailed);
    }
    let mut body = Vec::new();
    response
        .take((CALENDAR_BODY_CAP + 1) as u64)
        .read_to_end(&mut body)
        .map_err(|_| ThuCaptureError::CalendarFailed)?;
    if body.len() > CALENDAR_BODY_CAP {
        return Err(ThuCaptureError::ResponseTooLarge);
    }
    Ok(String::from_utf8_lossy(&body).into_owned())
}
