//! M-071 批次 jw-outcomes（断点 F 收口）— `LoginHost` 终态结果到界面动作/
//! 错误文案的纯函数映射。jw-login-retry 批次订正：`FetchError`/`ParseError`/
//! `EmptyCourses` 三类可重试结局不再退回选校页，而是由
//! [`retryable_error_message`] 只产出错误文案，供 `host_wiring::LoginHost::
//! take_retryable_error` 取走并把内部结果重置回 `Pending`——登录网页与会话
//! 原样保留，对位安卓 `JwImportActivity.kt` :291-295 `catch (e: Exception)`
//! 分支与 :1150-1163 空学期分支共同的行为：`errorMsg` 赋值、`stage` 不跳转、
//! 不关闭窗口，停在原地给用户重试。
//!
//! [`decide_jw_login_outcome_action`] 现在只处理 `Closed`（对位
//! `requestExit`/用户划走 Activity 的返回路径）——退回选校页，但安卓侧该
//! 路径没有产出任何 `errorMsg`，这里也不应凭空造一条提示，静默退回。
//! `Pending`/`Parsed`/三个可重试变体不是本函数要处理的结局（`Parsed` 走既有
//! 断点 E 落库尾段，可重试三态已在 `take_retryable_error` 消费并重置，不会
//! 以终态形式到达这里），均返回 `None`。
//!
//! `FetchError`/`ParseError` 的文案均已在上游（`host/jw_fetch_runtime.rs`、
//! `jw_login/parsers_wiring.rs`）按安卓资源键（`jw_fetch_timeout`/`jw_fetch_failed`
//! 等）解析为成品中文串，[`retryable_error_message`] 只在 `ParseError` 分支补上
//! 安卓 :1251 同款两段拼接（`jw_parse_failed` 套用 `e.message` +
//! `jw_parse_failed_hint`），`EmptyCourses` 分支取安卓 :1163 的
//! `jw_err_empty_semester` 兜底文案（不复刻 :1153-1161 的 T9 诊断分类/THU
//! 跳过计数两条更细文案，统一落最简兜底，不做比安卓多的行为，差异记在批次
//! 回复里），均不重新判定协议/抓取子状态（那是 `FrameCaptureStatus` 自己的
//! 职责，本文件不复刻）。

use crate::render::strings::resolve_string;

use super::host_wiring::LoginHostResult;

/// 结局 → 界面动作。调用方（`main.rs`）只做最薄的分派, 不在这里之外重新判定。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JwLoginOutcomeAction {
    /// 不弹提示, 静默退回选校页（对位用户关闭登录窗口, 安卓同路径无 errorMsg
    /// 产出）。
    ReturnToSchoolSelectSilently,
}

/// 可重试三态（`FetchError`/`ParseError`/`EmptyCourses`）→ 错误文案。
/// `Pending`/`Parsed`/`Closed` 均不是可重试结局, 返回 `None`
/// （`host_wiring::LoginHost::take_retryable_error` 据此判断是否要把
/// 内部结果重置回 `Pending`）。
pub fn retryable_error_message(result: &LoginHostResult) -> Option<String> {
    match result {
        LoginHostResult::FetchError(hint) => Some(hint.clone()),
        LoginHostResult::ParseError(err) => Some(format!(
            "{}{}",
            resolve_string("jw_parse_failed").replace("%1$s", &err.message),
            resolve_string("jw_parse_failed_hint"),
        )),
        LoginHostResult::EmptyCourses => Some(resolve_string("jw_err_empty_semester")),
        LoginHostResult::Pending
        | LoginHostResult::Parsed(_)
        | LoginHostResult::NeedsStartDate { .. }
        | LoginHostResult::Closed => None,
    }
}

/// 断点 F 收口主入口。现在只处理 `Closed`——可重试三态已经由
/// `take_retryable_error` 在终态到达本函数之前消费并重置回 `Pending`,
/// `Pending`/`Parsed` 同样不在本函数职责内, 均返回 `None`。
pub fn decide_jw_login_outcome_action(result: &LoginHostResult) -> Option<JwLoginOutcomeAction> {
    match result {
        LoginHostResult::Closed => Some(JwLoginOutcomeAction::ReturnToSchoolSelectSilently),
        LoginHostResult::Pending
        | LoginHostResult::Parsed(_)
        | LoginHostResult::NeedsStartDate { .. }
        | LoginHostResult::FetchError(_)
        | LoginHostResult::ParseError(_)
        | LoginHostResult::EmptyCourses => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jw_login::capture_bridge::CaptureBridgeError;

    #[test]
    fn pending_has_no_outcome_action() {
        assert_eq!(
            decide_jw_login_outcome_action(&LoginHostResult::Pending),
            None
        );
    }

    #[test]
    fn parsed_has_no_outcome_action() {
        // Parsed 归断点 E 既有落库尾段, 本函数不应对它产出任何动作。
        let capture = crate::jw_login::capture_bridge::ParsedCapture {
            courses: Vec::new(),
            attempts: Vec::new(),
            school: sleepy_jw::catalog::School::default(),
            start_date: String::new(),
            snackbars: Vec::new(),
            protocol_type: String::new(),
            raw_source: String::new(),
            captured_periods: Vec::new(),
            dated_origin: None,
        };
        assert_eq!(
            decide_jw_login_outcome_action(&LoginHostResult::Parsed(Box::new(capture))),
            None
        );
    }

    #[test]
    fn fetch_error_has_no_outcome_action_but_keeps_its_retryable_message() {
        // jw-login-retry 批次订正: 不再退回选校页, 本函数对三个可重试结局
        // 都应产出 None——错误文案改由 retryable_error_message 单独取走。
        let result = LoginHostResult::FetchError("课表读取超时，请重试".to_string());
        assert_eq!(decide_jw_login_outcome_action(&result), None);
        assert_eq!(
            retryable_error_message(&result),
            Some("课表读取超时，请重试".to_string())
        );
    }

    #[test]
    fn parse_error_wraps_message_with_jw_parse_failed_template_and_hint() {
        let err = CaptureBridgeError {
            message: "解析异常: boom".to_string(),
            attempts: Vec::new(),
        };
        let result = LoginHostResult::ParseError(err);
        assert_eq!(decide_jw_login_outcome_action(&result), None);
        let message = retryable_error_message(&result);
        let expected = format!(
            "{}{}",
            resolve_string("jw_parse_failed").replace("%1$s", "解析异常: boom"),
            resolve_string("jw_parse_failed_hint"),
        );
        assert_eq!(message, Some(expected));
    }

    #[test]
    fn empty_courses_has_no_outcome_action_but_keeps_its_fallback_message() {
        // 对位安卓 :1150-1163 空学期分支; 本批只取最简兜底文案
        // jw_err_empty_semester, 不复刻 T9 诊断分类/THU 跳过计数两条更细
        // 文案 (差异记在批次回复里, 不做比安卓多的行为)。
        let result = LoginHostResult::EmptyCourses;
        assert_eq!(decide_jw_login_outcome_action(&result), None);
        assert_eq!(
            retryable_error_message(&result),
            Some(resolve_string("jw_err_empty_semester"))
        );
    }

    #[test]
    fn closed_returns_to_school_select_silently_without_any_message() {
        assert_eq!(
            decide_jw_login_outcome_action(&LoginHostResult::Closed),
            Some(JwLoginOutcomeAction::ReturnToSchoolSelectSilently)
        );
        assert_eq!(retryable_error_message(&LoginHostResult::Closed), None);
    }
}
