//! WidgetManagementCore.kt + WidgetRoutes.kt(b356e2349)纯逻辑直译。
//! 管理页一行一实例: 元数据序 → 系统枚举 id 序; 绑定缺席绝不调表名查询;
//! 表已删(查名返回 None)按跟随默认渲染。tap requestCode = widgetId
//! (每实例独立, 防 FLAG_UPDATE_CURRENT 下互相覆盖点击动作);
//! Intent flags/target 属平台壳, 折算表记录。

use crate::widgets::forms::WidgetVariantInfo;

/// PlacedWidgetItem(WidgetManagementViewModel.kt:25-29)。
#[derive(Debug, Clone, PartialEq)]
pub struct PlacedWidgetItem {
    pub widget_id: i32,
    pub variant: WidgetVariantInfo,
    pub table_name: Option<String>,
}

/// buildPlacedItems(WidgetManagementCore.kt:26-40)。
pub fn build_placed_items(
    variants: &[WidgetVariantInfo],
    ids_for: impl Fn(&WidgetVariantInfo) -> Vec<i32>,
    binding_for: impl Fn(i32) -> Option<i64>,
    table_name_for: impl Fn(i64) -> Option<String>,
) -> Vec<PlacedWidgetItem> {
    let mut rows = Vec::new();
    for variant in variants {
        for id in ids_for(variant) {
            let table_name = binding_for(id).and_then(&table_name_for);
            rows.push(PlacedWidgetItem {
                widget_id: id,
                variant: *variant,
                table_name,
            });
        }
    }
    rows
}

/// WidgetRoutes.tapRequestCode: requestCode = widgetId(每实例唯一)。
pub fn tap_request_code(widget_id: i32) -> i32 {
    widget_id
}
