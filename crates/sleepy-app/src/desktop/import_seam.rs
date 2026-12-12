//! desktop-2 导入 receiver 接缝 (screens-5 未派, 本模块只定协议不实现消费)。
//!
//! 契约 (docs/DESIGN.md:141 + data-layer.md 导入入口节):
//! 外部打开 → file_assoc 路由 → 读内容 → ImportSink 交 screens-5 receiver
//! 弹导入预览 (对位 ImportReceiverActivity → MainActivity.pendingImportText
//! → ImportSheet 预览对话框, ImportReceiverActivity.kt:63-71)。
//!
//! 载荷协议 = 单实例唤起通道的文件打开消息 (desktop-1 InstanceBackend 现只
//! 传唤起字节; 文件打开场景 Secondary 把本载荷经同一通道送 Primary)。
//! 通道扩容归 shell-3 单实例接线; screens-5 落位后实现 ImportSink,
//! 协议字段不得静默漂移 (本契约测试锁编解码)。
//!
//! TODO(screens-5): ImportSink 真实实现 = 读 ParseResult → ImportSheet 预览;
//! TODO(shell-3): 载荷经单实例 IPC 的传输接线 (现通道单字节, 需带长度帧)。

use crate::desktop::file_assoc::{decide_open_content, AssocRoute, OpenDecision};

/// 载荷头 (版本化, 演进换头不静默改格式)。
pub const IMPORT_PAYLOAD_HEADER: &str = "sleepy-import-v1";

/// screens-5 receiver 消费接缝。
pub trait ImportSink {
    /// 内容已非空白; 消费方负责解析与预览 (解析失败静默回主窗,
    /// 对位 ImportReceiverActivity.finishWithError)。
    fn deliver(&self, route: AssocRoute, content: &str);
}

fn route_tag(route: AssocRoute) -> &'static str {
    match route {
        AssocRoute::NativeSchedule => "native",
        AssocRoute::BackupMigration => "backup",
        AssocRoute::ScheduleText => "text",
    }
}

fn route_from_tag(tag: &str) -> Option<AssocRoute> {
    match tag {
        "native" => Some(AssocRoute::NativeSchedule),
        "backup" => Some(AssocRoute::BackupMigration),
        "text" => Some(AssocRoute::ScheduleText),
        _ => None,
    }
}

/// 编码: 头\n路由 tag\n内容原文 (内容含换行不影响, 只切前两行)。
pub fn encode_import_payload(route: AssocRoute, content: &str) -> Vec<u8> {
    format!("{IMPORT_PAYLOAD_HEADER}\n{}\n{content}", route_tag(route)).into_bytes()
}

/// 解码: 头/tag/UTF-8 任一不符 → None (坏载荷不投递)。
pub fn decode_import_payload(bytes: &[u8]) -> Option<(AssocRoute, String)> {
    let text = std::str::from_utf8(bytes).ok()?;
    let (header, rest) = text.split_once('\n')?;
    if header != IMPORT_PAYLOAD_HEADER {
        return None;
    }
    let (tag, content) = rest.split_once('\n')?;
    let route = route_from_tag(tag)?;
    Some((route, content.to_string()))
}

/// 打开决策 + 投递: 可路由且内容非空白才触达 sink; 返回决策供调用方
/// 决定主窗行为 (MainWindowOnly = 静默回主窗, 不弹任何 dialog)。
pub fn deliver_open(path: &str, content: &str, sink: &dyn ImportSink) -> OpenDecision {
    let decision = decide_open_content(path, content);
    if let OpenDecision::ImportPreview(route) = decision {
        sink.deliver(route, content);
    }
    decision
}
