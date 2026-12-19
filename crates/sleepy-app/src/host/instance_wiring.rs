//! host-runtime 义务 2 宿主接线: 通道消息 → 宿主效果。
//! 对位基线 MainActivity.handleDeepLinkIntent(:210-216 pendingImportText
//! 挂槽) + LaunchedEffect(pendingImportText)(:287-291 currentTab=Manage
//! + openAddTable) + ImportSheet LaunchedEffect(:220-236 take 即清 →
//!   buildImportPreview)。本层零 GUI: drain 产效果列表, 焦点/导航/解析
//!   副作用由 ShellApp 帧循环消费。

use std::sync::mpsc::Receiver;

use crate::desktop::import_seam::frame_payload;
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
