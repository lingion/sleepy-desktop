//! render-1 新增组件: 可展开分组卡容器(SettingsCard, SettingsCards.kt:82-152)
//! + 通用展开/收起交互几何(AccordionControls.kt 全文件)。
//!
//! 基线证据(冻结 b356e2349):
//! - AccordionControls.kt:58-71 accordionSpatialSpec/accordionEffectsSpec:
//!   LiquidGlass(含 glasmio) spring(dampingRatio=1, stiffness=380) + tween(180);
//!   classic 走 MaterialTheme.motionScheme 默认档(未固定数值, 记 None);
//! - :74-90 AccordionChevron: Icon size 24dp, rotate 0↔180;
//! - :92-127 AccordionIconButton: 判据是 `LocalUiStyle.current == UiStyle.LiquidGlass`
//!   (AccordionControls.kt:107), 不是 SettingsStyle.is_glasmio 的 "LiquidGlass && host"。
//!   LiquidGlass 分支走 GlasmioPlainDisclosureButton (GlasmioChromeBridge.kt:315-336:
//!   Box.size(48.dp) 内嵌 SfIcon("chevron.up"/"chevron.down", size 20.dp), 按展开态
//!   换符号、不旋转); 其余 (classic) 走 GlassIconButton.size(48.dp) 内嵌 24dp
//!   AccordionChevron 旋转 (AccordionControls.kt:74-90 + :112-126)。
//! - :174-207 AccordionHeader: Row heightIn(min=48dp),
//!   contentPadding 默认 horizontal=16/vertical=8;
//! - SettingsCards.kt:82-152 SettingsCard: glasmio 分支委托
//!   SettingsGroupedList+SettingsPreferenceEntry(trailing SfIcon
//!   chevron.up/chevron.down, Modifier.size(22dp), icon size=17dp,
//!   图标按展开态切换符号、不旋转); classic/LiquidGlass 分支共用
//!   AccordionHeader + AccordionContent, 卡形 classic=SleepyTheme.shapes.large
//!   16dp / LiquidGlass=FlClashGlassShape(26f)(单点 =
//!   screens::mine::settings::layout::LIQUID_GLASS_CARD_CORNER_DP);
//!   展开内容 padding start/end=cardInset(16) top=headerGap(8) bottom=cardInset(16)
//!   (:140-145); glasmio 展开内容无额外 padding, 由内部行自行处理(:115-117)。
//!
//! 本批(B03)只落组件几何与状态机纯函数, 不接入任何页面、不碰 main.rs、不碰 golden
//! (FIX_PLAN B03: "新增测试: 组件单测; 不碰 golden")。接入由后续批次(C07f/C09b 等)完成。

use crate::render::icons::{
    icon_mesh_scaled, paint_icon, EXPAND_MORE_OUTLINED, KEYBOARD_ARROW_DOWN_ROUNDED,
    KEYBOARD_ARROW_UP_ROUNDED,
};
use crate::screens::mine::settings::layout::{
    SettingsStyle, GLASMIO_MEDIUM_CORNER_DP, LIQUID_GLASS_CARD_CORNER_DP, MIN_ROW_HEIGHT_DP,
};
use crate::theme::palette::WakeUpColorScheme;
use crate::theme::shape::{corner_radius, ShapeToken};
use crate::theme::type_scale::{text_format, TypeToken};

/// 可展开分组卡的三种容器形态(FIX_PLAN B03 验收①)。
/// Classic 与 LiquidGlass(非 glasmio)在安卓源码里走同一段 Compose 分支,
/// 仅卡形圆角不同; Glasmio 走完全不同的 SettingsGroupedList 委托分支。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardStyle {
    Classic,
    LiquidGlass,
    Glasmio,
}

impl CardStyle {
    /// 从既有的 SettingsStyle(liquid_glass + glass_host_present)解析三态。
    /// SettingsStyle.is_glasmio() 语义等价于 Android 侧 isGlasmioSettings
    /// (SettingsLayout.kt:75-76), 本文件复用同一单点, 不重复定义判据。
    pub fn resolve(style: SettingsStyle) -> Self {
        if style.is_glasmio() {
            CardStyle::Glasmio
        } else if style.liquid_glass {
            CardStyle::LiquidGlass
        } else {
            CardStyle::Classic
        }
    }

    /// LocalUiStyle.current == LiquidGlass 判据(AccordionControls.kt:61,70):
    /// Glasmio 是 LiquidGlass 的子态, 两者共享同一套动效常量。
    pub const fn is_liquid_glass_family(self) -> bool {
        !matches!(self, CardStyle::Classic)
    }
}

/// 卡片圆角(dp)。Classic=16(SleepyShapes.large), LiquidGlass=26
/// (FlClashGlashShape(26f), 单点取 settings/layout 已锁常量),
/// Glasmio=26(groupShape 走 glasmio medium, 数值相同但语义是分组形状而非卡形)。
pub fn card_corner_dp(style: CardStyle) -> f32 {
    match style {
        CardStyle::Classic => corner_radius(ShapeToken::Large),
        CardStyle::LiquidGlass => LIQUID_GLASS_CARD_CORNER_DP,
        CardStyle::Glasmio => GLASMIO_MEDIUM_CORNER_DP,
    }
}

/// 四边内边距(dp)。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EdgeInsetsDp {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl EdgeInsetsDp {
    pub const ZERO: Self = Self {
        left: 0.0,
        top: 0.0,
        right: 0.0,
        bottom: 0.0,
    };
}

/// 展开内容区内边距(SettingsCards.kt:140-145 classic/LiquidGlass;
/// glasmio 分支内容自行处理, 本层不重复加 padding, :115-117)。
pub fn card_content_padding_dp(style: CardStyle) -> EdgeInsetsDp {
    match style {
        CardStyle::Glasmio => EdgeInsetsDp::ZERO,
        CardStyle::Classic | CardStyle::LiquidGlass => EdgeInsetsDp {
            left: 16.0,
            right: 16.0,
            top: 8.0,
            bottom: 16.0,
        },
    }
}

/// 头部行最小高度(dp)。classic/LiquidGlass 走 AccordionHeader heightIn(min=48dp)
/// (AccordionControls.kt:190); glasmio 走 SettingsPreferenceEntry 无描述档
/// minRowHeight=52dp(settings/layout::MIN_ROW_HEIGHT_DP, SettingsLayout.kt:72)。
pub fn header_min_height_dp(style: CardStyle) -> f32 {
    match style {
        CardStyle::Glasmio => MIN_ROW_HEIGHT_DP,
        CardStyle::Classic | CardStyle::LiquidGlass => 48.0,
    }
}

/// 头部行横向内边距(dp)。两条路径都是 16dp
/// (AccordionHeader 默认 contentPadding horizontal=16, AccordionControls.kt:180;
/// SettingsPreferenceEntry 非预内缩分支 horizontal=16, SettingsLayout.kt:482)。
pub const fn header_horizontal_padding_dp() -> f32 {
    16.0
}

/// 头部行纵向内边距(dp)。两条路径都是 8dp(AccordionHeader 默认 vertical=8;
/// glasmio 无描述/无内容档 preference_row_vertical_padding=8, settings/layout.rs)。
pub const fn header_vertical_padding_dp() -> f32 {
    8.0
}

/// 展开/收起切换的视觉呈现方式。
/// classic: 单一 chevron 图标旋转 0↔180(AccordionChevron, AccordionControls.kt:74-90)。
/// LiquidGlass(含 glasmio): 两枚不同符号(chevron.up/chevron.down)按展开态二选一,
/// 不旋转(GlasmioPlainDisclosureButton, GlasmioChromeBridge.kt:329-334)。
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ToggleAffordance {
    RotatingChevron { button_dp: f32, icon_dp: f32 },
    SwappedGlyph { box_dp: f32, icon_dp: f32 },
}

/// 头部展开指示控件几何:
/// - classic: AccordionIconButton 非 LiquidGlass 支 → GlassIconButton.size(48.dp)
///   内嵌 AccordionChevron.size(24.dp)(AccordionControls.kt:112-126, :83);
/// - LiquidGlass: AccordionIconButton LiquidGlass 支 → GlasmioPlainDisclosureButton
///   Box.size(48.dp) 内嵌 SfIcon size 20.dp(GlasmioChromeBridge.kt:325, :333);
/// - Glasmio(SettingsCards.kt 的 SettingsGroupedList 委托): 不走 AccordionIconButton,
///   而是 SettingsPreferenceEntry 的 trailing SfIcon(Modifier.size(22.dp), size 17.dp,
///   SettingsCards.kt:102-109)。
pub fn toggle_affordance(style: CardStyle) -> ToggleAffordance {
    match style {
        CardStyle::Glasmio => ToggleAffordance::SwappedGlyph {
            box_dp: 22.0,
            icon_dp: 17.0,
        },
        CardStyle::LiquidGlass => ToggleAffordance::SwappedGlyph {
            box_dp: 48.0,
            icon_dp: 20.0,
        },
        CardStyle::Classic => ToggleAffordance::RotatingChevron {
            button_dp: 48.0,
            icon_dp: 24.0,
        },
    }
}

/// chevron 目标旋转角度(AccordionChevron, AccordionControls.kt:74-83):
/// 展开 180°, 收起 0°。只对 RotatingChevron 形态(classic)有意义;
/// LiquidGlass/Glasmio 换符号不旋转。
pub fn chevron_rotation_deg(expanded: bool) -> f32 {
    if expanded {
        180.0
    } else {
        0.0
    }
}

/// 经典 chevron 绘制(AccordionChevron 旋转进度): 同一张 id 跨帧取展开态的动画值
/// (收起=0, 展开=1), 网格按真实 pixels_per_point 生成后绕 rect 中心旋转 0↔180°。
pub(crate) fn paint_rotating_chevron(
    ui: &egui::Ui,
    id: egui::Id,
    rect: egui::Rect,
    expanded: bool,
    tint: egui::Color32,
) {
    let progress = ui.ctx().animate_bool(id, expanded);
    let rotation = progress * std::f32::consts::PI;
    let pixels_per_point = ui.ctx().pixels_per_point();
    let mut mesh = icon_mesh_scaled(&EXPAND_MORE_OUTLINED, rect, tint, pixels_per_point);
    if rotation != 0.0 {
        let center = rect.center();
        let cos = rotation.cos();
        let sin = rotation.sin();
        for vertex in &mut mesh.vertices {
            let v = vertex.pos - center;
            vertex.pos = center + egui::vec2(v.x * cos - v.y * sin, v.x * sin + v.y * cos);
        }
    }
    ui.painter().add(egui::Shape::mesh(mesh));
}

/// 效果动效时长(ms)。判据是 `LocalUiStyle.current == UiStyle.LiquidGlass`
/// (AccordionControls.kt:70), 与 host 无关; LiquidGlass 与 Glasmio 都 tween(180)。
/// classic 走 MaterialTheme.motionScheme.fastEffectsSpec() 默认档, 未钉死具体数值, 记 None。
pub fn accordion_effects_duration_ms(style: CardStyle) -> Option<u32> {
    if style.is_liquid_glass_family() {
        Some(180)
    } else {
        None
    }
}

/// 空间动效弹簧参数(critically damped)。判据 `LocalUiStyle.current == UiStyle::LiquidGlass`
/// (AccordionControls.kt:60-63): LiquidGlass 与 Glasmio 都 spring(dampingRatio=1, stiffness=380);
/// classic 走 MaterialTheme.motionScheme.fastSpatialSpec() 默认档, 记 None。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpringParams {
    pub damping_ratio: f32,
    pub stiffness: f32,
}

pub fn accordion_spring(style: CardStyle) -> Option<SpringParams> {
    if style.is_liquid_glass_family() {
        Some(SpringParams {
            damping_ratio: 1.0,
            stiffness: 380.0,
        })
    } else {
        None
    }
}

/// 展开/收起状态机(FIX_PLAN B03 验收③)。纯状态, 不含任何 egui 绘制。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ExpandableCardState {
    expanded: bool,
}

impl ExpandableCardState {
    pub const fn new(expanded: bool) -> Self {
        Self { expanded }
    }

    pub const fn expanded(self) -> bool {
        self.expanded
    }

    pub fn toggle(&mut self) -> bool {
        self.expanded = !self.expanded;
        self.expanded
    }

    pub fn set_expanded(&mut self, expanded: bool) {
        self.expanded = expanded;
    }
}

/// 可展开分组卡的真实绘制入口(SettingsCards.kt:82-152 SettingsCard)。
/// 布局要点(逐条对安卓):
/// - 卡片容器: fillMaxWidth, clip(cardShape) + glassSurfaceBackground(colors.surfaceContainer),
///   圆角 classic=SleepyTheme.shapes.large(16) / LiquidGlass=FlClashGlassShape(26);
/// - 头部 AccordionHeader(AccordionControls.kt:174-207): Row fillMaxWidth,
///   padding(horizontal=16, vertical=8), heightIn(min=48), spacedBy(8), CenterVertically;
///   标题列 weight(1f) Text(title, headingStyle, onSurface), headingStyle 非 glasmio =
///   titleSmall SemiBold(SettingsLayout.kt:79-88); 尾部 AccordionIconButton;
/// - 展开内容: 经典/LiquidGlass 分支 padding(start=16, end=16, top=8, bottom=16)
///   (SettingsCards.kt:140-145), glasmio 分支无额外 padding(:115-117)。
///
/// 本函数只做整卡的组件级绘制(不接页面), 供 golden 组件场景消费。
pub fn paint_expandable_card(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: CardStyle,
    title: &str,
    state: &mut ExpandableCardState,
) {
    let _ = paint_expandable_card_with_content(ui, scheme, style, title, state, |ui| {
        let (rect, _) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 24.0), egui::Sense::hover());
        ui.painter().rect_filled(
            rect,
            egui::CornerRadius::same(corner_radius(ShapeToken::Small) as u8),
            scheme.surface_container_high,
        );
    });
}

/// 设置页与组件场景共用的折叠卡；只有展开时才绘制并返回内容动作。
pub fn paint_expandable_card_with_content<R>(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: CardStyle,
    title: &str,
    state: &mut ExpandableCardState,
    content: impl FnOnce(&mut egui::Ui) -> R,
) -> Option<R> {
    let corner = card_corner_dp(style);
    let header_min = header_min_height_dp(style);
    let pad_x = header_horizontal_padding_dp();
    let pad_y = header_vertical_padding_dp();
    let content_pad = card_content_padding_dp(style);
    let mut result = None;

    // 卡片底: surfaceContainer, 圆角按形态; 内容在卡内排。
    egui::Frame::new()
        .fill(scheme.surface_container)
        .corner_radius(egui::CornerRadius::same(corner as u8))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            // 头部行: 固定高度至少 header_min, 横向 16 / 纵向 8 内边距, 标题与箭头水平居中。
            let header_rect = egui::Rect::from_min_size(
                ui.cursor().min,
                egui::vec2(
                    ui.available_width(),
                    (header_min + 2.0 * pad_y).max(header_min),
                ),
            );
            let resp = ui.allocate_rect(header_rect, egui::Sense::click());
            resp.widget_info(|| {
                egui::WidgetInfo::labeled(
                    egui::Role::Button,
                    ui.is_enabled(),
                    crate::render::strings::resolve_string(title),
                )
            });
            if resp.clicked() {
                state.toggle();
            }
            // 标题: headingStyle 非 glasmio = titleSmall SemiBold(SettingsLayout.kt:79-88)。
            let title_token = TypeToken::TitleSmall;
            let title_color = scheme.on_surface;
            let galley = ui.painter().layout_job({
                let mut fmt = text_format(title_token);
                fmt.color = title_color;
                egui::text::LayoutJob::single_section(
                    crate::render::strings::resolve_string(title),
                    fmt,
                )
            });
            let text_x = header_rect.min.x + pad_x;
            let text_y = header_rect.center().y - galley.size().y * 0.5;
            ui.painter()
                .galley(egui::pos2(text_x, text_y), galley, title_color);
            // 尾部展开指示控件: 几何按 toggle_affordance; 经典形态按展开态做 0↔180 旋转, 液态玻璃/Glasmio 换符号不旋转。
            let (box_dp, icon_dp) = match toggle_affordance(style) {
                ToggleAffordance::RotatingChevron { button_dp, icon_dp } => (button_dp, icon_dp),
                ToggleAffordance::SwappedGlyph { box_dp, icon_dp } => (box_dp, icon_dp),
            };
            let box_rect = egui::Rect::from_center_size(
                egui::pos2(
                    header_rect.max.x - pad_x - box_dp * 0.5,
                    header_rect.center().y,
                ),
                egui::vec2(box_dp, box_dp),
            );
            let icon_rect =
                egui::Rect::from_center_size(box_rect.center(), egui::vec2(icon_dp, icon_dp));
            let tint = scheme.on_surface_variant;
            match style {
                CardStyle::Classic => {
                    let id = ui.make_persistent_id(("expandable_card_chevron", title));
                    paint_rotating_chevron(ui, id, icon_rect, state.expanded(), tint);
                }
                CardStyle::LiquidGlass | CardStyle::Glasmio => {
                    let icon: &'static crate::render::icons::Icon = if state.expanded() {
                        &KEYBOARD_ARROW_UP_ROUNDED
                    } else {
                        &KEYBOARD_ARROW_DOWN_ROUNDED
                    };
                    paint_icon(ui.painter(), icon, icon_rect, tint);
                }
            }
            if state.expanded() {
                result = Some(
                    egui::Frame::new()
                        .inner_margin(egui::Margin {
                            left: content_pad.left as i8,
                            right: content_pad.right as i8,
                            top: content_pad.top as i8,
                            bottom: content_pad.bottom as i8,
                        })
                        .show(ui, content)
                        .inner,
                );
            }
        });
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn style(liquid_glass: bool, glass_host_present: bool) -> SettingsStyle {
        SettingsStyle::resolve(liquid_glass, glass_host_present)
    }

    #[test]
    fn resolves_three_container_forms() {
        assert_eq!(CardStyle::resolve(style(false, false)), CardStyle::Classic);
        assert_eq!(CardStyle::resolve(style(false, true)), CardStyle::Classic);
        assert_eq!(
            CardStyle::resolve(style(true, false)),
            CardStyle::LiquidGlass
        );
        assert_eq!(CardStyle::resolve(style(true, true)), CardStyle::Glasmio);
    }

    #[test]
    fn corner_radius_per_style() {
        assert_eq!(card_corner_dp(CardStyle::Classic), 16.0);
        assert_eq!(card_corner_dp(CardStyle::LiquidGlass), 26.0);
        assert_eq!(card_corner_dp(CardStyle::Glasmio), 26.0);
    }

    #[test]
    fn content_padding_matches_baseline() {
        let classic = card_content_padding_dp(CardStyle::Classic);
        assert_eq!(classic.left, 16.0);
        assert_eq!(classic.right, 16.0);
        assert_eq!(classic.top, 8.0);
        assert_eq!(classic.bottom, 16.0);
        assert_eq!(card_content_padding_dp(CardStyle::LiquidGlass), classic);
        assert_eq!(
            card_content_padding_dp(CardStyle::Glasmio),
            EdgeInsetsDp::ZERO
        );
    }

    #[test]
    fn header_min_height_differs_for_glasmio() {
        assert_eq!(header_min_height_dp(CardStyle::Classic), 48.0);
        assert_eq!(header_min_height_dp(CardStyle::LiquidGlass), 48.0);
        assert_eq!(header_min_height_dp(CardStyle::Glasmio), 52.0);
    }

    #[test]
    fn header_padding_constants() {
        assert_eq!(header_horizontal_padding_dp(), 16.0);
        assert_eq!(header_vertical_padding_dp(), 8.0);
    }

    #[test]
    fn toggle_affordance_per_style() {
        assert_eq!(
            toggle_affordance(CardStyle::Classic),
            ToggleAffordance::RotatingChevron {
                button_dp: 48.0,
                icon_dp: 24.0
            }
        );
        // LiquidGlass 走 AccordionIconButton 的 LiquidGlass 分支:
        // GlasmioPlainDisclosureButton 48dp 盒 + 20dp 静态双箭头, 不旋转。
        assert_eq!(
            toggle_affordance(CardStyle::LiquidGlass),
            ToggleAffordance::SwappedGlyph {
                box_dp: 48.0,
                icon_dp: 20.0
            }
        );
        assert_eq!(
            toggle_affordance(CardStyle::Glasmio),
            ToggleAffordance::SwappedGlyph {
                box_dp: 22.0,
                icon_dp: 17.0
            }
        );
    }

    #[test]
    fn chevron_rotation_targets() {
        assert_eq!(chevron_rotation_deg(true), 180.0);
        assert_eq!(chevron_rotation_deg(false), 0.0);
    }

    #[test]
    fn motion_specs_only_fixed_for_liquid_glass_family() {
        assert_eq!(accordion_effects_duration_ms(CardStyle::Classic), None);
        assert_eq!(
            accordion_effects_duration_ms(CardStyle::LiquidGlass),
            Some(180)
        );
        assert_eq!(accordion_effects_duration_ms(CardStyle::Glasmio), Some(180));
        assert_eq!(accordion_spring(CardStyle::Classic), None);
        let glass_spring = accordion_spring(CardStyle::LiquidGlass).unwrap();
        assert_eq!(glass_spring.damping_ratio, 1.0);
        assert_eq!(glass_spring.stiffness, 380.0);
        assert_eq!(accordion_spring(CardStyle::Glasmio), Some(glass_spring));
    }

    #[test]
    fn expand_collapse_state_machine() {
        let mut state = ExpandableCardState::new(false);
        assert!(!state.expanded());
        assert!(state.toggle());
        assert!(state.expanded());
        assert!(!state.toggle());
        assert!(!state.expanded());
        state.set_expanded(true);
        assert!(state.expanded());
        state.set_expanded(true);
        assert!(state.expanded());
    }

    #[test]
    fn default_state_is_collapsed() {
        assert!(!ExpandableCardState::default().expanded());
    }

    #[test]
    fn classic_chevron_flips_vertically_when_expanded() {
        fn last_chevron_vertices(expanded: bool) -> Vec<egui::Pos2> {
            let scheme = crate::theme::palette::light_scheme();
            let ctx = egui::Context::default();
            let mut state = ExpandableCardState::new(expanded);
            let mut vertices = Vec::new();
            for _ in 0..3 {
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(600.0, 1000.0),
                    )),
                    ..Default::default()
                };
                let mut output = ctx.run_ui(input, |ui| {
                    paint_expandable_card_with_content(
                        ui,
                        &scheme,
                        CardStyle::Classic,
                        "expandable_card_test",
                        &mut state,
                        |_ui| {},
                    );
                });
                output.textures_delta.clear();
                vertices = output
                    .shapes
                    .iter()
                    .rev()
                    .find_map(|clipped| match &clipped.shape {
                        egui::Shape::Mesh(mesh) => {
                            Some(mesh.vertices.iter().map(|v| v.pos).collect::<Vec<_>>())
                        }
                        _ => None,
                    })
                    .unwrap_or_default();
            }
            vertices
        }

        let collapsed = last_chevron_vertices(false);
        let expanded = last_chevron_vertices(true);
        assert!(!collapsed.is_empty());
        assert_eq!(collapsed.len(), expanded.len());
        let center_y = (collapsed[0].y + expanded[0].y) / 2.0;
        for (before, after) in collapsed.iter().zip(&expanded) {
            let flipped = after.y - center_y;
            let original = before.y - center_y;
            assert!(
                (flipped + original).abs() < 0.01,
                "chevron vertex not mirrored: collapsed {before:?}, expanded {after:?}"
            );
        }
    }
}
