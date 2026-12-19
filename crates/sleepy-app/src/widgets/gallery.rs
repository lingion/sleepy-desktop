//! WidgetGalleryData.kt(b356e2349)直译: 画廊家族分组与每排框宽高比。
//! 分组键 = receiver 简名按序去后缀(LinkedHashMap 首现序);
//! 组内按声明面积降序稳定排序, 首位为主变体; 每排框比例由该排
//! 面积最大者(并列取首个)的声明宽高比决定。

use crate::widgets::forms::{all_widget_variants, WidgetVariantInfo};

/// WidgetGalleryGroup(:11-17)。
#[derive(Debug, Clone, PartialEq)]
pub struct WidgetGalleryGroup {
    pub key: String,
    pub primary_variant: WidgetVariantInfo,
    pub all_variants: Vec<WidgetVariantInfo>,
    pub is_multi_size: bool,
    pub remaining_variants: Vec<WidgetVariantInfo>,
}

/// widgetFamilyKey(:64-73): 顺序去后缀(Kotlin removeSuffix 链, 每步只去一个)。
fn widget_family_key(receiver_name: &str) -> String {
    let mut s = receiver_name.to_string();
    for suffix in [
        "SmallWidgetProvider",
        "SmallWidgetReceiver",
        "WideWidgetReceiver",
        "WideWidgetProvider",
        "VerticalWidgetProvider",
        "HorizontalWidgetProvider",
        "WidgetProvider",
        "WidgetReceiver",
    ] {
        if let Some(stripped) = s.strip_suffix(suffix) {
            s = stripped.to_string();
        }
    }
    s
}

fn area(v: &WidgetVariantInfo) -> i64 {
    v.width_dp as i64 * v.height_dp as i64
}

/// buildGroups(:44-61): 首现序分组 → 组内面积降序稳定排序 → 首位主变体。
pub fn build_groups() -> Vec<WidgetGalleryGroup> {
    let mut order: Vec<String> = Vec::new();
    let mut grouped: Vec<(String, Vec<WidgetVariantInfo>)> = Vec::new();
    for variant in all_widget_variants() {
        let key = widget_family_key(variant.receiver_name);
        if let Some(entry) = grouped.iter_mut().find(|(k, _)| *k == key) {
            entry.1.push(*variant);
        } else {
            order.push(key.clone());
            grouped.push((key, vec![*variant]));
        }
    }
    let _ = order;
    grouped
        .into_iter()
        .map(|(key, variants)| {
            let mut sorted = variants;
            // Kotlin sortedByDescending 稳定 → sort_by_key 同为稳定排序, 保同面积相对序。
            sorted.sort_by_key(|v| std::cmp::Reverse(area(v)));
            let primary = sorted[0];
            let is_multi_size = sorted.len() > 1;
            let remaining_variants: Vec<WidgetVariantInfo> =
                sorted.iter().filter(|v| **v != primary).copied().collect();
            WidgetGalleryGroup {
                key,
                primary_variant: primary,
                all_variants: sorted,
                is_multi_size,
                remaining_variants,
            }
        })
        .collect()
}

/// rowBoxAspectRatios(:24-37): 每元素返回所在排「大卡」的声明宽高比;
/// columns <= 0 → panic(基线 require)。
pub fn row_box_aspect_ratios(variants: &[WidgetVariantInfo], columns: usize) -> Vec<f32> {
    assert!(columns > 0, "columns must be positive");
    variants
        .iter()
        .enumerate()
        .map(|(index, _)| {
            let row_start = index / columns * columns;
            let row = &variants[row_start..(row_start + columns).min(variants.len())];
            let dominant = row.iter().map(area).max().unwrap();
            let leader = row.iter().find(|v| area(v) == dominant).unwrap();
            leader.width_dp as f32 / leader.height_dp as f32
        })
        .collect()
}
