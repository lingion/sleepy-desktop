//! ScheduleExporter.kt(b356e2349, 223 行)导出侧对位:
//! exportWakeUpJson / exportWakeUpShareText / exportIcs(transfers 空路径)。
//! Issue55OwnTimeRoundTripTest(103 行)+ Issue55IcsOwnTimeRoundTripTest(82 行)全量对位。
//! kotlinx prettyPrint = 4 空格缩进 + ": " 分隔; 键序独立字面量锁。

use chrono::{TimeZone, Utc};
use sleepy_core::format::schedule_exporter;
use sleepy_core::format::schedule_parser;
use sleepy_core::model::{Course, TimeTable};

fn table55() -> TimeTable {
    TimeTable {
        id: 1,
        name: "Test55".into(),
        start_date: "2026-09-07".into(),
        max_week: 20,
        nodes_per_day: 12,
        time_json: r#"[{"node":1,"start":"08:00","end":"08:45"},{"node":12,"start":"21:45","end":"22:30"}]"#.into(),
        color: "#FF6750A4".into(),
        is_default: true,
        ..TimeTable::default()
    }
}

fn own_time_course() -> Course {
    Course {
        id: 0,
        group_id: String::new(),
        table_id: 1,
        course_name: "OwnTimeCourse".into(),
        teacher: "Prof X".into(),
        room: "B201".into(),
        day: 2,
        start_node: 11,
        step: 2,
        start_week: 1,
        end_week: 16,
        week_type: 0,
        color: "#FF6750A4".into(),
        own_time: true,
        start_time: "20:50".into(),
        end_time: "22:00".into(),
        ..Course::default()
    }
}

fn stamp() -> chrono::DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 9, 22, 3, 4, 5).unwrap()
}

/// 测试本地 URL 解码(+ → 空格, %XX UTF-8), 不依赖实现私有函数。
fn url_decode(s: &str) -> String {
    let bytes: Vec<u8> = {
        let src: Vec<u8> = s
            .bytes()
            .map(|b| if b == b'+' { b' ' } else { b })
            .collect();
        let mut out = Vec::new();
        let mut i = 0;
        while i < src.len() {
            if src[i] == b'%' && i + 2 < src.len() {
                let hex = std::str::from_utf8(&src[i + 1..i + 3]).unwrap();
                out.push(u8::from_str_radix(hex, 16).unwrap());
                i += 3;
            } else {
                out.push(src[i]);
                i += 1;
            }
        }
        out
    };
    String::from_utf8(bytes).unwrap()
}

fn extract_course_detail_json(exported: &str) -> String {
    let key = "courseDetailJson\":";
    let at = exported.find(key).expect("导出里找不到 courseDetailJson");
    let rest = &exported[at + key.len()..];
    let open = rest.find('"').unwrap();
    let close = rest[open + 1..].find('"').unwrap() + open + 1;
    rest[open + 1..close].to_string()
}

// ---- exportWakeUpJson ----

#[test]
fn wakeup_json_exact_pretty_output_locks_indent_order_and_conditionals() {
    let exported = schedule_exporter::export_wakeup_json(&table55(), &[own_time_course()]);
    let expected = "{\n    \"name\": \"Test55\",\n    \"startDate\": \"2026-09-07\",\n    \"tableInfo\": {\n        \"name\": \"Test55\",\n        \"startDate\": \"2026-09-07\",\n        \"maxWeek\": 20,\n        \"nodesPerDay\": 12,\n        \"time\": \"[{\\\"node\\\":1,\\\"start\\\":\\\"08:00\\\",\\\"end\\\":\\\"08:45\\\"},{\\\"node\\\":12,\\\"start\\\":\\\"21:45\\\",\\\"end\\\":\\\"22:30\\\"}]\",\n        \"importSourceJson\": \"\",\n        \"jwSchoolSourceJson\": \"\"\n    },\n    \"courses\": [\n        {\n            \"name\": \"OwnTimeCourse\",\n            \"teacher\": \"Prof X\",\n            \"position\": \"B201\",\n            \"day\": 2,\n            \"startNode\": 11,\n            \"step\": 2,\n            \"startWeek\": 1,\n            \"endWeek\": 16,\n            \"type\": 0,\n            \"color\": \"#FF6750A4\",\n            \"startTime\": \"20:50\",\n            \"endTime\": \"22:00\"\n        }\n    ]\n}";
    assert_eq!(expected, exported);
}

#[test]
fn wakeup_json_own_time_course_writes_start_end_time() {
    let exported = schedule_exporter::export_wakeup_json(&table55(), &[own_time_course()]);
    assert!(exported.contains("\"startTime\": \"20:50\""));
    assert!(exported.contains("\"endTime\": \"22:00\""));
}

#[test]
fn wakeup_json_omits_blank_selected_weeks_null_fixed_date_and_inactive_own_time() {
    let mut c = own_time_course();
    c.own_time = false; // 时间字段仍在但 ownTime=false → 不写(issue#55 条件三连)
    let exported = schedule_exporter::export_wakeup_json(&table55(), &[c]);
    let courses_seg = &exported[exported.find("\"courses\"").unwrap()..];
    assert!(!courses_seg.contains("\"selectedWeeks\""));
    assert!(!courses_seg.contains("\"fixedDate\""));
    assert!(!courses_seg.contains("\"startTime\""));
    assert!(!courses_seg.contains("\"endTime\""));
}

#[test]
fn wakeup_json_selected_weeks_and_fixed_date_positioned_before_color() {
    let mut c = own_time_course();
    c.selected_weeks = "1,3,5".into();
    c.fixed_date = Some("2026-10-01".into());
    let exported = schedule_exporter::export_wakeup_json(&table55(), &[c]);
    let type_at = exported.find("\"type\"").unwrap();
    let weeks_at = exported.find("\"selectedWeeks\"").unwrap();
    let fixed_at = exported.find("\"fixedDate\"").unwrap();
    let color_at = exported.find("\"color\"").unwrap();
    let start_at = exported.find("\"startTime\"").unwrap();
    assert!(
        type_at < weeks_at && weeks_at < fixed_at && fixed_at < color_at && color_at < start_at
    );
}

#[test]
fn wakeup_json_round_trip_preserves_own_time() {
    let exported = schedule_exporter::export_wakeup_json(&table55(), &[own_time_course()]);
    let parsed = schedule_parser::parse(&exported, 999, "#FF6750A4").unwrap();
    assert_eq!(1, parsed.courses.len());
    let c = &parsed.courses[0];
    assert!(c.own_time);
    assert_eq!("20:50", c.start_time);
    assert_eq!("22:00", c.end_time);
    assert_eq!(11, c.start_node);
    assert_eq!(2, c.step);
}

// ---- exportWakeUpShareText ----

#[test]
fn share_text_decoded_contains_own_time_fields() {
    let exported = schedule_exporter::export_wakeup_share_text(&table55(), &[own_time_course()]);
    let decoded = url_decode(&extract_course_detail_json(&exported));
    assert!(
        decoded.contains("\"startTime\": \"20:50\""),
        "解码后必须含 startTime: {decoded}"
    );
    assert!(decoded.contains("\"endTime\": \"22:00\""));
}

#[test]
fn share_text_prefix_and_root_key_order() {
    let exported = schedule_exporter::export_wakeup_share_text(&table55(), &[own_time_course()]);
    assert!(exported.starts_with("【来自Sleepy】\n课程分享：\n\n"));
    let name_at = exported.find("\"name\"").unwrap();
    let start_at = exported.find("\"startDate\"").unwrap();
    let detail_at = exported.find("\"courseDetailJson\"").unwrap();
    let table_at = exported.find("\"tableInfo\"").unwrap();
    assert!(name_at < start_at && start_at < detail_at && detail_at < table_at);
    let import_at = exported.find("\"importSourceJson\"").unwrap();
    let jw_at = exported.find("\"jwSchoolSourceJson\"").unwrap();
    assert!(table_at < import_at && import_at < jw_at);
    // 分享文本 tableInfo 只有来源两键, 不带 maxWeek/time
    let table_seg = &exported[table_at..];
    assert!(!table_seg.contains("\"maxWeek\""));
    assert!(!table_seg.contains("\"time\""));
}

#[test]
fn share_text_java_url_encoder_keeps_star_and_encodes_tilde() {
    // Java URLEncoder 保留 a-zA-Z0-9 . - * _ , 空格→+; 与 android_quote(保留~, *转义)不同
    let mut c = own_time_course();
    c.course_name = "A*B~C D".into();
    let exported = schedule_exporter::export_wakeup_share_text(&table55(), &[c]);
    let encoded = extract_course_detail_json(&exported);
    assert!(encoded.contains("A*B%7EC+D"), "got: {encoded}");
    assert_eq!("A*B~C D", {
        let decoded = url_decode(&encoded);
        let at = decoded.find("\"name\": \"").unwrap() + 9;
        let end = decoded[at..].find('"').unwrap() + at;
        decoded[at..end].to_string()
    });
}

#[test]
fn share_text_round_trip_preserves_own_time() {
    let exported = schedule_exporter::export_wakeup_share_text(&table55(), &[own_time_course()]);
    let parsed = schedule_parser::parse(&exported, 999, "#FF6750A4").unwrap();
    assert_eq!(1, parsed.courses.len());
    let c = &parsed.courses[0];
    assert!(c.own_time);
    assert_eq!("20:50", c.start_time);
    assert_eq!("22:00", c.end_time);
}

// ---- exportIcs ----

fn table55_ics() -> TimeTable {
    TimeTable {
        name: "Test55Ics".into(),
        time_json: r#"[{"node":1,"start":"08:00","end":"08:45"},{"node":11,"start":"20:50","end":"21:35"},{"node":12,"start":"21:45","end":"22:30"}]"#.into(),
        ..table55()
    }
}

#[test]
fn ics_exact_output_locks_header_uid_rrule_and_description() {
    let exported =
        schedule_exporter::export_ics_at(&table55_ics(), &[own_time_course()], stamp()).unwrap();
    let expected = "BEGIN:VCALENDAR\nVERSION:2.0\nPRODID:-//Sleepy//课程表//ZH\nCALSCALE:GREGORIAN\nMETHOD:PUBLISH\nX-WR-CALNAME:Test55Ics\nBEGIN:VEVENT\nUID:0--1295016626@sleepy\nDTSTAMP:20260922T030405Z\nDTSTART:20260908T205000\nDTEND:20260908T220000\nRRULE:FREQ=WEEKLY;BYDAY=TU;UNTIL=20261222T235959Z\nSUMMARY:OwnTimeCourse\nLOCATION:B201\nDESCRIPTION:第11 - 12节\\nB201\\nProf X\\n20:50-22:00\nEND:VEVENT\nEND:VCALENDAR\n";
    assert_eq!(expected, exported);
}

#[test]
fn ics_round_trip_preserves_own_time_and_node_span() {
    let exported =
        schedule_exporter::export_ics_at(&table55_ics(), &[own_time_course()], stamp()).unwrap();
    assert!(exported.contains("20:50-22:00"), "DESCRIPTION 必须含时间行");
    let parsed = schedule_parser::parse(&exported, 999, "#FF6750A4").unwrap();
    assert_eq!(1, parsed.courses.len());
    let c = &parsed.courses[0];
    assert!(c.own_time);
    assert_eq!("20:50", c.start_time);
    assert_eq!("22:00", c.end_time);
    assert_eq!(11, c.start_node);
    assert_eq!(2, c.step);
}

#[test]
fn ics_odd_type_picks_first_actual_week_and_interval_2() {
    let mut c = own_time_course();
    c.own_time = false;
    c.week_type = 1; // 单周, startWeek=1(奇) → 首周 1
    let out = schedule_exporter::export_ics_at(&table55_ics(), &[c.clone()], stamp()).unwrap();
    assert!(out.contains("DTSTART:20260908T"));
    assert!(out.contains(";INTERVAL=2;UNTIL="));
    c.start_week = 2; // 单周 startWeek=2(偶) → 首周 3
    let out = schedule_exporter::export_ics_at(&table55_ics(), &[c.clone()], stamp()).unwrap();
    assert!(
        out.contains("DTSTART:20260922T"),
        "week3 周二 = 09-22: {out}"
    );
    c.week_type = 2; // 双周 startWeek=2(偶) → 首周 2
    let out = schedule_exporter::export_ics_at(&table55_ics(), &[c.clone()], stamp()).unwrap();
    assert!(out.contains("DTSTART:20260915T"));
    c.start_week = 15;
    c.end_week = 15; // 双周 startWeek=15(奇) → 首周 16 > endWeek → 整课跳过
    let out = schedule_exporter::export_ics_at(&table55_ics(), &[c], stamp()).unwrap();
    assert!(!out.contains("BEGIN:VEVENT"));
}

#[test]
fn ics_fixed_date_is_single_event_without_rrule_and_uid_suffix() {
    let mut c = own_time_course();
    c.fixed_date = Some("2026-10-01".into());
    let out = schedule_exporter::export_ics_at(&table55_ics(), &[c], stamp()).unwrap();
    assert!(out.contains("UID:0--1295016626-2026-10-01@sleepy"));
    assert!(out.contains("DTSTART:20261001T205000"));
    assert!(out.contains("DTEND:20261001T220000"));
    assert!(!out.contains("RRULE"));
}

#[test]
fn ics_node_time_lookup_and_defaults_when_out_of_range() {
    let mut c = own_time_course();
    c.own_time = false;
    c.start_node = 1;
    c.step = 1;
    let out = schedule_exporter::export_ics_at(&table55_ics(), &[c.clone()], stamp()).unwrap();
    assert!(out.contains("DTSTART:20260908T080000"));
    assert!(out.contains("DTEND:20260908T084500"));
    c.start_node = 5; // 作息表只有 1/11/12 三行, 下标 4 越界 → 双默认
    let out = schedule_exporter::export_ics_at(&table55_ics(), &[c], stamp()).unwrap();
    assert!(out.contains("DTSTART:20260908T080000"));
    assert!(out.contains("DTEND:20260908T090000"));
}

#[test]
fn ics_non_monday_start_date_normalized_to_monday() {
    let mut t = table55_ics();
    t.start_date = "2026-09-09".into(); // 周三 → 归周一 09-07
    let out = schedule_exporter::export_ics_at(&t, &[own_time_course()], stamp()).unwrap();
    assert!(out.contains("DTSTART:20260908T205000"));
}

#[test]
fn ics_compact_time_only_pads_length_4() {
    let mut c = own_time_course();
    c.start_time = "8:50".into(); // 去冒号 "850" 长度 3 → 原样(基线怪癖保留)
    let out = schedule_exporter::export_ics_at(&table55_ics(), &[c], stamp()).unwrap();
    assert!(out.contains("DTSTART:20260908T850\n"));
    assert!(out.contains("DTEND:20260908T220000"));
}

#[test]
fn ics_escapes_summary_and_omits_blank_room_teacher_lines() {
    let mut c = own_time_course();
    c.course_name = "A,B;C\\D\nE".into();
    c.room = String::new();
    c.teacher = String::new();
    c.own_time = false;
    let out = schedule_exporter::export_ics_at(&table55_ics(), &[c], stamp()).unwrap();
    assert!(out.contains("SUMMARY:A\\,B\\;C\\\\D\\nE"));
    assert!(!out.contains("LOCATION:"));
    assert!(
        out.contains("DESCRIPTION:第11 - 12节\n"),
        "空教室空教师 → 只剩节次行: {out}"
    );
}

#[test]
fn ics_dtstamp_whole_minute_double_z_quirk_preserved() {
    // 基线怪癖: Java ZonedDateTime.toString 整分(秒=0 纳秒=0)省略秒段 →
    // strip 后 "20260922T0000Z" 仅 14 位, take(15) 保留尾 Z, 再追加 Z → 双 Z。
    // 1:1 移植保留(ScheduleExporter.kt:172)。
    let whole = Utc.with_ymd_and_hms(2026, 9, 22, 0, 0, 0).unwrap();
    let out =
        schedule_exporter::export_ics_at(&table55_ics(), &[own_time_course()], whole).unwrap();
    assert!(out.contains("DTSTAMP:20260922T0000ZZ\n"), "got: {out}");
}

#[test]
fn ics_invalid_start_date_is_error() {
    let mut t = table55_ics();
    t.start_date = "不是日期".into();
    assert!(schedule_exporter::export_ics_at(&t, &[own_time_course()], stamp()).is_err());
}

#[test]
fn ics_malformed_time_json_falls_back_to_defaults() {
    let mut t = table55_ics();
    t.time_json = "{不是数组}".into();
    let mut c = own_time_course();
    c.own_time = false;
    let out = schedule_exporter::export_ics_at(&t, &[c], stamp()).unwrap();
    assert!(out.contains("DTSTART:20260908T080000"));
    assert!(out.contains("DTEND:20260908T090000"));
}
// ---- G5: ICS 非空 transfers 调休导出(verify-1 甲栏 G5) ----
// 基线 ScheduleExporter.kt:113 exportIcs(..., transfers = emptyList());
// :121-126 transfers 非空走 CourseOccurrences.dates 逐日 × coursesForDate 投影,
// 每行 copy(fixedDate = date) → :175-177 fixedDate 单事件(无 RRULE),
// UID 追加 -{fixedDate} 后缀。

use chrono::NaiveDate;
use sleepy_core::prefs::holiday::HolidayTransferEntry;

#[test]
fn ics_transfers_export_holiday_omitted_and_target_date_single_events() {
    // 学期周一 2026-09-07, maxWeek=20; 课程 OwnTimeCourse 每周二(day=2)。
    // 调休: 2026-09-08(第 1 周二, 放假) 的课调到 2026-09-13(周日, 补班)。
    let transfers = vec![HolidayTransferEntry {
        source_date: NaiveDate::from_ymd_opt(2026, 9, 8).unwrap(),
        target_date: NaiveDate::from_ymd_opt(2026, 9, 13).unwrap(),
        segment_id: "h".into(),
    }];
    let out = schedule_exporter::export_ics_at_with_transfers(
        &table55_ics(),
        &[own_time_course()],
        &transfers,
        stamp(),
    )
    .unwrap();

    // 逐日投影: 每周二一节课, 全学期 16 周(type=0 每周)共 16 次, 无 RRULE。
    assert_eq!(
        16,
        out.matches("BEGIN:VEVENT").count(),
        "每个实际发生日一条单事件"
    );
    assert!(!out.contains("RRULE"), "fixedDate 单事件路径不写 RRULE");
    // 放假日 09-08 被调走 → 无该日事件(coursesForDate 当天为空)。
    assert!(
        !out.contains("DTSTART:20260908T"),
        "放假源日无课(基线 courseDateForDate 命中 source → None)"
    );
    // 补班日 09-13 上周二的课: 单事件 + UID 带 fixedDate 后缀。
    assert!(
        out.contains("DTSTART:20260913T205000"),
        "补班日事件落在目标日"
    );
    assert!(
        out.contains("UID:0--1295016626-2026-09-13@sleepy"),
        "UID 追加 fixedDate 后缀"
    );
    // 其余周二照常(第 2 周二 09-15)。
    assert!(out.contains("DTSTART:20260915T205000"));
    assert!(out.contains("UID:0--1295016626-2026-09-15@sleepy"));
    // 空 transfers 走原主路径(RRULE), 与本分支不混。
    let plain = schedule_exporter::export_ics_at_with_transfers(
        &table55_ics(),
        &[own_time_course()],
        &[],
        stamp(),
    )
    .unwrap();
    assert!(plain.contains("RRULE:FREQ=WEEKLY"));
    assert_eq!(1, plain.matches("BEGIN:VEVENT").count());
}

#[test]
fn occurrence_dates_coalesce_semester_days_and_transfer_targets() {
    let mut t = table55_ics();
    t.max_week = 2;
    let transfers = vec![HolidayTransferEntry {
        source_date: NaiveDate::from_ymd_opt(2026, 9, 8).unwrap(),
        // 目标日在学期外(第 3 周周日 2026-09-27): 基线 dates 仍并入。
        target_date: NaiveDate::from_ymd_opt(2026, 9, 27).unwrap(),
        segment_id: "h".into(),
    }];
    let dates = sleepy_core::course_occurrence::occurrence_dates(&t, &transfers);
    assert_eq!(2 * 7 + 1, dates.len(), "14 个学期日 + 1 个学期外补班日");
    assert_eq!(NaiveDate::from_ymd_opt(2026, 9, 7).unwrap(), dates[0]);
    assert!(dates.contains(&NaiveDate::from_ymd_opt(2026, 9, 27).unwrap()));
    // 目标日与学期日重合时去重。
    let in_semester = vec![HolidayTransferEntry {
        source_date: NaiveDate::from_ymd_opt(2026, 9, 8).unwrap(),
        target_date: NaiveDate::from_ymd_opt(2026, 9, 13).unwrap(),
        segment_id: "h".into(),
    }];
    let dates = sleepy_core::course_occurrence::occurrence_dates(&t, &in_semester);
    assert_eq!(14, dates.len());
}
