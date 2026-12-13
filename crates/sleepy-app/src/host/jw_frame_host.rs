//! host-runtime 义务 11 (jw-3 宿主帧遍历): captureOnce/captureWithRetry
//! 的宿主侧编排 (基线 JwWebViewLoginScreen.kt:2946-2999 + 回调 :816-841)。
//!
//! frames.rs 已锁纯决策层 (unwrap/select/retry step), 本模块只做宿主态:
//! - request_capture = captureWithRetry(wv, 0, ...) 入口: retry 归零 +
//!   生成注入脚本 (真 evaluate 归平台面 CI, 这里返回脚本原文供通道发送)。
//! - on_frame_snapshot = ValueCallback 消费: unwrap_capture_response
//!   None → webview_no_response_result; Some → select_best_frame(8) →
//!   capture_with_retry_step。DELAY → 1500ms 宿主定时器 (tick 对位
//!   postDelayed), 到期重发同一脚本, retry_count+1。
//! - Done → route_capture_result: 基线 :821-830 hint 覆盖 (WRONG_PAGE+THU
//!   → jw_err_thu_course_page; WRONG_PAGE+UCAS+sep.ucas.ac.cn →
//!   jw_err_ucas_sep_portal), :831-840 OK/EMPTY_SEMESTER → Deliver(html)
//!   (非 THU deliverPageCapture 直通 :246-248), 其余 → Error(result, hint)。
//!
//! THU 学期采集 producer (JwThuSemesterCapture.capture + token/URL/学期
//! 守卫 :250-280) 归 jw 批 DECLARED_ONLY: 本模块 Deliver 只交付 r.html,
//! THU 分支接线时由 jw 批在 Deliver 消费点替换为学期载荷, 本层零改动。

use crate::jw_login::frames::{
    capture_script, capture_with_retry_step, select_best_frame, unwrap_capture_response,
    webview_no_response_result, FrameCaptureResult, FrameCaptureStatus, FrameParsers,
    RetryAction, CAPTURE_MAX_DEPTH, CAPTURE_RETRY_INTERVAL_MS,
};
use crate::render::strings::resolve_string_locale;

/// 抓取终局路由 (基线回调 when(r.status) 两臂)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FrameHostOutcome {
    /// OK/EMPTY_SEMESTER → deliverPageCapture(r.html)。
    Deliver { html: String },
    /// 其余状态 → onCaptureError(r, hint); hint 已按基线覆盖规则算好。
    Error {
        result: FrameCaptureResult,
        hint: String,
    },
    /// DELAY → 已挂 1500ms 定时器 (值 = 间隔毫秒, 供宿主日志/断言)。
    RetryScheduled(u64),
}

/// 基线 :816-841 回调路由, 纯函数可单测。
pub fn route_capture_result(
    result: FrameCaptureResult,
    declared_type: Option<&str>,
    current_url: &str,
    locale: &str,
) -> FrameHostOutcome {
    let hint = if result.status == FrameCaptureStatus::WrongPage && declared_type == Some("thu") {
        resolve_string_locale("jw_err_thu_course_page", locale)
    } else if result.status == FrameCaptureStatus::WrongPage
        && declared_type == Some("ucas")
        && current_url.contains("sep.ucas.ac.cn")
    {
        resolve_string_locale("jw_err_ucas_sep_portal", locale)
    } else {
        result.diagnostic_hint.clone()
    };
    match result.status {
        FrameCaptureStatus::Ok | FrameCaptureStatus::EmptySemester => {
            FrameHostOutcome::Deliver { html: result.html.clone() }
        }
        _ => FrameHostOutcome::Error { result, hint },
    }
}

/// captureWithRetry 宿主状态机。时钟闭包 = epoch 毫秒 (与 JwFetchRuntime
/// 同款假时钟测试面); locale 决定 hint 文案 zh/en。
pub struct JwFrameHost<F: Fn() -> i64 + Clone> {
    now: F,
    locale: String,
    declared_type: Option<String>,
    current_url: String,
    retry_count: usize,
    /// 本轮注入脚本原文 (重试重发同一份, 基线递归传参不变)。
    script: String,
    /// (到期毫秒) — postDelayed 一次性定时器。
    retry_due_ms: Option<i64>,
}

impl<F: Fn() -> i64 + Clone> JwFrameHost<F> {
    pub fn new(now: F, locale: &str) -> Self {
        Self {
            now,
            locale: locale.to_owned(),
            declared_type: None,
            current_url: String::new(),
            retry_count: 0,
            script: String::new(),
            retry_due_ms: None,
        }
    }

    /// onCapturePage T7 入口 (:816): retry 从 0 计, 返回待注入脚本。
    pub fn request_capture(&mut self, declared_type: Option<&str>, current_url: &str) -> String {
        self.declared_type = declared_type.map(str::to_owned);
        self.current_url = current_url.to_owned();
        self.retry_count = 0;
        self.retry_due_ms = None;
        self.script = capture_script(declared_type);
        self.script.clone()
    }

    pub fn retry_count(&self) -> usize {
        self.retry_count
    }

    /// ValueCallback<String> 消费 (:2951-2969)。raw=None 对位
    /// isNullOrEmpty; "null" 字面量同判。
    pub fn on_frame_snapshot(
        &mut self,
        raw: Option<&str>,
        parsers: &dyn FrameParsers,
    ) -> FrameHostOutcome {
        let result = match unwrap_capture_response(raw) {
            None => webview_no_response_result(),
            Some(list) => select_best_frame(
                &list,
                CAPTURE_MAX_DEPTH,
                self.declared_type.as_deref(),
                parsers,
            ),
        };
        match capture_with_retry_step(&result, self.retry_count) {
            RetryAction::Done(done) => route_capture_result(
                done,
                self.declared_type.as_deref(),
                &self.current_url,
                &self.locale,
            ),
            RetryAction::RetryAfterMs(ms) => {
                self.retry_due_ms = Some((self.now)() + ms as i64);
                FrameHostOutcome::RetryScheduled(ms)
            }
        }
    }

    /// 宿主每帧驱动: 到期 → retry_count+1 并重发脚本 (基线 :2981
    /// postDelayed { captureWithRetry(wv, retryCount + 1, ...) })。
    pub fn tick(&mut self) -> Option<String> {
        let due = self.retry_due_ms?;
        if (self.now)() < due {
            return None;
        }
        self.retry_due_ms = None;
        self.retry_count += 1;
        Some(self.script.clone())
    }
}

/// 重试间隔常量转发 (宿主定时器测试/CI 冒烟引用单点)。
pub const RETRY_INTERVAL_MS: u64 = CAPTURE_RETRY_INTERVAL_MS;