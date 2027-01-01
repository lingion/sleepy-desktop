use sleepy_app::host::jw_fetch_runtime::JwCaptureError;
use sleepy_app::jw_login::frames::FrameCaptureStatus;
use sleepy_app::jw_login::live_diagnostics::{LiveDiagnostics, DOM_SNAPSHOT_JS};
use sleepy_app::screens::import::diag_dump::DiagnosticSnapshot;

fn snapshot() -> DiagnosticSnapshot {
    let mut record = JwCaptureError::unknown("").result;
    record.html = "private-page-body".into();
    record.status = FrameCaptureStatus::Ok;
    DiagnosticSnapshot::from_result(record)
}

#[test]
fn live_dom_callback_fills_inventory_storage_links_and_network() {
    let mut live = LiveDiagnostics::default();
    let token = live.begin(snapshot(), 0);
    let value = serde_json::json!({"dom":{"items":[{"attrs":{"id":"current-control"},"text":"current-text"}]},"storage":{},"links":{"selects":[{"opts":[{"v":"term","t":"semester"}]}]},"network":{"live":[]}});
    let quoted = serde_json::to_string(&value.to_string()).unwrap();
    assert!(live.accept(token, &quoted));
    let ready = live.take_ready().unwrap();
    assert!(ready
        .dom_inventory_json
        .as_ref()
        .unwrap()
        .contains("current-control"));
    assert!(ready.links_json.as_ref().unwrap().contains("semester"));
    assert!(ready.storage_json.is_some());
    assert!(ready.network_live_json.is_some());
    assert!(!format!("{ready:?}").contains("private-page"));
}

#[test]
fn dom_script_uses_android_utf16_limits_and_reads_live_controls() {
    for expected in [
        "slice(0,200)",
        "slice(0,120)",
        "slice(0,60)",
        "el.attributes",
        "el.innerText || el.textContent || el.value",
        "querySelectorAll('option')",
        "getBoundingClientRect",
    ] {
        assert!(DOM_SNAPSHOT_JS.contains(expected), "{expected}");
    }
}

#[test]
fn old_generation_and_malformed_callbacks_cannot_replace_current_dom() {
    let mut live = LiveDiagnostics::default();
    let old = live.begin(snapshot(), 0);
    let current = live.begin(snapshot(), 10);
    assert!(!live.accept(old, "{}"));
    assert!(!live.accept(current, "not json"));
    live.tick(2010);
    assert!(!live.is_pending());
    assert!(live.take_ready().is_some());
    assert!(!live.accept(current, "{}"));
}
