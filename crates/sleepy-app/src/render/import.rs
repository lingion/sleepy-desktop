//! render-1 义务4: screens-5 导入预览/入口/草稿箱绘制接线。
//! 决策唯一真源 = screens/import/{preview_ui,entry,draft_box,ai_prompt,receiver}
//! 已锁模型, 本文件只做像素折算与绘制, 禁发明基线没有的界面。
//! 基线视觉证据(冻结 b356e2349, 行号随模型注释):
//! - ImportSheet.kt L1410 标题列 spacedBy 6; L1430 正文列 spacedBy 14;
//!   L1438 指标卡行 spacedBy 8; L1787 指标卡 pad v12/h10 内 spacedBy 4;
//!   L1469/1523/1555/1592 分区 pad 14; L1491/1556/1593 警示区 spacedBy 6;
//!   L1760 开关行 spacedBy 10; L1702 动作列 spacedBy 12; L1722 按钮行 spacedBy 8;
//!   L1665-1667 玻璃动作 inset 16; L1434 红条 pad 12;
//!   以上全部走 preview_ui::LAYOUT 单点, 本层零第二份数值。
//! - 徽章/分区容器 token(primaryContainer/errorContainer/secondaryContainer/
//!   tertiaryContainer/surfaceContainer)按色板角色折算; 前景显式 token 优先,
//!   否则 container 配对(onXxxContainer, surfaceContainer 配 onSurface)。
//! - 入口行序/启用态走 ImportEntryState::rows 单点; 草稿箱行序走 DraftBox::rows
//!   单点(updatedAt DESC), 基线无列表 Composable, 按 DAO 模型渲染(建模已锁)。
//! - AI 提示词入口只复制 ai_prompt::AI_PROMPT_TEXT(资源单点), 不重排文案。

use egui::Color32;

use crate::screens::import::diag_progress::DiagDumpProgress;
use crate::screens::import::draft_box::DraftBox;
use crate::screens::import::entry::{EntryKind, ImportEntryState};
use crate::screens::import::preview_ui::{
    preview_info_rows, preview_metrics, preview_subtitle, preview_title, PreviewAction,
    PreviewDialogState, PreviewSection, LAYOUT,
};
use crate::theme::palette::WakeUpColorScheme;
use crate::theme::shape::{corner_radius, ShapeToken};
use crate::theme::type_scale::{text_format, TypeToken};
use sleepy_jw::pipeline::preview::ImportPreview;

/// 容器 token → 色板角色色。未知 token 回退 surfaceContainer(防御, 模型只发已知 token)。
pub fn preview_container_color(scheme: &WakeUpColorScheme, token: &str) -> Color32 {
    match token {
        "primaryContainer" => scheme.primary_container,
        "onPrimaryContainer" => scheme.on_primary_container,
        "errorContainer" => scheme.error_container,
        "onErrorContainer" => scheme.on_error_container,
        "secondaryContainer" => scheme.secondary_container,
        "onSecondaryContainer" => scheme.on_secondary_container,
        "tertiaryContainer" => scheme.tertiary_container,
        "onTertiaryContainer" => scheme.on_tertiary_container,
        "surfaceContainer" => scheme.surface_container,
        _ => scheme.surface_container,
    }
}

/// 分区前景: 显式 fg token 优先; 否则 container 配对 onXxx,
/// surfaceContainer 配 onSurface(基线其余分区无显式字色)。
pub fn section_foreground(scheme: &WakeUpColorScheme, section: &PreviewSection) -> Color32 {
    if let Some(fg) = section.fg {
        return preview_container_color(scheme, fg);
    }
    match section.container {
        "primaryContainer" => scheme.on_primary_container,
        "errorContainer" => scheme.on_error_container,
        "secondaryContainer" => scheme.on_secondary_container,
        "tertiaryContainer" => scheme.on_tertiary_container,
        _ => scheme.on_surface,
    }
}

fn styled_label(ui: &mut egui::Ui, text: &str, token: TypeToken, color: Color32) {
    let mut format = text_format(token);
    format.color = color;
    let job = egui::text::LayoutJob::single_section(text.to_string(), format);
    ui.add(egui::Label::new(job));
}

/// 预览弹窗帧动作。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewPaintAction {
    Cancel,
    /// apply() 单点输出 (backup_original, append_conflicts)。
    Apply {
        backup_original: bool,
        append_conflicts: bool,
    },
    ToggleBackup(bool),
    ToggleAppend(bool),
    ToggleDiagnostics,
    ExportDiagnostics,
}

/// 导入预览弹窗(ImportSheet L1395-1743 消费面):
/// 标题/副标题 → 指标卡行 → 正文分区(滚动区) → 诊断折叠 → 钉住动作区。
/// 状态机全部走 PreviewDialogState 单点, 本层只画与回传。
pub fn show_import_preview(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    preview: &ImportPreview,
    state: &mut PreviewDialogState,
    target_table_name: &str,
    parser_warning: Option<&str>,
    has_export_hook: bool,
) -> Option<PreviewPaintAction> {
    let mut action = None;
    // 标题列(L1410 spacedBy 6): preview_title + subtitle。
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = LAYOUT.title_spacing_dp;
        styled_label(
            ui,
            preview_title(),
            TypeToken::TitleMedium,
            scheme.on_surface,
        );
        let (subtitle, is_new) = preview_subtitle(preview.target_table_id, target_table_name);
        let subtitle_color = if is_new {
            scheme.primary
        } else {
            scheme.on_surface_variant
        };
        styled_label(ui, &subtitle, TypeToken::BodySmall, subtitle_color);
    });
    ui.add_space(LAYOUT.body_spacing_dp);
    // 指标卡行(L1438 spacedBy 8; L1787 pad v12/h10 内 spacedBy 4)。
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = LAYOUT.metric_row_gap_dp;
        for card in preview_metrics(preview) {
            egui::Frame::new()
                .fill(preview_container_color(scheme, card.bg))
                .inner_margin(egui::Margin::symmetric(
                    LAYOUT.metric_card_padding_h_dp as i8,
                    LAYOUT.metric_card_padding_v_dp as i8,
                ))
                .show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = LAYOUT.metric_card_spacing_dp;
                        let fg = preview_container_color(scheme, card.fg);
                        styled_label(ui, &card.value, TypeToken::TitleMedium, fg);
                        styled_label(ui, card.label, TypeToken::LabelSmall, fg);
                    });
                });
        }
    });
    ui.add_space(LAYOUT.body_spacing_dp);
    // 正文分区(滚动区; 分区序 = preview_sections_with_warning 单点)。
    let sections =
        crate::screens::import::preview_ui::preview_sections_with_warning(preview, parser_warning);
    egui::ScrollArea::vertical()
        .max_height(ui.available_height() - 140.0)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = LAYOUT.body_spacing_dp;
            for section in &sections {
                let fg = section_foreground(scheme, section);
                let pad = if section.kind
                    == crate::screens::import::preview_ui::PreviewSectionKind::ParserWarning
                {
                    LAYOUT.parser_warning_padding_dp
                } else {
                    LAYOUT.section_padding_dp
                };
                egui::Frame::new()
                    .fill(preview_container_color(scheme, section.container))
                    .inner_margin(egui::Margin::same(pad as i8))
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                            let gap = match section.kind {
                                crate::screens::import::preview_ui::PreviewSectionKind::Info
                                | crate::screens::import::preview_ui::PreviewSectionKind::Conflicts => {
                                    LAYOUT.section_spacing_dp
                                }
                                _ => LAYOUT.warning_section_spacing_dp,
                            };
                            ui.spacing_mut().item_spacing.y = gap;
                            if let Some(title) = &section.title {
                                styled_label(ui, title, TypeToken::TitleSmall, fg);
                            }
                            if let Some(hint) = &section.hint {
                                styled_label(ui, hint, TypeToken::BodySmall, fg);
                            }
                            if section.kind
                                == crate::screens::import::preview_ui::PreviewSectionKind::Info
                            {
                                // Info 区键值行(preview_info_rows 单点)。
                                for row in preview_info_rows(preview) {
                                    ui.horizontal(|ui| {
                                        styled_label(ui, row.label, TypeToken::BodySmall, scheme.on_surface_variant);
                                        styled_label(ui, &row.value, TypeToken::BodySmall, fg);
                                    });
                                }
                            }
                            for item in &section.items {
                                if section.monospace {
                                    // 丢行原文等宽呈现(L1568 monospace 标记), 字族 Monospace。
                                    ui.add(egui::Label::new(egui::RichText::new(item).monospace().color(fg)));
                                } else {
                                    styled_label(ui, item, TypeToken::BodySmall, fg);
                                }
                            }
                            if let Some(overflow) = &section.overflow {
                                styled_label(ui, overflow, TypeToken::LabelSmall, scheme.on_surface_variant);
                            }
                        });
                    });
            }
        });
    // 诊断折叠行(L1616-1654): diagnostics_row 单点。
    if let Some(diag) = state.diagnostics_row(has_export_hook) {
        if ui.link(diag.toggle_label).clicked() {
            action = Some(PreviewPaintAction::ToggleDiagnostics);
        }
        if let Some(export_label) = diag.export_label {
            if ui
                .add_enabled(diag.export_enabled, egui::Button::new(export_label))
                .clicked()
            {
                action = Some(PreviewPaintAction::ExportDiagnostics);
            }
        }
    }
    // P2-4 (b): 基线 ImportPreviewDialog(ImportSheet.kt:1388)无 dumpProgress 入参, 导出经
    // onExportDiagnostics 回到 Activity, 进度卡只在 Activity 级弹窗内
    // (JwImportActivity.kt:1426-1442/:1508-1551); 本弹窗不画进度卡。
    // 钉住动作区(L1657-1743): 恒在滚动区外, 开关组 + 取消/确认。
    let pinned = state.pinned_actions(preview.target_table_id);
    ui.add_space(LAYOUT.action_column_gap_dp);
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = LAYOUT.action_column_gap_dp;
        for switch in &pinned.switches {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = LAYOUT.switch_row_gap_dp;
                let mut checked = switch.checked;
                ui.add_enabled(switch.enabled, egui::Checkbox::new(&mut checked, ""));
                ui.vertical(|ui| {
                    styled_label(ui, switch.title, TypeToken::BodyMedium, scheme.on_surface);
                    styled_label(
                        ui,
                        switch.subtitle,
                        TypeToken::BodySmall,
                        scheme.on_surface_variant,
                    );
                });
                if checked != switch.checked {
                    action = Some(match switch.id {
                        "backup" => PreviewPaintAction::ToggleBackup(checked),
                        _ => PreviewPaintAction::ToggleAppend(checked),
                    });
                }
            });
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = LAYOUT.action_row_gap_dp;
            for button in &pinned.buttons {
                match button {
                    PreviewAction::Cancel => {
                        if ui
                            .add_enabled(pinned.cancel_enabled, egui::Button::new("取消"))
                            .clicked()
                        {
                            action = Some(PreviewPaintAction::Cancel);
                        }
                    }
                    PreviewAction::Apply => {
                        if ui
                            .add_enabled(
                                pinned.apply_enabled,
                                egui::Button::new("确认").fill(scheme.primary),
                            )
                            .clicked()
                        {
                            if let Some((backup, append)) = state.apply() {
                                action = Some(PreviewPaintAction::Apply {
                                    backup_original: backup,
                                    append_conflicts: append,
                                });
                            }
                        }
                    }
                }
            }
        });
    });
    action
}

/// P3-1 进度卡组件单点(控制器裁决 a/d): 错误弹窗卡规格逐值对位
/// JwImportActivity.kt:1508-1551; 报告弹窗卡(:1426-1442)归后续版本时复用本单点。
/// - Card(fillMaxWidth, containerColor surfaceContainerHigh :1514, elevation
///   6dp :1516); 形状 = CardDefaults medium 12(Theme.kt:343); 阴影按 float_host
///   折算先例(blur = elevation dp, 黑 alpha 0.30, 零偏移)。
/// - Column padding 16(:1518): 步骤 labelLarge onSurfaceVariant(:1519-1527)
///   → 4dp → 阶段 titleSmall onSurface(:1529-1533) → 8dp → 线性进度
///   (:1535-1540) → 4dp → jw_diag_progress_percent labelMedium
///   onSurfaceVariant(:1542-1548)。
pub fn paint_diag_progress_card(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    progress: DiagDumpProgress,
    locale: &str,
) {
    egui::Frame::new()
        .fill(scheme.surface_container_high)
        .corner_radius(corner_radius(ShapeToken::Medium))
        .inner_margin(egui::Margin::same(16))
        .shadow(egui::epaint::Shadow {
            offset: [0, 0],
            blur: 6,
            spread: 0,
            color: Color32::from_black_alpha(77),
        })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 0.0;
            styled_label(
                ui,
                &progress.step_text(locale),
                TypeToken::LabelLarge,
                scheme.on_surface_variant,
            );
            ui.add_space(4.0);
            styled_label(
                ui,
                &progress.stage.label(locale),
                TypeToken::TitleSmall,
                scheme.on_surface,
            );
            ui.add_space(8.0);
            paint_linear_progress(
                ui,
                progress.percent() as f32 / 100.0,
                scheme.primary,
                scheme.surface_container,
            );
            ui.add_space(4.0);
            styled_label(
                ui,
                &progress.percent_text(locale),
                TypeToken::LabelMedium,
                scheme.on_surface_variant,
            );
        });
}

/// LinearProgressIndicator 等价(控制器裁决 a): fillMaxWidth 4dp 轨道铺
/// trackColor, 指示条 color 自左起占 progress 比例, 半高圆角。
fn paint_linear_progress(ui: &mut egui::Ui, fraction: f32, color: Color32, track: Color32) {
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 4.0), egui::Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, 2.0, track);
    let frac = fraction.clamp(0.0, 1.0);
    if frac > 0.0 {
        let filled =
            egui::Rect::from_min_size(rect.min, egui::vec2(rect.width() * frac, rect.height()));
        painter.rect_filled(filled, 2.0, color);
    }
}

/// 入口页帧动作: 行种类回传(路由/文件选择/粘贴解析归宿主)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryPaintAction {
    Row(EntryKind),
    TogglePaste,
    ParseText,
}

/// 导入入口页(AddTableScreen 消费面): 行序/启用态走 ImportEntryState::rows 单点。
/// inline_error: ImportSheet 路 true(错误入口页内联红字, 既有折算);
/// JwImportActivity 路 false(P2-4 a: 错误归 Activity 级 AlertDialog,
/// show_jw_error_dialog, 入口页不画)。
pub fn show_import_entry(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    state: &mut ImportEntryState,
    input_text: &mut String,
    adding_courses: bool,
    inline_error: bool,
) -> Option<EntryPaintAction> {
    let mut action = None;
    if state.shows_missing_target_hint() {
        styled_label(
            ui,
            &crate::render::strings::resolve_string("import_missing_target"),
            TypeToken::BodySmall,
            scheme.error,
        );
    }
    for row in state.rows() {
        let label = match row.kind {
            EntryKind::ExistingTables => "import_existing",
            EntryKind::JwDirect => "import_jw",
            EntryKind::PasteText => "import_paste",
            EntryKind::AiPrompt => "import_ai",
            EntryKind::Manual => crate::screens::import::entry::manual_entry_label(adding_courses),
            EntryKind::File => "import_file",
        };
        if ui
            .add_enabled(
                row.enabled,
                egui::Button::new(crate::render::strings::resolve_string(label)),
            )
            .clicked()
        {
            action = Some(if row.kind == EntryKind::PasteText {
                EntryPaintAction::TogglePaste
            } else {
                EntryPaintAction::Row(row.kind)
            });
        }
        if row.kind == EntryKind::PasteText && state.text_expanded() {
            ui.add(egui::TextEdit::multiline(input_text));
            if ui
                .add_enabled(
                    state.parse_enabled(),
                    egui::Button::new(crate::render::strings::resolve_string("import_parse")),
                )
                .clicked()
            {
                action = Some(EntryPaintAction::ParseText);
            }
        }
    }
    if inline_error {
        if let Some(error) = state.error_message() {
            styled_label(ui, error, TypeToken::BodySmall, scheme.error);
        }
    }
    action
}

/// Activity 级错误弹窗帧动作(JwImportActivity.kt:1476-1557)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JwErrorDialogAction {
    /// 「知道了」onConfirm(:1483)与 onDismissRequest(:1490): errorMsg = null,
    /// 只关弹窗不退出页面(#27 :1480)。
    Dismiss,
    /// 「导出排查全量包」onThird(:1485): exportDiagnosticDump(dumpSchool)。
    ExportDiagnostics,
}

/// M3 AlertDialog 默认量(material3 1.5.0-rc01, libs.versions.toml:6):
/// sizeIn(280..560) / DialogPadding 24 / TitlePadding bottom 16 /
/// TextPadding bottom 24; 容器 surfaceContainerHigh + extraLarge 28
/// (Theme.kt:338-345 「extraLarge 用官方 28(dialog/bottom sheet)」)。
const DIALOG_MIN_WIDTH_DP: f32 = 280.0;
const DIALOG_MAX_WIDTH_DP: f32 = 560.0;
const DIALOG_PADDING_DP: f32 = 24.0;
const DIALOG_TITLE_BOTTOM_DP: f32 = 16.0;
const DIALOG_TEXT_BOTTOM_DP: f32 = 24.0;

/// P2-4 (a): Activity 级错误 AlertDialog 宿主(JwImportActivity.kt:1474-1557)。
/// 标题 jw_error_dialog_title; text 槽 Column = 正文(heightIn max 320 +
/// verticalScroll, onSurfaceVariant :1494-1501) → 经典动作路 Spacer 20 +
/// DialogActionButtons(confirm「知道了」/ third「导出排查全量包」:1481-1487)
/// → dumpProgress 非空时 Spacer 12 + 进度卡单点(:1508-1551)。
/// nativeActions(:137 LiquidGlass 且有 glassHost)玻璃动作槽与 scrim/点外关闭
/// 窗口层按桌面导入弹窗同款经典 Area+Frame 折算(paint_import_dialogs 先例),
/// 玻璃光学分支归 CI。返回键(onDismissRequest)由宿主 Esc 链承接。
pub fn show_jw_error_dialog(
    ctx: &egui::Context,
    scheme: &WakeUpColorScheme,
    message: &str,
    dump_progress: Option<DiagDumpProgress>,
    locale: &str,
) -> Option<JwErrorDialogAction> {
    use crate::render::strings::resolve_string_locale;
    let mut action = None;
    let dialog_width = ctx
        .viewport_rect()
        .width()
        .clamp(DIALOG_MIN_WIDTH_DP, DIALOG_MAX_WIDTH_DP);
    let content_width = dialog_width - 2.0 * DIALOG_PADDING_DP;
    egui::Area::new(egui::Id::unique("jw_error_dialog"))
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(scheme.surface_container_high)
                .corner_radius(corner_radius(ShapeToken::ExtraLarge))
                .inner_margin(egui::Margin::same(DIALOG_PADDING_DP as i8))
                .show(ui, |ui| {
                    ui.set_width(content_width);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    styled_label(
                        ui,
                        &resolve_string_locale("jw_error_dialog_title", locale),
                        TypeToken::HeadlineSmall,
                        scheme.on_surface,
                    );
                    ui.add_space(DIALOG_TITLE_BOTTOM_DP);
                    egui::ScrollArea::vertical()
                        .id_salt("jw_error_dialog_message")
                        .max_height(320.0)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            styled_label(
                                ui,
                                message,
                                TypeToken::BodyMedium,
                                scheme.on_surface_variant,
                            );
                        });
                    ui.add_space(20.0);
                    let third = resolve_string_locale("jw_diag_export_btn", locale);
                    let confirm = resolve_string_locale("jw_err_dismiss", locale);
                    match dialog_action_buttons(ui, scheme, &third, &confirm, content_width) {
                        Some(DialogButton::Third) => {
                            action = Some(JwErrorDialogAction::ExportDiagnostics);
                        }
                        Some(DialogButton::Confirm) => action = Some(JwErrorDialogAction::Dismiss),
                        None => {}
                    }
                    if let Some(progress) = dump_progress {
                        ui.add_space(12.0);
                        paint_diag_progress_card(ui, scheme, progress, locale);
                    }
                    ui.add_space(DIALOG_TEXT_BOTTOM_DP);
                });
        });
    action
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DialogButton {
    Third,
    Confirm,
}

/// DialogButtonsLayoutPolicy(util/DialogButtonsLayoutPolicy.kt): 单键必需宽 =
/// 字符数 × 14(labelLarge CJK 单字, Bridge :75) + 32(:16), 键间 8(:19)。
const DIALOG_BUTTON_DP_PER_CHAR: f32 = 14.0;
const DIALOG_BUTTON_H_PADDING_DP: f32 = 32.0;
const DIALOG_BUTTON_ROW_GAP_DP: f32 = 8.0;
/// SleepyTheme.Buttons(Theme.kt:419-424): regularHeight 48, shape = large 16。
const DIALOG_BUTTON_HEIGHT_DP: f32 = 48.0;

fn dialog_button_required_width(label: &str) -> f32 {
    label.chars().count() as f32 * DIALOG_BUTTON_DP_PER_CHAR + DIALOG_BUTTON_H_PADDING_DP
}

/// DialogActionButtons 经典路(DialogActionButtons.kt:97-193)本弹窗形态:
/// 无 dismiss 键, 标签 [third, confirm]。fit → 横排按必需宽比分权重
/// (normalizedWeights), 第三键 secondaryContainer 在左、确认 primary 在右;
/// 放不下 → 整组竖排全宽(third → confirm), 任何情况不截断文字。
fn dialog_action_buttons(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    third: &str,
    confirm: &str,
    available: f32,
) -> Option<DialogButton> {
    let widths = [
        dialog_button_required_width(third),
        dialog_button_required_width(confirm),
    ];
    let total: f32 = widths.iter().sum();
    let horizontal = total + DIALOG_BUTTON_ROW_GAP_DP <= available;
    let specs = [
        (
            DialogButton::Third,
            third,
            scheme.secondary_container,
            scheme.on_secondary_container,
        ),
        (
            DialogButton::Confirm,
            confirm,
            scheme.primary,
            scheme.on_primary,
        ),
    ];
    let mut clicked = None;
    let mut block_button = |ui: &mut egui::Ui, index: usize, width: f32| {
        let (id, label, container, content) = specs[index];
        let mut format = text_format(TypeToken::LabelLarge);
        format.color = content;
        let job = egui::text::LayoutJob::single_section(label.to_string(), format);
        let button = egui::Button::new(egui::WidgetText::from(job))
            .fill(container)
            .stroke(egui::Stroke::NONE)
            .corner_radius(corner_radius(ShapeToken::Large))
            .min_size(egui::vec2(width, DIALOG_BUTTON_HEIGHT_DP));
        if ui
            .add_sized([width, DIALOG_BUTTON_HEIGHT_DP], button)
            .clicked()
        {
            clicked = Some(id);
        }
    };
    if horizontal {
        let row = available - DIALOG_BUTTON_ROW_GAP_DP;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = DIALOG_BUTTON_ROW_GAP_DP;
            for (index, width) in widths.iter().enumerate() {
                block_button(ui, index, row * width / total);
            }
        });
    } else {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = DIALOG_BUTTON_ROW_GAP_DP;
            for index in 0..specs.len() {
                block_button(ui, index, available);
            }
        });
    }
    clicked
}

/// 草稿箱帧动作。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DraftPaintAction {
    Restore(String),
    Delete(String),
}

/// 草稿箱(基线无列表 Composable, 按 DAO 模型渲染, 建模已锁):
/// 行序 = DraftBox::rows(updatedAt DESC), 空态文案 = empty_message 单点。
pub fn show_draft_box(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    drafts: &DraftBox,
    stamp_of: impl Fn(i64) -> String,
) -> Option<DraftPaintAction> {
    let mut action = None;
    styled_label(
        ui,
        crate::screens::import::draft_box::DRAFT_BOX_TITLE,
        TypeToken::TitleMedium,
        scheme.on_surface,
    );
    if let Some(empty) = drafts.empty_message() {
        styled_label(ui, empty, TypeToken::BodyMedium, scheme.on_surface_variant);
        return None;
    }
    for row in drafts.rows() {
        egui::Frame::new()
            .fill(scheme.surface_container)
            .inner_margin(egui::Margin::same(14))
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    styled_label(
                        ui,
                        &row.source_type,
                        TypeToken::BodyMedium,
                        scheme.on_surface,
                    );
                    styled_label(
                        ui,
                        &crate::screens::import::draft_box::saved_at_text(&stamp_of(
                            row.updated_at,
                        )),
                        TypeToken::BodySmall,
                        scheme.on_surface_variant,
                    );
                    ui.horizontal(|ui| {
                        if ui.button(row.restore_label).clicked() {
                            action = Some(DraftPaintAction::Restore(row.id.clone()));
                        }
                        if ui.button(row.delete_label).clicked() {
                            action = Some(DraftPaintAction::Delete(row.id.clone()));
                        }
                    });
                });
            });
    }
    action
}
