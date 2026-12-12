//! 分享 Sheet 纯决策(screens-2)。直译冻结基线 b356e2349 ShareScheduleSheet.kt:
//! - :63-68 标题 share_sheet_title; 五入口顺序 :69/:97/:122/:146/:168
//! - :73-90 网页链接(encodeScheduleLink → shareText); :97-140 原生/分享文本(同一 exportShareText)
//! - :146-183 JSON/ICS 文件分享(fileName = sleepy_{name}_{stamp}, mime 固定)
//! - ExportScreen.kt:631-632 stamp = SimpleDateFormat("yyyyMMdd_HHmmss", Locale.US)
//!
//! 载荷生成消费 core format 单点(禁复制): native_exporter::{export_share_text, export_raw_body} /
//! schedule_exporter::{export_wakeup_json, export_ics_at}。
//! SleepyShareLinkCodec(AES-GCM+DEFLATE)未合入 Rust: 以 [`ShareLinkEncoder`] 注入接缝表达,
//! 缺省走显式错误通道, 本层绝不拼简化链接。
//! 时间注入: 文件名 stamp 用 now_local(基线 Date() 本地钟), ICS DTSTAMP 用 now_utc(core 契约)。
//! ICS transfers 是移植缺口而非基线缺陷: 基线 ShareScheduleSheet.kt:178 实传
//! AppPrefs.getHolidayTransfers, core CourseOccurrences/HolidayRangeOps 未移植前
//! 非空 transfers 走显式错误通道(TransfersUnsupported), 归属 core 后续批, 禁静默丢弃。

use chrono::{DateTime, NaiveDateTime, Timelike, Utc};
use sleepy_core::format::native_exporter::{export_raw_body, export_share_text};
use sleepy_core::format::schedule_exporter::{export_ics_at, export_wakeup_json, ExportError};
use sleepy_core::model::{Course, TimeTable};
use sleepy_core::prefs::holiday::HolidayTransferEntry;

/// strings.xml:361 share_sheet_title。
pub const SHARE_SHEET_TITLE: &str = "分享课表";

/// 四格式(五入口): 原生与分享文本共用同一格式本体, 入口仍分列。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShareFormat {
    WebLink,
    Native,
    ShareText,
    WakeUpJson,
    Ics,
}

/// 入口条目(:69-184)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShareEntry {
    pub format: ShareFormat,
    pub title: &'static str,
    pub subtitle: &'static str,
}

/// 入口清单(顺序不变量: 每次展开都按 UI 顺序)。
pub fn share_entries() -> [ShareEntry; 5] {
    [
        ShareEntry {
            format: ShareFormat::WebLink,
            title: "分享网页预览链接", // strings.xml:249
            subtitle: "生成加密链接，打开即在 Sleepy Web 预览课表", // :250
        },
        ShareEntry {
            format: ShareFormat::Native,
            title: "Sleepy 原生格式", // :248
            subtitle: "完整备份·体积最小·推荐迁移分享", // :251
        },
        ShareEntry {
            format: ShareFormat::ShareText,
            title: "分享文本", // :368
            subtitle: "短文本格式，可粘贴到任何聊天工具", // :376
        },
        ShareEntry {
            format: ShareFormat::WakeUpJson,
            title: "WakeUp 兼容 JSON", // :366
            subtitle: "完整课表结构，可被 WakeUp 课表等同类 App 直接导入", // :367
        },
        ShareEntry {
            format: ShareFormat::Ics,
            title: "ICS 日历", // :377
            subtitle: "标准 iCalendar 格式，可导入系统日历 / Google / Apple Calendar", // :415
        },
    ]
}

/// 选中即分享, 弹窗保持展开(onResult = {}, 无收弹回调)。
pub fn sheet_dismiss_on_select() -> bool {
    false
}

/// SleepyShareLinkCodec.encodeLink 的注入接缝(基线 SleepyShareLinkCodec.kt:75-82):
/// 入参 = sleepy-v1 原始正文, 出参 = 完整网页预览链接。加密/压缩实现归 codec 批次。
pub trait ShareLinkEncoder {
    fn encode_link(&self, raw_body: &str) -> Result<String, String>;
}

/// 分享载荷: 文本(shareText) / 文件(exportAndShare) 两形态。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SharePayload {
    Text { content: String, subject: String },
    File { file_name: String, mime: &'static str, content: String, display_name: String },
}

/// 载荷错误通道(编码器缺失/编码失败/core 导出失败/调休导出缺口)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShareError {
    EncoderMissing,
    EncoderFailed(String),
    Export(ExportError),
    /// ICS 非空 transfers: core CourseOccurrences/HolidayRangeOps 未移植的显式缺口。
    TransfersUnsupported,
}

impl std::fmt::Display for ShareError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ShareError::EncoderMissing => write!(f, "分享链接编码器未接入"),
            ShareError::EncoderFailed(msg) => write!(f, "分享链接编码失败: {msg}"),
            ShareError::Export(e) => write!(f, "{e}"),
            ShareError::TransfersUnsupported => write!(f, "ICS 调休导出未移植(CourseOccurrences/HolidayRangeOps)"),
        }
    }
}

/// ExportScreen.kt:631-632: yyyyMMdd_HHmmss(本地时刻注入)。
pub fn share_stamp(now_local: NaiveDateTime) -> String {
    format!(
        "{:04}{:02}{:02}_{:02}{:02}{:02}",
        now_local.format("%Y"),
        now_local.format("%m"),
        now_local.format("%d"),
        now_local.hour(),
        now_local.minute(),
        now_local.second(),
    )
}

/// 文件名模板(:154/:176): sleepy_{table.name}_{stamp}.{ext}(name 原样拼接, 基线不清洗)。
pub fn share_file_name(table_name: &str, stamp: &str, ext: &str) -> String {
    format!("sleepy_{table_name}_{stamp}.{ext}")
}

/// 四格式载荷决策(ShareScheduleSheet 各 onClick 直译)。
/// transfers 只有 ICS 入口消费(基线 :178); 其余入口基线不传, 本层同样忽略。
pub fn share_payload(
    format: ShareFormat,
    table: &TimeTable,
    courses: &[Course],
    transfers: &[HolidayTransferEntry],
    now_local: NaiveDateTime,
    now_utc: DateTime<Utc>,
    link_encoder: Option<&dyn ShareLinkEncoder>,
) -> Result<SharePayload, ShareError> {
    match format {
        ShareFormat::WebLink => {
            let encoder = link_encoder.ok_or(ShareError::EncoderMissing)?;
            // :75-82 encodeScheduleLink 内部 = exportRawBody(无来源元数据, periodTable 未传)
            let raw = export_raw_body(
                &table.name,
                &table.start_date,
                table.max_week,
                table.nodes_per_day,
                &table.time_json,
                courses,
                None,
            );
            let link = encoder.encode_link(&raw).map_err(ShareError::EncoderFailed)?;
            Ok(SharePayload::Text { content: link, subject: table.name.clone() })
        }
        ShareFormat::Native | ShareFormat::ShareText => {
            // :106-110/:130-134 两入口同参调用(缺陷按原样保留: 副标题承诺不同, 内容相同)
            let content = export_share_text(
                &table.name,
                &table.start_date,
                table.max_week,
                table.nodes_per_day,
                &table.time_json,
                courses,
                None,
                &table.import_source_json,
                &table.jw_school_source_json,
            );
            Ok(SharePayload::Text { content, subject: table.name.clone() })
        }
        ShareFormat::WakeUpJson => Ok(SharePayload::File {
            file_name: share_file_name(&table.name, &share_stamp(now_local), "json"),
            mime: "application/json",
            content: export_wakeup_json(table, courses),
            display_name: table.name.clone(),
        }),
        ShareFormat::Ics => {
            // 基线 :178 实传 AppPrefs.getHolidayTransfers; 非空路径 core 未移植,
            // 显式报错而非静默丢调休(缺口归 CourseOccurrences/HolidayRangeOps 批)。
            if !transfers.is_empty() {
                return Err(ShareError::TransfersUnsupported);
            }
            Ok(SharePayload::File {
                file_name: share_file_name(&table.name, &share_stamp(now_local), "ics"),
                mime: "text/calendar",
                content: export_ics_at(table, courses, now_utc).map_err(ShareError::Export)?,
                display_name: table.name.clone(),
            })
        }
    }
}
