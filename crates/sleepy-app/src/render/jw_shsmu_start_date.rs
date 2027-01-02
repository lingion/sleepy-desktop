//! jw-shsmu-start-date 批: 上海交大医学院(shsmu)按日期排课、尚无可确认
//! 开学日期时的第一周日期弹框, 对位 `JwImportActivity.kt:1288-1315`
//! `shsmuStartReply?.let { ... AlertDialog(...) }`:
//! - 标题/日期字段标签均为 `import_week_start`, 正文
//!   `jw_dated_calendar_required`, 两段之间间距 12dp(Column
//!   `spacedBy(12.dp)`)。
//! - 确定(`import_confirm`): 日期经 `calendar::shsmu::date` 校验, 无效
//!   只把输入框标红、不关闭弹框(:1312-1313); 任何改动(`onValueChange`)
//!   清掉错误态(:1290)。有效才产出 `Confirmed`, 由调用方
//!   `bind`(:1313 同款)。
//! - 取消(`cancel`): 产出 `Cancelled`, 对位 :1314 `dismissButton`——
//!   安卓侧点弹框外部(`onDismissRequest`)同样落 `reply(null)`, 桌面本批
//!   仅接住显式「取消」键(与 `jw_catalog_notice.rs` 同一写法, 均未实现
//!   点击遮罩外关闭, 不是本批新增的差异)。
//!
//! dialog-glass-shell 批: 外壳改接 `render::dialog_shell::dialog_shell`,
//! 经典/玻璃两条几何按 `ui_style` 分流, 不再自画 `Area`+`Frame`。点击
//! 弹窗外部仍靠 `dialog_shell` 返回的面板 `Response` 做
//! `clicked_elsewhere`(与改造前同一落点判定, 外壳只是换了来源)。

use egui::Color32;

use crate::render::dialog_shell::{clicked_outside, dialog_body_label, dialog_shell};
use crate::render::filled_text_field::{filled_text_field, FilledTextFieldOptions};
use crate::render::import::{dialog_action_buttons, DialogButton};
use crate::render::strings::resolve_string_locale;
use crate::shell::nav::UiStyle;
use crate::theme::palette::WakeUpColorScheme;
use crate::theme::type_scale::{text_format, TypeToken};

/// Column(verticalArrangement = Arrangement.spacedBy(12.dp)) 对位
/// (:1291) 正文与日期输入框之间的间距。
const DIALOG_FIELD_GAP_DP: f32 = 12.0;

/// 弹框帧动作。`None` = 本帧无点击。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JwShsmuStartDateAction {
    None,
    /// 「确定」且日期校验通过(对位 :1313 `reply(firstWeekDate)`), 携带
    /// 输入框原文(`yyyy-MM-dd`), 调用方自行 `bind`。
    Confirmed(String),
    /// 「取消」(对位 :1314 `reply(null)`)。
    Cancelled,
}

fn styled_label(ui: &mut egui::Ui, text: &str, token: TypeToken, color: Color32) {
    let mut format = text_format(token);
    format.color = color;
    let job = egui::text::LayoutJob::single_section(text.to_string(), format);
    ui.add(egui::Label::new(job));
}

/// 绘制 + 动作消费。`value`/`is_error` 由调用方(main.rs)持有跨帧(对位
/// `remember(reply) { mutableStateOf(...) }` 的桌面投影), 本函数每帧
/// 原地改写, 不自行缓存。`ui_style`/`dark` 对位安卓
/// `LocalUiStyle.current`/`LocalDarkTheme.current`, 只决定外壳几何与
/// 挡板深浅。
pub fn show_jw_shsmu_start_date(
    ctx: &egui::Context,
    scheme: &WakeUpColorScheme,
    ui_style: UiStyle,
    dark: bool,
    glass_tier: Option<sleepy_glass::pipeline::decide::PipelineTier>,
    value: &mut String,
    is_error: &mut bool,
    locale: &str,
) -> JwShsmuStartDateAction {
    let mut action = JwShsmuStartDateAction::None;
    let title = resolve_string_locale("import_week_start", locale);
    let body_text = resolve_string_locale("jw_dated_calendar_required", locale);
    let field_label = resolve_string_locale("import_week_start", locale);
    let cancel = resolve_string_locale("cancel", locale);
    let confirm = resolve_string_locale("import_confirm", locale);
    let label_color = if *is_error {
        scheme.error
    } else {
        scheme.on_surface_variant
    };
    let mut field_scheme = *scheme;
    if *is_error {
        field_scheme.on_surface = scheme.error;
    }

    let mut pressed: Option<DialogButton> = None;
    let panel_response = dialog_shell(
        ctx,
        scheme,
        ui_style,
        dark,
        glass_tier,
        "jw_shsmu_start_date",
        &title,
        |ui, _content_width| {
            dialog_body_label(ui, ui_style, &body_text, scheme.on_surface_variant);
            ui.add_space(DIALOG_FIELD_GAP_DP);
            styled_label(ui, &field_label, TypeToken::BodySmall, label_color);
            ui.add_space(4.0);
            let field = filled_text_field(
                ui,
                &field_scheme,
                value,
                FilledTextFieldOptions {
                    hint: Some("yyyy-MM-dd"),
                    error: *is_error,
                    ..Default::default()
                },
            );
            if field.text.changed() {
                *is_error = false;
            }
        },
        |ui, content_width| {
            pressed = dialog_action_buttons(ui, scheme, &cancel, &confirm, content_width);
        },
    );
    match pressed {
        Some(DialogButton::Third) => action = JwShsmuStartDateAction::Cancelled,
        Some(DialogButton::Confirm) => {
            if sleepy_jw::calendar::shsmu::date(value.as_str()).is_some() {
                action = JwShsmuStartDateAction::Confirmed(value.clone());
            } else {
                *is_error = true;
                ctx.request_repaint();
            }
        }
        None => {}
    }
    // 对位安卓 :1314 `onDismissRequest = { reply(null) }`——点击弹框外部
    // 与点「取消」同一个落点(都没有 errorMsg, 都不解析/绑定日期, 调用方
    // 按 `Cancelled` 统一处理)。`clicked_elsewhere` 把弹框内部(含按钮/
    // 输入框)的点击算作"内部", 只有真正落在面板矩形外的点击才算数,
    // 不会跟上面按钮分支的 `action` 赋值冲突。
    if action == JwShsmuStartDateAction::None && clicked_outside(&panel_response) {
        action = JwShsmuStartDateAction::Cancelled;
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
        // Area 首帧之后有淡入动画, egui 默认的动画时长会让 frame1(垫场后
        // 的第二帧)取到的仍是未完全不透明的中间态——文字 galley 本身
        // 已经在正确位置, 但保险起见把动画时长清零, 与仓库其余 Area
        // 测试同一手法对齐(不升级/不新增依赖)。
        // egui 0.38 无 Context::style()/style_mut,
        // 用 all_styles_mut 一把清零 Light/Dark 两套主题的动画时长。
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

    /// Area 第一帧不可见(量尺寸帧), 真实点击定位要等垫场之后的 frame1
    /// (与 `jw_catalog_notice.rs`/`settings.rs` 既有测试同一手法)。
    fn primed_frames(ctx: &Context, value: &mut String, is_error: &mut bool) -> egui::FullOutput {
        let mut primed = ctx.run_ui(base_input(), |ui| {
            let _ = show_jw_shsmu_start_date(
                ui.ctx(),
                &scheme(),
                UiStyle::Classic,
                false,
                None,
                value,
                is_error,
                "zh-CN",
            );
        });
        primed.textures_delta.clear();
        let mut frame1 = ctx.run_ui(base_input(), |ui| {
            let _ = show_jw_shsmu_start_date(
                ui.ctx(),
                &scheme(),
                UiStyle::Classic,
                false,
                None,
                value,
                is_error,
                "zh-CN",
            );
        });
        frame1.textures_delta.clear();
        frame1
    }

    #[test]
    fn first_frame_without_click_produces_no_action() {
        let ctx = app_ctx();
        let mut value = String::new();
        let mut is_error = false;
        let mut out = ctx.run_ui(base_input(), |ui| {
            let action = show_jw_shsmu_start_date(
                ui.ctx(),
                &scheme(),
                UiStyle::Classic,
                false,
                None,
                &mut value,
                &mut is_error,
                "zh-CN",
            );
            assert_eq!(action, JwShsmuStartDateAction::None);
        });
        out.textures_delta.clear();
    }

    #[test]
    fn invalid_date_confirm_sets_error_without_action() {
        let ctx = app_ctx();
        let mut value = "not-a-date".to_string();
        let mut is_error = false;
        let frame1 = primed_frames(&ctx, &mut value, &mut is_error);
        let confirm_center = label_center(&frame1, "确认");

        let mut action = JwShsmuStartDateAction::None;
        let mut frame2 = ctx.run_ui(click_at(confirm_center), |ui| {
            action = show_jw_shsmu_start_date(
                ui.ctx(),
                &scheme(),
                UiStyle::Classic,
                false,
                None,
                &mut value,
                &mut is_error,
                "zh-CN",
            );
        });
        frame2.textures_delta.clear();
        assert_eq!(action, JwShsmuStartDateAction::None);
        assert!(is_error);
    }

    #[test]
    fn editing_after_error_clears_it() {
        let ctx = app_ctx();
        let mut value = "not-a-date".to_string();
        let mut is_error = true;
        let frame1 = primed_frames(&ctx, &mut value, &mut is_error);
        // `changed()` 需要输入框先拿到焦点, egui 的 `TextEdit` 在没有
        // 焦点时不接收 `Event::Text`(会被当成全局快捷键之外的无主输入
        // 丢弃)。先用真实鼠标点击(移动→按下→抬起, 各一帧的落点取输入框
        // 当前文案"not-a-date"的几何中心)让输入框拿到焦点, 对位安卓
        // `onValueChange` 前置的真实用户点击交互, 再跑一帧 `Event::Text`
        // 产出 `changed()`。
        let field_pos = label_center(&frame1, "not-a-date");
        let mut focus_frame = ctx.run_ui(click_at(field_pos), |ui| {
            let _ = show_jw_shsmu_start_date(
                ui.ctx(),
                &scheme(),
                UiStyle::Classic,
                false,
                None,
                &mut value,
                &mut is_error,
                "zh-CN",
            );
        });
        focus_frame.textures_delta.clear();

        let mut edit_input = base_input();
        edit_input.events.push(Event::Text("x".to_string()));
        let mut frame2 = ctx.run_ui(edit_input, |ui| {
            let _ = show_jw_shsmu_start_date(
                ui.ctx(),
                &scheme(),
                UiStyle::Classic,
                false,
                None,
                &mut value,
                &mut is_error,
                "zh-CN",
            );
        });
        frame2.textures_delta.clear();
        assert!(!is_error);
    }

    #[test]
    fn valid_date_confirm_produces_confirmed_action() {
        let ctx = app_ctx();
        let mut value = "2026-09-01".to_string();
        let mut is_error = false;
        let frame1 = primed_frames(&ctx, &mut value, &mut is_error);
        let confirm_center = label_center(&frame1, "确认");

        let mut action = JwShsmuStartDateAction::None;
        let mut frame2 = ctx.run_ui(click_at(confirm_center), |ui| {
            action = show_jw_shsmu_start_date(
                ui.ctx(),
                &scheme(),
                UiStyle::Classic,
                false,
                None,
                &mut value,
                &mut is_error,
                "zh-CN",
            );
        });
        frame2.textures_delta.clear();
        assert_eq!(
            action,
            JwShsmuStartDateAction::Confirmed("2026-09-01".to_string())
        );
    }

    #[test]
    fn cancel_click_produces_cancelled_action() {
        let ctx = app_ctx();
        let mut value = String::new();
        let mut is_error = false;
        let frame1 = primed_frames(&ctx, &mut value, &mut is_error);
        let cancel_center = label_center(&frame1, "取消");

        let mut action = JwShsmuStartDateAction::None;
        let mut frame2 = ctx.run_ui(click_at(cancel_center), |ui| {
            action = show_jw_shsmu_start_date(
                ui.ctx(),
                &scheme(),
                UiStyle::Classic,
                false,
                None,
                &mut value,
                &mut is_error,
                "zh-CN",
            );
        });
        frame2.textures_delta.clear();
        assert_eq!(action, JwShsmuStartDateAction::Cancelled);
    }

    /// 对位安卓 :1314 `onDismissRequest = { reply(null) }`——点弹框外部
    /// 等同「取消」。`app_ctx()` 的视口是 600x400, 弹框宽度被
    /// `CLASSIC_MAX_WIDTH_DP`(560, `dialog_shell` 内部常量)夹到上限并
    /// 居中, 左边界约在 x=20, 本断言点击视口左上角(远离弹框矩形)必然
    /// 落在外部。
    #[test]
    fn click_outside_dialog_produces_cancelled_action() {
        let ctx = app_ctx();
        let mut value = String::new();
        let mut is_error = false;
        let _ = primed_frames(&ctx, &mut value, &mut is_error);
        let outside_pos = egui::pos2(5.0, 5.0);

        let mut action = JwShsmuStartDateAction::None;
        let mut frame2 = ctx.run_ui(click_at(outside_pos), |ui| {
            action = show_jw_shsmu_start_date(
                ui.ctx(),
                &scheme(),
                UiStyle::Classic,
                false,
                None,
                &mut value,
                &mut is_error,
                "zh-CN",
            );
        });
        frame2.textures_delta.clear();
        assert_eq!(action, JwShsmuStartDateAction::Cancelled);
    }

    /// 点弹框内部(标题文案所在位置, 不落在任何按钮上)不应关闭——
    /// `clicked_elsewhere` 把整个面板矩形内的点击都算"内部", 不止按钮。
    #[test]
    fn click_inside_dialog_does_not_cancel() {
        let ctx = app_ctx();
        let mut value = String::new();
        let mut is_error = false;
        let frame1 = primed_frames(&ctx, &mut value, &mut is_error);
        let title = resolve_string_locale("import_week_start", "zh-CN");
        let title_pos = label_center(&frame1, &title);

        let mut action = JwShsmuStartDateAction::None;
        let mut frame2 = ctx.run_ui(click_at(title_pos), |ui| {
            action = show_jw_shsmu_start_date(
                ui.ctx(),
                &scheme(),
                UiStyle::Classic,
                false,
                None,
                &mut value,
                &mut is_error,
                "zh-CN",
            );
        });
        frame2.textures_delta.clear();
        assert_eq!(action, JwShsmuStartDateAction::None);
    }
}
