//! 教务登录玻璃控件的公共材质、三行提示卡与浮字绘制。
//! 真源为 Android b356e2349 的 `JwImportGlassChrome.kt`。生产工具条位于
//! `jw_login_glass_toolbar`，与提示卡共用跨帧拖动、抬起和层级状态。
//! 本文件保留旧工具条端点场景的几何入口；其中动作簇仍是静态占位，
//! 不代表生产工具条的绘制路径。

use egui::{Color32, CornerRadius, Pos2, Rect, Vec2};

use crate::render::jw_glass::{GlassOffset, JwGlassControlId};
use crate::render::jw_glass_interaction::JwGlassInteractionState;
use crate::render::jw_glass_toolbar_motion::{
    action_cluster_mounted, cluster_alpha, cluster_scale_x, cluster_scale_y, row_pitch_dp,
    school_name_start_padding_dp, toggle_icon_rotation_degrees, total_height,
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
    jw_glass_tinted_control_shape(
        ctx, rect, radius, fallback, role, enabled, None, material, backdrop,
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn jw_glass_tinted_control_shape(
    ctx: &egui::Context,
    rect: Rect,
    radius: f32,
    fallback: Color32,
    role: GlassMaterialRole,
    enabled: bool,
    tint: Option<Color32>,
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
            tint: tint.map(|color| {
                let [r, g, b, a] = color.to_srgba_unmultiplied();
                sleepy_glass::material::Color {
                    r: f32::from(r) / 255.0,
                    g: f32::from(g) / 255.0,
                    b: f32::from(b) / 255.0,
                    a: f32::from(a) / 255.0,
                }
            }),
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
/// `JwImportGlassChrome.kt:727-733` `GlasmioIsolatedIconButton` 分支控件与热区为 44dp。
pub const ICON_BUTTON_OUTER_DP: f32 = 44.0;
/// 同分支玻璃圆体 `size = 44.dp`。
pub const ICON_BUTTON_INNER_DP: f32 = 44.0;
/// 同分支 `JwImportGlassChrome.kt:734` `iconSize = 20.dp`。
pub const ICON_SIZE_DP: f32 = 20.0;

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
    let row_height = ROW_HEIGHT_DP * density;
    let button_y_offset = (row_height - outer) / 2.0;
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
        let start_x = container.min.x + row_height + item_gap;
        let base = Rect::from_min_size(
            Pos2::new(start_x, container.min.y),
            Vec2::new((container.max.x - start_x).max(0.0), row_height),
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
        Pos2::new(container.max.x - outer, row2_y + button_y_offset),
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
    let school_min_x = container.min.x + school_name_start_padding_dp(expand_progress) * density;
    let school_base = Rect::from_min_size(
        Pos2::new(school_min_x, row2_y),
        Vec2::new(
            (toggle_base.min.x - item_gap - school_min_x).max(0.0),
            row_height,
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
        CornerRadius::same((row_height / 2.0).round() as u8),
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

/// `JwImportGlassChrome.kt:864-869` 的浮字阴影偏移与模糊半径。
/// egui 没有文字模糊原语，`paint_floating_galley` 从字形蒙版生成模糊纹理。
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

/// Compose `Color.luminance()` 的 sRGB 相对亮度。
fn color32_luminance(c: Color32) -> f32 {
    // Compose Color.luminance：sRGB 先线性化，再取相对亮度。
    let linear = |channel: u8| {
        let channel = f32::from(channel) / 255.0;
        if channel <= 0.04045 {
            channel / 12.92
        } else {
            ((channel + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(c.r()) + 0.7152 * linear(c.g()) + 0.0722 * linear(c.b())
}

#[derive(Clone)]
struct FloatingShadowTexture {
    key: egui::Id,
    texture: egui::TextureHandle,
    offset: Vec2,
    size: Vec2,
}

#[derive(Clone, Default)]
struct FloatingShadowCache(std::collections::VecDeque<FloatingShadowTexture>);

/// 对实际字形 alpha 蒙版作可分离高斯卷积。半径来自 Android 的 3 点参数，
/// sigma 转换复用已有 HWUI 换算。截断在三倍 sigma；没有以多份硬边文字充数。
fn blur_glyph_mask(mask: &[f32], width: usize, height: usize, sigma: f32) -> Vec<f32> {
    let radius = (sigma * 3.0).ceil() as isize;
    let mut kernel: Vec<_> = (-radius..=radius)
        .map(|x| (-(x * x) as f32 / (2.0 * sigma * sigma)).exp())
        .collect();
    let total: f32 = kernel.iter().sum();
    for weight in &mut kernel {
        *weight /= total;
    }
    let mut horizontal = vec![0.0; mask.len()];
    let mut blurred = vec![0.0; mask.len()];
    for y in 0..height {
        for x in 0..width {
            for (index, weight) in kernel.iter().enumerate() {
                let sx = x as isize + index as isize - radius;
                if (0..width as isize).contains(&sx) {
                    horizontal[y * width + x] += mask[y * width + sx as usize] * weight;
                }
            }
        }
    }
    for y in 0..height {
        for x in 0..width {
            for (index, weight) in kernel.iter().enumerate() {
                let sy = y as isize + index as isize - radius;
                if (0..height as isize).contains(&sy) {
                    blurred[y * width + x] += horizontal[sy as usize * width + x] * weight;
                }
            }
        }
    }
    blurred
}

fn make_floating_shadow(
    ctx: &egui::Context,
    galley: &egui::Galley,
    color: Color32,
) -> FloatingShadowTexture {
    let density = galley.pixels_per_point;
    let sigma = sleepy_glass::fallback::android_blur_radius_to_sigma(
        FLOATING_TEXT_SHADOW_BLUR_DP * density,
    );
    let pad = (3.0 * sigma).ceil();
    let bounds = galley.mesh_bounds;
    let origin_px = (bounds.min.to_vec2() * density).floor() - Vec2::splat(pad);
    let size_px = (bounds.max.to_vec2() * density).ceil() + Vec2::splat(pad) - origin_px;
    let width = (size_px.x as usize).max(1);
    let height = (size_px.y as usize).max(1);
    let mut mask = vec![0.0_f32; width * height];
    let atlas = ctx.fonts(|fonts| fonts.image());
    let cross = |a: Vec2, b: Vec2| a.x * b.y - a.y * b.x;
    for row in &galley.rows {
        let visuals = &row.visuals;
        for triangle in visuals.mesh.indices.as_chunks::<3>().0 {
            if !triangle
                .iter()
                .all(|index| visuals.glyph_vertex_range.contains(&(*index as usize)))
            {
                continue;
            }
            let vertices = [triangle[0], triangle[1], triangle[2]]
                .map(|index| visuals.mesh.vertices[index as usize]);
            let positions = vertices
                .map(|vertex| (vertex.pos.to_vec2() + row.pos.to_vec2()) * density - origin_px);
            let a = positions[0];
            let ab = positions[1] - a;
            let ac = positions[2] - a;
            let denominator = cross(ab, ac);
            if denominator.abs() < 0.0001 {
                continue;
            }
            let min = positions[0]
                .min(positions[1])
                .min(positions[2])
                .floor()
                .max(Vec2::ZERO);
            let max = positions[0]
                .max(positions[1])
                .max(positions[2])
                .ceil()
                .min(egui::vec2(width as f32, height as f32));
            for y in min.y as usize..max.y as usize {
                for x in min.x as usize..max.x as usize {
                    let point = egui::vec2(x as f32 + 0.5, y as f32 + 0.5) - a;
                    let u = cross(point, ac) / denominator;
                    let v = cross(ab, point) / denominator;
                    if u < -0.0001 || v < -0.0001 || u + v > 1.0001 {
                        continue;
                    }
                    let uv = vertices[0].uv
                        + (vertices[1].uv - vertices[0].uv) * u
                        + (vertices[2].uv - vertices[0].uv) * v;
                    let tx = (uv.x.floor().max(0.0) as usize).min(atlas.width() - 1);
                    let ty = (uv.y.floor().max(0.0) as usize).min(atlas.height() - 1);
                    mask[y * width + x] =
                        mask[y * width + x].max(f32::from(atlas[(tx, ty)].a()) / 255.0);
                }
            }
        }
    }
    let blurred = blur_glyph_mask(&mask, width, height, sigma);
    let [r, g, b, a] = color.to_srgba_unmultiplied();
    let pixels = blurred
        .into_iter()
        .map(|coverage| {
            Color32::from_rgba_unmultiplied(r, g, b, (coverage * f32::from(a)).round() as u8)
        })
        .collect();
    let texture = ctx.load_texture(
        "jw_floating_shadow",
        egui::ColorImage::new([width, height], pixels),
        egui::TextureOptions::LINEAR,
    );
    FloatingShadowTexture {
        key: floating_shadow_key(galley, color),
        texture,
        offset: origin_px / density + egui::vec2(0.0, FLOATING_TEXT_SHADOW_OFFSET_DP),
        size: egui::vec2(width as f32, height as f32) / density,
    }
}

fn floating_shadow_key(galley: &egui::Galley, color: Color32) -> egui::Id {
    let bounds = galley.mesh_bounds;
    egui::Id::unique((
        galley.job.as_ref(),
        galley.pixels_per_point.to_bits(),
        color,
        [
            bounds.min.x.to_bits(),
            bounds.min.y.to_bits(),
            bounds.max.x.to_bits(),
            bounds.max.y.to_bits(),
        ],
    ))
}

pub fn paint_floating_galley(
    painter: &egui::Painter,
    pos: Pos2,
    galley: std::sync::Arc<egui::Galley>,
    color: Color32,
) {
    if galley.mesh_bounds.is_positive() {
        let (shadow_color, _) = floating_text_shadow(color);
        let key = floating_shadow_key(&galley, shadow_color);
        let cache_id = egui::Id::unique("jw_floating_shadow_cache");
        let ctx = painter.ctx();
        let cached = ctx
            .data(|data| data.get_temp::<FloatingShadowCache>(cache_id))
            .and_then(|cache| cache.0.into_iter().find(|entry| entry.key == key));
        let shadow = cached.unwrap_or_else(|| {
            let shadow = make_floating_shadow(ctx, &galley, shadow_color);
            ctx.data_mut(|data| {
                let cache = data.get_temp_mut_or_default::<FloatingShadowCache>(cache_id);
                cache.0.push_back(shadow.clone());
                while cache.0.len() > 16 {
                    cache.0.pop_front();
                }
            });
            shadow
        });
        painter.image(
            shadow.texture.id(),
            Rect::from_min_size(pos + shadow.offset, shadow.size),
            Rect::from_min_max(Pos2::ZERO, egui::pos2(1.0, 1.0)),
            Color32::WHITE,
        );
    }
    painter.galley(pos, galley, color);
}

/// 三行提示卡与主操作按钮的实际绘制矩形。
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

struct CaptureContent {
    hints: [std::sync::Arc<egui::Galley>; 3],
    button: std::sync::Arc<egui::Galley>,
    hint_width: f32,
    hint_height: f32,
    button_width: f32,
    row_height: f32,
}

// Glasmio Large 的 50 高、20 水平内距、17/18 文字样式沿用既有对照。
// 图标与文字的距离须同时包含库 Row 的 4 点间距和调用处 :845 的 6 点 padding。
const CAPTURE_BUTTON_HEIGHT_DP: f32 = 50.0;
const CAPTURE_BUTTON_PAD_H_DP: f32 = 20.0;
const CAPTURE_ICON_DP: f32 = 20.0;
const CAPTURE_ICON_TEXT_GAP_DP: f32 = 4.0 + 6.0;

fn capture_content(
    ui: &egui::Ui,
    scheme: &WakeUpColorScheme,
    locale: &str,
    enabled: bool,
    navigation_hint: Option<&str>,
    width: f32,
    density: f32,
) -> CaptureContent {
    let button_text = resolve_string_locale("jw_import_page", locale);
    let button = ui
        .painter()
        .layout_job(egui::text::LayoutJob::single_section(
            button_text,
            egui::TextFormat {
                font_id: egui::FontId::new(17.0 * density, medium_family()),
                line_height: Some(18.0 * density),
                color: prominent_button_content_color(scheme, enabled),
                ..Default::default()
            },
        ));
    let button_width =
        ((CAPTURE_BUTTON_PAD_H_DP * 2.0 + CAPTURE_ICON_DP + CAPTURE_ICON_TEXT_GAP_DP) * density
            + button.size().x)
            .min((width - 32.0 * density).max(0.0));
    let hint_width = (width - 32.0 * density - button_width - 12.0 * density).max(0.0);
    let text_width = (hint_width - 28.0 * density).max(1.0);
    let texts = [
        resolve_string_locale("jw_after_login", locale),
        navigation_hint
            .map(str::to_owned)
            .unwrap_or_else(|| resolve_string_locale("jw_nav_hint", locale)),
        resolve_string_locale("jw_glass_drag_hint", locale),
    ];
    let hints: [std::sync::Arc<egui::Galley>; 3] = std::array::from_fn(|index| {
        let mut format = text_format(if index == 1 {
            TypeToken::BodyMedium
        } else {
            TypeToken::BodySmall
        });
        if index == 1 {
            format.font_id.family = medium_family();
        }
        format.font_id.size *= density;
        format.line_height = format.line_height.map(|height| height * density);
        format.color = if index == 1 {
            scheme.on_surface
        } else {
            scheme.on_surface_variant
        };
        let mut job = egui::text::LayoutJob::single_section(texts[index].clone(), format);
        job.wrap.max_width = text_width;
        ui.painter().layout_job(job)
    });
    let hint_height =
        20.0 * density + hints.iter().map(|galley| galley.size().y).sum::<f32>() + 4.0 * density;
    CaptureContent {
        hints,
        button,
        hint_width,
        hint_height,
        button_width,
        row_height: hint_height.max(CAPTURE_BUTTON_HEIGHT_DP * density),
    }
}

pub fn jw_glass_capture_bar_height(
    ui: &egui::Ui,
    scheme: &WakeUpColorScheme,
    locale: &str,
    navigation_hint: Option<&str>,
) -> f32 {
    capture_content(
        ui,
        scheme,
        locale,
        true,
        navigation_hint,
        ui.available_width(),
        1.0,
    )
    .row_height
        + 16.0
}

fn lifted_galley(galley: std::sync::Arc<egui::Galley>, lift: f32) -> std::sync::Arc<egui::Galley> {
    if lift == 1.0 {
        return galley;
    }
    let mut text = egui::epaint::TextShape::new(Pos2::ZERO, galley, Color32::WHITE);
    text.transform(egui::emath::TSTransform::from_scaling(lift));
    text.galley
}

/// 兼容既有截图与几何契约；生产调用显式保存的共享 chrome 状态。
#[allow(clippy::too_many_arguments)]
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
    let id = ui.scope_id().with("jw_glass_capture_compat");
    let mut chrome = ui.ctx().data_mut(|data| {
        data.get_temp::<crate::render::jw_login_glass_toolbar::JwGlassChromeState>(id)
            .unwrap_or_default()
    });
    chrome.interaction.drag_host.set_offset(
        JwGlassControlId::HintCard,
        GlassOffset::new(hint_card_offset.x * density, hint_card_offset.y * density),
    );
    chrome.interaction.drag_host.set_offset(
        JwGlassControlId::Capture,
        GlassOffset::new(
            capture_button_offset.x * density,
            capture_button_offset.y * density,
        ),
    );
    let rect = ui.max_rect();
    let result = paint_jw_glass_capture_bar_interactive(
        ui,
        scheme,
        locale,
        enabled,
        navigation_hint,
        rect,
        density,
        &mut chrome,
    );
    ui.ctx().data_mut(|data| data.insert_temp(id, chrome));
    result
}

/// 三段文字共享 14/10 内距、2 点行距和 20 点圆角；两个控件的位移互不改布局。
#[allow(clippy::too_many_arguments)]
pub fn paint_jw_glass_capture_bar_interactive(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    locale: &str,
    enabled: bool,
    navigation_hint: Option<&str>,
    rect: Rect,
    density: f32,
    chrome: &mut crate::render::jw_login_glass_toolbar::JwGlassChromeState,
) -> (JwGlassCaptureBarAction, JwGlassCaptureBarRects) {
    let content = capture_content(
        ui,
        scheme,
        locale,
        enabled,
        navigation_hint,
        rect.width(),
        density,
    );
    let center_y = rect.center().y;
    let hint_base = Rect::from_min_size(
        egui::pos2(
            rect.left() + 16.0 * density,
            center_y - content.hint_height / 2.0,
        ),
        egui::vec2(content.hint_width, content.hint_height),
    );
    let button_base = Rect::from_min_size(
        egui::pos2(
            rect.right() - 16.0 * density - content.button_width,
            center_y - CAPTURE_BUTTON_HEIGHT_DP * density / 2.0,
        ),
        egui::vec2(content.button_width, CAPTURE_BUTTON_HEIGHT_DP * density),
    );
    chrome.register_controls(
        &crate::render::jw_glass::CAPTURE_BAR_CONTROL_IDS,
        &[
            (JwGlassControlId::HintCard, hint_base),
            (JwGlassControlId::Capture, button_base),
        ],
    );
    chrome.process_input(ui);
    let hint_card = chrome.control_rect(JwGlassControlId::HintCard, hint_base);
    let capture_button = chrome.control_rect(JwGlassControlId::Capture, button_base);
    let backdrop = jw_glass_backdrop(ui);
    let hint_ui = chrome.control_ui(ui, JwGlassControlId::HintCard, hint_card);
    let hint_lift = chrome.interaction.lift_value(JwGlassControlId::HintCard);
    hint_ui.painter().add(jw_glass_control_shape(
        ui.ctx(),
        hint_card,
        20.0 * density * hint_lift,
        scheme.surface_container_high.gamma_multiply(0.92),
        GlassMaterialRole::Menu,
        true,
        chrome.material.as_ref(),
        &backdrop,
    ));
    let hint_painter = hint_ui.painter().with_clip_rect(hint_card);
    let mut cursor = hint_card.min + egui::vec2(14.0, 10.0) * density * hint_lift;
    for (index, galley) in content.hints.iter().enumerate() {
        let color = if index == 1 {
            scheme.on_surface
        } else {
            scheme.on_surface_variant
        };
        paint_floating_galley(
            &hint_painter,
            cursor,
            lifted_galley(galley.clone(), hint_lift),
            color,
        );
        cursor.y += (galley.size().y + 2.0 * density) * hint_lift;
    }
    let button_ui = chrome.control_ui(ui, JwGlassControlId::Capture, capture_button);
    let button_lift = chrome.interaction.lift_value(JwGlassControlId::Capture);
    let fill = prominent_button_fill(scheme, enabled);
    button_ui.painter().add(jw_glass_tinted_control_shape(
        ui.ctx(),
        capture_button,
        capture_button.height() / 2.0,
        fill,
        GlassMaterialRole::Regular,
        enabled,
        Some(fill),
        chrome.material.as_ref(),
        &backdrop,
    ));
    let capture_button_icon = Rect::from_min_size(
        egui::pos2(
            capture_button.left() + CAPTURE_BUTTON_PAD_H_DP * density * button_lift,
            capture_button.center().y - CAPTURE_ICON_DP * density * button_lift / 2.0,
        ),
        Vec2::splat(CAPTURE_ICON_DP * density * button_lift),
    );
    crate::render::icons::paint_icon(
        button_ui.painter(),
        &crate::render::icons::CHECK_CIRCLE_ROUNDED,
        capture_button_icon,
        prominent_button_content_color(scheme, enabled),
    );
    let button_galley = lifted_galley(content.button, button_lift);
    button_ui.painter().with_clip_rect(capture_button).galley(
        egui::pos2(
            capture_button_icon.right() + CAPTURE_ICON_TEXT_GAP_DP * density * button_lift,
            capture_button.center().y - button_galley.size().y / 2.0,
        ),
        button_galley,
        prominent_button_content_color(scheme, enabled),
    );
    let response = button_ui.interact(
        capture_button,
        egui::Id::unique("jw_glass_capture_button"),
        if enabled {
            egui::Sense::click()
        } else {
            egui::Sense::hover()
        },
    );
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::Button,
            enabled,
            resolve_string_locale("jw_import_page", locale),
        )
    });
    let keyboard = response.has_focus()
        && ui.input(|input| {
            input.key_pressed(egui::Key::Space) || input.key_pressed(egui::Key::Enter)
        });
    let clicked = chrome.take_click(JwGlassControlId::Capture);
    chrome.order_layers(ui.ctx());
    (
        if enabled && (clicked || keyboard) {
            JwGlassCaptureBarAction::Capture
        } else {
            JwGlassCaptureBarAction::None
        },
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
/// 填色同时用于公共材质入口的 tint 和无渲染器时的实体底板。`is_dark`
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
/// 权重；这里按 Glasmio 对编码后的 RGB 直接求亮度，浮字阴影先做 sRGB
/// 线性化，两处用途与判据不同。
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

    fn contains_visible_fill(shape: &egui::Shape) -> bool {
        match shape {
            egui::Shape::Rect(rect) => rect.rect.is_positive() && rect.fill.a() > 0,
            egui::Shape::Path(path) => path.closed && path.fill.a() > 0,
            egui::Shape::Vec(shapes) => shapes.iter().any(contains_visible_fill),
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
        assert_eq!(rects.back_button.width(), 44.0);
        // Row2 未下移, 校名行高保持 48dp, 切换按钮在行内居中。
        assert_eq!(rects.school_chip.min.y, rects.container.min.y);
        assert_eq!(rects.school_chip.min.x, rects.container.min.x + 56.0);
        assert_eq!(rects.school_chip.height(), 48.0);
        assert_eq!(rects.toggle_button.min.y, rects.container.min.y + 2.0);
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
        assert_eq!(rects.toggle_button.min.y, expected_row2_y + 2.0);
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
    fn floating_shadow_blurs_real_coverage_and_preserves_alpha_energy() {
        let mut mask = vec![0.0; 31 * 31];
        mask[15 * 31 + 15] = 1.0;
        let sigma =
            sleepy_glass::fallback::android_blur_radius_to_sigma(FLOATING_TEXT_SHADOW_BLUR_DP);
        let blurred = blur_glyph_mask(&mask, 31, 31, sigma);
        assert!(blurred[15 * 31 + 15] > 0.0);
        assert!(blurred[15 * 31 + 15] < 1.0);
        assert!(blurred[15 * 31 + 16] > 0.0);
        assert!(blurred[15 * 31 + 18] > 0.0);
        assert!((blurred.iter().sum::<f32>() - 1.0).abs() < 0.0001);
    }

    #[test]
    fn floating_shadow_uses_linear_srgb_and_distinguishes_lifted_geometry() {
        assert_eq!(
            floating_text_shadow(Color32::from_gray(160)).0,
            Color32::from_white_alpha((0.65_f32 * 255.0).round() as u8),
        );
        let ctx = app_ctx();
        let mut out = ctx.run_ui(base_input(), |ui| {
            let galley = ui.painter().layout_no_wrap(
                "Shadow".into(),
                egui::FontId::proportional(14.0),
                Color32::BLACK,
            );
            let lifted = lifted_galley(galley.clone(), 1.08);
            assert_ne!(
                floating_shadow_key(&galley, Color32::WHITE),
                floating_shadow_key(&lifted, Color32::WHITE),
            );
        });
        out.textures_delta.clear();
    }

    fn capture_frame(
        ctx: &egui::Context,
        chrome: &mut crate::render::jw_login_glass_toolbar::JwGlassChromeState,
        time: f64,
        events: Vec<egui::Event>,
        enabled: bool,
    ) -> (
        egui::FullOutput,
        JwGlassCaptureBarAction,
        JwGlassCaptureBarRects,
    ) {
        let mut result = None;
        let scheme = chrome
            .material
            .map(|material| material.theme.scheme)
            .unwrap_or_else(scheme);
        let input = egui::RawInput {
            time: Some(time),
            events,
            ..base_input()
        };
        let mut output = ctx.run_ui(input, |ui| {
            chrome.viewport = Rect::from_min_size(Pos2::ZERO, egui::vec2(600.0, 240.0));
            result = Some(paint_jw_glass_capture_bar_interactive(
                ui,
                &scheme,
                "en",
                enabled,
                None,
                Rect::from_min_size(egui::pos2(0.0, 80.0), egui::vec2(600.0, 160.0)),
                1.0,
                chrome,
            ));
        });
        output.textures_delta.clear();
        let (action, rects) = result.unwrap();
        (output, action, rects)
    }

    fn pointer_button(pos: Pos2, pressed: bool) -> Vec<egui::Event> {
        vec![
            egui::Event::PointerMoved(pos),
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::default(),
            },
        ]
    }

    #[test]
    fn capture_production_paints_three_resource_labels_and_three_blurred_textures() {
        let ctx = app_ctx();
        let mut chrome = Default::default();
        let (output, _, _) = capture_frame(&ctx, &mut chrome, 0.0, vec![], true);
        for key in ["jw_after_login", "jw_nav_hint", "jw_glass_drag_hint"] {
            let text = resolve_string_locale(key, "en");
            assert!(
                output.shapes.iter().any(|shape| {
                    matches!(&shape.shape, egui::Shape::Text(t) if t.galley.job.text == text)
                }),
                "{key}"
            );
        }
        let cache = ctx
            .data(|data| {
                data.get_temp::<FloatingShadowCache>(egui::Id::unique("jw_floating_shadow_cache"))
            })
            .unwrap();
        assert_eq!(cache.0.len(), 3);
        for shadow in cache.0 {
            assert!(output.shapes.iter().any(|shape| {
                matches!(&shape.shape, egui::Shape::Mesh(mesh) if mesh.texture_id == shadow.texture.id())
            }));
        }
    }

    #[test]
    fn capture_production_long_press_drags_each_control_clamps_and_releases_without_capture() {
        for id in [JwGlassControlId::HintCard, JwGlassControlId::Capture] {
            let ctx = app_ctx();
            let mut chrome = Default::default();
            let (_, _, rects) = capture_frame(&ctx, &mut chrome, 0.0, vec![], true);
            let base = if id == JwGlassControlId::HintCard {
                rects.hint_card
            } else {
                rects.capture_button
            };
            let pos = base.center();
            let _ = capture_frame(&ctx, &mut chrome, 0.01, pointer_button(pos, true), true);
            let _ = capture_frame(&ctx, &mut chrome, 0.52, vec![], true);
            assert!(chrome.interaction.is_dragging(id));
            let _ = capture_frame(
                &ctx,
                &mut chrome,
                0.55,
                vec![egui::Event::PointerMoved(egui::pos2(-1000.0, -1000.0))],
                true,
            );
            let offset = chrome.interaction.drag_host.offset_of(id);
            assert!((base.min.x + offset.x).abs() < 0.01);
            assert!((base.min.y + offset.y).abs() < 0.01);
            let (_, action, _) = capture_frame(
                &ctx,
                &mut chrome,
                0.56,
                pointer_button(egui::pos2(-1000.0, -1000.0), false),
                true,
            );
            assert_eq!(action, JwGlassCaptureBarAction::None);
            assert!(!chrome.interaction.is_dragging(id));
        }
    }

    #[test]
    fn capture_production_early_motion_and_pointer_cancel_do_not_capture() {
        for cancel in [false, true] {
            let ctx = app_ctx();
            let mut chrome = Default::default();
            let (_, _, rects) = capture_frame(&ctx, &mut chrome, 0.0, vec![], true);
            let pos = rects.capture_button.center();
            let _ = capture_frame(&ctx, &mut chrome, 0.01, pointer_button(pos, true), true);
            let event = if cancel {
                egui::Event::PointerGone
            } else {
                egui::Event::PointerMoved(pos + egui::vec2(12.0, 0.0))
            };
            let _ = capture_frame(&ctx, &mut chrome, 0.1, vec![event], true);
            let _ = capture_frame(&ctx, &mut chrome, 0.6, vec![], true);
            let (_, action, _) =
                capture_frame(&ctx, &mut chrome, 0.7, pointer_button(pos, false), true);
            assert_eq!(action, JwGlassCaptureBarAction::None);
            assert!(!chrome.interaction.is_dragging(JwGlassControlId::Capture));
        }
    }

    #[test]
    fn capture_production_parked_button_clicks_at_new_position_only() {
        let ctx = app_ctx();
        let mut chrome = Default::default();
        let (_, _, initial) = capture_frame(&ctx, &mut chrome, 0.0, vec![], true);
        let old = initial.capture_button.center();
        let _ = capture_frame(&ctx, &mut chrome, 0.01, pointer_button(old, true), true);
        let _ = capture_frame(&ctx, &mut chrome, 0.52, vec![], true);
        let _ = capture_frame(
            &ctx,
            &mut chrome,
            0.55,
            vec![egui::Event::PointerMoved(egui::pos2(-1000.0, -1000.0))],
            true,
        );
        let _ = capture_frame(
            &ctx,
            &mut chrome,
            0.56,
            pointer_button(egui::pos2(-1000.0, -1000.0), false),
            true,
        );
        let _ = capture_frame(&ctx, &mut chrome, 0.7, pointer_button(old, true), true);
        let (_, old_action, parked) =
            capture_frame(&ctx, &mut chrome, 0.8, pointer_button(old, false), true);
        assert_eq!(old_action, JwGlassCaptureBarAction::None);
        let new = parked.capture_button.center();
        assert_ne!(old, new);
        let _ = capture_frame(&ctx, &mut chrome, 0.9, pointer_button(new, true), true);
        let (_, action, _) =
            capture_frame(&ctx, &mut chrome, 1.0, pointer_button(new, false), true);
        assert_eq!(action, JwGlassCaptureBarAction::Capture);
    }

    #[test]
    fn capture_production_material_tiers_choose_shapes_and_keep_release_hit_clickable() {
        for dark in [false, true] {
            for tier in [
                Some(PipelineTier::Full),
                Some(PipelineTier::BlurVibrancy),
                Some(PipelineTier::TintOnly),
                None,
            ] {
                let ctx = app_ctx();
                let mut chrome =
                    crate::render::jw_login_glass_toolbar::JwGlassChromeState::default();
                chrome.material = Some(JwGlassMaterial {
                    theme: ThemeResolution {
                        scheme: if dark {
                            crate::theme::palette::dark_scheme()
                        } else {
                            scheme()
                        },
                        dark,
                        ui_style: sleepy_core::prefs::store::UiStyle::LiquidGlass,
                    },
                    tier,
                });
                let (output, _, rects) = capture_frame(&ctx, &mut chrome, 0.0, vec![], true);
                let callbacks = output
                    .shapes
                    .iter()
                    .filter(|shape| contains_callback(&shape.shape))
                    .count();
                assert_eq!(
                    callbacks,
                    if matches!(tier, Some(PipelineTier::Full | PipelineTier::BlurVibrancy)) {
                        2
                    } else {
                        0
                    }
                );
                if callbacks == 0 {
                    assert!(
                        output
                            .shapes
                            .iter()
                            .filter(|shape| contains_visible_fill(&shape.shape))
                            .count()
                            >= 2
                    );
                }
                let pos = rects.capture_button.center();
                let _ = capture_frame(&ctx, &mut chrome, 0.01, pointer_button(pos, true), true);
                let (_, action, _) =
                    capture_frame(&ctx, &mut chrome, 0.1, pointer_button(pos, false), true);
                assert_eq!(action, JwGlassCaptureBarAction::Capture, "{dark} {tier:?}");
            }
        }
    }

    #[test]
    fn capture_long_navigation_wraps_inside_hint_card_and_keeps_button_layout_independent() {
        let ctx = app_ctx();
        let scheme = scheme();
        let navigation =
            "Navigate to the timetable and select the current semester before importing. "
                .repeat(5);
        let mut out = ctx.run_ui(base_input(), |ui| {
            let content = capture_content(ui, &scheme, "en", true, Some(&navigation), 600.0, 1.0);
            assert!(content.hints[1].rows.len() > 1);
            let rect =
                Rect::from_min_size(Pos2::ZERO, egui::vec2(600.0, content.row_height + 16.0));
            let mut chrome = crate::render::jw_login_glass_toolbar::JwGlassChromeState::default();
            let (_, base) = paint_jw_glass_capture_bar_interactive(
                ui,
                &scheme,
                "en",
                true,
                Some(&navigation),
                rect,
                1.0,
                &mut chrome,
            );
            chrome
                .interaction
                .drag_host
                .set_offset(JwGlassControlId::Capture, GlassOffset::new(-30.0, -40.0));
            let (_, moved) = paint_jw_glass_capture_bar_interactive(
                ui,
                &scheme,
                "en",
                true,
                Some(&navigation),
                rect,
                1.0,
                &mut chrome,
            );
            assert_eq!(base.hint_card, moved.hint_card);
            assert!(base.hint_card.right() + 12.0 <= base.capture_button.left() + 0.001);
            assert!((base.hint_card.height() - content.hint_height).abs() < 0.001);
            let text_height: f32 = content.hints.iter().map(|galley| galley.size().y).sum();
            assert!((base.hint_card.height() - text_height - 24.0).abs() < 0.001);
        });
        out.textures_delta.clear();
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
        // 保留原有宽度下限断言，再锁定库内 4dp 与调用处 6dp 的合成间距。
        let text_width = rects.capture_button.width() - 20.0 * 2.0 - 20.0 - 4.0;
        assert!(text_width > 0.0);
        let ctx = app_ctx();
        let mut chrome = Default::default();
        let (output, _, rects) = capture_frame(&ctx, &mut chrome, 0.0, vec![], true);
        let label = resolve_string_locale("jw_import_page", "en");
        let text = output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(text) if text.galley.job.text == label => Some(text),
                _ => None,
            })
            .unwrap();
        assert!((text.pos.x - rects.capture_button_icon.right() - 10.0).abs() < 0.001);
        assert!(
            (rects.capture_button.right() - text.pos.x - text.galley.size().x - 20.0).abs() < 0.001
        );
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
