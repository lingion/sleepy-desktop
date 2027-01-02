//! 冲突徽标选课弹窗(卡 ConflictCoursePickerDialog, :1197-1256)。
//! 经典风格自画遮罩与面板; 液态玻璃风格走 `dialog_shell` 的无按钮外壳,
//! 课程行各自是一块玻璃控件。两种风格共用逐行绘制与关闭规则。

use egui::{Align2, Area, Color32, Frame, Margin};

use crate::render::conflict_paint::PICKER_CHECK_DP;
use crate::render::dialog_shell::{
    current_dialog_theme, dismiss_requested, register_dialog_frame, set_self_closing_dialog_open,
    themed_dialog_without_actions, DialogTheme,
};
use crate::render::icons::{paint_icon, CHECK_OUTLINED};
use crate::render::jw_glass_paint::{
    jw_glass_backdrop, jw_glass_tinted_control_shape, JwGlassMaterial,
};
use crate::render::strings::resolve_string_locale;
use crate::render::theme::with_alpha;
use crate::screens::schedule::float_drag::scrim_alpha_for;
use crate::shell::nav::UiStyle;
use crate::theme::mode::ThemeResolution;
use crate::theme::palette::WakeUpColorScheme;
use crate::theme::shape::{corner_radius, ShapeToken};
use crate::theme::type_scale::{text_format, TypeToken};
use sleepy_core::model::Course;
use sleepy_glass::control::GlassMaterialRole;

const DIALOG_MIN_WIDTH_DP: f32 = 280.0;
const DIALOG_MAX_WIDTH_DP: f32 = 560.0;
/// 弹窗左右各留白(宽度取 min(窗口宽 - 2*该值, DIALOG_MAX_WIDTH_DP)再与
/// DIALOG_MIN_WIDTH_DP 取大)。
const DIALOG_SIDE_MARGIN_DP: f32 = 24.0;
const DIALOG_PADDING_DP: f32 = 24.0;
const DIALOG_TITLE_BOTTOM_DP: f32 = 16.0;
/// 列表最高(卡 :1217 heightIn(max = 360.dp))。
const LIST_MAX_HEIGHT_DP: f32 = 360.0;
/// 行距(卡 :1219 spacedBy(8.dp))。
const ROW_GAP_DP: f32 = 8.0;
/// 行内边距(卡 :1230 padding(vertical = 10.dp, horizontal = 8.dp))。
const ROW_PAD_V_DP: f32 = 10.0;
const ROW_PAD_H_DP: f32 = 8.0;

fn styled_label(ui: &mut egui::Ui, text: &str, token: TypeToken, color: Color32) {
    let mut format = text_format(token);
    format.color = color;
    let job = egui::text::LayoutJob::single_section(text.to_string(), format);
    ui.add(egui::Label::new(job));
}

/// 弹窗帧动作。`None` = 本帧无点击/无取消。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictPickerAction {
    None,
    /// 选中某课(:1231 onPick(course.id)), 携带课程 id。
    Picked(i64),
    /// 点遮罩外或 Esc(卡本弹窗无按钮, 无显式取消键)。
    Dismissed,
}

fn row_fill(scheme: &WakeUpColorScheme, top: bool) -> Color32 {
    if top {
        scheme.primary_container
    } else {
        scheme.surface_container
    }
}

/// 两种风格共用的课程行。返回本帧点中的课程 id。
#[allow(clippy::too_many_arguments)]
fn course_rows(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    courses: &[Course],
    layer_rep_of: &std::collections::HashMap<i64, i64>,
    top_rep_id: i64,
    use_alias: bool,
    row_shape: impl Fn(&egui::Ui, egui::Rect, bool) -> egui::Shape,
) -> Option<i64> {
    let mut picked = None;
    egui::ScrollArea::vertical()
        .max_height(LIST_MAX_HEIGHT_DP)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = ROW_GAP_DP;
            for course in courses {
                let rep_id = layer_rep_of.get(&course.id).copied().unwrap_or(course.id);
                let is_top_layer = rep_id == top_rep_id;
                let row_w = ui.available_width();
                let name = crate::widgets::text::display_name(course, use_alias);
                let mut format = text_format(TypeToken::BodyMedium);
                format.font_id.family = crate::theme::fonts::medium_family();
                format.color = if is_top_layer {
                    scheme.on_primary_container
                } else {
                    scheme.on_surface
                };
                let color = format.color;
                // 卡 maxLines=2(:1234): check 座随是否画勾收缩文本宽。
                let show_check = rep_id == course.id && is_top_layer;
                let check_seat = if show_check {
                    PICKER_CHECK_DP + ROW_PAD_H_DP
                } else {
                    0.0
                };
                let text_w = (row_w - 2.0 * ROW_PAD_H_DP - check_seat).max(40.0);
                let mut job = egui::text::LayoutJob::single_section(name, format);
                job.wrap.max_width = text_w;
                job.wrap.max_rows = 2;
                job.wrap.break_anywhere = true;
                job.wrap.overflow_character = Some('…');
                let galley = ui.painter().layout_job(job);
                let row_h = galley.size().y.max(PICKER_CHECK_DP) + 2.0 * ROW_PAD_V_DP;
                let (rect, response) =
                    ui.allocate_exact_size(egui::vec2(row_w, row_h), egui::Sense::click());
                let shape = row_shape(ui, rect, is_top_layer);
                ui.painter().add(shape);
                let text_pos = egui::pos2(
                    rect.min.x + ROW_PAD_H_DP,
                    rect.center().y - galley.size().y / 2.0,
                );
                ui.painter().galley(text_pos, galley, color);
                if show_check {
                    let check_rect = egui::Rect::from_center_size(
                        egui::pos2(
                            rect.max.x - ROW_PAD_H_DP - PICKER_CHECK_DP / 2.0,
                            rect.center().y,
                        ),
                        egui::vec2(PICKER_CHECK_DP, PICKER_CHECK_DP),
                    );
                    paint_icon(ui.painter(), &CHECK_OUTLINED, check_rect, scheme.primary);
                }
                if response.clicked() {
                    picked = Some(course.id);
                }
            }
        });
    picked
}

/// 绘制 + 动作消费。`courses` 为该簇全部课(按卡 :1222 courses.forEach 逐
/// 行), `layer_rep_of`/`top_rep_id` 决定当前顶层行高亮与勾选。
pub fn show_conflict_course_picker(
    ctx: &egui::Context,
    scheme: &WakeUpColorScheme,
    courses: &[Course],
    layer_rep_of: &std::collections::HashMap<i64, i64>,
    top_rep_id: i64,
    use_alias: bool,
    locale: &str,
) -> ConflictPickerAction {
    if let Some(theme) =
        current_dialog_theme(ctx).filter(|theme| theme.style == UiStyle::LiquidGlass)
    {
        return show_glass_picker(
            ctx,
            scheme,
            theme,
            courses,
            layer_rep_of,
            top_rep_id,
            use_alias,
            locale,
        );
    }
    let screen = ctx.viewport_rect();
    // 宽度 = min(窗口宽 - 48, 560) 再与 280 取大(先夹上限再夹下限,
    // 窄屏也不会被挤破 DIALOG_MIN_WIDTH_DP)。
    let dialog_width = (screen.width() - 2.0 * DIALOG_SIDE_MARGIN_DP)
        .clamp(DIALOG_MIN_WIDTH_DP, DIALOG_MAX_WIDTH_DP);
    let content_width = dialog_width - 2.0 * DIALOG_PADDING_DP;

    // 全屏遮罩(黑色, 透明度复用 float_host::paint_float_scrim 同款
    // scrim_alpha_for(31)): 挡住下方课程卡的点击/滚动, 点遮罩本身关闭
    // 弹窗且不下穿(遮罩层 Foreground 先于弹窗画, 弹窗盖在遮罩之上,
    // 二者互不吞没; settings.rs::settings_dropdown 同一"全屏透明接收层
    // 借层序盖住下方"写法, 此处额外画出可见暗色)。
    let scrim_id = egui::Id::unique("conflict_course_picker_scrim");
    Area::new(scrim_id)
        .order(egui::Order::Foreground)
        .fixed_pos(egui::Pos2::ZERO)
        .movable(false)
        .show(ctx, |ui| {
            let _ = ui.interact(screen, scrim_id.with("catcher"), egui::Sense::click());
            let color = with_alpha(Color32::BLACK, scrim_alpha_for(31));
            ui.painter().rect_filled(screen, 0.0, color);
        });

    let dialog_id = egui::Id::unique("conflict_course_picker");
    let mut picked = None;
    let area_response = Area::new(dialog_id)
        .order(egui::Order::Foreground)
        .anchor(Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .show(ctx, |ui| {
            Frame::new()
                .fill(scheme.surface_container_high)
                .corner_radius(corner_radius(ShapeToken::ExtraLarge))
                .inner_margin(Margin::same(DIALOG_PADDING_DP as i8))
                .show(ui, |ui| {
                    ui.set_width(content_width);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    let title = resolve_string_locale("import_conflicts", locale);
                    styled_label(ui, &title, TypeToken::HeadlineSmall, scheme.on_surface);
                    ui.add_space(DIALOG_TITLE_BOTTOM_DP);
                    picked = course_rows(
                        ui,
                        scheme,
                        courses,
                        layer_rep_of,
                        top_rep_id,
                        use_alias,
                        |_, rect, top| {
                            egui::Shape::rect_filled(
                                rect,
                                corner_radius(ShapeToken::Small),
                                row_fill(scheme, top),
                            )
                        },
                    );
                });
        });
    // 遮罩与弹窗同为 Foreground 层: egui 在 Area 上按下会把它提到本序最
    // 上层(egui 0.38 containers/area.rs:611-615), 在遮罩上按住拖开再
    // 松手会把遮罩提到弹窗之上导致课程行点不到; 每帧画完两层后固定一次
    // 子层关系, 让弹窗始终紧贴在遮罩之上, 不受拖拽提升影响。
    ctx.set_sublayer(
        egui::LayerId::new(egui::Order::Foreground, scrim_id),
        egui::LayerId::new(egui::Order::Foreground, dialog_id),
    );
    let mut action = picked.map_or(ConflictPickerAction::None, ConflictPickerAction::Picked);
    register_dialog_frame(ctx, area_response.response.layer_id);
    // 卡本弹窗无按钮, 点遮罩或 Esc 即安卓 onDismissRequest。遮罩在弹窗
    // 之外, 点遮罩已包含在 dismiss_requested 里。
    if action == ConflictPickerAction::None && dismiss_requested(&area_response.response) {
        action = ConflictPickerAction::Dismissed;
    }
    set_self_closing_dialog_open(ctx, action == ConflictPickerAction::None);
    action
}

/// 安卓玻璃支: GlassAlertDialog 外壳, 课程行各自是一块玻璃控件, 顶层行带主色着色。
#[allow(clippy::too_many_arguments)]
fn show_glass_picker(
    ctx: &egui::Context,
    scheme: &WakeUpColorScheme,
    theme: DialogTheme,
    courses: &[Course],
    layer_rep_of: &std::collections::HashMap<i64, i64>,
    top_rep_id: i64,
    use_alias: bool,
    locale: &str,
) -> ConflictPickerAction {
    let material = JwGlassMaterial {
        theme: ThemeResolution {
            scheme: *scheme,
            dark: theme.dark,
            ui_style: sleepy_core::prefs::store::UiStyle::LiquidGlass,
        },
        tier: theme.tier,
    };
    let title = resolve_string_locale("import_conflicts", locale);
    let (response, picked) = themed_dialog_without_actions(
        ctx,
        scheme,
        theme,
        egui::Id::unique("conflict_course_picker_glass"),
        &title,
        |ui, _| {
            let backdrop = jw_glass_backdrop(ui);
            course_rows(
                ui,
                scheme,
                courses,
                layer_rep_of,
                top_rep_id,
                use_alias,
                |ui, rect, top| {
                    jw_glass_tinted_control_shape(
                        ui.ctx(),
                        rect,
                        corner_radius(ShapeToken::Small),
                        row_fill(scheme, top),
                        GlassMaterialRole::Regular,
                        true,
                        top.then_some(scheme.primary_container),
                        Some(&material),
                        &backdrop,
                    )
                },
            )
        },
    );
    let mut action = picked.map_or(ConflictPickerAction::None, ConflictPickerAction::Picked);
    if action == ConflictPickerAction::None && dismiss_requested(&response) {
        action = ConflictPickerAction::Dismissed;
    }
    set_self_closing_dialog_open(ctx, action == ConflictPickerAction::None);
    action
}
