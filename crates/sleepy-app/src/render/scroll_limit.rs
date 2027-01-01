//! 弹窗滚动区高度上限注入(app-closeout 后续修复轮): Android `heightIn(max =
//! …dp)` 在屏幕可用高度不足时会随之变小, 按钮始终留在可见区域内; 旧实现把
//! `max_height`/`min_scrolled_height` 都钉死在安卓上限值, 窗口被用户缩小、
//! 可用高度小于「上限 + 弹窗其余部分(标题/按钮行/内外边距/间距)」时,
//! `min_scrolled_height` 会把滚动区强撑到上限, 底部按钮被挤出窗口外点不到
//! (main.rs 五处 ScrollArea 的历史注释)。
//!
//! `scroll_area_height_limit` 把三者(安卓上限、窗口内容区高度、该弹窗滚动区
//! 以外的预留高度)折算成单一上限, 调用方把同一个返回值同时传给
//! `max_height` 与 `min_scrolled_height`。

/// 滚动区高度下限(pt): 小于此值滚动条本身已难以交互, Material 最小触控目标
/// 48dp 的通常取值, 作为极矮窗口下的兜底, 不随窗口继续收缩。
pub const MIN_SCROLL_HEIGHT: f32 = 48.0;

/// 折算滚动区上限: `min(安卓上限, max(窗口内容区高度 - 预留高度, 48))`。
///
/// - `android_max`: 安卓侧 `heightIn(max = …dp)` 的原值, 数值单位 pt 1:1 对应。
/// - `window_content_height`: 当前窗口内容区可用高度, 取
///   `egui::Context::content_rect().height()`(0.38.0 未弃用接口, :3442)。
/// - `reserved`: 该弹窗里滚动区以外、固定会占用的高度(标题/按钮行/内外边距/
///   间距的实际数值相加, 由调用方按各弹窗实际结构给出, 见各调用点注释)。
pub fn scroll_area_height_limit(
    android_max: f32,
    window_content_height: f32,
    reserved: f32,
) -> f32 {
    let available = (window_content_height - reserved).max(MIN_SCROLL_HEIGHT);
    android_max.min(available)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn returns_android_max_when_window_tall_enough() {
        // 窗口内容区 800, 预留 108(webdav_settings_dialog 口径), 上限 520:
        // 800 - 108 = 692 远大于 520, 取安卓上限本身。
        let got = scroll_area_height_limit(520.0, 800.0, 108.0);
        assert_eq!(got, 520.0);
    }

    #[test]
    fn shrinks_with_window_but_never_exceeds_available_space() {
        // 窗口内容区 300, 预留 108: 可用 192 < 上限 520, 取 192;
        // 192 + 108 = 300 == 窗口内容区高度, 不超出窗口。
        let got = scroll_area_height_limit(520.0, 300.0, 108.0);
        assert_eq!(got, 192.0);
        assert!(got + 108.0 <= 300.0);
    }

    #[test]
    fn floors_at_minimum_when_window_extremely_short() {
        // 窗口内容区 120, 预留 108: 可用仅 12, 低于下限 48, 夹到 48。
        let got = scroll_area_height_limit(520.0, 120.0, 108.0);
        assert_eq!(got, MIN_SCROLL_HEIGHT);
        assert!(got >= MIN_SCROLL_HEIGHT);
    }
}
