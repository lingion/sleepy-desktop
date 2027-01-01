//! screens-2 share: ShareScheduleSheet.kt(:45-187) 纯决策直译(冻结基线 b356e2349)。
//! 五个入口 / 四种格式: 网页链接(编码接缝) / Sleepy 原生 / 分享文本(与原生同格式同内容) /
//! WakeUp JSON / ICS。载荷生成消费 core format 单点; 链接编码器未合入 Rust,
//! 以显式注入接缝 [`ShareLinkEncoder`] 表达, 缺省时走显式错误通道而非简化链接。
//! 文件名时间戳注入 now_local, ICS DTSTAMP 注入 now_utc(假时钟, 纯内存)。

use std::cell::RefCell;

use chrono::{DateTime, NaiveDate, NaiveDateTime, TimeZone, Utc};
use sleepy_app::screens::today::share::*;
use sleepy_core::format::native_exporter::export_share_text;
use sleepy_core::format::schedule_exporter::{export_ics_at, export_wakeup_json};
use sleepy_core::model::{Course, TimeTable};
use sleepy_core::time_table::DEFAULT_TIME_JSON;

fn table() -> TimeTable {
    TimeTable {
        id: 1,
        name: "演示课表".into(),
        start_date: "2026-09-28".into(),
        max_week: 20,
        nodes_per_day: 12,
        time_json: DEFAULT_TIME_JSON.into(),
        import_source_json: r#"{"school":"demo"}"#.into(),
        jw_school_source_json: r#"{"jw":"demo"}"#.into(),
        ..TimeTable::default()
    }
}

fn courses() -> Vec<Course> {
    vec![Course {
        id: 1,
        group_id: "g1".into(),
        table_id: 1,
        course_name: "大学物理".into(),
        day: 1,
        start_node: 1,
        step: 2,
        start_week: 1,
        end_week: 16,
        room: "A203".into(),
        ..Course::default()
    }]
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

struct FakeEncoder {
    seen: RefCell<String>,
}

impl ShareLinkEncoder for FakeEncoder {
    fn encode_link(&self, raw_body: &str) -> Result<String, String> {
        *self.seen.borrow_mut() = raw_body.to_string();
        Ok("https://sleepy.is-my.app/preview/#share=TOKEN".into())
    }
}

fn payload(format: ShareFormat, link: Option<&dyn ShareLinkEncoder>) -> SharePayload {
    share_payload(
        format,
        &table(),
        &courses(),
        &[],
        local_now(),
        utc_now(),
        link,
    )
    .expect("载荷生成")
}

// ===== 入口清单(:69-184): 顺序即 UI 顺序 =====

#[test]
fn sheet_entries_lock_order_and_strings_byte_for_byte() {
    let entries = share_entries();
    let got: Vec<(ShareFormat, &str, &str)> = entries
        .iter()
        .map(|e| (e.format, e.title_key, e.subtitle_key))
        .collect();
    assert_eq!(
        vec![
            (
                ShareFormat::WebLink,
                "export_web_link_title",
                "export_web_link_subtitle"
            ),
            (
                ShareFormat::Native,
                "export_native_title",
                "export_native_subtitle"
            ),
            (
                ShareFormat::ShareText,
                "export_share_title",
                "export_share_subtitle"
            ),
            (
                ShareFormat::WakeUpJson,
                "export_json_title",
                "export_json_subtitle"
            ),
            (ShareFormat::Ics, "export_ics_title", "export_ics_subtitle"),
        ],
        got,
        "五入口顺序锁(不变量: 每次展开都按此顺序)"
    );
    assert_eq!(
        "分享课表",
        sleepy_app::render::strings::resolve_string("share_sheet_title")
    );
}

#[test]
fn sheet_stays_expanded_after_selection() {
    // 基线: 选中即走系统分享, 弹窗保持展开(onResult = {})。
    assert!(!sheet_dismiss_on_select());
}

// ===== 网页链接(:73-90): raw body → 注入编码器 =====

#[test]
fn web_link_consumes_raw_body_without_private_source_metadata() {
    let encoder = FakeEncoder {
        seen: RefCell::new(String::new()),
    };
    let payload = payload(ShareFormat::WebLink, Some(&encoder));
    match payload {
        SharePayload::Text { content, subject } => {
            assert_eq!("https://sleepy.is-my.app/preview/#share=TOKEN", content);
            assert_eq!("演示课表", subject, "shareText subject = table.name");
        }
        other => panic!("网页链接必须是文本分享, 实得 {other:?}"),
    }
    let raw = encoder.seen.borrow();
    assert!(
        raw.starts_with("#sleepy-v1"),
        "编码器入参 = sleepy-v1 原始正文"
    );
    assert!(
        !raw.contains("importSourceJson"),
        "raw body 不携带私有教务来源元数据"
    );
    assert!(!raw.contains("demo"), "来源元数据值也不得出现");
}

#[test]
fn web_link_without_codec_reports_explicit_gap() {
    // 基线 encodeScheduleLink 未合入 Rust: 缺接缝时走错误通道, 禁止拼简化链接。
    let err = share_payload(
        ShareFormat::WebLink,
        &table(),
        &courses(),
        &[],
        local_now(),
        utc_now(),
        None,
    )
    .expect_err("缺编码器必须报错");
    assert!(
        err.to_string().contains("分享链接编码器"),
        "错误文案: {err}"
    );
}

// ===== 原生/分享文本(:97-140): 同一格式, 内容完全相同 =====

#[test]
fn native_and_share_text_are_identical_text_shares() {
    let native = payload(ShareFormat::Native, None);
    let share = payload(ShareFormat::ShareText, None);
    assert_eq!(
        native, share,
        "基线两个入口调用同一 exportShareText, 缺陷按原样保留"
    );
    let expected = export_share_text(
        "演示课表",
        "2026-09-28",
        20,
        12,
        DEFAULT_TIME_JSON,
        &courses(),
        None,
        r#"{"school":"demo"}"#,
        r#"{"jw":"demo"}"#,
    );
    match native {
        SharePayload::Text { content, subject } => {
            assert_eq!(expected, content);
            assert_eq!("演示课表", subject);
            assert!(
                content
                    .starts_with("【来自Sleepy】\n课程分享：\n\n<<<SLEEPY-BEGIN>>>\n#sleepy-v1\n"),
                "分享文本带包裹 marker"
            );
            assert!(content.ends_with("\n<<<SLEEPY-END>>>"));
            assert!(!content.contains("z|chk="), "分享形态无 chk 尾注");
        }
        other => panic!("文本分享形态错误: {other:?}"),
    }
}

// ===== WakeUp JSON(:146-161) =====

#[test]
fn json_file_name_mime_and_content_consume_core_exporter() {
    let p = payload(ShareFormat::WakeUpJson, None);
    match p {
        SharePayload::File {
            file_name,
            mime,
            content,
            display_name,
        } => {
            assert_eq!("sleepy_演示课表_20261213_040506.json", file_name);
            assert_eq!("application/json", mime);
            assert_eq!(export_wakeup_json(&table(), &courses()), content);
            assert_eq!("演示课表", display_name);
        }
        other => panic!("JSON 必须是文件分享: {other:?}"),
    }
}

#[test]
fn json_escapes_control_characters_in_table_name() {
    let mut t = table();
    t.name = "A\"B\nC\tD".into();
    let p = share_payload(
        ShareFormat::WakeUpJson,
        &t,
        &courses(),
        &[],
        local_now(),
        utc_now(),
        None,
    )
    .expect("载荷生成");
    let SharePayload::File { content, .. } = p else {
        panic!("文件形态")
    };
    assert!(
        content.contains(r#"A\"B\nC\tD"#),
        "名字里的引号/换行/制表符必须转义: {content}"
    );
}

// ===== ICS(:167-183) =====

#[test]
fn ics_file_name_mime_and_content_consume_core_exporter() {
    let p = payload(ShareFormat::Ics, None);
    match p {
        SharePayload::File {
            file_name,
            mime,
            content,
            display_name,
        } => {
            assert_eq!("sleepy_演示课表_20261213_040506.ics", file_name);
            assert_eq!("text/calendar", mime);
            assert_eq!(
                export_ics_at(&table(), &courses(), utc_now()).unwrap(),
                content,
                "ICS 内容 = core 确定时刻导出; DTSTAMP 用注入 now_utc"
            );
            assert!(
                content.contains("DTSTAMP:20261213T0000ZZ"),
                "注入时刻进入 DTSTAMP; 保留 core 零秒省秒并补 Z 的基线怪癖"
            );
            assert_eq!("演示课表", display_name);
        }
        other => panic!("ICS 必须是文件分享: {other:?}"),
    }
}

#[test]
fn ics_invalid_start_date_surfaces_export_error() {
    let mut t = table();
    t.start_date = "not-a-date".into();
    let err = share_payload(
        ShareFormat::Ics,
        &t,
        &courses(),
        &[],
        local_now(),
        utc_now(),
        None,
    )
    .expect_err("非法学期起始日必须报错");
    assert!(
        err.to_string().contains("非法日期"),
        "错误通道透传 core ExportError: {err}"
    );
}

#[test]
fn ics_non_empty_transfers_export_projected_calendar() {
    // G5(修复批 B1 e6eed79)接真: 基线 ShareScheduleSheet.kt:178 实传 transfers →
    // core export_ics_at_with_transfers 逐日投影(放假日无课/补班日单事件),
    // 旧缺口锁已翻转为接真锁, 历史缺口变体已删除。
    let transfers = vec![sleepy_core::prefs::holiday::HolidayTransferEntry {
        source_date: NaiveDate::from_ymd_opt(2026, 9, 28).unwrap(),
        target_date: NaiveDate::from_ymd_opt(2026, 10, 3).unwrap(),
        segment_id: "holiday".into(),
    }];
    let payload = share_payload(
        ShareFormat::Ics,
        &table(),
        &courses(),
        &transfers,
        local_now(),
        utc_now(),
        None,
    )
    .expect("G5 接真后非空 transfers 必须成功导出");
    let SharePayload::File { mime, content, .. } = payload else {
        panic!("ICS 入口应为文件载荷");
    };
    assert_eq!(mime, "text/calendar");
    assert!(content.contains("BEGIN:VCALENDAR"), "ICS 正文: {content}");
    // 其余入口基线不传 transfers, 非空也不受影响。
    let native = share_payload(
        ShareFormat::Native,
        &table(),
        &courses(),
        &transfers,
        local_now(),
        utc_now(),
        None,
    );
    assert!(native.is_ok(), "transfers 只归 ICS 入口消费");
}

// ===== 文件名时间戳(:631-632) =====

#[test]
#[allow(non_snake_case)]
fn stamp_formats_injected_local_time_as_yyyyMMdd_HHmmss() {
    assert_eq!("20261213_040506", share_stamp(local_now()));
    assert_eq!(
        "sleepy_Term_19700101_000000.json",
        share_file_name(
            "Term",
            &share_stamp(
                NaiveDate::from_ymd_opt(1970, 1, 1)
                    .unwrap()
                    .and_hms_opt(0, 0, 0)
                    .unwrap()
            ),
            "json"
        )
    );
}
