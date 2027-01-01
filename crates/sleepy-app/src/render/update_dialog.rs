//! G10-004 步骤4: 关于页更新弹窗(基线 UpdateChangelogDialog.kt:46-215 弹窗
//! 结构/按钮布局, :225-292 MarkdownChangelog 更新日志排版; AboutScreen.kt
//! :606-617 回调接线由调用方 route_seam/mine_about.rs 负责)。
//!
//! 平台差异: 桌面不能装 APK, 没有 Downloading/Installing 真实流程——这两态
//! 本来就不会由桌面状态机产生(`route_seam::mine_about` 只会落
//! Idle/Checking/NoUpdate(瞬时)/UpdateAvailable/Failed), 本模块按
//! `UpdateDialogView::buttons` 实际出现的两种组合绘制(取消+下载 /
//! 取消+重试), 不单独处理 Downloading/Installing 分支。「下载」按钮改为
//! 用系统浏览器打开 release 页后回到 Idle, 真实打开动作与回落状态交给调用方
//! (`UpdateDialogOutcome::Primary` 只报告"主按钮被点", 不代自己决策该做
//! 下载还是重试——那取决于调用方持有的真实 `UpdateUiState`)。
//!
//! 弹窗容器沿用 `render/time_picker_field.rs` 的 `egui::Modal` 先例:
//! 带遮罩, 点遮罩或 Esc 关闭(`Modal::should_close()`), 宽度按
//! `DIALOG_MIN/MAX_WIDTH_DP`(280/560) 夹视口宽, 圆角/内边距/底色与
//! `jw_catalog_notice.rs`/`import.rs` 同款 Frame。

use egui::{Color32, Margin};

use crate::render::strings::resolve_string;
use crate::screens::mine::about::{
    markdown_parse, markdown_parse_inline, update_dialog_view, MarkdownBlock, MarkdownInline,
    UpdateDialogButton, UpdateUiState,
};
use crate::theme::fonts::bold_family;
use crate::theme::palette::WakeUpColorScheme;
use crate::theme::shape::{corner_radius, ShapeToken};
use crate::theme::type_scale::{text_format, TypeToken};

const DIALOG_MIN_WIDTH_DP: f32 = 280.0;
const DIALOG_MAX_WIDTH_DP: f32 = 560.0;
const DIALOG_PADDING_DP: f32 = 24.0;
const WINDOW_EDGE_MARGIN_DP: f32 = 24.0;
const BUTTON_GAP_DP: f32 = 8.0;
const BUTTON_HEIGHT_DP: f32 = 40.0;
const CHANGELOG_MAX_HEIGHT_DP: f32 = 320.0;

/// 弹窗出口: 调用方据此驱动 `ShellApp::about_update_state`(桌面平台差异
/// 见文件头), 本模块不直接改调用方状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateDialogOutcome {
    /// 本帧未关闭/未点按钮, 调用方不需动作。
    None,
    /// 点了取消 / 挡板 / Esc——回 Idle。
    Dismiss,
    /// 点了主按钮(下载或重试, 具体含义由调用方按当前状态决定)。
    Primary,
}

/// `bold` = true 时字体族换 `bold_family()`(安卓 `FontWeight.Bold`), 字号/行高
/// 不变(:63 titleLarge 加粗标题, MarkdownChangelog 的 1/2/3 级标题同款)。
fn styled_label(ui: &mut egui::Ui, text: &str, token: TypeToken, color: Color32, bold: bool) {
    let mut format = text_format(token);
    if bold {
        format.font_id.family = bold_family();
    }
    format.color = color;
    ui.label(egui::text::LayoutJob::single_section(
        text.to_string(),
        format,
    ));
}

fn heading_token(level: usize) -> TypeToken {
    match level {
        1 => TypeToken::TitleLarge,
        2 => TypeToken::TitleMedium,
        _ => TypeToken::TitleSmall,
    }
}

/// 行内粗体/代码/链接(MarkdownChangelog :inlineAnnotated 折算): 桌面无
/// `AnnotatedString`, 用同一个 `LayoutJob` 的多个 section 拼接同等效果——
/// 粗体换 `bold_family()`, 代码换等宽族, 链接换主色加下划线, 纯文本保持
/// 行内基底色。
fn inline_job(
    spans: &[MarkdownInline],
    text_color: Color32,
    accent_color: Color32,
) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    for span in spans {
        let mut format = text_format(TypeToken::BodySmall);
        match span {
            MarkdownInline::Text(text) => {
                format.color = text_color;
                job.append(text, 0.0, format);
            }
            MarkdownInline::Bold(text) => {
                format.color = text_color;
                format.font_id.family = bold_family();
                job.append(text, 0.0, format);
            }
            MarkdownInline::Code(text) => {
                format.color = text_color;
                format.font_id.family = egui::FontFamily::Monospace;
                job.append(text, 0.0, format);
            }
            MarkdownInline::Link(text, _url) => {
                format.color = accent_color;
                format.underline = egui::Stroke::new(1.0, accent_color);
                job.append(text, 0.0, format);
            }
        }
    }
    job
}

/// 更新日志排版(MarkdownChangelog :225-258 折算): 标题 1/2/3 级分别
/// titleLarge/titleMedium/titleSmall(上 10 下 2); 列表项左 6 上下 2, 圆点
/// 主色, 圆点与文字间距 8; 段落上下 2。
fn paint_changelog(ui: &mut egui::Ui, markdown: &str, text_color: Color32, accent_color: Color32) {
    // 默认竖排 item_spacing.y(4.0)会叠加到块间手写的 add_space(2.0)/(10.0)上,
    // 清零后间距只由各块自己的 add_space 决定。
    ui.spacing_mut().item_spacing.y = 0.0;
    for block in markdown_parse(markdown) {
        match block {
            MarkdownBlock::Heading(level, text) => {
                ui.add_space(10.0);
                styled_label(ui, &text, heading_token(level), text_color, true);
                ui.add_space(2.0);
            }
            MarkdownBlock::Bullet(items) => {
                for item in items {
                    ui.add_space(2.0);
                    // 圆点与文字顶端对齐(horizontal_top); 行内 item_spacing.x 清零,
                    // 左缩进/圆点-文字间距一律按手写 add_space(6.0)/add_space(8.0)
                    // 走, 不叠加默认 8.0(AboutScreen.kt 列表项左 6 上下 2, 圆点与
                    // 文字间距 8)。文字占满剩余宽度并换行, 续行回到文字首行左缘而
                    // 不是圆点下方——用嵌套 ui.vertical 把宽度钉在剩余宽, 再对
                    // Label 显式 .wrap()(订正前裸放进横排会把长条目撑出弹窗)。
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        ui.add_space(6.0);
                        styled_label(ui, "\u{2022}", TypeToken::BodySmall, accent_color, false);
                        ui.add_space(8.0);
                        let text_w = ui.available_width();
                        let job =
                            inline_job(&markdown_parse_inline(&item), text_color, accent_color);
                        ui.vertical(|ui| {
                            ui.set_width(text_w);
                            ui.add(egui::Label::new(job).wrap());
                        });
                    });
                    ui.add_space(2.0);
                }
            }
            MarkdownBlock::Paragraph(text) => {
                ui.add_space(2.0);
                let job = inline_job(&markdown_parse_inline(&text), text_color, accent_color);
                ui.label(job);
                ui.add_space(2.0);
            }
        }
    }
}

fn action_button(
    ui: &mut egui::Ui,
    label: &str,
    fill: Color32,
    text_color: Color32,
    width: f32,
) -> bool {
    let mut format = text_format(TypeToken::LabelLarge);
    format.color = text_color;
    let job = egui::text::LayoutJob::single_section(label.to_string(), format);
    let button = egui::Button::new(egui::WidgetText::from(job))
        .fill(fill)
        .stroke(egui::Stroke::NONE)
        .corner_radius(corner_radius(ShapeToken::Large))
        .min_size(egui::vec2(width, BUTTON_HEIGHT_DP));
    ui.add_sized([width, BUTTON_HEIGHT_DP], button).clicked()
}

/// 绘制本帧更新弹窗(`state` 非 `UpdateAvailable`/`Failed` 时不绘制, 返回
/// `None`)。调用方只在关于页绘制时调用本函数(`route_seam/mine_about.rs`)。
pub fn paint_update_dialog(
    ctx: &egui::Context,
    scheme: &WakeUpColorScheme,
    state: &UpdateUiState,
) -> UpdateDialogOutcome {
    let view = update_dialog_view(state, false);
    if !view.visible {
        return UpdateDialogOutcome::None;
    }
    let mut outcome = UpdateDialogOutcome::None;
    let dialog_width = ctx
        .viewport_rect()
        .width()
        .clamp(DIALOG_MIN_WIDTH_DP, DIALOG_MAX_WIDTH_DP)
        .min((ctx.viewport_rect().width() - 2.0 * WINDOW_EDGE_MARGIN_DP).max(0.0));
    let content_width = (dialog_width - 2.0 * DIALOG_PADDING_DP).max(0.0);
    let dialog_frame = egui::Frame::new()
        .fill(scheme.surface_container_high)
        .corner_radius(corner_radius(ShapeToken::ExtraLarge))
        .inner_margin(Margin::same(DIALOG_PADDING_DP as i8));
    let title = resolve_string(view.title_key).replacen("%1$s", &view.version, 1);
    let is_retry = view.buttons.contains(&UpdateDialogButton::Retry);
    let primary_label = if is_retry {
        resolve_string("update_retry")
    } else {
        resolve_string("update_download")
    };
    if let Some(theme) = crate::render::dialog_shell::current_dialog_theme(ctx)
        .filter(|theme| theme.style == crate::shell::nav::UiStyle::LiquidGlass)
    {
        use crate::render::dialog_actions::{
            show_dialog_actions, DialogActionChoice, DialogActionSpec,
        };
        let (response, action) = crate::render::dialog_shell::themed_dialog(
            ctx,
            scheme,
            theme,
            egui::Id::unique("about_update_dialog"),
            &title,
            |ui, _| {
                if let Some(message) = &view.fail_message {
                    crate::render::dialog_shell::glass_body_label(
                        ui,
                        &resolve_string("update_download_failed").replacen("%1$s", message, 1),
                        scheme.error,
                    );
                    ui.add_space(8.0);
                }
                paint_changelog(
                    ui,
                    &view.changelog,
                    scheme.on_surface_variant,
                    scheme.primary,
                );
            },
            |ui, width, ()| {
                show_dialog_actions(
                    ui,
                    scheme,
                    &DialogActionSpec {
                        dismiss: Some(&resolve_string("update_cancel")),
                        third: None,
                        confirm: &primary_label,
                        destructive: false,
                        third_destructive: false,
                    },
                    width,
                )
            },
        );
        return match action {
            Some(DialogActionChoice::Confirm) => UpdateDialogOutcome::Primary,
            Some(DialogActionChoice::Dismiss | DialogActionChoice::Third) => {
                UpdateDialogOutcome::Dismiss
            }
            None if crate::render::dialog_shell::dismiss_requested(&response) => {
                UpdateDialogOutcome::Dismiss
            }
            None => UpdateDialogOutcome::None,
        };
    }
    let modal = egui::Modal::new(egui::Id::unique("about_update_dialog"))
        .frame(dialog_frame)
        .show(ctx, |ui| {
            ui.set_width(content_width);
            ui.vertical(|ui| {
                // 标题→正文→按钮行的间距按手写 add_space 数值为准, 不叠加默认
                // 竖排 item_spacing.y(4.0)。
                ui.spacing_mut().item_spacing.y = 0.0;
                styled_label(ui, &title, TypeToken::TitleLarge, scheme.on_surface, true);
                ui.add_space(8.0);
                egui::ScrollArea::vertical()
                    .max_height(CHANGELOG_MAX_HEIGHT_DP)
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        if let Some(message) = &view.fail_message {
                            styled_label(
                                ui,
                                &resolve_string("update_download_failed")
                                    .replacen("%1$s", message, 1),
                                TypeToken::BodyMedium,
                                scheme.error,
                                false,
                            );
                            ui.add_space(8.0);
                        }
                        if !view.changelog.is_empty() {
                            paint_changelog(
                                ui,
                                &view.changelog,
                                scheme.on_surface_variant,
                                scheme.primary,
                            );
                        }
                    });
                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = BUTTON_GAP_DP;
                    let available = ui.available_width();
                    let button_width = (available - BUTTON_GAP_DP) / 2.0;
                    if action_button(
                        ui,
                        &resolve_string("update_cancel"),
                        scheme.secondary_container,
                        scheme.on_secondary_container,
                        button_width,
                    ) {
                        outcome = UpdateDialogOutcome::Dismiss;
                    }
                    if action_button(
                        ui,
                        &primary_label,
                        scheme.primary,
                        scheme.on_primary,
                        button_width,
                    ) {
                        outcome = UpdateDialogOutcome::Primary;
                    }
                });
            });
        });
    if matches!(outcome, UpdateDialogOutcome::None) && modal.should_close() {
        outcome = UpdateDialogOutcome::Dismiss;
    }
    outcome
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::fonts::install_fonts;
    use crate::theme::palette::light_scheme;
    use egui::{Pos2, Rect};

    fn app_ctx() -> egui::Context {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        ctx.all_styles_mut(|style| style.animation_time = 0.0);
        ctx
    }

    fn screen_input(events: Vec<egui::Event>) -> egui::RawInput {
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(900.0, 700.0))),
            events,
            ..Default::default()
        }
    }

    /// 找弹窗底色矩形(`surface_container_high`), 与 `time_picker_field`
    /// 测试同一手法。
    fn find_rect_by_fill(output: &egui::FullOutput, fill: Color32) -> Option<Rect> {
        output.shapes.iter().find_map(|c| match &c.shape {
            egui::Shape::Rect(r) if r.fill == fill => Some(r.rect),
            _ => None,
        })
    }

    fn update_available_state() -> UpdateUiState {
        UpdateUiState::UpdateAvailable {
            version: "9.9.9".into(),
            changelog: "## 新特性\n- 支持**粗体**与`代码`\n\n修复了一些问题。".into(),
            url: "https://example.invalid/app.apk".into(),
        }
    }

    fn failed_state() -> UpdateUiState {
        UpdateUiState::Failed {
            message: "网络错误".into(),
            version: String::new(),
            changelog: String::new(),
            url: String::new(),
            is_check_failure: true,
        }
    }

    #[test]
    fn narrow_update_dialog_keeps_window_margins() {
        for width in [280.0, 360.0, 480.0] {
            let ctx = app_ctx();
            for frame in 0..4 {
                let mut input = screen_input(vec![]);
                input.screen_rect = Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(width, 700.0)));
                input.time = Some(f64::from(frame));
                let mut output = ctx.run_ui(input, |ui| {
                    paint_update_dialog(ui.ctx(), &light_scheme(), &update_available_state());
                });
                output.textures_delta.clear();
                if frame == 3 {
                    let rect =
                        find_rect_by_fill(&output, light_scheme().surface_container_high).unwrap();
                    assert!(rect.left() >= WINDOW_EDGE_MARGIN_DP - 0.5);
                    assert!(rect.right() <= width - WINDOW_EDGE_MARGIN_DP + 0.5);
                }
            }
        }
    }

    #[test]
    fn failed_download_retains_supplied_version_in_title() {
        let ctx = app_ctx();
        let state = UpdateUiState::Failed {
            message: resolve_string("error_unknown"),
            version: "9.9.9".into(),
            changelog: String::new(),
            url: "https://example.invalid/release".into(),
            is_check_failure: false,
        };
        let output = settled_output(&ctx, &light_scheme(), &state);
        let title = resolve_string("update_found_title").replacen("%1$s", "9.9.9", 1);
        assert!(output.shapes.iter().any(
            |shape| matches!(&shape.shape, egui::Shape::Text(text) if text.galley.job.text == title)
        ));
        assert_eq!(
            update_dialog_view(&state, false).retry_is_recheck,
            Some(false)
        );
        assert!(update_dialog_view(&failed_state(), false)
            .version
            .is_empty());
    }

    #[test]
    fn scoped_glass_update_uses_shared_pane() {
        use crate::render::dialog_shell::{with_dialog_theme, DialogTheme};
        let ctx = app_ctx();
        for frame in 0..4 {
            let mut input = screen_input(vec![]);
            input.time = Some(f64::from(frame));
            let mut output = ctx.run_ui(input, |ui| {
                with_dialog_theme(
                    ui.ctx(),
                    DialogTheme {
                        style: crate::shell::nav::UiStyle::LiquidGlass,
                        dark: false,
                        tier: None,
                    },
                    || {
                        paint_update_dialog(ui.ctx(), &light_scheme(), &update_available_state());
                    },
                );
            });
            output.textures_delta.clear();
            if frame == 3 {
                assert!(output.shapes.iter().any(|entry| matches!(&entry.shape, egui::Shape::Rect(rect) if rect.corner_radius.nw == 34 && (rect.rect.width() - 320.0).abs() < 0.5)));
            }
        }
    }

    /// egui `Modal` 首帧只排布不可见, 空画两帧(关动画后)让弹窗与按钮尺寸
    /// 落定, 再据此断言——与 `time_picker_field`/main.rs 既有弹窗测试先例
    /// 一致做法。
    fn settled_output(
        ctx: &egui::Context,
        scheme: &WakeUpColorScheme,
        state: &UpdateUiState,
    ) -> egui::FullOutput {
        let mut warm = ctx.run_ui(screen_input(vec![]), |ui| {
            let _ = paint_update_dialog(ui.ctx(), scheme, state);
        });
        warm.textures_delta.clear();
        let mut settled = ctx.run_ui(screen_input(vec![]), |ui| {
            let _ = paint_update_dialog(ui.ctx(), scheme, state);
        });
        settled.textures_delta.clear();
        settled
    }

    fn click_at(
        ctx: &egui::Context,
        scheme: &WakeUpColorScheme,
        state: &UpdateUiState,
        pos: Pos2,
    ) -> UpdateDialogOutcome {
        let mut outcome = UpdateDialogOutcome::None;
        for event in [
            egui::Event::PointerMoved(pos),
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::default(),
            },
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::default(),
            },
        ] {
            let mut output = ctx.run_ui(screen_input(vec![event]), |ui| {
                outcome = paint_update_dialog(ui.ctx(), scheme, state);
            });
            output.textures_delta.clear();
        }
        outcome
    }

    #[test]
    fn idle_state_paints_nothing() {
        let ctx = app_ctx();
        let scheme = light_scheme();
        let mut output = ctx.run_ui(screen_input(vec![]), |ui| {
            assert_eq!(
                paint_update_dialog(ui.ctx(), &scheme, &UpdateUiState::Idle),
                UpdateDialogOutcome::None
            );
        });
        output.textures_delta.clear();
        assert!(find_rect_by_fill(&output, scheme.surface_container_high).is_none());
    }

    #[test]
    fn update_available_shows_dialog_and_version_title() {
        let ctx = app_ctx();
        let scheme = light_scheme();
        let state = update_available_state();
        let output = settled_output(&ctx, &scheme, &state);
        let dialog_rect = find_rect_by_fill(&output, scheme.surface_container_high)
            .expect("UpdateAvailable 态应画出弹窗底色矩形");
        assert!(dialog_rect.width() > 0.0);
        let title = resolve_string("update_found_title").replacen("%1$s", "9.9.9", 1);
        let has_title_text = output
            .shapes
            .iter()
            .any(|c| matches!(&c.shape, egui::Shape::Text(t) if t.galley.job.text == title));
        assert!(has_title_text, "标题文案 {title} 应被排版画出");
    }

    #[test]
    fn update_available_primary_button_click_reports_primary() {
        let ctx = app_ctx();
        let scheme = light_scheme();
        let state = update_available_state();
        let output = settled_output(&ctx, &scheme, &state);
        let primary_rect = find_rect_by_fill(&output, scheme.primary)
            .expect("UpdateAvailable 态应有主按钮(primary 底色)");
        let outcome = click_at(&ctx, &scheme, &state, primary_rect.center());
        assert_eq!(outcome, UpdateDialogOutcome::Primary);
    }

    #[test]
    fn update_available_cancel_button_click_reports_dismiss() {
        let ctx = app_ctx();
        let scheme = light_scheme();
        let state = update_available_state();
        let output = settled_output(&ctx, &scheme, &state);
        let cancel_rect = find_rect_by_fill(&output, scheme.secondary_container)
            .expect("UpdateAvailable 态应有取消按钮(secondaryContainer 底色)");
        let outcome = click_at(&ctx, &scheme, &state, cancel_rect.center());
        assert_eq!(outcome, UpdateDialogOutcome::Dismiss);
    }

    #[test]
    fn esc_closes_dialog_as_dismiss() {
        let ctx = app_ctx();
        let scheme = light_scheme();
        let state = update_available_state();
        let _ = settled_output(&ctx, &scheme, &state);
        let mut outcome = UpdateDialogOutcome::None;
        let mut output = ctx.run_ui(
            screen_input(vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::default(),
            }]),
            |ui| {
                outcome = paint_update_dialog(ui.ctx(), &scheme, &state);
            },
        );
        output.textures_delta.clear();
        assert_eq!(outcome, UpdateDialogOutcome::Dismiss);
    }

    #[test]
    fn failed_state_primary_button_reports_primary_for_retry() {
        let ctx = app_ctx();
        let scheme = light_scheme();
        let state = failed_state();
        let output = settled_output(&ctx, &scheme, &state);
        let primary_rect = find_rect_by_fill(&output, scheme.primary)
            .expect("Failed 态应有主按钮(重试, primary 底色)");
        let outcome = click_at(&ctx, &scheme, &state, primary_rect.center());
        assert_eq!(outcome, UpdateDialogOutcome::Primary);
    }

    /// 步骤5: 窄视口(360)下一条很长的列表项不应把弹窗内容撑宽超过设定宽度,
    /// 且应折成两行以上(订正前裸放进横排不换行, 会把长条目冲出弹窗)。
    #[test]
    fn long_bullet_item_wraps_without_exceeding_dialog_width() {
        let ctx = app_ctx();
        let scheme = light_scheme();
        let state = UpdateUiState::UpdateAvailable {
            version: "9.9.9".into(),
            changelog: "- 这是一条非常非常非常非常非常非常非常非常非常非常非常非常非常非常非常非常长的更新日志列表项, 用来验证窄视口下文字会换行而不是把弹窗撑宽"
                .into(),
            url: "https://example.invalid/app.apk".into(),
        };
        let narrow_input = |events: Vec<egui::Event>| egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(360.0, 900.0))),
            events,
            ..Default::default()
        };
        let mut warm = ctx.run_ui(narrow_input(vec![]), |ui| {
            let _ = paint_update_dialog(ui.ctx(), &scheme, &state);
        });
        warm.textures_delta.clear();
        let mut settled = ctx.run_ui(narrow_input(vec![]), |ui| {
            let _ = paint_update_dialog(ui.ctx(), &scheme, &state);
        });
        settled.textures_delta.clear();

        let dialog_rect = find_rect_by_fill(&settled, scheme.surface_container_high)
            .expect("UpdateAvailable 态应画出弹窗底色矩形");
        let expected_max_width = 360.0_f32.clamp(DIALOG_MIN_WIDTH_DP, DIALOG_MAX_WIDTH_DP);
        assert!(
            dialog_rect.width() <= expected_max_width + 0.5,
            "弹窗宽 {} 不应超过设定宽度 {expected_max_width}",
            dialog_rect.width()
        );

        let bullet_rows = settled
            .shapes
            .iter()
            .filter_map(|c| match &c.shape {
                egui::Shape::Text(t) if t.galley.rows.len() > 1 => Some(t.galley.rows.len()),
                _ => None,
            })
            .max();
        assert!(
            bullet_rows.is_some_and(|rows| rows >= 2),
            "长列表项应排成两行以上, 实际: {bullet_rows:?}"
        );
    }

    #[test]
    fn failed_state_shows_error_colored_message() {
        let ctx = app_ctx();
        let scheme = light_scheme();
        let state = failed_state();
        let output = settled_output(&ctx, &scheme, &state);
        let expected = resolve_string("update_download_failed").replacen("%1$s", "网络错误", 1);
        let has_error_text = output.shapes.iter().any(|c| match &c.shape {
            egui::Shape::Text(t) if t.galley.job.text == expected => t
                .galley
                .job
                .sections
                .first()
                .is_some_and(|s| s.format.color == scheme.error),
            _ => false,
        });
        assert!(has_error_text, "失败态应有 error 色文案 {expected}");
    }
}
