//! JwImportExitStateTest.kt(4)+ JwImportErrorMessagesTest.kt(3)+
//! JwImportActivityDiagnosticsTest.kt(5 可移植, 用例 6 Kotlin UI 源码顺序不可搬)+
//! JwImportBackNavigationTest.kt(5 Robolectric 用例折算为返回决策函数)逐条移植。

use std::collections::HashSet;

use sleepy_jw::catalog::School;
use sleepy_jw::draft::{
    activity_back_action, diag_message, frame_capture_error_message, login_back_action,
    reduce_exit_draft_state, ActivityBackAction, DiagCategory, DiagResult, ExitDraftChoice,
    ExitDraftEvent, ExitDraftOutcome, ExitDraftState, FrameCaptureStatus, ImportStage,
    LoginBackAction,
};

// ---- JwImportExitStateTest ----

#[test]
fn request_exit_finishes_directly_when_no_import_is_active() {
    let result = reduce_exit_draft_state(ExitDraftState::default(), ExitDraftEvent::RequestExit);
    assert_eq!(result.outcome, ExitDraftOutcome::FinishDirectly);
    assert!(!result.state.confirmation_visible);
}

#[test]
fn request_exit_opens_confirmation_while_import_is_active() {
    let result = reduce_exit_draft_state(
        ExitDraftState {
            active_import: true,
            confirmation_visible: false,
        },
        ExitDraftEvent::RequestExit,
    );
    assert_eq!(result.outcome, ExitDraftOutcome::None);
    assert!(result.state.confirmation_visible);
}

#[test]
fn continue_closes_confirmation_without_completing_exit() {
    let result = reduce_exit_draft_state(
        ExitDraftState {
            active_import: true,
            confirmation_visible: true,
        },
        ExitDraftEvent::Choose(ExitDraftChoice::Continue),
    );
    assert_eq!(result.outcome, ExitDraftOutcome::None);
    assert!(!result.state.confirmation_visible);
    assert!(result.state.active_import);
}

#[test]
fn keep_draft_and_delete_draft_are_distinct_terminal_choices() {
    let visible = ExitDraftState {
        active_import: true,
        confirmation_visible: true,
    };
    let keep = reduce_exit_draft_state(visible, ExitDraftEvent::Choose(ExitDraftChoice::KeepDraft));
    let delete = reduce_exit_draft_state(
        visible,
        ExitDraftEvent::Choose(ExitDraftChoice::DeleteDraft),
    );
    assert_eq!(keep.outcome, ExitDraftOutcome::KeepDraft);
    assert_eq!(delete.outcome, ExitDraftOutcome::DeleteDraft);
    assert!(!keep.state.confirmation_visible);
    assert!(!delete.state.confirmation_visible);
}

// ---- JwImportErrorMessagesTest ----

#[test]
fn six_error_categories_map_to_distinct_non_blank_messages() {
    let mut seen = HashSet::new();
    for s in [
        FrameCaptureStatus::CrossDomainIframeBlocked,
        FrameCaptureStatus::ContainerEmptyAfterDelay,
        FrameCaptureStatus::IframeNavPending,
        FrameCaptureStatus::WrongPage,
        FrameCaptureStatus::SessionExpired,
        FrameCaptureStatus::Unknown,
    ] {
        let msg = frame_capture_error_message(s, "diag-hint")
            .unwrap_or_else(|| panic!("{s:?} 必须有文案"));
        assert!(!msg.trim().is_empty(), "文案非空: {s:?}");
        assert!(seen.insert(msg), "文案互异: {s:?}");
    }
}

#[test]
fn ok_and_empty_semester_do_not_route_to_error_messages() {
    assert_eq!(
        frame_capture_error_message(FrameCaptureStatus::Ok, "h"),
        None
    );
    assert_eq!(
        frame_capture_error_message(FrameCaptureStatus::EmptySemester, "h"),
        None
    );
}

#[test]
fn cross_domain_message_embeds_diagnostic_hint_and_actionable_advice() {
    let msg = frame_capture_error_message(
        FrameCaptureStatus::CrossDomainIframeBlocked,
        "main@jw-vpn.campus.edu.cn",
    )
    .unwrap();
    assert!(msg.contains("main@jw-vpn.campus.edu.cn"));
    assert!(
        msg.contains("VPN") || msg.contains("校园网"),
        "必须指导用户动作"
    );
}

// ---- JwImportActivityDiagnosticsTest(mapForTest 静态兜底) ----

fn linyi() -> School {
    School::new(
        "L",
        "临沂大学",
        "http://jwgl.lyu.edu.cn/jwglxt",
        Some("zf_new"),
    )
}
fn pku() -> School {
    School::new("B", "北京大学", "https://elective.pku.edu.cn", Some("pku"))
}
fn sdust() -> School {
    School::new("S", "山东科技", "http://jwgl.sdust.edu.cn", Some("qz"))
}
fn diag(cat: DiagCategory) -> DiagResult {
    DiagResult {
        category: cat,
        matched_features: vec!["test".into()],
    }
}

#[test]
fn linyi_session_expired_message_includes_campus_vpn_hint() {
    let msg = diag_message(&diag(DiagCategory::SessionExpired), &linyi());
    assert!(
        msg.contains("校园网") || msg.contains("VPN"),
        "临沂大学错误应含 VPN 提示"
    );
    assert!(msg.contains("会话") || msg.contains("登录"), "应含会话语义");
}

#[test]
fn qz_session_expired_message_includes_qz_vpn_hint() {
    let msg = diag_message(&diag(DiagCategory::SessionExpired), &sdust());
    assert!(
        msg.contains("强智") || msg.contains("重新登录"),
        "强智错误应含强智专属提示"
    );
}

#[test]
fn non_linyi_non_qz_school_gets_generic_message_no_vpn_hint() {
    let msg = diag_message(&diag(DiagCategory::NoTableContainer), &pku());
    assert!(!msg.contains("临沂"), "北大不应触发临沂 VPN 提示");
    assert!(!msg.contains("强智"), "北大不应触发强智提示");
}

#[test]
fn unknown_empty_message_includes_diagnostic_features() {
    let d = DiagResult {
        category: DiagCategory::UnknownEmpty,
        matched_features: vec!["kbtable".into(), "img_in_table".into(), "vpn".into()],
    };
    let msg = diag_message(&d, &linyi());
    assert!(
        msg.contains("kbtable") || msg.contains("img_in_table"),
        "UNKNOWN_EMPTY 应回显诊断特征"
    );
    // 独立锁定回显形态: 前 5 特征以 / 连接, 且带（features）后缀。
    assert!(msg.contains("kbtable/img_in_table/vpn"));
    assert!(msg.contains("（kbtable/img_in_table/vpn）"));
}

#[test]
fn six_categories_produce_distinct_messages() {
    let mut seen = HashSet::new();
    for cat in [
        DiagCategory::SessionExpired,
        DiagCategory::NoTableContainer,
        DiagCategory::HeaderNoNode,
        DiagCategory::ImageOrEmptyCells,
        DiagCategory::EmptySemester,
        DiagCategory::WrongProtocol,
    ] {
        let msg = diag_message(&diag(cat), &linyi());
        assert!(!msg.trim().is_empty(), "{cat:?} 文案非空");
        assert!(seen.insert(msg), "{cat:?} 文案互异");
    }
}

// ---- JwImportBackNavigationTest 折算(5 Compose 用例 → 决策函数) ----

#[test]
fn toolbar_and_system_back_without_web_history_return_to_filtered_school_list() {
    // 用例 1/2: 工具栏返回(两风格同一决策)。
    for _style in ["classic", "liquid_glass"] {
        assert_eq!(
            activity_back_action(ImportStage::WebViewLogin, false, Some((false, false, true))),
            ActivityBackAction::ReturnToFilteredSchoolList
        );
    }
    // 用例 3/4: 系统返回无 web 历史(两风格)。
    for _style in ["classic", "liquid_glass"] {
        assert_eq!(
            login_back_action(false, false, true),
            LoginBackAction::CancelCaptureAndExitToSchoolList
        );
    }
}

#[test]
fn second_system_back_after_webview_returns_exits_the_school_picker() {
    // 用例 5: 登录页返回后, 学校列表上的第二次返回 → finish。
    assert_eq!(
        activity_back_action(ImportStage::SelectSchool, false, None),
        ActivityBackAction::Finish
    );
}

#[test]
fn login_back_with_history_goes_back_and_url_editor_close_does_not_navigate() {
    assert_eq!(
        login_back_action(false, true, true),
        LoginBackAction::CancelCaptureAndGoBack
    );
    assert_eq!(
        login_back_action(true, true, true),
        LoginBackAction::CloseUrlEditor
    );
    assert_eq!(
        login_back_action(true, false, false),
        LoginBackAction::CloseUrlEditor
    );
    assert_eq!(
        login_back_action(false, true, false),
        LoginBackAction::CancelCaptureAndExitToSchoolList
    );
}

#[test]
fn active_import_on_school_picker_requests_exit_confirmation() {
    assert_eq!(
        activity_back_action(ImportStage::SelectSchool, true, None),
        ActivityBackAction::RequestExitConfirmation
    );
}
