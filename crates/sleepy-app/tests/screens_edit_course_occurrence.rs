//! 课程编辑批: CourseOccurrences 契约锁(基线 util/CourseOccurrence.kt 全 99 行)。
//! 断言口径取自消费它的基线测试类: OccurrenceRoomEditPipelineTest(拆行/并回/
//! 脏 room 逐字), OccurrenceSaveDialogsTest(调休反查), FloatOccurrenceHandler
//! (resolve/atDate/dates/conflictDetails)。基线缺陷原样保留禁修。

use chrono::NaiveDate;
use sleepy_app::screens::edit::course_occurrence::{
    at_date, conflict_details, dates, merge_matching_rows, resolve, without,
};
use sleepy_core::model::{Course, TimeTable};
use sleepy_core::prefs::holiday::HolidayTransferEntry;

fn date(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
}

fn table() -> TimeTable {
    TimeTable {
        id: 1,
        name: "Table".into(),
        start_date: "2026-09-07".into(),
        max_week: 16,
        ..TimeTable::default()
    }
}

/// 基线 OccurrenceRoomEditPipelineTest.course: 周一 1-2 节 1-16 周 A101。
fn course() -> Course {
    Course {
        id: 7,
        table_id: 1,
        group_id: "math".into(),
        course_name: "Math".into(),
        room: "A101".into(),
        day: 1,
        start_node: 1,
        step: 2,
        start_week: 1,
        end_week: 16,
        week_type: 0,
        color: "#FF6750A4".into(),
        ..Course::default()
    }
}

#[test]
fn course_occurrence_without_splits_only_the_teaching_week_and_keeps_first_id() {
    let c = course();
    let rows = without(&c, date("2026-10-05"), "2026-09-07");
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].id, 7);
    assert_eq!((rows[0].start_week, rows[0].end_week), (1, 4));
    assert_eq!(rows[1].id, 0);
    assert_eq!((rows[1].start_week, rows[1].end_week), (6, 16));
    assert!(rows[0].in_week(1) && rows[0].in_week(4) && !rows[0].in_week(5));
}

#[test]
fn course_occurrence_without_retains_parity_on_odd_week_course() {
    let mut c = course();
    c.week_type = 1;
    let rows = without(&c, date("2026-10-05"), "2026-09-07");
    // 单周课 1..16 实际周 {1,3,5,7,9,11,13,15}; 移除第 5 周 → [1..3, 7..15]。
    assert_eq!(rows.len(), 2);
    assert_eq!((rows[0].start_week, rows[0].end_week), (1, 3));
    assert_eq!((rows[1].start_week, rows[1].end_week), (7, 15));
    assert_eq!(rows[0].week_type, 1);
    assert_eq!(rows[1].week_type, 1);
}

#[test]
fn course_occurrence_without_fixed_date_requires_exact_source_and_returns_empty() {
    let mut c = course();
    c.fixed_date = Some("2026-10-05".into());
    assert!(without(&c, date("2026-10-05"), "2026-09-07").is_empty());
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        without(&c, date("2026-10-06"), "2026-09-07")
    }));
    assert!(result.is_err(), "require(fixedDate == sourceDate) 对位异常");
}

#[test]
fn course_occurrence_merge_matching_rows_coalesces_split_back_to_original() {
    let c = course();
    let mut remaining = without(&c, date("2026-10-05"), "2026-09-07");
    // replacement = 第 5 周同容行(基线 keepingRoomVerbatimMergesBackIntoOneRow)。
    let mut replacement = c.clone();
    replacement.id = 0;
    replacement.start_week = 5;
    replacement.end_week = 5;
    replacement.week_type = 0;
    remaining.push(replacement);
    let merged = merge_matching_rows(&remaining);
    assert_eq!(merged, vec![c], "room 未改 → 并回原行逐字节一致");
}

#[test]
fn course_occurrence_merge_keeps_rows_with_different_room_apart() {
    let c = course();
    let mut remaining = without(&c, date("2026-10-05"), "2026-09-07");
    let mut replacement = c.clone();
    replacement.id = 0;
    replacement.room = "B202".into();
    replacement.start_week = 5;
    replacement.end_week = 5;
    replacement.week_type = 0;
    remaining.push(replacement);
    let merged = merge_matching_rows(&remaining);
    assert_eq!(merged.len(), 3, "不同 room 不并 — 3 行正确终态");
}

#[test]
fn course_occurrence_merge_keeps_dirty_room_byte_identical_row_mergeable() {
    // 基线 dirtyStoredRoomIsLeftByteIdenticalWhenUntouchedSoTheRowStillMergesBack:
    // 库里 room 带尾空白, 未改动保存必须并回一条且 room 逐字保留。
    let mut c = course();
    c.room = "A101 ".into();
    let mut remaining = without(&c, date("2026-10-05"), "2026-09-07");
    let mut replacement = c.clone();
    replacement.id = 0;
    replacement.start_week = 5;
    replacement.end_week = 5;
    replacement.week_type = 0;
    remaining.push(replacement);
    let merged = merge_matching_rows(&remaining);
    assert_eq!(merged.len(), 1, "未改地点必须并回一条, 不得半 trim 拆行");
    assert_eq!(merged[0].room, "A101 ");
}

#[test]
fn course_occurrence_merge_never_repairs_overlapping_or_fixed_or_blank_group_rows() {
    let c = course();
    let mut overlap = c.clone();
    overlap.id = 9;
    overlap.start_week = 4;
    overlap.end_week = 8;
    let merged = merge_matching_rows(&[c.clone(), overlap.clone()]);
    assert_eq!(merged.len(), 2, "周集相交不得静默去重");

    let mut fixed = c.clone();
    fixed.fixed_date = Some("2026-10-05".into());
    let mut fixed2 = fixed.clone();
    fixed2.id = 9;
    let merged = merge_matching_rows(&[fixed.clone(), fixed2.clone()]);
    assert_eq!(merged.len(), 2, "fixedDate 行原样返回");

    let mut blank = c.clone();
    blank.group_id = " ".into();
    let mut blank2 = blank.clone();
    blank2.id = 9;
    blank2.start_week = 17;
    blank2.end_week = 20;
    let merged = merge_matching_rows(&[blank.clone(), blank2.clone()]);
    assert_eq!(merged.len(), 2, "空白 groupId 原样返回");
}

#[test]
fn course_occurrence_resolve_prefers_fixed_date_then_transfer_reverse_lookup() {
    let c = course();
    let transfers = vec![HolidayTransferEntry {
        source_date: date("2026-10-05"),
        target_date: date("2026-10-11"),
        segment_id: "holiday".into(),
    }];
    // 补班日反查源日。
    let occ = resolve(&c, date("2026-10-11"), &transfers).unwrap();
    assert_eq!(occ.source_date, date("2026-10-05"));
    assert_eq!(occ.display_date, date("2026-10-11"));
    // 被调走的放假日 → None。
    assert!(resolve(&c, date("2026-10-05"), &transfers).is_none());
    // fixedDate 优先, 绕过调休。
    let mut fixed = c.clone();
    fixed.fixed_date = Some("2026-10-05".into());
    let occ = resolve(&fixed, date("2026-10-05"), &transfers).unwrap();
    assert_eq!(occ.source_date, date("2026-10-05"));
}

#[test]
fn course_occurrence_at_date_projects_single_week_row_and_clears_identity() {
    let c = course();
    let row = at_date(&c, date("2026-10-11"), &table(), false);
    assert_eq!(row.id, 0);
    assert_eq!(row.table_id, 1);
    assert_eq!(row.day, 7);
    assert_eq!((row.start_week, row.end_week), (5, 5));
    assert_eq!(row.week_type, 0);
    assert_eq!(row.fixed_date, None);
    let fixed = at_date(&c, date("2026-10-11"), &table(), true);
    assert_eq!(fixed.fixed_date.as_deref(), Some("2026-10-11"));
    let out_of_range = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        at_date(&c, date("2027-10-11"), &table(), false)
    }));
    assert!(out_of_range.is_err(), "require(IN_RANGE) 对位异常");
}

#[test]
fn course_occurrence_dates_cover_semester_and_transfer_targets_sorted_distinct() {
    let transfers = vec![HolidayTransferEntry {
        source_date: date("2026-10-05"),
        target_date: date("2027-01-01"),
        segment_id: "holiday".into(),
    }];
    let all = dates(&table(), &transfers);
    assert_eq!(all.len(), 16 * 7 + 1);
    assert_eq!(all[0], date("2026-09-07"));
    assert_eq!(all[all.len() - 1], date("2027-01-01"));
    let mut sorted = all.clone();
    sorted.sort_unstable();
    sorted.dedup();
    assert_eq!(all, sorted);
}

#[test]
fn course_occurrence_conflict_details_report_internal_draft_clashes_per_date() {
    let c = course();
    let mut twin = c.clone();
    twin.id = 0;
    twin.course_name = "Math II".into();
    let lines = conflict_details(
        &[c.clone(), twin],
        &[],
        &table(),
        &[],
        &["周一", "周二", "周三", "周四", "周五", "周六", "周日"],
        "%1$s 第%2$s节 %3$s 与「%4$s」冲突",
    );
    // 16 个周一各一条内部冲突; 日期前缀互异 → distinct 不吞。
    assert_eq!(lines.len(), 16);
    assert!(lines[0].starts_with("2026-09-07 · "));
    assert!(lines[0].contains("与「Math II」冲突"));
}
