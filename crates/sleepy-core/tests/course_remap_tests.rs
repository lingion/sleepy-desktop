//! Ics28CourseRemapTest(b356e2349, 83 行)全量对位:
//! TimeTableUtils.remapCourseNodes(:587-606) — 课程旧表绝对时间窗 → 新表重叠区间。
//! 报告者场景: 错误 16 节表课程锚 13-16 节(18:30-22:00), 改成正确 12 节表后须自适应到 9-12。

use sleepy_core::time_table::{build_time_json_from_rows, remap_course_nodes, TimeSlotRow};

fn rows(pairs: &[(i32, &str, &str)]) -> String {
    build_time_json_from_rows(
        &pairs
            .iter()
            .map(|(n, s, e)| TimeSlotRow {
                node: *n,
                start: (*s).into(),
                end: (*e).into(),
                edge_class: None,
            })
            .collect::<Vec<_>>(),
    )
}

/// 正确的 NEU 12 节表(P1 修复后导入产物)。
fn neu12() -> String {
    rows(&[
        (1, "08:00", "08:50"),
        (2, "08:50", "09:40"),
        (3, "10:00", "10:50"),
        (4, "10:50", "11:40"),
        (5, "14:00", "14:50"),
        (6, "14:50", "15:40"),
        (7, "16:00", "16:50"),
        (8, "16:50", "17:40"),
        (9, "18:30", "19:22"),
        (10, "19:22", "20:15"),
        (11, "20:15", "21:07"),
        (12, "21:07", "22:00"),
    ])
}

/// 报告者的错误 16 节表: 晚间块被锚在 13-16 节。
fn wrong16() -> String {
    rows(&[
        (1, "08:00", "08:45"),
        (2, "08:45", "09:30"),
        (3, "09:30", "10:15"),
        (4, "10:15", "11:00"),
        (5, "11:00", "11:45"),
        (6, "12:30", "13:15"),
        (7, "13:15", "14:00"),
        (8, "14:00", "14:45"),
        (9, "14:45", "15:30"),
        (10, "15:30", "16:15"),
        (11, "16:15", "17:00"),
        (12, "17:00", "17:45"),
        (13, "18:30", "19:22"),
        (14, "19:22", "20:15"),
        (15, "20:15", "21:07"),
        (16, "21:07", "22:00"),
    ])
}

#[test]
fn evening_course_16_to_12_moves_to_correct_nodes() {
    assert_eq!((9, 4), remap_course_nodes(13, 4, &wrong16(), &neu12()));
}

#[test]
fn morning_course_stays_put() {
    assert_eq!((1, 2), remap_course_nodes(1, 2, &wrong16(), &neu12()));
}

#[test]
fn midday_course_shifts_to_overlap_window() {
    // 旧表 3-4 (09:30-11:00): 首个 end>09:30 = 节2(end 09:40), 末个 start<11:00 = 节4
    assert_eq!((2, 3), remap_course_nodes(3, 2, &wrong16(), &neu12()));
}

#[test]
fn same_table_identical_json_returns_same_span() {
    assert_eq!((9, 4), remap_course_nodes(9, 4, &neu12(), &neu12()));
}

#[test]
fn old_row_missing_keeps_course_unchanged() {
    assert_eq!((13, 4), remap_course_nodes(13, 4, &neu12(), &neu12()));
}

#[test]
fn course_beyond_new_table_clamps_to_overlapping_tail() {
    assert_eq!((11, 2), remap_course_nodes(15, 2, &wrong16(), &neu12()));
}

#[test]
fn blank_old_json_falls_back_to_twelve_smart_rows_unmappable_course_kept() {
    // 旧表空白 = 12 节 smart 默认铺底; 课程锚 16 节不存在 → 保持原样
    assert_eq!((16, 2), remap_course_nodes(16, 2, "", &neu12()));
}

#[test]
fn invalid_anchor_returns_original() {
    assert_eq!((0, 4), remap_course_nodes(0, 4, &wrong16(), &neu12()));
    assert_eq!((13, 0), remap_course_nodes(13, 0, &wrong16(), &neu12()));
}

#[test]
fn no_overlap_with_new_table_keeps_original() {
    // 新表全部结束于 08:00 之前 → 首个 end > oldStart 不存在 → 原值
    let early = rows(&[(1, "06:00", "06:30"), (2, "06:30", "07:00")]);
    assert_eq!((13, 4), remap_course_nodes(13, 4, &wrong16(), &early));
}
