use sleepy_app::host::jw_fetch_runtime::JwCaptureError;
use sleepy_app::host::jw_wisedu::WiseduCapture;
use sleepy_app::jw_login::frames::{FrameSnapshot, FrameSnapshotList};
use sleepy_app::jw_login::host_wiring::LoginHostResult;
use sleepy_app::jw_login::shell::{LoginShellCommand, LoginShellConfig};
use sleepy_app::screens::import::diag_dump::RequestRecord;
use sleepy_jw::catalog::School;

#[test]
fn diagnostic_debug_hides_cookies_accounts_raw_html_and_error_payloads() {
    const PRIVATE: &str = "private-cookie-account-page-body";
    let mut result = JwCaptureError::unknown(PRIVATE).result;
    result.html = PRIVATE.into();
    result.all_frames = vec![(PRIVATE.into(), PRIVATE.into())];
    result.selected_frame_path = Some(vec![PRIVATE.into()]);
    let snapshot = FrameSnapshot {
        frame_name: Some(PRIVATE.into()),
        frame_src: Some(PRIVATE.into()),
        depth: 0,
        parent_path: vec![PRIVATE.into()],
        outer_html: Some(PRIVATE.into()),
        blocked_domain: Some(PRIVATE.into()),
    };
    let list = FrameSnapshotList {
        url: PRIVATE.into(),
        declared_max_depth: 8,
        frames: vec![snapshot.clone()],
    };
    let config = LoginShellConfig {
        url: PRIVATE.into(),
        desktop_ua: false,
        recreate_key: 0,
        declared_type: Some(PRIVATE.into()),
    };
    let request = RequestRecord {
        method: Some(PRIVATE.into()),
        url: PRIVATE.into(),
        status: 200,
        mime: Some(PRIVATE.into()),
        request_headers: Some(PRIVATE.into()),
        response_headers: Some(PRIVATE.into()),
        is_redirect: false,
        is_main_frame: true,
    };
    let capture = WiseduCapture {
        data: PRIVATE.into(),
        school: School {
            name: PRIVATE.into(),
            ..School::default()
        },
        periods: Vec::new(),
        start_date: String::new(),
        snackbars: vec![PRIVATE.into()],
    };
    for debug in [
        format!("{result:?}"),
        format!("{snapshot:?}"),
        format!("{list:?}"),
        format!("{config:?}"),
        format!("{request:?}"),
        format!(
            "{:?}",
            LoginShellCommand::SetCookie {
                url: PRIVATE.into(),
                value: PRIVATE.into()
            }
        ),
        format!("{:?}", LoginShellCommand::EvaluateScript(PRIVATE.into())),
        format!("{:?}", LoginHostResult::FetchError(PRIVATE.into())),
        format!(
            "{:?}",
            LoginHostResult::NeedsStartDate {
                capture: Box::new(capture),
                current_url: PRIVATE.into()
            }
        ),
    ] {
        assert!(!debug.contains(PRIVATE));
    }
}
