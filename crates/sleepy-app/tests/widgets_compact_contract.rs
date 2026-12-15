//! 紧凑窗列选取/三天窗口/最小档映射 + WeekGridWideWindowCore + sanitizeTimeJsonForDisplay
//! (b356e2349)契约。基线测试: WidgetVariantRenderTest compact/minimum 用例 +
//! WidgetCompactWindowOrderTest 3 例(顺序锁顺序本身) + WeekGridWideWindowCoreTest 9 例。
//! sanitize 的键序保持与空白规整为自建契约锁(基线无专属单测)。

use chrono::{Datelike, NaiveDate};
use sleepy_app::widgets::geometry::{
    compact_shown_days, compact_window_dates, intersect_period_span,
    sanitize_time_json_for_display, visible_dates, visible_days_for_render, visible_periods,
    week_grid_minimum_today_data, week_view_compact_columns, wide_capacity, wide_periods,
    PeriodWindow, WeekGridWideLabelSide, WeekGridWideMode, WeekGridWideSettings, WidePeriod,
};
use sleepy_app::widgets::models::{DayData, WeekData, WeekDisplayStatus};
use sleepy_core::model::Course;

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

fn course(name: &str, start_node: i32) -> Course {
    Course {
        course_name: name.into(),
        day: 2,
        start_node,
        step: 2,
        start_week: 1,
        end_week: 16,
        color: "#FF6750A4".into(),
        ..Default::default()
    }
}

/// 全 7 天都有课(2026-08-31 周一起)。
fn week_all_days() -> WeekData {
    WeekData::new(
        (1..=7)
            .map(|dow| {
                DayData::new(
                    d(2026, 8, 31) + chrono::Duration::days(dow as i64 - 1),
                    dow,
                    vec![course(&format!("day{dow} 课"), 1)],
                    String::new(),
                )
            })
            .collect(),
        true,
    )
}

/// 只有周四有课。
fn week_only_thursday() -> WeekData {
    let mut data = week_all_days();
    for day in &mut data.days {
        if day.day_of_week != 4 {
            day.courses.clear();
        } else {
            day.courses = vec![course("周四课", 1)];
        }
    }
    data
}

const ALL_VISIBLE: [i32; 7] = [1, 2, 3, 4, 5, 6, 7];

// ---- weekViewCompactColumns ----

#[test]
fn compact_columns_center_on_today() {
    assert_eq!(
        week_view_compact_columns(&week_all_days(), 3, 3),
        vec![2, 3, 4]
    );
}

#[test]
fn compact_columns_skip_empty_days() {
    assert_eq!(
        week_view_compact_columns(&week_only_thursday(), 3, 3),
        vec![3, 4]
    );
}

#[test]
fn compact_columns_include_today_even_if_empty() {
    let cols = week_view_compact_columns(&week_only_thursday(), 3, 3);
    assert!(cols.contains(&3));
    assert!(cols.contains(&4));
}

// ---- compactWindowDates ----

#[test]
fn compact_window_today_first_is_today_plus_two() {
    let wed = d(2026, 9, 2);
    assert_eq!(
        compact_window_dates(wed, true, wed),
        vec![
            wed,
            wed + chrono::Duration::days(1),
            wed + chrono::Duration::days(2)
        ]
    );
}

#[test]
fn compact_window_today_first_sunday_rolls_into_next_week() {
    let sun = d(2026, 9, 6);
    assert_eq!(
        compact_window_dates(sun, true, sun),
        vec![
            sun,
            sun + chrono::Duration::days(1),
            sun + chrono::Duration::days(2)
        ]
    );
}

#[test]
fn compact_window_today_second_monday_includes_last_sunday() {
    let mon = d(2026, 8, 31);
    assert_eq!(
        compact_window_dates(mon, false, mon),
        vec![
            mon - chrono::Duration::days(1),
            mon,
            mon + chrono::Duration::days(1)
        ]
    );
}

#[test]
fn compact_window_anchors_nearest_busy_day_when_display_auto_jumps() {
    let today = d(2026, 9, 2);
    let nearest = d(2026, 9, 5);
    assert_eq!(
        compact_window_dates(today, true, nearest),
        vec![
            nearest,
            nearest + chrono::Duration::days(1),
            nearest + chrono::Duration::days(2)
        ]
    );
    assert_eq!(
        compact_window_dates(today, false, nearest),
        vec![
            nearest - chrono::Duration::days(1),
            nearest,
            nearest + chrono::Duration::days(1)
        ]
    );
}

// ---- compactShownDays ----

fn cross_week_window() -> Vec<DayData> {
    let mon = d(2026, 8, 31);
    vec![
        DayData::new(
            mon - chrono::Duration::days(1),
            7,
            vec![course("上周日课", 1)],
            String::new(),
        ),
        DayData::new(mon, 1, vec![course("周一课", 1)], String::new()),
        DayData::new(
            mon + chrono::Duration::days(1),
            2,
            vec![course("下周二课", 1)],
            String::new(),
        ),
    ]
}

#[test]
fn compact_shown_days_prefers_window_in_date_order_across_weeks() {
    let mut data = week_all_days();
    data.compact_window = cross_week_window();
    let shown = compact_shown_days(&data, &ALL_VISIBLE, 1);
    let mon = d(2026, 8, 31);
    assert_eq!(
        shown.iter().map(|s| s.date).collect::<Vec<_>>(),
        vec![
            mon - chrono::Duration::days(1),
            mon,
            mon + chrono::Duration::days(1)
        ],
        "跨周窗口按日期升序, 不得按 dayOfWeek 重排"
    );
}

#[test]
fn compact_shown_days_window_respects_visible_days_and_defends_empty_filter() {
    let mut data = week_all_days();
    data.compact_window = cross_week_window();
    let mon = d(2026, 8, 31);
    let hidden_sunday = compact_shown_days(&data, &[1, 2], 1);
    assert_eq!(
        hidden_sunday.iter().map(|s| s.date).collect::<Vec<_>>(),
        vec![mon, mon + chrono::Duration::days(1)]
    );
    assert_eq!(
        compact_shown_days(&data, &[5], 1).len(),
        3,
        "过滤后为空 → 回退全窗口"
    );
}

#[test]
fn compact_shown_days_falls_back_to_legacy_columns_without_window() {
    let shown = compact_shown_days(&week_all_days(), &ALL_VISIBLE, 3);
    assert_eq!(
        shown.iter().map(|s| s.day_of_week).collect::<Vec<_>>(),
        vec![2, 3, 4]
    );
}

// ---- visibleDaysForRender(WidgetCompactWindowOrderTest 3 例, 顺序锁) ----

fn order_days() -> Vec<DayData> {
    vec![
        DayData::new(d(2026, 10, 18), 7, vec![], String::new()),
        DayData::new(d(2026, 10, 19), 1, vec![], String::new()),
        DayData::new(d(2026, 10, 20), 2, vec![], String::new()),
    ]
}

#[test]
fn keep_date_order_preserves_window_order_across_week_boundary() {
    let out = visible_days_for_render(&order_days(), &ALL_VISIBLE, true);
    assert_eq!(
        out.iter().map(|s| s.date).collect::<Vec<_>>(),
        vec![d(2026, 10, 18), d(2026, 10, 19), d(2026, 10, 20)]
    );
}

#[test]
fn regular_tier_still_sorts_columns_by_day_of_week() {
    let out = visible_days_for_render(&order_days(), &ALL_VISIBLE, false);
    assert_eq!(
        out.iter().map(|s| s.date).collect::<Vec<_>>(),
        vec![d(2026, 10, 19), d(2026, 10, 20), d(2026, 10, 18)]
    );
}

#[test]
fn visible_day_filter_still_applies_in_date_order_mode() {
    let out = visible_days_for_render(&order_days(), &[1, 2, 3, 4, 5], true);
    assert_eq!(
        out.iter().map(|s| s.date).collect::<Vec<_>>(),
        vec![d(2026, 10, 19), d(2026, 10, 20)]
    );
}

// ---- weekGridMinimumTodayData ----

#[test]
fn minimum_maps_today_day_to_widget_data() {
    let wd = week_all_days();
    let today = d(2026, 9, 2);
    let mapped = week_grid_minimum_today_data(&wd, today);
    assert_eq!(mapped.date, today);
    assert_eq!(
        mapped
            .courses
            .iter()
            .map(|c| c.course_name.clone())
            .collect::<Vec<_>>(),
        vec!["day3 课"]
    );
    assert_eq!(mapped.time_json, wd.days[2].time_json);
    assert!(mapped.has_table);
    assert_eq!(mapped.theme_key, wd.theme_key);
    assert_eq!(mapped.is_dark, wd.is_dark);
    assert_eq!(mapped.semester_status, wd.semester_status);
    assert!(mapped.is_today);
}

#[test]
fn minimum_maps_missing_today_to_empty_courses_not_no_table() {
    let mut wd = week_all_days();
    for day in &mut wd.days {
        day.courses.clear();
    }
    let mapped = week_grid_minimum_today_data(&wd, d(2026, 9, 2));
    assert!(mapped.has_table);
    assert!(mapped.courses.is_empty());
}

#[test]
fn minimum_no_table_passes_through() {
    let mut wd = week_all_days();
    wd.has_table = false;
    let mapped = week_grid_minimum_today_data(&wd, d(2026, 9, 2));
    assert!(!mapped.has_table);
}

#[test]
fn minimum_nearest_busy_prefers_explicit_target_then_first_busy_then_min_date() {
    let mut wd = week_all_days();
    wd.week_display_status = WeekDisplayStatus::NearestBusyDay;
    // 显式 target 优先(整周 minBy=周一, 不一定是跳转目标)。
    wd.nearest_busy_target_date = Some(d(2026, 9, 4));
    let mapped = week_grid_minimum_today_data(&wd, d(2026, 9, 2));
    assert_eq!(mapped.date, d(2026, 9, 4));
    assert!(!mapped.is_today);
    assert_eq!(
        mapped.week_display_status,
        WeekDisplayStatus::NearestBusyDay
    );
    // 无显式 target → 首个有课日。
    wd.nearest_busy_target_date = None;
    for day in &mut wd.days {
        if day.day_of_week < 5 {
            day.courses.clear();
        }
    }
    let mapped = week_grid_minimum_today_data(&wd, d(2026, 9, 2));
    assert_eq!(mapped.date, d(2026, 9, 4));
    // 全空 → minBy date(周一)。
    for day in &mut wd.days {
        day.courses.clear();
    }
    let mapped = week_grid_minimum_today_data(&wd, d(2026, 9, 2));
    assert_eq!(mapped.date, d(2026, 8, 31));
    // 零天 → today。
    let empty = WeekData::new(vec![], true);
    let mut empty = empty;
    empty.week_display_status = WeekDisplayStatus::NearestBusyDay;
    let mapped = week_grid_minimum_today_data(&empty, d(2026, 9, 2));
    assert_eq!(mapped.date, d(2026, 9, 2));
    assert!(mapped.courses.is_empty());
}

// ---- WeekGridWideWindowCore(9 例逐值) ----

fn wide_periods_fixture() -> Vec<WidePeriod> {
    (1..=12)
        .map(|i| WidePeriod {
            node: i,
            start_minute: Some(480 + (i - 1) * 60),
            end_minute: Some(525 + (i - 1) * 60),
        })
        .collect()
}

fn win(now: i32) -> PeriodWindow {
    visible_periods(&wide_periods_fixture(), now, 4)
}

#[test]
fn wide_defaults_are_vertical_and_left() {
    let s = WeekGridWideSettings::default();
    assert_eq!(s.mode, WeekGridWideMode::Vertical);
    assert_eq!(s.label_side, WeekGridWideLabelSide::Left);
}

#[test]
fn wide_three_dates_retain_chronological_order_across_week_month_and_year() {
    for today in [d(2026, 11, 1), d(2026, 12, 31)] {
        let expect: Vec<NaiveDate> = (0..3).map(|i| today + chrono::Duration::days(i)).collect();
        assert_eq!(visible_dates(today, WeekGridWideMode::Horizontal), expect);
    }
}

#[test]
fn wide_seven_columns_always_start_monday_even_on_sunday() {
    let days = visible_dates(d(2026, 11, 1), WeekGridWideMode::Vertical);
    let dows: Vec<u32> = days
        .iter()
        .map(|dt| dt.weekday().number_from_monday())
        .collect();
    assert_eq!(dows, vec![1, 2, 3, 4, 5, 6, 7]);
    assert_eq!(days[0], d(2026, 10, 26));
}

#[test]
fn wide_advances_at_each_individual_end_including_breaks() {
    assert_eq!(
        win(524),
        PeriodWindow {
            start_index: 0,
            count: 4
        }
    );
    assert_eq!(
        win(525),
        PeriodWindow {
            start_index: 1,
            count: 4
        }
    );
    assert_eq!(
        win(539),
        PeriodWindow {
            start_index: 1,
            count: 4
        }
    );
    assert_eq!(
        win(585),
        PeriodWindow {
            start_index: 2,
            count: 4
        }
    );
    assert_eq!(
        win(645),
        PeriodWindow {
            start_index: 3,
            count: 4
        }
    );
}

#[test]
fn wide_end_of_day_clamps_to_last_four_real_periods() {
    assert_eq!(
        win(23 * 60),
        PeriodWindow {
            start_index: 8,
            count: 4
        }
    );
    assert_eq!(
        visible_periods(&wide_periods_fixture(), 23 * 60, 6),
        PeriodWindow {
            start_index: 6,
            count: 6
        }
    );
    assert_eq!(
        visible_periods(&wide_periods_fixture(), 0, 1),
        PeriodWindow {
            start_index: 0,
            count: 4
        }
    );
}

#[test]
fn wide_long_course_remains_one_clipped_span_with_one_row_at_end() {
    assert_eq!(intersect_period_span(0, 4, win(0)), Some((0, 3)));
    assert_eq!(intersect_period_span(0, 4, win(525)), Some((0, 2)));
    assert_eq!(intersect_period_span(0, 4, win(585)), Some((0, 1)));
    assert_eq!(intersect_period_span(0, 4, win(645)), Some((0, 0)));
    assert_eq!(intersect_period_span(0, 4, win(705)), None);
}

#[test]
fn wide_four_separate_classes_keep_four_separate_spans() {
    let spans: Vec<Option<(i32, i32)>> = (0..4)
        .map(|i| intersect_period_span(i, i + 1, win(0)))
        .collect();
    assert_eq!(
        spans,
        vec![Some((0, 0)), Some((1, 1)), Some((2, 2)), Some((3, 3))]
    );
}

#[test]
fn wide_empty_short_and_missing_time_do_not_invent_periods() {
    assert_eq!(
        visible_periods(&[], 900, 4),
        PeriodWindow {
            start_index: 0,
            count: 0
        }
    );
    assert_eq!(
        visible_periods(&wide_periods_fixture()[..2], 900, 4),
        PeriodWindow {
            start_index: 0,
            count: 2
        }
    );
    let mut missing = wide_periods_fixture();
    missing[1] = WidePeriod {
        node: 2,
        start_minute: None,
        end_minute: None,
    };
    assert_eq!(
        visible_periods(&missing, 900, 4),
        PeriodWindow {
            start_index: 1,
            count: 4
        }
    );
}

#[test]
fn wide_non_contiguous_nodes_still_use_physical_row_indices() {
    let sparse: Vec<WidePeriod> = wide_periods_fixture()
        .into_iter()
        .enumerate()
        .map(|(i, p)| WidePeriod {
            node: 3 + i as i32 * 2,
            ..p
        })
        .collect();
    assert_eq!(
        visible_periods(&sparse, 525, 4),
        PeriodWindow {
            start_index: 1,
            count: 4
        }
    );
}

// ---- wide periods 解析(WeekGridWideRenderer.periods) ----

#[test]
fn wide_periods_parses_node_default_and_sorts_by_node() {
    let json = r#"[{"node":3,"start":"10:00","end":"10:45"},{"start":"08:00","end":"08:45"},{"node":2,"start":"08:55","end":"09:40"}]"#;
    let periods = wide_periods(json);
    assert_eq!(periods.len(), 3);
    assert_eq!(
        periods.iter().map(|p| p.node).collect::<Vec<_>>(),
        vec![2, 2, 3],
        "无 node 键补 index+1=2, 稳定排序保持输入序"
    );
    assert_eq!(periods[0].start_minute, Some(480));
    assert_eq!(periods[1].start_minute, Some(8 * 60 + 55));
    assert_eq!(periods[2].end_minute, Some(645));
}

#[test]
fn wide_periods_bad_json_returns_empty_and_bad_rows_are_skipped() {
    assert!(wide_periods("not json").is_empty());
    assert!(wide_periods("{}").is_empty(), "非数组 → 空");
    let json = r#"[{"node":1,"start":"08:00","end":"08:45"},7,{"node":2,"start":"bad","end":""}]"#;
    let periods = wide_periods(json);
    assert_eq!(periods.len(), 2, "非对象行跳过");
    assert_eq!(periods[1].start_minute, None);
    assert_eq!(periods[1].end_minute, None);
}

#[test]
fn wide_periods_node_follows_org_json_opt_int_semantics() {
    // W5: 基线 optInt("node", index+1) — Number 整数直取截 i32 / 浮点向零截断;
    // String 经 Integer.parseInt(Unicode Nd 含全角, 不 trim); 其余类型/非法 → 回退。
    let json = "[\
        {\"node\":\"7\",\"start\":\"08:00\",\"end\":\"08:45\"},\
        {\"node\":\"\u{FF12}\",\"start\":\"09:00\",\"end\":\"09:45\"},\
        {\"node\":9.7,\"start\":\"10:00\",\"end\":\"10:45\"},\
        {\"node\":-3.9,\"start\":\"11:00\",\"end\":\"11:45\"},\
        {\"node\":true,\"start\":\"12:00\",\"end\":\"12:45\"},\
        {\"node\":null,\"start\":\"13:00\",\"end\":\"13:45\"},\
        {\"node\":\"bad\",\"start\":\"14:00\",\"end\":\"14:45\"},\
        {\"node\":{},\"start\":\"15:00\",\"end\":\"15:45\"},\
        {\"node\":[9],\"start\":\"16:00\",\"end\":\"16:45\"},\
        {\"node\":\" 8\",\"start\":\"17:00\",\"end\":\"17:45\"},\
        {\"node\":\"\u{1D7D8}\",\"start\":\"18:00\",\"end\":\"18:45\"}\
    ]";
    let periods = wide_periods(json);
    // 按原始行序核对: (行号, 期望 node)。用 start 分钟锚回原始行。
    // 行 9 字符串 " 8" 带前导空格 → Integer.parseInt 不 trim 失败 → 回退行号+1=10;
    // 行 10 增补平面数字 → 代理半字拒绝 → 回退 11。
    let expected = [
        (0, 7),
        (1, 2),
        (2, 9),
        (3, -3),
        (4, 5),
        (5, 6),
        (6, 7),
        (7, 8),
        (8, 9),
        (9, 10),
        (10, 11),
    ];
    for (row, want) in expected {
        let start = 8 * 60 + row as i32 * 60;
        let p = periods
            .iter()
            .find(|p| p.start_minute == Some(start))
            .unwrap_or_else(|| panic!("行 {row} 应保留"));
        assert_eq!(p.node, want, "行 {row} node 语义不符");
    }
}

#[test]
fn wide_capacity_floors_and_clamps_at_four() {
    // floor((heightPx/density − 12) / (36*font)), 至少 4。
    assert_eq!(wide_capacity(1200.0, 2.0, 1.0), 16);
    assert_eq!(wide_capacity(80.0, 2.0, 1.0), 4);
    assert_eq!(wide_capacity(1200.0, 2.0, 2.0), 8);
    // fontScale < 1 按 1 算。
    assert_eq!(wide_capacity(1200.0, 2.0, 0.5), 16);
}

// ---- sanitizeTimeJsonForDisplay(自建契约锁: 只规整可解析且带空白的钟面) ----

#[test]
fn sanitize_returns_original_when_parse_fails() {
    assert_eq!(sanitize_time_json_for_display("not json"), "not json");
    assert_eq!(sanitize_time_json_for_display("{}"), "{}");
    assert_eq!(sanitize_time_json_for_display(""), "");
}

#[test]
fn sanitize_returns_original_verbatim_when_nothing_changed() {
    let src = r#"[{"node":1,"start":"08:00","end":"08:45"}]"#;
    assert_eq!(
        sanitize_time_json_for_display(src),
        src,
        "无变化必须原串原样返回(键序/空白逐字节)"
    );
    // 不可解析的脏值保持可诊断, 不修不删。
    let dirty = r#"[{"node":1,"start":" 8:0 ","end":"25:00"}]"#;
    assert_eq!(sanitize_time_json_for_display(dirty), dirty);
    // 非字符串 start 不动。
    let numeric = r#"[{"node":1,"start":480,"end":"08:45"}]"#;
    assert_eq!(sanitize_time_json_for_display(numeric), numeric);
}

#[test]
fn sanitize_trims_parseable_clocks_and_preserves_key_order() {
    let src = "[{\"end\":\" 08:45 \",\"node\":1,\"start\":\" 08:00\",\"extra\":\" x \"}]";
    let out = sanitize_time_json_for_display(src);
    assert_eq!(
        out, "[{\"end\":\"08:45\",\"node\":1,\"start\":\"08:00\",\"extra\":\" x \"}]",
        "只 trim 可解析的 start/end; 其余键值与键序不变; 无空格紧凑序列化"
    );
}

#[test]
fn sanitize_skips_non_object_rows_but_processes_the_rest() {
    let src = "[7,{\"node\":1,\"start\":\" 08:00\",\"end\":\"08:45\"}]";
    let out = sanitize_time_json_for_display(src);
    assert_eq!(
        out,
        "[7,{\"node\":1,\"start\":\"08:00\",\"end\":\"08:45\"}]"
    );
}

#[test]
fn sanitize_trim_follows_kotlin_char_whitespace_not_rust() {
    // W3: U+001C/1F 属 Kotlin 空白 → 剥且序列化; NEL U+0085 非空白 → 原串不动。
    // 1C/1F 用 JSON \u 转义写入(裸控制符是非法 JSON, 解析器宽容度归递延 sanitize 口径项)。
    let src = "[{\"node\":1,\"start\":\"\\u001C08:00\\u001F\",\"end\":\"08:45\"}]";
    assert_eq!(
        sanitize_time_json_for_display(src),
        "[{\"node\":1,\"start\":\"08:00\",\"end\":\"08:45\"}]",
        "1C/1F 包裹的可解析钟面必须 trim"
    );
    let nel = "[{\"node\":1,\"start\":\"\u{85}08:00\u{85}\",\"end\":\"08:45\"}]";
    assert_eq!(
        sanitize_time_json_for_display(nel),
        nel,
        "NEL 非 Kotlin 空白 → 原串逐字节"
    );
}
