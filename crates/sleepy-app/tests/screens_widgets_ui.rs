//! 义务5 四屏绘制接线纯逻辑锁: 画廊卡框比例越界回落(基线
//! WidgetGalleryScreen.kt:312/:333/:473 if index in indices else 1.2f)。

use sleepy_app::screens::widgets::ui::ratio_at;

#[test]
fn ratio_at_returns_declared_row_ratio_when_index_in_range() {
    assert_eq!(ratio_at(&[1.5, 2.0], 0), 1.5);
    assert_eq!(ratio_at(&[1.5, 2.0], 1), 2.0);
}

#[test]
fn ratio_at_falls_back_to_1_2_out_of_range_or_invalid() {
    assert_eq!(ratio_at(&[], 3), 1.2);
    assert_eq!(ratio_at(&[1.5], 2), 1.2);
    assert_eq!(ratio_at(&[f32::NAN], 0), 1.2);
    assert_eq!(ratio_at(&[0.0], 0), 1.2);
    assert_eq!(ratio_at(&[-2.0], 0), 1.2);
    assert_eq!(ratio_at(&[f32::INFINITY], 0), 1.2);
}
