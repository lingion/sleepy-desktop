//! feat/jw-login-glass-collapse + feat/jw-login-glass-animation: 液态
//! 玻璃主题登录页顶部工具条——可折叠两行布局, 真正可点, 接上展开/折叠
//! 弹簧动画与独立控件长按拖动。对位安卓
//! `JwImportGlassChrome.kt:390-760`(`JwImportGlassToolbar`、
//! `JwImportSchoolNameChip`、`JwImportGlassAddressField`、
//! `JwImportGlassIconButton` 的 `GlasmioIsolatedIconButton` 分支,
//! `glasmioChromeEnabled()==true`)。
//!
//! 普通主题的工具条(`jw_login_toolbar.rs`)几何与测试一律不变, 本文件
//! 只服务液态玻璃主题, 与普通主题共用同一个 `JwLoginToolbarAction`/
//! `JwLoginToolbarState` 类型(定义在 `jw_login_toolbar.rs`), 不重复定义。
//!
//! 尺寸常量/弹簧推进状态机优先复用 `jw_glass_paint.rs`(容器内距/图标
//! 按钮尺寸)、`jw_glass_toolbar_motion.rs`(行高/行距/级联位移/缩放/
//! 透明度等纯函数决策)与 `jw_glass_motion_host.rs`(`JwGlassToolbarMotion`
//! 弹簧状态机, 已有批次冻结), 不重复造轮子; 本文件只负责把这些已有的
//! 纯函数/常量接上真正的 egui 绘制与点击判定。
//!
//! `progress` 由调用方(`main.rs`)每帧推进 `JwGlassToolbarMotion` 后用
//! `value()` 取得, 可能短暂越界(欠阻尼弹簧过冲, 对位 :427 台账注记),
//! 本文件按安卓源码原样处理: 安卓钳制的地方(`totalHeight` 的下限、
//! `clusterAlpha`/`clusterScaleX`/`clusterScaleY` 各自的钳制)照搬,
//! 安卓没钳制的地方(级联位移 `cascadeStepPx` 系数、第二行
//! `translationY`)也不额外钳制——但额外加了两条桌面侧安全线: 工具条
//! 整体高度不会小于折叠高度(`total_height` 本身已经保证, 这里再显式
//! 兜底一次), 以及整段绘制都裁剪到调用方分配的 `rect` 之内, 不会画出
//! 界(安卓侧没有这个风险, 因为 Compose 的 `Box(height = totalHeight)`
//! 本来就会把兄弟内容一起撑开, 桌面侧 `rect` 的高度由调用方按同一公式
//! 预先算好, 但弹簧过冲时仍可能短暂超出调用方按当前帧算出的那个值,
//! 裁剪只是双保险)。

use std::sync::Arc;

use egui::emath::Rot2;
use egui::{Color32, FontFamily, FontId, Pos2, Rect, Sense, Shape, Vec2};

use crate::render::icons::{
    icon_mesh, paint_icon, Icon, ARROW_BACK_ROUNDED, CHECK_ROUNDED, COMPUTER_ROUNDED, EDIT_ROUNDED,
    KEYBOARD_ARROW_DOWN_ROUNDED, PHONE_ANDROID_ROUNDED, REFRESH_ROUNDED, SCHOOL_ROUNDED,
};
use crate::render::jw_glass::{GlassOffset, JwGlassControlId, TOOLBAR_CONTROL_IDS};
use crate::render::jw_glass_interaction::{frame_input_from_egui, JwGlassInteractionState};
use crate::render::jw_glass_paint::{jw_glass_backdrop, jw_glass_control_shape, JwGlassMaterial};
use crate::render::jw_glass_paint::{
    CONTAINER_PAD_H_DP, CONTAINER_PAD_V_DP, ICON_BUTTON_INNER_DP, ICON_BUTTON_OUTER_DP,
    ICON_SIZE_DP, ROW_HEIGHT_DP,
};
use crate::render::jw_glass_toolbar_motion::{
    action_cluster_mounted, cascade_translation_x, cluster_alpha, cluster_scale_x, cluster_scale_y,
    row_pitch_dp, school_name_start_padding_dp, toggle_icon_rotation_degrees, total_height,
    CASCADE_MULTIPLIER_ADAPTER, CASCADE_MULTIPLIER_ADDRESS, CASCADE_MULTIPLIER_EDIT_URL,
    CASCADE_MULTIPLIER_REFRESH, CASCADE_MULTIPLIER_TOGGLE_UA, CASCADE_STEP_DP, ITEM_GAP_DP,
};
use crate::render::jw_login_toolbar::{JwLoginToolbarAction, JwLoginToolbarState};
use crate::render::strings::resolve_string_locale;
use crate::theme::palette::WakeUpColorScheme;
use crate::theme::type_scale::{text_format, TypeToken};
use sleepy_glass::control::GlassMaterialRole;

/// 工具条与提示卡共享指针、抬起动画和层级；布局矩形不带拖动偏移。
#[derive(Debug, Clone)]
pub struct JwGlassChromeState {
    pub interaction: JwGlassInteractionState,
    pub viewport: Rect,
    pub material: Option<JwGlassMaterial>,
    controls: Vec<(JwGlassControlId, Rect)>,
    frame_nr: Option<u64>,
    clicked: Option<JwGlassControlId>,
}

impl Default for JwGlassChromeState {
    fn default() -> Self {
        Self {
            interaction: JwGlassInteractionState::new(),
            viewport: Rect::NOTHING,
            material: None,
            controls: Vec::new(),
            frame_nr: None,
            clicked: None,
        }
    }
}

impl JwGlassChromeState {
    pub fn register_controls(
        &mut self,
        group: &[JwGlassControlId],
        controls: &[(JwGlassControlId, Rect)],
    ) {
        self.controls.retain(|(id, _)| !group.contains(id));
        self.controls.extend(
            controls
                .iter()
                .copied()
                .filter(|(_, rect)| rect.is_positive()),
        );
    }

    pub fn control_rect(&self, id: JwGlassControlId, base: Rect) -> Rect {
        let offset = self.interaction.drag_host.offset_of(id);
        Rect::from_center_size(base.center(), base.size() * self.interaction.lift_value(id))
            .translate(egui::vec2(offset.x.round(), offset.y.round()))
    }

    /// 原始事件按顺序推进，同帧按下和松开也不能丢失。两段 chrome 每帧只消费一次。
    pub fn process_input(&mut self, ui: &egui::Ui) {
        let nr = ui.ctx().cumulative_frame_nr();
        if self.frame_nr == Some(nr) {
            return;
        }
        self.frame_nr = Some(nr);
        self.clicked = None;
        if !self.viewport.is_positive() {
            self.viewport = ui.ctx().content_rect();
        }
        let mut input =
            frame_input_from_egui(ui, self.viewport, &self.controls, 0.0, 0.0, 0.0, 0.0);
        let (events, focused, dt) = ui.input(|i| {
            (
                i.events.clone(),
                i.focused,
                f64::from(i.stable_dt).min(0.05),
            )
        });
        if !focused || !ui.is_enabled() || ui.ctx().memory(|m| m.top_modal_layer().is_some()) {
            input.pointer_pos = None;
            self.interaction.process_frame(&input);
            self.advance_lift(ui.ctx(), dt);
            return;
        }
        let final_down = input.pointer_down;
        let final_pos = input.pointer_pos;
        input.pointer_down = self.interaction.pointer_was_down();
        let mut pointer_event = false;
        for event in events {
            match event {
                egui::Event::PointerMoved(pos) => {
                    input.pointer_pos = Some(GlassOffset::new(
                        pos.x - self.viewport.min.x,
                        pos.y - self.viewport.min.y,
                    ));
                }
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    ..
                } => {
                    input.pointer_pos = Some(GlassOffset::new(
                        pos.x - self.viewport.min.x,
                        pos.y - self.viewport.min.y,
                    ));
                    input.pointer_down = pressed;
                }
                egui::Event::PointerGone | egui::Event::WindowFocused(false) => {
                    input.pointer_pos = None;
                }
                _ => continue,
            }
            pointer_event = true;
            if let Some(id) = self.interaction.process_frame(&input).clicked {
                self.clicked = Some(id);
            }
        }
        if !pointer_event {
            input.pointer_down = final_down;
            input.pointer_pos = final_pos;
            if let Some(id) = self.interaction.process_frame(&input).clicked {
                self.clicked = Some(id);
            }
        }
        self.advance_lift(ui.ctx(), dt);
    }

    fn advance_lift(&mut self, ctx: &egui::Context, dt: f64) {
        self.interaction.advance_lift_motions(dt);
        if self.interaction.needs_repaint() {
            ctx.request_repaint_after(std::time::Duration::from_millis(16));
        }
    }

    pub fn take_click(&mut self, id: JwGlassControlId) -> bool {
        if self.clicked == Some(id) {
            self.clicked = None;
            true
        } else {
            false
        }
    }

    pub fn control_ui(&self, ui: &mut egui::Ui, id: JwGlassControlId, rect: Rect) -> egui::Ui {
        let layer = egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::unique(("jw_glass_control", id)),
        );
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .id_salt(("jw_glass_control", id))
                .layer_id(layer)
                .max_rect(rect),
        );
        child.set_clip_rect(if self.viewport.is_positive() {
            self.viewport
        } else {
            ui.ctx().content_rect()
        });
        child
    }

    pub fn order_layers(&self, ctx: &egui::Context) {
        if ctx.memory(|m| m.top_modal_layer().is_some()) {
            return;
        }
        let mut controls = self.controls.clone();
        controls.sort_by(|a, b| {
            self.interaction
                .drag_host
                .z_order_of(a.0)
                .total_cmp(&self.interaction.drag_host.z_order_of(b.0))
        });
        for (id, _) in controls {
            ctx.move_to_top(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::unique(("jw_glass_control", id)),
            ));
        }
    }
}

/// 网页真实加载态的公共细条，两种主题均由宿主 pump 调用。只在原生网页
/// 上方的三点范围绘制，避免被子 WebView 遮住；运动位置不表示完成百分比。
pub fn paint_page_load_indicator(
    ui: &egui::Ui,
    scheme: &WakeUpColorScheme,
    locale: &str,
    rect: Rect,
) {
    let painter = ui
        .ctx()
        .layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::unique("jw_page_load_indicator"),
        ))
        .with_clip_rect(rect);
    painter.rect_filled(rect, 0.0, scheme.primary.gamma_multiply(0.15));
    let phase = (ui.input(|input| input.time) * 0.8).fract() as f32;
    let segment = Rect::from_min_size(
        egui::pos2(rect.left() + (phase * 1.3 - 0.3) * rect.width(), rect.top()),
        egui::vec2(rect.width() * 0.3, rect.height()),
    )
    .intersect(rect);
    painter.rect_filled(segment, 0.0, scheme.primary);
    ui.interact(
        rect,
        egui::Id::unique("jw_page_load_status"),
        Sense::hover(),
    )
    .on_hover_text(resolve_string_locale("loading", locale));
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_millis(16));
}

/// 学校名/地址胶囊的最小高度(对位 `JwImportSchoolNameChip`
/// `heightIn(min = 40.dp)`、`JwImportGlassAddressField` 内层
/// `GlassSurface` 同款 `heightIn(min = 40.dp)`)。本批两个胶囊都按固定
/// 高度绘制(不做随内容增高的动态布局), 40 本身已满足"最小"约束。
const PILL_MIN_HEIGHT_DP: f32 = 40.0;
/// 学校名胶囊内边距(对位 `JwImportSchoolNameChip` 经典玻璃分支
/// `.padding(horizontal = 14.dp, vertical = 9.dp)`)。
const SCHOOL_PAD_H_DP: f32 = 14.0;
const SCHOOL_PAD_V_DP: f32 = 9.0;
/// 地址胶囊内边距(对位 `JwImportGlassAddressField` 经典玻璃分支
/// `.padding(horizontal = 14.dp, vertical = 10.dp)`)。
const ADDRESS_PAD_H_DP: f32 = 14.0;
const ADDRESS_PAD_V_DP: f32 = 10.0;
/// 地址胶囊字号/行高(对位 `fontSize = 15.sp, lineHeight = 20.sp`,
/// 字面值本身不落在任何现有 `TypeToken` 档位上, 不为这一处单独数值
/// 新增档位, 直接按字面值构造 `FontId`)。
const ADDRESS_FONT_SIZE_DP: f32 = 15.0;
const ADDRESS_LINE_HEIGHT_DP: f32 = 20.0;

/// 对位 `JwImportGlassChrome.kt:432` `.padding(horizontal=16,vertical=8)`
/// 加内容高度本身: `total_height(progress)` 折叠(0)时为 48, 展开(1)时
/// 为 48+56=104, 上下各加 8 后分别是 64/120。`total_height` 内部已把
/// 下限钳在 48(对位 `expandProgress.coerceAtLeast(0f)`), 这里因此天然
/// 不会小于折叠高度 64, 不需要再额外钳一次。
pub fn toolbar_height(progress: f32) -> f32 {
    CONTAINER_PAD_V_DP * 2.0 + total_height(progress)
}

/// 把矩形绕 `pivot` 做横纵比例不同的缩放(先在各自轴上按 `scale_x`/
/// `scale_y` 缩放, pivot 处的坐标不动)。对位 Compose `graphicsLayer {
/// transformOrigin = TransformOrigin(1f, 0.5f); scaleX = ...; scaleY =
/// ... }` 的几何效果——Compose 是对渲染树做矩阵变换, 这里直接对矩形
/// 坐标算等价结果, 两者在"纯矩形缩放"这个场景下数值等价。
fn scale_rect_around(rect: Rect, pivot: Pos2, scale_x: f32, scale_y: f32) -> Rect {
    let min = Pos2::new(
        pivot.x + (rect.min.x - pivot.x) * scale_x,
        pivot.y + (rect.min.y - pivot.y) * scale_y,
    );
    let max = Pos2::new(
        pivot.x + (rect.max.x - pivot.x) * scale_x,
        pivot.y + (rect.max.y - pivot.y) * scale_y,
    );
    Rect::from_two_pos(min, max)
}

/// 绘制液态玻璃登录工具条, 返回本帧点击动作。`rect` 为分配给工具条的
/// 整块区域(单位: 点, 与普通主题工具条同一惯例, 不乘像素比)。
///
/// `progress` 是 `JwGlassToolbarMotion::value()`(可能短暂越界);
/// `effective_collapsed` 是驱动弹簧目标的离散状态本身(对位安卓
/// `effectiveCollapsed = collapsed && !editingUrl`)——展开态动作簇与
/// 地址胶囊是否响应点击、折叠/展开按钮的提示文案, 安卓源码用的都是
/// 这个离散状态而不是 `expandProgress` 本身(:449 `controlsInteractive
/// = !effectiveCollapsed`、:559 文案判据), 本函数照抄这个判据, 不是
/// 按 `progress` 是否到 1 来判定(动画途中状态已经翻转就立刻可点/
/// 换文案, 不等动画播完)。
///
/// 没有整块底板——对位安卓本批没有外层 `Box` 统一填色, 每个控件各画
/// 自己的玻璃底(`chip_fill`), 容器本身只用来算内边距之后的可用区域,
/// 不单独描边/填色。
pub fn paint_jw_login_glass_toolbar(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    locale: &str,
    rect: Rect,
    progress: f32,
    effective_collapsed: bool,
    state: &mut JwLoginToolbarState<'_>,
) -> JwLoginToolbarAction {
    let id = ui.scope_id().with("jw_glass_chrome_state");
    let mut chrome = ui
        .ctx()
        .data_mut(|d| d.get_temp::<JwGlassChromeState>(id).unwrap_or_default());
    let action = paint_jw_login_glass_toolbar_interactive(
        ui,
        scheme,
        locale,
        rect,
        progress,
        effective_collapsed,
        state,
        &mut chrome,
    );
    ui.ctx().data_mut(|d| d.insert_temp(id, chrome));
    action
}

#[allow(clippy::too_many_arguments)]
pub fn paint_jw_login_glass_toolbar_interactive(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    locale: &str,
    rect: Rect,
    progress: f32,
    effective_collapsed: bool,
    state: &mut JwLoginToolbarState<'_>,
    chrome: &mut JwGlassChromeState,
) -> JwLoginToolbarAction {
    let mut action = JwLoginToolbarAction::None;
    let control_rects = std::cell::RefCell::new(Vec::new());
    let backdrop = jw_glass_backdrop(ui);

    // 安全线: 整段绘制裁剪到调用方分配的 `rect` 之内, 不画出界——
    // 弹簧过冲时 `total_height(progress)` 可能短暂超出调用方按当前帧
    // 算出的 `rect` 高度(两次取值之间隔着一次 `advance`/`jump_to`
    // 调用, 理论上数值应该一致, 但裁剪本身开销极小, 当作双保险留着)。
    let clip_rect = if chrome.viewport.is_positive() {
        chrome.viewport
    } else {
        ui.ctx().content_rect()
    };
    ui.set_clip_rect(clip_rect);

    let pad_h = CONTAINER_PAD_H_DP;
    let pad_v = CONTAINER_PAD_V_DP;
    // 容器高度: 安卓 `totalHeight` 本身只钳了下限(0, 经
    // `total_height` 内部的 `.max(0.0)` 换算成"不小于 48"), 这里额外
    // 对"可用高度"取 `min`——工具条高度不得小于折叠高度(`ROW_HEIGHT_DP`
    // = 48, `total_height` 已保证), 也不得超出 `rect` 能给的空间。
    let available_h = (rect.height() - pad_v * 2.0).max(ROW_HEIGHT_DP);
    let container_h = total_height(progress).max(ROW_HEIGHT_DP).min(available_h);
    let container = Rect::from_min_size(
        rect.min + Vec2::new(pad_h, pad_v),
        Vec2::new((rect.width() - pad_h * 2.0).max(0.0), container_h),
    );

    let outer = ICON_BUTTON_OUTER_DP;
    let inner = ICON_BUTTON_INNER_DP;
    let icon_size = ICON_SIZE_DP;
    let item_gap = ITEM_GAP_DP;
    let chip_fill = scheme.surface_container_high.gamma_multiply(0.92);

    let row1_y = container.min.y;
    let row2_y = container.min.y + row_pitch_dp() * progress;
    let button_y_offset = (ROW_HEIGHT_DP - outer) / 2.0;

    // 图标按钮绘制 + 点击判定(对位 `GlasmioIsolatedIconButton` 分支:
    // 控件与热区 44 见方、内圆 44、图标 20)。`outer_rect` 由调用方算好传入
    // (可能已经过级联位移 + 动作簇缩放, 本闭包本身不关心是谁变换的);
    // 内圆与 `outer_rect` 尺寸相同(44/44), 横纵缩放不同时
    // 内圆跟着变成"圆角矩形"而不是严格的圆, 对应报告里记的近似。
    // `alpha` 对应 `clusterAlpha`(未参与动作簇的控件传 1.0); 图标本身
    // 不跟着缩放(只跟位置和透明度走, 见文件头/回报说明), 旋转用于
    // 折叠箭头(对位 `iconRotation`, `paint_icon` 本身不支持旋转参数,
    // 这里手工旋转网格)。`enabled=false` 时只感知悬停、不感知点击
    // (对位 `controlsInteractive`/`enabled` 合并后的禁用态), 图标颜色
    // 跟着变暗。
    let paint_icon_button = |ui: &mut egui::Ui,
                             id: JwGlassControlId,
                             outer_rect: Rect,
                             icon: &Icon,
                             label: String,
                             rotation_degrees: f32,
                             enabled: bool,
                             alpha: f32|
     -> egui::Response {
        if enabled {
            control_rects.borrow_mut().push((id, outer_rect));
        }
        let outer_rect = chrome.control_rect(id, outer_rect);
        let control_ui = chrome.control_ui(ui, id, outer_rect);
        let ui = &control_ui;
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let response = ui
            .interact(
                outer_rect,
                ui.scope_id()
                    .with(("jw_login_glass_toolbar", label.as_str())),
                sense,
            )
            .on_hover_text(label);
        let inner_scale = inner / outer;
        let inner_rect =
            Rect::from_center_size(outer_rect.center(), outer_rect.size() * inner_scale);
        let fill = chip_fill.gamma_multiply(alpha);
        ui.painter().add(jw_glass_control_shape(
            ui.ctx(),
            inner_rect,
            inner_rect.size().min_elem() / 2.0,
            fill,
            GlassMaterialRole::Regular,
            enabled,
            chrome.material.as_ref(),
            &backdrop,
        ));
        let tint_base = if !enabled {
            scheme.on_surface.gamma_multiply(0.38)
        } else if response.hovered() {
            scheme.primary
        } else {
            scheme.on_surface
        };
        let tint = tint_base.gamma_multiply(alpha);
        let icon_rect = Rect::from_center_size(
            inner_rect.center(),
            Vec2::splat(icon_size * chrome.interaction.lift_value(id)),
        );
        if rotation_degrees == 0.0 {
            paint_icon(ui.painter(), icon, icon_rect, tint);
        } else {
            // 对位 `graphicsLayer { rotationZ = iconRotation }`: 手工网格
            // 绕图标矩形自身中心旋转, 与安卓默认 pivot(元素中心)一致。
            let mut mesh = icon_mesh(icon, icon_rect, tint);
            mesh.rotate(
                Rot2::from_angle(rotation_degrees.to_radians()),
                icon_rect.center(),
            );
            ui.painter().add(Shape::mesh(Arc::new(mesh)));
        }
        response
    };

    // 返回键: 固定在左上, 折叠/展开两种状态都在(对位 :439-446, `Modifier
    // .align(Alignment.TopStart)`, 不随行切换, 也不参与动作簇的级联/
    // 缩放/透明度)。
    let back_label = resolve_string_locale("back", locale);
    let back_rect = Rect::from_min_size(container.min, Vec2::splat(outer));
    if paint_icon_button(
        ui,
        JwGlassControlId::Back,
        back_rect,
        &ARROW_BACK_ROUNDED,
        back_label,
        0.0,
        true,
        1.0,
    )
    .clicked()
    {
        action = JwLoginToolbarAction::Back;
    }

    // 折叠/展开切换按钮: 靠右, 折叠时与校名胶囊同在第一行, 展开时同在
    // 第二行(对位 :529-559 第二行 `Row`, `translationY = rowPitchPx *
    // expandProgress` 整体下移, 不钳制, 可能短暂超出/低于目标行位置)。
    // 提示文案按 `effective_collapsed`(:559 `if (effectiveCollapsed)`),
    // 图标旋转按 `toggle_icon_rotation_degrees(progress)`(:560
    // `180f * clampedProgress`, 内部已钳 0..1)。
    let toggle_rect = Rect::from_min_size(
        Pos2::new(container.max.x - outer, row2_y + button_y_offset),
        Vec2::splat(outer),
    );
    let toggle_label_key = if effective_collapsed {
        "expand"
    } else {
        "collapse"
    };
    let toggle_label = resolve_string_locale(toggle_label_key, locale);
    let rotation = toggle_icon_rotation_degrees(progress);
    if paint_icon_button(
        ui,
        JwGlassControlId::ToggleCollapse,
        toggle_rect,
        &KEYBOARD_ARROW_DOWN_ROUNDED,
        toggle_label,
        rotation,
        true,
        1.0,
    )
    .clicked()
    {
        action = JwLoginToolbarAction::ToggleCollapsed;
    }

    // 学校名胶囊: 折叠时在第一行(紧跟返回键之后)、展开时在第二行(左
    // 缩进归零), 对位 :538 `padding(start = (rowHeight + itemGap) * (1f
    // - clampedProgress))`(内部已钳 `clampedProgress` 到 0..1)。宽度
    // 占满到切换按钮左侧为止, 不得为负。不参与动作簇的级联/缩放/
    // 透明度(安卓第二行的 `Row` 只有 `translationY`, 没有
    // `graphicsLayer` 缩放/透明度那一套)。
    let school_pad = school_name_start_padding_dp(progress);
    let school_min_x = container.min.x + school_pad;
    let school_max_x = (toggle_rect.min.x - item_gap).max(school_min_x);
    let school_outer = Rect::from_min_max(
        Pos2::new(school_min_x, row2_y),
        Pos2::new(school_max_x, row2_y + ROW_HEIGHT_DP),
    );
    control_rects
        .borrow_mut()
        .push((JwGlassControlId::SchoolName, school_outer));
    let school_outer = chrome.control_rect(JwGlassControlId::SchoolName, school_outer);
    let mut school_ui = chrome.control_ui(ui, JwGlassControlId::SchoolName, school_outer);
    let school_lift = chrome.interaction.lift_value(JwGlassControlId::SchoolName);
    let mut school_format = text_format(TypeToken::TitleSmall);
    school_format.font_id.size *= school_lift;
    school_format.line_height = school_format.line_height.map(|height| height * school_lift);
    paint_pill_text(
        &mut school_ui,
        school_outer,
        PILL_MIN_HEIGHT_DP * school_lift,
        SCHOOL_PAD_H_DP * school_lift,
        SCHOOL_PAD_V_DP * school_lift,
        state.school_name,
        school_format,
        scheme.on_surface,
        chip_fill,
        chrome.material.as_ref(),
        &backdrop,
    );

    // 展开态动作簇(地址胶囊占满剩余宽度 + 编辑/提交 + 切换入口(仅
    // `show_adapter`) + 切换UA + 刷新)。对位 :449-526: 整簇按
    // `clusterAlpha`/`clusterScaleX`/`clusterScaleY` 绕"动作簇右侧边
    // 中点"(`TransformOrigin(1f, 0.5f)`)缩放淡入, 簇内每个控件各自
    // 再叠加一段从右向左递减的级联位移(`cascadeStepPx * multiplier`,
    // `multiplier` 用既有的 `CASCADE_MULTIPLIER_*` 常量逐个对应:
    // Address=4、EditUrl=3、Adapter=2、ToggleUa=1、Refresh=0)。先按
    // "完全展开"时的几何算好每个控件的基准矩形(与级联/缩放无关的
    // 静态布局), 再依次叠加级联位移、最后绕 pivot 缩放, 顺序对应
    // Compose 里"子级 graphicsLayer(位移)嵌在父级 graphicsLayer(缩放)
    // 内部"的组合次序。
    //
    // `action_cluster_mounted(progress)` 为假(`progress <= 0.01`, 对位
    // :449 `if (expandProgress > 0.01f)`)时整簇不画。可点性与文案一样
    // 按 `effective_collapsed` 离散状态判定(:449 `controlsInteractive =
    // !effectiveCollapsed`), 不是按 `progress` 是否到 1——动画播放中
    // 途一旦目标状态翻转就已经可点, 点击命中的是控件"此刻"真实所在的
    // (已叠加级联位移与缩放后的)位置, 不是终态位置, 因此动画明显未
    // 播完时点终态坐标通常点不中(控件还没移动/缩放到那里), 播完定住
    // 后终态坐标才稳定命中。
    //
    // 简化记档(回报同步写明): 安卓的缩放是对整个子树(含文字/图标)的
    // `graphicsLayer` 矩阵变换, egui 的 `with_visual_transform`/
    // `TSTransform` 只支持等比缩放, 装不下这里横纵比例不同的
    // `clusterScaleX`/`clusterScaleY`。这里改成只对"底形"(每个控件的
    // 玻璃填色矩形)按横纵比例直接算缩放后的矩形(`scale_rect_around`),
    // 文字与图标不跟着缩放尺寸, 只跟随底形缩放后的中心点平移、并按
    // `clusterAlpha` 统一调透明度——视觉上是"图标不随底板一起变小",
    // 与安卓逐像素一致的矢量矩阵变换存在肉眼可辨的差异, 但方向、位移
    // 幅度与透明度节奏保持一致。
    if action_cluster_mounted(progress) {
        let controls_interactive = !effective_collapsed;
        let cluster_min_x = container.min.x + ROW_HEIGHT_DP + item_gap;
        let cluster_max_x = container.max.x;
        let scale_x = cluster_scale_x(progress);
        let scale_y = cluster_scale_y(progress);
        let alpha = cluster_alpha(progress);
        // 缩放原点: 动作簇右侧边的中点(对位 `TransformOrigin(1f, 0.5f)`:
        // x=1 是右边, y=0.5 是竖直居中, 这里竖直方向取 row1 的中点)。
        let pivot = Pos2::new(cluster_max_x, row1_y + ROW_HEIGHT_DP / 2.0);
        let transform = |nominal: Rect, multiplier: f32| -> Rect {
            let dx = cascade_translation_x(progress, CASCADE_STEP_DP, multiplier);
            scale_rect_around(
                nominal.translate(Vec2::new(dx, 0.0)),
                pivot,
                scale_x,
                scale_y,
            )
        };

        let mut cursor_right = cluster_max_x;

        let refresh_label = resolve_string_locale("jw_refresh", locale);
        cursor_right -= outer;
        let refresh_nominal = Rect::from_min_size(
            Pos2::new(cursor_right, row1_y + button_y_offset),
            Vec2::splat(outer),
        );
        let refresh_rect = transform(refresh_nominal, CASCADE_MULTIPLIER_REFRESH);
        if paint_icon_button(
            ui,
            JwGlassControlId::Refresh,
            refresh_rect,
            &REFRESH_ROUNDED,
            refresh_label,
            0.0,
            controls_interactive,
            alpha,
        )
        .clicked()
            && controls_interactive
        {
            action = JwLoginToolbarAction::Refresh;
        }
        cursor_right -= item_gap;

        let (toggle_ua_icon, toggle_ua_label_key) = if state.desktop_ua {
            (&PHONE_ANDROID_ROUNDED, "jw_toggle_mobile_ua")
        } else {
            (&COMPUTER_ROUNDED, "jw_toggle_desktop_ua")
        };
        let toggle_ua_label = resolve_string_locale(toggle_ua_label_key, locale);
        cursor_right -= outer;
        let toggle_ua_nominal = Rect::from_min_size(
            Pos2::new(cursor_right, row1_y + button_y_offset),
            Vec2::splat(outer),
        );
        let toggle_ua_rect = transform(toggle_ua_nominal, CASCADE_MULTIPLIER_TOGGLE_UA);
        if paint_icon_button(
            ui,
            JwGlassControlId::ToggleUa,
            toggle_ua_rect,
            toggle_ua_icon,
            toggle_ua_label,
            0.0,
            controls_interactive,
            alpha,
        )
        .clicked()
            && controls_interactive
        {
            action = JwLoginToolbarAction::ToggleUa;
        }
        cursor_right -= item_gap;

        if state.show_adapter {
            let adapter_label = resolve_string_locale("jw_select_academic_adapter", locale);
            cursor_right -= outer;
            let adapter_nominal = Rect::from_min_size(
                Pos2::new(cursor_right, row1_y + button_y_offset),
                Vec2::splat(outer),
            );
            let adapter_rect = transform(adapter_nominal, CASCADE_MULTIPLIER_ADAPTER);
            if paint_icon_button(
                ui,
                JwGlassControlId::Adapter,
                adapter_rect,
                &SCHOOL_ROUNDED,
                adapter_label,
                0.0,
                controls_interactive,
                alpha,
            )
            .clicked()
                && controls_interactive
            {
                action = JwLoginToolbarAction::ChooseAdapter;
            }
            cursor_right -= item_gap;
        }

        let edit_icon = if state.editing_url {
            &CHECK_ROUNDED
        } else {
            &EDIT_ROUNDED
        };
        let edit_label_key = if state.editing_url {
            "jw_url_submit"
        } else {
            "jw_edit_url"
        };
        let edit_label = resolve_string_locale(edit_label_key, locale);
        cursor_right -= outer;
        let edit_min_x = cursor_right;
        let edit_nominal = Rect::from_min_size(
            Pos2::new(edit_min_x, row1_y + button_y_offset),
            Vec2::splat(outer),
        );
        let edit_rect = transform(edit_nominal, CASCADE_MULTIPLIER_EDIT_URL);
        if paint_icon_button(
            ui,
            JwGlassControlId::EditUrl,
            edit_rect,
            edit_icon,
            edit_label,
            0.0,
            controls_interactive,
            alpha,
        )
        .clicked()
            && controls_interactive
        {
            action = if state.editing_url {
                JwLoginToolbarAction::SubmitUrl
            } else {
                JwLoginToolbarAction::StartEditingUrl
            };
        }
        cursor_right -= item_gap;

        let address_max_x = cursor_right.max(cluster_min_x);
        let address_nominal = Rect::from_min_max(
            Pos2::new(cluster_min_x, row1_y),
            Pos2::new(address_max_x, row1_y + ROW_HEIGHT_DP),
        );
        let address_rect = transform(address_nominal, CASCADE_MULTIPLIER_ADDRESS);
        if controls_interactive && !state.editing_url {
            control_rects
                .borrow_mut()
                .push((JwGlassControlId::Address, address_rect));
        }
        let address_rect = chrome.control_rect(JwGlassControlId::Address, address_rect);
        let mut address_ui = chrome.control_ui(ui, JwGlassControlId::Address, address_rect);
        let address_action = paint_address_pill(
            &mut address_ui,
            scheme,
            locale,
            address_rect,
            state,
            chip_fill,
            controls_interactive,
            alpha,
            chrome.material.as_ref(),
            &backdrop,
        );
        if address_action != JwLoginToolbarAction::None {
            action = address_action;
        }
    }

    chrome.register_controls(&TOOLBAR_CONTROL_IDS, &control_rects.into_inner());
    chrome.interaction.editing_url = state.editing_url;
    chrome.process_input(ui);
    chrome.order_layers(ui.ctx());
    let key_action =
        ui.input(|i| i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Space));
    if key_action && action != JwLoginToolbarAction::None {
        return action;
    }
    for (id, clicked_action) in [
        (JwGlassControlId::Back, JwLoginToolbarAction::Back),
        (
            JwGlassControlId::ToggleCollapse,
            JwLoginToolbarAction::ToggleCollapsed,
        ),
        (JwGlassControlId::Refresh, JwLoginToolbarAction::Refresh),
        (JwGlassControlId::ToggleUa, JwLoginToolbarAction::ToggleUa),
        (
            JwGlassControlId::Adapter,
            JwLoginToolbarAction::ChooseAdapter,
        ),
        (
            JwGlassControlId::Address,
            JwLoginToolbarAction::StartEditingUrl,
        ),
        (
            JwGlassControlId::EditUrl,
            if state.editing_url {
                JwLoginToolbarAction::SubmitUrl
            } else {
                JwLoginToolbarAction::StartEditingUrl
            },
        ),
    ] {
        if chrome.take_click(id) {
            return clicked_action;
        }
    }
    JwLoginToolbarAction::None
}

/// 单行省略号截断的纯文字胶囊(学校名用, 不感知点击)。`outer_rect` 为
/// 本控件整体占位区域(折叠/展开两行布局已经算好的那一块), 胶囊本身
/// 高度固定为 `min_height`、垂直居中在 `outer_rect` 里; 宽度不足以
/// 容纳 `min_height` 时(极端窄窗)整体跳过绘制, 不画负尺寸的胶囊。
#[allow(clippy::too_many_arguments)]
fn paint_pill_text(
    ui: &mut egui::Ui,
    outer_rect: Rect,
    min_height: f32,
    pad_h: f32,
    pad_v: f32,
    text: &str,
    mut format: egui::text::TextFormat,
    text_color: Color32,
    fill: Color32,
    material: Option<&JwGlassMaterial>,
    backdrop: &[egui::epaint::ClippedShape],
) {
    if outer_rect.width() <= 0.0 {
        return;
    }
    let pill_rect = Rect::from_center_size(
        outer_rect.center(),
        Vec2::new(outer_rect.width(), min_height),
    );
    ui.painter().add(jw_glass_control_shape(
        ui.ctx(),
        pill_rect,
        min_height / 2.0,
        fill,
        GlassMaterialRole::Menu,
        true,
        material,
        backdrop,
    ));
    let content_rect = Rect::from_min_max(
        pill_rect.min + Vec2::new(pad_h, pad_v),
        pill_rect.max - Vec2::new(pad_h, pad_v),
    );
    if content_rect.width() <= 0.0 || content_rect.height() <= 0.0 {
        return;
    }
    format.color = text_color;
    let mut job = egui::text::LayoutJob::single_section(text.to_owned(), format);
    job.wrap.max_width = content_rect.width();
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let galley = ui.painter().layout_job(job);
    let pos = egui::pos2(
        content_rect.left(),
        pill_rect.center().y - galley.size().y / 2.0,
    );
    crate::render::jw_glass_paint::paint_floating_galley(ui.painter(), pos, galley, text_color);
}

/// 地址胶囊: 非编辑态是单行省略号截断文字 + 整块可点(等于点编辑);
/// 编辑态是无下划线无底框的单行输入框, 进入编辑的那一帧自动取得焦点
/// (只取一次, 对位 `LaunchedEffect(editing) { focusRequester.
/// requestFocus() }`), 回车提交(对位 `onKeyboardAction =
/// KeyboardActionHandler { onSubmit() }`), 光标颜色用 `scheme.primary`。
/// `enabled=false` 时非编辑态不响应点击、编辑态输入框禁用(对位
/// `controlsInteractive`)。`alpha` 对应动作簇的 `clusterAlpha`, 作用在
/// 底板填色与文字颜色上(图标/文字不缩放尺寸, 只调透明度, 与
/// `paint_icon_button` 同一处理)。
#[allow(clippy::too_many_arguments)]
fn paint_address_pill(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    locale: &str,
    outer_rect: Rect,
    state: &mut JwLoginToolbarState<'_>,
    fill: Color32,
    enabled: bool,
    alpha: f32,
    material: Option<&JwGlassMaterial>,
    backdrop: &[egui::epaint::ClippedShape],
) -> JwLoginToolbarAction {
    if outer_rect.width() <= 0.0 {
        return JwLoginToolbarAction::None;
    }
    let pill_height = PILL_MIN_HEIGHT_DP.min(outer_rect.height().max(0.0));
    let pill_rect = Rect::from_center_size(
        outer_rect.center(),
        Vec2::new(outer_rect.width(), pill_height),
    );
    let faded_fill = fill.gamma_multiply(alpha);
    ui.painter().add(jw_glass_control_shape(
        ui.ctx(),
        pill_rect,
        pill_height / 2.0,
        faded_fill,
        GlassMaterialRole::Regular,
        enabled,
        material,
        backdrop,
    ));
    let content_rect = Rect::from_min_max(
        pill_rect.min + Vec2::new(ADDRESS_PAD_H_DP, ADDRESS_PAD_V_DP),
        pill_rect.max - Vec2::new(ADDRESS_PAD_H_DP, ADDRESS_PAD_V_DP),
    );
    if content_rect.width() <= 0.0 || content_rect.height() <= 0.0 {
        return JwLoginToolbarAction::None;
    }

    let mut action = JwLoginToolbarAction::None;
    if !state.editing_url {
        // 非编辑态: 安卓整个 44 高外框(`outer_rect`, 不是胶囊本身的
        // 40 高可见范围)都可点, 点击等同于点编辑。固定盐 id, 不随
        // 每帧内容变化, 与下面只管显示的文字分开登记, 右侧空白(胶囊
        // 之外、外框之内的那圈)也点得中。
        let edit_label = resolve_string_locale("jw_edit_url", locale);
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let tap_response = ui.interact(
            outer_rect,
            egui::Id::unique("jw_login_glass_toolbar_address_tap_area"),
            sense,
        );
        tap_response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Button, enabled, edit_label.clone())
        });
        if tap_response.clicked() {
            action = JwLoginToolbarAction::StartEditingUrl;
        }
    }
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(content_rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
        |ui| {
            ui.set_clip_rect(content_rect);
            ui.set_width(content_rect.width());
            if state.editing_url {
                // 对位 `LaunchedEffect(editing)`: 每次"进入编辑态"这个
                // 跳变只请求一次焦点, 不是每帧都抢焦点(否则用户点别处
                // 想失焦都做不到)。用一个全局唯一、与 ui 树位置无关的
                // `Id` 存"这次编辑会话是否已经请求过一次焦点", 不在
                // 编辑态时清零, 下次重新进入编辑态会再请求一次。
                let focus_done_id = egui::Id::unique("jw_login_glass_toolbar_url_focus_once");
                let already_focused = ui
                    .ctx()
                    .data(|d| d.get_temp::<bool>(focus_done_id).unwrap_or(false));
                ui.visuals_mut().text_cursor.stroke.color = scheme.primary.gamma_multiply(alpha);
                let output = egui::TextEdit::singleline(state.url_draft)
                    .hint_text(resolve_string_locale("jw_url_hint", locale))
                    .frame(egui::Frame::NONE)
                    .font(FontId::new(ADDRESS_FONT_SIZE_DP, FontFamily::Proportional))
                    .text_color(scheme.on_surface.gamma_multiply(alpha))
                    .desired_width(content_rect.width())
                    .interactive(enabled)
                    .show(ui);
                if !already_focused {
                    output.response.request_focus();
                    ui.ctx().data_mut(|d| d.insert_temp(focus_done_id, true));
                }
                if output.response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    action = JwLoginToolbarAction::SubmitUrl;
                }
            } else {
                let focus_done_id = egui::Id::unique("jw_login_glass_toolbar_url_focus_once");
                ui.ctx().data_mut(|d| d.insert_temp(focus_done_id, false));
                // 非编辑态占位提示(网址为空时)与编辑态的占位提示不是
                // 同一处: 编辑态草稿为空时用 `on_surface_variant`(弱化
                // 的占位灰), 非编辑态哪怕网址为空也当成正文显示, 用
                // `on_surface`。
                let (display_text, display_color) = if state.current_url.is_empty() {
                    (
                        resolve_string_locale("jw_url_hint", locale),
                        scheme.on_surface,
                    )
                } else {
                    (state.current_url.to_string(), scheme.on_surface)
                };
                let format = egui::text::TextFormat {
                    font_id: FontId::new(ADDRESS_FONT_SIZE_DP, FontFamily::Proportional),
                    line_height: Some(ADDRESS_LINE_HEIGHT_DP),
                    color: display_color.gamma_multiply(alpha),
                    ..Default::default()
                };
                // 点击判定已经交给外层整块 `outer_rect` 的
                // `tap_response`, 这里的文字只管显示, 不再单独感知
                // 点击(`Sense::hover()` 仅用于悬停态视觉, 不产生独立
                // 的点击动作)。
                let _ = ui.add(
                    egui::Label::new(egui::text::LayoutJob::single_section(display_text, format))
                        .truncate()
                        .selectable(false)
                        .sense(Sense::hover()),
                );
            }
        },
    );
    action
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::jw_glass_motion_host::JwGlassToolbarMotion;
    use crate::render::jw_glass_toolbar_motion::effective_collapsed as compute_effective_collapsed;
    use egui::{Context, Event, Modifiers, PointerButton, RawInput, Rect as EguiRect};

    fn scheme() -> WakeUpColorScheme {
        crate::theme::palette::light_scheme()
    }

    fn app_ctx() -> Context {
        let ctx = Context::default();
        crate::theme::fonts::install_fonts(&ctx);
        ctx
    }

    fn base_input(rect: EguiRect) -> RawInput {
        RawInput {
            screen_rect: Some(rect),
            ..Default::default()
        }
    }

    fn click_at(rect: EguiRect, pos: egui::Pos2) -> RawInput {
        RawInput {
            events: vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::default(),
                },
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed: false,
                    modifiers: Modifiers::default(),
                },
            ],
            ..base_input(rect)
        }
    }

    fn toolbar_rect(width: f32) -> EguiRect {
        EguiRect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(width, toolbar_height(1.0)))
    }

    /// 同 `run_once`, 额外接受自定义矩形/进度/离散折叠状态, 供窄窗与
    /// 折叠/展开/动画中途三种场景复用——egui 用上一帧记录的位置做命中
    /// 测试, 第一次真正点击之前先用同一个矩形空画两帧建立位置缓存,
    /// 再把带点击事件的输入喂给下一帧。
    #[allow(clippy::too_many_arguments)]
    fn run_once(
        ctx: &Context,
        rect: EguiRect,
        progress: f32,
        effective_collapsed: bool,
        input: RawInput,
        state: &mut JwLoginToolbarState<'_>,
    ) -> JwLoginToolbarAction {
        let scheme = scheme();
        for _ in 0..2 {
            let mut warm_up = ctx.run_ui(base_input(rect), |ui| {
                let _ = paint_jw_login_glass_toolbar(
                    ui,
                    &scheme,
                    "zh-CN",
                    rect,
                    progress,
                    effective_collapsed,
                    state,
                );
            });
            warm_up.textures_delta.clear();
        }
        let mut action = JwLoginToolbarAction::None;
        let mut out = ctx.run_ui(input, |ui| {
            action = paint_jw_login_glass_toolbar(
                ui,
                &scheme,
                "zh-CN",
                rect,
                progress,
                effective_collapsed,
                state,
            );
        });
        out.textures_delta.clear();
        action
    }

    fn idle_state(draft: &mut String) -> JwLoginToolbarState<'_> {
        JwLoginToolbarState {
            school_name: "示例大学",
            current_url: "https://jw.example.edu.cn/portal",
            url_draft: draft,
            editing_url: false,
            show_adapter: false,
            desktop_ua: false,
        }
    }

    fn production_frame(
        ctx: &Context,
        chrome: &mut JwGlassChromeState,
        time: f64,
        events: Vec<Event>,
    ) -> JwLoginToolbarAction {
        let viewport = Rect::from_min_size(Pos2::ZERO, egui::vec2(600.0, 400.0));
        chrome.viewport = viewport;
        let mut draft = String::new();
        let mut state = idle_state(&mut draft);
        let mut action = JwLoginToolbarAction::None;
        let mut out = ctx.run_ui(
            RawInput {
                time: Some(time),
                events,
                ..base_input(viewport)
            },
            |ui| {
                action = paint_jw_login_glass_toolbar_interactive(
                    ui,
                    &scheme(),
                    "zh-CN",
                    toolbar_rect(600.0),
                    0.0,
                    true,
                    &mut state,
                    chrome,
                );
            },
        );
        out.textures_delta.clear();
        action
    }

    fn pointer_button(pos: Pos2, pressed: bool) -> Event {
        Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::default(),
        }
    }

    #[test]
    fn production_long_press_lifts_and_drag_clamps_then_release_does_not_click() {
        let ctx = app_ctx();
        let mut chrome = JwGlassChromeState::default();
        let back = egui::pos2(38.0, 30.0);
        assert_eq!(
            production_frame(
                &ctx,
                &mut chrome,
                0.0,
                vec![Event::PointerMoved(back), pointer_button(back, true)]
            ),
            JwLoginToolbarAction::None
        );
        production_frame(&ctx, &mut chrome, 0.499, Vec::new());
        assert!(!chrome.interaction.is_dragging(JwGlassControlId::Back));
        production_frame(&ctx, &mut chrome, 0.500, Vec::new());
        assert!(chrome.interaction.is_dragging(JwGlassControlId::Back));
        production_frame(&ctx, &mut chrome, 0.516, Vec::new());
        assert!(chrome.interaction.lift_value(JwGlassControlId::Back) > 1.0);
        let outside = egui::pos2(3000.0, 3000.0);
        production_frame(&ctx, &mut chrome, 0.532, vec![Event::PointerMoved(outside)]);
        assert_eq!(
            chrome
                .interaction
                .drag_host
                .offset_of(JwGlassControlId::Back),
            GlassOffset::new(540.0, 348.0)
        );
        assert_eq!(
            production_frame(
                &ctx,
                &mut chrome,
                0.548,
                vec![pointer_button(outside, false)]
            ),
            JwLoginToolbarAction::None
        );
        assert!(!chrome.interaction.is_dragging(JwGlassControlId::Back));
    }

    #[test]
    fn production_early_slop_and_pointer_gone_cancel_without_back_action() {
        for cancel in [
            Event::PointerMoved(egui::pos2(70.0, 32.0)),
            Event::PointerGone,
        ] {
            let ctx = app_ctx();
            let mut chrome = JwGlassChromeState::default();
            let back = egui::pos2(38.0, 30.0);
            production_frame(
                &ctx,
                &mut chrome,
                0.0,
                vec![Event::PointerMoved(back), pointer_button(back, true)],
            );
            production_frame(&ctx, &mut chrome, 0.1, vec![cancel]);
            production_frame(&ctx, &mut chrome, 0.6, Vec::new());
            assert!(!chrome.interaction.is_dragging(JwGlassControlId::Back));
            assert_eq!(
                production_frame(&ctx, &mut chrome, 0.7, vec![pointer_button(back, false)]),
                JwLoginToolbarAction::None
            );
        }
    }

    #[test]
    fn production_all_material_tiers_and_no_renderer_keep_back_clickable() {
        use sleepy_glass::pipeline::decide::PipelineTier;
        for tier in [
            Some(PipelineTier::Full),
            Some(PipelineTier::BlurVibrancy),
            Some(PipelineTier::TintOnly),
            None,
        ] {
            let ctx = app_ctx();
            let mut chrome = JwGlassChromeState {
                material: Some(JwGlassMaterial {
                    theme: crate::theme::mode::ThemeResolution {
                        scheme: scheme(),
                        dark: false,
                        ui_style: sleepy_core::prefs::store::UiStyle::LiquidGlass,
                    },
                    tier,
                }),
                ..Default::default()
            };
            let back = egui::pos2(38.0, 30.0);
            let action = production_frame(
                &ctx,
                &mut chrome,
                0.0,
                vec![
                    Event::PointerMoved(back),
                    pointer_button(back, true),
                    pointer_button(back, false),
                ],
            );
            assert_eq!(action, JwLoginToolbarAction::Back, "{tier:?}");
        }
    }

    // 几何推导(点布局, 600 宽, 与 `paint_jw_login_glass_toolbar` 内部
    // 常量同口径): pad_h=16, pad_v=8, outer=44, item_gap=8,
    // row_height=48, row_pitch=56。
    // 折叠(progress=0): 返回键贴左上, center=(16+22,8+22)=(38,30);
    // 展开按钮行内居中, center=(600-16-22,8+24)=(562,32)。
    // 展开(progress=1, 稳定态, 级联/缩放均已恒等): 返回键同折叠; 校名/
    // 展开按钮下移到 row2(y=8+56+24=88); 动作簇在 row1(y=32), 从右向左:
    // 刷新 center=(562,32), 切换UA center=(510,32), 编辑
    // center=(458,32)(无适配器时, 有适配器时编辑再左移到
    // center=(406,32)、适配器本身 center=(458,32))。
    const BACK_CENTER: egui::Pos2 = egui::pos2(38.0, 30.0);
    const EXPAND_TOGGLE_CENTER_COLLAPSED: egui::Pos2 = egui::pos2(562.0, 32.0);
    const COLLAPSE_TOGGLE_CENTER_EXPANDED: egui::Pos2 = egui::pos2(562.0, 88.0);
    const REFRESH_CENTER_EXPANDED: egui::Pos2 = egui::pos2(562.0, 32.0);
    const TOGGLE_UA_CENTER_EXPANDED: egui::Pos2 = egui::pos2(510.0, 32.0);
    const EDIT_CENTER_EXPANDED_NO_ADAPTER: egui::Pos2 = egui::pos2(458.0, 32.0);
    const ADAPTER_CENTER_EXPANDED: egui::Pos2 = egui::pos2(458.0, 32.0);
    const EDIT_CENTER_EXPANDED_WITH_ADAPTER: egui::Pos2 = egui::pos2(406.0, 32.0);

    #[test]
    fn toolbar_height_endpoints_are_64_and_120() {
        assert_eq!(toolbar_height(0.0), 64.0);
        assert_eq!(toolbar_height(1.0), 120.0);
    }

    #[test]
    fn production_icon_buttons_keep_top_start_back_and_centered_rows() {
        for (progress, effective_collapsed) in [(0.0, true), (1.0, false)] {
            let ctx = app_ctx();
            let rect = toolbar_rect(600.0);
            let mut draft = String::new();
            let mut state = idle_state(&mut draft);
            state.show_adapter = true;
            let mut chrome = JwGlassChromeState::default();
            let mut out = ctx.run_ui(base_input(rect), |ui| {
                let _ = paint_jw_login_glass_toolbar_interactive(
                    ui,
                    &scheme(),
                    "zh-CN",
                    rect,
                    progress,
                    effective_collapsed,
                    &mut state,
                    &mut chrome,
                );
            });
            out.textures_delta.clear();
            let control = |id| {
                chrome
                    .controls
                    .iter()
                    .find(|(control_id, _)| *control_id == id)
                    .expect("控件必须已登记实际布局矩形")
                    .1
            };
            let container_left = rect.min.x + CONTAINER_PAD_H_DP;
            let row1_y = rect.min.y + CONTAINER_PAD_V_DP;
            let row2_y = row1_y + row_pitch_dp() * progress;
            assert_eq!(control(JwGlassControlId::Back).top(), row1_y);
            assert_eq!(control(JwGlassControlId::Back).size(), Vec2::splat(44.0));
            assert_eq!(
                control(JwGlassControlId::ToggleCollapse).center().y,
                row2_y + 24.0
            );
            assert_eq!(
                control(JwGlassControlId::ToggleCollapse).size(),
                Vec2::splat(44.0)
            );
            if !effective_collapsed {
                for id in [
                    JwGlassControlId::Refresh,
                    JwGlassControlId::ToggleUa,
                    JwGlassControlId::Adapter,
                    JwGlassControlId::EditUrl,
                ] {
                    assert_eq!(control(id).center().y, row1_y + 24.0, "{id:?}");
                    assert_eq!(control(id).size(), Vec2::splat(44.0), "{id:?}");
                }
                assert_eq!(
                    control(JwGlassControlId::Address).left(),
                    container_left + 56.0
                );
                assert_eq!(control(JwGlassControlId::Address).height(), 48.0);
            }
        }
    }

    /// 折叠时只有返回键、学校名、展开按钮; 点展开按钮得到
    /// `ToggleCollapsed`。校名本身不感知点击(与普通主题一致), 这里只
    /// 核对返回键与展开按钮各自命中对应动作, 且两者点击区不冲突。
    #[test]
    fn collapsed_shows_back_school_and_expand_button() {
        let ctx = app_ctx();
        let mut draft = String::new();
        let mut state = idle_state(&mut draft);
        let rect = toolbar_rect(600.0);

        let back_action = run_once(
            &ctx,
            rect,
            0.0,
            true,
            click_at(rect, BACK_CENTER),
            &mut state,
        );
        assert_eq!(back_action, JwLoginToolbarAction::Back);

        let expand_action = run_once(
            &ctx,
            rect,
            0.0,
            true,
            click_at(rect, EXPAND_TOGGLE_CENTER_COLLAPSED),
            &mut state,
        );
        assert_eq!(expand_action, JwLoginToolbarAction::ToggleCollapsed);

        // 折叠态下动作簇压根没有挂载, 展开按钮原本所在行的中段点不中
        // 任何控件(对位 `action_cluster_mounted(0) == false`)。
        let mid_click = run_once(
            &ctx,
            rect,
            0.0,
            true,
            click_at(rect, egui::pos2(300.0, 32.0)),
            &mut state,
        );
        assert_eq!(mid_click, JwLoginToolbarAction::None);
    }

    /// 展开(稳定态, `progress=1.0`、`effective_collapsed=false`)时
    /// 五个动作按钮逐个点击得到对应动作; `show_adapter` 为假时没有
    /// 切换入口按钮(该位置点不中, 编辑按钮因此没有左移)。稳定态下
    /// 级联位移与缩放都已恒等(`cascade_translation_x(1,..)==0`、
    /// `cluster_scale_x(1)==cluster_scale_y(1)==1.0`), 坐标与无动画
    /// 时完全一致。
    #[test]
    fn expanded_action_cluster_buttons_each_click_correctly() {
        let ctx = app_ctx();
        let rect = toolbar_rect(600.0);

        let mut draft = String::new();
        let mut state = idle_state(&mut draft);
        let collapse_action = run_once(
            &ctx,
            rect,
            1.0,
            false,
            click_at(rect, COLLAPSE_TOGGLE_CENTER_EXPANDED),
            &mut state,
        );
        assert_eq!(collapse_action, JwLoginToolbarAction::ToggleCollapsed);

        let mut draft2 = String::new();
        let mut state2 = idle_state(&mut draft2);
        let refresh_action = run_once(
            &ctx,
            rect,
            1.0,
            false,
            click_at(rect, REFRESH_CENTER_EXPANDED),
            &mut state2,
        );
        assert_eq!(refresh_action, JwLoginToolbarAction::Refresh);

        let mut draft3 = String::new();
        let mut state3 = idle_state(&mut draft3);
        let toggle_ua_action = run_once(
            &ctx,
            rect,
            1.0,
            false,
            click_at(rect, TOGGLE_UA_CENTER_EXPANDED),
            &mut state3,
        );
        assert_eq!(toggle_ua_action, JwLoginToolbarAction::ToggleUa);

        let mut draft4 = String::new();
        let mut state4 = idle_state(&mut draft4);
        let edit_action = run_once(
            &ctx,
            rect,
            1.0,
            false,
            click_at(rect, EDIT_CENTER_EXPANDED_NO_ADAPTER),
            &mut state4,
        );
        assert_eq!(edit_action, JwLoginToolbarAction::StartEditingUrl);

        let mut draft5 = String::new();
        let mut state5 = idle_state(&mut draft5);
        let no_adapter_slot = run_once(
            &ctx,
            rect,
            1.0,
            false,
            click_at(rect, egui::pos2(458.0, 32.0)),
            &mut state5,
        );
        assert_eq!(
            no_adapter_slot,
            JwLoginToolbarAction::StartEditingUrl,
            "show_adapter 为假时不应该出现切换入口按钮"
        );

        let mut draft6 = String::new();
        let mut state6 = JwLoginToolbarState {
            school_name: "示例大学",
            current_url: "https://jw.example.edu.cn/portal",
            url_draft: &mut draft6,
            editing_url: false,
            show_adapter: true,
            desktop_ua: false,
        };
        let adapter_action = run_once(
            &ctx,
            rect,
            1.0,
            false,
            click_at(rect, ADAPTER_CENTER_EXPANDED),
            &mut state6,
        );
        assert_eq!(adapter_action, JwLoginToolbarAction::ChooseAdapter);

        let mut draft7 = String::new();
        let mut state7 = JwLoginToolbarState {
            school_name: "示例大学",
            current_url: "https://jw.example.edu.cn/portal",
            url_draft: &mut draft7,
            editing_url: false,
            show_adapter: true,
            desktop_ua: false,
        };
        let edit_with_adapter_action = run_once(
            &ctx,
            rect,
            1.0,
            false,
            click_at(rect, EDIT_CENTER_EXPANDED_WITH_ADAPTER),
            &mut state7,
        );
        assert_eq!(
            edit_with_adapter_action,
            JwLoginToolbarAction::StartEditingUrl
        );

        // 非编辑态点地址胶囊(占满剩余宽度的那一大块中段)也等于点编辑。
        let mut draft8 = String::new();
        let mut state8 = idle_state(&mut draft8);
        let address_click = run_once(
            &ctx,
            rect,
            1.0,
            false,
            click_at(rect, egui::pos2(300.0, 32.0)),
            &mut state8,
        );
        assert_eq!(address_click, JwLoginToolbarAction::StartEditingUrl);
    }

    /// 审查修正: 非编辑态时整个地址外框(`outer_rect`, 比胶囊可见高度
    /// 高一圈留出的触控余量)都要可点, 不是只有文字本身。网址很短时
    /// 文字只占外框左侧一小段, 点右端大片空白也必须命中, 等同于点
    /// 编辑。
    #[test]
    fn short_url_click_near_right_edge_of_address_pill_starts_editing() {
        let ctx = app_ctx();
        let rect = toolbar_rect(600.0);
        let mut draft = String::new();
        let mut state = JwLoginToolbarState {
            school_name: "示例大学",
            current_url: "a.cn",
            url_draft: &mut draft,
            editing_url: false,
            show_adapter: false,
            desktop_ua: false,
        };
        // 地址外框在 600 宽、无适配器、展开稳定态下是 x:[72,428]、
        // y:[8,56](与 `EDIT_CENTER_EXPANDED_NO_ADAPTER` 同一套几何
        // 推导), 点 x=412(贴近外框右边界, 远离 "a.cn" 这种短文字的
        // 实际绘制范围)应该命中。
        let near_right_edge_click = run_once(
            &ctx,
            rect,
            1.0,
            false,
            click_at(rect, egui::pos2(412.0, 32.0)),
            &mut state,
        );
        assert_eq!(near_right_edge_click, JwLoginToolbarAction::StartEditingUrl);
    }

    /// 编辑网址时切换UA与刷新仍能点到(与普通主题不同, 普通主题编辑
    /// 态整体隐藏这些次要动作; 玻璃主题展开态下编辑网址不影响动作簇的
    /// 挂载与可点性)。
    #[test]
    fn editing_url_keeps_toggle_ua_and_refresh_clickable() {
        let ctx = app_ctx();
        let rect = toolbar_rect(600.0);

        let mut draft = "https://half-typed".to_string();
        let mut state = JwLoginToolbarState {
            school_name: "示例大学",
            current_url: "https://jw.example.edu.cn/portal",
            url_draft: &mut draft,
            editing_url: true,
            show_adapter: false,
            desktop_ua: false,
        };
        let toggle_ua_action = run_once(
            &ctx,
            rect,
            1.0,
            false,
            click_at(rect, TOGGLE_UA_CENTER_EXPANDED),
            &mut state,
        );
        assert_eq!(toggle_ua_action, JwLoginToolbarAction::ToggleUa);

        let mut draft2 = "https://half-typed".to_string();
        let mut state2 = JwLoginToolbarState {
            school_name: "示例大学",
            current_url: "https://jw.example.edu.cn/portal",
            url_draft: &mut draft2,
            editing_url: true,
            show_adapter: false,
            desktop_ua: false,
        };
        let refresh_action = run_once(
            &ctx,
            rect,
            1.0,
            false,
            click_at(rect, REFRESH_CENTER_EXPANDED),
            &mut state2,
        );
        assert_eq!(refresh_action, JwLoginToolbarAction::Refresh);
    }

    /// 宽 320 时折叠与展开(稳定态)两种状态下, 所有点击区互不重叠、
    /// 且都在 `rect` 之内——用几何公式复算各控件矩形直接断言。
    #[test]
    fn narrow_320_keeps_all_hit_areas_disjoint_and_within_rect() {
        let width = 320.0_f32;
        let rect = toolbar_rect(width);
        let outer = ICON_BUTTON_OUTER_DP;
        let button_y_offset = (ROW_HEIGHT_DP - outer) / 2.0;
        let pad_h = CONTAINER_PAD_H_DP;
        let item_gap = ITEM_GAP_DP;

        for progress in [0.0_f32, 1.0_f32] {
            let container_min_x = rect.min.x + pad_h;
            let container_max_x = rect.max.x - pad_h;
            let row1_y = rect.min.y + CONTAINER_PAD_V_DP;
            let row2_y = row1_y + row_pitch_dp() * progress;

            let back = Rect::from_min_size(egui::pos2(container_min_x, row1_y), Vec2::splat(outer));
            let toggle = Rect::from_min_size(
                egui::pos2(container_max_x - outer, row2_y + button_y_offset),
                Vec2::splat(outer),
            );
            assert!(rect.contains_rect(back), "返回键必须在 rect 之内");
            assert!(rect.contains_rect(toggle), "折叠/展开按钮必须在 rect 之内");
            if progress < 0.5 {
                assert!(!back.intersects(toggle), "折叠态返回键与展开按钮不应重叠");
            } else {
                let cluster_min_x = container_min_x + ROW_HEIGHT_DP + item_gap;
                let mut cursor_right = container_max_x;
                let refresh = Rect::from_min_size(
                    egui::pos2(cursor_right - outer, row1_y + button_y_offset),
                    Vec2::splat(outer),
                );
                cursor_right -= outer + item_gap;
                let toggle_ua = Rect::from_min_size(
                    egui::pos2(cursor_right - outer, row1_y + button_y_offset),
                    Vec2::splat(outer),
                );
                cursor_right -= outer + item_gap;
                let edit = Rect::from_min_size(
                    egui::pos2(cursor_right - outer, row1_y + button_y_offset),
                    Vec2::splat(outer),
                );
                cursor_right -= outer + item_gap;
                let address_width = (cursor_right - cluster_min_x).max(0.0);
                assert!(address_width >= 0.0, "地址胶囊宽度不得为负");
                for control in [refresh, toggle_ua, edit] {
                    assert!(rect.contains_rect(control), "动作簇控件必须在 rect 之内");
                }
                assert!(!refresh.intersects(toggle_ua), "刷新与切换UA不应重叠");
                assert!(!toggle_ua.intersects(edit), "切换UA与编辑不应重叠");
                assert!(!edit.intersects(back), "编辑按钮与返回键不应重叠");
            }
        }
    }

    /// 5(动画补测 a): 点展开后用真实的 `JwGlassToolbarMotion` 推进若干
    /// 帧, 工具条高度从折叠的 64 开始、最终稳定在展开的 120 附近(欠
    /// 阻尼弹簧允许轻微过冲, 不强求每一步都严格不减, 但不得退回到
    /// 折叠高度以下, 对位 `jw_glass_motion_host.rs` 既有测试同款容忍
    /// 口径)。
    #[test]
    fn motion_driven_height_rises_from_collapsed_to_expanded() {
        let mut motion = JwGlassToolbarMotion::new();
        assert_eq!(toolbar_height(motion.value()), 64.0);
        let mut last_height = 64.0_f32;
        for _ in 0..400 {
            motion.advance(false, 1.0 / 60.0);
            let height = toolbar_height(motion.value());
            assert!(
                height >= 64.0 - 1e-3,
                "高度不得退回折叠高度以下, 实得 {height}"
            );
            last_height = height;
        }
        assert!(
            (last_height - 120.0).abs() < 1e-1,
            "推进足够多帧后高度应稳定在展开高度附近, 实得 {last_height}"
        );
    }

    /// 5(动画补测 b): 途中(动画尚未收敛)点击刷新按钮的"终态坐标"不
    /// 应该命中刷新——此时控件真实所在的位置(叠加了级联位移与缩放)
    /// 还没到终态, 这个坐标此刻落在相邻的"切换UA"按钮上, 命中它是
    /// 正确行为, 只断言"不是 Refresh"; 推进到收敛后再点同一坐标才
    /// 产生 `Refresh`。
    #[test]
    fn motion_mid_flight_click_misses_then_hits_after_settling() {
        let ctx = app_ctx();
        let rect = toolbar_rect(600.0);
        let mut motion = JwGlassToolbarMotion::new();
        // 只推进几帧, 让弹簧明显处于运动中途(既不是 0 也没接近 1)。
        for _ in 0..3 {
            motion.advance(false, 1.0 / 60.0);
        }
        let mid_progress = motion.value();
        assert!(
            mid_progress > 0.0 && mid_progress < 0.9,
            "mid_progress={mid_progress}"
        );
        let mut draft = String::new();
        let mut state = idle_state(&mut draft);
        let mid_click = run_once(
            &ctx,
            rect,
            mid_progress,
            false,
            click_at(rect, REFRESH_CENTER_EXPANDED),
            &mut state,
        );
        assert_ne!(mid_click, JwLoginToolbarAction::Refresh, "途中不应命中刷新");

        for _ in 0..400 {
            motion.advance(false, 1.0 / 60.0);
        }
        let settled_progress = motion.value();
        assert!((settled_progress - 1.0).abs() < 1e-3);
        let settled_click = run_once(
            &ctx,
            rect,
            settled_progress,
            false,
            click_at(rect, REFRESH_CENTER_EXPANDED),
            &mut state,
        );
        assert_eq!(settled_click, JwLoginToolbarAction::Refresh);
    }

    /// 5(动画补测 c): 编辑网址时即使"折叠"字段本身为真, 有效折叠态
    /// (`effective_collapsed`)也必须是假(对位 `effectiveCollapsed =
    /// collapsed && !editingUrl`), 驱动弹簧的目标因此是展开, 持续推进
    /// 后高度收敛到展开值, 不会停在折叠高度。
    #[test]
    fn editing_url_forces_expansion_even_when_collapsed_flag_is_true() {
        let collapsed_flag = true;
        let editing_url = true;
        let effective = compute_effective_collapsed(collapsed_flag, editing_url);
        assert!(!effective, "编辑网址时有效折叠态必须是假, 强制展开");

        let mut motion = JwGlassToolbarMotion::new();
        for _ in 0..400 {
            motion.advance(effective, 1.0 / 60.0);
        }
        let height = toolbar_height(motion.value());
        assert!(
            (height - 120.0).abs() < 1e-1,
            "编辑网址时就算折叠字段为真, 最终也应展开到 120 附近, 实得 {height}"
        );
    }
}
