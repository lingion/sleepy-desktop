//! host-runtime 义务 1 消费接缝: buildImportPreview 对位
//! (基线 ImportSheet.kt:1962-1996, b356e2349)。
//! 空白 → import_content_empty; looksLikeShareCode 窄窗命中 →
//! fetchScheduleJson(网络实体注入 transport) 失败 → import_failed(vendor 文案);
//! 非口令文本零外呼直喂 ScheduleParser.parse; 解析失败 → import_failed(parser 文案)。
//! 判别与协议唯一真源 = sleepy-core wakeup::protocol / format::schedule_parser,
//! 本层只做消费编排, 禁第二份逻辑。
//! 口令、签名与 token 不落日志(基线注释契约, 本层零日志调用)。

use sleepy_core::format::native_parser::ParseResult;
use sleepy_core::format::schedule_parser;
use sleepy_core::wakeup::protocol::{self, Device, V6170};

use crate::desktop::wakeup_client::{fetch_schedule_json_with, WakeUpTransport};
use crate::screens::import::entry::ImportError;

/// ScheduleParser.parse 默认课色(ScheduleParser.kt:100 默认参数逐字)。
const DEFAULT_COLOR: &str = "#FF6750A4";

/// buildImportPreview 出口: 解析成功产物 / 统一错误弹窗入参。
/// ParseResult 无 PartialEq(core 只读), Rejected 分支断言用 rejected()。
// clippy::large_enum_variant: Parsed 载荷是 sleepy-core 的 ParseResult(至少 296 字节),
// Rejected 只有 25 字节。PreviewOutcome 是 pub 类型, 变体载荷类型属于公开 API
// (src/main.rs 与 tests/screens_import_preview_chain.rs 直接按变体解构);
// 改成 Box<ParseResult> 会改公开类型定义, 按不改公开 API 的约束保留原定义。
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone)]
pub enum PreviewOutcome {
    Parsed(ParseResult),
    Rejected { error: ImportError, detail: String },
}

impl PreviewOutcome {
    /// Rejected 分支取出 (error, detail), Parsed → None。
    pub fn rejected(&self) -> Option<(ImportError, &str)> {
        match self {
            Self::Rejected { error, detail } => Some((*error, detail.as_str())),
            Self::Parsed(_) => None,
        }
    }
}

/// 全参数注入版(契约测试真源): rand10/now_ms 固定可复现。
pub fn build_import_preview(
    text: &str,
    table_id: i64,
    rand10: &str,
    now_ms: i64,
    transport: &dyn WakeUpTransport,
) -> PreviewOutcome {
    if sleepy_core::format::kotlin_is_blank(text) {
        return PreviewOutcome::Rejected {
            error: ImportError::ContentEmpty,
            detail: ImportError::ContentEmpty.message(""),
        };
    }
    // 新建入口使用 0L; 加课入口始终携带目标 ID(:1984 注释)。
    let payload = if protocol::looks_like_share_code(text) {
        let device = Device::create("0000000000000000", "", "");
        match fetch_schedule_json_with(text, &device, &V6170, rand10, now_ms, transport) {
            Ok(json) => json,
            Err(msg) => {
                return PreviewOutcome::Rejected {
                    error: ImportError::ImportFailed,
                    detail: msg,
                }
            }
        }
    } else {
        text.to_string()
    };
    match schedule_parser::parse(&payload, table_id, DEFAULT_COLOR) {
        Ok(parsed) => PreviewOutcome::Parsed(parsed),
        Err(e) => PreviewOutcome::Rejected {
            error: ImportError::ImportFailed,
            detail: e.to_string(),
        },
    }
}

fn now_ms_wall() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// 生产入口: 随机 rand10 + 墙钟 nowMs(基线 makeSignA 内部随机对位)。
pub fn build_import_preview_live(
    text: &str,
    table_id: i64,
    transport: &dyn WakeUpTransport,
) -> PreviewOutcome {
    build_import_preview(
        text,
        table_id,
        &protocol::generate_rand10(),
        now_ms_wall(),
        transport,
    )
}
