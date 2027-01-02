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
//! 二进制安全 (修复轮 1 I4): .sleepybackup 是 ZIP 二进制, 文本路由
//! (native/text) 保持明文 UTF-8; backup 路由内容 base64 封装
//! (标准字母表带 padding), 头与 tag 不变。decode_import_payload_bytes
//! 统一按字节消费: backup 解 base64, 文本路由原样字节 (UTF-8 校验
//! 归消费端 parser)。文本版 decode_import_payload 保持整载荷 UTF-8
//! 语义 (明文路由专用), backup 载荷必须走字节版。
//!
//! TODO(screens-5): ImportSink 真实实现 = 读 ParseResult → ImportSheet 预览;
//! TODO(shell-3): 载荷经单实例 IPC 的传输接线 (现通道单字节, 需带长度帧)。

use base64::Engine as _;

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

/// screens-5 receiver 字节消费接缝 (.sleepybackup ZIP 二进制走此口)。
pub trait ImportByteSink {
    /// 内容非空; 消费方负责解析与预览 (解析失败静默回主窗)。
    fn deliver_bytes(&self, route: AssocRoute, content: &[u8]);
}

/// 字节编码: backup 路由内容 base64 封装 (标准字母表带 padding),
/// 文本路由 (native/text) 保持明文原样字节; 头/tag 帧格式不变。
pub fn encode_import_payload_bytes(route: AssocRoute, content: &[u8]) -> Vec<u8> {
    let mut bytes = format!("{IMPORT_PAYLOAD_HEADER}\n{}\n", route_tag(route)).into_bytes();
    match route {
        AssocRoute::BackupMigration => {
            bytes.extend(
                base64::engine::general_purpose::STANDARD
                    .encode(content)
                    .into_bytes(),
            );
        }
        AssocRoute::NativeSchedule | AssocRoute::ScheduleText => bytes.extend_from_slice(content),
    }
    bytes
}

fn split_frame(bytes: &[u8]) -> Option<(AssocRoute, &[u8])> {
    let first = bytes.iter().position(|&b| b == b'\n')?;
    if &bytes[..first] != IMPORT_PAYLOAD_HEADER.as_bytes() {
        return None;
    }
    let rest = &bytes[first + 1..];
    let second = rest.iter().position(|&b| b == b'\n')?;
    let tag = std::str::from_utf8(&rest[..second]).ok()?;
    let route = route_from_tag(tag)?;
    Some((route, &rest[second + 1..]))
}

/// 字节解码: backup 严格解 base64 (坏 base64 → None),
/// 文本路由原样字节 (明文 v1 载荷可交叉解码, UTF-8 校验归消费端)。
pub fn decode_import_payload_bytes(bytes: &[u8]) -> Option<(AssocRoute, Vec<u8>)> {
    let (route, body) = split_frame(bytes)?;
    let content = match route {
        AssocRoute::BackupMigration => base64::engine::general_purpose::STANDARD
            .decode(body)
            .ok()?,
        AssocRoute::NativeSchedule | AssocRoute::ScheduleText => body.to_vec(),
    };
    Some((route, content))
}

/// 单实例通道载荷上限 (screens-5 消费端必要面: 防坏帧声明超大长度撑爆内存)。
pub const MAX_CHANNEL_PAYLOAD_BYTES: usize = 64 * 1024 * 1024;

/// 长度帧封装 (消费端协议): u32 大端长度 + 载荷原样字节。
/// 传输接线归 shell-3 (instance.rs 单实例锁语义不动), 本函数只定帧格式。
pub fn frame_payload(payload: &[u8]) -> Vec<u8> {
    let mut frame = (payload.len() as u32).to_be_bytes().to_vec();
    frame.extend_from_slice(payload);
    frame
}

/// 长度帧解封: 截断/长度与内容不符/超上限 → None (坏帧不投递不 panic)。
pub fn unframe_payload(frame: &[u8]) -> Option<&[u8]> {
    if frame.len() < 4 {
        return None;
    }
    let len = u32::from_be_bytes([frame[0], frame[1], frame[2], frame[3]]) as usize;
    if len > MAX_CHANNEL_PAYLOAD_BYTES || frame.len() != 4 + len {
        return None;
    }
    Some(&frame[4..])
}

/// 字节版打开决策 + 投递: 可路由且内容非空才触达 sink;
/// 空白判定仅对文本路由生效 (二进制字节无空白语义, ZIP 头可含 0x00)。
pub fn deliver_open_bytes(path: &str, content: &[u8], sink: &dyn ImportByteSink) -> OpenDecision {
    let route = match crate::desktop::file_assoc::decide_open(path) {
        OpenDecision::ImportPreview(route) => route,
        OpenDecision::MainWindowOnly => return OpenDecision::MainWindowOnly,
    };
    let blank = match route {
        AssocRoute::BackupMigration => content.is_empty(),
        AssocRoute::NativeSchedule | AssocRoute::ScheduleText => std::str::from_utf8(content)
            .map(|s| s.trim().is_empty())
            .unwrap_or(false),
    };
    if blank {
        return OpenDecision::MainWindowOnly;
    }
    sink.deliver_bytes(route, content);
    OpenDecision::ImportPreview(route)
}
