//! 教务登录页液态玻璃工具条展开/折叠弹簧编排与级联参数契约锁。
//! 基线(b356e2349) JwImportGlassChrome.kt:402-564。

use sleepy_app::render::jw_glass_toolbar_motion::{
    action_cluster_mounted, cascade_translation_x, clamped_progress, cluster_alpha,
    cluster_scale_x, cluster_scale_y, effective_collapsed, row_pitch_dp,
    school_name_start_padding_dp, toggle_collapsed, toggle_icon_rotation_degrees, total_height,
    CASCADE_MULTIPLIER_ADAPTER, CASCADE_MULTIPLIER_ADDRESS, CASCADE_MULTIPLIER_EDIT_URL,
    CASCADE_MULTIPLIER_REFRESH, CASCADE_MULTIPLIER_TOGGLE_UA, ITEM_GAP_DP, ROW_GAP_DP,
    ROW_HEIGHT_DP, TOOLBAR_SPRING_DAMPING_RATIO, TOOLBAR_SPRING_STIFFNESS,
};

#[test]
fn android_toolbar_spring_params_match_kotlin() {
    // :416-417 spring(dampingRatio = 0.68f, stiffness = 380f)。
    assert_eq!(TOOLBAR_SPRING_DAMPING_RATIO, 0.68);
    assert_eq!(TOOLBAR_SPRING_STIFFNESS, 380.0);
}

#[test]
fn android_row_geometry_constants_match_kotlin() {
    // :421-423 rowHeight=48dp, rowGap=8dp, itemGap=8dp。
    assert_eq!(ROW_HEIGHT_DP, 48.0);
    assert_eq!(ROW_GAP_DP, 8.0);
    assert_eq!(ITEM_GAP_DP, 8.0);
    // :424 rowPitchPx = rowHeight + rowGap。
    assert_eq!(row_pitch_dp(), 56.0);
}

#[test]
fn android_cascade_multipliers_match_kotlin_five_tier() {
    // :480/492/505/518/523-530 Address=4,EditUrl=3,Adapter=2,ToggleUa=1,Refresh=0。
    assert_eq!(CASCADE_MULTIPLIER_ADDRESS, 4.0);
    assert_eq!(CASCADE_MULTIPLIER_EDIT_URL, 3.0);
    assert_eq!(CASCADE_MULTIPLIER_ADAPTER, 2.0);
    assert_eq!(CASCADE_MULTIPLIER_TOGGLE_UA, 1.0);
    assert_eq!(CASCADE_MULTIPLIER_REFRESH, 0.0);
}

#[test]
fn android_cascade_translation_x_formula_matches_kotlin() {
    // :480 translationX = (1 - expandProgress) * cascadeStepPx * N。
    let step_px = 24.0; // 任意桌面标定像素值, 公式本身与密度无关。
    assert_eq!(
        cascade_translation_x(0.0, step_px, CASCADE_MULTIPLIER_ADDRESS),
        96.0
    );
    assert_eq!(
        cascade_translation_x(1.0, step_px, CASCADE_MULTIPLIER_ADDRESS),
        0.0
    );
    assert_eq!(
        cascade_translation_x(0.5, step_px, CASCADE_MULTIPLIER_EDIT_URL),
        36.0
    );
    // Refresh 倍数为 0, 任意进度下均无平移。
    assert_eq!(
        cascade_translation_x(0.0, step_px, CASCADE_MULTIPLIER_REFRESH),
        0.0
    );
}

#[test]
fn android_cluster_alpha_matches_1_5x_speed_fade_in() {
    // :450 clusterAlpha = (expandProgress*1.5).coerceIn(0,1)。
    assert_eq!(cluster_alpha(0.0), 0.0);
    assert!((cluster_alpha(0.667) - 1.0).abs() < 1e-3);
    assert_eq!(cluster_alpha(1.0), 1.0);
}

#[test]
fn android_cluster_scale_formulas_at_boundaries() {
    // :451-452 clusterScaleX = 0.22+0.78*progress, clusterScaleY = 0.72+0.28*progress。
    assert_eq!(cluster_scale_x(0.0), 0.22);
    assert_eq!(cluster_scale_x(1.0), 1.0);
    assert_eq!(cluster_scale_y(0.0), 0.72);
    assert_eq!(cluster_scale_y(1.0), 1.0);
}

#[test]
fn android_total_height_formula_matches_kotlin() {
    // :427 totalHeight = rowHeight + (rowHeight+rowGap) * expandProgress.coerceAtLeast(0)。
    assert_eq!(total_height(0.0), 48.0);
    assert_eq!(total_height(1.0), 48.0 + 56.0);
    // 负值被 coerceAtLeast(0) 钳下限, 不产生比 48 更小的高度。
    assert_eq!(total_height(-5.0), 48.0);
}

#[test]
fn android_effective_collapsed_truth_table_four_states() {
    // :409 effectiveCollapsed = collapsed && !editingUrl, 四态真值表。
    assert!(effective_collapsed(true, false));
    assert!(!effective_collapsed(true, true));
    assert!(!effective_collapsed(false, false));
    assert!(!effective_collapsed(false, true));
}

#[test]
fn android_toggle_collapsed_negates_effective_not_raw_in_editing_state() {
    // :558 onClick 切换的是 effectiveCollapsed 取反, 而非 collapsed 自身取反。
    // 编辑态下 effectiveCollapsed 恒为 false, 点击应把 collapsed 设为 true,
    // 而非保持原值或简单取反 collapsed(回归测试, 防止被"更直觉"的写法改掉)。
    assert!(toggle_collapsed(true, true));
    assert!(toggle_collapsed(false, true));
    // 非编辑态下退化为对 collapsed 本身取反。
    assert!(!toggle_collapsed(true, false));
    assert!(toggle_collapsed(false, false));
}

#[test]
fn android_toggle_icon_rotation_and_school_name_padding_match_kotlin() {
    // :560 iconRotation = 180 * clampedProgress。
    assert_eq!(toggle_icon_rotation_degrees(0.0), 0.0);
    assert_eq!(toggle_icon_rotation_degrees(1.0), 180.0);
    // :549 school name padding = (rowHeight+itemGap) * (1 - clampedProgress)。
    assert_eq!(school_name_start_padding_dp(0.0), 56.0);
    assert_eq!(school_name_start_padding_dp(1.0), 0.0);
}

#[test]
fn android_action_cluster_mount_threshold_matches_kotlin() {
    // :449 expandProgress > 0.01f 才挂载, 等于 0.01 时不挂载。
    assert!(!action_cluster_mounted(0.01));
    assert!(action_cluster_mounted(0.011));
    assert!(!action_cluster_mounted(0.0));
}

#[test]
fn android_clamped_progress_clamps_both_bounds() {
    assert_eq!(clamped_progress(-1.0), 0.0);
    assert_eq!(clamped_progress(0.5), 0.5);
    assert_eq!(clamped_progress(2.0), 1.0);
}
