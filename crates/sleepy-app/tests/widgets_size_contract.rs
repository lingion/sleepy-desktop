//! WidgetSizeCore.kt(b356e2349)契约: OPTION_APPWIDGET_SIZES 定向选择 + 回退语义。
//! 基线测试 WidgetSizeSelectionTest.kt 全用例逐条; f32 断言 to_bits 位相等。
//! 桌面语境: SIZES/hint 对应悬浮小窗的候选尺寸与当前窗口内外框, 算法契约不变。

use sleepy_app::widgets::size::{fallback_size_dp, pick_size_dp};

fn assert_pair(actual: Option<(f32, f32)>, w: f32, h: f32) {
    let got = actual.expect("应选出尺寸");
    assert_eq!(got.0.to_bits(), w.to_bits(), "宽位相等");
    assert_eq!(got.1.to_bits(), h.to_bits(), "高位相等");
}

#[test]
fn single_size_entry_is_used_as_is() {
    assert_pair(pick_size_dp(&[(80.0, 60.0)], None), 80.0, 60.0);
}

#[test]
fn no_hint_defaults_to_portrait_entry_for_genuine_orientation_pairs() {
    // 竖 120x300 vs 横 320x140 真方向对: 无 hint 默认竖放取 h>=w 份。
    assert_pair(
        pick_size_dp(&[(120.0, 300.0), (320.0, 140.0)], None),
        120.0,
        300.0,
    );
}

#[test]
fn ties_on_width_prefer_smaller_height_with_scroll_fallback() {
    // 同宽镜像对: 高度小者, 滚动分支兜底。
    assert_pair(
        pick_size_dp(&[(200.0, 100.0), (200.0, 200.0)], None),
        200.0,
        100.0,
    );
}

#[test]
fn non_positive_entries_are_ignored() {
    assert_pair(
        pick_size_dp(&[(0.0, 0.0), (80.0, 60.0), (-5.0, 10.0)], None),
        80.0,
        60.0,
    );
}

#[test]
fn empty_or_all_invalid_sizes_yield_null() {
    assert!(pick_size_dp(&[], None).is_none());
    assert!(pick_size_dp(&[(0.0, 0.0)], None).is_none());
}

#[test]
fn hint_portrait_picks_portrait_entry_from_genuine_orientation_pair() {
    assert_pair(
        pick_size_dp(&[(120.0, 300.0), (320.0, 140.0)], Some((80.0, 250.0))),
        120.0,
        300.0,
    );
}

#[test]
fn hint_landscape_picks_landscape_entry() {
    assert_pair(
        pick_size_dp(&[(120.0, 300.0), (320.0, 140.0)], Some((300.0, 100.0))),
        320.0,
        140.0,
    );
}

#[test]
fn mirror_pair_ignores_hint_and_keeps_smaller_height_tie_break() {
    assert_pair(
        pick_size_dp(&[(200.0, 100.0), (200.0, 200.0)], Some((200.0, 100.0))),
        200.0,
        100.0,
    );
    // 正负 2dp 容差边界: 201 vs 199 差 2dp 仍算镜像 → 高度小者。
    assert_pair(
        pick_size_dp(&[(201.0, 100.0), (199.0, 200.0)], Some((199.0, 200.0))),
        201.0,
        100.0,
    );
}

#[test]
fn mirror_tolerance_is_inclusive_at_two_dp_and_exclusive_beyond() {
    // 差恰 2dp = 镜像(取矮); 差 2.5dp = 真方向对(无 hint 取竖份 300 高)。
    assert_pair(
        pick_size_dp(&[(202.0, 100.0), (200.0, 300.0)], None),
        202.0,
        100.0,
    );
    assert_pair(
        pick_size_dp(&[(202.5, 100.0), (200.0, 300.0)], None),
        200.0,
        300.0,
    );
}

#[test]
fn more_than_two_entries_picks_best_for_hint_not_blind_top_two() {
    let sizes = [
        (120.0, 300.0),
        (100.0, 220.0),
        (320.0, 140.0),
        (240.0, 110.0),
    ];
    assert_pair(pick_size_dp(&sizes, Some((80.0, 250.0))), 100.0, 220.0);
    assert_pair(pick_size_dp(&sizes, Some((300.0, 100.0))), 320.0, 140.0);
}

#[test]
fn more_than_two_entries_without_hint_defaults_to_portrait_ish_entry() {
    let sizes = [(120.0, 300.0), (100.0, 220.0), (320.0, 140.0)];
    let picked = pick_size_dp(&sizes, None).expect("应选出尺寸");
    assert!(picked.1 >= picked.0, "无 hint 须取竖态份");
    // 竖态候选里宽度最大者: 120x300。
    assert_pair(Some(picked), 120.0, 300.0);
}

#[test]
fn hint_distance_tie_breaks_to_smaller_area() {
    // 距 hint (100,100): (90,110) 距离 20, (110,110) 距离 20, 同距取面积小者 9900。
    assert_pair(
        pick_size_dp(&[(110.0, 110.0), (90.0, 110.0)], Some((100.0, 100.0))),
        90.0,
        110.0,
    );
}

#[test]
fn invalid_hint_falls_back_to_portrait_default() {
    // hint 任一边非正 → 视为无 hint, 走默认竖放。
    assert_pair(
        pick_size_dp(&[(120.0, 300.0), (320.0, 140.0)], Some((0.0, 250.0))),
        120.0,
        300.0,
    );
}

#[test]
fn all_landscape_without_hint_takes_smallest_height_via_width_desc() {
    // 全横态 (h<w): 排序键第二级宽度降序 → 宽度最大者(基线 thenByDescending width)。
    assert_pair(
        pick_size_dp(&[(320.0, 140.0), (240.0, 110.0)], None),
        320.0,
        140.0,
    );
}

#[test]
fn fallback_uses_min_width_with_min_height_not_max_height() {
    assert_eq!(fallback_size_dp(80, 60, 320, 580), (80, 60));
}

#[test]
fn fallback_clamps_non_positive_inputs_to_safe_defaults() {
    assert_eq!(fallback_size_dp(0, 0, 0, 0), (250, 100));
}

#[test]
fn fallback_uses_max_bounds_only_when_min_bounds_are_absent() {
    assert_eq!(fallback_size_dp(0, 0, 320, 580), (320, 580));
}

#[test]
fn fallback_mixes_per_axis_sources_independently() {
    // 宽有 MIN 高缺 MIN: 宽用 MIN=80, 高退 MAX=580(逐轴独立回退)。
    assert_eq!(fallback_size_dp(80, 0, 320, 580), (80, 580));
}
