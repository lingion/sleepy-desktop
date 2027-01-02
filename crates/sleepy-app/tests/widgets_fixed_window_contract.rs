//! FixedWindowCore.kt(b356e2349)契约: 默认不滚动 = 固定窗口(行原子连续段)。
//! 锚点 TIME_WINDOW(进行中行优先, 无进行中取最近将来, 全部结束且分钟全可解析 →
//! ALL_DONE 公共闸在 fits/溢出之前) / HEAD(自首行); 页脚 best-effort 0 行回退;
//! footerH=0 → 填满档(装得下几行画几行, 隐藏课点亮胶囊)。
//! 基线测试 FixedWindowCoreTest 全 16 例 + BottomBarFitTest 填满档 4 例。

use sleepy_app::widgets::fixed_window::{
    course_start_end_min, entries_of, window, Mode, Status, WindowEntry, FOOTER_H_DP,
};
use sleepy_app::widgets::lanes::{week_lane_rows, WeekLaneRow};
use sleepy_core::model::Course;

fn course(id: i64, start_node: i32, step: i32, start: &str, end: &str) -> Course {
    Course {
        id,
        group_id: format!("g{id}"),
        table_id: 1,
        course_name: format!("课{id}"),
        day: 1,
        start_node,
        step,
        start_week: 1,
        end_week: 20,
        color: "blue".into(),
        own_time: true,
        start_time: start.into(),
        end_time: end.into(),
        ..Course::default()
    }
}

fn simple(id: i64, start_node: i32, start: &str, end: &str) -> Course {
    course(id, start_node, 1, start, end)
}

fn h(m: &str) -> i32 {
    let p: Vec<&str> = m.split(':').collect();
    p[0].parse::<i32>().unwrap() * 60 + p[1].parse::<i32>().unwrap()
}

/// 基线 entriesOf fixture: 每组独立调 weekLaneRows 后按组序拼接(节点域)。
fn entries_of_groups(groups: &[Vec<Course>], height: f32) -> Vec<WindowEntry> {
    let rows: Vec<WeekLaneRow> = groups
        .iter()
        .flat_map(|g| week_lane_rows(g, None))
        .collect();
    entries_of(&rows, None, |_| height)
}

#[test]
fn empty_rows_yields_empty_result_and_no_status() {
    let r = window(
        &[],
        198.0,
        Mode::TimeWindow,
        Some(h("10:00")),
        0.0,
        FOOTER_H_DP,
    );
    assert!(r.visible.is_empty());
    assert_eq!(r.status, Status::None);
    assert!(!r.footer);
}

#[test]
fn all_done_fires_even_when_everything_fits() {
    let e = entries_of_groups(
        &[
            vec![simple(1, 1, "08:00", "09:40")],
            vec![simple(2, 3, "10:00", "11:40")],
        ],
        38.0,
    );
    let r = window(
        &e,
        198.0,
        Mode::TimeWindow,
        Some(h("21:00")),
        0.0,
        FOOTER_H_DP,
    );
    assert_eq!(r.status, Status::AllDone);
    assert!(r.visible.is_empty());
}

#[test]
fn unparseable_end_time_blocks_all_done_and_falls_back_to_head() {
    let broken = simple(9, 1, "", "");
    let rows = week_lane_rows(&[broken], None);
    let e = entries_of(&rows, None, |_| 38.0);
    let r = window(
        &e,
        198.0,
        Mode::TimeWindow,
        Some(h("23:00")),
        0.0,
        FOOTER_H_DP,
    );
    assert_eq!(r.status, Status::None);
    assert_eq!(r.visible.len(), 1, "不可解析 → HEAD 兜底首行可见");
}

#[test]
fn anchor_is_first_row_still_running_at_now() {
    let e = entries_of_groups(
        &[
            vec![simple(1, 1, "08:00", "09:40")],
            vec![simple(2, 3, "10:00", "11:40")],
            vec![simple(3, 5, "14:00", "15:40")],
            vec![simple(4, 7, "16:00", "17:40")],
        ],
        38.0,
    );
    let r = window(
        &e,
        198.0,
        Mode::TimeWindow,
        Some(h("10:30")),
        0.0,
        FOOTER_H_DP,
    );
    assert_eq!(r.visible[0].row.courses[0].id, 2, "锚点=进行中行");
}

#[test]
fn row_ending_exactly_at_now_is_considered_ended() {
    let e = entries_of_groups(
        &[
            vec![simple(1, 1, "08:00", "10:00")],
            vec![simple(2, 3, "10:01", "11:40")],
        ],
        38.0,
    );
    let r = window(
        &e,
        198.0,
        Mode::TimeWindow,
        Some(h("10:00")),
        0.0,
        FOOTER_H_DP,
    );
    assert_eq!(
        r.visible[0].row.courses[0].id, 2,
        "endMin == now → 已结束锚点跳下一行"
    );
}

#[test]
fn in_progress_row_always_lands_in_visible_segment_even_if_window_is_one_row() {
    let e = entries_of_groups(
        &[
            vec![simple(1, 1, "08:00", "09:40")],
            vec![simple(2, 3, "10:00", "11:40")],
            vec![simple(3, 5, "14:00", "15:40")],
        ],
        38.0,
    );
    let r = window(
        &e,
        38.0,
        Mode::TimeWindow,
        Some(h("10:30")),
        0.0,
        FOOTER_H_DP,
    );
    assert_eq!(r.visible.len(), 1);
    assert_eq!(r.visible[0].row.courses[0].id, 2);
    assert!(!r.footer, "1 行预算放不下页脚");
}

#[test]
fn anchor_row_taller_than_avail_h_is_kept_not_dropped() {
    let e = entries_of_groups(
        &[
            vec![simple(1, 1, "08:00", "09:40")],
            vec![simple(2, 3, "10:00", "11:40")],
        ],
        100.0,
    );
    let r = window(
        &e,
        38.0,
        Mode::TimeWindow,
        Some(h("10:30")),
        0.0,
        FOOTER_H_DP,
    );
    assert_eq!(r.visible.len(), 1, "锚行超高 → 保留底裁不得丢行");
    assert_eq!(r.visible[0].row.courses[0].id, 2);
}

#[test]
fn conflict_row_is_atomic_unit() {
    let conflict = vec![
        course(1, 1, 2, "10:00", "11:40"),
        course(2, 2, 2, "10:00", "11:40"),
    ];
    let solo = vec![simple(3, 5, "14:00", "15:40")];
    let e = entries_of_groups(&[conflict, solo], 38.0);
    assert_eq!(e.len(), 2, "两门重叠课并一行");
    let r = window(
        &e,
        38.0,
        Mode::TimeWindow,
        Some(h("10:30")),
        0.0,
        FOOTER_H_DP,
    );
    assert_eq!(r.visible[0].row.courses.len(), 2, "冲突行整行保留");
    assert_eq!(r.visible.len(), 1, "第 2 行整行出局");
    assert_eq!(r.hidden_ahead_courses, 1, "hiddenAhead 按课程数计");
}

#[test]
fn head_mode_starts_from_first_row() {
    let e = entries_of_groups(
        &[
            vec![simple(1, 1, "08:00", "09:40")],
            vec![simple(2, 3, "10:00", "11:40")],
        ],
        38.0,
    );
    let r = window(&e, 38.0, Mode::Head, None, 0.0, FOOTER_H_DP);
    assert_eq!(r.visible[0].row.courses[0].id, 1);
}

#[test]
fn footer_appears_when_rows_are_hidden() {
    let e = entries_of_groups(
        &[
            vec![simple(1, 1, "08:00", "09:40")],
            vec![simple(2, 3, "10:00", "11:40")],
            vec![simple(3, 5, "14:00", "15:40")],
        ],
        38.0,
    );
    // 2 行 + 1 gap + 页脚 20 → 2 行 + 页脚, 1 课隐藏。
    let r = window(
        &e,
        38.0 + 10.0 + 38.0 + 20.0,
        Mode::Head,
        None,
        10.0,
        FOOTER_H_DP,
    );
    assert_eq!(r.visible.len(), 2);
    assert!(r.footer);
    assert_eq!(r.hidden_ahead_courses, 1);
}

#[test]
fn footer_dropped_rather_than_reducing_to_zero_rows() {
    let e = entries_of_groups(
        &[
            vec![simple(1, 1, "08:00", "09:40")],
            vec![simple(2, 3, "10:00", "11:40")],
        ],
        38.0,
    );
    let r = window(&e, 38.0, Mode::Head, None, 0.0, FOOTER_H_DP);
    assert_eq!(r.visible.len(), 1, "永不出现纯页脚 0 行");
    assert!(!r.footer);
}

#[test]
fn no_footer_when_everything_fits() {
    let e = entries_of_groups(
        &[
            vec![simple(1, 1, "08:00", "09:40")],
            vec![simple(2, 3, "10:00", "11:40")],
        ],
        38.0,
    );
    let r = window(&e, 198.0, Mode::Head, None, 10.0, FOOTER_H_DP);
    assert_eq!(r.visible.len(), 2);
    assert!(!r.footer);
    assert_eq!(r.hidden_ahead_courses, 0);
}

#[test]
fn gap_counted_in_budget() {
    let e = entries_of_groups(
        &[
            vec![simple(1, 1, "08:00", "09:40")],
            vec![simple(2, 3, "10:00", "11:40")],
        ],
        38.0,
    );
    assert_eq!(
        window(&e, 72.0, Mode::Head, None, 0.0, FOOTER_H_DP)
            .visible
            .len(),
        1
    );
    assert_eq!(
        window(&e, 76.0, Mode::Head, None, 0.0, FOOTER_H_DP)
            .visible
            .len(),
        2
    );
}

#[test]
fn budget_tolerance_is_point_zero_one_dp() {
    // used + add <= budget + 0.01(填满档口径隔离页脚预算): 75.995+0.01>=76 容 2 行,
    // 75.98+0.01<76 只 1 行; 三行输入保证进入溢出分支。
    let e = entries_of_groups(
        &[
            vec![simple(1, 1, "08:00", "09:40")],
            vec![simple(2, 3, "10:00", "11:40")],
            vec![simple(3, 5, "12:40", "14:20")],
        ],
        38.0,
    );
    assert_eq!(
        window(&e, 75.995, Mode::Head, None, 0.0, 0.0).visible.len(),
        2
    );
    assert_eq!(
        window(&e, 75.98, Mode::Head, None, 0.0, 0.0).visible.len(),
        1
    );
}

#[test]
fn anchor_uses_real_minutes_not_node_order() {
    // 节次 1 挪到 14:00, 节次 3 照常 08:00 — 行序节次, 锚点真实分钟。
    let moved = simple(1, 1, "14:00", "15:40");
    let normal = simple(2, 3, "08:00", "09:40");
    let rows = week_lane_rows(&[moved, normal], None);
    let e = entries_of(&rows, None, |_| 38.0);
    assert_eq!(e[0].row.courses[0].id, 1, "行序按节次挪课在前");
    let r = window(
        &e,
        198.0,
        Mode::TimeWindow,
        Some(h("08:30")),
        0.0,
        FOOTER_H_DP,
    );
    assert_eq!(r.visible[0].row.courses[0].id, 2, "锚点按真实分钟");
}

#[test]
fn no_in_progress_picks_nearest_upcoming_by_real_minutes() {
    let moved = simple(1, 1, "14:00", "15:40");
    let soon = simple(2, 3, "09:00", "09:40");
    let rows = week_lane_rows(&[moved, soon], None);
    let e = entries_of(&rows, None, |_| 38.0);
    let r = window(
        &e,
        198.0,
        Mode::TimeWindow,
        Some(h("08:30")),
        0.0,
        FOOTER_H_DP,
    );
    assert_eq!(
        r.visible[0].row.courses[0].id, 2,
        "最近将来 09:00 而非行首 14:00"
    );
}

#[test]
fn row_minutes_are_min_start_and_max_end_over_courses() {
    let e = entries_of_groups(
        &[vec![
            course(1, 1, 2, "10:00", "11:40"),
            course(2, 2, 2, "10:00", "12:30"),
        ]],
        38.0,
    );
    assert_eq!(e[0].start_min, Some(h("10:00")));
    assert_eq!(e[0].end_min, Some(h("12:30")));
}

#[test]
fn course_start_end_min_uses_effective_time_and_seconds_division() {
    // 带秒钟面: 秒/60 整除, end<=start → None。
    let c = simple(1, 1, "08:00:59", "09:40:30");
    let (s, e) = course_start_end_min(&c, None).expect("可解析");
    assert_eq!(s, 480, "08:00:59 秒段截断 → 480");
    assert_eq!(e, 580, "09:40:30 → 580");
    let overnight = simple(2, 3, "22:00", "07:00");
    assert!(course_start_end_min(&overnight, None).is_none());
}

#[test]
fn entries_row_time_is_min_max_over_parseable_courses_only() {
    // 行内一课不可解析, 分钟取自可解析者; 全不可解析 → None。
    let rows = week_lane_rows(
        &[course(1, 1, 2, "10:00", "11:40"), course(2, 2, 2, "", "")],
        None,
    );
    let e = entries_of(&rows, None, |_| 38.0);
    assert_eq!(e[0].start_min, Some(600));
    assert_eq!(e[0].end_min, Some(700));
    let all_broken = week_lane_rows(&[simple(9, 1, "", "")], None);
    let e2 = entries_of(&all_broken, None, |_| 38.0);
    assert_eq!(e2[0].start_min, None);
    assert_eq!(e2[0].end_min, None);
}

// ---- BottomBarFitTest: 填满档 (footerH=0) ----

#[test]
fn fill_to_max_shows_two_rows_when_two_fit_no_double_deduction() {
    let e = entries_of_groups(
        &[
            vec![simple(1, 1, "08:00", "09:40")],
            vec![simple(2, 3, "10:00", "11:40")],
            vec![simple(3, 5, "12:40", "14:20")],
            vec![simple(4, 7, "14:20", "16:00")],
        ],
        38.0,
    );
    let r = window(&e, 86.0, Mode::Head, None, 10.0, 0.0);
    assert_eq!(r.visible.len(), 2, "装得下 2 行必须画 2 行");
    assert!(r.footer, "有隐藏课 → 点亮胶囊");
    assert_eq!(r.hidden_ahead_courses, 2);
}

#[test]
fn fill_to_max_no_capsule_when_everything_fits() {
    let e = entries_of_groups(
        &[
            vec![simple(1, 1, "08:00", "09:40")],
            vec![simple(2, 3, "10:00", "11:40")],
        ],
        38.0,
    );
    let r = window(&e, 86.0, Mode::Head, None, 10.0, 0.0);
    assert_eq!(r.visible.len(), 2);
    assert!(!r.footer);
    assert_eq!(r.hidden_ahead_courses, 0);
}

#[test]
fn fill_to_max_keeps_anchor_row_and_capsule_when_even_one_row_overflows() {
    let e = entries_of_groups(
        &[
            vec![simple(1, 1, "08:00", "09:40")],
            vec![simple(2, 3, "10:00", "11:40")],
            vec![simple(3, 5, "12:40", "14:20")],
        ],
        38.0,
    );
    let r = window(&e, 30.0, Mode::Head, None, 10.0, 0.0);
    assert_eq!(r.visible.len(), 1, "forceFirst 锚行保底");
    assert!(r.footer);
    assert_eq!(r.hidden_ahead_courses, 2);
}

#[test]
fn twoday_default_footer_h_unchanged() {
    let e = entries_of_groups(
        &[
            vec![simple(1, 1, "08:00", "09:40")],
            vec![simple(2, 3, "10:00", "11:40")],
            vec![simple(3, 5, "12:40", "14:20")],
            vec![simple(4, 7, "14:20", "16:00")],
        ],
        38.0,
    );
    let r = window(&e, 86.0, Mode::Head, None, 10.0, FOOTER_H_DP);
    assert_eq!(r.visible.len(), 1, "预留 20dp 页脚后只容 1 行");
    assert!(r.footer);
}

#[test]
fn anchor_prior_rows_not_counted_as_hidden_when_tail_fits() {
    // 基线怪癖照搬: fits 判定只对锚点之后的 tail 做 — 锚在第 2 行且 tail 全装下 →
    // 无页脚, hiddenAhead=0, 锚前已下课行既不显示也不计入隐藏。
    let e = entries_of_groups(
        &[
            vec![simple(1, 1, "08:00", "09:40")],
            vec![simple(2, 3, "10:00", "11:40")],
            vec![simple(3, 5, "14:00", "15:40")],
        ],
        38.0,
    );
    let r = window(
        &e,
        38.0 + 4.0 + 38.0,
        Mode::TimeWindow,
        Some(h("10:30")),
        4.0,
        0.0,
    );
    assert_eq!(r.visible.len(), 2);
    assert_eq!(r.visible[0].row.courses[0].id, 2, "锚行起画");
    assert!(!r.footer);
    assert_eq!(r.hidden_ahead_courses, 0);
}

#[test]
fn hidden_courses_counts_from_cut_after_anchor() {
    // 锚在第 2 行, tail 装 1 行后溢出 → hidden 只数截断点之后的课程, 锚前不计。
    let e = entries_of_groups(
        &[
            vec![simple(1, 1, "08:00", "09:40")],
            vec![simple(2, 3, "10:00", "11:40")],
            vec![simple(3, 5, "14:00", "15:40")],
            vec![course(4, 7, 2, "16:00", "17:40")],
        ],
        38.0,
    );
    let r = window(
        &e,
        38.0 + 4.0 + 38.0,
        Mode::TimeWindow,
        Some(h("10:30")),
        4.0,
        0.0,
    );
    assert_eq!(r.visible.len(), 2);
    assert!(r.footer);
    assert_eq!(
        r.hidden_ahead_courses, 1,
        "截断点之后 1 门课(step=2 仍按课程数计), 锚前 1 行不计"
    );
}
