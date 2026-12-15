//! host-runtime 义务 2 宿主接线: Primary 通道等待线程 → mpsc →
//! 每帧 drain → Wake(聚焦主窗)/Payload(receiver 长度帧消费 →
//! 打开导入页 + 一次性槽自动解析), 对位 MainActivity
//! handleDeepLinkIntent(:210-216) + LaunchedEffect(pendingImportText)
//! (:287-291 currentTab=Manage + openAddTable) + ImportSheet
//! LaunchedEffect(:220-236 take 即清 → buildImportPreview)。
//! 零窗口零 GUI: drain/消费面为宿主可注入纯接缝。
#![cfg(unix)]

use std::sync::mpsc;
use std::time::Duration;

use sleepy_app::desktop::file_assoc::AssocRoute;
use sleepy_app::desktop::import_seam::encode_import_payload_bytes;
use sleepy_app::desktop::platform::instance::LocalInstanceBackend;
use sleepy_app::desktop::single_instance::{
    spawn_instance_waiter, ChannelMessage, InstanceBackend, PayloadChannel,
};
use sleepy_app::host::instance_wiring::{drain_channel_messages, ChannelEffect, InstanceWiring};
use sleepy_app::screens::import::receiver::ImportReceiver;

#[test]
fn waiter_thread_delivers_wake_and_payload_to_host_channel() {
    let dir = std::env::temp_dir().join(format!("sleepy-wire-{}-{}", std::process::id(), line!()));
    std::fs::create_dir_all(&dir).unwrap();
    let sock = dir.join("instance.sock");
    let primary = std::sync::Arc::new(LocalInstanceBackend::new(sock.clone()));
    primary.try_acquire().unwrap();
    let (tx, rx) = mpsc::channel();
    let stop = spawn_instance_waiter(primary.clone(), tx);
    let secondary = LocalInstanceBackend::new(sock.clone());
    secondary.notify_primary().unwrap();
    assert_eq!(
        rx.recv_timeout(Duration::from_secs(3)).unwrap(),
        ChannelMessage::Wake
    );
    let payload = encode_import_payload_bytes(AssocRoute::ScheduleText, "外部课表".as_bytes());
    secondary.notify_primary_payload(&payload).unwrap();
    assert_eq!(
        rx.recv_timeout(Duration::from_secs(3)).unwrap(),
        ChannelMessage::Payload(payload)
    );
    stop.store(true, std::sync::atomic::Ordering::SeqCst);
    // 唤醒等待线程退出 poll。
    let _ = secondary.notify_primary();
    primary.release();
    let _ = std::fs::remove_file(&sock);
}

#[test]
fn drain_wake_requests_focus_and_payload_delivers_to_receiver() {
    let wiring = InstanceWiring::new();
    let (tx, rx) = mpsc::channel();
    tx.send(ChannelMessage::Wake).unwrap();
    let payload = encode_import_payload_bytes(AssocRoute::ScheduleText, "外部课表".as_bytes());
    tx.send(ChannelMessage::Payload(payload)).unwrap();
    let effects = drain_channel_messages(&rx, &wiring.receiver);
    assert_eq!(
        effects,
        vec![
            ChannelEffect::FocusMainWindow,
            ChannelEffect::OpenImportPreview,
        ]
    );
    let pending = wiring.receiver.consume_pending().unwrap();
    assert_eq!(
        pending,
        sleepy_app::screens::import::receiver::PendingPayload::Text {
            route: AssocRoute::ScheduleText,
            text: "外部课表".into(),
        }
    );
}

#[test]
fn bad_payload_frame_stays_silent_no_effect() {
    let wiring = InstanceWiring::new();
    let (tx, rx) = mpsc::channel();
    tx.send(ChannelMessage::Payload(b"garbage".to_vec()))
        .unwrap();
    let effects = drain_channel_messages(&rx, &wiring.receiver);
    assert!(effects.is_empty());
    assert!(wiring.receiver.consume_pending().is_none());
}
