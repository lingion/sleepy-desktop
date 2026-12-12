//! desktop-2 导入 receiver 接缝契约 (docs/DESIGN.md:141 导入入口)。
//! screens-5 receiver 未派: 本契约锁接缝协议本身 (载荷编解码 + 分发决策),
//! 消费端落位后 ImportSink 由 screens-5 实现, 协议不得静默漂移。

use std::cell::RefCell;

use sleepy_app::desktop::file_assoc::{AssocRoute, OpenDecision};
use sleepy_app::desktop::import_seam::{
    decode_import_payload, deliver_open, encode_import_payload, ImportSink, IMPORT_PAYLOAD_HEADER,
};

#[derive(Default)]
struct RecordingSink {
    received: RefCell<Vec<(AssocRoute, String)>>,
}

impl ImportSink for RecordingSink {
    fn deliver(&self, route: AssocRoute, content: &str) {
        self.received
            .borrow_mut()
            .push((route, content.to_string()));
    }
}

#[test]
fn payload_roundtrip_all_routes() {
    for route in [
        AssocRoute::NativeSchedule,
        AssocRoute::BackupMigration,
        AssocRoute::ScheduleText,
    ] {
        let bytes = encode_import_payload(route, "{\"courses\":[]}");
        assert_eq!(
            decode_import_payload(&bytes),
            Some((route, "{\"courses\":[]}".to_string()))
        );
    }
}

#[test]
fn payload_preserves_multiline_content_verbatim() {
    let content = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nEND:VCALENDAR\r\n";
    let bytes = encode_import_payload(AssocRoute::ScheduleText, content);
    assert_eq!(
        decode_import_payload(&bytes),
        Some((AssocRoute::ScheduleText, content.to_string()))
    );
}

#[test]
fn payload_rejects_wrong_header() {
    assert_eq!(decode_import_payload(b"not-a-payload\nsleepy\n{}"), None);
    assert_eq!(decode_import_payload(b""), None);
}

#[test]
fn payload_rejects_unknown_route_tag() {
    let bytes = format!("{IMPORT_PAYLOAD_HEADER}\nbogus\n{{}}").into_bytes();
    assert_eq!(decode_import_payload(&bytes), None);
}

#[test]
fn payload_rejects_invalid_utf8() {
    let mut bytes = encode_import_payload(AssocRoute::NativeSchedule, "{}");
    bytes.push(0xFF);
    assert_eq!(decode_import_payload(&bytes), None);
}

#[test]
fn deliver_open_routes_and_hands_content_to_sink() {
    let sink = RecordingSink::default();
    let decision = deliver_open("/x/a.sleepy", "{}", &sink);
    assert_eq!(
        decision,
        OpenDecision::ImportPreview(AssocRoute::NativeSchedule)
    );
    assert_eq!(
        sink.received.borrow().as_slice(),
        [(AssocRoute::NativeSchedule, "{}".to_string())]
    );
}

#[test]
fn deliver_open_blank_content_never_reaches_sink() {
    let sink = RecordingSink::default();
    let decision = deliver_open("/x/a.sleepy", " \n ", &sink);
    assert_eq!(decision, OpenDecision::MainWindowOnly);
    assert!(sink.received.borrow().is_empty());
}

#[test]
fn deliver_open_unknown_extension_never_reaches_sink() {
    let sink = RecordingSink::default();
    let decision = deliver_open("/x/a.exe", "MZ", &sink);
    assert_eq!(decision, OpenDecision::MainWindowOnly);
    assert!(sink.received.borrow().is_empty());
}
