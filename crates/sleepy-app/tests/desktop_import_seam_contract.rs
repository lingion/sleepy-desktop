//! desktop-2 导入 receiver 接缝契约 (docs/DESIGN.md:141 导入入口)。
//! screens-5 receiver 未派: 本契约锁接缝协议本身 (载荷编解码 + 分发决策),
//! 消费端落位后 ImportSink 由 screens-5 实现, 协议不得静默漂移。

use std::cell::RefCell;

use sleepy_app::desktop::file_assoc::{AssocRoute, OpenDecision};
use sleepy_app::desktop::import_seam::{
    decode_import_payload, decode_import_payload_bytes, deliver_open, deliver_open_bytes,
    encode_import_payload, encode_import_payload_bytes, ImportByteSink, ImportSink,
    IMPORT_PAYLOAD_HEADER,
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

// ===== 修复轮 1 I4: 载荷协议二进制安全 (.sleepybackup = ZIP) =====

#[derive(Default)]
struct RecordingByteSink {
    received: RefCell<Vec<(AssocRoute, Vec<u8>)>>,
}

impl ImportByteSink for RecordingByteSink {
    fn deliver_bytes(&self, route: AssocRoute, content: &[u8]) {
        self.received.borrow_mut().push((route, content.to_vec()));
    }
}

/// 真实 ZIP local file header 起始字节 (PK\x03\x04) + 非 UTF-8 载荷体。
fn zip_head_bytes() -> Vec<u8> {
    let mut v = vec![0x50, 0x4B, 0x03, 0x04, 0x14, 0x00, 0x00, 0x00, 0x08, 0x00];
    v.extend([0xFF, 0xFE, 0x00, 0x80, 0xC0, 0xAF]); // 非法 UTF-8 序列
    v
}

#[test]
fn binary_payload_roundtrip_zip_magic_lossless() {
    let content = zip_head_bytes();
    let bytes = encode_import_payload_bytes(AssocRoute::BackupMigration, &content);
    let (route, decoded) = decode_import_payload_bytes(&bytes).expect("binary payload decode");
    assert_eq!(route, AssocRoute::BackupMigration);
    assert_eq!(decoded, content, "ZIP bytes must roundtrip lossless");
    assert_eq!(&decoded[..4], &[0x50, 0x4B, 0x03, 0x04]);
}

#[test]
fn binary_payload_rejects_wrong_header_and_unknown_tag() {
    let mut bytes = encode_import_payload_bytes(AssocRoute::BackupMigration, &zip_head_bytes());
    bytes[0] = b'X';
    assert_eq!(decode_import_payload_bytes(&bytes), None);
    let bogus = format!("{IMPORT_PAYLOAD_HEADER}\nbogus\nAAAA").into_bytes();
    assert_eq!(decode_import_payload_bytes(&bogus), None);
}

#[test]
fn binary_payload_rejects_corrupt_base64() {
    let bytes = format!("{IMPORT_PAYLOAD_HEADER}\nbackup\n!!!not-base64!!!").into_bytes();
    assert_eq!(decode_import_payload_bytes(&bytes), None);
}

#[test]
fn text_payload_stays_plaintext_and_cross_decodes() {
    // 文本路由保持 v1 明文 (内容含换行原样), 二进制解码器可读文本载荷。
    let text = "BEGIN:VCALENDAR\r\nEND:VCALENDAR\r\n";
    let bytes = encode_import_payload(AssocRoute::ScheduleText, text);
    assert!(String::from_utf8(bytes.clone())
        .unwrap()
        .contains("VCALENDAR"));
    let (route, decoded) = decode_import_payload_bytes(&bytes).expect("cross decode");
    assert_eq!(route, AssocRoute::ScheduleText);
    assert_eq!(decoded, text.as_bytes());
}

#[test]
fn deliver_open_bytes_routes_zip_to_byte_sink() {
    let sink = RecordingByteSink::default();
    let content = zip_head_bytes();
    let decision = deliver_open_bytes("/x/a.sleepybackup", &content, &sink);
    assert_eq!(
        decision,
        OpenDecision::ImportPreview(AssocRoute::BackupMigration)
    );
    assert_eq!(
        sink.received.borrow().as_slice(),
        [(AssocRoute::BackupMigration, content)]
    );
}

#[test]
fn deliver_open_bytes_empty_never_reaches_sink() {
    let sink = RecordingByteSink::default();
    assert_eq!(
        deliver_open_bytes("/x/a.sleepybackup", &[], &sink),
        OpenDecision::MainWindowOnly
    );
    assert!(sink.received.borrow().is_empty());
}

#[test]
fn deliver_open_bytes_text_route_hands_bytes_verbatim() {
    let sink = RecordingByteSink::default();
    let decision = deliver_open_bytes("/x/a.ics", b"BEGIN:VCALENDAR", &sink);
    assert_eq!(
        decision,
        OpenDecision::ImportPreview(AssocRoute::ScheduleText)
    );
    assert_eq!(
        sink.received.borrow().as_slice(),
        [(AssocRoute::ScheduleText, b"BEGIN:VCALENDAR".to_vec())]
    );
}
