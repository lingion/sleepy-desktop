use super::*;
use crate::screens::import::diag_dump::DiagnosticSnapshot;

#[test]
fn new_capture_cancels_pending_diagnostics_and_rejects_old_callbacks() {
    let mut host = LoginHost::new_without_window(School::default(), || 0);
    let snapshot = DiagnosticSnapshot::from_result(
        crate::host::jw_fetch_runtime::JwCaptureError::unknown("").result,
    );
    let token = host.live_diagnostics.begin_export(snapshot, 0);
    assert!(host.diagnostic_pending());
    host.request_capture("replacement", "en").unwrap();
    assert!(!host.diagnostic_pending());
    assert!(!host.live_diagnostics.accept(token, "{}"));
    assert!(!host.live_diagnostics.accept_replay(token, "{}", "[]"));
    assert!(host.take_diagnostic_snapshot().is_none());
}

#[test]
fn new_capture_discards_completed_snapshot_before_its_next_result() {
    let mut host = LoginHost::new_without_window(School::default(), || 0);
    let snapshot = DiagnosticSnapshot::from_result(
        crate::host::jw_fetch_runtime::JwCaptureError::unknown("").result,
    );
    let token = host.live_diagnostics.begin(snapshot, 0);
    assert!(host.live_diagnostics.accept(token, "{}"));
    host.request_capture("replacement", "en").unwrap();
    assert!(!host.live_diagnostics.has_snapshot());
}

#[test]
fn download_completion_and_close_stop_the_pending_frame_pump() {
    let mut host = LoginHost::new_without_window(School::default(), || 0);
    assert!(!host.needs_pump());
    host.pending_downloads = 1;
    assert!(host.needs_pump());
    host.native_download_capture
        .push_back(super::super::cookies::NativeDownloadCapture {
            url: "https://example.invalid/export".into(),
            body: Ok(vec![1]),
            user_agent: String::new(),
            content_disposition: String::new(),
            mime: String::new(),
            content_length: 1,
        });
    assert!(host.take_download_capture().is_some());
    assert!(!host.needs_pump());
    host.pending_downloads = 1;
    host.close();
    assert!(!host.needs_pump());
}
