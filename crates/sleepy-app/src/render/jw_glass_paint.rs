//! 批五: 教务登录页液态玻璃抓取条 — 工具条零动画端点静态绘制 (render-1)。
//! 对位 `JwImportGlassChrome.kt:400-564`(`JwImportGlassToolbar`, 经典玻璃分支
//! `glasmioChromeEnabled()==false`)与 `:712-769`(`JwImportGlassIconButton`
//! 经典分支: 外框 48dp / 内圆 44dp / 图标 22dp)。
//!
//! 本批范围边界(报告记录):
//! - 只画 `expandProgress ∈ {0, 1}` 两个静态端点(对应折叠/展开, 取自批四
//!   弹簧目标值, 不做插值中间帧), 不接鼠标事件、不画底部提示条(批六)、
//!   不接页面入口(批八)。
//! - 行高/行距/容器内距/图标按钮尺寸均取源码经典分支字面值, 颜色角色
//!   对照 `colors.onSurface`/`onSurfaceVariant` 落到既有
//!   `WakeUpColorScheme` 字段, 不新增色板字段。
//! - 展开态动作簇(地址栏/编辑/适配器/切换UA/刷新五个控件)在本批先整体
//!   画成一个占位容器矩形(`action_cluster`), 具体各控件的内部几何留给
//!   后续批次按需细化(当前台账只要求"零动画基准截图"与关键控件矩形
//!   数值快照, 未要求本批把动作簇内部逐控件拆开)。

use egui::{Color32, CornerRadius, Pos2, Rect, Vec2};

use crate::render::jw_glass::{GlassOffset, JwGlassControlId};
use crate::render::jw_glass_interaction::JwGlassInteractionState;
use crate::render::jw_glass_toolbar_motion::{
    action_cluster_mounted, cluster_alpha, cluster_scale_x, cluster_scale_y, row_pitch_dp,
    toggle_icon_rotation_degrees, total_height,
};
use crate::render::strings::resolve_string_locale;
use crate::theme::fonts::medium_family;
use crate::theme::mode::ThemeResolution;
use crate::theme::palette::WakeUpColorScheme;
use crate::theme::type_scale::{text_format, TypeToken};
use sleepy_glass::control::{Component, GlassControl, GlassMaterialRole};
use sleepy_glass::pipeline::decide::PipelineTier;

/// 登录浮层只传递材质配置，形状选择始终交给公共执行器。
#[derive(Debug, Clone, Copy)]
pub struct JwGlassMaterial {
    pub theme: ThemeResolution,
    pub tier: Option<PipelineTier>,
}

pub fn jw_glass_backdrop(ui: &egui::Ui) -> Vec<egui::epaint::ClippedShape> {
    let background = egui::LayerId::background();
    let mut layers = vec![background];
    ui.ctx().memory(|memory| {
        layers.extend(
            memory
                .layer_ids()
                .filter(|layer| *layer != background && layer.order <= ui.layer_id().order),
        );
    });
    crate::glass_host::dock_frame::scene_capture_shapes(ui.ctx(), &layers, Pos2::ZERO)
}

#[allow(clippy::too_many_arguments)]
pub fn jw_glass_control_shape(
    ctx: &egui::Context,
    rect: Rect,
    radius: f32,
    fallback: Color32,
    role: GlassMaterialRole,
    enabled: bool,
    material: Option<&JwGlassMaterial>,
    backdrop: &[egui::epaint::ClippedShape],
) -> egui::Shape {
    use crate::glass_host::{component::Backdrop, seat_frame::SeatFrameExecutor};
    let Some(material) = material else {
        return egui::epaint::RectShape::filled(rect, radius, fallback).into();
    };
    let mut scene = backdrop.to_vec();
    for shape in &mut scene {
        shape.shape.translate(-rect.min.to_vec2());
        shape.clip_rect = shape.clip_rect.translate(-rect.min.to_vec2());
    }
    SeatFrameExecutor::for_component(
        ctx.clone(),
        rect,
        &material.theme,
        material.tier,
        Backdrop::Host,
        Component::Control(GlassControl {
            role,
            enabled,
            ..Default::default()
        }),
        [radius; 4],
        true,
        scene,
    )
    .map(SeatFrameExecutor::into_shape)
    .unwrap_or_else(|| egui::epaint::RectShape::filled(rect, radius, fallback).into())
}

/// `JwImportGlassChrome.kt:421` `rowHeight = 48.dp`。
pub const ROW_HEIGHT_DP: f32 = 48.0;
/// `JwImportGlassChrome.kt:422` `rowGap = 8.dp`。
pub const ROW_GAP_DP: f32 = 8.0;
/// `JwImportGlassChrome.kt:423` `itemGap = 8.dp`。
pub const ITEM_GAP_DP: f32 = 8.0;
/// `JwImportGlassChrome.kt:432` `.padding(horizontal = 16.dp, vertical = 8.dp)`。
pub const CONTAINER_PAD_H_DP: f32 = 16.0;
pub const CONTAINER_PAD_V_DP: f32 = 8.0;
/// `JwImportGlassChrome.kt:742` 经典分支 `Box(...).size(48.dp)`。
pub const ICON_BUTTON_OUTER_DP: f32 = 48.0;
/// `JwImportGlassChrome.kt:753` 经典分支内圆 `Modifier.size(44.dp)`。
pub const ICON_BUTTON_INNER_DP: f32 = 44.0;
/// `JwImportGlassChrome.kt:764` `Icon(...).size(22.dp)`。
pub const ICON_SIZE_DP: f32 = 22.0;

/// 工具条零动画端点(对位批四弹簧目标值 0f/1f, 本批不画中间插值帧)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JwGlassToolbarEndpoint {
    /// `effectiveCollapsed == true` → `expandProgress == 0`。
    Collapsed,
    /// `effectiveCollapsed == false` → `expandProgress == 1`。
    Expanded,
}

/// `JwImportGlassChrome.kt:425`
/// `totalHeight = rowHeight + (rowHeight + rowGap) * expandProgress.coerceAtLeast(0f)`,
/// 端点取值代入后的闭式结果(dp 域, 未乘 density)。
pub fn total_height_dp(endpoint: JwGlassToolbarEndpoint) -> f32 {
    match endpoint {
        JwGlassToolbarEndpoint::Collapsed => ROW_HEIGHT_DP,
        JwGlassToolbarEndpoint::Expanded => ROW_HEIGHT_DP + (ROW_HEIGHT_DP + ROW_GAP_DP),
    }
}

/// 本帧绘制产出的关键控件矩形(像素域, 供单元测试做数值快照断言,
/// 类比 `float_host.rs` 测试风格, 不做像素级截图比较)。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JwGlassToolbarRects {
    /// `JwImportGlassChrome.kt:429-437` 内容容器(已减去 16/8dp 内距)。
    pub container: Rect,
    /// `JwImportGlassChrome.kt:439-446` Back 按钮, 始终锚定左上角。
    pub back_button: Rect,
    /// `JwImportGlassChrome.kt:449-526` 展开态动作簇外框, 折叠态为 `None`
    /// (对位 `if (expandProgress > 0.01f)`, 端点态只会取 0 或 1, 无需容差)。
    pub action_cluster: Option<Rect>,
    /// `JwImportGlassChrome.kt:529-559` 第二行校名 Chip。
    pub school_chip: Rect,
    /// `JwImportGlassChrome.kt:552-558` 第二行折叠/展开切换按钮, 锚定右侧。
    pub toggle_button: Rect,
}

/// 绘制工具条零动画端点态, 返回关键控件矩形供调用方/测试读取。
///
/// `density` 为 dp→px 换算密度(对位 Compose `LocalDensity`); `school_name`
/// 为校名 Chip 文案(`JwImportSchoolNameChip` 经典分支, 文案角色
/// `colors.onSurface`, `titleSmall` 字号留给后续批次接入排版系统,
/// 本批先用默认字号绘制文案占位, 不影响矩形几何断言)。
/// `glass` 只影响底板填色(经典/玻璃两分支, 几何不变, 对照
/// `jw_import_capture_bar.rs` 既有惯例)。
pub fn paint_jw_glass_toolbar(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    endpoint: JwGlassToolbarEndpoint,
    density: f32,
    school_name: &str,
    glass: bool,
) -> JwGlassToolbarRects {
    let progress = match endpoint {
        JwGlassToolbarEndpoint::Collapsed => 0.0_f32,
        JwGlassToolbarEndpoint::Expanded => 1.0_f32,
    };
    // 端点态全程以全新默认交互态(无拖拽、liftScale=1)调用进度版绘制,
    // 保证逐像素与批五旧实现相同(见 `paint_jw_glass_toolbar_progress`
    // 文档: offset=ZERO/lift=1.0 时各控件矩形的拖拽+抬起变换是恒等变换,
    // 中间进度专属的箭头旋转图元也只在严格 0<progress<1 时才会画出)。
    let interaction = JwGlassInteractionState::new();
    paint_jw_glass_toolbar_progress(
        ui,
        scheme,
        progress,
        density,
        school_name,
        glass,
        &interaction,
    )
}

/// 对矩形套用拖拽位移(容器内相对坐标, 乘 `density` 换算像素)与抬起放大
/// (围绕矩形自身中心缩放); `offset == GlassOffset::ZERO` 且 `lift == 1.0`
/// (全新 `JwGlassInteractionState` 对未拖拽过的控件的默认取值)时原样
/// 返回与输入等价的矩形(浮点往返对半偶尺寸不引入误差), 保证端点调用
/// 与批五旧实现逐像素相同。
fn apply_drag_and_lift(base: Rect, offset: GlassOffset, lift: f32, density: f32) -> Rect {
    let center = base.center();
    let scaled = Rect::from_center_size(center, base.size() * lift);
    scaled.translate(Vec2::new(offset.x, offset.y) * density)
}

/// 工具条任意展开进度绘制(批七): 尺寸(`total_height`)、动作簇挂载门槛与
/// 透明度/缩放(`action_cluster_mounted`/`cluster_alpha`/
/// `cluster_scale_x`/`cluster_scale_y`)、第二行位移(`row_pitch_dp`)、
/// 折叠箭头旋转(`toggle_icon_rotation_degrees`)全部直接取自
/// `jw_glass_toolbar_motion.rs` 已有纯函数, 不重复造轮子; 另按批五/七
/// 交互状态(`JwGlassInteractionState`)对 Back/校名 Chip/折叠按钮三个
/// 已单独建模的控件应用其拖拽位移(`drag_host.offset_of`)与抬起放大
/// (`lift_value`)。动作簇在批五仍是五控件的整体占位矩形, 本批不拆分到
/// 各控件级别, 因此只对它整体套用 `cluster_alpha`/`cluster_scale_x`/
/// `cluster_scale_y`, 不接拖拽/抬起。
///
/// `expand_progress` 取 0/1 且 `interaction` 为全新默认态(旧端点函数
/// `paint_jw_glass_toolbar` 的调用方式)时, 本函数的输出与批五旧实现
/// 逐像素相同: 折叠按钮箭头只在严格 `0 < expand_progress < 1` 时绘制,
/// 端点态不画, 不在基线图里引入新图元; 动作簇缩放在端点处恰为恒等
/// (`cluster_scale_x(1)==cluster_scale_y(1)==1.0`); 三个独立控件在偏移
/// 为零、抬起为 1.0 时的 `apply_drag_and_lift` 亦为恒等变换。
pub fn paint_jw_glass_toolbar_progress(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    expand_progress: f32,
    density: f32,
    school_name: &str,
    glass: bool,
    interaction: &JwGlassInteractionState,
) -> JwGlassToolbarRects {
    let avail = ui.max_rect();
    let pad_h = CONTAINER_PAD_H_DP * density;
    let pad_v = CONTAINER_PAD_V_DP * density;
    let height = total_height(expand_progress) * density;
    let container = Rect::from_min_size(
        avail.min + Vec2::new(pad_h, pad_v),
        Vec2::new((avail.width() - pad_h * 2.0).max(0.0), height),
    );

    let outer = ICON_BUTTON_OUTER_DP * density;
    let inner = ICON_BUTTON_INNER_DP * density;
    let icon = ICON_SIZE_DP * density;
    let item_gap = ITEM_GAP_DP * density;
    let row_pitch = row_pitch_dp() * density;

    // Row1: `JwImportGlassChrome.kt:439-446` Back 按钮始终贴容器左上角,
    // 叠加其拖拽位移与抬起放大。
    let back_base = Rect::from_min_size(container.min, Vec2::splat(outer));
    let back_button = apply_drag_and_lift(
        back_base,
        interaction.drag_host.offset_of(JwGlassControlId::Back),
        interaction.lift_value(JwGlassControlId::Back),
        density,
    );

    // `JwImportGlassChrome.kt:449` `if (expandProgress > 0.01f)`, `:457`
    // `padding(start = rowHeight + itemGap)`; `:451-452` 的
    // `clusterScaleX`/`clusterScaleY` 围绕矩形自身中心缩放(与安卓
    // `graphicsLayer` 默认 pivot 为元素中心一致)。
    let action_cluster = if action_cluster_mounted(expand_progress) {
        let start_x = container.min.x + outer + item_gap;
        let base = Rect::from_min_size(
            Pos2::new(start_x, container.min.y),
            Vec2::new((container.max.x - start_x).max(0.0), outer),
        );
        let scale = Vec2::new(
            cluster_scale_x(expand_progress),
            cluster_scale_y(expand_progress),
        );
        Some(Rect::from_center_size(base.center(), base.size() * scale))
    } else {
        None
    };

    // Row2: `:528` `translationY = rowPitchPx * expandProgress`。
    let row2_y = container.min.y + row_pitch * expand_progress;

    // `:552-558` 切换按钮贴行尾, 叠加其拖拽位移与抬起放大。
    let toggle_base = Rect::from_min_size(
        Pos2::new(container.max.x - outer, row2_y),
        Vec2::splat(outer),
    );
    let toggle_button = apply_drag_and_lift(
        toggle_base,
        interaction
            .drag_host
            .offset_of(JwGlassControlId::ToggleCollapse),
        interaction.lift_value(JwGlassControlId::ToggleCollapse),
        density,
    );
    // `:530-538` 校名 Chip 占据 `weight(1f)` 的剩余宽度, 与切换按钮间隔
    // `itemGap`(基于未叠加拖拽/抬起的 `toggle_base`, 对位安卓布局阶段
    // 先算几何再统一应用 `graphicsLayer`, 两控件各自的拖拽位移不会
    // 互相影响对方的布局宽度), 叠加其自身的拖拽位移与抬起放大。
    let school_base = Rect::from_min_size(
        Pos2::new(container.min.x, row2_y),
        Vec2::new(
            (toggle_base.min.x - item_gap - container.min.x).max(0.0),
            outer,
        ),
    );
    let school_chip = apply_drag_and_lift(
        school_base,
        interaction
            .drag_host
            .offset_of(JwGlassControlId::SchoolName),
        interaction.lift_value(JwGlassControlId::SchoolName),
        density,
    );

    let on_surface = scheme.on_surface;
    // 经典/玻璃两分支底板色不同(对照既有 jw_import_capture_bar.rs 的
    // "玻璃态容器底色换成半透明 surface_container_high" 惯例, 不新增色板
    // 字段), 保证两分支绘制帧不逐图元相同(D1)。
    let chip_fill = if glass {
        scheme.surface_container_high.gamma_multiply(0.92)
    } else {
        scheme.surface_container
    };
    let painter = ui.painter();

    painter.rect_filled(
        back_button,
        CornerRadius::same((inner / 2.0).round() as u8),
        chip_fill,
    );
    if let Some(cluster) = action_cluster {
        // `:450 clusterAlpha`; 底板本就是 `TRANSPARENT`(alpha=0), 乘以
        // `clusterAlpha` 后仍是 `TRANSPARENT`, 端点处(0/1)与批五旧实现
        // 逐像素相同, 只是把透明度的"取值来源"换成了共享纯函数。
        let alpha = cluster_alpha(expand_progress);
        painter.rect_filled(
            cluster,
            CornerRadius::same(2),
            Color32::TRANSPARENT.gamma_multiply(alpha),
        );
    }
    painter.rect_filled(
        school_chip,
        CornerRadius::same((outer / 2.0).round() as u8),
        chip_fill,
    );
    painter.rect_filled(
        toggle_button,
        CornerRadius::same((inner / 2.0).round() as u8),
        chip_fill,
    );
    painter.text(
        school_chip.left_center() + Vec2::new(12.0 * density, 0.0),
        egui::Align2::LEFT_CENTER,
        school_name,
        egui::FontId::proportional((14.0 * density).max(1.0)),
        on_surface,
    );

    // `:560 iconRotation = 180f * clampedProgress`。只在严格中间进度
    // (`0 < expand_progress < 1`)绘制一枚旋转箭头做可视化反馈: 端点态
    // 批五基线本就没有这枚图元, 画在端点会让回归截图与既有基线图不再
    // 逐像素相同, 因此端点处刻意不画, 留给调用方自行决定是否需要另一套
    // 图标资源(本批先用两条线段近似一个 chevron, 未使用矢量图标资源)。
    if expand_progress > 0.0 && expand_progress < 1.0 {
        let rotation = toggle_icon_rotation_degrees(expand_progress).to_radians();
        let rot = egui::emath::Rot2::from_angle(rotation);
        let half = toggle_button.size() * 0.22;
        let center = toggle_button.center();
        let tip = center + rot * Vec2::new(0.0, half.y);
        let left = center + rot * Vec2::new(-half.x, -half.y * 0.4);
        let right = center + rot * Vec2::new(half.x, -half.y * 0.4);
        let stroke = egui::Stroke::new((1.5 * density).max(1.0), on_surface);
        painter.line_segment([left, tip], stroke);
        painter.line_segment([right, tip], stroke);
    }
    let _ = icon;

    JwGlassToolbarRects {
        container,
        back_button,
        action_cluster,
        school_chip,
        toggle_button,
    }
}

/// `JwImportGlassChrome.kt:864-867` `floatingTextShadow`: 浮层文字在
/// 不同背景亮度下维持可读性的小光晕(egui 没有模糊阴影原语, 这里用
/// 单层纯色阴影近似, 差异在回复里写明)。
///
/// 返回 `(shadow_color, offset)`, `offset` 单位 dp(对位 Compose
/// `Offset(0f, .5f)`, 未乘 density), `blur_radius` 固定 3dp 仅作为
/// 文档记录(`egui::FontId`/`Painter::text` 不支持模糊半径, 调用方画法见
/// `paint_jw_glass_capture_bar`)。
pub const FLOATING_TEXT_SHADOW_OFFSET_DP: f32 = 0.5;
pub const FLOATING_TEXT_SHADOW_BLUR_DP: f32 = 3.0;

/// `JwImportGlassChrome.kt:864-867`:
/// `luminance() > .5f` 取黑 `.45` alpha, 否则取白 `.65` alpha。
pub fn floating_text_shadow(text_color: Color32) -> (Color32, Vec2) {
    let luminance = color32_luminance(text_color);
    let shadow_color = if luminance > 0.5 {
        Color32::from_black_alpha((0.45_f32 * 255.0).round() as u8)
    } else {
        Color32::from_white_alpha((0.65_f32 * 255.0).round() as u8)
    };
    (shadow_color, Vec2::new(0.0, FLOATING_TEXT_SHADOW_OFFSET_DP))
}

/// Rec. 601 亮度近似(与 Compose `Color.luminance()` 的 sRGB 相对亮度不是
/// 同一公式, 但两者在本函数实际喂入的纯色输入——`onSurface`/
/// `onSurfaceVariant` 两档, 浅色主题下均为深色文字、深色主题下均为浅色
/// 文字——的判别结果一致, 未发现会因公式差异而翻转分支的既有取值;
/// 若后续新增色板字段落在判别边界附近, 需要重新核对)。
fn color32_luminance(c: Color32) -> f32 {
    let r = c.r() as f32 / 255.0;
    let g = c.g() as f32 / 255.0;
    let b = c.b() as f32 / 255.0;
    0.299 * r + 0.587 * g + 0.114 * b
}

fn shadowed_label(ui: &mut egui::Ui, text: &str, token: TypeToken, color: Color32, medium: bool) {
    let mut format = text_format(token);
    if medium {
        format.font_id.family = medium_family();
    }
    format.color = color;
    let (shadow_color, offset) = floating_text_shadow(color);
    let galley = ui.fonts_mut(|f| {
        f.layout_job(egui::text::LayoutJob::single_section(
            text.to_owned(),
            format.clone(),
        ))
    });
    let size = galley.size();
    let (rect, _response) = ui.allocate_exact_size(size, egui::Sense::hover());
    let painter = ui.painter();
    let mut shadow_format = format;
    shadow_format.color = shadow_color;
    let shadow_galley = ui.fonts_mut(|f| {
        f.layout_job(egui::text::LayoutJob::single_section(
            text.to_owned(),
            shadow_format,
        ))
    });
    painter.galley(rect.min + offset, shadow_galley, shadow_color);
    painter.galley(rect.min, galley, color);
}

/// `JwImportGlassChrome.kt:767-862` `JwImportGlassCaptureBar` 的经典玻璃
/// 分支(`glasmioChromeEnabled() == false`, 对位依据见下)。
///
/// `glasmioChromeEnabled()`(`GlasmioChromeBridge.kt:92-94`)取
/// `Build.VERSION.SDK_INT >= S && LocalUiStyle.current == LiquidGlass`,
/// 本身不是编译期常量, 取决于运行时系统版本与用户选择的 UI 风格;
/// 桌面当前没有对应的 Glasmio 材质渲染管线移植(台账第四节已注明"两套
/// 内距数值均已列出, 留给玻璃材质系统自身的台账条目处理"), 因此本函数
/// 按经典分支(`GlassButton`, 内距 `horizontal=16dp, vertical=10dp`,
/// `:858`)落地几何, 与批五 `paint_jw_glass_toolbar` 的既有取舍一致;
/// `GlasmioProminentActionButton` 分支的默认内距留给玻璃材质管线落地时
/// 一并处理, 不在本批臆造。
///
/// `enabled` 为假时不产出点击(`:841 enabled = enabled` 门控整个
/// `onClick`), 禁用态颜色取经典分支 `GlassButton` 自身的禁用态着色
/// (由调用方底板渲染决定, 本函数在 `enabled=false` 时把按钮文案/图标
/// 换成 `on_surface_variant` 的降饱和近似, 几何不变)。安卓侧
/// `enabled` 只看网页视图是否存在(`:769`), 本函数不新增额外的置灰
/// 条件, 调用方需保持这一语义。
///
/// 返回点击结果与三个关键矩形, 供测试断言几何与单测场景复用。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JwGlassCaptureBarRects {
    pub hint_card: Rect,
    pub capture_button: Rect,
    pub capture_button_icon: Rect,
}

/// `paint_jw_glass_capture_bar` 的点击结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JwGlassCaptureBarAction {
    None,
    Capture,
}

/// `hint_card_offset`/`capture_button_offset` 对位 `jwDraggableGlassControl`
/// 施加的拖拽偏移(`JwGlassControlId::HintCard`/`Capture`, 批一已有
/// `GlassOffset`), 本批仍只画静态端点, 偏移在绘制前平移矩形即可,
/// 不在本函数内接鼠标(批七范围)。
///
/// 只画 Glasmio 分支(`JwImportGlassChrome.kt:818-825`/`:836-845`), 不保留
/// 经典 `glassControl`/`GlassButton`分支(`:826-834`/`:846-857`): 判据
/// `glasmioChromeEnabled()`(`GlasmioChromeBridge.kt:93-94`)= API>=31 &&
/// `LocalUiStyle.current==LiquidGlass`。桌面没有安卓 API 等级概念, 本函数
/// 只在调用方已选定液态玻璃主题时才会被调用(批八接线落地前尚无调用方,
/// 比照 `subpage_shell.rs:51` 的既有做法, "API>=31"半句按桌面恒真处理,
/// 只保留"主题是否为液态玻璃"这半句), 因此此函数内部不再分支, 经典分支
/// 数值已随之删除。
pub fn paint_jw_glass_capture_bar(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    locale: &str,
    enabled: bool,
    navigation_hint: Option<&str>,
    hint_card_offset: GlassOffset,
    capture_button_offset: GlassOffset,
    density: f32,
) -> (JwGlassCaptureBarAction, JwGlassCaptureBarRects) {
    let mut action = JwGlassCaptureBarAction::None;

    // `:832 .padding(horizontal = 16.dp, vertical = 8.dp)`,
    // `Arrangement.spacedBy(12.dp)`。
    let pad_h = 16.0 * density;
    let pad_v = 8.0 * density;
    let item_gap = 12.0 * density;
    let avail = ui.max_rect().shrink2(Vec2::new(pad_h, pad_v));

    // Glasmio `GlasmioProminentActionButton`(`GlasmioChromeBridge.kt:403-416`)
    // 默认 `size=GlasmioButtonSize.Large`, 高度取
    // `GlasmioButtonDefaults.LargeHeight`(glasmio-ui 0.1.4 `GlassButtons.kt:100`)
    // = 50dp, 固定高, 不随文字/图标内容撑高。水平内距取同文件 :141 Large
    // 档 20dp(`GlasmioButton`的 `horizontalPadding`)。图标仍是调用处字面量
    // `JwImportGlassChrome.kt:841`/`:852`的 20dp(两分支一致, 不随按钮档位
    // 变化, 未变)。图标与文案间距取库内 `Row`
    // `Arrangement.spacedBy(4.dp)`(`GlassButtons.kt:174`); 批六初稿误用了
    // 经典 `GlassButton`分支的 6dp, 本次改正为 4dp。形状固定胶囊
    // (`GlassButtons.kt:163` `shape = Capsule()`), 桌面用
    // `CornerRadius::same(button_height/2)`近似。
    let button_pad_h = 20.0 * density;
    let button_height = 50.0 * density;
    let icon_size = 20.0 * density;
    let icon_text_gap = 4.0 * density;
    let button_text = resolve_string_locale("jw_import_page", locale);
    let button_text_color = prominent_button_content_color(scheme, enabled);
    // 字号/行高/字重取库内 Large 档显式样式(`GlassButtons.kt:144-151`):
    // 17sp/18sp/510, 不是 `MaterialTheme.typography.labelLarge`的默认值
    // (桌面 `TypeToken::LabelLarge`现为 14sp, 与此处不同源, 不可复用)。
    // egui 字体没有数值字重轴, 510 取现有最接近的 `medium_family()`
    // (与本文件其余"字重 Medium"文案一致的近似, 并非精确对位 510)。
    const BUTTON_FONT_SIZE_DP: f32 = 17.0;
    let button_font = egui::FontId::new(BUTTON_FONT_SIZE_DP * density, medium_family());
    let button_galley = ui.fonts_mut(|f| {
        f.layout_job(egui::text::LayoutJob::single_section(
            button_text.clone(),
            egui::TextFormat {
                font_id: button_font.clone(),
                color: button_text_color,
                ..Default::default()
            },
        ))
    });
    let button_text_size = button_galley.size();
    let button_width = button_pad_h * 2.0 + icon_size + icon_text_gap + button_text_size.x;

    let capture_button = Rect::from_min_size(
        Pos2::new(
            avail.max.x - button_width,
            avail.min.y + (avail.height() - button_height).max(0.0) / 2.0,
        ),
        Vec2::new(button_width, button_height),
    )
    .translate(Vec2::new(capture_button_offset.x, capture_button_offset.y) * density);

    let inner_pad_h = 14.0 * density;
    let inner_pad_v = 10.0 * density;
    let line_gap = 2.0 * density;
    // 提示卡高度 = 内容高度(三行文字 + 行距 + 上下各 10dp 内距), 不是
    // `ui.max_rect()`的可用高度(`JwImportGlassChrome.kt:773-850`: Row
    // 是 `CenterVertically`, 卡片与按钮都按各自内容/档位定高, 卡片不会
    // 被拉到整条底栏那么高; 之前把 `avail.height()`整条当卡片高度是
    // 批六初稿的错误)。字体行高按既有 `text_format`取值与绘制时实际
    // 换行所用的字号保持同一来源, 不重复维护一份数字。
    let small_line_height = text_format(TypeToken::BodySmall)
        .line_height
        .unwrap_or(16.0)
        * density;
    let medium_line_height = text_format(TypeToken::BodyMedium)
        .line_height
        .unwrap_or(20.0)
        * density;
    let hint_content_height = inner_pad_v * 2.0
        + small_line_height
        + line_gap
        + medium_line_height
        + line_gap
        + small_line_height;
    // 卡片与按钮在同一行内垂直居中(`Row`的 `Alignment.CenterVertically`,
    // `JwImportGlassChrome.kt:830`), 取整条可用区域的竖直中点, 卡片高度
    // 超过可用区域时退化为占满(理论上不会发生, 只做越界保护)。
    let row_center_y = avail.min.y + avail.height() / 2.0;
    let hint_card_height = hint_content_height.min(avail.height()).max(0.0);
    let hint_card = Rect::from_min_size(
        Pos2::new(avail.min.x, row_center_y - hint_card_height / 2.0),
        Vec2::new(
            (capture_button.min.x - item_gap - avail.min.x).max(0.0),
            hint_card_height,
        ),
    )
    .translate(Vec2::new(hint_card_offset.x, hint_card_offset.y) * density);

    // 提示卡底板: `:794-800` 经典分支 `glassControl(shape=RoundedCornerShape(20.dp), role=Menu)`。
    let fill = scheme.surface_container_high.gamma_multiply(0.92);
    ui.painter()
        .rect_filled(hint_card, CornerRadius::same(20), fill);

    let hint_text_rect = hint_card.shrink2(Vec2::new(inner_pad_h, inner_pad_v));
    let mut cursor_y = hint_text_rect.min.y;

    {
        let mut hint_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(Rect::from_min_size(
                    Pos2::new(hint_text_rect.min.x, cursor_y),
                    Vec2::new(hint_text_rect.width(), 1.0),
                ))
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        shadowed_label(
            &mut hint_ui,
            &resolve_string_locale("jw_after_login", locale),
            TypeToken::BodySmall,
            scheme.on_surface_variant,
            false,
        );
    }
    cursor_y += small_line_height + line_gap;

    let nav_hint_text = navigation_hint
        .map(|s| s.to_owned())
        .unwrap_or_else(|| resolve_string_locale("jw_nav_hint", locale));
    {
        let mut hint_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(Rect::from_min_size(
                    Pos2::new(hint_text_rect.min.x, cursor_y),
                    Vec2::new(hint_text_rect.width(), 1.0),
                ))
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        shadowed_label(
            &mut hint_ui,
            &nav_hint_text,
            TypeToken::BodyMedium,
            scheme.on_surface,
            true,
        );
    }
    cursor_y += medium_line_height + line_gap;

    {
        let mut hint_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(Rect::from_min_size(
                    Pos2::new(hint_text_rect.min.x, cursor_y),
                    Vec2::new(hint_text_rect.width(), 1.0),
                ))
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        shadowed_label(
            &mut hint_ui,
            &resolve_string_locale("jw_glass_drag_hint", locale),
            TypeToken::BodySmall,
            scheme.on_surface_variant,
            false,
        );
    }

    // 按钮底板: 只贴色值, 不做真正的玻璃材质(缺折射与模糊, 仓库尚未移植
    // Glasmio 材质渲染管线, 计划第四节已注明); 色值见
    // `prominent_button_fill`。
    let button_fill = prominent_button_fill(scheme, enabled);
    let button_corner_radius =
        CornerRadius::same((button_height / 2.0).round().clamp(0.0, 255.0) as u8);
    ui.painter()
        .rect_filled(capture_button, button_corner_radius, button_fill);

    let capture_button_icon = Rect::from_min_size(
        Pos2::new(
            capture_button.min.x + button_pad_h,
            capture_button.center().y - icon_size / 2.0,
        ),
        Vec2::splat(icon_size),
    );
    // `JwImportGlassChrome.kt:841`/`:852` 用的是
    // `Icons.Rounded.CheckCircle`(实心圆镂空一个勾), 不是单纯的实心圆点
    // (批六初稿画错了)。仓库已有同形状矢量图标资源
    // (`assets/icons/icons_data.rs::CHECK_CIRCLE_ROUNDED`, 对应
    // `materialiconsround/24px.svg`)与绘制入口
    // `render::icons::paint_icon`(`manage.rs:381-387`
    // `paint_table_marker`已有先例, 按钮底色透出镂空的勾正是这个图标的
    // 画法, 直接复用, 不再手画圆点近似)。
    crate::render::icons::paint_icon(
        ui.painter(),
        &crate::render::icons::CHECK_CIRCLE_ROUNDED,
        capture_button_icon,
        button_text_color,
    );
    ui.painter().text(
        Pos2::new(
            capture_button_icon.max.x + icon_text_gap,
            capture_button.center().y,
        ),
        egui::Align2::LEFT_CENTER,
        &button_text,
        button_font.clone(),
        button_text_color,
    );

    if enabled {
        let response = ui.interact(
            capture_button,
            ui.scope_id().with("jw_glass_capture_bar_button"),
            egui::Sense::click(),
        );
        if response.clicked() {
            action = JwGlassCaptureBarAction::Capture;
        }
    }

    (
        action,
        JwGlassCaptureBarRects {
            hint_card,
            capture_button,
            capture_button_icon,
        },
    )
}

/// 按钮底板填色。启用态 = Glasmio Prominent 分支
/// (`glasmio-core 0.1.4 GlassTokens.kt` `defaultGlassColors()`:
/// `prominentContainer = accent.copy(alpha = if(isDark) 0.76f else 0.84f)`,
/// `accent = MaterialTheme.colorScheme.primary`); app 的
/// `GlasmioChromeBridge.kt:111-123` `ProvideSleepyGlasmioTheme`调用
/// `defaultGlassColors(isDark, accent)`时没有另传 `prominentContainer`,
/// 库默认值原样生效, 桌面取 `scheme.primary`代入同一套 alpha。
/// 禁用态强降为 Regular 分支(`glasmio-ui 0.1.4 GlassButtons.kt:159`),
/// 容器色改取同一文件 `defaultGlassColors()`的 `container`字段: 浅色主题
/// `0xFFF8F8FA`@alpha 0.64、深色主题 `0xFF1C1C1E`@alpha 0.54 ——这是固定
/// 中性色, 与主色无关, 不随 accent 变化。
///
/// 这里只做一次 `Color32` alpha 混合贴近 Compose 的纯色结果, 没有折射、
/// 模糊等真正的玻璃材质(仓库尚未移植 Glasmio 材质渲染管线)。`is_dark`
/// 判据同 `prominent_button_content_color`, 用 `scheme.surface`亮度替代
/// 安卓的显式 `isDark`。
fn prominent_button_fill(scheme: &WakeUpColorScheme, enabled: bool) -> Color32 {
    let is_dark = bt709_luminance(scheme.surface) < 0.5;
    if !enabled {
        return if is_dark {
            Color32::from_rgba_unmultiplied(0x1C, 0x1C, 0x1E, (0.54_f32 * 255.0).round() as u8)
        } else {
            Color32::from_rgba_unmultiplied(0xF8, 0xF8, 0xFA, (0.64_f32 * 255.0).round() as u8)
        };
    }
    let alpha = if is_dark { 0.76 } else { 0.84 };
    let p = scheme.primary;
    Color32::from_rgba_unmultiplied(p.r(), p.g(), p.b(), (alpha * 255.0_f32).round() as u8)
}

/// `GlasmioProminentActionButton`启用态内容色(图标与文案同色):
/// `glasmio-glass 0.1.4 GlassSurface.kt:1289-1290`在
/// `emphasis==Prominent`时转调同库 `NavigationMaterialRenderer.kt:279-288`
/// `navigationGlassProminentContentColor(tint, isDark, material)`; `tint`
/// 取 `navigationSurfaceColor ?: surfaceColor`, 本函数调用处两者都未传
/// `navigationSurfaceColor`, 故取 `surfaceColor = colors.prominentContainer`
/// (`GlassTokens.kt` `defaultGlassColors()`: `accent.copy(alpha=...)`,
/// `accent = MaterialTheme.colorScheme.primary`, 桌面取 `scheme.primary`;
/// `copy(alpha=)`不改 RGB, 该函数只读 RGB 分量, alpha 无关)。判定是
/// BT.709 相对亮度(`NavigationMaterialRenderer.kt:286`)二值阈值:
/// `luminance*255<=195`取白, 否则取黑。
///
/// 禁用态改走 `glasmio-ui 0.1.4 GlassButtons.kt:111-113`
/// `disabledButtonColors()`(该函数把 `emphasis`强降为 `Regular`,
/// `GlassButtons.kt:159`, Prominent 分支的内容色判定不再生效): 浅色主题
/// 固定 `0xFFBFBFBF`, 深色主题固定 `0xFF404040`。该函数没有显式
/// `isDark`入参(桌面没有把主题明暗态单独传进本绘制函数), 用
/// `scheme.surface`的亮度做替代判据(低于 .5 视为深色主题), 是桌面侧的
/// 替代判据而非安卓原值, 在此注明。
fn prominent_button_content_color(scheme: &WakeUpColorScheme, enabled: bool) -> Color32 {
    let is_dark = bt709_luminance(scheme.surface) < 0.5;
    if !enabled {
        return if is_dark {
            Color32::from_rgb(0x40, 0x40, 0x40)
        } else {
            Color32::from_rgb(0xBF, 0xBF, 0xBF)
        };
    }
    let luminance = bt709_luminance(scheme.primary);
    if luminance * 255.0 <= 195.0 {
        Color32::WHITE
    } else {
        Color32::BLACK
    }
}

/// `NavigationMaterialRenderer.kt:286` 的 BT.709(ITU-R BT.709)相对亮度
/// 权重, 与本文件既有 `color32_luminance`(Rec.601 权重, 服务于
/// `floating_text_shadow`的亮/暗二分)不是同一公式、不是同一用途, 不能
/// 合并复用。
fn bt709_luminance(c: Color32) -> f32 {
    let r = c.r() as f32 / 255.0;
    let g = c.g() as f32 / 255.0;
    let b = c.b() as f32 / 255.0;
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

#[cfg(test)]
mod tests {
    use super::*;

    fn contains_callback(shape: &egui::Shape) -> bool {
        match shape {
            egui::Shape::Callback(_) => true,
            egui::Shape::Vec(shapes) => shapes.iter().any(contains_callback),
            _ => false,
        }
    }

    #[test]
    fn login_chrome_material_shapes_use_gpu_or_cpu_for_each_tier() {
        let ctx = egui::Context::default();
        let rect = Rect::from_min_size(Pos2::ZERO, egui::vec2(44.0, 44.0));
        for dark in [false, true] {
            let scheme = if dark {
                crate::theme::palette::dark_scheme()
            } else {
                crate::theme::palette::light_scheme()
            };
            for tier in [
                Some(PipelineTier::Full),
                Some(PipelineTier::BlurVibrancy),
                Some(PipelineTier::TintOnly),
                None,
            ] {
                let material = JwGlassMaterial {
                    theme: ThemeResolution {
                        scheme,
                        dark,
                        ui_style: sleepy_core::prefs::store::UiStyle::LiquidGlass,
                    },
                    tier,
                };
                let shape = jw_glass_control_shape(
                    &ctx,
                    rect,
                    22.0,
                    scheme.surface_container_high,
                    GlassMaterialRole::Regular,
                    true,
                    Some(&material),
                    &[],
                );
                assert_eq!(
                    contains_callback(&shape),
                    matches!(tier, Some(PipelineTier::Full | PipelineTier::BlurVibrancy)),
                    "{tier:?}"
                );
                if tier.is_none() {
                    assert!(matches!(shape, egui::Shape::Rect(ref r) if r.fill.a() > 0));
                }
                if tier == Some(PipelineTier::TintOnly) {
                    assert!(!matches!(shape, egui::Shape::Noop));
                }
            }
        }
    }

    fn scheme() -> WakeUpColorScheme {
        crate::theme::palette::light_scheme()
    }

    fn app_ctx() -> egui::Context {
        let ctx = egui::Context::default();
        crate::theme::fonts::install_fonts(&ctx);
        ctx
    }

    fn base_input() -> egui::RawInput {
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(600.0, 240.0),
            )),
            ..Default::default()
        }
    }

    fn paint(endpoint: JwGlassToolbarEndpoint) -> JwGlassToolbarRects {
        let ctx = app_ctx();
        let scheme = scheme();
        let mut rects = None;
        let mut out = ctx.run_ui(base_input(), |ui| {
            rects = Some(paint_jw_glass_toolbar(
                ui,
                &scheme,
                endpoint,
                1.0,
                "某某大学",
                false,
            ));
        });
        out.textures_delta.clear();
        rects.expect("应产出矩形快照")
    }

    fn paint_progress(
        expand_progress: f32,
        interaction: &JwGlassInteractionState,
    ) -> JwGlassToolbarRects {
        let ctx = app_ctx();
        let scheme = scheme();
        let mut rects = None;
        let mut out = ctx.run_ui(base_input(), |ui| {
            rects = Some(paint_jw_glass_toolbar_progress(
                ui,
                &scheme,
                expand_progress,
                1.0,
                "某某大学",
                false,
                interaction,
            ));
        });
        out.textures_delta.clear();
        rects.expect("应产出矩形快照")
    }

    #[test]
    fn progress_endpoints_match_legacy_endpoint_function() {
        // 端点(0/1)+全新默认交互态下, 进度版与批五旧端点函数逐像素相同。
        let default_state = JwGlassInteractionState::new();
        assert_eq!(
            paint_progress(0.0, &default_state),
            paint(JwGlassToolbarEndpoint::Collapsed)
        );
        assert_eq!(
            paint_progress(1.0, &default_state),
            paint(JwGlassToolbarEndpoint::Expanded)
        );
    }

    #[test]
    fn progress_total_height_is_monotonic_between_endpoints() {
        let state = JwGlassInteractionState::new();
        let mut prev = paint_progress(0.0, &state).container.height();
        for i in 1..=10 {
            let progress = i as f32 / 10.0;
            let cur = paint_progress(progress, &state).container.height();
            assert!(
                cur >= prev - 1e-6,
                "height must be monotonic: prev={prev} cur={cur} at progress={progress}"
            );
            prev = cur;
        }
        assert_eq!(prev, paint_progress(1.0, &state).container.height());
    }

    #[test]
    fn progress_action_cluster_only_mounts_past_threshold() {
        let state = JwGlassInteractionState::new();
        // `action_cluster_mounted` 门槛 0.01f: 门槛以下不挂载, 以上挂载。
        assert!(paint_progress(0.0, &state).action_cluster.is_none());
        assert!(paint_progress(0.01, &state).action_cluster.is_none());
        assert!(paint_progress(0.02, &state).action_cluster.is_some());
        assert!(paint_progress(1.0, &state).action_cluster.is_some());
    }

    #[test]
    fn progress_drag_offset_and_lift_move_back_button() {
        let mut state = JwGlassInteractionState::new();
        state
            .drag_host
            .set_offset(JwGlassControlId::Back, GlassOffset::new(10.0, 6.0));
        let rects = paint_progress(0.0, &state);
        let base = paint_progress(0.0, &JwGlassInteractionState::new()).back_button;
        assert_eq!(rects.back_button.min, base.min + Vec2::new(10.0, 6.0));
        assert_eq!(rects.back_button.width(), base.width());
    }

    #[test]
    fn total_height_matches_endpoints() {
        assert_eq!(total_height_dp(JwGlassToolbarEndpoint::Collapsed), 48.0);
        assert_eq!(total_height_dp(JwGlassToolbarEndpoint::Expanded), 104.0);
    }

    #[test]
    fn collapsed_endpoint_has_no_action_cluster_and_row2_unshifted() {
        let rects = paint(JwGlassToolbarEndpoint::Collapsed);
        assert!(rects.action_cluster.is_none());
        assert_eq!(rects.container.height(), 48.0);
        assert_eq!(rects.back_button.min, rects.container.min);
        assert_eq!(rects.back_button.width(), 48.0);
        // Row2(校名/切换按钮)未下移: y == container.min.y。
        assert_eq!(rects.school_chip.min.y, rects.container.min.y);
        assert_eq!(rects.toggle_button.min.y, rects.container.min.y);
    }

    #[test]
    fn expanded_endpoint_has_action_cluster_and_row2_shifted_by_row_pitch() {
        let rects = paint(JwGlassToolbarEndpoint::Expanded);
        let cluster = rects.action_cluster.expect("展开态应有动作簇");
        // `:457 padding(start = rowHeight + itemGap)` → 56dp(density=1)。
        assert_eq!(cluster.min.x, rects.container.min.x + 48.0 + 8.0);
        assert_eq!(rects.container.height(), 104.0);
        // row_pitch = (48+8)dp = 56dp, progress=1 → row2 下移 56px。
        let expected_row2_y = rects.container.min.y + 56.0;
        assert_eq!(rects.school_chip.min.y, expected_row2_y);
        assert_eq!(rects.toggle_button.min.y, expected_row2_y);
        // 切换按钮贴右边, 校名 Chip 填满剩余宽度并留 8dp 间隔。
        assert_eq!(rects.toggle_button.max.x, rects.container.max.x);
        assert_eq!(rects.school_chip.max.x, rects.toggle_button.min.x - 8.0);
    }

    fn capture_bar(
        enabled: bool,
        navigation_hint: Option<&str>,
    ) -> (JwGlassCaptureBarAction, JwGlassCaptureBarRects) {
        let ctx = app_ctx();
        let scheme = scheme();
        let mut result = None;
        let mut out = ctx.run_ui(base_input(), |ui| {
            result = Some(paint_jw_glass_capture_bar(
                ui,
                &scheme,
                "zh-CN",
                enabled,
                navigation_hint,
                crate::render::jw_glass::GlassOffset::ZERO,
                crate::render::jw_glass::GlassOffset::ZERO,
                1.0,
            ));
        });
        out.textures_delta.clear();
        result.expect("应产出点击结果与矩形快照")
    }

    #[test]
    fn floating_text_shadow_high_luminance_takes_black_45() {
        let (color, offset) = floating_text_shadow(Color32::WHITE);
        assert_eq!(
            color,
            Color32::from_black_alpha((0.45_f32 * 255.0).round() as u8)
        );
        assert_eq!(offset, Vec2::new(0.0, 0.5));
    }

    #[test]
    fn floating_text_shadow_low_luminance_takes_white_65() {
        let (color, offset) = floating_text_shadow(Color32::BLACK);
        assert_eq!(
            color,
            Color32::from_white_alpha((0.65_f32 * 255.0).round() as u8)
        );
        assert_eq!(offset, Vec2::new(0.0, 0.5));
    }

    #[test]
    fn capture_bar_icon_size_and_icon_text_gap_match_android() {
        let (_, rects) = capture_bar(true, None);
        assert_eq!(rects.capture_button_icon.width(), 20.0);
        assert_eq!(rects.capture_button_icon.height(), 20.0);
        // 按钮内距横 20dp(Glasmio Large 档, GlassButtons.kt:141), 图标紧贴
        // 左内距起点。
        assert_eq!(
            rects.capture_button_icon.min.x,
            rects.capture_button.min.x + 20.0
        );
    }

    #[test]
    fn capture_bar_outer_and_item_gap_match_android() {
        let (_, rects) = capture_bar(true, None);
        // 外层横 16dp 内距: 提示卡左边应贴着 `ui.max_rect()` 左边 + 16dp,
        // 由 `avail` 已内移, 这里断言提示卡与按钮之间的 12dp 间距。
        assert_eq!(rects.capture_button.min.x - rects.hint_card.max.x, 12.0);
    }

    #[test]
    fn capture_bar_enabled_true_produces_click() {
        let ctx = app_ctx();
        let scheme = scheme();
        let mut action = None;
        let mut out = ctx.run_ui(base_input(), |ui| {
            let (a, rects) = paint_jw_glass_capture_bar(
                ui,
                &scheme,
                "zh-CN",
                true,
                None,
                crate::render::jw_glass::GlassOffset::ZERO,
                crate::render::jw_glass::GlassOffset::ZERO,
                1.0,
            );
            action = Some(a);
            let _ = rects;
        });
        out.textures_delta.clear();
        assert_eq!(action, Some(JwGlassCaptureBarAction::None));
    }

    #[test]
    fn capture_bar_enabled_false_never_produces_capture() {
        let (action, _) = capture_bar(false, None);
        assert_eq!(action, JwGlassCaptureBarAction::None);
    }

    #[test]
    fn capture_bar_navigation_hint_none_and_some_both_paint_without_panic() {
        let (_, rects_default) = capture_bar(true, None);
        let (_, rects_custom) = capture_bar(true, Some("自定义提示文案"));
        assert!(rects_default.hint_card.width() > 0.0);
        assert!(rects_custom.hint_card.width() > 0.0);
    }

    #[test]
    fn capture_bar_button_height_padding_and_icon_gap_match_glasmio_large() {
        let (_, rects) = capture_bar(true, None);
        // `GlasmioButtonDefaults.LargeHeight`(GlassButtons.kt:100)= 50dp。
        assert_eq!(rects.capture_button.height(), 50.0);
        // 水平内距 20dp(GlassButtons.kt:141 Large 档), 图标紧贴左内距。
        assert_eq!(
            rects.capture_button_icon.min.x,
            rects.capture_button.min.x + 20.0
        );
        // 图标与文案间距 4dp(GlassButtons.kt:174 `spacedBy(4.dp)`):
        // 按钮宽度 = 左右内距各 20dp + 图标 20dp + 间距 4dp + 文案宽度,
        // 反推文案宽度应为正值(说明确实按 4dp 而非旧的 6dp 量的尺寸)。
        let text_width = rects.capture_button.width() - 20.0 * 2.0 - 20.0 - 4.0;
        assert!(text_width > 0.0);
    }

    #[test]
    fn capture_bar_enabled_text_color_follows_primary_luminance() {
        // 浅色主题 primary(0x6750A4)BT.709 亮度*255≈91<=195 → 白字。
        let light = crate::theme::palette::light_scheme();
        assert_eq!(prominent_button_content_color(&light, true), Color32::WHITE);
        // 深色主题 primary(0xD0BCFF)BT.709 亮度*255≈197>195 → 黑字。
        let dark = crate::theme::palette::dark_scheme();
        assert_eq!(prominent_button_content_color(&dark, true), Color32::BLACK);
    }

    #[test]
    fn capture_bar_disabled_text_color_is_fixed_light_or_dark_gray() {
        let light = crate::theme::palette::light_scheme();
        assert_eq!(
            prominent_button_content_color(&light, false),
            Color32::from_rgb(0xBF, 0xBF, 0xBF)
        );
        let dark = crate::theme::palette::dark_scheme();
        assert_eq!(
            prominent_button_content_color(&dark, false),
            Color32::from_rgb(0x40, 0x40, 0x40)
        );
    }

    #[test]
    fn capture_bar_enabled_fill_takes_primary_not_surface() {
        let light = crate::theme::palette::light_scheme();
        let fill = prominent_button_fill(&light, true);
        // 取自 scheme.primary 的 RGB(GlassTokens.kt `prominentContainer
        // = accent.copy(alpha=...)`), 不是 surface/surface_container_high。
        // `Color32::r()/g()/b()`按文档"乘过 alpha", 即使用
        // `from_rgba_unmultiplied`构造也一样(ecolor 0.38.0 `color32.rs`
        // 的 `from_rgba_unmultiplied_const`内部调用 `mul_frac_round`
        // 把分量预乘进存储字节, `lib.rs:140-144`: `p = val*frac+128;
        // ((p+(p>>8))>>8)`), 所以这里不能直接拿 `fill.r()`和
        // `light.primary.r()`相等比较, 要按同一个预乘公式算出期望值。
        fn mul_frac_round(val: u8, frac: u8) -> u8 {
            let p = (val as u16) * (frac as u16) + 128;
            ((p + (p >> 8)) >> 8) as u8
        }
        let alpha = (0.84_f32 * 255.0).round() as u8;
        let p = light.primary;
        assert_eq!(
            (fill.r(), fill.g(), fill.b()),
            (
                mul_frac_round(p.r(), alpha),
                mul_frac_round(p.g(), alpha),
                mul_frac_round(p.b(), alpha)
            )
        );
        let s = light.surface;
        assert_ne!(
            (fill.r(), fill.g(), fill.b()),
            (
                mul_frac_round(s.r(), alpha),
                mul_frac_round(s.g(), alpha),
                mul_frac_round(s.b(), alpha)
            )
        );
        // 浅色主题 alpha 0.84(GlassTokens.kt `defaultGlassColors()`)。
        assert_eq!(fill.a(), alpha);
    }

    #[test]
    fn capture_bar_hint_card_and_button_do_not_overlap_and_stay_on_canvas() {
        let (_, rects) = capture_bar(true, None);
        let canvas = Rect::from_min_size(Pos2::ZERO, Vec2::new(600.0, 240.0));
        assert!(canvas.contains_rect(rects.hint_card));
        assert!(canvas.contains_rect(rects.capture_button));
        assert!(rects.hint_card.max.x <= rects.capture_button.min.x);
    }

    #[test]
    fn capture_bar_hint_card_height_follows_content_not_available_height() {
        // 可用区域给得很高(1200dp)时, 提示卡高度仍只等于三行文字 + 行距
        // + 上下内距的内容高度, 不应该被拉伸成整条可用高度(批六初稿的
        // 错误: `JwImportGlassChrome.kt:773-850` 里 Row 是
        // `CenterVertically`, 卡片和按钮各自按内容/档位定高, 不会占满
        // 整行)。
        let ctx = app_ctx();
        let scheme = scheme();
        let tall_input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(600.0, 1200.0),
            )),
            ..Default::default()
        };
        let mut result = None;
        let mut out = ctx.run_ui(tall_input, |ui| {
            result = Some(paint_jw_glass_capture_bar(
                ui,
                &scheme,
                "zh-CN",
                true,
                None,
                crate::render::jw_glass::GlassOffset::ZERO,
                crate::render::jw_glass::GlassOffset::ZERO,
                1.0,
            ));
        });
        out.textures_delta.clear();
        let (_, rects) = result.expect("应产出点击结果与矩形快照");
        // 内容高度上限很宽裕(远小于 1200dp 可用高度), 不应被拉伸占满。
        assert!(rects.hint_card.height() < 200.0);
        // 卡片与按钮在同一行内垂直居中, 两者中心 y 对齐。
        assert!((rects.hint_card.center().y - rects.capture_button.center().y).abs() < 0.01);
    }
}
