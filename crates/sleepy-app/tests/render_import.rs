//! render-1 义务4: screens-5 导入预览/入口/草稿箱绘制接线纯逻辑锁。
//! 真源: screens/import/{preview_ui,entry,draft_box} 已锁模型 +
//! ImportSheet.kt 视觉常量(模型注释携带行号)。
//! 只锁 token 到色板的折算与分区前景配对, 绘制面 cargo check 编译验证。

use sleepy_app::render::import::{preview_container_color, section_foreground};
use sleepy_app::screens::import::preview_ui::{PreviewSection, PreviewSectionKind};
use sleepy_app::theme::palette::light_scheme;

#[test]
fn container_tokens_map_to_palette_roles() {
    // ImportSheet.kt L1443-1461 徽章底色 token 与色板角色一一对应。
    let scheme = light_scheme();
    assert_eq!(
        preview_container_color(&scheme, "primaryContainer"),
        scheme.primary_container
    );
    assert_eq!(
        preview_container_color(&scheme, "errorContainer"),
        scheme.error_container
    );
    assert_eq!(
        preview_container_color(&scheme, "secondaryContainer"),
        scheme.secondary_container
    );
    assert_eq!(
        preview_container_color(&scheme, "tertiaryContainer"),
        scheme.tertiary_container
    );
    assert_eq!(
        preview_container_color(&scheme, "surfaceContainer"),
        scheme.surface_container
    );
}

#[test]
fn explicit_fg_wins_and_otherwise_pairs_on_container() {
    // 模型注释: 基线仅红条显式给字色, 其余分区由 container 配对推导。
    let scheme = light_scheme();
    let mut warning = PreviewSection {
        kind: PreviewSectionKind::ParserWarning,
        container: "errorContainer",
        fg: Some("onErrorContainer"),
        title: None,
        hint: None,
        items: Vec::new(),
        overflow: None,
        monospace: false,
    };
    assert_eq!(
        section_foreground(&scheme, &warning),
        scheme.on_error_container
    );
    warning.fg = None;
    assert_eq!(
        section_foreground(&scheme, &warning),
        scheme.on_error_container
    );
    let info = PreviewSection {
        kind: PreviewSectionKind::Info,
        container: "surfaceContainer",
        fg: None,
        title: None,
        hint: None,
        items: Vec::new(),
        overflow: None,
        monospace: false,
    };
    assert_eq!(section_foreground(&scheme, &info), scheme.on_surface);
}
