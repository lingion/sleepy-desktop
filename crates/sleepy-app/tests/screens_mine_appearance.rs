//! 外观页契约 (screens-4 批, 单元 7)。
//! 安卓对照: 无独立纯逻辑测试类 — 本文件由基线源码逐条抽取(顺序/联动/缺陷保留)。
//! 基线证据: AppearanceScreen.kt:181-205 (深浅三段: 同值不写, FOLLOW_THEME 下重算),
//! :207-258 (主题色彩: 系统卡 + 网格; 网格 = 预设 → 自定义 → 加号永远最后, chunked(2)
//! 奇数补空位), :260-278 (底栏样式 贴底/悬浮, 同值不写), :279-323 (界面风格:
//! glasmio 行式 index>0 分隔线+选中勾; 经典分段 liquid_glass 带实验标签),
//! :325-374 课程配色挂载, :639-733 (四档 colorless/null, CLASSIC=0,
//! FOLLOW_THEME=1, CUSTOM=2; CUSTOM 且种子 UNSET 进档播种为 anchor;
//! 切档/种子提交/手动重排均重算+刷组件; 滑条连续玻璃/非玻璃取整;
//! 预览 items 空则 5 个占位 "preview-N"; planned 按未持久组试算,
//! persisted 覆盖优先; colorless 隐藏重排按钮), :380-408 (编辑器保存切主题键,
//! 删除当前主题回落 default)。

use sleepy_app::render::strings::resolve_string;

use sleepy_app::screens::mine::settings::appearance::{
    appearance_sections, course_color_options, course_color_selected, dock_theme_options,
    dock_theme_row, editor_deleted_key, editor_saved_key, hue_commit, hue_drag, merge_preview_hues,
    nav_style_selected, on_colorless_select, on_mode_change, plan_preview_hues, preview_items,
    preview_recalc_visible, seed_row_visible, seed_text, select_dock_theme, select_nav_style,
    theme_grid_cells, theme_grid_rows, theme_mode_change_effect, theme_mode_options, ColorMode,
    ThemeGridCell, DOCK_THEME_CLASSIC, DOCK_THEME_LIQUID_GLASS,
};
use sleepy_app::theme::palette::CUSTOM_KEY_PREFIX;
use sleepy_core::prefs::keys::{
    COURSE_COLOR_MODE_CLASSIC, COURSE_COLOR_MODE_CUSTOM, COURSE_COLOR_MODE_FOLLOW_THEME,
    COURSE_COLOR_SEED_UNSET,
};

#[test]
fn page_sections_follow_baseline_order() {
    // :181-374 深浅 → 主题色彩(系统卡+网格) → 底栏样式 → 界面风格 → 课程配色。
    let sections = appearance_sections();
    let keys: Vec<&str> = sections.iter().map(|s| s.key).collect();
    assert_eq!(
        keys,
        vec![
            "theme_appearance",
            "appearance_section_theme",
            "settings_appearance_navigation",
            "appearance_section_dock_theme",
            "appearance_section_course_color",
        ]
    );
    assert!(sections[0].first);
    assert!(sections[1..].iter().all(|s| !s.first));
}

#[test]
fn theme_mode_options_order_and_same_value_no_write() {
    let opts = theme_mode_options();
    let values: Vec<&str> = opts.iter().map(|o| o.0).collect();
    assert_eq!(values, vec!["system", "light", "dark"]);
    let labels: Vec<&str> = opts.iter().map(|o| o.1.as_str()).collect();
    assert_eq!(labels, vec!["深浅色跟随系统", "浅色", "深色"]);
    // :194 if (mode != selectedMode) 才写/回调/刷组件。
    assert!(
        sleepy_app::screens::mine::settings::appearance::select_theme_mode("dark", "dark")
            .is_none()
    );
    assert_eq!(
        sleepy_app::screens::mine::settings::appearance::select_theme_mode("light", "dark"),
        Some("light")
    );
}

#[test]
fn theme_mode_change_effect_persists_and_recalcs_only_on_follow_theme() {
    // G10-016, :193-200: 同值不写不回调(:194); 真换档恒持久化+回调(:193);
    // 仅 FOLLOW_THEME 档额外要求重算课程色锚点(:199); CLASSIC/CUSTOM 不重算。
    assert_eq!(
        theme_mode_change_effect("dark", "dark", COURSE_COLOR_MODE_FOLLOW_THEME),
        None
    );
    let effect = theme_mode_change_effect("dark", "light", COURSE_COLOR_MODE_FOLLOW_THEME)
        .expect("换档应产出效果");
    assert_eq!(effect.new_mode, "dark");
    assert!(effect.recalc_courses);
    let effect = theme_mode_change_effect("dark", "light", COURSE_COLOR_MODE_CLASSIC)
        .expect("换档应产出效果");
    assert_eq!(effect.new_mode, "dark");
    assert!(!effect.recalc_courses);
    let effect = theme_mode_change_effect("dark", "light", COURSE_COLOR_MODE_CUSTOM)
        .expect("换档应产出效果");
    assert!(!effect.recalc_courses);
}

#[test]
fn theme_grid_is_presets_then_customs_then_new_theme_last_chunked_by_two() {
    // :221-227 加号永远最后 (2026-09-11 用户定稿); :229-256 chunked(2) 奇数补空位。
    let presets = ["default", "spring", "ocean", "peach", "slate"];
    let customs = ["c1", "c2"];
    let cells = theme_grid_cells(&presets, &customs);
    assert_eq!(cells.len(), 8);
    assert_eq!(cells[5], ThemeGridCell::Custom("c1".into()));
    assert_eq!(cells[7], ThemeGridCell::NewTheme);
    let rows = theme_grid_rows(&presets, &customs);
    assert_eq!(rows.len(), 4);
    // 8 格偶数行: 末行 [c2, NewTheme], 无补位。
    assert_eq!(
        rows[3],
        vec![ThemeGridCell::Custom("c2".into()), ThemeGridCell::NewTheme]
    );
    // 只 1 预设 + 1 自定义 + 加号 → 3 格 → 两行, 末行 NewTheme + 空位。
    let rows = theme_grid_rows(&["default"], &["c1"]);
    assert_eq!(rows.len(), 2);
    assert_eq!(
        rows[1],
        vec![ThemeGridCell::NewTheme, ThemeGridCell::Padding]
    );
    // 四预设无自定义 → 5 格, 末行 NewTheme+Padding, 加号不进前一行。
    let rows = theme_grid_rows(&["a", "b", "c", "d"], &[]);
    assert_eq!(rows.len(), 3);
    assert_eq!(
        rows[2],
        vec![ThemeGridCell::NewTheme, ThemeGridCell::Padding]
    );
}

#[test]
fn nav_style_is_docked_zero_floating_one_and_same_value_no_write() {
    // :261-277 selectedKey = if (navDock) 1 else 0; index==1 → on; 同值不写。
    assert_eq!(nav_style_selected(true), 1);
    assert_eq!(nav_style_selected(false), 0);
    assert_eq!(select_nav_style(false, 1), Some(true));
    assert_eq!(select_nav_style(true, 1), None);
    assert_eq!(select_nav_style(true, 0), Some(false));
    assert_eq!(select_nav_style(false, 0), None);
}

#[test]
fn dock_theme_options_classic_then_liquid_glass_with_experimental_badge() {
    // :284-285 / :301-310 序 classic → liquid_glass; 仅 liquid_glass 带实验标签。
    assert_eq!(DOCK_THEME_CLASSIC, "classic");
    assert_eq!(DOCK_THEME_LIQUID_GLASS, "liquid_glass");
    let opts = dock_theme_options();
    let keys: Vec<&str> = opts.iter().map(|o| o.key).collect();
    assert_eq!(keys, vec!["classic", "liquid_glass"]);
    assert_eq!(opts[0].badge, None);
    assert_eq!(opts[1].badge.map(resolve_string), Some("实验".into()));
    // 选中才写 (:289/:316)。
    assert_eq!(
        select_dock_theme("classic", "liquid_glass"),
        Some("liquid_glass")
    );
    assert_eq!(select_dock_theme("liquid_glass", "liquid_glass"), None);
}

#[test]
fn glasmio_dock_rows_have_separator_from_second_and_check_on_selected() {
    // :286-297 index>0 分隔线; 选中行 accent 勾。
    let rows = sleepy_app::screens::mine::settings::appearance::glasmio_dock_rows("liquid_glass");
    assert_eq!(rows.len(), 2);
    assert!(!rows[0].show_top_separator);
    assert!(rows[1].show_top_separator);
    assert!(!rows[0].selected);
    assert!(rows[1].selected);
    assert!(rows[1].trailing_check);
    assert!(!rows[0].trailing_check);
}

#[test]
fn course_color_quartet_colorless_null_then_classic_follow_custom() {
    // :656-668 四档: null(统一底色) → CLASSIC(0) → FOLLOW_THEME(1) → CUSTOM(2)。
    let opts = course_color_options();
    let values: Vec<Option<i32>> = opts.iter().map(|o| o.0).collect();
    assert_eq!(
        values,
        vec![
            None,
            Some(COURSE_COLOR_MODE_CLASSIC),
            Some(COURSE_COLOR_MODE_FOLLOW_THEME),
            Some(COURSE_COLOR_MODE_CUSTOM),
        ]
    );
    let labels: Vec<String> = opts.iter().map(|o| resolve_string(o.1)).collect();
    assert_eq!(labels, vec!["统一底色", "不跟随主题", "跟随主题", "自定义"]);
    // selected = if (colorless) null else mode (:667)。
    assert_eq!(course_color_selected(true, COURSE_COLOR_MODE_CUSTOM), None);
    assert_eq!(
        course_color_selected(false, COURSE_COLOR_MODE_FOLLOW_THEME),
        Some(COURSE_COLOR_MODE_FOLLOW_THEME)
    );
    // 选 null → colorless true 落库 (:331-334)。
    let effect = on_colorless_select();
    assert!(effect.colorless);
    assert!(effect.persist_colorless);
}

#[test]
fn selecting_non_null_mode_clears_colorless_and_custom_entry_seeds_anchor() {
    // :335-350 courseColorless=false 恒写; CUSTOM 且 seed==UNSET → 播种 anchor。
    let effect = on_mode_change(
        COURSE_COLOR_MODE_CLASSIC,
        COURSE_COLOR_SEED_UNSET,
        COURSE_COLOR_MODE_CUSTOM,
        265.0,
    );
    assert!(effect.clear_colorless);
    assert_eq!(effect.seed, Some(265.0));
    assert_eq!(effect.persist_mode, Some(COURSE_COLOR_MODE_CUSTOM));
    assert!(effect.recalc);
    assert!(effect.refresh_widgets);
    // 已有种子 → 不播种。
    let effect = on_mode_change(
        COURSE_COLOR_MODE_CLASSIC,
        30.0,
        COURSE_COLOR_MODE_CUSTOM,
        265.0,
    );
    assert_eq!(effect.seed, None);
    // 同档重选 → 只清 colorless, 不写模式/不重算 (:338)。
    let effect = on_mode_change(
        COURSE_COLOR_MODE_CUSTOM,
        30.0,
        COURSE_COLOR_MODE_CUSTOM,
        265.0,
    );
    assert!(effect.clear_colorless);
    assert_eq!(effect.persist_mode, None);
    assert!(!effect.recalc);
    assert!(!effect.refresh_widgets);
}

#[test]
fn seed_row_visible_only_in_custom_and_not_colorless() {
    assert!(seed_row_visible(false, COURSE_COLOR_MODE_CUSTOM));
    assert!(!seed_row_visible(true, COURSE_COLOR_MODE_CUSTOM));
    assert!(!seed_row_visible(false, COURSE_COLOR_MODE_CLASSIC));
    assert!(!seed_row_visible(false, COURSE_COLOR_MODE_FOLLOW_THEME));
}

#[test]
fn seed_value_text_rounds_degrees_and_drag_rounds_unless_glass_continuous() {
    // :697 "${sliderHue.roundToInt()}°"; :700-703 非玻璃拖动即取整, 玻璃连续;
    // :707-709 提交恒 roundToInt。
    assert_eq!(seed_text(265.4), "265°");
    assert_eq!(seed_text(265.6), "266°");
    assert!((hue_drag(12.4, true) - 12.4).abs() < 1e-6);
    assert_eq!(hue_drag(12.4, false), 12.0);
    assert_eq!(hue_commit(12.6, true), 13.0);
    assert_eq!(hue_commit(12.6, false), 13.0);
}

#[test]
fn preview_items_fall_back_to_five_placeholders_when_table_empty() {
    // :705-707 previewGids.ifEmpty { (1..5).map { "preview-$it" to placeholder } }。
    let items = preview_items(&[], "示例");
    assert_eq!(items.len(), 5);
    assert_eq!(items[0], ("preview-1".to_string(), "示例".to_string()));
    assert_eq!(items[4].0, "preview-5");
    let real = vec![("g1".to_string(), "高数".to_string())];
    assert_eq!(preview_items(&real, "示例"), real);
}

#[test]
fn preview_hues_use_planned_values_with_persisted_override() {
    // :711-726: anchor None → stableHue 逐组; anchor 有值 → planHuesForGroups
    // (existing=emptyList); persisted 覆盖优先。
    let items = vec![
        ("g1".to_string(), "A".to_string()),
        ("g2".to_string(), "B".to_string()),
    ];
    let planned = plan_preview_hues(Some(0.0), &items);
    assert_eq!(planned.len(), 2);
    assert_eq!(planned[0].0, "g1");
    // 相同 anchor 下两 hue 互不相等 (增量避让)。
    assert_ne!(planned[0].1, planned[1].1);
    // persisted 覆盖: g1 → 42。
    let merged = merge_preview_hues(&planned, &[("g1".to_string(), 42.0)]);
    assert_eq!(merged[0].1, 42.0);
    assert_eq!(merged[1].1, planned[1].1);
    // anchor None (Classic 档) → stableHue 且规划仍产出。
    let planned = plan_preview_hues(None, &items);
    assert_eq!(
        planned[0].1,
        sleepy_app::theme::course_color::stable_hue("g1")
    );
}

#[test]
fn recalc_button_hidden_only_when_colorless() {
    // :728-737 if (!colorless) 才显示重排按钮。
    assert!(preview_recalc_visible(false));
    assert!(!preview_recalc_visible(true));
}

#[test]
fn editor_save_applies_custom_key_and_delete_current_falls_back_to_default() {
    // :385-396 保存无条件切主题键 custom:<id>; :397-404 删除当前主题回落 default。
    assert_eq!(editor_saved_key("abc"), format!("{CUSTOM_KEY_PREFIX}abc"));
    assert_eq!(
        editor_deleted_key(&format!("{CUSTOM_KEY_PREFIX}abc"), "abc"),
        Some("default")
    );
    assert_eq!(editor_deleted_key("spring", "abc"), None);
    // 删除非当前主题不写主题键 (:401 if currentKey == prefix+id)。
    assert_eq!(editor_deleted_key("default", "abc"), None);
}

#[test]
fn color_mode_snapshot_exposes_three_plus_colorless() {
    // :656-668 四档: null(colorless)/CLASSIC(0)/FOLLOW_THEME(1)/CUSTOM(2),
    // 键序锁定; 枚举与 core prefs 常量一一对应; 界面风格行锁标签与实验徽标。
    let options = course_color_options();
    assert_eq!(
        options.map(|(mode, label)| (mode, resolve_string(label))),
        [
            (None, "统一底色".to_string()),
            (Some(COURSE_COLOR_MODE_CLASSIC), "不跟随主题".to_string()),
            (Some(COURSE_COLOR_MODE_FOLLOW_THEME), "跟随主题".to_string()),
            (Some(COURSE_COLOR_MODE_CUSTOM), "自定义".to_string()),
        ]
    );
    assert_eq!(ColorMode::Classic as i32, COURSE_COLOR_MODE_CLASSIC);
    assert_eq!(
        ColorMode::FollowTheme as i32,
        COURSE_COLOR_MODE_FOLLOW_THEME
    );
    assert_eq!(ColorMode::Custom as i32, COURSE_COLOR_MODE_CUSTOM);
    let classic = dock_theme_row(DOCK_THEME_CLASSIC).expect("classic 行");
    assert_eq!(resolve_string(classic.label), "Material Design");
    assert_eq!(classic.badge, None);
    let glass = dock_theme_row(DOCK_THEME_LIQUID_GLASS).expect("liquid_glass 行");
    assert_eq!(resolve_string(glass.label), "液态玻璃");
    assert_eq!(glass.badge.map(resolve_string), Some("实验".into()));
    assert!(dock_theme_row("unknown").is_none());
}
