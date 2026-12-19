//! screens-1 week: CourseTableView.kt DetailPanel(:2160-2246) 两栏分配/隐藏无课日/
//! week_scale 独立缩放 + CourseDisplayUtilTest.kt 逐条直译(基线 b356e2349)。
//! 基线差异记录: brief 写「隐藏无课日仅两栏生效」, 冻结实码 :2167-2169 单栏也生效,
//! 按实码实现(报告记录)。

use std::collections::{HashMap, HashSet};

use sleepy_app::screens::schedule::week::{
    clamp_week_scale, day_courses_sorted, display_name, normalize_two_column_mode,
    split_week_columns, week_column_padding_dp, week_display_days, week_lane_font_scale,
    week_lane_hide_side_label, week_panel_corner_dp, week_panel_gap_dp, week_panel_padding_dp,
};
use sleepy_core::model::Course;
use sleepy_core::prefs::keys::{KEY_GRID_USE_ALIAS, KEY_WEEK_USE_ALIAS, KEY_WIDGET_USE_ALIAS};

fn c(id: i64, day: i32, start_node: i32, step: i32) -> Course {
    Course {
        id,
        group_id: format!("g{id}"),
        table_id: 1,
        course_name: "课".to_string(),
        day,
        start_node,
        step,
        start_week: 1,
        end_week: 16,
        color: String::new(),
        ..Course::default()
    }
}

fn by_day_of(courses: &[Course]) -> HashMap<i32, Vec<Course>> {
    let mut m: HashMap<i32, Vec<Course>> = HashMap::new();
    for c in courses {
        m.entry(c.day).or_default().push(c.clone());
    }
    m
}

fn days_set(days: &[i32]) -> HashSet<i32> {
    days.iter().copied().collect()
}

// ===== week_display_days(:2167-2169): sorted + hideEmptyDays 过滤(单栏/两栏同规) =====

#[test]
fn display_days_sorted_ascending_without_filter() {
    let out = week_display_days(&days_set(&[5, 1, 7, 3]), &HashMap::new(), false);
    assert_eq!(vec![1, 3, 5, 7], out);
}

#[test]
fn hide_empty_days_filters_days_without_courses_in_both_layouts() {
    let by_day = by_day_of(&[c(1, 1, 1, 2), c(2, 4, 1, 2)]);
    let out = week_display_days(&days_set(&[1, 2, 3, 4, 5]), &by_day, true);
    assert_eq!(vec![1, 4], out);
    // 关闭开关: 无课日照样保留
    let all = week_display_days(&days_set(&[1, 2, 3, 4, 5]), &by_day, false);
    assert_eq!(vec![1, 2, 3, 4, 5], all);
}

#[test]
fn hide_empty_days_all_empty_week_yields_empty_list() {
    let out = week_display_days(&days_set(&[1, 2, 3]), &HashMap::new(), true);
    assert!(out.is_empty());
}

// ===== split_week_columns(:2176-2188) =====

#[test]
fn days_mode_splits_half_with_odd_extra_on_left() {
    let days: Vec<i32> = (1..=7).collect();
    let (l, r) = split_week_columns(&days, &HashMap::new(), true, "days").unwrap();
    // splitIdx=(7+1)/2=4 → 左 1-4 右 5-7(奇数天多的一天落左栏)
    assert_eq!(vec![1, 2, 3, 4], l);
    assert_eq!(vec![5, 6, 7], r);
}

#[test]
fn days_mode_even_days_split_equal() {
    let days: Vec<i32> = vec![1, 2, 4, 5];
    let (l, r) = split_week_columns(&days, &HashMap::new(), true, "days").unwrap();
    assert_eq!(vec![1, 2], l);
    assert_eq!(vec![4, 5], r);
}

#[test]
fn days_mode_two_days_one_each() {
    let (l, r) = split_week_columns(&[2, 6], &HashMap::new(), true, "days").unwrap();
    assert_eq!(vec![2], l);
    assert_eq!(vec![6], r);
}

#[test]
fn two_column_disabled_or_single_day_returns_none() {
    assert!(split_week_columns(&[1, 2, 3], &HashMap::new(), false, "days").is_none());
    assert!(split_week_columns(&[1], &HashMap::new(), true, "days").is_none());
    assert!(split_week_columns(&[], &HashMap::new(), true, "balance").is_none());
}

#[test]
fn balance_mode_greedy_puts_day_into_shorter_column() {
    // day1 有 3 课, 其余各 1 课: l=0,r=0 → d1 左(l3); d2/d3/d4 右(r1,2,3);
    // d5: l3<=r3 左(l4); d6: l4>r3 右(r4)。
    let mut courses = vec![c(1, 1, 1, 1), c(2, 1, 3, 1), c(3, 1, 5, 1)];
    for day in 2..=6 {
        courses.push(c(10 + day as i64, day, 1, 1));
    }
    let by_day = by_day_of(&courses);
    let days: Vec<i32> = (1..=6).collect();
    let (l, r) = split_week_columns(&days, &by_day, true, "balance").unwrap();
    assert_eq!(vec![1, 5], l);
    assert_eq!(vec![2, 3, 4, 6], r);
}

#[test]
fn balance_mode_empty_day_still_counts_weight_one() {
    // 空天也有卡头 → 权重 1(基线 :2181 coerceAtLeast(1))。
    // 全空 6 天: d1 左(l1); d2 右(r1); d3 左(l2); d4 右(r2); d5 左(l3); d6 右(r3)。
    let days: Vec<i32> = (1..=6).collect();
    let (l, r) = split_week_columns(&days, &HashMap::new(), true, "balance").unwrap();
    assert_eq!(vec![1, 3, 5], l);
    assert_eq!(vec![2, 4, 6], r);
}

#[test]
fn balance_mode_tie_goes_left() {
    // l==r 时进左栏(:2183 if l<=r)。两天平权 → 左 1 右 2。
    let (l, r) = split_week_columns(&[1, 2], &HashMap::new(), true, "balance").unwrap();
    assert_eq!(vec![1], l);
    assert_eq!(vec![2], r);
}

#[test]
fn unknown_mode_falls_back_to_days_split() {
    let days: Vec<i32> = (1..=5).collect();
    let (l, r) = split_week_columns(&days, &HashMap::new(), true, "whatever").unwrap();
    assert_eq!(vec![1, 2, 3], l);
    assert_eq!(vec![4, 5], r);
}

#[test]
fn hide_empty_days_then_split_uses_remaining_days() {
    // 6 可见天, 2 天无课 → 过滤后 4 天, days 模式 2+2。
    let by_day = by_day_of(&[c(1, 1, 1, 2), c(2, 3, 1, 2), c(3, 4, 1, 2), c(4, 6, 1, 2)]);
    let days = week_display_days(&days_set(&[1, 2, 3, 4, 5, 6]), &by_day, true);
    assert_eq!(vec![1, 3, 4, 6], days);
    let (l, r) = split_week_columns(&days, &by_day, true, "days").unwrap();
    assert_eq!(vec![1, 3], l);
    assert_eq!(vec![4, 6], r);
}

// ===== week_scale 独立缩放(AppPrefs.kt:919-922) =====

#[test]
fn week_scale_clamps_to_07_13() {
    assert_eq!(clamp_week_scale(0.5).to_bits(), 0.7f32.to_bits());
    assert_eq!(clamp_week_scale(2.0).to_bits(), 1.3f32.to_bits());
    assert_eq!(clamp_week_scale(1.0).to_bits(), 1.0f32.to_bits());
    // 二进制精确值 0.75/1.25 不被钳
    assert_eq!(clamp_week_scale(0.75).to_bits(), 0.75f32.to_bits());
    assert_eq!(clamp_week_scale(1.25).to_bits(), 1.25f32.to_bits());
}

#[test]
fn two_column_mode_normalizes_to_balance_or_days() {
    assert_eq!("balance", normalize_two_column_mode("balance"));
    assert_eq!("days", normalize_two_column_mode("days"));
    assert_eq!("days", normalize_two_column_mode("BALANCE"));
    assert_eq!("days", normalize_two_column_mode(""));
}

// ===== 单栏面板几何(:2222-2226): 圆角 16×scale×ratio, padding 12×scale, 间距 10×scale =====

#[test]
fn week_panel_geometry_scales() {
    assert_eq!(week_panel_corner_dp(0.5, 1.0).to_bits(), 8.0f32.to_bits());
    assert_eq!(week_panel_corner_dp(2.0, 0.5).to_bits(), 16.0f32.to_bits());
    assert_eq!(week_panel_padding_dp(0.5).to_bits(), 6.0f32.to_bits());
    assert_eq!(week_panel_gap_dp(2.0).to_bits(), 20.0f32.to_bits());
}

// ===== P2-1(修复轮1): 两栏 DayColumn 栏内边距 10×scale, 与单栏 12 分值 =====

#[test]
fn week_column_padding_is_10_scaled_distinct_from_single_panel_12() {
    // 基线 CourseTableView.kt:2276 DayColumn .padding(sd(10f));
    // 单栏面板 :2225 .padding(sd(12f))。两栏若喂单栏 12 即差 2dp×scale。
    assert_eq!(week_column_padding_dp(1.0).to_bits(), 10.0f32.to_bits());
    assert_eq!(week_column_padding_dp(0.5).to_bits(), 5.0f32.to_bits());
    assert_eq!(week_column_padding_dp(1.3).to_bits(), 13.0f32.to_bits());
    assert_ne!(
        week_column_padding_dp(1.0).to_bits(),
        week_panel_padding_dp(1.0).to_bits(),
        "两栏栏内边距与单栏面板内边距是两个单点值"
    );
}

// ===== 单栏天卡片课程排序(:2237): byDay[day].sortedBy { startNode }(稳定) =====

#[test]
fn day_courses_sorted_by_start_node_stable() {
    let a = c(1, 1, 5, 2);
    let b = c(2, 1, 1, 2);
    let d = c(3, 1, 1, 4);
    let out = day_courses_sorted(&[a.clone(), b.clone(), d.clone()]);
    // startNode 1 的 b/d 保持输入相对序(稳定排序)
    assert_eq!(vec![2, 3, 1], out.iter().map(|x| x.id).collect::<Vec<_>>());
}

// ===== CourseDisplayUtilTest.kt 逐条(:26-52) =====

fn named(name: &str, alias: &str) -> Course {
    let mut course = c(1, 1, 3, 2);
    course.course_name = name.to_string();
    course.alias = alias.to_string();
    course
}

#[test]
fn switch_off_returns_original_name() {
    assert_eq!("高等数学", display_name(&named("高等数学", "高数"), false));
}

#[test]
fn switch_on_with_alias_returns_alias() {
    assert_eq!("高数", display_name(&named("高等数学", "高数"), true));
}

#[test]
fn switch_on_with_blank_alias_falls_back_to_original() {
    for alias in ["", "   "] {
        assert_eq!("大学英语", display_name(&named("大学英语", alias), true));
    }
}

#[test]
fn lambda_overload_delegates_to_boolean_version() {
    let course = named("数据结构", "DS");
    let by_pred = |c: &Course| !c.alias.trim().is_empty();
    assert_eq!("DS", display_name(&course, by_pred(&course)));
    assert_eq!("数据结构", display_name(&course, false));
}

#[test]
fn alias_trim_keeps_inner_whitespace() {
    // Kotlin trim 只剥两端空白
    assert_eq!("高 数", display_name(&named("高等数学", "  高 数  "), true));
}

// ===== 别名三开关独立(core prefs keys 同源, AppPrefs.kt:141-143) =====

#[test]
fn alias_scene_keys_are_three_independent_switches() {
    assert_eq!("week_use_alias", KEY_WEEK_USE_ALIAS);
    assert_eq!("grid_use_alias", KEY_GRID_USE_ALIAS);
    assert_eq!("widget_use_alias", KEY_WIDGET_USE_ALIAS);
}
// ===== 修复轮1 F2: display_name 必须走 Kotlin trim(CourseDisplayUtil.kt:20) =====
// 三向分叉码点: U+2007 Kotlin 剥/Rust str::trim 不剥; U+0085 Rust 剥/Kotlin 不剥;
// U+001C Kotlin 剥/Rust str::trim 不剥。ASCII 空格测试测不出这三处。

#[test]
fn alias_trim_strips_figure_space_u2007_like_kotlin() {
    assert_eq!(
        "高数",
        display_name(&named("高等数学", "\u{2007}高数\u{2007}"), true)
    );
}

#[test]
fn alias_trim_keeps_nel_u0085_like_kotlin() {
    // NEL 不是 Kotlin Char.isWhitespace: 两端保留, 别名非空不回退原名。
    assert_eq!(
        "\u{0085}高数\u{0085}",
        display_name(&named("高等数学", "\u{0085}高数\u{0085}"), true)
    );
}

#[test]
fn alias_trim_strips_file_separator_u001c_like_kotlin() {
    assert_eq!(
        "高数",
        display_name(&named("高等数学", "\u{001C}高数\u{001F}"), true)
    );
}

#[test]
fn alias_of_only_kotlin_whitespace_falls_back_but_nel_alias_does_not() {
    // 全 U+2007 别名: Kotlin trim 后为空 → 回退原名。
    assert_eq!(
        "大学英语",
        display_name(&named("大学英语", "\u{2007}\u{2007}"), true)
    );
    // 全 NEL 别名: Kotlin trim 后非空 → 原样展示。
    assert_eq!(
        "\u{0085}",
        display_name(&named("大学英语", "\u{0085}"), true)
    );
}

// ===== P1-1(修复轮1): 冲突栏字号压缩与极窄栏判型(CourseTableView.kt:2425-2440) =====

#[test]
fn week_lane_font_scale_linear_below_150_floor_06() {
    assert_eq!(week_lane_font_scale(150.0).to_bits(), 1.0f32.to_bits());
    assert_eq!(
        week_lane_font_scale(300.0).to_bits(),
        1.0f32.to_bits(),
        ">=150 保现状"
    );
    assert_eq!(
        week_lane_font_scale(75.0).to_bits(),
        0.6f32.to_bits(),
        "75/150=0.5 -> 0.6 封底"
    );
    assert!(
        (week_lane_font_scale(120.0) - 0.8).abs() < 1e-6,
        "120/150 线性"
    );
}

#[test]
fn week_lane_hide_side_label_below_110() {
    assert!(week_lane_hide_side_label(109.9));
    assert!(!week_lane_hide_side_label(110.0));
    assert!(!week_lane_hide_side_label(150.0));
}
