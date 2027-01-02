//! host-runtime 义务 2 宿主接线: 通道消息 → 宿主效果。
//! 对位基线 MainActivity.handleDeepLinkIntent(:210-216 pendingImportText
//! 挂槽) + LaunchedEffect(pendingImportText)(:287-291 currentTab=Manage
//! + openAddTable) + ImportSheet LaunchedEffect(:220-236 take 即清 →
//!   buildImportPreview)。本层零 GUI: drain 产效果列表, 焦点/导航/解析
//!   副作用由 ShellApp 帧循环消费。

use std::path::Path;
use std::sync::mpsc::Receiver;

use sleepy_core::import_text;

use crate::desktop::file_assoc::{decide_open, AssocRoute, OpenDecision};
use crate::desktop::import_seam::{
    encode_import_payload, encode_import_payload_bytes, frame_payload,
};
use crate::desktop::single_instance::ChannelMessage;
use crate::screens::import::receiver::{ImportReceiver, ReceiverOutcome};

/// 宿主每帧待执行效果(顺序即消息到达序)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelEffect {
    /// 纯唤起: 主窗显示并聚焦(Secondary ShowMainWindowThenExit 对位)。
    FocusMainWindow,
    /// 载荷已进 receiver 槽: 切 Manage tab + 打开导入页(新建入口),
    /// 由导入页一次性消费槽位自动解析。
    OpenImportPreview,
}

/// 宿主实例接线持有件: receiver 槽 + (生产)通道端在 ShellApp。
#[derive(Default)]
pub struct InstanceWiring {
    pub receiver: ImportReceiver,
}

impl InstanceWiring {
    pub fn new() -> Self {
        Self::default()
    }
}

/// 启动文件参数 → 通道载荷(双击关联文件/「打开方式」)。首实例放进自己的
/// 通道, 二次启动送给首实例, 两路共用本函数。扩展名不认识或读不到文件 →
/// None, 只打开主窗(ImportReceiverActivity finishWithError 语义);
/// 空白内容由消费端 receive_channel_frame 判定。备份路由保持原始字节;
/// 文本路由经 import_text 解码后以 UTF-8 载荷投递。
pub fn launch_file_payload(path: &Path) -> Option<Vec<u8>> {
    let OpenDecision::ImportPreview(route) = decide_open(&path.to_string_lossy()) else {
        return None;
    };
    match route {
        AssocRoute::BackupMigration => {
            let bytes = std::fs::read(path).ok()?;
            Some(encode_import_payload_bytes(route, &bytes))
        }
        AssocRoute::NativeSchedule | AssocRoute::ScheduleText => {
            let text = import_text::read_file(path).ok()?;
            Some(encode_import_payload(route, &text))
        }
    }
}

/// 每帧非阻塞 drain: Wake → 聚焦效果; Payload → 长度帧包装走
/// receive_channel_frame(坏帧/空内容静默, finishWithError 语义),
/// 成功投递 → OpenImportPreview。
pub fn drain_channel_messages(
    rx: &Receiver<ChannelMessage>,
    receiver: &ImportReceiver,
) -> Vec<ChannelEffect> {
    let mut effects = Vec::new();
    while let Ok(message) = rx.try_recv() {
        match message {
            ChannelMessage::Wake => effects.push(ChannelEffect::FocusMainWindow),
            ChannelMessage::Payload(bytes) => {
                if receiver.receive_channel_frame(&frame_payload(&bytes))
                    != ReceiverOutcome::SilentMainWindow
                {
                    effects.push(ChannelEffect::OpenImportPreview);
                }
            }
        }
    }
    effects
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::desktop::file_assoc::AssocRoute;
    use crate::screens::import::receiver::PendingPayload;

    fn temp_file(name: &str, content: &[u8]) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("sleepy-launch-file-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        std::fs::write(&path, content).unwrap();
        path
    }

    fn drain_payload(payload: Vec<u8>) -> (Vec<ChannelEffect>, Option<PendingPayload>) {
        let wiring = InstanceWiring::new();
        let (tx, rx) = std::sync::mpsc::channel();
        tx.send(ChannelMessage::Payload(payload)).unwrap();
        let effects = drain_channel_messages(&rx, &wiring.receiver);
        (effects, wiring.receiver.consume_pending())
    }

    #[test]
    fn launch_text_file_opens_import_preview() {
        let path = temp_file("课表.ics", "外部课表".as_bytes());
        let (effects, pending) = drain_payload(launch_file_payload(&path).unwrap());
        assert_eq!(effects, vec![ChannelEffect::OpenImportPreview]);
        assert_eq!(
            pending,
            Some(PendingPayload::Text {
                route: AssocRoute::ScheduleText,
                text: "外部课表".into(),
            })
        );
    }

    #[test]
    fn launch_backup_file_keeps_raw_bytes() {
        let raw = [0x50, 0x4b, 0x03, 0x04, 0x00, 0xff];
        let path = temp_file("backup.sleepybackup", &raw);
        let (effects, pending) = drain_payload(launch_file_payload(&path).unwrap());
        assert_eq!(effects, vec![ChannelEffect::OpenImportPreview]);
        assert_eq!(pending, Some(PendingPayload::BackupBytes(raw.to_vec())));
    }

    #[test]
    fn launch_file_unknown_missing_or_blank_only_opens_main_window() {
        assert!(launch_file_payload(&temp_file("photo.png", b"x")).is_none());
        assert!(launch_file_payload(Path::new("/sleepy-no-such-dir/a.ics")).is_none());
        let blank = temp_file("blank.ics", b" \n ");
        let (effects, pending) = drain_payload(launch_file_payload(&blank).unwrap());
        assert!(effects.is_empty());
        assert!(pending.is_none());
    }

    #[test]
    fn launch_gbk_csv_file_delivers_utf8_chinese_text() {
        let gbk_yuwen = [0xD3, 0xEF, 0xCE, 0xC4];
        let path = temp_file("语文.csv", &gbk_yuwen);
        let payload = launch_file_payload(&path).unwrap();
        assert!(std::str::from_utf8(&payload).is_ok());
        let (effects, pending) = drain_payload(payload);
        assert_eq!(effects, vec![ChannelEffect::OpenImportPreview]);
        assert_eq!(
            pending,
            Some(PendingPayload::Text {
                route: AssocRoute::ScheduleText,
                text: "语文".into(),
            })
        );
    }
}
