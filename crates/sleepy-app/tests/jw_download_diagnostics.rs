use sleepy_app::jw_login::cookies::{NativeDownloadCapture, DOWNLOAD_WORKERS};
use sleepy_app::screens::import::diag_dump::DiagSession;

#[test]
fn download_body_is_bounded_and_failure_keeps_its_metadata_index() {
    assert_eq!(DOWNLOAD_WORKERS, 2);
    let mut session = DiagSession::new("download-session".into(), || 0);
    session.record_download(
        "https://example.invalid/failed",
        "ua",
        "attachment",
        "text/plain",
        -1,
        None,
    );
    session.record_download(
        "https://example.invalid/ok",
        "ua",
        "attachment",
        "text/plain",
        3_000_000,
        Some(vec![7; 3_000_000]),
    );
    let bodies = session.export_download_bodies();
    assert_eq!(bodies.len(), 1);
    assert_eq!(bodies[0].0, 1);
    assert_eq!(bodies[0].1.len(), 2 * 1024 * 1024);
    assert!(session.export_downloads().contains("/failed"));
}

#[test]
fn download_debug_never_discloses_url_body_or_error() {
    let capture = NativeDownloadCapture {
        url: "secret-account".into(),
        body: Err("secret-body".into()),
        user_agent: "secret-agent".into(),
        content_disposition: String::new(),
        mime: String::new(),
        content_length: -1,
    };
    let debug = format!("{capture:?}");
    assert!(!debug.contains("secret"));
}

#[test]
fn host_consumes_all_downloads_and_records_all_three_lifecycle_states() {
    let host = include_str!("../src/jw_login/host_wiring.rs");
    assert!(host.contains("while let Some(capture) = self.take_download_capture()"));
    for state in ["download started", "download succeeded", "download failed"] {
        assert!(host.contains(state));
    }
    let main = include_str!("../src/main.rs");
    assert!(main.contains("host.drain_download_diagnostics(&mut self.diag_session)"));
}
