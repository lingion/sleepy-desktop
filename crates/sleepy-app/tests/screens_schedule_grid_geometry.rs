//! screens-1 grid: CourseTableView.kt 布局常量与联动公式契约(基线 b356e2349)。
//! 行号: :321-396 缩放联动/带厚/内边距, :415-439 行高链, :482-507 yOfRows/natural,
//! :623 colW, :1739 课程卡圆角, :1835-1838 日头高度/圆角。
//! 黄金值全部独立字面量, f32 位相等; 缩放取 0.5/2.0 等二进制精确值避免 ulp 噪声。

use std::collections::HashSet;

use sleepy_app::screens::schedule::grid;

// ===== :328 headH = d(52f); :375 gapH = d(4f); :376 gapW = d(5f) =====
#[test]
fn scale_linkage_multiplies_layout_constants() {
    assert_eq!(grid::head_height_dp(0.5).to_bits(), 26.0f32.to_bits());
    assert_eq!(grid::row_gap_scaled_dp(0.5).to_bits(), 2.0f32.to_bits());
    assert_eq!(grid::col_gap_scaled_dp(2.0).to_bits(), 10.0f32.to_bits());
    assert_eq!(grid::min_time_width_dp(0.5).to_bits(), 23.0f32.to_bits());
}

// ===== :380 mealGapExtra = longBreakSpacing ? d(24f)×fontScale : 0 =====
#[test]
fn meal_band_thickness_scales_with_grid_and_font() {
    assert_eq!(
        grid::meal_gap_extra_dp(true, 0.5, 2.0).to_bits(),
        24.0f32.to_bits()
    );
    assert_eq!(
        grid::meal_gap_extra_dp(false, 0.5, 2.0).to_bits(),
        0.0f32.to_bits()
    );
}

// ===== :396 gridPadding = d(8f).roundToPx().toDp() — Compose roundToInt = floor(x+0.5) =====
#[test]
fn grid_padding_rounds_to_pixel_then_back() {
    assert_eq!(grid::grid_padding_dp(1.0, 1.5).to_bits(), 8.0f32.to_bits());
    assert_eq!(grid::grid_padding_dp(0.7, 2.0).to_bits(), 5.5f32.to_bits());
}

// ===== :415-419 availableGridHeight 扣表头/行隙/导航/带总厚, 钳非负 =====
#[test]
fn available_grid_height_subtracts_fixed_chrome_and_bands() {
    assert_eq!(
        grid::available_grid_height_dp(500.0, 52.0, 4.0, 0.0, 48.0).to_bits(),
        396.0f32.to_bits()
    );
    assert_eq!(
        grid::available_grid_height_dp(100.0, 52.0, 4.0, 10.0, 48.0).to_bits(),
        0.0f32.to_bits()
    );
}

// ===== :482-491 yOfRows = rowH×加权前缀 + 带厚×跨带数; :507 gapAfterRow =====
#[test]
fn y_of_rows_adds_band_thickness_only_to_coordinates() {
    let weights = [1.0f32, 1.0, 0.5, 1.0];
    let breaks: HashSet<usize> = [1].into_iter().collect();
    let geometry = grid::GridGeometry::new(&weights, &breaks);
    // r=2.5: span = 1+1+0.25 = 2.25 → 40×2.25 + 48×1 = 138
    assert_eq!(
        geometry.y_of_rows(2.5, 40.0, 48.0).to_bits(),
        138.0f32.to_bits()
    );
    // r=1.0: full=1 未跨带(b<full 不含 1) → 40
    assert_eq!(
        geometry.y_of_rows(1.0, 40.0, 48.0).to_bits(),
        40.0f32.to_bits()
    );
    // 带后行的间隙 = gapH + 带厚; 普通行只有 gapH
    assert_eq!(
        geometry.gap_after_row(1, 4.0, 48.0).to_bits(),
        52.0f32.to_bits()
    );
    assert_eq!(
        geometry.gap_after_row(0, 4.0, 48.0).to_bits(),
        4.0f32.to_bits()
    );
}

// ===== :623 colW = (maxWidth − timeW − gapW×(dayCount+1)) / dayCount =====
#[test]
fn column_width_divides_after_gutters() {
    assert_eq!(
        grid::column_width_dp(200.0, 50.0, 5.0, 2).to_bits(),
        67.5f32.to_bits()
    );
}

// ===== :1739 课程卡圆角 = 12×scale×cornerRatio =====
#[test]
fn course_card_corner_scales_with_ratio() {
    assert_eq!(
        grid::course_card_corner_dp(0.5, 1.0).to_bits(),
        6.0f32.to_bits()
    );
    assert_eq!(
        grid::course_card_corner_dp(2.0, 0.5).to_bits(),
        12.0f32.to_bits()
    );
}

// ===== :1835-1838 日头: 有日期 56×scale 否则 52×scale; 圆角 10×scale×min(ratio,1) =====
#[test]
fn day_head_height_and_corner_follow_date_and_ratio_cap() {
    assert_eq!(
        grid::day_head_height_dp(0.5, true).to_bits(),
        28.0f32.to_bits()
    );
    assert_eq!(
        grid::day_head_height_dp(0.5, false).to_bits(),
        26.0f32.to_bits()
    );
    assert_eq!(
        grid::day_head_corner_dp(2.0, 1.5).to_bits(),
        20.0f32.to_bits()
    );
    assert_eq!(
        grid::day_head_corner_dp(2.0, 0.5).to_bits(),
        10.0f32.to_bits()
    );
}

// ===== TimeTableUtils.kt:241-248 占位行文字适配/展开权重(恒 ≤0.99) =====
#[test]
fn placeholder_expansion_weight_fits_text_and_never_fills_row() {
    assert_eq!(
        grid::placeholder_expanded_weight(46.0, 4.0, 19.0).to_bits(),
        0.5f32.to_bits()
    );
    assert_eq!(
        grid::placeholder_expanded_weight(10.0, 4.0, 19.0).to_bits(),
        0.99f32.to_bits()
    );
    assert!(grid::placeholder_text_fits(0.5, 46.0, 4.0, 19.0));
    assert!(!grid::placeholder_text_fits(0.4, 46.0, 4.0, 19.0));
}
