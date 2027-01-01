//! jw-update-confirm 批: 从已有课表进教务更新、解析成功后的"确认更新课表"
//! 弹框, 对位 `JwImportActivity.kt:760-790` 单个 `AlertDialog`:
//! - 标题 `update_from_jw_title`。
//! - 正文 `update_from_jw_summary`(新增/变更/取消三个数量按位置填入
//!   `%1$d`/`%2$d`/`%3$d`); 三者全为 0 时正文下面再接一行
//!   `update_from_jw_no_changes`(:780-787 `if (added==0 && changed==0 &&
//!   removed==0)` 分支)。
//! - 确认键 `update_from_jw_confirm`: 正在应用(`isApplying`)或没有任何
//!   变化时禁用(:789 `enabled = !isApplying && hasChanges`)。
//! - 取消键: 固定可用, 产出 `Cancelled`; 点弹框外部与取消同一落点
//!   (与 `jw_shsmu_start_date.rs`/`jw_catalog_notice.rs` 同一写法)。
//!
//! dialog-glass-shell 批: 外壳改接 `render::dialog_shell::dialog_shell`,
//! 不再自画 `Area`+`Frame`——原先"遮罩/圆角/按钮样式照搬
//! `render::jw_shsmu_start_date`"的说法随之作废, 两者现在共用同一个
//! 外壳函数。按钮区仍不复用 `import::dialog_action_buttons`(该函数没有
//! 禁用态入口), 本文件保留 `confirm_action_buttons`/`block_button` 自行
//! 绘制确认键禁用态, 用 `Button::sense(Sense::hover())` 只让它在可点时
//! 接收点击(不用 `add_enabled_ui`, 那会在本已调淡的禁用色上再乘一层
//! `multiply_opacity`, 对位的安卓 `enabled = false` 只有一层禁用色)。
//!
//! 本批只新增/改造组件本身, 不新接入调用方(`main.rs` 尚未接住这个
//! 弹框, 与改造前状态一致)。

use egui::{Color32, Sense};

use crate::render::dialog_shell::{clicked_outside, dialog_body_label, dialog_shell};
use crate::render::strings::resolve_string_locale;
use crate::render::theme::with_alpha;
use crate::shell::nav::UiStyle;
use crate::theme::palette::WakeUpColorScheme;
use crate::theme::shape::{corner_radius, ShapeToken};
use crate::theme::type_scale::{text_format, TypeToken};
use sleepy_jw::pipeline::update::CourseUpdateDiff;

/// 正文与「没有变化」追加行之间的间距, 对位安卓 `Column(spacedBy(8.dp))`
/// 包住 summary 文本与追加行(:782-786)。
const DIALOG_NO_CHANGES_GAP_DP: f32 = 8.0;

/// 按钮尺寸/字距同 `import::dialog_action_buttons`
/// (`util/DialogButtonsLayoutPolicy.kt`), 本地复刻以支持确认键禁用态。
const DIALOG_BUTTON_DP_PER_CHAR: f32 = 14.0;
const DIALOG_BUTTON_H_PADDING_DP: f32 = 32.0;
const DIALOG_BUTTON_ROW_GAP_DP: f32 = 8.0;
const DIALOG_BUTTON_HEIGHT_DP: f32 = 48.0;
/// M3 禁用态: 内容不透明度 0.38、容器不透明度 0.12
/// (`FilledTonalButtonTokens.DisabledContainerOpacity`/
/// disabled content alpha, 与 `choice_menu.rs::DISABLED_ALPHA` 同一取值,
/// 这里按钮颜色是 primary 而非 secondaryContainer, 本地另具名避免误共享)。
const DISABLED_CONTENT_ALPHA: f32 = 0.38;
const DISABLED_CONTAINER_ALPHA: f32 = 0.12;

fn dialog_button_required_width(label: &str) -> f32 {
    label.chars().count() as f32 * DIALOG_BUTTON_DP_PER_CHAR + DIALOG_BUTTON_H_PADDING_DP
}

/// 弹框帧动作。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JwUpdateConfirmAction {
    None,
    /// 「确认」且确认键可用时产出(对位 :789-790 `onConfirm` 回调)。
    Confirmed,
    /// 「取消」或点弹框外部(对位 `dismissButton`/`onDismissRequest`)。
    Cancelled,
}

/// java String.format 位置占位填充(%1$d/%2$d/%3$d), 与
/// `screens/edit/validation.rs::fmt` 同一手法, 这里固定三个数量参数不必
/// 再搬一份通用版本。
fn format_summary(template: &str, added: usize, changed: usize, removed: usize) -> String {
    template
        .replace("%1$d", &added.to_string())
        .replace("%2$d", &changed.to_string())
        .replace("%3$d", &removed.to_string())
}

/// 确认键禁用态按钮: 不用 `add_enabled_ui`(会把已经调淡一次的禁用色再乘一层
/// `Context::multiply_opacity`, 比安卓的单层禁用色更淡), 改为
/// `Button::sense(Sense::hover())` 让按钮不产生 `clicked()`, 颜色直接按
/// M3 禁用态常量绘制一次。
fn block_button(
    ui: &mut egui::Ui,
    width: f32,
    label: &str,
    container: Color32,
    content: Color32,
    enabled: bool,
) -> bool {
    let (container, content) = if enabled {
        (container, content)
    } else {
        (
            with_alpha(container, DISABLED_CONTAINER_ALPHA),
            with_alpha(content, DISABLED_CONTENT_ALPHA),
        )
    };
    let mut format = text_format(TypeToken::LabelLarge);
    format.color = content;
    let job = egui::text::LayoutJob::single_section(label.to_string(), format);
    let mut button = egui::Button::new(egui::WidgetText::from(job))
        .fill(container)
        .stroke(egui::Stroke::NONE)
        .corner_radius(corner_radius(ShapeToken::Large))
        .min_size(egui::vec2(width, DIALOG_BUTTON_HEIGHT_DP));
    if !enabled {
        button = button.sense(Sense::hover());
    }
    let response = ui.add_sized([width, DIALOG_BUTTON_HEIGHT_DP], button);
    enabled && response.clicked()
}

/// 取消(左, secondaryContainer) + 确认(右, primary, 可禁用)两键行, 布局策略
/// 同 `import::dialog_action_buttons`(按必需宽比例横排, 放不下竖排)。
fn confirm_action_buttons(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    cancel: &str,
    confirm: &str,
    confirm_enabled: bool,
    available: f32,
) -> JwUpdateConfirmAction {
    let widths = [
        dialog_button_required_width(cancel),
        dialog_button_required_width(confirm),
    ];
    let total: f32 = widths.iter().sum();
    let horizontal = total + DIALOG_BUTTON_ROW_GAP_DP <= available;
    let mut action = JwUpdateConfirmAction::None;
    let mut row = |ui: &mut egui::Ui, widths: [f32; 2]| {
        if block_button(
            ui,
            widths[0],
            cancel,
            scheme.secondary_container,
            scheme.on_secondary_container,
            true,
        ) {
            action = JwUpdateConfirmAction::Cancelled;
        }
        if block_button(
            ui,
            widths[1],
            confirm,
            scheme.primary,
            scheme.on_primary,
            confirm_enabled,
        ) {
            action = JwUpdateConfirmAction::Confirmed;
        }
    };
    if horizontal {
        let available_row = available - DIALOG_BUTTON_ROW_GAP_DP;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = DIALOG_BUTTON_ROW_GAP_DP;
            row(
                ui,
                [
                    available_row * widths[0] / total,
                    available_row * widths[1] / total,
                ],
            );
        });
    } else {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = DIALOG_BUTTON_ROW_GAP_DP;
            row(ui, [available, available]);
        });
    }
    action
}

/// 绘制 + 动作消费。`diff` 取三个数量(`added.len()`/`changed.len()`/
/// `removed.len()`), `is_applying` 为真时确认键禁用(对位 :789
/// `enabled = !isApplying && hasChanges`)。`ui_style`/`dark` 对位安卓
/// `LocalUiStyle.current`/`LocalDarkTheme.current`, 只决定外壳几何与
/// 挡板深浅。
pub fn show_jw_update_confirm(
    ctx: &egui::Context,
    scheme: &WakeUpColorScheme,
    ui_style: UiStyle,
    dark: bool,
    glass_tier: Option<sleepy_glass::pipeline::decide::PipelineTier>,
    diff: &CourseUpdateDiff,
    is_applying: bool,
    locale: &str,
) -> JwUpdateConfirmAction {
    let added = diff.added.len();
    let changed = diff.changed.len();
    let removed = diff.removed.len();
    let has_changes = added != 0 || changed != 0 || removed != 0;
    let confirm_enabled = !is_applying && has_changes;

    let mut action = JwUpdateConfirmAction::None;
    let title = resolve_string_locale("update_from_jw_title", locale);
    let summary_template = resolve_string_locale("update_from_jw_summary", locale);
    let summary = format_summary(&summary_template, added, changed, removed);
    let no_changes = resolve_string_locale("update_from_jw_no_changes", locale);
    let cancel = resolve_string_locale("update_cancel", locale);
    let confirm = resolve_string_locale("update_from_jw_confirm", locale);

    let panel_response = dialog_shell(
        ctx,
        scheme,
        ui_style,
        dark,
        glass_tier,
        "jw_update_confirm",
        &title,
        |ui, _content_width| {
            dialog_body_label(ui, ui_style, &summary, scheme.on_surface_variant);
            if !has_changes {
                ui.add_space(DIALOG_NO_CHANGES_GAP_DP);
                dialog_body_label(ui, ui_style, &no_changes, scheme.on_surface_variant);
            }
        },
        |ui, content_width| {
            action = confirm_action_buttons(
                ui,
                scheme,
                &cancel,
                &confirm,
                confirm_enabled,
                content_width,
            );
        },
    );
    if action == JwUpdateConfirmAction::None && clicked_outside(&panel_response) {
        action = JwUpdateConfirmAction::Cancelled;
    }
    action
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Context, Event, Modifiers, PointerButton, RawInput, Shape};
    use sleepy_core::model::Course;

    fn scheme() -> WakeUpColorScheme {
        crate::theme::palette::light_scheme()
    }

    fn app_ctx() -> Context {
        let ctx = Context::default();
        crate::theme::fonts::install_fonts(&ctx);
        // 对位 `jw_shsmu_start_date.rs` 同款动画清零, 避免淡入中间态
        // 影响 frame1 的命中测试; egui 0.38 无 Context::style()/style_mut,
        // 用 all_styles_mut 一把清零。
        ctx.all_styles_mut(|style| style.animation_time = 0.0);
        ctx
    }

    fn base_input() -> RawInput {
        RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(600.0, 400.0),
            )),
            ..Default::default()
        }
    }

    fn label_center(output: &egui::FullOutput, label: &str) -> egui::Pos2 {
        output
            .shapes
            .iter()
            .find_map(|c| match &c.shape {
                Shape::Text(t) if t.galley.job.text == label => Some(t.pos + t.galley.size() / 2.0),
                _ => None,
            })
            .unwrap_or_else(|| panic!("弹框应画出「{label}」文案"))
    }

    fn click_at(pos: egui::Pos2) -> RawInput {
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
            ..base_input()
        }
    }

    fn course(name: &str) -> Course {
        Course {
            course_name: name.to_string(),
            ..Course::default()
        }
    }

    fn diff_with_changes() -> CourseUpdateDiff {
        CourseUpdateDiff {
            added: vec![course("新课")],
            changed: vec![(course("旧课"), course("旧课改"))],
            removed: vec![course("删课")],
            merged: Vec::new(),
        }
    }

    fn diff_no_changes() -> CourseUpdateDiff {
        CourseUpdateDiff {
            added: Vec::new(),
            changed: Vec::new(),
            removed: Vec::new(),
            merged: Vec::new(),
        }
    }

    /// Area 第一帧不可见(量尺寸帧), 真实点击定位要等垫场之后的 frame1。
    fn primed_frames(
        ctx: &Context,
        diff: &CourseUpdateDiff,
        is_applying: bool,
    ) -> egui::FullOutput {
        let mut primed = ctx.run_ui(base_input(), |ui| {
            let _ = show_jw_update_confirm(
                ui.ctx(),
                &scheme(),
                UiStyle::Classic,
                false,
                None,
                diff,
                is_applying,
                "zh-CN",
            );
        });
        primed.textures_delta.clear();
        let mut frame1 = ctx.run_ui(base_input(), |ui| {
            let _ = show_jw_update_confirm(
                ui.ctx(),
                &scheme(),
                UiStyle::Classic,
                false,
                None,
                diff,
                is_applying,
                "zh-CN",
            );
        });
        frame1.textures_delta.clear();
        frame1
    }

    #[test]
    fn has_changes_shows_summary_numbers_and_confirm_confirms() {
        let ctx = app_ctx();
        let diff = diff_with_changes();
        let frame1 = primed_frames(&ctx, &diff, false);
        label_center(&frame1, "新增 1 门，变更 1 门，取消 1 门");
        let confirm_center = label_center(&frame1, "确认更新");

        let mut action = JwUpdateConfirmAction::None;
        let mut frame2 = ctx.run_ui(click_at(confirm_center), |ui| {
            action = show_jw_update_confirm(
                ui.ctx(),
                &scheme(),
                UiStyle::Classic,
                false,
                None,
                &diff,
                false,
                "zh-CN",
            );
        });
        frame2.textures_delta.clear();
        assert_eq!(action, JwUpdateConfirmAction::Confirmed);
    }

    #[test]
    fn no_changes_shows_hint_and_confirm_click_is_noop() {
        let ctx = app_ctx();
        let diff = diff_no_changes();
        let frame1 = primed_frames(&ctx, &diff, false);
        label_center(&frame1, "新增 0 门，变更 0 门，取消 0 门");
        let no_changes_center = label_center(&frame1, "教务课表没有变化");
        let confirm_center = label_center(&frame1, "确认更新");
        assert_ne!(no_changes_center, confirm_center);

        let mut action = JwUpdateConfirmAction::None;
        let mut frame2 = ctx.run_ui(click_at(confirm_center), |ui| {
            action = show_jw_update_confirm(
                ui.ctx(),
                &scheme(),
                UiStyle::Classic,
                false,
                None,
                &diff,
                false,
                "zh-CN",
            );
        });
        frame2.textures_delta.clear();
        assert_eq!(action, JwUpdateConfirmAction::None);
    }

    #[test]
    fn is_applying_disables_confirm_even_with_changes() {
        let ctx = app_ctx();
        let diff = diff_with_changes();
        let frame1 = primed_frames(&ctx, &diff, true);
        let confirm_center = label_center(&frame1, "确认更新");

        let mut action = JwUpdateConfirmAction::None;
        let mut frame2 = ctx.run_ui(click_at(confirm_center), |ui| {
            action = show_jw_update_confirm(
                ui.ctx(),
                &scheme(),
                UiStyle::Classic,
                false,
                None,
                &diff,
                true,
                "zh-CN",
            );
        });
        frame2.textures_delta.clear();
        assert_eq!(action, JwUpdateConfirmAction::None);
    }

    #[test]
    fn cancel_click_produces_cancelled_action() {
        let ctx = app_ctx();
        let diff = diff_with_changes();
        let frame1 = primed_frames(&ctx, &diff, false);
        let cancel_center = label_center(&frame1, "取消");

        let mut action = JwUpdateConfirmAction::None;
        let mut frame2 = ctx.run_ui(click_at(cancel_center), |ui| {
            action = show_jw_update_confirm(
                ui.ctx(),
                &scheme(),
                UiStyle::Classic,
                false,
                None,
                &diff,
                false,
                "zh-CN",
            );
        });
        frame2.textures_delta.clear();
        assert_eq!(action, JwUpdateConfirmAction::Cancelled);
    }

    /// 对位安卓 `onDismissRequest = { reply(null) }`——点弹框外部等同
    /// 「取消」。视口 600x400, 弹框宽度被 `dialog_shell` 内部
    /// `CLASSIC_MAX_WIDTH_DP`(560)夹到上限并居中, 左边界约在 x=20, 点击
    /// 视口左上角必然落在外部。
    #[test]
    fn click_outside_produces_cancelled_action() {
        let ctx = app_ctx();
        let diff = diff_with_changes();
        let _ = primed_frames(&ctx, &diff, false);

        let mut action = JwUpdateConfirmAction::None;
        let mut frame2 = ctx.run_ui(click_at(egui::pos2(5.0, 5.0)), |ui| {
            action = show_jw_update_confirm(
                ui.ctx(),
                &scheme(),
                UiStyle::Classic,
                false,
                None,
                &diff,
                false,
                "zh-CN",
            );
        });
        frame2.textures_delta.clear();
        assert_eq!(action, JwUpdateConfirmAction::Cancelled);
    }

    #[test]
    fn opening_click_does_not_cancel() {
        let ctx = app_ctx();
        let diff = diff_with_changes();

        let mut action = JwUpdateConfirmAction::None;
        let mut frame1 = ctx.run_ui(click_at(egui::pos2(5.0, 5.0)), |ui| {
            action = show_jw_update_confirm(
                ui.ctx(),
                &scheme(),
                UiStyle::Classic,
                false,
                None,
                &diff,
                false,
                "zh-CN",
            );
        });
        frame1.textures_delta.clear();
        assert_eq!(action, JwUpdateConfirmAction::None);

        let mut frame2 = ctx.run_ui(click_at(egui::pos2(5.0, 5.0)), |ui| {
            action = show_jw_update_confirm(
                ui.ctx(),
                &scheme(),
                UiStyle::Classic,
                false,
                None,
                &diff,
                false,
                "zh-CN",
            );
        });
        frame2.textures_delta.clear();
        assert_eq!(action, JwUpdateConfirmAction::Cancelled);
    }
}
