use sleepy_app::screens::import::diag_dump::{DiagSession, RequestRecord};

#[test]
fn switching_school_clears_every_diagnostic_channel() {
    let mut session = DiagSession::new(|| 0, "initial".into());
    assert!(session.attach_owner("school-a-window-1"));
    session.record_request(RequestRecord {
        method: None,
        url: "https://a.example.invalid/".into(),
        status: 200,
        mime: None,
        request_headers: None,
        response_headers: None,
        is_redirect: false,
        is_main_frame: true,
    });
    session.record_console("INFO", "school-a-outcome", None);
    session.record_js_network("[{\"school\":\"a\"}]");
    session.record_download(
        "https://a.example.invalid/export",
        "ua",
        "",
        "",
        3,
        Some(vec![1, 2, 3]),
    );
    assert!(!session.attach_owner("school-a-window-1"));
    assert!(session.export_netlog().contains("a.example.invalid"));
    assert!(session.attach_owner("school-b-window-2"));
    assert!(!session.export_netlog().contains("a.example.invalid"));
    assert!(!session.export_console().contains("school-a"));
    assert_eq!(session.export_js_network(), "[]");
    assert!(session.export_download_bodies().is_empty());
    assert!(!session.export_downloads().contains("a.example.invalid"));
}

#[test]
fn production_resets_snapshots_before_pumping_a_new_login_owner() {
    let main = include_str!("../src/main.rs");
    let attach = main
        .find("self.diag_session.attach_owner(host.diagnostic_session_id())")
        .unwrap();
    let pump = attach + main[attach..].find("host.pump()").unwrap();
    assert!(main[attach..pump].contains("self.last_diagnostic_snapshot = None"));
    assert!(main[attach..pump].contains("self.pending_diag_zip = None"));
    let feedback = include_str!("../src/capture_feedback_app.rs");
    assert!(feedback.contains("self.note_capture_result(record, snapshot)"));
}
