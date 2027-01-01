use sleepy_app::host::jw_fetch_runtime::JwCaptureError;
use sleepy_app::jw_login::live_diagnostics::{parse_replay_ipc, replay_script, LiveDiagnostics};
use sleepy_app::jw_login::shell::LoginShellEvent;
use sleepy_app::screens::import::diag_dump::DiagnosticSnapshot;

fn snapshot() -> DiagnosticSnapshot {
    DiagnosticSnapshot::from_result(JwCaptureError::unknown("").result)
}

#[test]
fn replay_and_dom_complete_in_either_order_and_keep_the_replayed_records() {
    for replay_first in [false, true] {
        let mut live = LiveDiagnostics::default();
        let token = live.begin_export(snapshot(), 0);
        if replay_first {
            assert!(live.accept_replay(token, r#"{"live":[],"replay":[{"status":201}]}"#, "[]"));
        }
        assert!(live.accept(token, r#"{"dom":{},"network":{"live":[]}}"#));
        if !replay_first {
            assert!(live.accept_replay(token, r#"{"live":[],"replay":[{"status":201}]}"#, "[]"));
        }
        assert!(live
            .take_ready()
            .unwrap()
            .network_live_json
            .unwrap()
            .contains("201"));
    }
}

#[test]
fn cancellation_replacement_and_timeout_reject_old_replay_results() {
    let mut live = LiveDiagnostics::default();
    let old = live.begin_export(snapshot(), 0);
    let current = live.begin_export(snapshot(), 10);
    assert!(!live.accept_replay(old, "{}", "[]"));
    live.tick(48_010);
    assert!(!live.accept_replay(current, "{}", "[]"));
    let latest = live.begin_export(snapshot(), 50_000);
    live.cancel();
    assert!(!live.accept_replay(latest, "{}", "[]"));
    assert!(live.take_ready().is_none());
}

#[test]
fn replay_bridge_keeps_session_token_and_hides_payload_in_debug() {
    let raw = serde_json::json!({"sleepyDiagnostic":{"session":"session-a","token":7,"network":"{}","resources":"[]"}}).to_string();
    let replay = parse_replay_ipc(&raw).unwrap();
    assert_eq!(replay.session, "session-a");
    assert_eq!(replay.token, 7);
    let debug = format!(
        "{:?}",
        LoginShellEvent::DiagnosticSnapshot(7, "private-cookie-account-body".into())
    );
    assert!(!debug.contains("private"));
    let js = replay_script("session-a", 7);
    for part in [
        "AbortController",
        "30000",
        "16000",
        "__sleepyDiagnosticCancel",
        "tasks.reduce",
    ] {
        assert!(js.contains(part), "{part}");
    }
    assert!(!js.contains("__SESSION__"));
    let host = include_str!("../src/jw_login/host_wiring.rs");
    assert!(host.contains("replay.session == self.diagnostic_session_id"));
}
