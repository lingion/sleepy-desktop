//! dialog_shell 批: 三个教务弹窗(jw_catalog_notice / jw_update_confirm /
//! jw_shsmu_start_date)共用的弹窗外壳, 拆出经典/玻璃两条几何与配色分支。
//! 安卓依据(只读, 冻结参照树 `parity100/chk`):
//! - `GlassOverlayContent.kt:160-216` `NativeGlassAlertContent`(玻璃弹窗
//!   内容区: 320dp 顶宽, 左右30/上22/下4 内边距, 标题到正文 7dp, 标题
//!   17sp/21 行高/SemiBold, 正文 16sp/19 行高, 均左对齐)。
//! - `GlassOverlays.kt:55-90` `nativeGlassModalDimAmount`(变暗: 浅色
//!   0.2、深色 0.48, 这只改变周围场景的 `Window.dimAmount`, 不是光学
//!   遮罩本身的颜色值)。
//! - `GlassOverlays.kt:140-215` `GlassAlertDialog`(经典走
//!   `MaterialAlertDialog` 默认几何, 玻璃走 `Dialog`+
//!   `NativeGlassAlertContent` 两条分支, 本文件对位拆成
//!   `classic_shell`/`glass_shell`)。
//!
//! 材质统一经 SeatFrameExecutor::into_shape() 绘制，缺宿主时保留
//! surface_container_high 后备底。挡板自身吃掉点击，不穿透；点挡板是否
//! 等同"点外部"由调用方用面板 `Response` 的 `clicked_elsewhere()` 判定
//! (对位安卓各自的 `onDismissRequest`), 本函数不替调用方决定关闭动作。

use egui::{
    Align2, Area, Color32, FontFamily, FontId, Frame, Id, LayerId, Margin, Order, ScrollArea,
    Sense, TextFormat,
};

use crate::shell::nav::UiStyle;
use crate::theme::fonts::bold_family;
use crate::theme::palette::WakeUpColorScheme;
use crate::theme::shape::{corner_radius, ShapeToken};
use crate::theme::type_scale::{text_format, TypeToken};

use sleepy_core::prefs::store::UiStyle as CoreUiStyle;
use sleepy_glass::control::{Component, GlassControl, GlassMaterialRole};
use sleepy_glass::pipeline::decide::PipelineTier;

use crate::glass_host::component::{resolve_component, Backdrop};
use crate::glass_host::dock_frame::scene_capture_shapes;
use crate::glass_host::seat_frame::SeatFrameExecutor;
use crate::theme::mode::ThemeResolution;

/// `NativeGlassAlertContent.kt:177` `widthIn(max = 320.dp).fillMaxWidth()`。
const GLASS_MAX_WIDTH_DP: f32 = 320.0;
/// `GlassOverlays.kt:109` `FlClashGlassShape(34f)`。
const GLASS_CORNER_RADIUS_DP: f32 = 34.0;
/// `NativeGlassAlertContent.kt:179` `padding(start = 30.dp, end = 30.dp, top = 22.dp, bottom = 4.dp)`。
const GLASS_CONTENT_PAD_LEFT_RIGHT: i8 = 30;
const GLASS_CONTENT_PAD_TOP: i8 = 22;
const GLASS_CONTENT_PAD_BOTTOM: i8 = 4;
/// `NativeGlassAlertContent.kt:189` 标题前 `Spacer(Modifier.height(7.dp))`。
const GLASS_TITLE_BODY_GAP_DP: f32 = 7.0;
/// 按钮区(`NativeGlassAlertActionGroup`)四周内边距, 与内容区的 30/22/4
/// 分开计(安卓按钮组是独立 slot, 不共享内容区内边距)。
const GLASS_BUTTON_PAD: i8 = 16;

#[derive(Clone, Copy)]
enum GlassShellKind {
    Alert,
    AlertWithTitleGap(f32),
    /// GlassOverlayContent.kt: 没有按钮节点时按钮区高度为 0, 也没有内边距。
    AlertWithoutActions,
    /// GlassOverlays.kt:283-347: calendar owns its header and fills a 360dp pane.
    Picker,
}

impl GlassShellKind {
    fn title_gap(self, default: f32) -> f32 {
        match self {
            Self::AlertWithTitleGap(gap) => gap,
            Self::Alert | Self::AlertWithoutActions | Self::Picker => default,
        }
    }
}

/// `GlassOverlays.kt:19-20` `NativeLightModalDimAmount`/`NativeDarkModalDimAmount`。
const GLASS_LIGHT_SCRIM_ALPHA: f32 = 0.2;
const GLASS_DARK_SCRIM_ALPHA: f32 = 0.48;

const CLASSIC_MIN_WIDTH_DP: f32 = 280.0;
const CLASSIC_MAX_WIDTH_DP: f32 = 560.0;
const CLASSIC_PADDING_DP: f32 = 24.0;
const CLASSIC_TITLE_BOTTOM_DP: f32 = 16.0;
/// 正文接按钮行的间距, 与改造前三个文件里的 `DIALOG_BUTTON_TOP_DP` 同值
/// 同口径(安卓同一个 `AlertDialog` 的 `contentPadding`, 不额外叠加)。
const CLASSIC_BODY_BUTTON_GAP_DP: f32 = 24.0;
/// 桌面窗口可比移动端窄, 两种外壳的面板都不应顶到窗口边缘——经典外壳
/// 的宽度夹紧和两种外壳的正文高度上限都要留出上下左右的呼吸边距;
/// 安卓侧没有这个夹紧场景, 数值是本批补的经验值, 未在安卓侧找到对应
/// 数值。玻璃外壳还会按安卓包络规则预留额外绘制空间。
const WINDOW_EDGE_MARGIN_DP: f32 = 16.0;
/// 经典主题挡板: 仓库既有 `egui::Modal` 默认值(`egui-0.38.0`
/// `containers/modal.rs::Modal::new` 的 `backdrop_color`)。安卓经典走
/// 平台 `Window` 默认 `dimAmount`, 这个数值本批未逐值核实。
const CLASSIC_SCRIM: Color32 = Color32::from_black_alpha(100);
/// 正文滚动区没有上一帧几何数据时的默认上限高度假设, 第二帧起改用真实的
/// 上一帧测量值。
const BODY_MAX_HEIGHT_FALLBACK_DP: f32 = 200.0;
/// 正文滚动区上限高度的下限, 避免视口极矮时算出负数或过小的滚动区。
const BODY_MAX_HEIGHT_MIN_DP: f32 = 48.0;
/// 上一帧"非正文部分高度"写回 `ctx.data` 时的最小变化量, 小于这个差值
/// 不写回也不 `request_repaint`, 避免每帧因为浮点抖动一直重绘。
const CHROME_HEIGHT_EPSILON_DP: f32 = 0.5;

/// GlassOverlayContent.kt:133: 双边 2% 包络并加 1dp 抗锯齿余量，
/// 大于弹簧峰值。先扣视口预算，再按真实面板边界扩展绘制空间。
pub fn glass_drawing_halo(size: f32) -> f32 {
    (size.max(0.0) * 0.01 + 1.0).ceil()
}

pub fn glass_safe_width(viewport: f32, maximum: f32) -> f32 {
    (viewport - 2.0 * WINDOW_EDGE_MARGIN_DP - 2.0 * glass_drawing_halo(viewport))
        .clamp(0.0, maximum)
}

/// 页面接缝提供的主题快照，作用域结束后恢复，避免污染其它页面。
#[derive(Debug, Clone, Copy)]
pub struct DialogTheme {
    pub style: UiStyle,
    pub dark: bool,
    pub tier: Option<PipelineTier>,
}

pub fn current_dialog_theme(ctx: &egui::Context) -> Option<DialogTheme> {
    ctx.data_mut(|data| data.get_temp(Id::unique("dialog_theme_scope")))
}

pub fn with_dialog_theme<R>(
    ctx: &egui::Context,
    theme: DialogTheme,
    draw: impl FnOnce() -> R,
) -> R {
    let id = Id::unique("dialog_theme_scope");
    let previous = current_dialog_theme(ctx);
    ctx.data_mut(|data| data.insert_temp(id, theme));
    let result = draw();
    ctx.data_mut(|data| {
        if let Some(previous) = previous {
            data.insert_temp(id, previous);
        } else {
            data.remove::<DialogTheme>(id);
        }
    });
    result
}

/// 正文完成编辑后把本帧数据交给动作槽，避免重复借用同一草稿。
pub fn themed_dialog<B, R>(
    ctx: &egui::Context,
    scheme: &WakeUpColorScheme,
    theme: DialogTheme,
    id: Id,
    title: &str,
    body: impl FnOnce(&mut egui::Ui, f32) -> B,
    buttons: impl FnOnce(&mut egui::Ui, f32, B) -> R,
) -> (egui::Response, R) {
    themed_dialog_geometry(
        ctx,
        scheme,
        theme,
        id,
        title,
        body,
        buttons,
        GlassShellKind::Alert,
    )
}

/// 没有按钮的弹窗。玻璃外壳不留按钮区, 正文下边距即面板底边。
pub fn themed_dialog_without_actions<B>(
    ctx: &egui::Context,
    scheme: &WakeUpColorScheme,
    theme: DialogTheme,
    id: Id,
    title: &str,
    body: impl FnOnce(&mut egui::Ui, f32) -> B,
) -> (egui::Response, B) {
    themed_dialog_geometry(
        ctx,
        scheme,
        theme,
        id,
        title,
        body,
        |_, _, value| value,
        GlassShellKind::AlertWithoutActions,
    )
}

/// 作息弹窗的标题间距由调用方指定，其余外壳和材质沿用默认入口。
pub fn themed_dialog_with_title_gap<B, R>(
    ctx: &egui::Context,
    scheme: &WakeUpColorScheme,
    theme: DialogTheme,
    id: Id,
    title: &str,
    title_gap: f32,
    body: impl FnOnce(&mut egui::Ui, f32) -> B,
    buttons: impl FnOnce(&mut egui::Ui, f32, B) -> R,
) -> (egui::Response, R) {
    themed_dialog_geometry(
        ctx,
        scheme,
        theme,
        id,
        title,
        body,
        buttons,
        GlassShellKind::AlertWithTitleGap(title_gap),
    )
}

/// Complete picker overlay. Call instead of wrapping picker content in a Modal/Window.
/// The calendar supplies its own header; material, scrim, footer and press motion
/// remain the same as alerts.
pub fn glass_picker_dialog<B, R>(
    ctx: &egui::Context,
    scheme: &WakeUpColorScheme,
    theme: DialogTheme,
    id: Id,
    body: impl FnOnce(&mut egui::Ui, f32) -> B,
    buttons: impl FnOnce(&mut egui::Ui, f32, B) -> R,
) -> (egui::Response, R) {
    themed_dialog_geometry(
        ctx,
        scheme,
        theme,
        id,
        "",
        body,
        buttons,
        GlassShellKind::Picker,
    )
}

fn themed_dialog_geometry<B, R>(
    ctx: &egui::Context,
    scheme: &WakeUpColorScheme,
    theme: DialogTheme,
    id: Id,
    title: &str,
    body: impl FnOnce(&mut egui::Ui, f32) -> B,
    buttons: impl FnOnce(&mut egui::Ui, f32, B) -> R,
    kind: GlassShellKind,
) -> (egui::Response, R) {
    let value = std::cell::RefCell::new(None);
    let result = std::cell::RefCell::new(None);
    let response = dialog_shell_geometry(
        ctx,
        scheme,
        theme.style,
        theme.dark,
        theme.tier,
        &format!("{id:?}"),
        title,
        |ui, width| {
            *value.borrow_mut() = Some(body(ui, width));
        },
        |ui, width| {
            let body = value
                .borrow_mut()
                .take()
                .expect("dialog body precedes actions");
            *result.borrow_mut() = Some(buttons(ui, width, body));
        },
        kind,
    );
    (
        response,
        result.into_inner().expect("dialog actions rendered"),
    )
}

fn seen_id(layer_id: LayerId) -> Id {
    Id::unique("dialog_shell_seen").with(layer_id)
}

/// 每帧画完弹窗后登记。打开弹窗的那次按压松开之前一直算刚出现,
/// 松开那一帧也不会被当成点了弹窗外面。
pub fn register_dialog_frame(ctx: &egui::Context, layer_id: LayerId) {
    let frame = ctx.cumulative_frame_nr();
    let down = ctx.input(|input| input.pointer.any_down());
    ctx.data_mut(|data| {
        let id = seen_id(layer_id);
        let first = match data.get_temp::<(u64, u64, bool)>(id) {
            Some((first, last, was_down)) if frame.saturating_sub(last) <= 1 => {
                if first == last && was_down {
                    frame
                } else {
                    first
                }
            }
            _ => frame,
        };
        data.insert_temp(id, (first, frame, down));
    });
}

/// 点弹窗外部(不含 Esc)。弹窗刚出现的那一帧不算, 避免打开它的同一次点击把它关掉。
pub fn clicked_outside(response: &egui::Response) -> bool {
    let top = response.ctx.memory(|memory| memory.top_modal_layer());
    let first_frame = response
        .ctx
        .data(|data| data.get_temp::<(u64, u64, bool)>(seen_id(response.layer_id)))
        .is_some_and(|(first, _, _)| first == response.ctx.cumulative_frame_nr());
    (top.is_none() || top == Some(response.layer_id))
        && !first_frame
        && response.clicked_elsewhere()
}

fn self_closing_dialog_id() -> Id {
    Id::unique("self_closing_dialog_open")
}

/// 自己处理 Esc 的弹窗每帧画完后登记是否仍然开着，供应用返回链让路。
pub fn set_self_closing_dialog_open(ctx: &egui::Context, open: bool) {
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|data| {
        if open {
            data.insert_temp(self_closing_dialog_id(), pass);
        } else {
            data.remove::<u64>(self_closing_dialog_id());
        }
    });
}

/// 上一帧或本帧是否有自己处理 Esc 的弹窗开着；页面离开后登记自动过期。
pub fn self_closing_dialog_open(ctx: &egui::Context) -> bool {
    let pass = ctx.cumulative_pass_nr();
    ctx.data(|data| data.get_temp::<u64>(self_closing_dialog_id()))
        .is_some_and(|marked| marked + 1 >= pass)
}

pub fn dismiss_requested(response: &egui::Response) -> bool {
    let top = response.ctx.memory(|memory| memory.top_modal_layer());
    (top.is_none() || top == Some(response.layer_id))
        && (clicked_outside(response)
            || response
                .ctx
                .input(|input| input.key_pressed(egui::Key::Escape)))
}

/// 只在玻璃外壳的动作槽开启；正文内的其它按钮不会使用弹窗动作样式。
pub fn glass_actions_active(ui: &egui::Ui) -> bool {
    ui.ctx()
        .data_mut(|data| data.get_temp::<LayerId>(Id::unique("glass_alert_action_scope")))
        == Some(ui.layer_id())
}

fn press_id(layer: LayerId) -> Id {
    layer.id.with("glass_alert_pressed")
}

/// 每个启用动作单独参与本帧汇总，拖出后松手也会结束按压。
pub fn register_action_press(ui: &egui::Ui, response: &egui::Response) {
    if ui.is_enabled() && response.is_pointer_button_down_on() {
        ui.ctx()
            .data_mut(|data| data.insert_temp(press_id(ui.layer_id()), true));
    }
}

/// GlassOverlays.kt 的零延迟弹簧：dampingRatio=.565、stiffness=256。
/// 使用解析解与绝对时间，帧率变化和中途反向均保持速度连续。
#[derive(Debug, Clone, Copy)]
pub struct PanePressMotion {
    start: f64,
    position: f32,
    velocity: f32,
    target: f32,
}

impl Default for PanePressMotion {
    fn default() -> Self {
        Self {
            start: 0.0,
            position: 1.0,
            velocity: 0.0,
            target: 1.0,
        }
    }
}

impl PanePressMotion {
    fn sample(&self, now: f64) -> (f32, f32) {
        let elapsed = (now - self.start).max(0.0) as f32;
        let decay = 0.565 * 16.0;
        let frequency = 16.0 * (1.0_f32 - 0.565_f32.powi(2)).sqrt();
        let a = self.position - self.target;
        let b = (self.velocity + decay * a) / frequency;
        let (sin, cos) = (frequency * elapsed).sin_cos();
        let envelope = (-decay * elapsed).exp();
        let displacement = a * cos + b * sin;
        (
            self.target + envelope * displacement,
            envelope * (-decay * displacement + frequency * (-a * sin + b * cos)),
        )
    }

    pub fn advance(&mut self, now: f64, pressed: bool) -> f32 {
        let target = if pressed { 1.0125 } else { 1.0 };
        if self.target != target {
            let (position, velocity) = self.sample(now);
            *self = Self {
                start: now,
                position,
                velocity,
                target,
            };
        }
        let (position, velocity) = self.sample(now);
        if (position - self.target).abs() < 0.00001 && velocity.abs() < 0.00001 {
            self.position = self.target;
            self.velocity = 0.0;
            self.start = now;
            self.target
        } else {
            position
        }
    }
}

fn with_glass_actions<R>(ui: &mut egui::Ui, draw: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let id = Id::unique("glass_alert_action_scope");
    let previous = ui.ctx().data_mut(|data| data.get_temp::<LayerId>(id));
    ui.ctx()
        .data_mut(|data| data.insert_temp(press_id(ui.layer_id()), false));
    ui.ctx()
        .data_mut(|data| data.insert_temp(id, ui.layer_id()));
    let result = draw(ui);
    ui.ctx().data_mut(|data| {
        if let Some(previous) = previous {
            data.insert_temp(id, previous);
        } else {
            data.remove::<LayerId>(id);
        }
    });
    result
}

fn chrome_height_id(dialog_id: &str) -> Id {
    Id::unique("dialog_shell_chrome_height").with(dialog_id)
}

/// 正文滚动区的高度上限 = 视口高 - 上下窗口边距 - 非正文部分高度(标题/
/// 间距/按钮区等), 且不小于 `BODY_MAX_HEIGHT_MIN_DP`。非正文部分高度来自
/// 上一帧"面板总高 - 滚动区 `inner_rect` 高度", 存在 `ctx.data` 里, 没有
/// 上一帧数据时先用 `BODY_MAX_HEIGHT_FALLBACK_DP` 兜底。
fn body_max_height(ctx: &egui::Context, dialog_id: &str) -> f32 {
    let viewport_height = ctx.viewport_rect().height();
    let chrome_height = ctx
        .data_mut(|d| d.get_temp::<f32>(chrome_height_id(dialog_id)))
        .unwrap_or(BODY_MAX_HEIGHT_FALLBACK_DP);
    (viewport_height - 2.0 * WINDOW_EDGE_MARGIN_DP - chrome_height).max(BODY_MAX_HEIGHT_MIN_DP)
}

/// 画完一帧后记录"非正文部分高度", 供下一帧的 [`body_max_height`] 用。
/// 数值与上次相差不超过 `CHROME_HEIGHT_EPSILON_DP` 时不写回、不请求
/// 重绘, 避免因为这点几何抖动一直重绘。
fn store_chrome_height(
    ctx: &egui::Context,
    dialog_id: &str,
    panel_height: f32,
    body_shown_height: f32,
) {
    let chrome_height = (panel_height - body_shown_height).max(0.0);
    let id = chrome_height_id(dialog_id);
    let changed = ctx.data_mut(|d| {
        let prev = d.get_temp::<f32>(id);
        let changed = match prev {
            Some(prev) => (prev - chrome_height).abs() > CHROME_HEIGHT_EPSILON_DP,
            None => true,
        };
        if changed {
            d.insert_temp(id, chrome_height);
        }
        changed
    });
    if changed {
        ctx.request_repaint();
    }
}

fn scrim_color(ui_style: UiStyle, dark: bool) -> Color32 {
    match ui_style {
        UiStyle::LiquidGlass => {
            let alpha = if dark {
                GLASS_DARK_SCRIM_ALPHA
            } else {
                GLASS_LIGHT_SCRIM_ALPHA
            };
            Color32::from_black_alpha((alpha * 255.0).round() as u8)
        }
        UiStyle::Classic => CLASSIC_SCRIM,
    }
}

/// `titleMedium.copy(fontSize = 17.sp, lineHeight = 21.sp, fontWeight = FontWeight.SemiBold)`——
/// 字阶表里没有 17/21 这一档, 这里按安卓数值直接拼 `TextFormat`,
/// 不借道 `TypeToken`(避免为单个弹窗外壳新增一个只用一次的全局字阶档)。
/// `FontWeight.SemiBold` 用仓库已有的 Bold 字族折算(无 SemiBold 字重)。
fn glass_title_format(color: Color32) -> TextFormat {
    TextFormat {
        font_id: FontId::new(17.0, bold_family()),
        line_height: Some(21.0),
        color,
        ..Default::default()
    }
}

/// `bodyMedium.copy(fontSize = 16.sp, lineHeight = 19.sp)`。
fn glass_body_format(color: Color32) -> TextFormat {
    TextFormat {
        font_id: FontId::new(16.0, FontFamily::Proportional),
        line_height: Some(19.0),
        color,
        ..Default::default()
    }
}

fn styled_label(ui: &mut egui::Ui, text: &str, format: TextFormat) {
    let job = egui::text::LayoutJob::single_section(text.to_string(), format);
    ui.add(egui::Label::new(job));
}

/// 玻璃主题下标题的绘制入口, 供 `glass_shell` 调用; 经典主题标题走
/// `text_format(TypeToken::HeadlineSmall)`, 两套都在各自分支内联,
/// 不强行拼成一个参数化函数。
fn glass_title_label(ui: &mut egui::Ui, title: &str, color: Color32) {
    styled_label(ui, title, glass_title_format(color));
}

/// `styled_label`+`glass_body_format` 对外开放, 供 `dialog_shell` 的
/// 调用方在玻璃主题正文里复用同款字号(例如三个弹窗各自的正文行)。
/// 经典主题调用方请继续用自己模块里已有的 `styled_label`+
/// `TypeToken::BodyMedium`(外壳不替调用方管正文内部的分段/高亮)。
pub fn glass_body_label(ui: &mut egui::Ui, text: &str, color: Color32) {
    styled_label(ui, text, glass_body_format(color));
}

/// 按 `ui_style` 分流的正文行: 玻璃走 16sp/19 行高(本文件 `glass_body_format`),
/// 经典走既有 `TypeToken::BodyMedium`(14sp/20 行高)。三个弹窗的正文/追加行
/// 都走这一个入口, 不在各自文件里各判一次。
pub fn dialog_body_label(ui: &mut egui::Ui, ui_style: UiStyle, text: &str, color: Color32) {
    match ui_style {
        UiStyle::LiquidGlass => glass_body_label(ui, text, color),
        UiStyle::Classic => {
            let mut format = crate::theme::type_scale::text_format(
                crate::theme::type_scale::TypeToken::BodyMedium,
            );
            format.color = color;
            styled_label(ui, text, format);
        }
    }
}

fn classic_shell(
    ctx: &egui::Context,
    scheme: &WakeUpColorScheme,
    dialog_id: &str,
    title: &str,
    title_gap: f32,
    body: impl FnOnce(&mut egui::Ui, f32),
    buttons: impl FnOnce(&mut egui::Ui, f32),
) -> egui::Response {
    let dialog_width = ctx
        .viewport_rect()
        .width()
        .clamp(CLASSIC_MIN_WIDTH_DP, CLASSIC_MAX_WIDTH_DP)
        .min((ctx.viewport_rect().width() - 2.0 * WINDOW_EDGE_MARGIN_DP).max(0.0));
    let content_width = dialog_width - 2.0 * CLASSIC_PADDING_DP;
    let body_max_height = body_max_height(ctx, dialog_id);
    let mut body_shown_height = 0.0_f32;
    let mut panel_height = 0.0_f32;
    let response = Area::new(Id::unique("dialog_shell_panel").with(dialog_id))
        .order(Order::Foreground)
        .anchor(Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .show(ctx, |ui| {
            let panel_response = Frame::new()
                .fill(scheme.surface_container_high)
                .corner_radius(corner_radius(ShapeToken::ExtraLarge))
                .inner_margin(Margin::same(CLASSIC_PADDING_DP as i8))
                .show(ui, |ui| {
                    ui.set_width(content_width);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    let mut title_format = text_format(TypeToken::HeadlineSmall);
                    title_format.color = scheme.on_surface;
                    styled_label(ui, title, title_format);
                    ui.add_space(title_gap);
                    let scroll_out = ScrollArea::vertical()
                        .id_salt(Id::unique("dialog_shell_body_scroll").with(dialog_id))
                        .auto_shrink([false, true])
                        .max_height(body_max_height)
                        .min_scrolled_height(body_max_height)
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            body(ui, content_width);
                        });
                    body_shown_height = scroll_out.inner_rect.height();
                    ui.add_space(CLASSIC_BODY_BUTTON_GAP_DP);
                    buttons(ui, content_width);
                });
            panel_height = panel_response.response.rect.height();
            panel_response.response
        })
        .response;
    store_chrome_height(ctx, dialog_id, panel_height, body_shown_height);
    response
}

/// 玻璃面板材质的组件标识。三个教务弹窗共用同一个 Alert 角色
/// (`GlassOverlays.kt:103-200` 的玻璃 Alert 对位, `material_scenes.rs`
/// 同款写法)。
fn glass_alert_component() -> Component {
    Component::Control(GlassControl {
        role: GlassMaterialRole::Alert,
        ..Default::default()
    })
}

/// 收集材质底图捕获层: 先 `LayerId::background()`, 再按
/// `ctx.memory(|m| m.layer_ids())` 的既有顺序追加其余层, 去重
/// background、挡板层、面板自己这一层, 并去掉 `Order::Tooltip`/
/// `Order::Debug`(安卓底图取自没被压暗的界面, 挡板不算在底图里)。
/// 只决定"底图取哪些层", 不触碰 `ctx.graphics`——memory 与 graphics
/// 两个闭包不嵌套, 本函数取完层之后, 调用方再单独录图形。
fn glass_backdrop_layers(
    ctx: &egui::Context,
    scrim_layer: LayerId,
    panel_layer: LayerId,
) -> Vec<LayerId> {
    let background = LayerId::background();
    let mut layers = vec![background];
    let rest = ctx.memory(|m| m.layer_ids().collect::<Vec<_>>());
    for layer in rest {
        if layer == background || layer == scrim_layer || layer == panel_layer {
            continue;
        }
        if matches!(layer.order, Order::Tooltip | Order::Debug) {
            continue;
        }
        layers.push(layer);
    }
    layers
}

/// The common capture skips direct callbacks. The unified material entry can
/// return Vec(callback, rim), so recursively remove callbacks before capturing
/// a dialog or slider over another glass control. Keep its ordinary rim/content.
pub(crate) fn glass_backdrop_shapes(
    ctx: &egui::Context,
    layers: &[LayerId],
    origin: egui::Pos2,
) -> Vec<egui::epaint::ClippedShape> {
    fn content(shape: egui::Shape) -> Option<egui::Shape> {
        match shape {
            egui::Shape::Callback(_) | egui::Shape::Noop => None,
            egui::Shape::Vec(shapes) => {
                let children: Vec<_> = shapes.into_iter().filter_map(content).collect();
                (!children.is_empty()).then_some(egui::Shape::Vec(children))
            }
            shape => Some(shape),
        }
    }
    scene_capture_shapes(ctx, layers, origin)
        .into_iter()
        .filter_map(|mut entry| {
            entry.shape = content(entry.shape)?;
            Some(entry)
        })
        .collect()
}

/// The callback owns its uniforms, so egui's layer transform cannot update
/// them. Build it in the final screen rectangle and only undo the transform
/// on its outer shape before inserting it into the transformed panel layer.
fn glass_material_executor(
    ctx: &egui::Context,
    theme: &ThemeResolution,
    tier: Option<PipelineTier>,
    rect: egui::Rect,
    transform: egui::emath::TSTransform,
    mut scene: Vec<egui::epaint::ClippedShape>,
) -> Option<SeatFrameExecutor> {
    let visual_rect = transform * rect;
    for entry in &mut scene {
        entry.clip_rect = entry.clip_rect.translate(-visual_rect.min.to_vec2());
        entry.shape.translate(-visual_rect.min.to_vec2());
    }
    SeatFrameExecutor::for_component(
        ctx.clone(),
        visual_rect,
        theme,
        tier,
        Backdrop::Host,
        glass_alert_component(),
        [GLASS_CORNER_RADIUS_DP * transform.scaling; 4],
        false,
        scene,
    )
}

fn glass_shell(
    ctx: &egui::Context,
    scheme: &WakeUpColorScheme,
    dialog_id: &str,
    title: &str,
    body: impl FnOnce(&mut egui::Ui, f32),
    buttons: impl FnOnce(&mut egui::Ui, f32),
    dark: bool,
    glass_tier: Option<PipelineTier>,
    scrim_layer: LayerId,
    kind: GlassShellKind,
) -> egui::Response {
    let viewport_width = ctx.viewport_rect().width();
    let (maximum, content_margin) = match kind {
        GlassShellKind::Alert
        | GlassShellKind::AlertWithTitleGap(_)
        | GlassShellKind::AlertWithoutActions => (
            GLASS_MAX_WIDTH_DP,
            Margin {
                left: GLASS_CONTENT_PAD_LEFT_RIGHT,
                right: GLASS_CONTENT_PAD_LEFT_RIGHT,
                top: GLASS_CONTENT_PAD_TOP,
                bottom: GLASS_CONTENT_PAD_BOTTOM,
            },
        ),
        GlassShellKind::Picker => (360.0, Margin::ZERO),
    };
    let outer_width = glass_safe_width(viewport_width, maximum);
    let content_width =
        (outer_width - f32::from(content_margin.left + content_margin.right)).max(0.0);
    let button_width = (outer_width - 2.0 * GLASS_BUTTON_PAD as f32).max(0.0);
    let body_max_height = (body_max_height(ctx, dialog_id)
        - 2.0 * glass_drawing_halo(ctx.viewport_rect().height()))
    .max(0.0);
    let mut body_shown_height = 0.0_f32;
    let mut panel_height = 0.0_f32;
    let panel_id = Id::unique("dialog_shell_panel").with(dialog_id);
    let panel_layer = LayerId::new(Order::Foreground, panel_id);
    ctx.memory_mut(|memory| memory.set_modal_layer(panel_layer));
    // Theme.kt:576-599 对位供给(本函数只服务玻璃主题, ui_style 恒为
    // LiquidGlass); glass_tier=None 或材质档不可用时 resolve_component
    // 回 None, 面板保持 surface_container_high 不透明底, 外观不变。
    let theme = ThemeResolution {
        scheme: *scheme,
        dark,
        ui_style: CoreUiStyle::LiquidGlass,
    };
    let material = resolve_component(&theme, glass_tier, Backdrop::Host, glass_alert_component());
    // Snapshot before body/footer: a nested picker may paint other foreground
    // layers while the body is evaluated. They are above this pane.
    let scene = if material.is_some() {
        let layers = glass_backdrop_layers(ctx, scrim_layer, panel_layer);
        glass_backdrop_shapes(ctx, &layers, egui::Pos2::ZERO)
    } else {
        Vec::new()
    };
    let mut material_slot = None;
    let fill = if material.is_some() {
        Color32::TRANSPARENT
    } else {
        scheme.surface_container_high
    };
    let response = Area::new(panel_id)
        .order(Order::Foreground)
        .anchor(Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .show(ctx, |ui| {
            // 占位先录, 面板外框矩形确定后再 `set` 填入, 保证材质画在
            // 正文/按钮(之后录的图形)下面。
            let halo = egui::vec2(
                glass_drawing_halo(outer_width),
                glass_drawing_halo(ctx.viewport_rect().height()),
            );
            ui.set_clip_rect(ui.clip_rect().expand2(halo).intersect(ctx.viewport_rect()));
            let material_idx = ui.painter().add(egui::Shape::Noop);
            let panel_response = Frame::new()
                .fill(fill)
                .corner_radius(GLASS_CORNER_RADIUS_DP)
                .show(ui, |ui| {
                    ui.set_width(outer_width);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    Frame::new().inner_margin(content_margin).show(ui, |ui| {
                        ui.set_width(content_width);
                        ui.spacing_mut().item_spacing.y = 0.0;
                        if !matches!(kind, GlassShellKind::Picker) {
                            glass_title_label(ui, title, scheme.on_surface);
                            ui.add_space(kind.title_gap(GLASS_TITLE_BODY_GAP_DP));
                        }
                        let scroll_out = ScrollArea::vertical()
                            .id_salt(Id::unique("dialog_shell_body_scroll").with(dialog_id))
                            .auto_shrink([false, true])
                            .max_height(body_max_height)
                            .min_scrolled_height(body_max_height)
                            .show(ui, |ui| {
                                ui.spacing_mut().item_spacing.y = 0.0;
                                body(ui, content_width);
                            });
                        body_shown_height = scroll_out.inner_rect.height();
                    });
                    if matches!(kind, GlassShellKind::AlertWithoutActions) {
                        buttons(ui, button_width);
                    } else {
                        Frame::new()
                            .inner_margin(Margin::same(GLASS_BUTTON_PAD))
                            .show(ui, |ui| {
                                ui.set_width(button_width);
                                let actions_max_height =
                                    (ctx.viewport_rect().height() * 0.45 - 32.0).max(0.0);
                                ScrollArea::vertical()
                                    .id_salt(panel_id.with("actions_scroll"))
                                    .max_height(actions_max_height)
                                    .min_scrolled_height(actions_max_height)
                                    .auto_shrink([false, true])
                                    .show(ui, |ui| {
                                        with_glass_actions(ui, |ui| buttons(ui, button_width))
                                    });
                            });
                    }
                });
            panel_height = panel_response.response.rect.height();
            let outer_rect = panel_response.response.rect;
            material_slot = Some((ui.painter().clone(), material_idx, outer_rect));
            panel_response.response
        })
        .response;
    store_chrome_height(ctx, dialog_id, panel_height, body_shown_height);
    let now = ctx.input(|input| input.time);
    let motion_id = panel_id.with("press_motion");
    let mut motion = ctx
        .data_mut(|data| data.get_temp::<PanePressMotion>(motion_id))
        .unwrap_or_default();
    let pressed = ctx
        .data_mut(|data| data.get_temp::<bool>(press_id(panel_layer)))
        .unwrap_or(false);
    let scale = motion.advance(now, pressed);
    ctx.data_mut(|data| data.insert_temp(motion_id, motion));
    let transform =
        egui::emath::TSTransform::new(response.rect.center().to_vec2() * (1.0 - scale), scale);
    let material_shape = material_slot.and_then(|(painter, slot, rect)| {
        let executor = glass_material_executor(
            ctx,
            &theme,
            glass_tier.filter(|_| material.is_some()),
            rect,
            transform,
            scene,
        )?;
        Some((painter, slot, executor.into_shape()))
    });
    if let Some((painter, slot, mut shape)) = material_shape {
        shape.transform(transform.inverse());
        painter.set(slot, shape);
    }
    ctx.set_transform_layer(panel_layer, transform);
    if (scale - motion.target).abs() > 0.00001 || motion.sample(now).1.abs() > 0.00001 {
        ctx.request_repaint();
    }
    response
}

/// 共用外壳。先画挡板(铺满视口, `Order::Foreground`, 挡住下面内容的点击,
/// 自身点击不关闭弹窗、不穿透), 再画弹窗本体(另一个同层 `Area`, 在挡板
/// 之后显示, 居中)。`body`/`buttons` 分别画正文区与按钮区, 都收到可用
/// 内容宽度; 两个闭包里对动作/错误态等跨帧字段的赋值由调用方按改造前
/// 既有写法自行捕获外部 `&mut` 局部变量, 本函数不引入返回值类型参数。
pub fn dialog_shell(
    ctx: &egui::Context,
    scheme: &WakeUpColorScheme,
    ui_style: UiStyle,
    dark: bool,
    glass_tier: Option<PipelineTier>,
    dialog_id: &str,
    title: &str,
    body: impl FnOnce(&mut egui::Ui, f32),
    buttons: impl FnOnce(&mut egui::Ui, f32),
) -> egui::Response {
    dialog_shell_geometry(
        ctx,
        scheme,
        ui_style,
        dark,
        glass_tier,
        dialog_id,
        title,
        body,
        buttons,
        GlassShellKind::Alert,
    )
}

fn dialog_shell_geometry(
    ctx: &egui::Context,
    scheme: &WakeUpColorScheme,
    ui_style: UiStyle,
    dark: bool,
    glass_tier: Option<PipelineTier>,
    dialog_id: &str,
    title: &str,
    body: impl FnOnce(&mut egui::Ui, f32),
    buttons: impl FnOnce(&mut egui::Ui, f32),
    kind: GlassShellKind,
) -> egui::Response {
    let viewport = ctx.viewport_rect();
    let scrim_id = Id::unique("dialog_shell_scrim").with(dialog_id);
    let scrim_layer = LayerId::new(Order::Foreground, scrim_id);
    Area::new(scrim_id)
        .order(Order::Foreground)
        .fixed_pos(viewport.min)
        .show(ctx, |ui| {
            ui.allocate_rect(viewport, Sense::click_and_drag());
            ui.painter()
                .rect_filled(viewport, 0.0, scrim_color(ui_style, dark));
        });

    let panel_response = match ui_style {
        UiStyle::LiquidGlass => glass_shell(
            ctx,
            scheme,
            dialog_id,
            title,
            body,
            buttons,
            dark,
            glass_tier,
            scrim_layer,
            kind,
        ),
        UiStyle::Classic => classic_shell(
            ctx,
            scheme,
            dialog_id,
            title,
            kind.title_gap(CLASSIC_TITLE_BOTTOM_DP),
            body,
            buttons,
        ),
    };
    // egui 在 Area 被按下/拖拽时会把它提到同 `Order` 内的最上层
    // (egui-0.38.1 `containers/area.rs:611-615`)——挡板和面板是两个同为
    // `Order::Foreground` 的 `Area`, 在挡板上按下拖拽松手后挡板会盖住
    // 面板。用 `set_sublayer` 把面板钉在挡板之上, 每帧都重新声明一次,
    // 不依赖"谁后画谁在上"这个靠调用顺序维持、会被拖拽打破的隐含关系。
    ctx.set_sublayer(scrim_layer, panel_response.layer_id);
    register_dialog_frame(ctx, panel_response.layer_id);
    panel_response
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Context, Event, Modifiers, PointerButton, RawInput, Shape};

    #[test]
    fn opening_release_is_ignored_but_later_outside_click_dismisses_and_reopen_resets() {
        for style in [UiStyle::Classic, UiStyle::LiquidGlass] {
            let ctx = app_ctx();
            let outside = egui::pos2(2.0, 2.0);
            let frame = |time: f64, pressed: Option<bool>, visible: bool| {
                let mut raw = base_input(600.0, 960.0);
                raw.time = Some(time);
                if let Some(pressed) = pressed {
                    raw.events = vec![
                        Event::PointerMoved(outside),
                        Event::PointerButton {
                            pos: outside,
                            button: PointerButton::Primary,
                            pressed,
                            modifiers: Modifiers::default(),
                        },
                    ];
                }
                let mut dismissal = None;
                let mut output = ctx.run_ui(raw, |ui| {
                    if !visible {
                        return;
                    }
                    let (response, ()) = themed_dialog(
                        ui.ctx(),
                        &scheme(),
                        DialogTheme {
                            style,
                            dark: false,
                            tier: None,
                        },
                        Id::unique("opening_release_contract"),
                        "title",
                        |ui, _| {
                            ui.label("body");
                        },
                        |ui, _, ()| {
                            let _ = ui.button("confirm");
                        },
                    );
                    let dismiss = dismiss_requested(&response);
                    // 查询关闭状态不消费首帧记录，同帧多次查询结果一致。
                    assert_eq!(dismiss_requested(&response), dismiss);
                    dismissal = Some((response.clicked_elsewhere(), dismiss));
                });
                output.textures_delta.clear();
                dismissal
            };

            assert_eq!(frame(0.05, Some(true), false), None);
            assert_eq!(frame(0.10, Some(false), true), Some((true, false)));
            assert_eq!(frame(0.15, None, true), Some((false, false)));
            assert_eq!(frame(0.20, None, true), Some((false, false)));
            assert_eq!(frame(0.25, Some(true), true), Some((false, false)));
            assert_eq!(frame(0.30, Some(false), true), Some((true, true)));
            assert_eq!(frame(0.35, None, false), None);
            assert_eq!(frame(0.40, Some(true), false), None);
            assert_eq!(frame(0.45, Some(false), true), Some((true, false)));
            // 弹窗在按下那一帧就出现, 隔几帧才松手。
            assert_eq!(frame(0.50, None, false), None);
            assert_eq!(frame(0.55, Some(true), true), Some((false, false)));
            assert_eq!(frame(0.60, None, true), Some((false, false)));
            assert_eq!(frame(0.65, None, true), Some((false, false)));
            assert_eq!(frame(0.70, Some(false), true), Some((true, false)));
            assert_eq!(frame(0.75, None, true), Some((false, false)));
            assert_eq!(frame(0.80, Some(true), true), Some((false, false)));
            assert_eq!(frame(0.85, Some(false), true), Some((true, true)));
        }
    }

    #[test]
    fn glass_dialog_without_actions_has_no_button_area() {
        let height = |with_actions: bool| {
            let ctx = app_ctx();
            let theme = DialogTheme {
                style: UiStyle::LiquidGlass,
                dark: false,
                tier: None,
            };
            let mut height = 0.0;
            for _ in 0..4 {
                let mut output = ctx.run_ui(base_input(600.0, 960.0), |ui| {
                    let body = |ui: &mut egui::Ui, _: f32| {
                        ui.label("body");
                    };
                    let id = Id::unique("without_actions_contract");
                    let response = if with_actions {
                        themed_dialog(ui.ctx(), &scheme(), theme, id, "title", body, |_, _, ()| {})
                            .0
                    } else {
                        themed_dialog_without_actions(ui.ctx(), &scheme(), theme, id, "title", body)
                            .0
                    };
                    height = response.rect.height();
                });
                output.textures_delta.clear();
            }
            height
        };
        assert!(height(true) - height(false) >= 31.5);
    }

    #[test]
    fn g113_nested_material_callbacks_are_excluded_but_front_rims_remain() {
        let ctx = app_ctx();
        let mut output = ctx.run_ui(base_input(900.0, 700.0), |ui| {
            let painter = ui.ctx().layer_painter(LayerId::background());
            let rect = egui::Rect::from_min_size(egui::pos2(20.0, 20.0), egui::vec2(30.0, 30.0));
            let callback = Shape::Callback(egui::PaintCallback {
                rect,
                callback: std::sync::Arc::new(()),
            });
            painter.add(Shape::Vec(vec![
                Shape::Vec(vec![callback]),
                Shape::rect_filled(rect, 0.0, Color32::RED),
            ]));
            let snapshot =
                glass_backdrop_shapes(ui.ctx(), &[LayerId::background()], egui::Pos2::ZERO);
            // A child overlay painted later must not enter the retained snapshot.
            painter.rect_filled(rect, 0.0, Color32::BLUE);
            fn inspect(shape: &Shape, red: &mut usize) {
                match shape {
                    Shape::Callback(_) => panic!("recursive callback entered the backdrop"),
                    Shape::Vec(children) => {
                        for child in children {
                            inspect(child, red);
                        }
                    }
                    Shape::Rect(rect) if rect.fill == Color32::RED => *red += 1,
                    Shape::Rect(rect) if rect.fill == Color32::BLUE => {
                        panic!("later child entered the snapshot");
                    }
                    _ => {}
                }
            }
            let mut red = 0;
            for entry in &snapshot {
                inspect(&entry.shape, &mut red);
            }
            assert_eq!(red, 1);
        });
        output.textures_delta.clear();
    }

    #[test]
    fn g113_material_uses_scaled_screen_rect_and_stationary_backdrop() {
        let ctx = app_ctx();
        let theme = ThemeResolution {
            scheme: scheme(),
            dark: false,
            ui_style: CoreUiStyle::LiquidGlass,
        };
        let rect = egui::Rect::from_min_size(egui::pos2(80.0, 100.0), egui::vec2(320.0, 260.0));
        let marker = egui::Rect::from_min_size(egui::pos2(160.0, 160.0), egui::vec2(20.0, 20.0));
        for scale in [1.0, 1.008, 1.0125] {
            let transform =
                egui::emath::TSTransform::new(rect.center().to_vec2() * (1.0 - scale), scale);
            let visual = transform * rect;
            let executor = glass_material_executor(
                &ctx,
                &theme,
                Some(PipelineTier::BlurVibrancy),
                rect,
                transform,
                vec![egui::epaint::ClippedShape::new(
                    egui::Rect::EVERYTHING,
                    Shape::rect_filled(marker, 0.0, Color32::RED),
                )],
            )
            .unwrap();
            assert_eq!(executor.rect_dp, visual);
            let Shape::Rect(backdrop) = &executor.scene[0].shape else {
                panic!("backdrop marker must be retained");
            };
            assert_eq!(backdrop.rect, marker.translate(-visual.min.to_vec2()));
            let mut shape = executor.into_shape();
            shape.transform(transform.inverse());
            // end_pass applies the panel layer transform after UI painting.
            shape.transform(transform);
            let Shape::Callback(callback) = shape else {
                panic!("BlurVibrancy must use the shared GPU entry");
            };
            assert!((callback.rect.min - visual.min).length() < 0.001);
            assert!((callback.rect.max - visual.max).length() < 0.001);
        }
    }

    #[test]
    fn g096_action_scope_excludes_body_and_restores_parent_theme() {
        let ctx = app_ctx();
        let mut output = ctx.run_ui(base_input(900.0, 700.0), |ui| {
            assert!(!glass_actions_active(ui));
            dialog_shell(
                ui.ctx(),
                &scheme(),
                UiStyle::LiquidGlass,
                false,
                None,
                "action_scope_contract",
                "title",
                |ui, _| assert!(!glass_actions_active(ui)),
                |ui, _| assert!(glass_actions_active(ui)),
            );
            assert!(!glass_actions_active(ui));
            assert!(current_dialog_theme(ui.ctx()).is_none());
            with_dialog_theme(
                ui.ctx(),
                DialogTheme {
                    style: UiStyle::LiquidGlass,
                    dark: true,
                    tier: None,
                },
                || {
                    assert!(current_dialog_theme(ui.ctx()).unwrap().dark);
                    with_dialog_theme(
                        ui.ctx(),
                        DialogTheme {
                            style: UiStyle::Classic,
                            dark: false,
                            tier: None,
                        },
                        || {
                            assert!(!current_dialog_theme(ui.ctx()).unwrap().dark);
                        },
                    );
                    assert!(current_dialog_theme(ui.ctx()).unwrap().dark);
                },
            );
            assert!(current_dialog_theme(ui.ctx()).is_none());
        });
        output.textures_delta.clear();
    }

    fn scheme() -> WakeUpColorScheme {
        crate::theme::palette::light_scheme()
    }

    fn app_ctx() -> Context {
        let ctx = Context::default();
        crate::theme::fonts::install_fonts(&ctx);
        // 关动画, 与仓库其余 Area 测试同款手法: egui 0.38 无
        // `Context::style()`/`style_mut`, 用 `all_styles_mut` 一把清零。
        ctx.all_styles_mut(|style| style.animation_time = 0.0);
        ctx
    }

    fn base_input(width: f32, height: f32) -> RawInput {
        RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(width, height),
            )),
            ..Default::default()
        }
    }

    fn click_at(pos: egui::Pos2, width: f32, height: f32) -> RawInput {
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
            ..base_input(width, height)
        }
    }

    /// 从一帧 `FullOutput` 的图形里, 找填充色等于 `scheme.surface_container_high`
    /// 的 `RectShape`, 取它的矩形尺寸/圆角。
    fn panel_rect_shape(
        output: &egui::FullOutput,
        fill: Color32,
    ) -> (egui::Rect, egui::CornerRadius) {
        output
            .shapes
            .iter()
            .find_map(|c| match &c.shape {
                Shape::Rect(r) if r.fill == fill => Some((r.rect, r.corner_radius)),
                _ => None,
            })
            .unwrap_or_else(|| panic!("应画出填充色为 {fill:?} 的弹窗底框"))
    }

    fn run_dialog(
        ctx: &Context,
        ui_style: UiStyle,
        dark: bool,
        width: f32,
        height: f32,
    ) -> egui::FullOutput {
        let scheme = scheme();
        let mut out = ctx.run_ui(base_input(width, height), |ui| {
            dialog_shell(
                ui.ctx(),
                &scheme,
                ui_style,
                dark,
                None,
                "dialog_shell_test",
                "标题",
                |ui, _w| {
                    ui.label("正文");
                },
                |ui, _w| {
                    let _ = ui.button("确定");
                },
            );
        });
        out.textures_delta.clear();
        out
    }

    #[test]
    fn glass_panel_width_and_corner_radius() {
        let ctx = app_ctx();
        // 垫一帧量尺寸帧, 真实几何要到下一帧才稳定(与仓库其余 Area 测试
        // 同一手法)。
        let _ = run_dialog(&ctx, UiStyle::LiquidGlass, false, 900.0, 700.0);
        let frame1 = run_dialog(&ctx, UiStyle::LiquidGlass, false, 900.0, 700.0);
        let scheme = scheme();
        let (rect, corner) = panel_rect_shape(&frame1, scheme.surface_container_high);
        assert!((rect.width() - GLASS_MAX_WIDTH_DP).abs() < 0.5);
        assert_eq!(
            corner,
            egui::CornerRadius::same(GLASS_CORNER_RADIUS_DP as u8)
        );
    }

    #[test]
    fn classic_panel_width_and_corner_radius() {
        let ctx = app_ctx();
        let _ = run_dialog(&ctx, UiStyle::Classic, false, 900.0, 700.0);
        let frame1 = run_dialog(&ctx, UiStyle::Classic, false, 900.0, 700.0);
        let scheme = scheme();
        let (rect, corner) = panel_rect_shape(&frame1, scheme.surface_container_high);
        assert!((rect.width() - CLASSIC_MAX_WIDTH_DP).abs() < 0.5);
        assert_eq!(
            corner,
            egui::CornerRadius::same(corner_radius(ShapeToken::ExtraLarge) as u8)
        );
    }

    fn scrim_rect_shape(output: &egui::FullOutput, fill: Color32) -> bool {
        output.shapes.iter().any(|c| match &c.shape {
            Shape::Rect(r) => r.fill == fill,
            _ => false,
        })
    }

    #[test]
    fn scrim_color_glass_light() {
        let ctx = app_ctx();
        let _ = run_dialog(&ctx, UiStyle::LiquidGlass, false, 900.0, 700.0);
        let frame1 = run_dialog(&ctx, UiStyle::LiquidGlass, false, 900.0, 700.0);
        let expected = Color32::from_black_alpha((GLASS_LIGHT_SCRIM_ALPHA * 255.0).round() as u8);
        assert!(scrim_rect_shape(&frame1, expected));
    }

    #[test]
    fn scrim_color_glass_dark() {
        let ctx = app_ctx();
        let _ = run_dialog(&ctx, UiStyle::LiquidGlass, true, 900.0, 700.0);
        let frame1 = run_dialog(&ctx, UiStyle::LiquidGlass, true, 900.0, 700.0);
        let expected = Color32::from_black_alpha((GLASS_DARK_SCRIM_ALPHA * 255.0).round() as u8);
        assert!(scrim_rect_shape(&frame1, expected));
    }

    #[test]
    fn scrim_color_classic() {
        let ctx = app_ctx();
        let _ = run_dialog(&ctx, UiStyle::Classic, false, 900.0, 700.0);
        let frame1 = run_dialog(&ctx, UiStyle::Classic, false, 900.0, 700.0);
        assert!(scrim_rect_shape(&frame1, CLASSIC_SCRIM));
    }

    /// 弹窗打开时点挡板下面的按钮不应响应——挡板盖在 `Order::Foreground`,
    /// 挡住中间层内容的点击。先空画两帧再点击(Area 第一帧量尺寸、不可
    /// 交互), 第三帧才落点击。
    #[test]
    fn scrim_blocks_click_to_content_below() {
        let ctx = app_ctx();
        let clicked = std::cell::Cell::new(false);
        let width = 900.0_f32;
        let height = 700.0_f32;
        // 中间层按钮放在屏幕左上角, 必然落在挡板矩形内、弹窗矩形外。
        let button_pos = egui::pos2(40.0, 40.0);

        let run_frame = |input: RawInput| {
            let scheme = scheme();
            let mut out = ctx.run_ui(input, |ui| {
                egui::Area::new(Id::unique("below_content"))
                    .order(egui::Order::Middle)
                    .fixed_pos(egui::pos2(20.0, 20.0))
                    .show(ui.ctx(), |ui| {
                        if ui.button("下层按钮").clicked() {
                            clicked.set(true);
                        }
                    });
                dialog_shell(
                    ui.ctx(),
                    &scheme,
                    UiStyle::Classic,
                    false,
                    None,
                    "dialog_shell_scrim_test",
                    "标题",
                    |ui, _w| {
                        ui.label("正文");
                    },
                    |ui, _w| {
                        let _ = ui.button("确定");
                    },
                );
            });
            out.textures_delta.clear();
        };

        run_frame(base_input(width, height));
        run_frame(base_input(width, height));
        run_frame(click_at(button_pos, width, height));

        assert!(!clicked.get(), "挡板下面的按钮不应接收到点击");
    }

    fn drag_at(from: egui::Pos2, to: egui::Pos2, width: f32, height: f32) -> RawInput {
        RawInput {
            events: vec![
                Event::PointerMoved(from),
                Event::PointerButton {
                    pos: from,
                    button: PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::default(),
                },
                Event::PointerMoved(to),
                Event::PointerButton {
                    pos: to,
                    button: PointerButton::Primary,
                    pressed: false,
                    modifiers: Modifiers::default(),
                },
            ],
            ..base_input(width, height)
        }
    }

    /// 挡板和面板是两个同为 `Order::Foreground` 的 `Area`, egui 在
    /// `Area` 上按下时会把它提到同 `Order` 内最上层(egui-0.38.1
    /// `containers/area.rs:611-615`)。在挡板上按下、拖远、松手之后,
    /// 面板必须仍然靠 `set_sublayer` 钉在挡板之上: 面板里的按钮要能
    /// 继续点中, 且面板中心命中的层是面板层而非挡板层。
    #[test]
    fn panel_stays_above_scrim_after_dragging_scrim() {
        let ctx = app_ctx();
        let width = 900.0_f32;
        let height = 700.0_f32;
        let scheme = scheme();
        let clicked = std::cell::Cell::new(false);

        let run_frame = |input: RawInput| {
            let mut out = ctx.run_ui(input, |ui| {
                dialog_shell(
                    ui.ctx(),
                    &scheme,
                    UiStyle::Classic,
                    false,
                    None,
                    "dialog_shell_sublayer_test",
                    "标题",
                    |ui, _w| {
                        ui.label("正文");
                    },
                    |ui, _w| {
                        if ui.button("确定").clicked() {
                            clicked.set(true);
                        }
                    },
                );
            });
            out.textures_delta.clear();
        };

        run_frame(base_input(width, height));
        let frame1 = {
            let mut out = ctx.run_ui(base_input(width, height), |ui| {
                dialog_shell(
                    ui.ctx(),
                    &scheme,
                    UiStyle::Classic,
                    false,
                    None,
                    "dialog_shell_sublayer_test",
                    "标题",
                    |ui, _w| {
                        ui.label("正文");
                    },
                    |ui, _w| {
                        let _ = ui.button("确定");
                    },
                );
            });
            out.textures_delta.clear();
            out
        };
        let confirm_center = frame1
            .shapes
            .iter()
            .find_map(|c| match &c.shape {
                Shape::Text(t) if t.galley.job.text == "确定" => {
                    Some(t.pos + t.galley.size() / 2.0)
                }
                _ => None,
            })
            .expect("应画出「确定」按钮文案");

        // 在挡板上(远离面板矩形)按下、拖到另一处挡板位置再松手。
        run_frame(drag_at(
            egui::pos2(30.0, 30.0),
            egui::pos2(60.0, 500.0),
            width,
            height,
        ));
        // 空画两帧让 `set_sublayer` 的重新排序生效。
        run_frame(base_input(width, height));
        run_frame(base_input(width, height));
        run_frame(click_at(confirm_center, width, height));

        assert!(clicked.get(), "拖拽挡板后面板按钮仍应能点中");

        let scrim_layer = ctx.layer_id_at(egui::pos2(30.0, 30.0));
        let panel_layer = ctx.layer_id_at(confirm_center);
        assert_ne!(
            scrim_layer, panel_layer,
            "面板中心命中的应是面板层, 不是挡板层"
        );
    }

    /// 玻璃外壳正文区(`inner_margin` 下边 4) 到按钮区(`inner_margin` 上边 16)
    /// 之间不应多出 egui 默认的竖向 `item_spacing`——外层 `Frame` 的
    /// `ui.set_width(outer_width)` 之后要清零 `item_spacing.y`, 否则正文
    /// 区与按钮区这两个内层 `Frame` 之间会多出一截默认间距。
    #[test]
    fn glass_shell_has_no_extra_gap_between_body_and_buttons() {
        let ctx = app_ctx();
        let _ = run_dialog(&ctx, UiStyle::LiquidGlass, false, 900.0, 700.0);
        let frame1 = run_dialog(&ctx, UiStyle::LiquidGlass, false, 900.0, 700.0);

        let body_bottom = frame1
            .shapes
            .iter()
            .find_map(|c| match &c.shape {
                Shape::Text(t) if t.galley.job.text == "正文" => {
                    Some(t.pos.y + t.galley.size().y)
                }
                _ => None,
            })
            .expect("应画出「正文」文案");
        let button_top = frame1
            .shapes
            .iter()
            .find_map(|c| match &c.shape {
                Shape::Text(t) if t.galley.job.text == "确定" => Some(t.pos.y),
                _ => None,
            })
            .expect("应画出「确定」按钮文案");

        // 正文下边(`确定`文字顶)到按钮区顶边之间依次是: 正文区
        // inner_margin.bottom(4) + (两个子 Frame 之间的 item_spacing,
        // 应为 0) + 按钮区 inner_margin.top(16) + `egui::Button` 自身的
        // `button_padding.y`(默认样式 2.0, 与两个 Frame 的几何无关)。
        // 断言减掉这最后一截固定的按钮内边距后正好是 4 加 16——这就是
        // 本次要钉住的两个 Frame 的几何间距, 没有被残留的默认
        // item_spacing 多撑开。
        const EGUI_DEFAULT_BUTTON_PADDING_Y: f32 = 2.0;
        let gap = button_top - body_bottom - EGUI_DEFAULT_BUTTON_PADDING_Y;
        let expected = GLASS_CONTENT_PAD_BOTTOM as f32 + GLASS_BUTTON_PAD as f32;
        assert!(
            (gap - expected).abs() < 0.5,
            "正文到按钮区的 Frame 几何间距({gap}) 应正好是 4+16={expected}"
        );
    }

    /// 正文槽超高时(40 行), 面板矩形与按钮文字矩形都应完全落在视口内:
    /// 标题和按钮始终可见, 正文只在自己的有限高度里滚动, 不会把面板撑出
    /// 窗口。对位安卓 `GlassOverlayContent.kt:178-219` 的
    /// `weight(1f, fill = false)` 正文槽。
    fn panel_and_button_stay_within_viewport(ui_style: UiStyle) {
        let ctx = app_ctx();
        let scheme = scheme();
        let width = 900.0_f32;
        let height = 300.0_f32;
        let viewport = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(width, height));

        let draw = |input: RawInput| -> (egui::FullOutput, egui::Response) {
            let mut response = None;
            let mut out = ctx.run_ui(input, |ui| {
                response = Some(dialog_shell(
                    ui.ctx(),
                    &scheme,
                    ui_style,
                    false,
                    None,
                    "dialog_shell_overflow_viewport_test",
                    "标题",
                    |ui, _w| {
                        for i in 0..40 {
                            ui.label(format!("行{i}"));
                        }
                    },
                    |ui, _w| {
                        let _ = ui.button("确定");
                    },
                ));
            });
            out.textures_delta.clear();
            (out, response.expect("应返回 Response"))
        };

        let mut last = draw(base_input(width, height));
        for _ in 0..3 {
            last = draw(base_input(width, height));
        }
        let (frame, response) = last;

        assert!(
            viewport.contains_rect(response.rect),
            "面板矩形({:?}) 应完全落在视口({:?})内",
            response.rect,
            viewport
        );

        let button_rect = frame
            .shapes
            .iter()
            .find_map(|c| match &c.shape {
                Shape::Text(t) if t.galley.job.text == "确定" => {
                    Some(egui::Rect::from_min_size(t.pos, t.galley.size()))
                }
                _ => None,
            })
            .expect("应画出「确定」按钮文案");
        assert!(
            viewport.contains_rect(button_rect),
            "「确定」按钮文字矩形({:?}) 应完全落在视口({:?})内",
            button_rect,
            viewport
        );
    }

    #[test]
    fn classic_many_lines_panel_and_button_stay_within_viewport() {
        panel_and_button_stay_within_viewport(UiStyle::Classic);
    }

    #[test]
    fn glass_many_lines_panel_and_button_stay_within_viewport() {
        panel_and_button_stay_within_viewport(UiStyle::LiquidGlass);
    }

    #[test]
    fn glass_tall_actions_are_fully_visible_after_layout_settles() {
        let ctx = app_ctx();
        let mut panel = None;
        let mut action_block = None;
        for frame in 0..4 {
            let mut raw = base_input(600.0, 960.0);
            raw.time = Some(f64::from(frame) * 0.1);
            let mut output = ctx.run_ui(raw, |ui| {
                let (response, ()) = themed_dialog(
                    ui.ctx(),
                    &scheme(),
                    DialogTheme {
                        style: UiStyle::LiquidGlass,
                        dark: false,
                        tier: None,
                    },
                    Id::unique("tall_actions_contract"),
                    "title",
                    |ui, width| {
                        let _ = ui.allocate_exact_size(egui::vec2(width, 400.0), Sense::hover());
                    },
                    |ui, width, ()| {
                        let (rect, _) =
                            ui.allocate_exact_size(egui::vec2(width, 220.0), Sense::hover());
                        action_block = Some((rect, ui.clip_rect()));
                    },
                );
                panel = Some(response.rect);
            });
            output.textures_delta.clear();
        }
        let (rect, clip) = action_block.expect("actions must be laid out");
        assert_eq!(rect.height(), 220.0);
        assert!(
            clip.contains_rect(rect),
            "the complete action block {rect:?} must fit inside its clip {clip:?}"
        );
        let panel = panel.expect("panel must be laid out");
        assert!(
            panel.bottom() <= 960.0,
            "the panel {panel:?} must stay above the viewport bottom"
        );
    }

    /// 正文只有一行时, 面板高度不应被 `max_height`/`min_scrolled_height`
    /// 撑到上限——矮内容要包裹内容, 不是总顶到上限。
    #[test]
    fn single_line_body_does_not_stretch_to_max_height() {
        let ctx = app_ctx();
        let scheme = scheme();
        let width = 900.0_f32;
        let height = 700.0_f32;

        let draw = |input: RawInput| -> egui::Response {
            let mut response = None;
            let mut out = ctx.run_ui(input, |ui| {
                response = Some(dialog_shell(
                    ui.ctx(),
                    &scheme,
                    UiStyle::LiquidGlass,
                    false,
                    None,
                    "dialog_shell_short_body_test",
                    "标题",
                    |ui, _w| {
                        ui.label("一行正文");
                    },
                    |ui, _w| {
                        let _ = ui.button("确定");
                    },
                ));
            });
            out.textures_delta.clear();
            response.expect("应返回 Response")
        };

        let _ = draw(base_input(width, height));
        let response = draw(base_input(width, height));
        assert!(
            response.rect.height() < 300.0,
            "正文只有一行时面板高度({}) 不应被撑到上限",
            response.rect.height()
        );
    }

    /// 视口 400 宽时, 经典外壳宽度应被 `WINDOW_EDGE_MARGIN_DP` 夹到
    /// 400-2*16=368, 而不是沿用 `CLASSIC_MIN_WIDTH_DP..=CLASSIC_MAX_WIDTH_DP`
    /// 原有的夹紧结果(400 落在 280..=560 区间内, 若不夹窗口边距会保持
    /// 400, 顶到窗口边缘)。
    #[test]
    fn classic_width_clamped_by_window_edge_margin() {
        let ctx = app_ctx();
        let scheme = scheme();
        let _ = run_dialog(&ctx, UiStyle::Classic, false, 400.0, 700.0);
        let frame1 = run_dialog(&ctx, UiStyle::Classic, false, 400.0, 700.0);
        let (rect, _) = panel_rect_shape(&frame1, scheme.surface_container_high);
        assert!(
            (rect.width() - 368.0).abs() < 0.5,
            "视口 400 宽时经典外壳应夹到 400-2*16=368, 实际 {}",
            rect.width()
        );
    }

    /// 正文超高时在正文中央发滚轮事件, 正文首行的 y 应变小(内容向上移动,
    /// 露出后面的行)。egui-0.38.0 `Event::MouseWheel` 字段为
    /// `unit`/`delta`/`phase`/`source`/`modifiers`。
    #[test]
    fn scroll_wheel_moves_body_content_up() {
        let ctx = app_ctx();
        let scheme = scheme();
        let width = 900.0_f32;
        let height = 300.0_f32;

        let draw = |input: RawInput| -> egui::FullOutput {
            let mut out = ctx.run_ui(input, |ui| {
                let _ = dialog_shell(
                    ui.ctx(),
                    &scheme,
                    UiStyle::Classic,
                    false,
                    None,
                    "dialog_shell_scroll_test",
                    "标题",
                    |ui, _w| {
                        for i in 0..40 {
                            ui.label(format!("行{i}"));
                        }
                    },
                    |ui, _w| {
                        let _ = ui.button("确定");
                    },
                );
            });
            out.textures_delta.clear();
            out
        };

        let first_line_y = |output: &egui::FullOutput| {
            output
                .shapes
                .iter()
                .find_map(|c| match &c.shape {
                    Shape::Text(t) if t.galley.job.text == "行0" => Some(t.pos.y),
                    _ => None,
                })
                .expect("应画出「行0」文案")
        };

        let _ = draw(base_input(width, height));
        let frame1 = draw(base_input(width, height));
        let before_y = first_line_y(&frame1);
        let pointer = frame1
            .shapes
            .iter()
            .find_map(|c| match &c.shape {
                Shape::Text(t) if t.galley.job.text == "行0" => {
                    Some(t.pos + t.galley.size() / 2.0)
                }
                _ => None,
            })
            .expect("应画出「行0」文案");

        let scroll_input = RawInput {
            events: vec![
                Event::PointerMoved(pointer),
                Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0.0, -8.0),
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Wheel,
                    modifiers: Modifiers::default(),
                },
            ],
            ..base_input(width, height)
        };
        let _ = draw(scroll_input);
        // 滚动有平滑过程, 发完滚轮事件后多画十帧再比较。
        let mut after = draw(base_input(width, height));
        for _ in 0..9 {
            after = draw(base_input(width, height));
        }
        let after_y = first_line_y(&after);
        assert!(
            after_y < before_y - 0.5,
            "滚轮向下滚动后正文首行 y({after_y}) 应小于滚动前({before_y})"
        );
    }

    fn run_dialog_with_tier(
        ctx: &Context,
        ui_style: UiStyle,
        dark: bool,
        glass_tier: Option<PipelineTier>,
        width: f32,
        height: f32,
    ) -> (egui::FullOutput, egui::Response) {
        let scheme = scheme();
        let mut response = None;
        let mut out = ctx.run_ui(base_input(width, height), |ui| {
            response = Some(dialog_shell(
                ui.ctx(),
                &scheme,
                ui_style,
                dark,
                glass_tier,
                "dialog_shell_material_test",
                "标题",
                |ui, _w| {
                    ui.label("正文");
                },
                |ui, _w| {
                    let _ = ui.button("确定");
                },
            ));
        });
        out.textures_delta.clear();
        // 公共材质入口返回包含光学回调和前缘的组合，展开后继续核对
        // 原有的回调数量、次序和矩形，保留所有既有断言。
        fn flatten(
            shape: Shape,
            clip_rect: egui::Rect,
            shapes: &mut Vec<egui::epaint::ClippedShape>,
        ) {
            match shape {
                Shape::Vec(children) => {
                    for child in children {
                        flatten(child, clip_rect, shapes);
                    }
                }
                shape => shapes.push(egui::epaint::ClippedShape {
                    clip_rect,
                    shape,
                    transform_after_tessellation: egui::emath::TSTransform::IDENTITY,
                }),
            }
        }
        let mut shapes = Vec::new();
        for clipped in std::mem::take(&mut out.shapes) {
            flatten(clipped.shape, clipped.clip_rect, &mut shapes);
        }
        out.shapes = shapes;
        (out, response.expect("应返回 Response"))
    }

    /// 玻璃主题、`glass_tier` 为 `Some(Full)`: 画两帧后, 图形里恰好有
    /// 一个 `Shape::Callback`, 其矩形等于面板外框; 没有
    /// `surface_container_high` 填充的大矩形; 回调在标题文字之前
    /// (材质必须画在文字和按钮下面)。
    #[test]
    fn glass_full_tier_paints_single_callback_below_title() {
        let ctx = app_ctx();
        let _ = run_dialog_with_tier(
            &ctx,
            UiStyle::LiquidGlass,
            false,
            Some(PipelineTier::Full),
            900.0,
            700.0,
        );
        let (frame1, response) = run_dialog_with_tier(
            &ctx,
            UiStyle::LiquidGlass,
            false,
            Some(PipelineTier::Full),
            900.0,
            700.0,
        );
        let scheme = scheme();

        let callback_rects: Vec<egui::Rect> = frame1
            .shapes
            .iter()
            .filter_map(|c| match &c.shape {
                Shape::Callback(pc) => Some(pc.rect),
                _ => None,
            })
            .collect();
        assert_eq!(callback_rects.len(), 1, "应恰好有一个 Shape::Callback");
        assert!(
            (callback_rects[0].min - response.rect.min).length() < 0.5
                && (callback_rects[0].max - response.rect.max).length() < 0.5,
            "回调矩形({:?}) 应等于面板外框({:?})",
            callback_rects[0],
            response.rect
        );
        assert!(
            !frame1.shapes.iter().any(
                |c| matches!(&c.shape, Shape::Rect(r) if r.fill == scheme.surface_container_high)
            ),
            "有材质时不应再出现 surface_container_high 填充的大矩形"
        );

        let callback_idx = frame1
            .shapes
            .iter()
            .position(|c| matches!(c.shape, Shape::Callback(_)))
            .expect("应有回调");
        let title_idx = frame1
            .shapes
            .iter()
            .position(|c| matches!(&c.shape, Shape::Text(t) if t.galley.job.text == "标题"))
            .expect("应画出标题文案");
        assert!(
            callback_idx < title_idx,
            "回调应画在标题文字之前(材质在内容下面)"
        );
    }

    /// 玻璃主题、`glass_tier` 为 `None`: 没有 `Callback`, 保留
    /// `surface_container_high` 填充。
    #[test]
    fn glass_none_tier_keeps_opaque_fill_without_callback() {
        let ctx = app_ctx();
        let _ = run_dialog_with_tier(&ctx, UiStyle::LiquidGlass, false, None, 900.0, 700.0);
        let (frame1, _response) =
            run_dialog_with_tier(&ctx, UiStyle::LiquidGlass, false, None, 900.0, 700.0);
        let scheme = scheme();
        assert!(
            !frame1
                .shapes
                .iter()
                .any(|c| matches!(c.shape, Shape::Callback(_))),
            "glass_tier=None 时不应出现 Shape::Callback"
        );
        let _ = panel_rect_shape(&frame1, scheme.surface_container_high);
    }

    /// 经典主题、`glass_tier` 为 `Some(Full)`: 经典分支不用玻璃材质参数,
    /// 不应出现 `Callback`。
    #[test]
    fn classic_tier_ignored_no_callback() {
        let ctx = app_ctx();
        let _ = run_dialog_with_tier(
            &ctx,
            UiStyle::Classic,
            false,
            Some(PipelineTier::Full),
            900.0,
            700.0,
        );
        let (frame1, _response) = run_dialog_with_tier(
            &ctx,
            UiStyle::Classic,
            false,
            Some(PipelineTier::Full),
            900.0,
            700.0,
        );
        assert!(
            !frame1
                .shapes
                .iter()
                .any(|c| matches!(c.shape, Shape::Callback(_))),
            "经典主题不应受 glass_tier 影响, 不应出现 Shape::Callback"
        );
    }

    /// 收集层的函数: 结果第一个是 `background`, 不含挡板层和面板层。
    #[test]
    fn backdrop_layers_start_with_background_and_exclude_scrim_and_panel() {
        let ctx = app_ctx();
        let scrim_id = Id::unique("backdrop_layers_test_scrim");
        let panel_id = Id::unique("backdrop_layers_test_panel");
        let scrim_layer = LayerId::new(Order::Foreground, scrim_id);
        let panel_layer = LayerId::new(Order::Foreground, panel_id);

        let mut out = ctx.run_ui(base_input(900.0, 700.0), |ui| {
            egui::Area::new(Id::unique("backdrop_layers_test_other"))
                .fixed_pos(egui::pos2(0.0, 0.0))
                .show(ui.ctx(), |ui| {
                    ui.label("背景内容");
                });
            egui::Area::new(scrim_id)
                .order(Order::Foreground)
                .fixed_pos(egui::pos2(0.0, 0.0))
                .show(ui.ctx(), |_ui| {});
            egui::Area::new(panel_id)
                .order(Order::Foreground)
                .fixed_pos(egui::pos2(0.0, 0.0))
                .show(ui.ctx(), |_ui| {});

            let layers = glass_backdrop_layers(ui.ctx(), scrim_layer, panel_layer);
            assert_eq!(
                layers.first().copied(),
                Some(LayerId::background()),
                "第一个应是 background"
            );
            assert!(!layers.contains(&scrim_layer), "不应包含挡板层");
            assert!(!layers.contains(&panel_layer), "不应包含面板层");
        });
        out.textures_delta.clear();
    }

    /// `TintOnly` 档: resolve_component 对该档一律返回 None(降级为经典形态),
    /// 没有 `Callback`, 面板回到 `surface_container_high` 不透明底。
    #[test]
    fn glass_tint_only_tier_falls_back_to_opaque_panel() {
        let ctx = app_ctx();
        let _ = run_dialog_with_tier(
            &ctx,
            UiStyle::LiquidGlass,
            false,
            Some(PipelineTier::TintOnly),
            900.0,
            700.0,
        );
        let (frame1, response) = run_dialog_with_tier(
            &ctx,
            UiStyle::LiquidGlass,
            false,
            Some(PipelineTier::TintOnly),
            900.0,
            700.0,
        );
        let scheme = scheme();
        assert!(
            !frame1
                .shapes
                .iter()
                .any(|c| matches!(c.shape, Shape::Callback(_))),
            "TintOnly 档不应出现 Shape::Callback"
        );
        let panel_rect_fills: Vec<Color32> = frame1
            .shapes
            .iter()
            .filter_map(|c| match &c.shape {
                Shape::Rect(r)
                    if (r.rect.min - response.rect.min).length() < 0.5
                        && (r.rect.max - response.rect.max).length() < 0.5 =>
                {
                    Some(r.fill)
                }
                _ => None,
            })
            .collect();
        assert!(
            !panel_rect_fills.is_empty(),
            "降级为经典形态后仍应画出与面板外框同尺寸的填充矩形"
        );
        assert!(
            panel_rect_fills.contains(&scheme.surface_container_high),
            "TintOnly 档降级为经典形态, 面板底色应回到 surface_container_high 不透明底"
        );
    }
}
