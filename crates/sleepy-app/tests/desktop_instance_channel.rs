//! host-runtime 义务 2: 单实例通道真实字节传输(长度帧扩容)。
//! 线格式: 首字节 tag(0x01=纯唤起, 兼容已锁单字节语义; 0x02=载荷),
//! 载荷 = import_seam::frame_payload(u32 BE 长度 + 载荷字节), 64MiB 上限。
//! 消费链: wait_message → ImportReceiver.receive_channel_frame →
//! consume_pending 一次性槽。真锁真 socket(纯 IPC 零 GUI);
//! Windows 命名管道同构实现只编译验证, 真实行为归 CI 冒烟。
#![cfg(unix)]

use std::io::Write;
use std::os::unix::net::UnixStream;
use std::time::Duration;

use sleepy_app::desktop::file_assoc::AssocRoute;
use sleepy_app::desktop::import_seam::{
    encode_import_payload_bytes, frame_payload, MAX_CHANNEL_PAYLOAD_BYTES,
};
use sleepy_app::desktop::platform::instance::LocalInstanceBackend;
use sleepy_app::desktop::single_instance::{ChannelMessage, InstanceBackend, PayloadChannel};
use sleepy_app::screens::import::receiver::{ImportReceiver, PendingPayload, ReceiverOutcome};

fn temp_sock(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "sleepy-channel-{}-{}-{}",
        tag,
        std::process::id(),
        line!()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join("instance.sock")
}

#[test]
fn legacy_single_byte_wake_still_arrives_as_wake_message() {
    let sock = temp_sock("legacy");
    let primary = LocalInstanceBackend::new(sock.clone());
    primary.try_acquire().unwrap();
    let secondary = LocalInstanceBackend::new(sock.clone());
    secondary.notify_primary().unwrap();
    assert_eq!(
        primary.wait_message(Duration::from_secs(2)),
        Some(ChannelMessage::Wake)
    );
    assert!(primary.was_notified());
    primary.release();
    let _ = std::fs::remove_file(&sock);
}

#[test]
fn text_payload_roundtrips_and_feeds_receiver_pending_slot() {
    let sock = temp_sock("text");
    let primary = LocalInstanceBackend::new(sock.clone());
    primary.try_acquire().unwrap();
    let secondary = LocalInstanceBackend::new(sock.clone());
    let payload =
        encode_import_payload_bytes(AssocRoute::ScheduleText, "课表文本\n第二行".as_bytes());
    secondary.notify_primary_payload(&payload).unwrap();
    let Some(ChannelMessage::Payload(bytes)) = primary.wait_message(Duration::from_secs(2)) else {
        panic!("载荷必须完整送达");
    };
    assert_eq!(payload, bytes);
    // 消费链: 长度帧 → receiver 槽位 → 一次性消费。
    let receiver = ImportReceiver::new();
    assert_eq!(
        receiver.receive_channel_frame(&frame_payload(&bytes)),
        ReceiverOutcome::Delivered(AssocRoute::ScheduleText)
    );
    assert_eq!(
        receiver.consume_pending(),
        Some(PendingPayload::Text {
            route: AssocRoute::ScheduleText,
            text: "课表文本\n第二行".into(),
        })
    );
    assert_eq!(None, receiver.consume_pending());
    primary.release();
    let _ = std::fs::remove_file(&sock);
}

#[test]
fn backup_binary_payload_survives_zero_bytes() {
    let sock = temp_sock("backup");
    let primary = LocalInstanceBackend::new(sock.clone());
    primary.try_acquire().unwrap();
    let secondary = LocalInstanceBackend::new(sock.clone());
    let zip_like: Vec<u8> = vec![0x50, 0x4B, 0x03, 0x04, 0x00, 0x00, 0xFF, 0x0A];
    let payload = encode_import_payload_bytes(AssocRoute::BackupMigration, &zip_like);
    secondary.notify_primary_payload(&payload).unwrap();
    let Some(ChannelMessage::Payload(bytes)) = primary.wait_message(Duration::from_secs(2)) else {
        panic!("backup 载荷必须完整送达");
    };
    let receiver = ImportReceiver::new();
    assert_eq!(
        receiver.receive_channel_frame(&frame_payload(&bytes)),
        ReceiverOutcome::Delivered(AssocRoute::BackupMigration)
    );
    assert_eq!(
        receiver.consume_pending(),
        Some(PendingPayload::BackupBytes(zip_like))
    );
    primary.release();
    let _ = std::fs::remove_file(&sock);
}

#[test]
fn oversized_declared_length_is_dropped_and_channel_stays_usable() {
    let sock = temp_sock("oversize");
    let primary = LocalInstanceBackend::new(sock.clone());
    primary.try_acquire().unwrap();
    // 坏对端: tag 0x02 + 声明超上限长度, 不写载荷。
    let mut bad = UnixStream::connect(&sock).unwrap();
    let mut head = vec![2u8];
    head.extend_from_slice(&((MAX_CHANNEL_PAYLOAD_BYTES as u32) + 1).to_be_bytes());
    bad.write_all(&head).unwrap();
    assert_eq!(
        primary.wait_message(Duration::from_secs(2)),
        None,
        "坏帧不投递"
    );
    // 通道保留可重入: 后续合法唤起仍送达。
    let secondary = LocalInstanceBackend::new(sock.clone());
    secondary.notify_primary().unwrap();
    assert_eq!(
        primary.wait_message(Duration::from_secs(2)),
        Some(ChannelMessage::Wake)
    );
    primary.release();
    let _ = std::fs::remove_file(&sock);
}

#[test]
fn silent_peer_does_not_block_wait_beyond_timeout() {
    let sock = temp_sock("silent");
    let primary = LocalInstanceBackend::new(sock.clone());
    primary.try_acquire().unwrap();
    let _silent = UnixStream::connect(&sock).unwrap(); // connect 后不写
    let start = std::time::Instant::now();
    let out = primary.wait_message(Duration::from_millis(300));
    let elapsed = start.elapsed();
    assert_eq!(None, out);
    assert!(
        elapsed < Duration::from_secs(3),
        "对端沉默不得永久阻塞: {elapsed:?}"
    );
    primary.release();
    let _ = std::fs::remove_file(&sock);
}

#[test]
fn sending_oversized_payload_fails_before_connect() {
    let sock = temp_sock("sendcap");
    let primary = LocalInstanceBackend::new(sock.clone());
    primary.try_acquire().unwrap();
    let secondary = LocalInstanceBackend::new(sock.clone());
    let huge = vec![0u8; MAX_CHANNEL_PAYLOAD_BYTES + 1];
    assert!(secondary.notify_primary_payload(&huge).is_err());
    assert_eq!(primary.wait_message(Duration::from_millis(200)), None);
    primary.release();
    let _ = std::fs::remove_file(&sock);
}
