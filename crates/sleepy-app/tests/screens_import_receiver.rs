//! screens-5 文件接收契约: ImportReceiverActivity.kt:17-96 + Manifest intent-filter
//! (AndroidManifest.xml:106-121) + ImportSheet.kt:221-236 一次性消费 +
//! 桌面单实例通道消费端长度帧 (desktop-2 移交: import_seam 消费面扩容)。

use sleepy_app::desktop::file_assoc::AssocRoute;
use sleepy_app::desktop::import_seam::{
    decode_import_payload_bytes, encode_import_payload_bytes, unframe_payload,
    IMPORT_PAYLOAD_HEADER,
};
use sleepy_app::screens::import::receiver::{
    mime_registered, ImportReceiver, PendingPayload, ReceiverOutcome, EXTRA_FROM_IMPORT_RECEIVER,
    EXTRA_IMPORT_TEXT, FORBIDDEN_MIME_PREFIXES, MAX_CHANNEL_PAYLOAD_BYTES, REGISTERED_MIMES,
};

#[test]
fn registered_mime_face_is_byte_exact_to_manifest_106_121() {
    assert_eq!(
        REGISTERED_MIMES,
        [
            "application/json",
            "text/plain",
            "text/html",
            "application/xhtml+xml",
            "text/calendar",
            "text/x-vcalendar",
            "text/csv",
            "text/comma-separated-values",
            "text/xml",
            "application/xml",
        ]
    );
    for mime in REGISTERED_MIMES {
        assert!(mime_registered(mime), "manifest 注册面必须全部命中: {mime}");
    }
    assert!(!mime_registered("image/png"));
}

#[test]
fn forbidden_binary_mime_prefixes_lock_no_binary_registration() {
    assert_eq!(
        FORBIDDEN_MIME_PREFIXES,
        [
            "application/octet-stream",
            "application/pdf",
            "application/zip",
            "image/",
            "video/",
            "audio/",
        ]
    );
    for mime in REGISTERED_MIMES {
        for prefix in FORBIDDEN_MIME_PREFIXES {
            assert!(
                !mime.starts_with(prefix),
                "{mime} 不得落在二进制前缀 {prefix}"
            );
        }
    }
}

#[test]
fn text_delivery_sets_pending_and_consume_is_one_shot() {
    let rx = ImportReceiver::new();
    assert_eq!(
        rx.receive_text("D:/课表.json", "#sleepy-v1\nC课|1|1-2|1-16|||||||\n"),
        ReceiverOutcome::Delivered(AssocRoute::ScheduleText)
    );
    let pending = rx.consume_pending().unwrap();
    match pending {
        PendingPayload::Text { route, text } => {
            assert_eq!(route, AssocRoute::ScheduleText);
            assert_eq!(text, "#sleepy-v1\nC课|1|1-2|1-16|||||||\n");
        }
        _ => panic!("文本路由必须进 Text 载荷"),
    }
    assert!(
        rx.consume_pending().is_none(),
        "companion.pendingImportText 一次性消费"
    );
}

#[test]
fn blank_content_and_missing_path_silently_return_to_main_window() {
    let rx = ImportReceiver::new();
    // ImportReceiverActivity.kt:58-61 isNullOrBlank → finishWithError("empty") 静默回主窗。
    assert_eq!(
        rx.receive_text("a.json", "   \n\t"),
        ReceiverOutcome::SilentMainWindow
    );
    assert!(rx.consume_pending().is_none());
    // :31-35 uri == null → finishWithError("no_uri")。
    assert_eq!(
        rx.receive_text("", "#sleepy-v1\n"),
        ReceiverOutcome::SilentMainWindow
    );
    // 未知扩展名 (:52-53 file_assoc 决策) 同样静默。
    assert_eq!(
        rx.receive_text("a.exe", "payload"),
        ReceiverOutcome::SilentMainWindow
    );
    assert!(rx.consume_pending().is_none());
}

#[test]
fn backup_bytes_are_preserved_exactly_through_byte_sink() {
    let rx = ImportReceiver::new();
    let zip_like = b"PK\x03\x04\x00binary\xff\xfe".to_vec();
    assert_eq!(
        rx.receive_bytes("迁移包.sleepybackup", &zip_like),
        ReceiverOutcome::Delivered(AssocRoute::BackupMigration)
    );
    match rx.consume_pending().unwrap() {
        PendingPayload::BackupBytes(bytes) => assert_eq!(bytes, zip_like),
        _ => panic!("backup 路由必须保留原始字节"),
    }
    // 空字节 → 静默回主窗 (:58-61 空白判据对二进制 = 空)。
    assert_eq!(
        rx.receive_bytes("x.sleepybackup", &[]),
        ReceiverOutcome::SilentMainWindow
    );
}

#[test]
fn invalid_utf8_text_route_decodes_with_replacement_and_still_delivers() {
    // 基线 ImportReceiverActivity.kt:41-57 readText() UTF-8 REPLACE 解码,
    // 坏字节变 U+FFFD 不抛异常, :58-64 非空白即投递 (解析失败走 import_failed 弹窗)。
    let rx = ImportReceiver::new();
    assert_eq!(
        rx.receive_bytes("x.json", &[0xff, 0xfe]),
        ReceiverOutcome::Delivered(AssocRoute::ScheduleText)
    );
    match rx.consume_pending().unwrap() {
        PendingPayload::Text { route, text } => {
            assert_eq!(route, AssocRoute::ScheduleText);
            assert_eq!(text, "\u{fffd}\u{fffd}");
        }
        _ => panic!(),
    }
}

#[test]
fn byte_sink_deliver_and_slot_stay_consistent() {
    use sleepy_app::desktop::import_seam::{deliver_open_bytes, ImportByteSink};
    let rx = ImportReceiver::new();
    // ImportByteSink::deliver_bytes 文本路由 lossy 后写槽: Delivered 与槽一致。
    let decision = deliver_open_bytes("x.json", &[0xff], &rx as &dyn ImportByteSink);
    assert_eq!(
        decision,
        sleepy_app::desktop::file_assoc::OpenDecision::ImportPreview(AssocRoute::ScheduleText)
    );
    match rx.consume_pending().unwrap() {
        PendingPayload::Text { text, .. } => assert_eq!(text, "\u{fffd}"),
        _ => panic!(),
    }
}

#[test]
fn nel_only_text_is_not_blank_under_kotlin_semantics_and_delivers() {
    // U+0085 (NEL): Kotlin isBlank 非空白 (core kotlin_is_blank 单点),
    // Rust trim 判空白 — 基线照常投递。
    let rx = ImportReceiver::new();
    let nel_text = "\u{0085}";
    let payload = encode_import_payload_bytes(AssocRoute::ScheduleText, nel_text.as_bytes());
    let frame = sleepy_app::desktop::import_seam::frame_payload(&payload);
    assert_eq!(
        rx.receive_channel_frame(&frame),
        ReceiverOutcome::Delivered(AssocRoute::ScheduleText)
    );
    match rx.consume_pending().unwrap() {
        PendingPayload::Text { text, .. } => assert_eq!(text, nel_text),
        _ => panic!(),
    }
    // 普通空白仍静默 (反例: 空格/换行/制表符全空白)。
    let blank = encode_import_payload_bytes(AssocRoute::ScheduleText, " \n\t".as_bytes());
    let blank_frame = sleepy_app::desktop::import_seam::frame_payload(&blank);
    assert_eq!(
        rx.receive_channel_frame(&blank_frame),
        ReceiverOutcome::SilentMainWindow
    );
    assert!(rx.consume_pending().is_none());
}

#[test]
fn later_delivery_overwrites_companion_slot_before_consumption() {
    let rx = ImportReceiver::new();
    // ImportReceiverActivity.kt:64 companion 赋值 = 覆盖写, ImportSheet 读到最近一份。
    rx.receive_text("a.json", "first");
    assert_eq!(
        rx.receive_text("b.txt", "second"),
        ReceiverOutcome::Delivered(AssocRoute::ScheduleText)
    );
    match rx.consume_pending().unwrap() {
        PendingPayload::Text { text, .. } => assert_eq!(text, "second"),
        _ => panic!(),
    }
}

#[test]
fn multi_file_drop_processes_each_in_order() {
    let rx = ImportReceiver::new();
    let decisions = rx.receive_paths(&[
        ("a.json".to_string(), b"one".to_vec()),
        ("b.sleepybackup".to_string(), b"PK\x03\x04two".to_vec()),
        ("c.exe".to_string(), b"skip".to_vec()),
    ]);
    assert_eq!(
        decisions,
        vec![
            ReceiverOutcome::Delivered(AssocRoute::ScheduleText),
            ReceiverOutcome::Delivered(AssocRoute::BackupMigration),
            ReceiverOutcome::SilentMainWindow,
        ]
    );
    // 覆盖语义下槽位保留最后一份成功投递。
    match rx.consume_pending().unwrap() {
        PendingPayload::BackupBytes(bytes) => assert_eq!(bytes, b"PK\x03\x04two"),
        _ => panic!(),
    }
}

#[test]
fn extras_and_channel_frame_constants_are_byte_exact() {
    assert_eq!(EXTRA_FROM_IMPORT_RECEIVER, "extra_from_import_receiver");
    assert_eq!(EXTRA_IMPORT_TEXT, "extra_import_text");
    assert_eq!(IMPORT_PAYLOAD_HEADER, "sleepy-import-v1");
    assert_eq!(MAX_CHANNEL_PAYLOAD_BYTES, 64 * 1024 * 1024);
}

#[test]
fn length_frame_roundtrip_carries_full_payload() {
    let content = "#sleepy-v1\nC课|1|1-2|1-16|||||||\n".repeat(200);
    let payload = encode_import_payload_bytes(AssocRoute::ScheduleText, content.as_bytes());
    let frame = sleepy_app::desktop::import_seam::frame_payload(&payload);
    assert_eq!(&frame[..4], &(payload.len() as u32).to_be_bytes());
    let unframed = unframe_payload(&frame).unwrap();
    assert_eq!(unframed, payload.as_slice());
    assert_eq!(
        decode_import_payload_bytes(unframed).unwrap().0,
        AssocRoute::ScheduleText
    );
}

#[test]
fn broken_length_frames_are_rejected_not_panicked() {
    // 截断帧 / 长度与内容不符 / 超上限 → None。
    assert!(unframe_payload(&[]).is_none());
    assert!(unframe_payload(&[0, 0]).is_none());
    let mut truncated = 10u32.to_be_bytes().to_vec();
    truncated.extend_from_slice(b"short");
    assert!(unframe_payload(&truncated).is_none());
    let mut extra = 2u32.to_be_bytes().to_vec();
    extra.extend_from_slice(b"abcd");
    assert!(unframe_payload(&extra).is_none());
    let mut oversize = (MAX_CHANNEL_PAYLOAD_BYTES as u32 + 1)
        .to_be_bytes()
        .to_vec();
    oversize.extend_from_slice(b"x");
    assert!(unframe_payload(&oversize).is_none());
}

#[test]
fn channel_frame_delivery_decodes_route_and_content() {
    let rx = ImportReceiver::new();
    let payload =
        encode_import_payload_bytes(AssocRoute::ScheduleText, b"#sleepy-v1\nCx|1|1|1-2|||||||");
    let frame = sleepy_app::desktop::import_seam::frame_payload(&payload);
    assert_eq!(
        rx.receive_channel_frame(&frame),
        ReceiverOutcome::Delivered(AssocRoute::ScheduleText)
    );
    match rx.consume_pending().unwrap() {
        PendingPayload::Text { text, .. } => assert!(text.starts_with("#sleepy-v1")),
        _ => panic!(),
    }
    // 坏帧不投递且不弹窗。
    assert_eq!(
        rx.receive_channel_frame(&[0, 0, 0, 9]),
        ReceiverOutcome::SilentMainWindow
    );
}
