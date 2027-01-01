//! M-071 批次 4 — 把登录壳抓取结果分流进协议判定与解析管线(断点 D)。
//!
//! 基线对位 (b356e2349 `JwImportActivity.kt:1118-1152` `onHtmlCaptured`):
//! 收到 `host::jw_wisedu::WiseduOutcome::Captured` 之后, 先用
//! `sch.type ?: jwViewModel.detectProtocol(html, url)` 判定协议
//! (:1121-1124), 再调 `jwViewModel.parseHtml` 解析 (:1152)。本文件只做
//! 这两步的桌面直译, 纯函数, 不碰任何 GUI/WebView/线程状态 —
//! `host_wiring.rs` 的 `LoginHost` 在拿到 `JwFetchSessionAction::Captured`
//! 时调用本文件, 把产物挂进"结果已取得并可查询"槽位 (断点 E 落库尾段
//! 未接线, 调用方到此为止)。
//!
//! 不做比安卓多的行为: 协议判定两路 (`school.ty` / `detect_protocol`)
//! 均未命中时, 安卓侧没有第三条兜底猜测路径, 本文件同样直接报错, 不猜。

use super::parsers_wiring::{parse_html_static, ParseStaticError};
use super::protocol_detect::detect_protocol;
use crate::host::jw_wisedu::WiseduCapture;
use sleepy_core::format::kotlin_is_blank;
use sleepy_jw::course::Course;
use sleepy_jw::registry::ParserAttempt;

/// 抓取 → 协议判定 → 解析三步全部成功后的产物。字段取舍对位安卓
/// `onHtmlCaptured` 之后交给 `parseHtml` 分支实际消费的子集(课程列表 +
/// 诊断 attempts) 以及宿主落库尾段需要的上下文(school/start_date/
/// snackbars 原样透传自 `WiseduCapture`, 均来自批次 D 之前已落地的
/// `handle_wisedu_result`, 本文件不重算)。
#[derive(Debug, Clone, PartialEq)]
pub struct ParsedCapture {
    pub courses: Vec<Course>,
    pub attempts: Vec<ParserAttempt>,
    pub school: sleepy_jw::catalog::School,
    pub start_date: String,
    pub snackbars: Vec<String>,
    pub protocol_type: String,
    /// 原始捕获页面(`WiseduCapture.data` 透传), 供断点 E 落地入口现算
    /// `JwSourceTableName`/`JwSourcePeriods`/`JwSourceCalendar` 预填用,
    /// 本结构体此前未携带, 是确认页三项留空的根因(M-072)。
    pub raw_source: String,
    /// 已认证抓取到的作息(`WiseduCapture.periods` 透传); 对位安卓
    /// `JwSourcePeriods.resolve` 的 `captured` 参数, 非空时优先于来源声明值。
    pub captured_periods: Vec<(i32, String, String)>,
    /// jw-shsmu-start-date 批: 仅上海交大医学院"按日期排课"且已通过
    /// `calendar::shsmu::bind` 绑定第一周日期的抓取才有值(该绑定后的
    /// JSON 经 `calendar::shsmu::resolve` 算出的开学日期, 已对齐到周一,
    /// `yyyy-MM-dd`), 普通(未按日期排课)抓取与其余协议一律 `None`——
    /// 本字段只供下一步(确认页周次平移)消费, 本批不读取。
    pub dated_origin: Option<String>,
}

/// 协议判定失败, 或判定出协议后解析失败, 统一用本错误上报 (调用方据此
/// 决定走安卓 `catch (e: Exception)` 同等级的失败收口 — 断点 F, 停留
/// 原地不关闭窗口, 不做比安卓多的行为)。
#[derive(Debug, Clone, PartialEq)]
pub struct CaptureBridgeError {
    pub message: String,
    pub attempts: Vec<ParserAttempt>,
}

impl std::fmt::Display for CaptureBridgeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for CaptureBridgeError {}

impl From<ParseStaticError> for CaptureBridgeError {
    fn from(err: ParseStaticError) -> Self {
        Self {
            message: err.message,
            attempts: err.attempts,
        }
    }
}

/// 基线协议判定段 (`JwImportActivity.kt:1119-1122`): `rawType =
/// sch.type`, `effectiveType = rawType?.takeIf { it.isNotBlank() } ?:
/// detectProtocol(html, url)`。`isNotBlank` 按 Kotlin 语义全字符
/// 空白判定 (`kotlin_is_blank`), 不是单纯判空串 — 纯空白
/// `school.ty`(如单个空格)安卓同样落 `detectProtocol` 兜底, 本函数
/// 对齐该判据, 不得仅查 `is_empty`。`current_url` 由调用方传入导航态的
/// 当前 URL (对位安卓同一帧内可读的 WebView 当前地址)。
pub fn resolve_protocol_type(capture: &WiseduCapture, current_url: &str) -> Option<String> {
    capture
        .school
        .ty
        .clone()
        .filter(|ty| !kotlin_is_blank(ty))
        .or_else(|| detect_protocol(&capture.data, Some(current_url)))
}

/// 断点 D 落地入口: 协议判定 + 静态解析一步到位。
pub fn bridge_capture(
    capture: &WiseduCapture,
    current_url: &str,
) -> Result<ParsedCapture, CaptureBridgeError> {
    let Some(ty) = resolve_protocol_type(capture, current_url) else {
        return Err(CaptureBridgeError {
            message: "协议判定失败: URL 与 HTML 特征均未命中已知教务系统".to_string(),
            attempts: Vec::new(),
        });
    };
    let (courses, attempts) = parse_html_static(&capture.data, &ty)?;
    // jw-shsmu-start-date 批: 只有 shsmu 且本次抓取已经走过
    // `calendar::shsmu::bind`(标记仍是 `sleepyShsmuCapture`, 但已带
    // `semesterStartDate`/`semesterStartBasis`)才算出 dated_origin;
    // 未按日期排课的普通 shsmu 抓取 `is_dated_capture` 为假, 直接 `None`,
    // 不借 `resolve` 的参考日兜底(那是解析器自己的职责, 见
    // `undergrad_clock.rs`, 本字段不复刻)。
    let dated_origin = (ty == "shsmu"
        && sleepy_jw::calendar::shsmu::is_dated_capture(&capture.data))
    .then(|| sleepy_jw::orgjson::strict_object(&capture.data))
    .flatten()
    .and_then(|root| sleepy_jw::calendar::shsmu::resolve(&root))
    .map(|d| d.to_string());
    Ok(ParsedCapture {
        courses,
        attempts,
        school: capture.school.clone(),
        start_date: capture.start_date.clone(),
        snackbars: capture.snackbars.clone(),
        protocol_type: ty,
        raw_source: capture.data.clone(),
        captured_periods: capture.periods.clone(),
        dated_origin,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use sleepy_jw::catalog::School;

    fn capture_with(ty: Option<&str>, data: &str) -> WiseduCapture {
        WiseduCapture {
            data: data.to_string(),
            school: School {
                ty: ty.map(str::to_string),
                ..School::default()
            },
            periods: Vec::new(),
            start_date: String::new(),
            snackbars: Vec::new(),
        }
    }

    #[test]
    fn school_type_wins_over_detection() {
        // qz HTML 特征都不给, 只要 school.ty 命中就不再走 detect_protocol。
        let capture = capture_with(Some("qz"), "<html></html>");
        let ty = resolve_protocol_type(&capture, "https://example.edu.cn/");
        assert_eq!(ty.as_deref(), Some("qz"));
    }

    #[test]
    fn empty_school_type_falls_back_to_url_detection() {
        let capture = capture_with(Some(""), "<html></html>");
        let ty = resolve_protocol_type(
            &capture,
            "https://jw.example.edu.cn/jsxsd/framework/xsMain.jsp",
        );
        assert_eq!(ty.as_deref(), Some("qz"));
    }

    #[test]
    fn whitespace_only_school_type_falls_back_like_blank() {
        // 基线 isNotBlank() 全字符空白判定, 单个空格同样落 detectProtocol,
        // 不是只查 school.ty 是否为空串(size==0)。
        let capture = capture_with(Some(" "), "<html></html>");
        let ty = resolve_protocol_type(
            &capture,
            "https://jw.example.edu.cn/jsxsd/framework/xsMain.jsp",
        );
        assert_eq!(ty.as_deref(), Some("qz"));
    }

    #[test]
    fn classic_eams_school_type_wins_over_chaoxing_html_feature() {
        // 本批点名场景: school.type 为 classic_eams 时即便 HTML 内容特征
        // 命中超星(chaoxing), 仍应直用 classic_eams, 不落内容判定。
        let html = "<html><body>Powered by ChaoXing 综合教务</body></html>";
        // 先验证：若不给 school.type, 内容判定本会命中 chaoxing —
        // 否则本用例无法证明"类型优先"真的覆盖了内容判定结果。
        assert_eq!(
            resolve_protocol_type(
                &capture_with(None, html),
                "https://eamis.nankai.edu.cn/eams/login"
            ),
            Some("chaoxing".to_string())
        );
        let capture = capture_with(Some("classic_eams"), html);
        let ty = resolve_protocol_type(&capture, "https://eamis.nankai.edu.cn/eams/login");
        assert_eq!(ty.as_deref(), Some("classic_eams"));
    }

    #[test]
    fn no_type_and_no_url_hit_is_none() {
        let capture = capture_with(None, "<html><body>没有任何已知特征</body></html>");
        let ty = resolve_protocol_type(&capture, "https://example.edu.cn/portal");
        assert_eq!(ty, None);
    }

    #[test]
    fn unresolved_protocol_is_reported_as_error_not_guessed() {
        let capture = capture_with(None, "<html><body>没有任何已知特征</body></html>");
        let result = bridge_capture(&capture, "https://example.edu.cn/portal");
        assert!(result.is_err());
        assert!(result.unwrap_err().attempts.is_empty());
    }

    #[test]
    fn resolved_protocol_with_unregistered_type_surfaces_parser_error() {
        // qz 命中但 html 缺 #kbtable / 没有可解析表格 → parse_html_static
        // 自身会报错; 这里只验证 bridge_capture 把 ParseStaticError 原样
        // 转成 CaptureBridgeError, 不吞错误也不在本文件猜测兜底协议。
        let capture = capture_with(Some("qz"), "<html><body>no table here</body></html>");
        let result = bridge_capture(&capture, "https://jw.example.edu.cn/jsxsd/");
        assert!(result.is_err());
    }
}
