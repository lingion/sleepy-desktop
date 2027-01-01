use sleepy_app::widgets::gallery::WidgetGalleryGroup;

/// 安卓 b356e2349 的五个家族全是多尺寸组。验证单尺寸行为时保留真实
/// 主变体与家族键, 但构造只有一个成员、没有剩余变体的一致测试夹具。
pub fn single_size_group(group: WidgetGalleryGroup) -> WidgetGalleryGroup {
    WidgetGalleryGroup {
        all_variants: vec![group.primary_variant],
        is_multi_size: false,
        remaining_variants: Vec::new(),
        ..group
    }
}
