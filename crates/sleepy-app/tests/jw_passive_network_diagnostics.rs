use sleepy_app::jw_login::diag_network::{parse_network_ipc, NetworkEvent, PassiveNetwork};
use sleepy_app::screens::import::diag_dump::{redact_json_secrets, DiagSession};

fn request(document: &str, sequence: u64, status: i32) -> NetworkEvent {
    NetworkEvent::Request {
        document: document.into(),
        sequence,
        record: serde_json::json!({"url":"https://example.invalid/private-account?token=private-token","method":"POST","status":status,"requestHeaders":{"Cookie":"private-cookie"}}),
    }
}

#[test]
fn request_log_ignores_old_document_duplicates_and_navigation_callbacks() {
    let mut network = PassiveNetwork::default();
    network.accept(NetworkEvent::Open {
        document: "old".into(),
    });
    network.accept(request("old", 1, 200));
    network.navigate();
    network.accept(request("old", 2, 201));
    network.accept(NetworkEvent::Open {
        document: "new".into(),
    });
    network.accept(request("old", 3, 202));
    network.accept(request("new", 1, 203));
    network.accept(request("new", 1, 204));
    let mut session = DiagSession::new("session".into(), || 0);
    network.drain_to(&mut session);
    let log = session.export_netlog();
    assert!(log.contains("200"));
    assert!(log.contains("203"));
    for rejected in [
        "201",
        "202",
        "204",
        "private-account",
        "private-token",
        "private-cookie",
    ] {
        assert!(!log.contains(rejected), "{rejected}");
    }
    assert!(!session.export_js_network().contains("private-cookie"));
}

#[test]
fn passive_bridge_and_malformed_body_redaction_are_safe() {
    assert!(parse_network_ipc(r#"{"sleepyNetwork":{"kind":"open","document":"doc"}}"#).is_some());
    assert!(parse_network_ipc("malformed").is_none());
    assert_eq!(redact_json_secrets("{broken-private-body"), "<redacted>");
    let shell = include_str!("../src/jw_login/shell.rs");
    assert!(shell.contains("generation.load(Ordering::SeqCst) != created_generation"));
    let main = include_str!("../src/main.rs");
    assert!(main.contains("host.drain_network_diagnostics(&mut self.diag_session)"));
}
