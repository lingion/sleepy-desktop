//! C05a 续批: 选校未通过准入时的 catalogNotice 提示弹窗 (对位
//! `JwImportActivity.kt:1325-1349` 的 `AlertDialog`: 标题 = 学校名,
//! 正文按 `mayTry` 分流文案。
//!
//! jw-outcomes 批补齐 `mayTry` 为真时的二次确认通道(:1327 `mayTry`/
//! :1334-1346): 确认键文案随 `mayTry` 切成「仍要尝试」(`jw_catalog_try`),
//! 并新增一个「关闭」次键(dismissButton, 仅 `mayTry` 时渲染, :1346);
//! `mayTry` 为假时保留本批此前的单键「关闭」布局, 不产生比安卓多的行为。
//! 两键布局复用 `render::import::dialog_action_buttons`(第三键
//! secondaryContainer 在左对位 dismissButton「关闭」, 确认键 primary 在右
//! 对位 confirmButton「仍要尝试」, 与安卓 Compose AlertDialog 的
//! dismiss-左/confirm-右顺序一致), 不重写一份按钮测宽/排布逻辑。
//!
//! dialog-glass-shell 批: 外壳(挡板/底框/标题区/间距)改接
//! `render::dialog_shell::dialog_shell`, 经典/玻璃两条几何按
//! `ui_style` 分流, 本文件不再自画 `Area`+`Frame`。单键(非 `mayTry`)
//! 布局原先是默认 `ui.button`, 这里改成与 `dialog_action_buttons`
//! 的确认键同款外观(primary 容器、整宽)——对位安卓 :1328-1343
//! 这里唯一的键挂在 `confirmButton` 槽位(`JwImportActivity.kt`
//! 的 `confirmButton = { TextButton(...) { Text(...jw_pending_close) } }`),
//! 与两键布局里的确认键是同一个槽位, 按钮样式应与之一致。

use crate::render::dialog_shell::{clicked_outside, dialog_body_label, dialog_shell};
use crate::render::import::{dialog_action_buttons, DialogButton};
use crate::render::strings::resolve_string_locale;
use crate::shell::nav::UiStyle;
use crate::theme::palette::WakeUpColorScheme;
use crate::theme::shape::{corner_radius, ShapeToken};
use crate::theme::type_scale::{text_format, TypeToken};

/// 单键(非 `mayTry`)按钮尺寸/字距, 与 `import::dialog_action_buttons`
/// 内部的同名私有常量同值同口径(`DialogButtonsLayoutPolicy.kt`)。
const DIALOG_BUTTON_HEIGHT_DP: f32 = 48.0;

/// 弹窗帧动作。`None` = 本帧无点击。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JwCatalogNoticeAction {
    None,
    /// 「关闭」: 对位 :1328 `onDismissRequest`/非 `mayTry` 的 :1341 分支,
    /// 以及 `mayTry` 为真时的 :1346 `dismissButton`——两处文案与落位相同,
    /// 调用方一律清空通知态、不跳转。
    Dismissed,
    /// 「仍要尝试」: 仅 `mayTry` 为真时可能产生, 对位 :1334-1340——调用方
    /// 应走与准入通过相同的开窗请求 (`login_shell_config_for` 装配同款
    /// `LoginShellConfig`)。
    TryAnyway,
}

/// 单键整宽按钮, 外观对齐 `dialog_action_buttons` 的确认键(primary 容器
/// /on_primary 文字/`ShapeToken::Large` 圆角/`LabelLarge` 字阶/48dp 高),
/// 不重写一份按钮绘制——仅去掉了双键布局里的"按必需宽比例分权重"折算,
/// 单键天然整宽。
fn single_confirm_button(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    label: &str,
    available: f32,
) -> bool {
    let mut format = text_format(TypeToken::LabelLarge);
    format.color = scheme.on_primary;
    let job = egui::text::LayoutJob::single_section(label.to_string(), format);
    let button = egui::Button::new(egui::WidgetText::from(job))
        .fill(scheme.primary)
        .stroke(egui::Stroke::NONE)
        .corner_radius(corner_radius(ShapeToken::Large))
        .min_size(egui::vec2(available, DIALOG_BUTTON_HEIGHT_DP));
    ui.add_sized([available, DIALOG_BUTTON_HEIGHT_DP], button)
        .clicked()
}

/// 绘制 + 动作消费。`may_try` 对位 :1327 `mayTry = school.isUnverified &&
/// school.canImport`, 由调用方(`decide_school_select_outcome` 已算出)传入。
/// `ui_style`/`dark` 对位安卓 `LocalUiStyle.current`/`LocalDarkTheme.current`,
/// 只决定外壳几何与挡板深浅, 不改变上面这些动作判定。
pub fn show_jw_catalog_notice(
    ctx: &egui::Context,
    scheme: &WakeUpColorScheme,
    ui_style: UiStyle,
    dark: bool,
    glass_tier: Option<sleepy_glass::pipeline::decide::PipelineTier>,
    school_name: &str,
    message_key: &str,
    may_try: bool,
    locale: &str,
) -> JwCatalogNoticeAction {
    let mut action = JwCatalogNoticeAction::None;
    let message = resolve_string_locale(message_key, locale);
    let close = resolve_string_locale("jw_pending_close", locale);
    let try_anyway = resolve_string_locale("jw_catalog_try", locale);
    let panel_response = dialog_shell(
        ctx,
        scheme,
        ui_style,
        dark,
        glass_tier,
        "jw_catalog_notice",
        school_name,
        |ui, _content_width| {
            dialog_body_label(ui, ui_style, &message, scheme.on_surface_variant);
        },
        |ui, content_width| {
            if may_try {
                match dialog_action_buttons(ui, scheme, &close, &try_anyway, content_width) {
                    Some(DialogButton::Third) => action = JwCatalogNoticeAction::Dismissed,
                    Some(DialogButton::Confirm) => action = JwCatalogNoticeAction::TryAnyway,
                    None => {}
                }
            } else if single_confirm_button(ui, scheme, &close, content_width) {
                action = JwCatalogNoticeAction::Dismissed;
            }
        },
    );
    // 对位安卓 :1328 `onDismissRequest = { catalogNotice = null }`——点击
    // 弹窗外部与「关闭」同一落点, 写法与 `jw_shsmu_start_date.rs`/
    // `jw_update_confirm.rs` 一致。
    if action == JwCatalogNoticeAction::None && clicked_outside(&panel_response) {
        action = JwCatalogNoticeAction::Dismissed;
    }
    action
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Context, Event, Modifiers, PointerButton, RawInput, Shape};

    fn scheme() -> WakeUpColorScheme {
        crate::theme::palette::light_scheme()
    }

    fn app_ctx() -> Context {
        let ctx = Context::default();
        crate::theme::fonts::install_fonts(&ctx);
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

    /// 给定一帧渲染产物, 按文字命中对应按钮标签的几何中心(与 settings.rs
    /// 语言菜单点击测试同一手法: 扫 `frame.shapes` 找目标文案的 `Shape::Text`,
    /// 点它的中心即点中承载它的按钮)。
    fn label_center(output: &egui::FullOutput, label: &str) -> egui::Pos2 {
        output
            .shapes
            .iter()
            .find_map(|c| match &c.shape {
                Shape::Text(t) if t.galley.job.text == label => Some(t.pos + t.galley.size() / 2.0),
                _ => None,
            })
            .unwrap_or_else(|| panic!("弹窗应画出「{label}」按钮文案"))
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

    #[test]
    fn first_frame_without_click_produces_no_action_not_may_try() {
        let ctx = app_ctx();
        let scheme = scheme();
        let mut out = ctx.run_ui(base_input(), |ui| {
            let action = show_jw_catalog_notice(
                ui.ctx(),
                &scheme,
                UiStyle::Classic,
                false,
                None,
                "某学校",
                "jw_catalog_pending_message",
                false,
                "zh-CN",
            );
            assert_eq!(action, JwCatalogNoticeAction::None);
        });
        out.textures_delta.clear();
    }

    #[test]
    fn first_frame_without_click_produces_no_action_may_try() {
        let ctx = app_ctx();
        let scheme = scheme();
        let mut out = ctx.run_ui(base_input(), |ui| {
            let action = show_jw_catalog_notice(
                ui.ctx(),
                &scheme,
                UiStyle::Classic,
                false,
                None,
                "某学校",
                "jw_catalog_unverified_message",
                true,
                "zh-CN",
            );
            assert_eq!(action, JwCatalogNoticeAction::None);
        });
        out.textures_delta.clear();
    }

    /// 非 `mayTry`: 唯一的「关闭」键点击应产出 `Dismissed`(对位 :1341)。
    #[test]
    fn close_only_button_click_dismisses() {
        let ctx = app_ctx();
        let scheme = scheme();

        // Area 首次使用的那一帧是量尺寸帧(隐形、不可交互), 真实尺寸要到
        // 下一帧才确定——先垫一帧(同 settings.rs 语言菜单测试手法), 真正
        // 用来定位按钮文字的是垫场之后的 frame1。
        let mut primed = ctx.run_ui(base_input(), |ui| {
            let _ = show_jw_catalog_notice(
                ui.ctx(),
                &scheme,
                UiStyle::Classic,
                false,
                None,
                "某学校",
                "jw_catalog_pending_message",
                false,
                "zh-CN",
            );
        });
        primed.textures_delta.clear();

        let mut frame1 = ctx.run_ui(base_input(), |ui| {
            let _ = show_jw_catalog_notice(
                ui.ctx(),
                &scheme,
                UiStyle::Classic,
                false,
                None,
                "某学校",
                "jw_catalog_pending_message",
                false,
                "zh-CN",
            );
        });
        frame1.textures_delta.clear();
        let close_center = label_center(&frame1, "关闭");

        let mut action = JwCatalogNoticeAction::None;
        let mut frame2 = ctx.run_ui(click_at(close_center), |ui| {
            action = show_jw_catalog_notice(
                ui.ctx(),
                &scheme,
                UiStyle::Classic,
                false,
                None,
                "某学校",
                "jw_catalog_pending_message",
                false,
                "zh-CN",
            );
        });
        frame2.textures_delta.clear();
        assert_eq!(action, JwCatalogNoticeAction::Dismissed);
    }

    /// `mayTry`: 点「仍要尝试」应产出 `TryAnyway`(对位 :1334-1340)。
    #[test]
    fn may_try_confirm_button_click_returns_try_anyway() {
        let ctx = app_ctx();
        let scheme = scheme();

        // 同上: 先垫一帧量尺寸帧, 再用下一帧定位按钮文字。
        let mut primed = ctx.run_ui(base_input(), |ui| {
            let _ = show_jw_catalog_notice(
                ui.ctx(),
                &scheme,
                UiStyle::Classic,
                false,
                None,
                "某学校",
                "jw_catalog_unverified_message",
                true,
                "zh-CN",
            );
        });
        primed.textures_delta.clear();

        let mut frame1 = ctx.run_ui(base_input(), |ui| {
            let _ = show_jw_catalog_notice(
                ui.ctx(),
                &scheme,
                UiStyle::Classic,
                false,
                None,
                "某学校",
                "jw_catalog_unverified_message",
                true,
                "zh-CN",
            );
        });
        frame1.textures_delta.clear();
        let try_center = label_center(&frame1, "仍要尝试");

        let mut action = JwCatalogNoticeAction::None;
        let mut frame2 = ctx.run_ui(click_at(try_center), |ui| {
            action = show_jw_catalog_notice(
                ui.ctx(),
                &scheme,
                UiStyle::Classic,
                false,
                None,
                "某学校",
                "jw_catalog_unverified_message",
                true,
                "zh-CN",
            );
        });
        frame2.textures_delta.clear();
        assert_eq!(action, JwCatalogNoticeAction::TryAnyway);
    }

    /// `mayTry`: 点第二个「关闭」键(dismissButton)应产出 `Dismissed`,
    /// 不是 `TryAnyway`(对位 :1346)。
    #[test]
    fn may_try_dismiss_button_click_returns_dismissed() {
        let ctx = app_ctx();
        let scheme = scheme();

        // 同上: 先垫一帧量尺寸帧, 再用下一帧定位按钮文字。
        let mut primed = ctx.run_ui(base_input(), |ui| {
            let _ = show_jw_catalog_notice(
                ui.ctx(),
                &scheme,
                UiStyle::Classic,
                false,
                None,
                "某学校",
                "jw_catalog_unverified_message",
                true,
                "zh-CN",
            );
        });
        primed.textures_delta.clear();

        let mut frame1 = ctx.run_ui(base_input(), |ui| {
            let _ = show_jw_catalog_notice(
                ui.ctx(),
                &scheme,
                UiStyle::Classic,
                false,
                None,
                "某学校",
                "jw_catalog_unverified_message",
                true,
                "zh-CN",
            );
        });
        frame1.textures_delta.clear();
        let close_center = label_center(&frame1, "关闭");

        let mut action = JwCatalogNoticeAction::None;
        let mut frame2 = ctx.run_ui(click_at(close_center), |ui| {
            action = show_jw_catalog_notice(
                ui.ctx(),
                &scheme,
                UiStyle::Classic,
                false,
                None,
                "某学校",
                "jw_catalog_unverified_message",
                true,
                "zh-CN",
            );
        });
        frame2.textures_delta.clear();
        assert_eq!(action, JwCatalogNoticeAction::Dismissed);
    }

    /// 对位安卓 :1328 `onDismissRequest = { catalogNotice = null }`——
    /// 点弹窗外部等同「关闭」。视口 600x400, 经典外壳宽度被
    /// `CLASSIC_MAX_WIDTH_DP`(560, `dialog_shell` 内部常量)夹到上限并
    /// 居中, 左边界约在 x=20, 点视口左上角必然落在面板矩形外。
    #[test]
    fn click_outside_dialog_produces_dismissed_action() {
        let ctx = app_ctx();
        let scheme = scheme();

        let mut primed = ctx.run_ui(base_input(), |ui| {
            let _ = show_jw_catalog_notice(
                ui.ctx(),
                &scheme,
                UiStyle::Classic,
                false,
                None,
                "某学校",
                "jw_catalog_pending_message",
                false,
                "zh-CN",
            );
        });
        primed.textures_delta.clear();
        let mut frame1 = ctx.run_ui(base_input(), |ui| {
            let _ = show_jw_catalog_notice(
                ui.ctx(),
                &scheme,
                UiStyle::Classic,
                false,
                None,
                "某学校",
                "jw_catalog_pending_message",
                false,
                "zh-CN",
            );
        });
        frame1.textures_delta.clear();
        let outside_pos = egui::pos2(5.0, 5.0);

        let mut action = JwCatalogNoticeAction::None;
        let mut frame2 = ctx.run_ui(click_at(outside_pos), |ui| {
            action = show_jw_catalog_notice(
                ui.ctx(),
                &scheme,
                UiStyle::Classic,
                false,
                None,
                "某学校",
                "jw_catalog_pending_message",
                false,
                "zh-CN",
            );
        });
        frame2.textures_delta.clear();
        assert_eq!(action, JwCatalogNoticeAction::Dismissed);
    }
}
