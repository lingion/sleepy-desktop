//! desktop-1 汇总通知议程契约:
//! - DailyScheduleSummaryTest.kt 6 条 + DailyAgendaTest.kt 13 条逐条移植。
//! - LoadedDailyAgenda 抑制语义 (DailyAgendaLoader.kt:24: enabled 非空而 active 全空 → suppressed)。
//!   中文兜底串来自基线 strings.xml :900-906 :1222-1233, 文案逐字。

use chrono::{NaiveDate, NaiveTime};
use sleepy_app::desktop::agenda::{
    build_daily_agenda, build_daily_schedule_summary, daily_notification_lifetime_ms,
    notification_source_labels, DailyTableCourses,
};
use sleepy_core::model::{Course, TimeTable};

fn date() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 10, 14).unwrap()
}

fn t(h: u32, m: u32) -> NaiveTime {
    NaiveTime::from_hms_opt(h, m, 0).unwrap()
}

fn summary_table(id: i64, name: &str, first: &str) -> TimeTable {
    TimeTable {
        id,
        name: name.into(),
        start_date: "2026-09-01".into(),
        time_json: format!(
            r#"[{{"node":1,"start":"{first}","end":"10:00"}},{{"node":2,"start":"14:00","end":"15:00"}}]"#
        ),
        ..TimeTable::default()
    }
}

fn summary_course(id: i64, table_id: i64, node: i32, custom: Option<&str>) -> Course {
    Course {
        id,
        table_id,
        group_id: format!("g{id}"),
        course_name: format!("课{id}"),
        room: "101".into(),
        day: 1,
        start_node: node,
        step: 1,
        start_week: 1,
        end_week: 20,
        week_type: 0,
        own_time: custom.is_some(),
        start_time: custom.unwrap_or("").into(),
        ..Course::default()
    }
}

fn wrap(table: TimeTable, courses: Vec<Course>) -> DailyTableCourses {
    DailyTableCourses { table, courses }
}

#[test]
fn interleaved_tables_are_sorted_by_actual_time_rather_than_table_or_node() {
    let s = build_daily_schedule_summary(&[
        wrap(
            summary_table(1, "主课表", "08:00"),
            vec![summary_course(1, 1, 1, None), summary_course(3, 1, 2, None)],
        ),
        wrap(
            summary_table(2, "辅修", "09:00"),
            vec![summary_course(2, 2, 1, None)],
        ),
    ]);
    assert_eq!(
        vec![1, 2, 3],
        s.entries.iter().map(|e| e.course.id).collect::<Vec<_>>()
    );
    assert_eq!(
        vec!["主课表", "辅修", "主课表"],
        s.entries
            .iter()
            .map(|e| e.table.name.as_str())
            .collect::<Vec<_>>()
    );
    assert_eq!(
        vec![Some(t(8, 0)), Some(t(9, 0)), Some(t(14, 0))],
        s.entries.iter().map(|e| e.start_time).collect::<Vec<_>>()
    );
}

#[test]
fn source_is_preserved_when_only_one_of_multiple_tables_has_courses() {
    let mut c = summary_course(2, 2, 1, None);
    c.room = "".into();
    let source = summary_table(2, "辅修", "08:00");
    let s = build_daily_schedule_summary(&[
        wrap(summary_table(1, "主课表", "08:00"), vec![]),
        wrap(source.clone(), vec![c]),
    ]);
    assert_eq!(source, s.entries[0].table);
    assert_eq!("", s.entries[0].course.room);
}

#[test]
fn single_table_chooses_actual_first_course() {
    let s = build_daily_schedule_summary(&[wrap(
        summary_table(1, "主课表", "08:00"),
        vec![summary_course(2, 1, 2, None), summary_course(1, 1, 1, None)],
    )]);
    assert_eq!(1, s.entries[0].course.id);
    assert_eq!(Some(t(8, 0)), s.entries[0].start_time);
}

#[test]
fn custom_start_overrides_node_and_missing_times_are_kept_at_the_end() {
    let s = build_daily_schedule_summary(&[wrap(
        summary_table(1, "主课表", "08:00"),
        vec![
            summary_course(1, 1, 99, None),
            summary_course(2, 1, 1, None),
            summary_course(3, 1, 2, Some("07:30")),
            summary_course(4, 1, 1, Some("bad-time")),
            summary_course(5, 1, 99, Some("23:59")),
        ],
    )]);
    assert_eq!(
        vec![3, 2, 5, 1, 4],
        s.entries.iter().map(|e| e.course.id).collect::<Vec<_>>()
    );
    assert_eq!(Some(t(7, 30)), s.entries[0].start_time);
    assert_eq!(None, s.entries[3].start_time);
    assert_eq!(None, s.entries[4].start_time);
}

#[test]
fn invalid_time_table_does_not_hide_courses_or_prevent_custom_times_from_sorting() {
    let mut tbl = summary_table(1, "主课表", "08:00");
    tbl.time_json = "invalid".into();
    let s = build_daily_schedule_summary(&[wrap(
        tbl,
        vec![
            summary_course(1, 1, 1, None),
            summary_course(2, 1, 2, Some("09:15")),
        ],
    )]);
    assert_eq!(
        vec![2, 1],
        s.entries.iter().map(|e| e.course.id).collect::<Vec<_>>()
    );
    assert_eq!(2, s.entries.len());
}

#[test]
fn no_courses_returns_empty_summary() {
    let s = build_daily_schedule_summary(&[
        wrap(summary_table(1, "主课表", "08:00"), vec![]),
        wrap(summary_table(2, "辅修", "08:00"), vec![]),
    ]);
    assert!(s.entries.is_empty());
}

// ==================== DailyAgendaTest.kt ====================

fn entry_with(
    id: i64,
    table_id: i64,
    start: &str,
    end: &str,
    teacher: &str,
    room: &str,
) -> DailyTableCourses {
    wrap(
        TimeTable {
            id: table_id,
            name: format!("Table {table_id}"),
            start_date: "2026-09-01".into(),
            ..TimeTable::default()
        },
        vec![Course {
            id,
            table_id,
            group_id: format!("g{id}"),
            course_name: "Math".into(),
            day: 1,
            start_node: 1,
            step: 1,
            start_week: 1,
            end_week: 20,
            week_type: 0,
            teacher: teacher.into(),
            room: room.into(),
            own_time: true,
            start_time: start.into(),
            end_time: end.into(),
            ..Course::default()
        }],
    )
}

fn entry(id: i64) -> DailyTableCourses {
    entry_with(id, id, "08:00", "09:00", "A", "101")
}

#[test]
fn agenda_rows_preserve_seconds_and_match_local_time_fraction_widths() {
    for (start, end, expected) in [
        ("08:00:30", "09:00:45", "08:00:30–09:00:45"),
        ("08:00:00", "09:00:00", "08:00–09:00"),
        ("08:00:00.1", "09:00", "08:00:00.100–09:00"),
        ("08:00:30.000001", "09:00", "08:00:30.000001–09:00"),
        ("08:00:30.000000001", "09:00", "08:00:30.000000001–09:00"),
    ] {
        let a = agenda(&[entry_with(1, 1, start, end, "A", "101")]);
        assert_eq!(a.items[0].time_text("unknown"), expected);
        let row = sleepy_app::screens::today::model::agenda_item_row(&a.items[0]);
        assert_eq!(row.time_text, expected);
    }
}

fn agenda(tables: &[DailyTableCourses]) -> sleepy_app::desktop::agenda::DailyAgenda {
    let summary = build_daily_schedule_summary(tables);
    let sources: Vec<TimeTable> = tables.iter().map(|t| t.table.clone()).collect();
    build_daily_agenda(date(), &summary, &sources)
}

#[test]
fn duplicate_across_tables_retains_every_source_and_counts_once() {
    let r = agenda(&[entry(1), entry(2), entry(3)]);
    assert_eq!(1, r.items.len());
    assert_eq!(3, r.table_count());
    assert_eq!(
        vec![1, 2, 3],
        r.items[0]
            .sources
            .iter()
            .map(|s| s.table.id)
            .collect::<Vec<_>>()
    );
    assert_eq!(date(), r.date);
}

#[test]
fn differences_and_unknown_fields_remain_separate() {
    let r = agenda(&[
        entry(1),
        entry_with(2, 2, "08:00", "09:10", "A", "101"),
        entry_with(3, 3, "08:00", "09:00", "B", "101"),
        entry_with(4, 4, "08:00", "09:00", "A", "102"),
        entry_with(5, 5, "08:00", "", "A", "101"),
        entry_with(6, 6, "08:00", "", "A", "101"),
        entry_with(7, 7, "bad", "09:00", "A", "101"),
        entry_with(8, 8, "bad", "09:00", "A", "101"),
        entry_with(9, 9, "08:00", "09:00", "A", ""),
        entry_with(10, 10, "08:00", "09:00", "A", ""),
    ]);
    assert_eq!(10, r.items.len());
}

#[test]
fn same_table_occurrences_are_never_collapsed() {
    assert_eq!(
        2,
        agenda(&[
            entry_with(1, 1, "08:00", "09:00", "A", "101"),
            entry_with(2, 1, "08:00", "09:00", "A", "101")
        ])
        .items
        .len()
    );
}

#[test]
fn same_name_at_different_times_remains_two_courses_in_time_order() {
    let r = agenda(&[entry_with(1, 1, "14:00", "15:00", "A", "101"), entry(2)]);
    assert_eq!(
        vec![2, 1],
        r.items
            .iter()
            .map(|i| i.first().course.id)
            .collect::<Vec<_>>()
    );
}

#[test]
fn invalid_intervals_never_merge() {
    assert_eq!(
        2,
        agenda(&[
            entry_with(1, 1, "08:00", "07:00", "A", "101"),
            entry_with(2, 2, "08:00", "07:00", "A", "101")
        ])
        .items
        .len()
    );
}

#[test]
fn bounded_preview_reports_exact_hidden_count_including_single_table() {
    let courses: Vec<Course> = (1..=9)
        .map(|i| entry_with(i, 1, "08:00", "09:00", "A", "101").courses[0].clone())
        .collect();
    let r = agenda(&[wrap(entry(1).table, courses)]);
    assert_eq!(6, r.preview(6).0.len());
    assert_eq!(3, r.preview(6).1);
    assert_eq!(9, r.items.len());
    assert_eq!(0, agenda(&[]).preview(6).1);
}

#[test]
fn period_and_custom_times_can_describe_same_occurrence() {
    let mut period = entry(1);
    period.table.time_json = r#"[{"node":1,"start":"08:00","end":"09:00"}]"#.into();
    period.courses[0].own_time = false;
    assert_eq!(1, agenda(&[period, entry(2)]).items.len());
}

#[test]
fn single_table_notification_shows_only_actionable_fields() {
    let r = agenda(&[entry(1)]);
    let labels = r.notification_sources("Unnamed");
    assert_eq!(
        "08:00 · Math · 101",
        r.items[0].notification_line("Unknown", "Unknown", &labels)
    );
    assert_eq!("08:00–09:00", r.items[0].time_text("Unknown"));
}

// Android b356e2349 DailyAgenda.kt:13-19 插值 java.time.LocalTime, 不是
// 原始输入文本: 零秒省略, 非零秒保留, 小数秒按 3/6/9 位规范化。
#[test]
fn agenda_time_text_preserves_android_seconds_and_fraction_precision() {
    for (start, end, expected) in [
        ("08:00:00", "09:00:00", "08:00–09:00"),
        ("08:00:30", "09:00:45", "08:00:30–09:00:45"),
        ("08:00:00.1", "09:00:00.01", "08:00:00.100–09:00:00.010"),
        ("08:00:30.000001", "09:00:00", "08:00:30.000001–09:00"),
        ("08:00:00.000000001", "09:00:00", "08:00:00.000000001–09:00"),
        ("08:00:00.000", "09:00:00.000", "08:00–09:00"),
    ] {
        let r = agenda(&[entry_with(1, 1, start, end, "A", "101")]);
        assert_eq!(r.items[0].time_text("Unknown"), expected, "{start}–{end}");
    }
}

#[test]
fn notification_line_uses_android_local_time_including_seconds() {
    for (start, expected) in [
        ("08:00:00", "08:00 · Math · 101"),
        ("08:00:30", "08:00:30 · Math · 101"),
        ("08:00:00.1", "08:00:00.100 · Math · 101"),
        ("08:00:30.000001", "08:00:30.000001 · Math · 101"),
        ("08:00:00.000000001", "08:00:00.000000001 · Math · 101"),
        ("08:00:00.000", "08:00 · Math · 101"),
    ] {
        let r = agenda(&[entry_with(1, 1, start, "09:00", "A", "101")]);
        let labels = r.notification_sources("Unnamed");
        assert_eq!(
            r.items[0].notification_line("Unknown", "Unknown", &labels),
            expected,
            "{start}"
        );
    }
}

#[test]
fn enabled_empty_table_keeps_attribution_but_does_not_inflate_contributing_count() {
    let r = agenda(&[entry(1), wrap(entry(2).table, vec![])]);
    assert_eq!(1, r.table_count());
    let labels = r.notification_sources("Unnamed");
    assert_eq!(
        "08:00 · Math · 101〔Table 1〕",
        r.items[0].notification_line("Unknown", "Unknown", &labels)
    );
}

#[test]
fn merged_notification_keeps_every_source() {
    let r = agenda(&[entry(1), entry(2)]);
    let labels = r.notification_sources("Unnamed");
    assert_eq!(
        "08:00 · Math · 101〔Table 1／Table 2〕",
        r.items[0].notification_line("Unknown", "Unknown", &labels)
    );
}

#[test]
fn duplicate_and_blank_table_names_remain_distinguishable() {
    let mut a = entry(1).table;
    a.name = "  ".into();
    let mut b = entry(2).table;
    b.name = "".into();
    let labels = notification_source_labels(&[a.clone(), b.clone()], "Unnamed");
    assert_eq!(Some(&"Unnamed #1".to_string()), labels.get(&1));
    assert_eq!(Some(&"Unnamed #2".to_string()), labels.get(&2));
    a.name = "主修".into();
    b.name = "主修".into();
    let labels2 = notification_source_labels(&[a, b], "Unnamed");
    assert_eq!(Some(&"主修 #1".to_string()), labels2.get(&1));
    assert_eq!(Some(&"主修 #2".to_string()), labels2.get(&2));
}

#[test]
fn long_similar_source_names_and_course_qualifiers_are_not_truncated() {
    let mut a = entry(1);
    a.table.name = "2026秋季学期主修".into();
    a.courses[0].course_name = "大学物理实验Ⅱ".into();
    let mut b = entry(2);
    b.table.name = "2026秋季学期辅修".into();
    b.courses.clear();
    let r = agenda(&[a, b]);
    let labels = r.notification_sources("Unnamed");
    assert_eq!(
        "08:00 · 大学物理实验Ⅱ · 101〔2026秋季学期主修〕",
        r.items[0].notification_line("Unknown", "Unknown", &labels)
    );
}

#[test]
fn malformed_time_and_blank_room_use_visible_fallbacks() {
    let r = agenda(&[entry_with(1, 1, "bad", "09:00", "A", "")]);
    let labels = std::collections::BTreeMap::new();
    assert_eq!(
        "时间待定 · Math · 地点待定",
        r.items[0].notification_line("时间待定", "地点待定", &labels)
    );
}

#[test]
fn generated_suffix_cannot_collide_with_user_name() {
    let mut a = entry(1).table;
    a.name = "主修".into();
    let mut b = entry(2).table;
    b.name = "主修".into();
    let mut c = entry(3).table;
    c.name = "主修 #1".into();
    let labels = notification_source_labels(&[a, b, c], "Unnamed");
    let values: std::collections::BTreeSet<_> = labels.values().collect();
    assert_eq!(3, values.len());
}

#[test]
fn long_source_labels_preserve_ends_and_disambiguate_omitted_middle() {
    let mut a = entry(1).table;
    a.name = "2026秋季学期甲乙丙丁戊己庚辛壬癸主修".into();
    let mut b = entry(2).table;
    b.name = "2026秋季学期不同中间内容庚辛壬癸主修".into();
    let labels = notification_source_labels(&[a.clone(), b.clone()], "Unnamed");
    assert_eq!(
        2,
        labels
            .values()
            .collect::<std::collections::BTreeSet<_>>()
            .len()
    );
    assert!(labels[&1].starts_with("2026秋季学期"));
    assert!(labels[&1].contains("主修"));
    assert!(labels[&1].contains('…'));
    a.name = "😀".repeat(20);
    let shortened = notification_source_labels(&[a, b], "Unnamed")[&1].clone();
    assert_eq!(16, shortened.chars().count());
}

// ==================== Fix round 1 M2: isNotBlank/trim 走 Kotlin 口径 (JDK oracle 实证) ====================

#[test]
fn figure_space_only_room_is_blank_and_blocks_merge_identity() {
    // JDK oracle: isBlank(U+2007)=true → room 判空白 → 无 Identity 不合并。
    // Rust trim 不剥 U+2007 → 曾误判非空白参与合并。
    let r = agenda(&[
        entry_with(1, 1, "08:00", "09:00", "A", "\u{2007}"),
        entry_with(2, 2, "08:00", "09:00", "A", "\u{2007}"),
    ]);
    assert_eq!(2, r.items.len());
}

#[test]
fn nel_only_room_is_non_blank_and_still_merges_across_tables() {
    // JDK oracle: isBlank(U+0085)=false → room 非空白参与 Identity → 跨表合并。
    // Rust trim 误剥 NEL → 曾判空白拒绝合并拆两条。
    let r = agenda(&[
        entry_with(1, 1, "08:00", "09:00", "A", "\u{0085}"),
        entry_with(2, 2, "08:00", "09:00", "A", "\u{0085}"),
    ]);
    assert_eq!(1, r.items.len());
}

#[test]
fn nbsp_padded_source_name_is_kotlin_trimmed_to_same_label_and_disambiguated() {
    // Kotlin trim 剥 NBSP (U+00A0): "主修\u{A0}" 与 "主修" 同标签 → #id 消歧。
    let mut a = entry(1).table;
    a.name = "主修\u{00A0}".into();
    let mut b = entry(2).table;
    b.name = "主修".into();
    let labels = notification_source_labels(&[a, b], "Unnamed");
    assert_eq!(Some(&"主修 #1".to_string()), labels.get(&1));
    assert_eq!(Some(&"主修 #2".to_string()), labels.get(&2));
}

#[test]
fn figure_space_only_source_name_is_blank_and_uses_unknown_fallback() {
    // JDK oracle: trim(U+2007)="" → ifBlank 兜底。Rust trim 不剥 → 曾漏兜底。
    let mut a = entry(1).table;
    a.name = "\u{2007}".into();
    let b = entry(2).table;
    let labels = notification_source_labels(&[a, b], "Unnamed");
    assert!(labels.get(&1).unwrap().starts_with("Unnamed"));
}

#[test]
fn nel_only_own_start_is_non_blank_and_does_not_fall_back_to_nodes() {
    // DailyScheduleSummary.kt: ownTime && startTime.isNotBlank; NEL 非空白 →
    // 用原串 parse 失败 → None 排尾, 不回退节次时间。
    let mut c = summary_course(1, 1, 1, Some("\u{0085}"));
    c.start_time = "\u{0085}".into();
    let s = build_daily_schedule_summary(&[wrap(summary_table(1, "主课表", "08:00"), vec![c])]);
    assert_eq!(None, s.entries[0].start_time);
}

#[test]
fn relative_notifications_expire_at_next_local_midnight_with_minimum_one_ms() {
    // Naive 注入: 时区/DST 归生产 Clock 实现 (安卓 ZoneId.systemDefault 对位)。
    let now = NaiveDate::from_ymd_opt(2026, 1, 31)
        .unwrap()
        .and_hms_opt(0, 0, 0)
        .unwrap();
    let next = NaiveDate::from_ymd_opt(2026, 2, 1)
        .unwrap()
        .and_hms_opt(0, 0, 0)
        .unwrap();
    assert_eq!(
        24 * 60 * 60 * 1000,
        daily_notification_lifetime_ms(now, next)
    );
    let late = NaiveDate::from_ymd_opt(2026, 12, 31)
        .unwrap()
        .and_hms_opt(23, 59, 59)
        .unwrap();
    let next_midnight = NaiveDate::from_ymd_opt(2027, 1, 1)
        .unwrap()
        .and_hms_opt(0, 0, 0)
        .unwrap();
    assert_eq!(1000, daily_notification_lifetime_ms(late, next_midnight));
    // 已过午夜 (时钟回拨) → 下限 1ms。
    assert_eq!(1, daily_notification_lifetime_ms(next_midnight, late));
}
