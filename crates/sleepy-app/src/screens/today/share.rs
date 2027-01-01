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
//! ICS transfers 已接真(修复批 B1 / G5): 基线 ShareScheduleSheet.kt:178 实传
//! AppPrefs.getHolidayTransfers → core export_ics_at_with_transfers 四参全量版
//! (CourseOccurrences.dates + coursesForDate 单点在 core, 逐日投影 fixedDate 单事件)。

use chrono::{DateTime, NaiveDateTime, Timelike, Utc};
use sleepy_core::format::native_exporter::{export_raw_body, export_share_text};
use sleepy_core::format::schedule_exporter::{
    export_ics_at_with_transfers, export_wakeup_json, ExportError,
};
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
            title: "Sleepy 原生格式",                   // :248
            subtitle: "完整备份·体积最小·推荐迁移分享", // :251
        },
        ShareEntry {
            format: ShareFormat::ShareText,
            title: "分享文本",                            // :368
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
    Text {
        content: String,
        subject: String,
    },
    File {
        file_name: String,
        mime: &'static str,
        content: String,
        display_name: String,
    },
}

/// 载荷错误通道(编码器缺失/编码失败/core 导出失败)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShareError {
    EncoderMissing,
    EncoderFailed(String),
    Export(ExportError),
}

impl std::fmt::Display for ShareError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ShareError::EncoderMissing => write!(f, "分享链接编码器未接入"),
            ShareError::EncoderFailed(msg) => write!(f, "分享链接编码失败: {msg}"),
            ShareError::Export(e) => write!(f, "{e}"),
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
            // ShareScheduleSheet.kt:75-82 快捷入口不传 periodTable；
            // ExportScreen 的整页入口另带绑定作息，不复用此分支。
            let raw = export_raw_body(
                &table.name,
                &table.start_date,
                table.max_week,
                table.nodes_per_day,
                &table.time_json,
                courses,
                None,
            );
            let link = encoder
                .encode_link(&raw)
                .map_err(ShareError::EncoderFailed)?;
            Ok(SharePayload::Text {
                content: link,
                subject: table.name.clone(),
            })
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
            Ok(SharePayload::Text {
                content,
                subject: table.name.clone(),
            })
        }
        ShareFormat::WakeUpJson => Ok(SharePayload::File {
            file_name: share_file_name(&table.name, &share_stamp(now_local), "json"),
            mime: "application/json",
            content: export_wakeup_json(table, courses),
            display_name: table.name.clone(),
        }),
        ShareFormat::Ics => {
            // 基线 :178 实传 AppPrefs.getHolidayTransfers → exportIcs(table, courses, transfers)。
            // G5 接真: 非空 transfers 走 core 逐日投影(放假日无课/补班日单事件),
            // 空 transfers 与三参主路径逐字节一致(core export_ics_at 委托同一函数)。
            Ok(SharePayload::File {
                file_name: share_file_name(&table.name, &share_stamp(now_local), "ics"),
                mime: "text/calendar",
                content: export_ics_at_with_transfers(table, courses, transfers, now_utc)
                    .map_err(ShareError::Export)?,
                display_name: table.name.clone(),
            })
        }
    }
}

pub struct CalendarSave {
    pub path: String,
    pub events: usize,
    pub skipped: usize,
    file_name: Option<String>,
}

impl CalendarSave {
    pub fn new(file_name: &str, events: usize, skipped: usize) -> Self {
        let safe_name = file_name.replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], "_");
        let path = dirs::download_dir()
            .filter(|path| path.is_dir())
            .or_else(dirs::home_dir)
            .unwrap_or_default()
            .join(safe_name);
        Self {
            path: path.display().to_string(),
            events,
            skipped,
            file_name: None,
        }
    }

    /// 非日历文件复用同一保存窗口、路径校验和不覆盖写入流程。
    pub fn for_file(file_name: &str) -> Self {
        Self {
            file_name: Some(file_name.to_owned()),
            ..Self::new(file_name, 0, 0)
        }
    }

    pub fn show(
        &mut self,
        ctx: &egui::Context,
        scheme: &crate::theme::palette::WakeUpColorScheme,
    ) -> Option<bool> {
        use crate::render::strings::resolve_string;
        let mut answer = None;
        let save_label = if self.file_name.is_some() {
            resolve_string("desktop_export_write_file")
        } else {
            "保存".to_owned()
        };
        let title = if self.file_name.is_some() {
            resolve_string("export_title")
        } else {
            "保存日历文件".to_owned()
        };
        egui::Window::new(title)
            .collapsible(false)
            .resizable(true)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                if let Some(file_name) = &self.file_name {
                    ui.label(file_name);
                } else {
                    ui.label(format!(
                        "{} 个日历事件，跳过 {} 条无效记录",
                        self.events, self.skipped
                    ));
                }
                crate::render::filled_text_field::filled_text_field(
                    ui,
                    scheme,
                    &mut self.path,
                    crate::render::filled_text_field::FilledTextFieldOptions {
                        label: Some(&crate::render::strings::resolve_string("desktop_save_path")),
                        width: Some(420.0),
                        id_salt: Some("calendar_save_path"),
                        ..Default::default()
                    },
                );
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(
                            (self.file_name.is_some() || self.events > 0)
                                && !self.path.trim().is_empty(),
                            egui::Button::new(&save_label),
                        )
                        .clicked()
                    {
                        answer = Some(true);
                    }
                    if ui.button(resolve_string("cancel")).clicked() {
                        answer = Some(false);
                    }
                });
            });
        answer
    }

    pub fn write(&self, content: &str) -> std::io::Result<()> {
        use std::io::Write;
        let path = std::path::Path::new(&self.path);
        if !path.is_absolute() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "请输入完整路径",
            ));
        }
        let mut file = std::fs::File::create_new(path)?;
        if let Err(error) = file
            .write_all(content.as_bytes())
            .and_then(|()| file.sync_all())
        {
            drop(file);
            let _ = std::fs::remove_file(path);
            return Err(error);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{NaiveDate, TimeZone};

    fn table() -> TimeTable {
        TimeTable {
            id: 1,
            name: "G5".into(),
            start_date: "2026-09-07".into(),
            max_week: 2,
            nodes_per_day: 12,
            time_json: sleepy_core::time_table::DEFAULT_TIME_JSON.into(),
            ..TimeTable::default()
        }
    }

    fn course() -> Course {
        Course {
            id: 7,
            group_id: "g".into(),
            table_id: 1,
            course_name: "高数".into(),
            day: 2,
            start_node: 1,
            step: 2,
            start_week: 1,
            end_week: 2,
            ..Course::default()
        }
    }

    fn local_now() -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 12, 13)
            .unwrap()
            .and_hms_opt(4, 5, 6)
            .unwrap()
    }

    fn utc_now() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 13, 0, 0, 0).unwrap()
    }

    /// G5 红绿: 非空 transfers 产出调休投影 ICS(历史缺口变体已删除)。
    /// 基线 ShareScheduleSheet.kt:178 → ScheduleExporter.kt:121-126。
    #[test]
    fn ics_non_empty_transfers_exports_projected_calendar_not_gap_error() {
        // 2026-09-08(第 1 周二)放假, 课调到 2026-09-13(第 1 周日补班)。
        let transfers = vec![HolidayTransferEntry {
            source_date: NaiveDate::from_ymd_opt(2026, 9, 8).unwrap(),
            target_date: NaiveDate::from_ymd_opt(2026, 9, 13).unwrap(),
            segment_id: "h".into(),
        }];
        let payload = share_payload(
            ShareFormat::Ics,
            &table(),
            &[course()],
            &transfers,
            local_now(),
            utc_now(),
            None,
        )
        .expect("G5 接真后非空 transfers 必须成功导出");
        let SharePayload::File {
            content,
            mime,
            file_name,
            ..
        } = payload
        else {
            panic!("ICS 应为文件载荷");
        };
        assert_eq!("text/calendar", mime);
        assert!(file_name.ends_with(".ics"));
        // 逐日投影: 2 周每周二 2 次, 其中第 1 周二被调走 → 09-15 + 09-13 共 2 条单事件。
        assert_eq!(2, content.matches("BEGIN:VEVENT").count());
        assert!(!content.contains("RRULE"), "fixedDate 单事件无 RRULE");
        assert!(!content.contains("DTSTART:20260908T"), "放假源日无课");
        assert!(content.contains("DTSTART:20260913T"), "补班日事件在目标日");
        assert!(content.contains("DTSTART:20260915T"), "第 2 周二照常");
        assert!(
            content.contains("-2026-09-13@sleepy"),
            "UID 带 fixedDate 后缀"
        );
    }

    /// 空 transfers 与既有三参主路径逐字节一致(委托同一 core 函数)。
    #[test]
    fn ics_empty_transfers_byte_identical_to_plain_path() {
        let payload = share_payload(
            ShareFormat::Ics,
            &table(),
            &[course()],
            &[],
            local_now(),
            utc_now(),
            None,
        )
        .unwrap();
        let SharePayload::File { content, .. } = payload else {
            panic!("文件载荷")
        };
        let plain =
            sleepy_core::format::schedule_exporter::export_ics_at(&table(), &[course()], utc_now())
                .unwrap();
        assert_eq!(plain, content);
        assert!(
            content.contains("RRULE:FREQ=WEEKLY"),
            "主路径周重复规则保留"
        );
    }
}
