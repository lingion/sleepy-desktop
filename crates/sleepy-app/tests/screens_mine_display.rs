//! 课表设置页契约 (screens-4 批, 单元 4)。
//! 安卓对照: DisplaySliderGhostPipelineTest.kt (5 幽灵用例+恰四滑杆),
//! GlassDisplaySliderInputTest.kt (量化三用例),
//! ScheduleDisplaySpacingContractTest.kt (复杂分组内距+首行分隔线),
//! SettingsNavigationStructureTest (General 不再持有 start_view/week_two_column).
//! 基线证据: ScheduleDisplayScreen.kt:47-70 (基线一次捕获), :71-166 (六滑杆配置),
//! :116-120 (stack/fold/rail 序 + indexOfFirst.coerceAtLeast(0)), :178-181 (展开默认 false),
//! :200-244 (卡序), :257-277 (DisplaySlider);
//! GlassSlider.kt:96-97 (基线 coerceIn + abs>epsilon);
//! ScheduleDisplayGroups.kt:91-244 (共同), :248-287 (周), :290-372 (网格), :375-413 (节假日)。

use sleepy_app::screens::mine::settings::display::{
    common_rows, display_content_sliders, grid_rows, holiday_rows, inset_value_text,
    normalized_nearest_trigger, quantize_inset, quantize_scale, scale_value_text,
    selected_conflict_index, selected_start_view, selected_two_column_mode_days,
    slider_ghost_visible, toggle_visible_day, week_rows, CommonRowKind, DisplayRowKind,
    DisplaySection, DisplaySliderConfig, DisplaySliderState, RICH_GROUP_HORIZONTAL_INSET_DP,
    RICH_GROUP_VERTICAL_INSET_DP,
};

fn slider(config: DisplaySliderConfig, value: f32) -> DisplaySliderState {
    DisplaySliderState::enter(value, config)
}

fn grid_scale_config() -> DisplaySliderConfig {
    display_content_sliders(DisplaySection::All, "rail")
        .into_iter()
        .find(|c| c.key == "grid_scale")
        .expect("grid_scale")
}

#[test]
fn rich_group_insets_are_20_and_16() {
    assert_eq!(RICH_GROUP_HORIZONTAL_INSET_DP, 20.0);
    assert_eq!(RICH_GROUP_VERTICAL_INSET_DP, 16.0);
}

#[test]
fn default_page_has_exactly_four_sliders_grid_week_corner_then_rail() {
    let sliders = display_content_sliders(DisplaySection::All, "rail");
    let keys: Vec<&str> = sliders.iter().map(|s| s.key).collect();
    assert_eq!(
        keys,
        vec![
            "grid_scale",
            "week_scale",
            "corner_ratio",
            "conflict_rail_inset"
        ]
    );
}

#[test]
fn conflict_style_switches_the_fourth_slider_and_order() {
    for (style, key, label) in [
        ("stack", "conflict_stack_inset", "叠层偏移量"),
        ("fold", "conflict_fold_size", "折角幅度"),
        ("rail", "conflict_rail_inset", "右缘让宽"),
    ] {
        let sliders = display_content_sliders(DisplaySection::Conflict, style);
        assert_eq!(sliders.len(), 1);
        assert_eq!(sliders[0].key, key);
        assert_eq!(
            sleepy_app::render::strings::resolve_string(sliders[0].label),
            label
        );
    }
    // 未知样式 indexOfFirst=-1 → coerceAtLeast(0) → stack (缺陷保留)。
    assert_eq!(selected_conflict_index("unknown"), 0);
    assert_eq!(selected_conflict_index("stack"), 0);
    assert_eq!(selected_conflict_index("fold"), 1);
    assert_eq!(selected_conflict_index("rail"), 2);
    let unknown = display_content_sliders(DisplaySection::Conflict, "unknown");
    assert_eq!(unknown[0].key, "conflict_stack_inset");
}

#[test]
fn section_filters_slider_groups() {
    let grid: Vec<&str> = display_content_sliders(DisplaySection::Grid, "rail")
        .iter()
        .map(|s| s.key)
        .collect();
    assert_eq!(grid, vec!["grid_scale", "corner_ratio"]);
    let week: Vec<&str> = display_content_sliders(DisplaySection::Week, "rail")
        .iter()
        .map(|s| s.key)
        .collect();
    assert_eq!(week, vec!["week_scale"]);
}

#[test]
fn slider_ranges_epsilions_and_labels_match_baseline() {
    let sliders = display_content_sliders(DisplaySection::All, "stack");
    let grid = &sliders[0];
    assert_eq!((grid.range_start, grid.range_end), (0.7, 1.3));
    assert_eq!(grid.epsilon, 0.025);
    assert_eq!(
        sleepy_app::render::strings::resolve_string(grid.label),
        "网格视图缩放"
    );
    let corner = &sliders[2];
    assert_eq!((corner.range_start, corner.range_end), (0.0, 2.0));
    assert_eq!(
        sleepy_app::render::strings::resolve_string(corner.label),
        "卡片圆角"
    );
    let inset = &sliders[3];
    assert_eq!((inset.range_start, inset.range_end), (4.0, 20.0));
    assert_eq!(inset.epsilon, 0.5);
    let fold = display_content_sliders(DisplaySection::Conflict, "fold");
    assert_eq!((fold[0].range_start, fold[0].range_end), (8.0, 28.0));
}

#[test]
fn value_text_formats_percent_truncated_and_dp_truncated() {
    assert_eq!(scale_value_text(1.0), "100%");
    assert_eq!(scale_value_text(0.7), "70%");
    assert_eq!(scale_value_text(1.299), "129%");
    assert_eq!(inset_value_text(7.9), "7dp");
    assert_eq!(inset_value_text(20.0), "20dp");
}

#[test]
fn non_glass_drag_quantizes_immediately_scale_trunc_inset_round() {
    // Kotlin (it*20).toInt()/20f: 截断 (向零), 不是 round。
    assert!((quantize_scale(1.12) - 1.1).abs() < 1e-6);
    assert!((quantize_scale(1.02) - 1.0).abs() < 1e-6);
    assert!((quantize_scale(0.999) - 0.95).abs() < 1e-6);
    assert_eq!(quantize_inset(7.5), 8.0);
    assert_eq!(quantize_inset(7.4), 7.0);
}

#[test]
fn page_entry_shows_no_ghost() {
    let state = slider(grid_scale_config(), 1.0);
    assert!(!state.ghost_visible());
}

#[test]
fn dragging_away_shows_ghost_and_value_changes_non_glass() {
    let mut state = slider(grid_scale_config(), 1.0);
    state.drag(1.12, false);
    assert!((state.value - 1.1).abs() < 1e-6);
    assert!(state.ghost_visible());
}

#[test]
fn ghost_survives_release_baseline_is_page_entry_not_last_persist() {
    let mut state = slider(grid_scale_config(), 1.0);
    state.drag(1.12, false);
    let persisted = state.release(false);
    assert_eq!(persisted, state.value);
    assert!(state.ghost_visible(), "落库后幽灵仍对照进页基线 1.0");
}

#[test]
fn dragging_back_to_baseline_snap_hides_ghost() {
    let mut state = slider(grid_scale_config(), 1.0);
    state.drag(1.12, false);
    assert!(state.ghost_visible());
    state.drag(1.02, false); // raw 1.02 → 截断 1.0 = 基线
    assert!((state.value - 1.0).abs() < 1e-6);
    assert!(!state.ghost_visible());
}

#[test]
fn re_entry_recomputes_baseline_ghost_gone() {
    let mut state = slider(grid_scale_config(), 1.0);
    state.drag(1.12, false);
    let persisted = state.release(false);
    assert!(state.ghost_visible());
    let reentered = slider(grid_scale_config(), persisted);
    assert!(!reentered.ghost_visible());
    assert_eq!(reentered.baseline, persisted);
}

#[test]
fn glass_drag_stays_continuous_and_quantizes_once_on_release() {
    let mut state = slider(grid_scale_config(), 1.0);
    state.drag(1.123, true);
    assert!(
        (state.value - 1.123).abs() < 1e-6,
        "玻璃拖动期间连续回显, 不中途量化"
    );
    let persisted = state.release(true);
    assert!((persisted - 1.1).abs() < 1e-6, "松手一次量化 .05 档");
    assert_eq!(state.value, persisted);
    // inset 松手取整。
    let config = display_content_sliders(DisplaySection::Conflict, "rail").remove(0);
    let mut inset = slider(config, 8.0);
    inset.drag(9.6, true);
    assert!((inset.value - 9.6).abs() < 1e-6);
    assert_eq!(inset.release(true), 10.0);
}

#[test]
fn ghost_epsilon_boundary_is_strictly_greater() {
    // GlassSlider.kt:97 abs(it-value) > ghostEpsilon; 等于 epsilon 不显示。
    assert!(!slider_ghost_visible(1.0, 1.025, 0.025));
    assert!(slider_ghost_visible(1.0, 1.026, 0.025));
    // 基线 coerceIn(range): 超界基线夹回。
    let state = slider(grid_scale_config(), 5.0);
    assert_eq!(state.baseline, 1.3);
}

#[test]
fn start_view_selected_full_zero_today_two_else_one() {
    assert_eq!(selected_start_view("full"), 0);
    assert_eq!(selected_start_view("today"), 2);
    assert_eq!(selected_start_view("cards"), 1);
    assert_eq!(selected_start_view("weird"), 1);
}

#[test]
fn common_rows_order_with_nearest_expansion() {
    let collapsed = common_rows(false);
    let keys: Vec<&str> = collapsed.iter().map(|r| r.key).collect();
    assert_eq!(
        keys,
        vec![
            "settings_appearance_default_view",
            "settings_show_view_switcher",
            "settings_visible_days",
            "settings_appearance_header_date",
            "settings_display_mode",
            "settings_nearest_busy_day",
        ]
    );
    let expanded = common_rows(true);
    let keys: Vec<&str> = expanded.iter().map(|r| r.key).collect();
    assert_eq!(
        keys,
        vec![
            "settings_appearance_default_view",
            "settings_show_view_switcher",
            "settings_visible_days",
            "settings_appearance_header_date",
            "settings_display_mode",
            "settings_nearest_busy_day",
            "settings_nearest_busy_day_trigger",
            "settings_nearest_busy_day_scope_schedule",
            "settings_nearest_busy_day_scope_today",
            "settings_nearest_busy_day_scope_widget_today",
            "settings_nearest_busy_day_scope_widget_twoday",
            "settings_nearest_busy_day_scope_widget_weekgrid",
            "settings_nearest_busy_day_scope_widget_weeklist",
        ]
    );
    // 组内首行(切换栏)无顶部分隔线; scope_schedule 也无, 其余 scope 有。
    let switcher = expanded
        .iter()
        .find(|r| r.key == "settings_show_view_switcher")
        .unwrap();
    assert!(!switcher.show_top_separator);
    let schedule = expanded
        .iter()
        .find(|r| r.key == "settings_nearest_busy_day_scope_schedule")
        .unwrap();
    assert!(!schedule.show_top_separator);
    let today = expanded
        .iter()
        .find(|r| r.key == "settings_nearest_busy_day_scope_today")
        .unwrap();
    assert!(today.show_top_separator);
}

#[test]
fn visible_days_expansion_has_seven_day_rows_with_first_no_separator() {
    let rows = common_rows(false);
    let days_row = rows
        .iter()
        .find(|r| r.key == "settings_visible_days")
        .unwrap();
    assert_eq!(
        days_row.kind,
        CommonRowKind::VisibleDaysCard { day_count: 7 }
    );
}

#[test]
fn week_rows_order_two_column_options_only_when_enabled() {
    let off = week_rows(false);
    let keys: Vec<&str> = off.iter().map(|r| r.key).collect();
    assert_eq!(
        keys,
        vec![
            "week_scale_slider",
            "settings_week_two_column",
            "settings_week_hide_empty",
            "settings_week_alias"
        ]
    );
    assert!(!off[1].show_top_separator);
    let on = week_rows(true);
    let keys: Vec<&str> = on.iter().map(|r| r.key).collect();
    assert_eq!(
        keys,
        vec![
            "week_scale_slider",
            "settings_week_two_column",
            "settings_week_two_column_days",
            "settings_week_two_column_balance",
            "settings_week_hide_empty",
            "settings_week_alias",
        ]
    );
    assert!(selected_two_column_mode_days("days"));
    assert!(!selected_two_column_mode_days("balance"));
}

#[test]
fn grid_rows_order_evening_picker_only_when_auto_hide() {
    let off = grid_rows(false);
    let keys: Vec<&str> = off.iter().map(|r| r.key).collect();
    assert_eq!(
        keys,
        vec![
            "grid_scale_slider",
            "corner_ratio_slider",
            "settings_grid_sub_info",
            "settings_grid_alias",
            "settings_appearance_advanced_experimental",
            "settings_grid_adaptive_height",
            "settings_grid_pinch_zoom",
            "settings_grid_auto_hide_evening",
            "settings_grid_show_separators",
            "settings_grid_long_break_spacing",
        ]
    );
    assert!(
        !off.iter()
            .find(|r| r.key == "settings_grid_alias")
            .unwrap()
            .show_top_separator
    );
    let on = grid_rows(true);
    let keys: Vec<&str> = on.iter().map(|r| r.key).collect();
    assert_eq!(
        keys,
        vec![
            "grid_scale_slider",
            "corner_ratio_slider",
            "settings_grid_sub_info",
            "settings_grid_alias",
            "settings_appearance_advanced_experimental",
            "settings_grid_adaptive_height",
            "settings_grid_pinch_zoom",
            "settings_grid_auto_hide_evening",
            "settings_grid_evening_start",
            "settings_grid_show_separators",
            "settings_grid_long_break_spacing",
        ]
    );
}

#[test]
fn grid_sub_info_options_order_room_teacher_none() {
    let rows = grid_rows(false);
    let sub = rows
        .iter()
        .find(|r| r.key == "settings_grid_sub_info")
        .unwrap();
    match &sub.kind {
        DisplayRowKind::Segmented { options } => {
            let keys: Vec<&str> = options.iter().map(|o| o.0).collect();
            assert_eq!(keys, vec!["room", "teacher", "none"]);
        }
        other => panic!("expected segmented, got {other:?}"),
    }
}

#[test]
fn holiday_rows_workday_only_when_weekend_grey_and_style_options_order() {
    let off = holiday_rows(false);
    let keys: Vec<&str> = off.iter().map(|r| r.key).collect();
    assert_eq!(
        keys,
        vec![
            "settings_holiday_holiday",
            "settings_holiday_weekend",
            "settings_holiday_style"
        ]
    );
    assert!(!off[0].show_top_separator);
    let on = holiday_rows(true);
    let keys: Vec<&str> = on.iter().map(|r| r.key).collect();
    assert_eq!(
        keys,
        vec![
            "settings_holiday_holiday",
            "settings_holiday_weekend",
            "settings_appearance_workday_visible",
            "settings_holiday_style",
        ]
    );
    let style = on
        .iter()
        .find(|r| r.key == "settings_holiday_style")
        .unwrap();
    match &style.kind {
        DisplayRowKind::Segmented { options } => {
            let keys: Vec<&str> = options.iter().map(|o| o.0).collect();
            assert_eq!(keys, vec!["grey", "strikethrough"]);
        }
        other => panic!("expected segmented, got {other:?}"),
    }
}
#[test]
fn last_visible_day_cannot_be_unchecked() {
    // ScheduleDisplayGroups.kt:136-141: next 为空则不写不改 (最后一天守卫)。
    assert_eq!(toggle_visible_day(&[3], 3, false), None);
    assert_eq!(toggle_visible_day(&[1, 3], 3, false), Some(vec![1]));
    assert_eq!(toggle_visible_day(&[1], 5, true), Some(vec![1, 5]));
    // 重复勾选不重复入集。
    assert_eq!(toggle_visible_day(&[1, 5], 5, true), Some(vec![1, 5]));
}

#[test]
fn nearest_trigger_unknown_falls_back_to_after_classes() {
    assert_eq!(normalized_nearest_trigger("empty_day"), "empty_day");
    assert_eq!(normalized_nearest_trigger("after_classes"), "after_classes");
    assert_eq!(normalized_nearest_trigger("garbage"), "after_classes");
}
