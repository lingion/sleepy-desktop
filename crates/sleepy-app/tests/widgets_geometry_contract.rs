//! TodayRowGeometry.kt + 四族 compute 窗口 + bottomBarWideFits + 内容高度(b356e2349)契约。
//! 基线测试: FixedWindowWiringTest 9 例 + FixedWindowWeekTest 8 例 +
//! WidgetDegradationLadderTest 四族 FIXED 档 + BottomBarFitTest 宽档判定 +
//! TodayOverflowGeometryTest 3 例 + TodayOverflowScrollParityTest 状态高度口径。
//! 网格恒静止不变量在 forms 契约锁; 本文件锁四族窗口容量口径与行几何逐值。

use chrono::NaiveDate;
use sleepy_app::widgets::fixed_window::{Status, FOOTER_H_DP};
use sleepy_app::widgets::geometry::{
    bottom_bar_wide_fits, compute_today_window, compute_two_day_windows, compute_week_list_windows,
    compute_week_view_windows, content_height_dp, content_top_dp, row_height_dp, row_spans,
    today_content_height_dp, two_day_content_height_dp, week_list_content_height_dp,
    week_view_content_height_dp, HEADER_ADVANCE_DP, NAV_BAR_H_DP, PAD_BOTTOM_DP, PAD_TOP_DP,
    ROW_GAP_DP, ROW_H_DP, STACK_GAP_DP,
};
use sleepy_app::widgets::lanes::week_lane_rows;
use sleepy_app::widgets::models::{DayData, SemesterStatus, TwoDayData, WidgetData};
use sleepy_core::model::Course;

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

fn today() -> NaiveDate {
    d(2026, 9, 9)
}

fn h(m: &str) -> i32 {
    let (hh, mm) = m.split_once(':').unwrap();
    hh.parse::<i32>().unwrap() * 60 + mm.parse::<i32>().unwrap()
}

fn hhmm(min: i32) -> String {
    format!("{:02}:{:02}", min / 60, min % 60)
}

/// FixedWindowWiringTest.course: ownTime 显式分钟课。
fn own_course(id: i64, start_node: i32, start: &str, end: &str) -> Course {
    Course {
        id,
        group_id: format!("g{id}"),
        table_id: 1,
        course_name: format!("课{id}"),
        day: 1,
        start_node,
        step: 1,
        start_week: 1,
        end_week: 20,
        color: "blue".into(),
        own_time: true,
        start_time: start.into(),
        end_time: end.into(),
        ..Default::default()
    }
}

/// dayCourses(n): 第 i 节 start=480+(i−1)*100, end=+100, startNode=(i−1)*2+1。
fn day_courses(n: i64) -> Vec<Course> {
    (1..=n)
        .map(|i| {
            let s = 480 + (i as i32 - 1) * 100;
            own_course(i, (i as i32 - 1) * 2 + 1, &hhmm(s), &hhmm(s + 100))
        })
        .collect()
}

fn data_of(courses: Vec<Course>) -> WidgetData {
    WidgetData::new(today(), courses, String::new(), true)
}

/// WidgetDegradationLadderTest.course(id): 节点+时间按 id 错峰。
fn ladder_course(id: i64) -> Course {
    let k = ((id - 1) % 10) as i32;
    own_course(id, k * 2 + 1, &hhmm(480 + k * 100), &hhmm(580 + k * 100))
}

fn ladder_day(dow: i32, n: i64) -> DayData {
    DayData::new(
        today(),
        dow,
        (1..=n)
            .map(|i| ladder_course(dow as i64 * 100 + i))
            .collect(),
        String::new(),
    )
}

// ---- TodayRowGeometry 常量与起点 ----

#[test]
fn geometry_constants_match_baseline() {
    assert_eq!(ROW_H_DP.to_bits(), 30f32.to_bits());
    assert_eq!(ROW_GAP_DP.to_bits(), 4f32.to_bits());
    assert_eq!(STACK_GAP_DP.to_bits(), 3f32.to_bits());
    assert_eq!(PAD_TOP_DP.to_bits(), 10f32.to_bits());
    assert_eq!(HEADER_ADVANCE_DP.to_bits(), 20f32.to_bits());
    assert_eq!(PAD_BOTTOM_DP.to_bits(), 14f32.to_bits());
    assert_eq!(NAV_BAR_H_DP.to_bits(), 28f32.to_bits());
    assert_eq!(content_top_dp(true).to_bits(), 10f32.to_bits());
    assert_eq!(content_top_dp(false).to_bits(), 30f32.to_bits());
}

#[test]
fn row_span_geometry_drops_no_course_rows() {
    // 8 门无冲突课 headerSpace=true: 全部 8 行 bottom 落在内容高内。
    let courses: Vec<Course> = (1..=8)
        .map(|i| Course {
            id: i,
            group_id: format!("g{i}"),
            table_id: 1,
            course_name: format!("课{i}"),
            day: i as i32 % 7 + 1,
            start_node: i as i32 * 2,
            step: 1,
            start_week: 1,
            end_week: 20,
            color: "blue".into(),
            ..Default::default()
        })
        .collect();
    let geo = row_spans(&courses, true, None);
    let content_h = content_height_dp(&courses, true, None);
    assert_eq!(geo.len(), 8, "8 门课 = 8 行(无冲突不并栏)");
    for span in &geo {
        assert!(span.top_dp >= 0.0);
        assert!(span.bottom_dp <= content_h + 0.01);
    }
    assert!((geo.last().unwrap().bottom_dp + 14.0 - content_h).abs() <= 0.01);
}

#[test]
fn conflict_lane_row_spans_taller_than_single_row() {
    // 链式区域 {1-2, 2-4, 4-5}: maxStack=2 → 行高 2*30+3=63。
    let courses = vec![
        Course {
            id: 1,
            group_id: "a".into(),
            table_id: 1,
            course_name: "甲".into(),
            day: 1,
            start_node: 1,
            step: 2,
            start_week: 1,
            end_week: 20,
            color: "blue".into(),
            ..Default::default()
        },
        Course {
            id: 2,
            group_id: "b".into(),
            table_id: 1,
            course_name: "乙".into(),
            day: 1,
            start_node: 2,
            step: 3,
            start_week: 1,
            end_week: 20,
            color: "green".into(),
            ..Default::default()
        },
        Course {
            id: 3,
            group_id: "c".into(),
            table_id: 1,
            course_name: "丙".into(),
            day: 1,
            start_node: 4,
            step: 2,
            start_week: 1,
            end_week: 20,
            color: "red".into(),
            ..Default::default()
        },
    ];
    let geo = row_spans(&courses, false, None);
    assert_eq!(geo.len(), 1, "链式区域并一渲染行");
    assert!((geo[0].bottom_dp - geo[0].top_dp - 63.0).abs() <= 0.01);
    assert!((content_height_dp(&courses, false, None) - (30.0 + 63.0 + 14.0)).abs() <= 0.01);
    assert!((content_height_dp(&courses, true, None) - (10.0 + 63.0 + 14.0)).abs() <= 0.01);
}

#[test]
fn row_height_single_lane_stacks_all_courses() {
    // 单栏多课(同节点完全重叠的两课是并排两栏各 1 门, 行高仍 30;
    // 单栏堆叠指 laneCount=1 但 courses>1 的区域链)。
    let rows = week_lane_rows(&day_courses(1), None);
    assert_eq!(row_height_dp(&rows[0]).to_bits(), 30f32.to_bits());
}

#[test]
fn empty_courses_content_height_is_top_plus_bottom_pad() {
    assert_eq!(
        content_height_dp(&[], true, None).to_bits(),
        24f32.to_bits()
    );
    assert_eq!(
        content_height_dp(&[], false, None).to_bits(),
        44f32.to_bits()
    );
    assert!(row_spans(&[], false, None).is_empty());
}

const TJ37: &str = r#"[{"node":1,"start":"08:00","end":"08:45"},{"node":2,"start":"08:55","end":"09:40"},{"node":3,"start":"09:50","end":"10:35"}]"#;

#[test]
fn row_spans_cluster_in_time_domain_when_time_json_present() {
    // issue 37: 9:45 下课的非标准课与后续课时间零交集, 不得成冲突行。
    let a = Course {
        id: 1,
        own_time: true,
        start_time: "08:20".into(),
        end_time: "09:45".into(),
        start_node: 1,
        step: 2,
        day: 1,
        end_week: 16,
        ..Default::default()
    };
    let b = Course {
        id: 2,
        own_time: true,
        start_time: "16:40".into(),
        end_time: "16:50".into(),
        start_node: 1,
        step: 2,
        day: 1,
        end_week: 16,
        ..Default::default()
    };
    let with_time = row_spans(&[a.clone(), b.clone()], false, Some(TJ37));
    assert_eq!(with_time.len(), 2, "时间域: 零交集 → 两行独立");
    assert!(with_time.iter().all(|s| s.row.lane_count == 1));
    let by_node = row_spans(&[a, b], false, None);
    assert_eq!(by_node.len(), 1, "节点域对照: 同占位节点 → 假冲突 1 行");
    assert_eq!(by_node[0].row.lane_count, 2);
}

// ---- computeTodayWindow(FixedWindowWiringTest today 6 例) ----

#[test]
fn today_s_tier_shows_one_row_plus_footer_when_overflowing() {
    let w = compute_today_window(&data_of(day_courses(5)), 110.0, Some(h("07:00")));
    assert_eq!(w.visible.len(), 1);
    assert!(w.footer);
    assert_eq!(w.hidden_ahead_courses, 4);
    assert_eq!(w.status, Status::None);
}

#[test]
fn today_m_tier_fits_three_rows_plus_footer() {
    let w = compute_today_window(&data_of(day_courses(5)), 160.0, Some(h("07:00")));
    assert_eq!(w.visible.len(), 3);
    assert!(w.footer);
    assert_eq!(w.hidden_ahead_courses, 2);
}

#[test]
fn today_no_footer_when_everything_fits() {
    let w = compute_today_window(&data_of(day_courses(2)), 160.0, Some(h("07:00")));
    assert_eq!(w.visible.len(), 2);
    assert!(!w.footer);
    assert_eq!(w.hidden_ahead_courses, 0);
}

#[test]
fn today_all_done_gate_fires_via_compute_even_when_fits() {
    let w = compute_today_window(&data_of(day_courses(2)), 160.0, Some(h("23:00")));
    assert_eq!(w.status, Status::AllDone);
    assert!(w.visible.is_empty());
}

#[test]
fn today_past_day_uses_head_mode_without_now() {
    let w = compute_today_window(&data_of(day_courses(5)), 110.0, None);
    assert_eq!(w.visible.len(), 1);
    assert_eq!(w.visible[0].row.courses[0].id, 1);
    assert!(w.footer);
}

#[test]
fn today_anchors_on_in_progress_class() {
    let w = compute_today_window(&data_of(day_courses(5)), 160.0, Some(h("11:50")));
    assert_eq!(w.visible[0].row.courses[0].id, 3);
}

// ---- computeTwoDayWindows(FixedWindowWiringTest twoday 3 例) ----

fn two_day_data(today_n: i64, tomorrow_n: i64) -> TwoDayData {
    TwoDayData::new(
        vec![
            DayData::new(today(), 1, day_courses(today_n), String::new()),
            DayData::new(
                today() + chrono::Duration::days(1),
                2,
                day_courses(tomorrow_n),
                String::new(),
            ),
        ],
        true,
    )
}

#[test]
fn two_day_per_column_windows_with_merged_footer_budget() {
    let wins = compute_two_day_windows(
        &two_day_data(4, 3),
        160.0,
        Some(h("07:00")),
        FOOTER_H_DP,
        today(),
    );
    assert_eq!(wins.len(), 2);
    assert_eq!(wins[0].visible.len(), 2);
    assert!(wins[0].footer);
    assert_eq!(wins[0].hidden_ahead_courses, 2);
    assert_eq!(wins[1].hidden_ahead_courses, 1);
}

#[test]
fn two_day_tomorrow_column_stays_head_when_today_is_all_done() {
    let wins = compute_two_day_windows(
        &two_day_data(2, 5),
        160.0,
        Some(h("23:00")),
        FOOTER_H_DP,
        today(),
    );
    assert_eq!(wins[0].status, Status::AllDone);
    assert_eq!(wins[1].status, Status::None);
    assert_eq!(wins[1].visible[0].row.courses[0].id, 1);
}

#[test]
fn two_day_empty_column_yields_empty_window_not_all_done() {
    let wins = compute_two_day_windows(
        &two_day_data(2, 0),
        160.0,
        Some(h("23:00")),
        FOOTER_H_DP,
        today(),
    );
    assert!(wins[1].visible.is_empty());
    assert_eq!(wins[1].status, Status::None);
    assert!(!wins[1].footer);
}

// ---- computeWeekListWindows(FixedWindowWeekTest 5 例) ----

#[test]
fn week_list_column_truncates_with_plus_n_footer() {
    let wins = compute_week_list_windows(&[ladder_day(1, 5)], 110.0, 0.0);
    let w = &wins[0];
    assert_eq!(w.visible.len(), 1);
    assert!(w.footer);
    assert_eq!(w.hidden_ahead_courses, 4);
}

#[test]
fn week_list_column_without_overflow_has_no_footer() {
    let w = &compute_week_list_windows(&[ladder_day(1, 2)], 110.0, 0.0)[0];
    assert_eq!(w.visible.len(), 2);
    assert!(!w.footer);
    assert_eq!(w.hidden_ahead_courses, 0);
}

#[test]
fn week_list_footer_drops_when_budget_leaves_zero_rows() {
    let w = &compute_week_list_windows(&[ladder_day(1, 5)], 110.0, 16.0)[0];
    assert_eq!(w.visible.len(), 1);
    assert!(!w.footer, "0 行回退: 不得纯页脚");
    assert_eq!(w.hidden_ahead_courses, 4);
}

#[test]
fn week_list_is_head_only_never_all_done() {
    let w = &compute_week_list_windows(&[ladder_day(1, 2)], 110.0, 0.0)[0];
    assert_eq!(w.status, Status::None);
    assert_eq!(w.visible[0].row.courses[0].id, 101);
}

#[test]
fn week_list_columns_are_independent() {
    let wins = compute_week_list_windows(&[ladder_day(1, 5), ladder_day(2, 1)], 110.0, 0.0);
    assert_eq!(wins.len(), 2);
    assert!(wins[0].footer);
    assert!(!wins[1].footer);
    assert_eq!(wins[1].visible.len(), 1);
}

// ---- computeWeekViewWindows(FixedWindowWeekTest 3 例) ----

const VIEW_LINE_H: f32 = 12.0;

fn view_windows(
    days: &[DayData],
    h_dp: f32,
    status_h: f32,
    lines: i32,
) -> Vec<sleepy_app::widgets::fixed_window::WindowResult> {
    compute_week_view_windows(days, h_dp, status_h, VIEW_LINE_H, |_| {
        lines as f32 * VIEW_LINE_H + 3.0
    })
}

#[test]
fn week_view_column_truncates_with_plus_n_footer() {
    let w = &view_windows(&[ladder_day(1, 5)], 110.0, 0.0, 1)[0];
    assert_eq!(w.visible.len(), 2);
    assert!(w.footer);
    assert_eq!(w.hidden_ahead_courses, 3);
}

#[test]
fn week_view_measures_wrapped_two_line_titles_in_budget() {
    let w = &view_windows(&[ladder_day(1, 5)], 110.0, 0.0, 2)[0];
    assert_eq!(w.visible.len(), 1);
    assert!(w.footer);
    assert_eq!(w.hidden_ahead_courses, 4);
}

#[test]
fn week_view_fits_branch_has_no_footer() {
    let w = &view_windows(&[ladder_day(1, 3)], 110.0, 0.0, 1)[0];
    assert_eq!(w.visible.len(), 3);
    assert!(!w.footer);
}

// ---- 降级阶梯四族 FIXED(WidgetDegradationLadderTest:136-203) ----

#[test]
fn ladder_today_window_at_40_80_600_keeps_anchor_row() {
    let data = WidgetData::new(
        today(),
        (1..=5).map(ladder_course).collect(),
        String::new(),
        true,
    );
    for h_dp in [40.0f32, 80.0] {
        let w = compute_today_window(&data, h_dp, Some(h("07:00")));
        assert_eq!(w.visible.len(), 1, "极小高度 forceFirst 保 1 锚行");
        assert!(w.footer, "填满档截断即点亮胶囊");
        assert_eq!(w.hidden_ahead_courses, 4);
    }
    let big = compute_today_window(&data, 600.0, Some(h("07:00")));
    assert_eq!(big.visible.len(), 5);
    assert!(!big.footer);
    assert_eq!(big.hidden_ahead_courses, 0);
}

#[test]
fn ladder_two_day_window_at_40_80_600_keeps_anchor_row() {
    let data = TwoDayData::new(
        vec![
            DayData::new(
                today(),
                1,
                (1..=4).map(ladder_course).collect(),
                String::new(),
            ),
            DayData::new(
                today() + chrono::Duration::days(1),
                2,
                (101..=103).map(ladder_course).collect(),
                String::new(),
            ),
        ],
        true,
    );
    for h_dp in [40.0f32, 80.0] {
        let wins = compute_two_day_windows(&data, h_dp, Some(h("07:00")), FOOTER_H_DP, today());
        assert_eq!(wins.len(), 2);
        for w in &wins {
            assert_eq!(w.visible.len(), 1, "每列 forceFirst 保 1 锚行");
            assert!(!w.footer);
        }
    }
    let big = compute_two_day_windows(&data, 600.0, Some(h("07:00")), FOOTER_H_DP, today());
    assert_eq!(big[0].visible.len(), 4);
    assert_eq!(big[1].visible.len(), 3);
    for w in &big {
        assert!(!w.footer);
        assert_eq!(w.hidden_ahead_courses, 0);
    }
}

#[test]
fn ladder_week_list_window_at_40_80_600_keeps_anchor_row() {
    for h_dp in [40.0f32, 80.0] {
        let w = &compute_week_list_windows(&[ladder_day(1, 5)], h_dp, 0.0)[0];
        assert_eq!(w.visible.len(), 1);
        assert!(!w.footer, "预算不足时保行弃页脚");
        assert_eq!(w.hidden_ahead_courses, 4);
    }
    let big = &compute_week_list_windows(&[ladder_day(1, 5)], 600.0, 0.0)[0];
    assert_eq!(big.visible.len(), 5);
    assert!(!big.footer);
}

#[test]
fn ladder_week_view_window_at_40_80_600_keeps_anchor_row() {
    let line_h = 16.0f32;
    for h_dp in [40.0f32, 80.0] {
        let w = &compute_week_view_windows(&[ladder_day(1, 5)], h_dp, 0.0, line_h, |_| line_h)[0];
        assert_eq!(w.visible.len(), 1);
        assert!(!w.footer, "预算不足时保行弃页脚");
        assert_eq!(w.hidden_ahead_courses, 4);
    }
    let big = &compute_week_view_windows(&[ladder_day(1, 5)], 600.0, 0.0, line_h, |_| line_h)[0];
    assert_eq!(big.visible.len(), 5);
    assert!(!big.footer);
}

// ---- bottomBarWideFits(BottomBarFitTest 宽档判定边界) ----

#[test]
fn bottom_bar_today_state_reserves_capsule_and_two_controls_by_default() {
    assert!(bottom_bar_wide_fits(148, true, true, true, false));
    assert!(bottom_bar_wide_fits(140, true, true, true, false));
    assert!(!bottom_bar_wide_fits(139, true, true, true, false));
}

#[test]
fn bottom_bar_today_with_nearest_busy_target_reserves_third_control() {
    assert!(!bottom_bar_wide_fits(140, true, true, true, true));
    assert!(bottom_bar_wide_fits(192, true, true, true, true));
}

#[test]
fn bottom_bar_other_dates_reserve_capsule_and_three_controls_by_default() {
    assert!(bottom_bar_wide_fits(192, false, true, true, true));
    assert!(!bottom_bar_wide_fits(148, false, true, true, true));
}

#[test]
fn bottom_bar_hidden_capsule_reclaims_width_keeping_button_spacing() {
    assert!(bottom_bar_wide_fits(100, true, true, false, false));
    assert!(!bottom_bar_wide_fits(99, true, true, false, false));
    assert!(bottom_bar_wide_fits(152, false, true, false, true));
    assert!(!bottom_bar_wide_fits(151, false, true, false, true));
}

#[test]
fn bottom_bar_wide_layout_always_fits_no_nav_and_unknown_width() {
    assert!(bottom_bar_wide_fits(60, true, false, true, false));
    assert!(bottom_bar_wide_fits(0, false, true, true, true));
    assert!(bottom_bar_wide_fits(-1, true, true, true, false));
}

// ---- 内容全展开高度(滚动归属闸门输入) ----

#[test]
fn today_status_content_height_matches_renderer_status_branch() {
    // TodayOverflowScrollParityTest: 状态内容高度 = contentTopDp(false)+22+14 = 66。
    let mut data = data_of(day_courses(1));
    data.courses.clear();
    let status_h = today_content_height_dp(&data, false);
    assert!(status_h <= content_top_dp(false) + 22.0 + 14.0 + 0.01);
    assert_eq!(status_h.to_bits(), 66f32.to_bits());
    let mut no_table = data_of(vec![]);
    no_table.has_table = false;
    assert_eq!(
        today_content_height_dp(&no_table, false).to_bits(),
        50f32.to_bits()
    );
    let mut before = data_of(vec![]);
    before.semester_status = SemesterStatus::BeforeStart;
    assert_eq!(
        today_content_height_dp(&before, false).to_bits(),
        66f32.to_bits()
    );
}

#[test]
fn today_content_height_with_courses_equals_row_geometry() {
    let data = data_of(day_courses(3));
    let expect = content_height_dp(&data.courses, false, Some(&data.time_json));
    assert_eq!(
        today_content_height_dp(&data, false).to_bits(),
        expect.to_bits()
    );
}

#[test]
fn two_day_content_height_tallest_column_decides() {
    // 空列 20+16=36; 1 课列 20+36+6=62 → 12+62+12=86。
    let data = two_day_data(1, 0);
    assert_eq!(two_day_content_height_dp(&data).to_bits(), 86f32.to_bits());
    let empty = TwoDayData::new(
        vec![
            DayData::new(today(), 1, vec![], String::new()),
            DayData::new(today(), 2, vec![], String::new()),
        ],
        true,
    );
    assert_eq!(
        two_day_content_height_dp(&empty).to_bits(),
        (12.0 + 36.0 + 12.0f32).to_bits()
    );
    let no_table = TwoDayData::new(vec![], false);
    assert_eq!(
        two_day_content_height_dp(&no_table).to_bits(),
        32f32.to_bits()
    );
    let mut before = two_day_data(1, 1);
    before.semester_status = SemesterStatus::AfterEnd;
    assert_eq!(
        two_day_content_height_dp(&before).to_bits(),
        48f32.to_bits()
    );
}

#[test]
fn two_day_content_height_conflict_row_uses_max_stack() {
    // 链式冲突行 maxStack=2 → 20 + (2*36+3) + 6 = 101 → 12+101+12=125。
    let courses = vec![
        Course {
            id: 1,
            day: 1,
            start_node: 1,
            step: 2,
            end_week: 20,
            ..Default::default()
        },
        Course {
            id: 2,
            day: 1,
            start_node: 2,
            step: 3,
            end_week: 20,
            ..Default::default()
        },
        Course {
            id: 3,
            day: 1,
            start_node: 4,
            step: 2,
            end_week: 20,
            ..Default::default()
        },
    ];
    let data = TwoDayData::new(vec![DayData::new(today(), 1, courses, String::new())], true);
    assert_eq!(two_day_content_height_dp(&data).to_bits(), 125f32.to_bits());
}

fn week_data(days: Vec<DayData>) -> sleepy_app::widgets::models::WeekData {
    sleepy_app::widgets::models::WeekData::new(days, true)
}

#[test]
fn week_list_content_height_mirrors_renderer_constants() {
    // 1 天 2 课: colH = 12+14 + 14+6 + 2*16+1*3 = 81 → 6*2+81 = 93。
    let data = week_data(vec![ladder_day(1, 2)]);
    assert_eq!(
        week_list_content_height_dp(&data, &[1, 2, 3, 4, 5, 6, 7]).to_bits(),
        93f32.to_bits()
    );
    let mut before = week_data(vec![ladder_day(1, 2)]);
    before.semester_status = SemesterStatus::AfterEnd;
    assert_eq!(
        week_list_content_height_dp(&before, &[]).to_bits(),
        (12.0 + 16.0 + 81.0f32).to_bits()
    );
    let no_table = sleepy_app::widgets::models::WeekData::new(vec![], false);
    assert_eq!(
        week_list_content_height_dp(&no_table, &[]).to_bits(),
        32f32.to_bits()
    );
    // visibleDays 过滤后空 → 32。
    assert_eq!(
        week_list_content_height_dp(&data, &[5]).to_bits(),
        32f32.to_bits()
    );
}

/// 等宽替身: 每字符 10 单位(density=1 时 px 与 dp 同值)。
fn break10(text: &str, max_width: f32) -> usize {
    let fit = (max_width / 10.0).floor().max(0.0) as usize;
    fit.min(text.chars().count())
}

fn len10(t: &str) -> f32 {
    t.chars().count() as f32 * 10.0
}

#[test]
fn week_view_content_height_uses_wrapped_line_count() {
    // lineH=10, 1 天 2 课(课名 2 字, 列宽足够单行):
    // colH = 12+14 + 14+4 + (10+3)*2 = 70 → 12+70 = 82。
    let data = week_data(vec![ladder_day(1, 2)]);
    let h = week_view_content_height_dp(
        &data,
        &[],
        200.0,
        1.0,
        10.0,
        usize::MAX,
        false,
        break10,
        len10,
    );
    assert_eq!(h.to_bits(), 82f32.to_bits());
}

#[test]
fn week_view_content_height_wraps_long_names_to_two_lines() {
    // 列宽 18 → 文本宽 10 只容 1 字符 → 课名 "课101" 4 字符 → 2 行(第二行截断) → 每课 2*10+3=23。
    // colH = 26 + 18 + 23*2 = 90 → 102。
    let data = week_data(vec![ladder_day(1, 2)]);
    let h = week_view_content_height_dp(
        &data,
        &[],
        30.0,
        1.0,
        10.0,
        usize::MAX,
        false,
        break10,
        len10,
    );
    assert_eq!(h.to_bits(), 102f32.to_bits());
}

#[test]
fn week_view_content_height_static_face_takes_max_courses_per_day() {
    // 静态脸 take(1): colH = 26 + 18 + 13 = 57 → 69。
    let data = week_data(vec![ladder_day(1, 2)]);
    let h = week_view_content_height_dp(&data, &[], 200.0, 1.0, 10.0, 1, false, break10, len10);
    assert_eq!(h.to_bits(), 69f32.to_bits());
}
