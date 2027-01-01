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
//!   单点(updatedAt DESC); 该模型仅供以后单条草稿恢复使用, 本文件不再绘制列表。
//! - AI 提示词入口只复制 ai_prompt::AI_PROMPT_TEXT(资源单点), 不重排文案。

use egui::{Color32, Shape};

use crate::render::icons::Icon;
use crate::render::theme::with_alpha;
use crate::screens::import::diag_progress::DiagDumpProgress;
use crate::screens::import::entry::{EntryKind, ImportEntryState};
use crate::screens::import::preview_ui::{
    preview_info_rows, preview_metrics, preview_subtitle, preview_title, PreviewAction,
    PreviewDialogState, PreviewSection, PreviewSectionKind, LAYOUT,
};
use crate::theme::fonts::{bold_family, medium_family};
use crate::theme::mode::alpha::HIGH_CONTENT;
use crate::theme::palette::WakeUpColorScheme;
use crate::theme::shape::{corner_radius, ShapeToken};
use crate::theme::type_scale::{text_format, TypeToken};
use sleepy_jw::pipeline::preview::ImportPreview;

/// JwImportActivity.kt:1559-1573，窗口底部居中，四周留 16 dp。
pub fn show_import_message(ctx: &egui::Context, scheme: &WakeUpColorScheme, message: &str) {
    egui::Area::new(egui::Id::unique("import_status"))
        .order(egui::Order::Foreground)
        .interactable(false)
        .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -16.0))
        .show(ctx, |ui| {
            ui.set_max_width((ctx.viewport_rect().width() - 32.0).max(1.0));
            egui::Frame::new()
                .fill(scheme.on_surface)
                .corner_radius(4.0)
                .inner_margin(egui::Margin::symmetric(16, 12))
                .show(ui, |ui| {
                    styled_label(ui, message, TypeToken::BodyMedium, scheme.surface)
                });
        });
}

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
    let content = ImportPreviewContent {
        preview,
        target_table_name,
        parser_warning,
        has_export_hook,
    };
    let body = paint_import_preview_body(ui, scheme, &content, state, true);
    paint_import_preview_actions(ui, scheme, preview.target_table_id, state, false).or(body)
}

/// 同一份内容供旧嵌入式入口和公共弹窗入口消费。
pub struct ImportPreviewContent<'a> {
    pub preview: &'a ImportPreview,
    pub target_table_name: &'a str,
    pub parser_warning: Option<&'a str>,
    pub has_export_hook: bool,
}

/// ImportSheet.kt:1660-1699。玻璃动作槽的四周16内缩由公共外壳独占。
pub fn show_import_preview_dialog(
    ctx: &egui::Context,
    scheme: &WakeUpColorScheme,
    theme: crate::render::dialog_shell::DialogTheme,
    content: &ImportPreviewContent<'_>,
    state: &mut PreviewDialogState,
) -> Option<PreviewPaintAction> {
    use crate::render::dialog_shell::{dismiss_requested, themed_dialog};
    let glass = theme.style == crate::shell::nav::UiStyle::LiquidGlass;
    let (response, action) = themed_dialog(
        ctx,
        scheme,
        theme,
        egui::Id::unique("p05_conflict_preview"),
        &preview_title(),
        |ui, _| paint_import_preview_body(ui, scheme, content, state, false),
        |ui, _, body| {
            paint_import_preview_actions(ui, scheme, content.preview.target_table_id, state, glass)
                .or(body)
        },
    );
    action.or_else(|| {
        (state.dismiss().is_some() && dismiss_requested(&response))
            .then_some(PreviewPaintAction::Cancel)
    })
}

/// 同步落库宿主使用此入口：点击只宣布忙态，隔一帧再返回唯一一次 Apply。
/// 宿主处理 Apply 后调用 state.set_applying(false)，错误时保留预览与选项。
pub fn show_staged_import_preview_dialog(
    ctx: &egui::Context,
    scheme: &WakeUpColorScheme,
    theme: crate::render::dialog_shell::DialogTheme,
    content: &ImportPreviewContent<'_>,
    state: &mut PreviewDialogState,
) -> Option<PreviewPaintAction> {
    let frame = ctx.cumulative_frame_nr();
    let ready = state.take_ready_apply(frame);
    let action = show_import_preview_dialog(ctx, scheme, theme, content, state);
    let action = if matches!(action, Some(PreviewPaintAction::Apply { .. })) {
        state.announce_apply(frame);
        None
    } else {
        action
    };
    if state.is_applying() {
        ctx.request_repaint();
    }
    ready
        .map(
            |(backup_original, append_conflicts)| PreviewPaintAction::Apply {
                backup_original,
                append_conflicts,
            },
        )
        .or(action)
}

fn paint_import_preview_body(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    content: &ImportPreviewContent<'_>,
    state: &PreviewDialogState,
    show_title: bool,
) -> Option<PreviewPaintAction> {
    let ImportPreviewContent {
        preview,
        target_table_name,
        parser_warning,
        has_export_hook,
    } = *content;
    let mut action = None;
    // 标题列(ImportSheet.kt:1388-1803 新量): preview_title + subtitle,
    // 标题字阶改 TitleLarge, 列后间距改 16。
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = LAYOUT.title_spacing_dp;
        if show_title {
            let title = preview_title();
            styled_label(ui, &title, TypeToken::TitleLarge, scheme.on_surface);
        }
        let (subtitle, is_new) = preview_subtitle(preview.target_table_id, target_table_name);
        let subtitle_color = if is_new {
            scheme.primary
        } else {
            scheme.on_surface_variant
        };
        styled_label(ui, &subtitle, TypeToken::BodySmall, subtitle_color);
    });
    ui.add_space(PREVIEW_TITLE_BOTTOM_DP);
    // 正文分区(滚动区; 分区序 = preview_sections_with_warning 单点)。
    let sections =
        crate::screens::import::preview_ui::preview_sections_with_warning(preview, parser_warning);
    // ImportSheet.kt:1388-1803: 解析警告条(ParserWarning, 如有)排最前,
    // 指标卡行紧跟在后, 其余分区再排在指标卡之后, 最后是诊断行;
    // 四者都在同一可滚动正文里, 相邻间距统一走 body_spacing_dp(14)。
    let (parser_warning_sections, other_sections): (Vec<&PreviewSection>, Vec<&PreviewSection>) =
        sections
            .iter()
            .partition(|section| section.kind == PreviewSectionKind::ParserWarning);
    // 钉住动作区提前取值(L1657-1743): 开关个数决定钉住区预留高度,
    // 必须在算滚动区可用高度之前拿到, 否则预留高度仍是旧的固定值。
    let pinned = state.pinned_actions(preview.target_table_id);
    let pinned_actions_height =
        PREVIEW_PINNED_ACTIONS_BASE_DP + pinned.switches.len() as f32 * PREVIEW_SWITCH_ROW_DP;
    // 外层是 egui::Modal, 其可用高度沿用上一帧弹窗的实际高度; 改按窗口
    // 高度现算, 避免正文每帧更矮、裁掉诊断行与导出按钮(线上两条测试找不到
    // 「导出排查全量包」)。
    let header_used = ui.min_rect().height();
    let scroll_limit = (ui.ctx().content_rect().height()
        - PREVIEW_WINDOW_MARGIN_DP
        - header_used
        - pinned_actions_height)
        .max(120.0);
    egui::ScrollArea::vertical()
        .max_height(scroll_limit)
        .min_scrolled_height(scroll_limit)
        .auto_shrink([true, true])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = LAYOUT.body_spacing_dp;
            for section in &parser_warning_sections {
                paint_preview_section(ui, scheme, preview, section);
            }
            paint_metric_cards_row(ui, scheme, preview);
            for section in &other_sections {
                paint_preview_section(ui, scheme, preview, section);
            }
            // 诊断折叠行(L1388-1655: 诊断行与导出行同在可滚动正文里, 排在
            // 各分区之后; diagnostics_row 单点)。两个整宽文字按钮间距 4,
            // 与上一个分区的 14 间距由外层 vertical 自动给。
            if let Some(diag) = state.diagnostics_row(has_export_hook) {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = DIAG_BUTTON_GAP_DP;
                    if paint_diag_text_button(ui, scheme, &diag.toggle_label, true) {
                        action = Some(PreviewPaintAction::ToggleDiagnostics);
                    }
                    if let Some(export_label) = &diag.export_label {
                        if paint_diag_text_button(ui, scheme, export_label, diag.export_enabled) {
                            action = Some(PreviewPaintAction::ExportDiagnostics);
                        }
                    }
                });
            }
        });
    action
}

fn paint_import_preview_actions(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    target_table_id: i64,
    state: &PreviewDialogState,
    glass: bool,
) -> Option<PreviewPaintAction> {
    let mut action = None;
    let pinned = state.pinned_actions(target_table_id);
    // P2-4 (b): 基线 ImportPreviewDialog(ImportSheet.kt:1388)无 dumpProgress 入参, 导出经
    // onExportDiagnostics 回到 Activity, 进度卡只在 Activity 级弹窗内
    // (JwImportActivity.kt:1426-1442/:1508-1551); 本弹窗不画进度卡。
    // 钉住动作区(L1657-1743): 恒在滚动区外, 开关组 + 取消/确认; 正文滚动区
    // 之后、动作区之前的间距改 24。
    if !glass {
        ui.add_space(PREVIEW_ACTIONS_TOP_DP);
    }
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = LAYOUT.action_column_gap_dp;
        for switch in &pinned.switches {
            paint_option_switch_row(ui, scheme, switch, &mut action);
        }
        if glass {
            use crate::render::dialog_actions::{
                show_glass_dialog_actions, DialogActionChoice, DialogActionSpec,
            };
            use crate::render::strings::resolve_string;
            let cancel = resolve_string("cancel");
            let confirm = resolve_string("import_confirm");
            let choice = ui
                .add_enabled_ui(pinned.cancel_enabled, |ui| {
                    show_glass_dialog_actions(
                        ui,
                        scheme,
                        &DialogActionSpec {
                            dismiss: Some(&cancel),
                            third: None,
                            confirm: &confirm,
                            destructive: false,
                            third_destructive: false,
                        },
                        ui.available_width(),
                        pinned.apply_enabled,
                    )
                })
                .inner;
            match choice {
                Some(DialogActionChoice::Dismiss) => action = Some(PreviewPaintAction::Cancel),
                Some(DialogActionChoice::Confirm) => {
                    if let Some((backup_original, append_conflicts)) = state.apply() {
                        action = Some(PreviewPaintAction::Apply {
                            backup_original,
                            append_conflicts,
                        });
                    }
                }
                _ => {}
            }
        } else {
            ui.horizontal(|ui| {
                use crate::render::strings::resolve_string;
                ui.spacing_mut().item_spacing.x = DECISION_BUTTON_GAP_DP;
                let available = ui.available_width();
                let button_width = ((available - DECISION_BUTTON_GAP_DP) / 2.0).max(0.0);
                for button in &pinned.buttons {
                    match button {
                        PreviewAction::Cancel => {
                            let label = resolve_string("cancel");
                            if paint_decision_block_button(
                                ui,
                                scheme,
                                button_width,
                                &label,
                                None,
                                scheme.on_surface_variant,
                                pinned.cancel_enabled,
                            ) {
                                action = Some(PreviewPaintAction::Cancel);
                            }
                        }
                        PreviewAction::Apply => {
                            let label = resolve_string("import_confirm");
                            if paint_decision_block_button(
                                ui,
                                scheme,
                                button_width,
                                &label,
                                Some(scheme.primary),
                                scheme.on_primary,
                                pinned.apply_enabled,
                            ) {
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
        }
    });
    action
}

/// 分区卡(ImportSheet.kt:1388-1803 新量): 整宽, 圆角
/// corner_radius(ShapeToken::Large); 只有 ParserWarning 红条不加圆角。
/// Conflicts 分区标题改 on_surface, 条目改 on_surface_variant(不走 fg);
/// 溶出提示(overflow) Conflicts 用 on_surface_variant, 其余分区用该分区 fg。
fn paint_preview_section(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    preview: &ImportPreview,
    section: &PreviewSection,
) {
    let fg = section_foreground(scheme, section);
    let is_parser_warning = section.kind == PreviewSectionKind::ParserWarning;
    let is_conflicts = section.kind == PreviewSectionKind::Conflicts;
    let pad = if is_parser_warning {
        LAYOUT.parser_warning_padding_dp
    } else {
        LAYOUT.section_padding_dp
    };
    let title_color = if is_conflicts { scheme.on_surface } else { fg };
    let item_color = if is_conflicts {
        scheme.on_surface_variant
    } else {
        fg
    };
    let overflow_color = if is_conflicts {
        scheme.on_surface_variant
    } else {
        fg
    };
    let mut frame = egui::Frame::new()
        .fill(preview_container_color(scheme, section.container))
        .inner_margin(egui::Margin::same(pad as i8));
    if !is_parser_warning {
        frame = frame.corner_radius(corner_radius(ShapeToken::Large));
    }
    frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.vertical(|ui| {
            let gap = match section.kind {
                PreviewSectionKind::Info | PreviewSectionKind::Conflicts => {
                    LAYOUT.section_spacing_dp
                }
                _ => LAYOUT.warning_section_spacing_dp,
            };
            ui.spacing_mut().item_spacing.y = gap;
            if let Some(title) = &section.title {
                let mut format = text_format(TypeToken::TitleSmall);
                format.color = title_color;
                let job = egui::text::LayoutJob::single_section(title.clone(), format);
                ui.add(egui::Label::new(job).wrap());
            }
            if let Some(hint) = &section.hint {
                let hint_token = if is_parser_warning {
                    TypeToken::BodyMedium
                } else {
                    TypeToken::BodySmall
                };
                let mut format = text_format(hint_token);
                format.color = fg;
                let job = egui::text::LayoutJob::single_section(hint.clone(), format);
                ui.add(egui::Label::new(job).wrap());
            }
            if section.kind == PreviewSectionKind::Info {
                // Info 区键值行(preview_info_rows 单点)。
                for row in preview_info_rows(preview) {
                    ui.vertical(|ui| {
                        // ImportSheet.kt:1796-1803 PreviewInfoRow
                        ui.spacing_mut().item_spacing.y = 2.0;
                        styled_label(
                            ui,
                            &row.label,
                            TypeToken::LabelSmall,
                            scheme.on_surface_variant,
                        );
                        styled_label(ui, &row.value, TypeToken::BodyMedium, fg);
                    });
                }
                // Info 的 items 是同一批键值的序列化表示。
                return;
            }
            for item in &section.items {
                if section.monospace {
                    // 丢行原文等宽呈现(L1568 monospace 标记), 字号/行高走
                    // BodySmall, 只换字族 Monospace。
                    let mut format = text_format(TypeToken::BodySmall);
                    format.font_id.family = egui::FontFamily::Monospace;
                    format.color = item_color;
                    let job = egui::text::LayoutJob::single_section(item.clone(), format);
                    ui.add(egui::Label::new(job).wrap());
                } else {
                    let mut format = text_format(TypeToken::BodySmall);
                    format.color = item_color;
                    let job = egui::text::LayoutJob::single_section(item.clone(), format);
                    ui.add(egui::Label::new(job).wrap());
                }
            }
            if let Some(overflow) = &section.overflow {
                let mut format = text_format(TypeToken::LabelSmall);
                format.color = overflow_color;
                let job = egui::text::LayoutJob::single_section(overflow.clone(), format);
                ui.add(egui::Label::new(job).wrap());
            }
        });
    });
}

/// 指标卡行(L1438 spacedBy 8; L1787 pad v12/h10 内 spacedBy 4): 几张卡等宽铺
/// 满一行, 圆角 corner_radius(ShapeToken::Large); 标签(LabelSmall, 前景色 0.8
/// 透明度 HIGH_CONTENT)在上, 数值(TitleLarge 加粗, bold_family, 全不透明前景色)
/// 在下, 间距 metric_card_spacing_dp。标签/数值都按卡内文字宽(card_width 减
/// 两侧 pad_h)用 LayoutJob 换行排版, 不截断长文字; 每张卡按自身内容定高、
/// 顶对齐, 整行占位取其中最高的一张。
fn paint_metric_cards_row(ui: &mut egui::Ui, scheme: &WakeUpColorScheme, preview: &ImportPreview) {
    let cards = preview_metrics(preview);
    if cards.is_empty() {
        return;
    }
    let gap = LAYOUT.metric_row_gap_dp;
    let count = cards.len() as f32;
    let avail = ui.available_width();
    let card_width = ((avail - gap * (count - 1.0).max(0.0)) / count).max(0.0);
    let pad_h = LAYOUT.metric_card_padding_h_dp;
    let pad_v = LAYOUT.metric_card_padding_v_dp;
    let text_width = (card_width - pad_h * 2.0).max(0.0);

    let label_format = text_format(TypeToken::LabelSmall);
    let mut value_format = text_format(TypeToken::TitleLarge);
    value_format.font_id.family = bold_family();

    // 逐卡先排版量高度(label/value 各自可能换多行), 行高取各卡里最高的
    // 那一张; 每张卡的 galley 先算出来, 下面画面直接复用, 不重算。
    struct CardLayout {
        label_galley: std::sync::Arc<egui::Galley>,
        value_galley: std::sync::Arc<egui::Galley>,
        label_color: Color32,
        value_color: Color32,
        card_height: f32,
    }
    let mut layouts = Vec::with_capacity(cards.len());
    let mut row_height = 0.0_f32;
    for card in &cards {
        let fg = preview_container_color(scheme, card.fg);
        let label_color = with_alpha(fg, HIGH_CONTENT);
        let mut this_label_format = label_format.clone();
        this_label_format.color = label_color;
        let mut this_value_format = value_format.clone();
        this_value_format.color = fg;
        let mut label_job =
            egui::text::LayoutJob::single_section(card.label.clone(), this_label_format);
        label_job.wrap.max_width = text_width;
        let mut value_job =
            egui::text::LayoutJob::single_section(card.value.clone(), this_value_format);
        value_job.wrap.max_width = text_width;
        let label_galley = ui.painter().layout_job(label_job);
        let value_galley = ui.painter().layout_job(value_job);
        let content_h =
            label_galley.size().y + LAYOUT.metric_card_spacing_dp + value_galley.size().y;
        let card_height = pad_v * 2.0 + content_h;
        row_height = row_height.max(card_height);
        layouts.push(CardLayout {
            label_galley,
            value_galley,
            label_color,
            value_color: fg,
            card_height,
        });
    }

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for (card, layout) in cards.iter().zip(layouts) {
            // 占位按整行最高的一张分配(card_width × row_height), 保证横排
            // 不错位; 底色矩形只画这张卡自己的高度(card_width × card_height)
            // 并与占位顶边对齐, 矮的卡不跟着拉伸底色。
            let (slot, _response) =
                ui.allocate_exact_size(egui::vec2(card_width, row_height), egui::Sense::hover());
            let rect =
                egui::Rect::from_min_size(slot.min, egui::vec2(card_width, layout.card_height));
            let painter = ui.painter();
            painter.rect_filled(
                rect,
                corner_radius(ShapeToken::Large),
                preview_container_color(scheme, card.bg),
            );
            let label_pos = egui::pos2(rect.min.x + pad_h, rect.min.y + pad_v);
            let label_h = layout.label_galley.size().y;
            painter.galley(label_pos, layout.label_galley, layout.label_color);
            let value_pos = egui::pos2(
                rect.min.x + pad_h,
                label_pos.y + label_h + LAYOUT.metric_card_spacing_dp,
            );
            painter.galley(value_pos, layout.value_galley, layout.value_color);
        }
    });
}

/// 诊断行整宽文字按钮(不用 ui.link/egui::Button): 高 40, 文字 LabelLarge
/// primary 居中, 无底色, 悬停加一层 primary 0.08 底, 全圆角, 整块可点
/// (点行尾空白处也触发); 导出按钮禁用时文字改 on_surface*0.38。
fn paint_diag_text_button(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    label: &str,
    enabled: bool,
) -> bool {
    let width = ui.available_width();
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(width, DECISION_BUTTON_HEIGHT_DP), sense);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
    if enabled && response.hovered() {
        ui.painter().rect_filled(
            rect,
            DECISION_BUTTON_HEIGHT_DP / 2.0,
            with_alpha(scheme.primary, DIAG_BUTTON_HOVER_ALPHA),
        );
    }
    let text_color = if enabled {
        scheme.primary
    } else {
        with_alpha(scheme.on_surface, DECISION_BUTTON_DISABLED_CONTENT_ALPHA)
    };
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        text_format(TypeToken::LabelLarge).font_id,
        text_color,
    );
    enabled && response.clicked()
}

/// 开关行(ImportSheet.kt:1388-1803 新量 ImportOptionSwitch): 左文字列/右
/// 开关, 垂直居中, 间距 10; 标题 bodyLarge onSurface, 副标题 bodySmall
/// onSurfaceVariant, 两行间距 0; 文字列宽 = 行宽 - 开关宽 52 - 间距 10,
/// 过长换行; 开关用 render/settings.rs::material_switch, 禁用时
/// add_enabled_ui 只包住开关本身。先量文字高度再定行高, 用
/// allocate_ui_with_layout, 不用 horizontal 套 vertical。
fn paint_option_switch_row(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    switch: &crate::screens::import::preview_ui::OptionSwitch,
    action: &mut Option<PreviewPaintAction>,
) {
    use crate::render::settings::{material_switch, SWITCH_TRACK_H_DP, SWITCH_TRACK_W_DP};
    let row_width = ui.available_width();
    let text_width = (row_width - SWITCH_TRACK_W_DP - LAYOUT.switch_row_gap_dp).max(0.0);
    let mut title_format = text_format(TypeToken::BodyLarge);
    title_format.color = scheme.on_surface;
    let mut title_job =
        egui::text::LayoutJob::single_section(switch.title.to_string(), title_format);
    title_job.wrap.max_width = text_width;
    let mut subtitle_format = text_format(TypeToken::BodySmall);
    subtitle_format.color = scheme.on_surface_variant;
    let mut subtitle_job =
        egui::text::LayoutJob::single_section(switch.subtitle.to_string(), subtitle_format);
    subtitle_job.wrap.max_width = text_width;
    let title_height = ui.painter().layout_job(title_job.clone()).size().y;
    let subtitle_height = ui.painter().layout_job(subtitle_job.clone()).size().y;
    let row_height = (title_height + subtitle_height).max(SWITCH_TRACK_H_DP);
    ui.allocate_ui_with_layout(
        egui::vec2(row_width, row_height),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            // fix(import): 默认横向 item_spacing(8) 叠加在显式的
            // switch_row_gap_dp(10) 之上, 让整行比弹窗内容宽 8, 清零避免叠加。
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.vertical(|ui| {
                ui.set_width(text_width);
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.add(egui::Label::new(title_job));
                ui.add(egui::Label::new(subtitle_job));
            });
            ui.add_space(LAYOUT.switch_row_gap_dp);
            let mut checked = switch.checked;
            if switch.enabled {
                material_switch(ui, scheme, &mut checked);
            } else {
                ui.add_enabled_ui(false, |ui| {
                    material_switch(ui, scheme, &mut checked);
                });
            }
            if checked != switch.checked {
                *action = Some(match switch.id {
                    "backup" => PreviewPaintAction::ToggleBackup(checked),
                    _ => PreviewPaintAction::ToggleAppend(checked),
                });
            }
        },
    );
}

/// 取消/确认整块可点按钮(不用默认 egui::Button): 高 40、全圆角(半径 20)、
/// 文字 LabelLarge 居中; 禁用时文字 on_surface*0.38(两键同一禁用态口径,
/// 同 jw_update_confirm.rs::DISABLED_CONTAINER_ALPHA)。底色: container 为
/// None(取消键)禁用时不画底色; container 为 Some(确认键)禁用时底色仍是
/// on_surface*0.12。
fn paint_decision_block_button(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    width: f32,
    label: &str,
    container: Option<Color32>,
    content: Color32,
    enabled: bool,
) -> bool {
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(width, DECISION_BUTTON_HEIGHT_DP), sense);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
    // 禁用时: container 为 None(取消键)不画底色; container 为 Some 时底色仍是
    // on_surface 的 12%(保留 None/Some 的有无, 不强行补一层底色)。
    let (fill, text_color) = if enabled {
        (container, content)
    } else {
        (
            container.map(|_| {
                crate::render::theme::with_alpha(
                    scheme.on_surface,
                    DECISION_BUTTON_DISABLED_CONTAINER_ALPHA,
                )
            }),
            crate::render::theme::with_alpha(
                scheme.on_surface,
                DECISION_BUTTON_DISABLED_CONTENT_ALPHA,
            ),
        )
    };
    if let Some(fill) = fill {
        ui.painter()
            .rect_filled(rect, DECISION_BUTTON_HEIGHT_DP / 2.0, fill);
    }
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        text_format(TypeToken::LabelLarge).font_id,
        text_color,
    );
    enabled && response.clicked()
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
    /// 支持格式卡行尾信息按钮(:1103/1143-1164): 宿主只需存一下, 本步不画弹窗。
    FormatDetail(crate::screens::import::format_card::ImportFormat),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportEntryPageAction {
    Back,
    Entry(EntryPaintAction),
}

/// ImportSheet.kt:310-347。完整入口页只画一个标题；正文继续消费已有20侧边距。
pub fn show_import_entry_page(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    theme: crate::render::dialog_shell::DialogTheme,
    state: &mut ImportEntryState,
    input_text: &mut String,
    adding_courses: bool,
    inline_error: bool,
) -> Option<ImportEntryPageAction> {
    let glass = theme.style == crate::shell::nav::UiStyle::LiquidGlass;
    let mut action = None;
    ui.painter()
        .rect_filled(ui.max_rect(), 0.0, scheme.background);
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let (bar, _) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 64.0), egui::Sense::hover());
        let target = if glass { 44.0 } else { 48.0 };
        let back = egui::Rect::from_center_size(
            egui::pos2(bar.left() + 4.0 + target * 0.5, bar.center().y),
            egui::Vec2::splat(target),
        );
        if glass {
            crate::render::import_selection::paint_import_chrome(ui, scheme, theme, back);
        }
        let icon = if glass {
            &crate::render::icons::ARROW_BACK_ROUNDED
        } else {
            &crate::render::icons::ARROW_BACK_OUTLINED
        };
        crate::render::icons::paint_icon(
            ui.painter(),
            icon,
            egui::Rect::from_center_size(
                back.center(),
                egui::Vec2::splat(if glass { 20.0 } else { 24.0 }),
            ),
            if glass {
                scheme.on_surface_variant
            } else {
                scheme.on_background
            },
        );
        let response = ui.interact(
            back,
            ui.scope_id().with("import_page_back"),
            egui::Sense::click(),
        );
        response.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::Role::Button,
                true,
                crate::render::strings::resolve_string("back"),
            )
        });
        if response.clicked() {
            action = Some(ImportEntryPageAction::Back);
        }
        let title_rect = egui::Rect::from_min_max(
            egui::pos2(back.right() + 16.0, bar.top()),
            bar.right_bottom(),
        );
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(title_rect)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
            |ui| {
                let title = crate::render::strings::resolve_string(if adding_courses {
                    "add_course_title"
                } else {
                    "create_table_title"
                });
                let mut format = text_format(TypeToken::TitleLarge);
                format.color = scheme.on_background;
                ui.add(
                    egui::Label::new(egui::text::LayoutJob::single_section(title, format))
                        .truncate(),
                );
            },
        );
        let core_style = if glass {
            sleepy_core::prefs::store::UiStyle::LiquidGlass
        } else {
            sleepy_core::prefs::store::UiStyle::Classic
        };
        let entry = show_import_entry(
            ui,
            scheme,
            state,
            input_text,
            adding_courses,
            inline_error,
            core_style,
        );
        if action.is_none() {
            action = entry.map(ImportEntryPageAction::Entry);
        }
    });
    action
}

/// 入口行视觉常量(ImportMethodRow/ImportMethodIcon, ImportSheet.kt:1003-1064)。
const ENTRY_ROW_ICON_BOX: f32 = 40.0;
const ENTRY_ROW_ICON_SIZE: f32 = 20.0;
const ENTRY_ROW_PAD_V: f32 = 14.0;
const ENTRY_ROW_PAD_H: f32 = 4.0;
const ENTRY_ROW_TEXT_GAP: f32 = 14.0;
const ENTRY_ROW_HEIGHT: f32 = ENTRY_ROW_ICON_BOX + ENTRY_ROW_PAD_V * 2.0;
const ENTRY_CHEVRON_SIZE: f32 = 24.0;
/// AccordionHeader 折叠头(:1012-1021): contentPadding h4/v8, 最小高 48。
const ACCORDION_PAD_H: f32 = 4.0;
const ACCORDION_PAD_V: f32 = 8.0;
const ACCORDION_MIN_HEIGHT: f32 = 48.0;
/// 折叠头整体高度 = 内容最小高 48 + 上下内边距各 8(contentPadding v8,
/// :1018 PaddingValues(horizontal = 4.dp, vertical = 8.dp))。
const ACCORDION_HEADER_HEIGHT: f32 = ACCORDION_MIN_HEIGHT + ACCORDION_PAD_V * 2.0;
/// 折叠头行尾展开箭头所在的 48 见方占位(安卓 IconButton 默认触摸域), 箭头
/// 图标本身仍 24(ENTRY_CHEVRON_SIZE)。
const ACCORDION_TRAILING_BUTTON: f32 = 48.0;
/// 展开区(:429-431): padding start 56/top 4/bottom 8/end 4, spacedBy 8。
const EXPAND_PAD_LEFT: i8 = 56;
const EXPAND_PAD_RIGHT: i8 = 4;
const EXPAND_PAD_TOP: i8 = 4;
const EXPAND_PAD_BOTTOM: i8 = 8;
const EXPAND_ITEM_GAP: f32 = 8.0;
/// 多行输入框(:439-449): 高 160, 填充式外观同 filled_text_field.rs 单行框。
const PASTE_FIELD_HEIGHT: f32 = 160.0;
const PASTE_FIELD_PAD_H: f32 = 16.0;
const PASTE_FIELD_PAD_V: f32 = 8.0;
/// 解析/预览按钮(:452-472): 整宽、regularHeight 48、shape large。
const PASTE_BUTTON_HEIGHT: f32 = 48.0;
/// 禁用态底色乘数(同 jw_update_confirm.rs::DISABLED_CONTAINER_ALPHA 口径);
/// 文字色不随禁用态改变(安卓源码显式写死 onPrimary, :465)。
const PASTE_BUTTON_DISABLED_ALPHA: f32 = 0.12;
/// 玻璃整组卡(:388-396): surfaceContainer 底、圆角 26、padding h12/v4。
const GLASS_GROUP_CORNER: f32 = 26.0;
const GLASS_GROUP_PAD_H: i8 = 12;
const GLASS_GROUP_PAD_V: i8 = 4;
/// 页面外壳(:339-347): 左右 20、上下 8, 内容进竖向滚动区。
const PAGE_PAD_H: i8 = 20;
const PAGE_PAD_V: i8 = 8;

/// 预览弹窗外的窗口留白: 上下各 24, 加弹窗 egui::Modal frame 自身
/// inner_margin 上下各 24(main.rs paint_conflict_preview)。
const PREVIEW_WINDOW_MARGIN_DP: f32 = 96.0;
/// 标题列之后的间距(ImportSheet.kt:1388-1803 新量)。
const PREVIEW_TITLE_BOTTOM_DP: f32 = 16.0;
/// 滚动正文之后、动作区之前的间距(ImportSheet.kt:1388-1803 新量)。
const PREVIEW_ACTIONS_TOP_DP: f32 = 24.0;
/// 钉住动作区预留高度按内容算的基数: 滚动区到按钮行的间距 24 + 按钮行高 40。
const PREVIEW_PINNED_ACTIONS_BASE_DP: f32 = 64.0;
/// 每条开关行预留高度(行间距 12 + 开关轨道高 32 左右量出的整数近似值)。
const PREVIEW_SWITCH_ROW_DP: f32 = 76.0;
/// 取消/确认两键间距。
const DECISION_BUTTON_GAP_DP: f32 = 8.0;
/// 取消/确认两键高度。
const DECISION_BUTTON_HEIGHT_DP: f32 = 40.0;
/// 禁用态底色乘数(on_surface, 同 jw_update_confirm.rs::DISABLED_CONTAINER_ALPHA)。
const DECISION_BUTTON_DISABLED_CONTAINER_ALPHA: f32 = 0.12;
/// 禁用态文字乘数(on_surface, 同 jw_update_confirm.rs::DISABLED_CONTENT_ALPHA)。
const DECISION_BUTTON_DISABLED_CONTENT_ALPHA: f32 = 0.38;

/// 诊断行两个整宽文字按钮间距(ImportSheet.kt:1388-1803 新量)。
const DIAG_BUTTON_GAP_DP: f32 = 4.0;

/// 诊断行文字按钮悬停底透明度。
const DIAG_BUTTON_HOVER_ALPHA: f32 = 0.08;

/// 入口行图标(:1013/1023/1032/1041/1050/1059): 经典 Outlined / 玻璃 Rounded;
/// PasteText 行同款双实体(:1004 Icons.Rounded.Description / Icons.Outlined.
/// Description, 原用自绘单一矢量 IC_DESCRIPTION 有误, 已改走图标库双实体)。
fn entry_row_icon(kind: EntryKind, glass: bool) -> &'static Icon {
    use crate::render::icons::*;
    match kind {
        EntryKind::ExistingTables => {
            if glass {
                &CONTENT_COPY_ROUNDED
            } else {
                &CONTENT_COPY_OUTLINED
            }
        }
        EntryKind::JwDirect => {
            if glass {
                &QR_CODE_2_ROUNDED
            } else {
                &QR_CODE_2_OUTLINED
            }
        }
        EntryKind::PasteText => {
            if glass {
                &DESCRIPTION_ROUNDED
            } else {
                &DESCRIPTION_OUTLINED
            }
        }
        EntryKind::AiPrompt => {
            if glass {
                &AUTO_AWESOME_ROUNDED
            } else {
                &AUTO_AWESOME_OUTLINED
            }
        }
        EntryKind::Manual => {
            if glass {
                &ADD_ROUNDED
            } else {
                &ADD_OUTLINED
            }
        }
        EntryKind::File => {
            if glass {
                &FILE_UPLOAD_ROUNDED
            } else {
                &FILE_UPLOAD_OUTLINED
            }
        }
    }
}

/// 图标 → Mesh, 绕自身中心旋转 `angle` 弧度后上屏(折叠箭头动画消费)。
fn paint_rotated_icon(
    painter: &egui::Painter,
    icon: &Icon,
    rect: egui::Rect,
    tint: Color32,
    angle: f32,
) {
    // icon_mesh 固定 pixels_per_point=1.0 折算(无 painter 上下文入口), 旋转消费
    // 对高分屏清晰度的影响记档归 CI, 不在此处另取真实 pixels_per_point。
    let mut mesh = crate::render::icons::icon_mesh(icon, rect, tint);
    if angle != 0.0 {
        mesh.rotate(egui::epaint::emath::Rot2::from_angle(angle), rect.center());
    }
    painter.add(Shape::mesh(std::sync::Arc::new(mesh)));
}

/// ImportMethodIcon(:1064-1083): 40dp 容器, 经典 medium 圆角 + primaryContainer
/// 底, 玻璃无底; 图标 20dp, 经典 onPrimaryContainer / 玻璃 primary。
fn paint_entry_icon_box(
    painter: &egui::Painter,
    scheme: &WakeUpColorScheme,
    glass: bool,
    icon: &Icon,
    center: egui::Pos2,
) {
    let icon_rect =
        egui::Rect::from_center_size(center, egui::vec2(ENTRY_ROW_ICON_BOX, ENTRY_ROW_ICON_BOX));
    if !glass {
        painter.rect_filled(
            icon_rect,
            corner_radius(ShapeToken::Medium),
            scheme.primary_container,
        );
    }
    let icon_inner = egui::Rect::from_center_size(
        icon_rect.center(),
        egui::vec2(ENTRY_ROW_ICON_SIZE, ENTRY_ROW_ICON_SIZE),
    );
    let tint = if glass {
        scheme.primary
    } else {
        scheme.on_primary_container
    };
    crate::render::icons::paint_icon(painter, icon, icon_inner, tint);
}

/// ImportMethodRow 整行点击分支(:1030-1062): 整宽可点, padding v14/h4,
/// 图标 + 文字(bodyLarge Medium + 可选 bodySmall 副标题), 玻璃非折叠行尾
/// 画 chevronRight(onSurfaceVariant alpha .65)。禁用行不可点、颜色不变。
fn paint_entry_row(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    glass: bool,
    icon: &Icon,
    label: &str,
    subtitle: Option<&str>,
    enabled: bool,
) -> bool {
    let width = ui.available_width();
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, ENTRY_ROW_HEIGHT), sense);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
    let icon_center = egui::pos2(
        rect.left() + ENTRY_ROW_PAD_H + ENTRY_ROW_ICON_BOX / 2.0,
        rect.center().y,
    );
    paint_entry_icon_box(ui.painter(), scheme, glass, icon, icon_center);
    let text_left = icon_center.x + ENTRY_ROW_ICON_BOX / 2.0 + ENTRY_ROW_TEXT_GAP;
    let title_font = egui::FontId::new(16.0, medium_family());
    if let Some(subtitle) = subtitle {
        let block_top = rect.center().y - 20.0;
        ui.painter().text(
            egui::pos2(text_left, block_top + 12.0),
            egui::Align2::LEFT_CENTER,
            label,
            title_font,
            scheme.on_surface,
        );
        ui.painter().text(
            egui::pos2(text_left, block_top + 32.0),
            egui::Align2::LEFT_CENTER,
            subtitle,
            text_format(TypeToken::BodySmall).font_id,
            scheme.on_surface_variant,
        );
    } else {
        ui.painter().text(
            egui::pos2(text_left, rect.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            title_font,
            scheme.on_surface,
        );
    }
    if glass {
        let chevron_rect = egui::Rect::from_center_size(
            egui::pos2(
                rect.right() - ENTRY_ROW_PAD_H - ENTRY_CHEVRON_SIZE / 2.0,
                rect.center().y,
            ),
            egui::vec2(ENTRY_CHEVRON_SIZE, ENTRY_CHEVRON_SIZE),
        );
        crate::render::icons::paint_icon(
            ui.painter(),
            &crate::render::icons::CHEVRON_RIGHT_ROUNDED,
            chevron_rect,
            scheme.on_surface_variant.gamma_multiply(0.65),
        );
    }
    enabled && response.clicked()
}

/// PasteText 折叠头(AccordionHeader 分支, :1009-1029): 内容最小高 48 + 上下
/// padding 各 8 = 总高 64; 行尾 48 见方占位内居中展开箭头 24(EXPAND_MORE_
/// OUTLINED, 两主题通用), 展开时旋转 180 度(带动画)。
fn paint_paste_header(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    glass: bool,
    icon: &Icon,
    label: &str,
    expanded: bool,
    enabled: bool,
) -> bool {
    let width = ui.available_width();
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(width, ACCORDION_HEADER_HEIGHT), sense);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
    let icon_center = egui::pos2(
        rect.left() + ACCORDION_PAD_H + ENTRY_ROW_ICON_BOX / 2.0,
        rect.center().y,
    );
    paint_entry_icon_box(ui.painter(), scheme, glass, icon, icon_center);
    let text_left = icon_center.x + ENTRY_ROW_ICON_BOX / 2.0 + ENTRY_ROW_TEXT_GAP;
    ui.painter().text(
        egui::pos2(text_left, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        egui::FontId::new(16.0, medium_family()),
        scheme.on_surface,
    );
    let t = ui.ctx().animate_bool_responsive(response.id, expanded);
    let angle = t * std::f32::consts::PI;
    let chevron_rect = egui::Rect::from_center_size(
        egui::pos2(
            rect.right() - ACCORDION_PAD_H - ACCORDION_TRAILING_BUTTON / 2.0,
            rect.center().y,
        ),
        egui::vec2(ENTRY_CHEVRON_SIZE, ENTRY_CHEVRON_SIZE),
    );
    paint_rotated_icon(
        ui.painter(),
        &crate::render::icons::EXPAND_MORE_OUTLINED,
        chevron_rect,
        scheme.on_surface_variant,
        angle,
    );
    enabled && response.clicked()
}

/// 多行粘贴框(:439-449): 高 160、整宽、底 surfaceContainerHighest、圆角
/// medium、文字 onSurface、无描边(同 filled_text_field.rs 单行框折算);
/// 占位 import_paste_hint onSurfaceVariant; 解析中禁用; 内容超高框内滚动。
fn paint_paste_field(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    value: &mut String,
    disabled: bool,
) {
    let width = ui.available_width();
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(width, PASTE_FIELD_HEIGHT), egui::Sense::hover());
    ui.painter().rect_filled(
        rect,
        corner_radius(ShapeToken::Medium),
        scheme.surface_container_highest,
    );
    let inner = egui::Rect::from_min_max(
        egui::pos2(
            rect.left() + PASTE_FIELD_PAD_H,
            rect.top() + PASTE_FIELD_PAD_V,
        ),
        egui::pos2(
            rect.right() - PASTE_FIELD_PAD_H,
            rect.bottom() - PASTE_FIELD_PAD_V,
        ),
    );
    ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
        egui::ScrollArea::vertical()
            .id_salt("import_paste_field_scroll")
            .max_height(inner.height())
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let field_id = ui.make_persistent_id("import_paste_field");
                // hint_text 的颜色由 egui 主题 weak_text_color 单点供给
                // (TextEdit builder 强制覆盖, 不接受每次调用自带颜色), 这里
                // 局部改写该 ui 的 weak_text_color 为 onSurfaceVariant, 作用域
                // 只到本次闭包结束, 不影响页面其余部分。
                ui.visuals_mut().weak_text_color = Some(scheme.on_surface_variant);
                let text_edit = egui::TextEdit::multiline(value)
                    .id(field_id)
                    .frame(egui::Frame::NONE)
                    .font(text_format(TypeToken::BodyLarge).font_id)
                    .text_color(scheme.on_surface)
                    .hint_text(crate::render::strings::resolve_string("import_paste_hint"))
                    .interactive(!disabled)
                    .desired_width(inner.width())
                    .desired_rows(6);
                ui.add(text_edit);
            });
    });
}

/// 解析/预览按钮(:452-472): 整宽、regularHeight 48、shape large、primary
/// 底 onPrimary 字 labelLarge; 文案解析中 import_parsing, 否则 import_preview。
fn paint_paste_button(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    label: &str,
    enabled: bool,
) -> bool {
    let width = ui.available_width();
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, PASTE_BUTTON_HEIGHT), sense);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
    let container = if enabled {
        scheme.primary
    } else {
        scheme
            .on_surface
            .gamma_multiply(PASTE_BUTTON_DISABLED_ALPHA)
    };
    ui.painter()
        .rect_filled(rect, corner_radius(ShapeToken::Large), container);
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        text_format(TypeToken::LabelLarge).font_id,
        scheme.on_primary,
    );
    enabled && response.clicked()
}

/// 展开区(:429-449): padding 左56/上4/下8/右4, 子项间距 8(字段 → 按钮)。
fn paint_paste_expansion(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    state: &ImportEntryState,
    input_text: &mut String,
    action: &mut Option<EntryPaintAction>,
) {
    egui::Frame::new()
        .inner_margin(egui::Margin {
            left: EXPAND_PAD_LEFT,
            right: EXPAND_PAD_RIGHT,
            top: EXPAND_PAD_TOP,
            bottom: EXPAND_PAD_BOTTOM,
        })
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = EXPAND_ITEM_GAP;
            let disabled = state.is_loading();
            paint_paste_field(ui, scheme, input_text, disabled);
            let label_key = if state.is_loading() {
                "import_parsing"
            } else {
                "import_preview"
            };
            let label = crate::render::strings::resolve_string(label_key);
            let enabled = state.parse_enabled_for(input_text);
            if paint_paste_button(ui, scheme, &label, enabled) {
                *action = Some(EntryPaintAction::ParseText);
            }
        });
}

/// 入口行组(:384-520 / grouped :855-948): 行序/启用态走 ImportEntryState::rows
/// 单点; 加课且无目标表时, 提示行紧跟 ExistingTables 行之后(:407-409)。
fn paint_entry_rows(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    state: &mut ImportEntryState,
    input_text: &mut String,
    adding_courses: bool,
    glass: bool,
) -> Option<EntryPaintAction> {
    let mut action = None;
    // 安卓各入口行之间无间距(ImportMethodRow 逐行紧贴, :384-520 无 spacedBy
    // 包裹); 展开区内部 8 的间距走 paint_paste_expansion 自己的 ui 作用域,
    // 不受这里影响。
    ui.spacing_mut().item_spacing.y = 0.0;
    for row in state.rows() {
        let icon = entry_row_icon(row.kind, glass);
        match row.kind {
            EntryKind::PasteText => {
                let label = crate::render::strings::resolve_string("import_paste");
                let expanded = state.text_expanded();
                if paint_paste_header(ui, scheme, glass, icon, &label, expanded, row.enabled) {
                    action = Some(EntryPaintAction::TogglePaste);
                }
                if expanded {
                    paint_paste_expansion(ui, scheme, state, input_text, &mut action);
                }
            }
            _ => {
                let label_key = match row.kind {
                    EntryKind::ExistingTables => "import_existing",
                    EntryKind::JwDirect => "import_jw",
                    EntryKind::AiPrompt => "import_ai",
                    EntryKind::Manual => {
                        crate::screens::import::entry::manual_entry_label(adding_courses)
                    }
                    EntryKind::File => "import_file",
                    EntryKind::PasteText => unreachable!("PasteText 已在上支消费"),
                };
                let label = crate::render::strings::resolve_string(label_key);
                let subtitle = if row.kind == EntryKind::AiPrompt {
                    Some(crate::render::strings::resolve_string("import_ai_subtitle"))
                } else {
                    None
                };
                if paint_entry_row(
                    ui,
                    scheme,
                    glass,
                    icon,
                    &label,
                    subtitle.as_deref(),
                    row.enabled,
                ) {
                    action = Some(EntryPaintAction::Row(row.kind));
                }
                if row.kind == EntryKind::ExistingTables && state.shows_missing_target_hint() {
                    styled_label(
                        ui,
                        &crate::render::strings::resolve_string("manage_no_table_hint"),
                        TypeToken::BodyLarge,
                        scheme.on_surface_variant,
                    );
                }
            }
        }
    }
    action
}

/// 支持格式卡视觉常量(经典卡片 :522-586, 玻璃分组 :962-994, FormatRow :1097-1175)。
const FORMAT_SECTION_GAP_BEFORE: f32 = 20.0;
const FORMAT_SECTION_GAP_AFTER: f32 = 24.0;
const FORMAT_CARD_PAD: f32 = 14.0;
const FORMAT_CARD_TITLE_GAP: f32 = 8.0;
const FORMAT_ROW_PAD_V: f32 = 3.0;
const FORMAT_ROW_BUTTON: f32 = 48.0;
const FORMAT_ROW_ICON_SIZE: f32 = 20.0;
const GLASS_FORMAT_BUTTON: f32 = 44.0;
const GLASS_FORMAT_ICON_SIZE: f32 = 22.0;
const GLASS_FORMAT_TITLE_PAD_H: f32 = 16.0;
const GLASS_FORMAT_TITLE_PAD_B: f32 = 8.0;
/// regular 态名称列宽预留(按钮 48 + 右侧两道间距的近似折算)。
const FORMAT_ROW_REGULAR_RESERVE: f32 = 24.0;
/// compact 判定里, 两列挤在同一行所需的额外余量。
const FORMAT_ROW_COMPACT_RESERVE: f32 = 12.0;

fn measure_text_no_wrap(ui: &egui::Ui, text: &str, token: TypeToken) -> f32 {
    let font_id = text_format(token).font_id;
    ui.painter()
        .layout_no_wrap(text.to_string(), font_id, Color32::WHITE)
        .size()
        .x
}

/// 支持格式卡逐条要求行(经典卡片, ImportSheet.kt:1097-1175 FormatRow):
/// 圆点(primary bodySmall) + 名称(bodySmall 中等字重 medium_family()
/// onSurface) + 说明(bodySmall onSurfaceVariant, 可换行) + 48 见方信息按钮
/// (INFO_OUTLINED 20, onSurfaceVariant)。三态按可用宽度切换(近似
/// :1104-1127 的宽度判定, 玻璃 GlasmioPlainInfoButton 未移植, 两主题统一走
/// Icons.Outlined.Info)。regular 态要求名称列宽等于
/// (width-圆点宽-48-24)×0.45(不足 0 取 0), 当名称最长单词放得下该列宽时成立,
/// 名称/说明各占一列, 列间距 8。不满足 regular 时退到 compact 态, 要求
/// width 放得下 圆点+名称整体宽+说明宽(说明宽与 bodySmall 字号×4 取较小者)
/// +48+12, 此时名称列宽退回名称整体宽, 列间距 4。两态都不满足时, 名称/说明
/// 各占满整个文字区, 上下两行堆叠, 行距 2, 圆点到文字左距 4。名称/说明都用
/// LayoutJob 排版且 wrap.max_width=各自列宽, 允许换行不截断, 用排版高度定
/// 行高(单行两列取较大值, 堆叠取两者之和加 2); 行高 = max(内容高, 48) + 6。
/// 圆点/信息按钮/每列文字各自在行内垂直居中(堆叠时整个两行块一起居中)。
fn paint_format_row(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    format: crate::screens::import::format_card::ImportFormat,
) -> Option<crate::screens::import::format_card::ImportFormat> {
    let name = crate::render::strings::resolve_string(format.name_key());
    let desc = crate::render::strings::resolve_string(format.desc_key());
    let width = ui.available_width();

    let mut name_format = text_format(TypeToken::BodySmall);
    name_format.font_id.family = medium_family();
    name_format.color = scheme.on_surface;
    let mut desc_format = text_format(TypeToken::BodySmall);
    desc_format.color = scheme.on_surface_variant;
    // Android 用同一 TextStyle 测量和绘字。这里只传 FontId 会丢掉字距,
    // compact 名称列因而比实际文字窄, 名称被迫换行并留下额外空白。
    let measure = |text: &str, format: &egui::TextFormat| {
        ui.painter()
            .layout_job(egui::text::LayoutJob::single_section(
                text.to_owned(),
                format.clone(),
            ))
            .size()
            .x
    };
    let bullet_w = measure("\u{2022}", &desc_format);
    let name_w = measure(&name, &name_format);
    let longest_word_w = name
        .split(' ')
        .map(|word| measure(word, &name_format))
        .fold(0.0_f32, f32::max);
    let desc_no_wrap_w = measure(&desc, &desc_format);
    let body_small_size = desc_format.font_id.size;
    let desc_w = desc_no_wrap_w.min(body_small_size * 4.0);

    let regular_name_w =
        ((width - bullet_w - FORMAT_ROW_BUTTON - FORMAT_ROW_REGULAR_RESERVE) * 0.45).max(0.0);
    let regular = longest_word_w <= regular_name_w;
    let compact =
        width >= bullet_w + name_w + desc_w + FORMAT_ROW_BUTTON + FORMAT_ROW_COMPACT_RESERVE;
    let gap = if regular { 8.0 } else { 4.0 };

    let button_rect_for = |rect: egui::Rect| {
        egui::Rect::from_center_size(
            egui::pos2(rect.right() - FORMAT_ROW_BUTTON / 2.0, rect.center().y),
            egui::vec2(FORMAT_ROW_BUTTON, FORMAT_ROW_BUTTON),
        )
    };

    // 先用一个零尺寸探针算行高(galley 排版不依赖 allocate 的矩形坐标,
    // 只依赖 wrap.max_width), 再按行高分配矩形并画面。
    let stacked = !regular && !compact;
    let text_left_gap = gap;
    let text_right_gap = gap;
    let text_width =
        (width - bullet_w - text_left_gap - FORMAT_ROW_BUTTON - text_right_gap).max(0.0);

    let (name_col_w, desc_col_w) = if regular {
        (regular_name_w, (text_width - regular_name_w - gap).max(0.0))
    } else if compact {
        (name_w, (text_width - name_w - gap).max(0.0))
    } else {
        (text_width, text_width)
    };

    let mut name_job = egui::text::LayoutJob::single_section(name.clone(), name_format.clone());
    name_job.wrap.max_width = name_col_w;
    let mut desc_job = egui::text::LayoutJob::single_section(desc.clone(), desc_format.clone());
    desc_job.wrap.max_width = desc_col_w;
    let name_galley = ui.painter().layout_job(name_job);
    let desc_galley = ui.painter().layout_job(desc_job);
    let name_h = name_galley.size().y;
    let desc_h = desc_galley.size().y;

    let content_h = if stacked {
        name_h + desc_h + 2.0
    } else {
        name_h.max(desc_h)
    };
    let row_h = content_h.max(FORMAT_ROW_BUTTON) + FORMAT_ROW_PAD_V * 2.0;

    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, row_h), egui::Sense::hover());
    ui.painter().text(
        egui::pos2(rect.left(), rect.center().y),
        egui::Align2::LEFT_CENTER,
        "\u{2022}",
        text_format(TypeToken::BodySmall).font_id,
        scheme.primary,
    );
    let text_left = rect.left() + bullet_w + text_left_gap;
    let button_rect = button_rect_for(rect);

    if stacked {
        let block_top = rect.center().y - content_h / 2.0;
        ui.painter().galley(
            egui::pos2(text_left, block_top),
            name_galley,
            scheme.on_surface,
        );
        ui.painter().galley(
            egui::pos2(text_left, block_top + name_h + 2.0),
            desc_galley,
            scheme.on_surface_variant,
        );
    } else {
        let name_top = rect.center().y - name_h / 2.0;
        ui.painter().galley(
            egui::pos2(text_left, name_top),
            name_galley,
            scheme.on_surface,
        );
        let desc_left = text_left + name_col_w + gap;
        let desc_top = rect.center().y - desc_h / 2.0;
        ui.painter().galley(
            egui::pos2(desc_left, desc_top),
            desc_galley,
            scheme.on_surface_variant,
        );
    }

    let response = ui.interact(
        button_rect,
        ui.scope_id().with(("format_detail", format.dbg_name())),
        egui::Sense::click(),
    );
    crate::render::icons::paint_icon(
        ui.painter(),
        &crate::render::icons::INFO_OUTLINED,
        egui::Rect::from_center_size(
            button_rect.center(),
            egui::vec2(FORMAT_ROW_ICON_SIZE, FORMAT_ROW_ICON_SIZE),
        ),
        scheme.on_surface_variant,
    );
    if response.clicked() {
        Some(format)
    } else {
        None
    }
}

/// 玻璃分组行(近似 render/settings.rs::show_settings_list_row 同款外观,
/// SupportedFormatsGrouped :962-994 消费 SettingsListRow title+subtitle+
/// trailing 信息按钮, showDisclosure=false): 标题+说明两行, 行间分隔线,
/// 行尾信息按钮。
fn paint_format_row_glass(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    format: crate::screens::import::format_card::ImportFormat,
    show_top_separator: bool,
) -> Option<crate::screens::import::format_card::ImportFormat> {
    let name = crate::render::strings::resolve_string(format.name_key());
    let desc = crate::render::strings::resolve_string(format.desc_key());
    if show_top_separator {
        let (rect, _) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
        ui.painter().rect_filled(
            rect.shrink2(egui::vec2(16.0, 0.0)),
            0.0,
            scheme.on_surface_variant.gamma_multiply(0.3),
        );
    }
    let line_h = text_format(TypeToken::BodyMedium)
        .line_height
        .unwrap_or(20.0);
    let desc_line_h = text_format(TypeToken::BodySmall)
        .line_height
        .unwrap_or(16.0);
    let row_h = (line_h + desc_line_h + 2.0).max(GLASS_FORMAT_BUTTON) + FORMAT_ROW_PAD_V * 2.0;
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, row_h), egui::Sense::hover());
    let text_left = rect.left() + GLASS_FORMAT_TITLE_PAD_H;
    let button_rect = egui::Rect::from_center_size(
        egui::pos2(
            rect.right() - GLASS_FORMAT_TITLE_PAD_H - GLASS_FORMAT_BUTTON / 2.0,
            rect.center().y,
        ),
        egui::vec2(GLASS_FORMAT_BUTTON, GLASS_FORMAT_BUTTON),
    );
    ui.painter().text(
        egui::pos2(text_left, rect.center().y - line_h / 2.0),
        egui::Align2::LEFT_CENTER,
        &name,
        text_format(TypeToken::BodyMedium).font_id,
        scheme.on_surface,
    );
    ui.painter().text(
        egui::pos2(text_left, rect.center().y + desc_line_h / 2.0 + 1.0),
        egui::Align2::LEFT_CENTER,
        &desc,
        text_format(TypeToken::BodySmall).font_id,
        scheme.on_surface_variant,
    );
    let response = ui.interact(
        button_rect,
        ui.scope_id()
            .with(("format_detail_glass", format.dbg_name())),
        egui::Sense::click(),
    );
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::Button,
            ui.is_enabled(),
            crate::render::strings::resolve_string("format_detail_content_desc"),
        )
    });
    // GlasmioChromeBridge.kt:344-362 的 info.circle，22图形居中于44触达区。
    let center = button_rect.center();
    let tint = if ui.is_enabled() {
        scheme.primary
    } else {
        with_alpha(scheme.primary, 0.38)
    };
    let radius = GLASS_FORMAT_ICON_SIZE * 0.5 - 1.0;
    let stroke = egui::Stroke::new(1.5, tint);
    ui.painter().circle_stroke(center, radius, stroke);
    ui.painter()
        .circle_filled(center + egui::vec2(0.0, -4.3), 1.1, tint);
    ui.painter().line_segment(
        [
            center + egui::vec2(0.0, -0.8),
            center + egui::vec2(0.0, 5.2),
        ],
        stroke,
    );
    if response.clicked() {
        Some(format)
    } else {
        None
    }
}

/// 支持格式卡宿主(经典 :560-586 卡片, 玻璃 :962-994 分组): 入口行之后隔 20,
/// 卡片之后再留 24(由调用方 show_import_entry 负责两侧间距)。
pub fn show_supported_formats_card(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    glass: bool,
) -> Option<crate::screens::import::format_card::ImportFormat> {
    use crate::screens::import::format_card::ImportFormat;
    let mut action = None;
    if glass {
        styled_label(
            ui,
            &crate::render::strings::resolve_string("import_supported_formats"),
            TypeToken::BodyMedium,
            scheme.on_surface_variant,
        );
        ui.add_space(GLASS_FORMAT_TITLE_PAD_B);
        for (i, format) in ImportFormat::ALL.into_iter().enumerate() {
            if let Some(f) = paint_format_row_glass(ui, scheme, format, i > 0) {
                action = Some(f);
            }
        }
    } else {
        egui::Frame::new()
            .fill(scheme.surface_container)
            .corner_radius(corner_radius(ShapeToken::Large))
            .inner_margin(egui::Margin::same(FORMAT_CARD_PAD as i8))
            .show(ui, |ui| {
                let mut title_font = text_format(TypeToken::TitleSmall).font_id;
                title_font.family = medium_family();
                let title = crate::render::strings::resolve_string("import_supported_formats");
                let (rect, _) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), title_font.size + 4.0),
                    egui::Sense::hover(),
                );
                ui.painter().text(
                    egui::pos2(rect.left(), rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    &title,
                    title_font,
                    scheme.on_surface,
                );
                ui.add_space(FORMAT_CARD_TITLE_GAP);
                for format in ImportFormat::ALL {
                    if let Some(f) = paint_format_row(ui, scheme, format) {
                        action = Some(f);
                    }
                }
            });
    }
    action
}

/// 导入入口页(AddTableScreen 消费面): 内容进竖向滚动区, 左右边距合计 20、
/// 上下各 8(:339-347, 外壳本层零叠加, main.rs 子页外壳现无横向边距);
/// 玻璃主题整组入口加一张卡(surfaceContainer/圆角26/padding h12v4, :388-396)。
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
    ui_style: sleepy_core::prefs::store::UiStyle,
) -> Option<EntryPaintAction> {
    let glass = ui_style == sleepy_core::prefs::store::UiStyle::LiquidGlass;
    let mut action = None;
    egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(PAGE_PAD_H, PAGE_PAD_V))
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("import_entry_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if glass {
                        egui::Frame::new()
                            .fill(scheme.surface_container)
                            .corner_radius(GLASS_GROUP_CORNER)
                            .inner_margin(egui::Margin::symmetric(
                                GLASS_GROUP_PAD_H,
                                GLASS_GROUP_PAD_V,
                            ))
                            .show(ui, |ui| {
                                action = paint_entry_rows(
                                    ui,
                                    scheme,
                                    state,
                                    input_text,
                                    adding_courses,
                                    glass,
                                );
                            });
                    } else {
                        action =
                            paint_entry_rows(ui, scheme, state, input_text, adding_courses, glass);
                    }
                    if inline_error {
                        if let Some(error) = state.error_message() {
                            styled_label(ui, error, TypeToken::BodySmall, scheme.error);
                        }
                    }
                    ui.add_space(FORMAT_SECTION_GAP_BEFORE);
                    let format_action = show_supported_formats_card(ui, scheme, glass);
                    if action.is_none() {
                        action = format_action.map(EntryPaintAction::FormatDetail);
                    }
                    ui.add_space(FORMAT_SECTION_GAP_AFTER);
                });
        });
    action
}

/// AI 转换提示词取值单点(import_entry AiPrompt 行复制与本弹窗复制按钮共用,
/// 文案只在 ai_prompt_text 存一份, 不另造第二个取值点)。
pub fn ai_prompt_text(locale: &str) -> String {
    crate::render::strings::resolve_string_locale("ai_prompt_text", locale)
}

/// strings.xml 里格式示例块存字面 `\n`/`\t`(ICS DESCRIPTION 转义惯例同款,
/// 非真换行/制表符), 画之前统一还原。
fn unescape_example(text: &str) -> String {
    text.replace("\\n", "\n").replace("\\t", "\t")
}

/// 等宽字号字体(示例块/AI Prompt 文本, labelSmall/bodySmall 字号走等宽族,
/// 字色由调用方传入)。
fn monospace_format(size: f32, color: Color32) -> egui::TextFormat {
    let mut format = text_format(TypeToken::BodySmall);
    format.font_id = egui::FontId::monospace(size);
    format.color = color;
    format
}

/// 格式详情弹窗帧动作(FormatDetailDialog, ImportSheet.kt:1195-1385)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormatHelpDialogAction {
    /// 点遮罩/Esc/「知道了」关闭(:1385 onDismissRequest), 只关弹窗不影响
    /// 导入页在场(由调用方 Esc 返回链保证, 本函数只画与回传)。
    Close,
}

const FORMAT_HELP_BODY_MAX_HEIGHT: f32 = 440.0;
/// 正文滚动区高度地板, 窄视口下也留出可读的最小可滚动高度。
const FORMAT_HELP_BODY_MIN_HEIGHT: f32 = 48.0;
/// 弹窗宽度/正文可用高度相对视口的留边(左右各 16、上下各 16, 对位 M3
/// AlertDialog 外边距折算)。
const FORMAT_HELP_VIEWPORT_MARGIN: f32 = 32.0;
/// 弹窗除正文滚动区外的固定高度(标题行 + 标题下留白 16 + 正文下留白 24 +
/// 「知道了」按钮 40 + 弹窗内边距上下各 24): 约 16(标题字号/行高近似) +
/// 16 + 24 + 40 + 48 = 144, 另加滚动区与按钮之间的呼吸量, 标定 156。
const FORMAT_HELP_CHROME_HEIGHT_DP: f32 = 156.0;
const FORMAT_HELP_ITEM_GAP: f32 = 12.0;
const FORMAT_HELP_BULLET_GAP: f32 = 8.0;
const FORMAT_HELP_EXAMPLE_PAD: f32 = 12.0;
const FORMAT_HELP_SCRIM_ALPHA: f32 = 0.32;
const FORMAT_HELP_CLOSE_BUTTON_H: f32 = 40.0;
/// 经典圆角 medium(12dp)与玻璃折算值相同, 两支走同一字面量。
const FORMAT_HELP_EXAMPLE_CORNER_DP: f32 = 12.0;
/// PLAIN 专属 AI 提示词块(primaryContainer 底, 圆角 large: 经典 16/玻璃 26)。
const AI_BLOCK_PAD: f32 = 14.0;
const AI_BLOCK_GAP: f32 = 10.0;
const AI_BLOCK_CORNER_CLASSIC_DP: f32 = 16.0;
const AI_BLOCK_CORNER_GLASS_DP: f32 = 26.0;
const AI_TEXT_PAD: f32 = 10.0;
const AI_COPY_BUTTON_H: f32 = 48.0;
const AI_COPY_ICON_SIZE: f32 = 16.0;
const AI_COPY_ICON_GAP: f32 = 6.0;

/// 格式详情弹窗(ImportSheet.kt:1195-1385 FormatDetailDialog): 标题(格式名,
/// titleLarge onSurface) → 正文滚动区(最高 440, 子项间距 12: 适用场景
/// format_*_when bodyMedium onSurfaceVariant → 「识别要求」小标题 → 逐条
/// 要求(resolve_array format_*_spec, 圆点 primary 右距 8, bodySmall) →
/// 「示例」小标题 → 等宽示例块) → PLAIN 专属 AI Prompt 块(:1213-1231 仅
/// PLAIN 分支) → 右下「知道了」文字按钮。背景遮罩 + 点遮罩/Esc 关闭对位
/// 桌面既有 Area+Frame 折算先例(show_jw_update_confirm clicked_elsewhere);
/// Esc 本函数不读键盘, 由调用方 Esc 链在弹窗在场时拦截并调用本函数同款
/// 关闭动作, 不下穿到导入页返回链(与 dismiss_jw_error_dialog_on_back 同口径)。
pub fn show_format_help_dialog(
    ctx: &egui::Context,
    scheme: &WakeUpColorScheme,
    format: crate::screens::import::format_card::ImportFormat,
    glass: bool,
    locale: &str,
) -> Option<FormatHelpDialogAction> {
    use crate::render::strings::resolve_string_locale;

    let viewport = ctx.viewport_rect();
    let raw_width = (viewport.width() - FORMAT_HELP_VIEWPORT_MARGIN).max(0.0);
    let dialog_width = if raw_width < DIALOG_MIN_WIDTH_DP {
        raw_width
    } else {
        raw_width.min(DIALOG_MAX_WIDTH_DP)
    };
    let content_width = (dialog_width - 2.0 * DIALOG_PADDING_DP).max(0.0);
    let scroll_max_height =
        (viewport.height() - FORMAT_HELP_VIEWPORT_MARGIN - FORMAT_HELP_CHROME_HEIGHT_DP)
            .clamp(FORMAT_HELP_BODY_MIN_HEIGHT, FORMAT_HELP_BODY_MAX_HEIGHT);

    if let Some(theme) = crate::render::dialog_shell::current_dialog_theme(ctx)
        .filter(|theme| theme.style == crate::shell::nav::UiStyle::LiquidGlass)
    {
        use crate::render::dialog_actions::{show_dialog_actions, DialogActionSpec};
        let title = resolve_string_locale(format.name_key(), locale);
        let close_label = resolve_string_locale("format_help_close", locale);
        let (response, choice) = crate::render::dialog_shell::themed_dialog(
            ctx,
            scheme,
            theme,
            egui::Id::unique("format_help_dialog_glass"),
            &title,
            |ui, _| {
                egui::ScrollArea::vertical()
                    .id_salt("format_help_body")
                    .max_height(scroll_max_height)
                    .min_scrolled_height(scroll_max_height)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        paint_format_help_body(ui, scheme, format, true, locale)
                    });
            },
            |ui, width, ()| {
                show_dialog_actions(
                    ui,
                    scheme,
                    &DialogActionSpec {
                        dismiss: None,
                        third: None,
                        confirm: &close_label,
                        destructive: false,
                        third_destructive: false,
                    },
                    width,
                )
            },
        );
        return (choice.is_some() || crate::render::dialog_shell::dismiss_requested(&response))
            .then_some(FormatHelpDialogAction::Close);
    }

    let mut action = None;
    let frame = egui::Frame::new()
        .fill(scheme.surface_container_high)
        .corner_radius(corner_radius(ShapeToken::ExtraLarge))
        .inner_margin(egui::Margin::same(DIALOG_PADDING_DP as i8));
    let backdrop_color = crate::render::theme::with_alpha(scheme.scrim, FORMAT_HELP_SCRIM_ALPHA);
    let modal_response = egui::Modal::new(egui::Id::unique("format_help_dialog"))
        .frame(frame)
        .backdrop_color(backdrop_color)
        .show(ctx, |ui| {
            ui.set_width(content_width);
            ui.spacing_mut().item_spacing.y = 0.0;
            let title = resolve_string_locale(format.name_key(), locale);
            styled_label(ui, &title, TypeToken::TitleLarge, scheme.on_surface);
            ui.add_space(DIALOG_TITLE_BOTTOM_DP);
            egui::ScrollArea::vertical()
                .id_salt("format_help_body")
                .max_height(scroll_max_height)
                .min_scrolled_height(scroll_max_height)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    paint_format_help_body(ui, scheme, format, glass, locale);
                });
            ui.add_space(DIALOG_TEXT_BOTTOM_DP);
            let close_label = resolve_string_locale("format_help_close", locale);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if paint_text_button(ui, &close_label, scheme.primary, FORMAT_HELP_CLOSE_BUTTON_H) {
                    action = Some(FormatHelpDialogAction::Close);
                }
            });
        });
    if action.is_none() && modal_response.should_close() {
        action = Some(FormatHelpDialogAction::Close);
    }
    action
}

/// 格式帮助弹窗正文(经典与玻璃两支共用): 适用场景 → 识别要求 → 示例 →
/// PLAIN 专属 AI 提示词块。玻璃支的圆角按玻璃折算值取值。
fn paint_format_help_body(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    format: crate::screens::import::format_card::ImportFormat,
    glass: bool,
    locale: &str,
) {
    use crate::render::strings::resolve_string_locale;
    use crate::render::strings_arrays::resolve_array;
    use crate::screens::import::format_card::ImportFormat;

    let example_corner = if glass {
        FORMAT_HELP_EXAMPLE_CORNER_DP
    } else {
        corner_radius(ShapeToken::Medium)
    };
    let ai_block_corner = if glass {
        AI_BLOCK_CORNER_GLASS_DP
    } else {
        AI_BLOCK_CORNER_CLASSIC_DP
    };
    ui.spacing_mut().item_spacing.y = FORMAT_HELP_ITEM_GAP;
    let when_text = resolve_string_locale(format.when_key(), locale);
    styled_label(
        ui,
        &when_text,
        TypeToken::BodyMedium,
        scheme.on_surface_variant,
    );
    paint_semibold_label(
        ui,
        &resolve_string_locale("format_help_spec", locale),
        scheme.on_surface,
    );
    // resolve_array 用短标签("zh"/"en"/"es"/"ja"/"zh-TW"),
    // 与 resolve_string_locale 内部 ui_locale_tag 同口径转换,
    // 调用方传入的偏好语言("zh-CN" 等)需先折算。
    let array_locale = crate::render::strings::ui_locale_tag(locale);
    let specs = resolve_array(format.spec_array_key(), array_locale).unwrap_or_default();
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = FORMAT_HELP_BULLET_GAP;
        for item in &specs {
            paint_help_bullet(ui, item, scheme);
        }
    });
    paint_semibold_label(
        ui,
        &resolve_string_locale("format_help_example", locale),
        scheme.on_surface,
    );
    let example = unescape_example(&resolve_string_locale(format.example_key(), locale));
    egui::Frame::new()
        .fill(scheme.surface_container)
        .corner_radius(example_corner)
        .inner_margin(egui::Margin::same(FORMAT_HELP_EXAMPLE_PAD as i8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let job = egui::text::LayoutJob::single_section(
                example,
                monospace_format(
                    text_format(TypeToken::BodySmall).font_id.size,
                    scheme.on_surface,
                ),
            );
            ui.add(egui::Label::new(job).wrap());
        });
    if format == ImportFormat::Plain {
        paint_ai_prompt_block(ui, scheme, locale, glass, ai_block_corner);
    }
}

/// 小标题(titleSmall 半粗 onSurface): format_help_spec/format_help_example/
/// ai_prompt_title 共用同一字重折算(medium_family, 对位「半粗」)。
fn paint_semibold_label(ui: &mut egui::Ui, text: &str, color: Color32) {
    let mut format = text_format(TypeToken::TitleSmall);
    format.font_id.family = medium_family();
    format.color = color;
    let job = egui::text::LayoutJob::single_section(text.to_string(), format);
    ui.add(egui::Label::new(job));
}

/// 逐条要求行(ImportSheet.kt:1253-1269): 圆点 primary, 右距 8,
/// 文字 bodySmall onSurfaceVariant 可换行。
fn paint_help_bullet(ui: &mut egui::Ui, text: &str, scheme: &WakeUpColorScheme) {
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = FORMAT_HELP_BULLET_GAP;
        let bullet_font = text_format(TypeToken::BodySmall).font_id;
        ui.label(
            egui::RichText::new("\u{2022}")
                .font(bullet_font)
                .color(scheme.primary),
        );
        // 横排默认不换行, 长条目会把弹窗撑宽; ui.label 已把光标推过圆点
        // 宽度与 item_spacing, available_width 即剩余宽度, 不再重复扣减。
        // 第二行与首行同一个 Label 左缘对齐(文字起点, 非圆点)。
        let text_width = ui.available_width().max(0.0);
        let mut format = text_format(TypeToken::BodySmall);
        format.color = scheme.on_surface_variant;
        let mut job = egui::text::LayoutJob::single_section(text.to_string(), format);
        job.wrap.max_width = text_width;
        ui.add(egui::Label::new(job).wrap());
    });
}

/// 纯文本格式专属 AI 提示词块(ImportSheet.kt:1213-1231 仅 PLAIN 分支):
/// primaryContainer 底、圆角 large(经典 16/玻璃 26)、内边距 14、子项间距 10;
/// 标题/提示 onPrimaryContainer, 示例文本等宽 labelSmall surfaceContainer
/// 底圆角 medium 内边距 10; 整宽 48 高 primary 复制按钮。
fn paint_ai_prompt_block(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    locale: &str,
    glass: bool,
    corner: f32,
) {
    use crate::render::strings::resolve_string_locale;
    egui::Frame::new()
        .fill(scheme.primary_container)
        .corner_radius(corner)
        .inner_margin(egui::Margin::same(AI_BLOCK_PAD as i8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = AI_BLOCK_GAP;
            paint_semibold_label(
                ui,
                &resolve_string_locale("ai_prompt_title", locale),
                scheme.on_primary_container,
            );
            styled_label(
                ui,
                &resolve_string_locale("ai_prompt_hint", locale),
                TypeToken::BodySmall,
                scheme.on_primary_container,
            );
            let prompt_text = ai_prompt_text(locale);
            egui::Frame::new()
                .fill(scheme.surface_container)
                .corner_radius(corner_radius(ShapeToken::Medium))
                .inner_margin(egui::Margin::same(AI_TEXT_PAD as i8))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let job = egui::text::LayoutJob::single_section(
                        prompt_text,
                        monospace_format(
                            text_format(TypeToken::LabelSmall).font_id.size,
                            if glass {
                                scheme.on_primary_container
                            } else {
                                scheme.on_surface
                            },
                        ),
                    );
                    ui.add(egui::Label::new(job).wrap());
                });
            if paint_copy_prompt_button(
                ui,
                scheme,
                &resolve_string_locale("copy_prompt", locale),
                glass,
            ) {
                ui.ctx().copy_text(ai_prompt_text(locale));
            }
        });
}

/// 整宽高 48 的 primary 复制按钮: CONTENT_COPY_OUTLINED 16 + 间距 6 +
/// copy_prompt 文案(labelLarge onPrimary)。玻璃支: primary 12% 底、圆角为
/// 高度一半、图标与文字同为 primary, 文字字体走玻璃动作字体。
fn paint_copy_prompt_button(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    label: &str,
    glass: bool,
) -> bool {
    let width = ui.available_width();
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(width, AI_COPY_BUTTON_H), egui::Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    let (fill, corner, content_color, font_id, label_w) = if glass {
        let primary = scheme.primary;
        let font_id = crate::render::dialog_actions::glass_action_format(primary).font_id;
        let label_w = ui
            .painter()
            .layout_no_wrap(label.to_owned(), font_id.clone(), primary)
            .size()
            .x;
        let fill = egui::Color32::from_rgba_unmultiplied(primary.r(), primary.g(), primary.b(), 31);
        (fill, rect.height() / 2.0, primary, font_id, label_w)
    } else {
        (
            scheme.primary,
            corner_radius(ShapeToken::Large),
            scheme.on_primary,
            text_format(TypeToken::LabelLarge).font_id,
            measure_text_no_wrap(ui, label, TypeToken::LabelLarge),
        )
    };
    if glass {
        crate::render::dialog_shell::register_action_press(ui, &response);
    }
    ui.painter().rect_filled(rect, corner, fill);
    let group_w = AI_COPY_ICON_SIZE + AI_COPY_ICON_GAP + label_w;
    let start_x = rect.center().x - group_w / 2.0;
    crate::render::icons::paint_icon(
        ui.painter(),
        &crate::render::icons::CONTENT_COPY_OUTLINED,
        egui::Rect::from_center_size(
            egui::pos2(start_x + AI_COPY_ICON_SIZE / 2.0, rect.center().y),
            egui::vec2(AI_COPY_ICON_SIZE, AI_COPY_ICON_SIZE),
        ),
        content_color,
    );
    ui.painter().text(
        egui::pos2(
            start_x + AI_COPY_ICON_SIZE + AI_COPY_ICON_GAP,
            rect.center().y,
        ),
        egui::Align2::LEFT_CENTER,
        label,
        font_id,
        content_color,
    );
    response.clicked()
}

/// 底部右侧文字按钮(format_help_close): primary 色, 高至少 40, 点击区整宽
/// 不强制, 只保证命中区达标高度。
fn paint_text_button(ui: &mut egui::Ui, label: &str, color: Color32, min_height: f32) -> bool {
    let width = measure_text_no_wrap(ui, label, TypeToken::LabelLarge) + 24.0;
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(width, min_height), egui::Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        text_format(TypeToken::LabelLarge).font_id,
        color,
    );
    response.clicked()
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
/// 主题由页面公共作用域提供；无作用域时使用经典后备。
pub fn show_jw_error_dialog(
    ctx: &egui::Context,
    scheme: &WakeUpColorScheme,
    message: &str,
    dump_progress: Option<DiagDumpProgress>,
    locale: &str,
) -> Option<JwErrorDialogAction> {
    let theme = crate::render::dialog_shell::current_dialog_theme(ctx).unwrap_or(
        crate::render::dialog_shell::DialogTheme {
            style: crate::shell::nav::UiStyle::Classic,
            dark: ctx.global_style().visuals.dark_mode,
            tier: None,
        },
    );
    show_jw_error_dialog_themed(ctx, scheme, theme, message, dump_progress, locale)
}

fn jw_error_actions(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    glass: bool,
    width: f32,
    locale: &str,
) -> Option<JwErrorDialogAction> {
    use crate::render::dialog_actions::{
        show_dialog_actions, show_glass_dialog_actions, DialogActionChoice, DialogActionSpec,
    };
    use crate::render::strings::resolve_string_locale;
    let third = resolve_string_locale("jw_diag_export_btn", locale);
    let confirm = resolve_string_locale("jw_err_dismiss", locale);
    let spec = DialogActionSpec {
        dismiss: None,
        third: Some(&third),
        confirm: &confirm,
        destructive: false,
        third_destructive: false,
    };
    let choice = if glass {
        show_glass_dialog_actions(ui, scheme, &spec, width, true)
    } else {
        show_dialog_actions(ui, scheme, &spec, width)
    };
    match choice {
        Some(DialogActionChoice::Third) => Some(JwErrorDialogAction::ExportDiagnostics),
        Some(DialogActionChoice::Confirm | DialogActionChoice::Dismiss) => {
            Some(JwErrorDialogAction::Dismiss)
        }
        None => None,
    }
}

/// JwImportActivity.kt:1494-1555。经典动作在正文后20，玻璃动作独立；导出进度始终属于正文。
pub fn show_jw_error_dialog_themed(
    ctx: &egui::Context,
    scheme: &WakeUpColorScheme,
    theme: crate::render::dialog_shell::DialogTheme,
    message: &str,
    dump_progress: Option<DiagDumpProgress>,
    locale: &str,
) -> Option<JwErrorDialogAction> {
    use crate::render::dialog_shell::{dismiss_requested, themed_dialog};
    let glass = theme.style == crate::shell::nav::UiStyle::LiquidGlass;
    let (response, action) = themed_dialog(
        ctx,
        scheme,
        theme,
        egui::Id::unique("jw_error_dialog"),
        &crate::render::strings::resolve_string_locale("jw_error_dialog_title", locale),
        |ui, width| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let limit = crate::render::scroll_limit::scroll_area_height_limit(
                320.0,
                ctx.content_rect().height(),
                if dump_progress.is_some() {
                    360.0
                } else {
                    220.0
                },
            );
            egui::ScrollArea::vertical()
                .id_salt("jw_error_dialog_message")
                .max_height(limit)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    styled_label(
                        ui,
                        message,
                        TypeToken::BodyMedium,
                        scheme.on_surface_variant,
                    );
                });
            let classic = if glass {
                None
            } else {
                ui.add_space(20.0);
                jw_error_actions(ui, scheme, false, width, locale)
            };
            if let Some(progress) = dump_progress {
                ui.add_space(12.0);
                paint_diag_progress_card(ui, scheme, progress, locale);
            }
            classic
        },
        |ui, width, classic| {
            if glass {
                jw_error_actions(ui, scheme, true, width, locale)
            } else {
                classic
            }
        },
    );
    action.or_else(|| dismiss_requested(&response).then_some(JwErrorDialogAction::Dismiss))
}

// jw-outcomes 批: 跨弹窗复用(jw_catalog_notice 的「仍要尝试/关闭」两键布局
// 同款 DialogActionButtons 折算), 放宽到 pub(crate)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogButton {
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
pub fn dialog_action_buttons(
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

/// ExistingTables 弹窗(ImportSheet.kt:766-826)动作: 选中某张课表 / 取消 / 本帧无点击。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExistingTablesDialogAction {
    None,
    Selected(i64),
    Cancel,
}

/// 从现有课表加课弹窗: 标题 add_course_from_existing; 列出除目标表外的
/// 全部课表, 每张一个文字按钮(:778-824); 空列表显示 add_course_no_source
/// (:781); 仅底部取消按钮(无 confirmButton, :820-824); 列表区走
/// scroll_area_height_limit 同口径(窗口可用高度不足时滚动区随之收缩,
/// 取消按钮始终留在可见区域, 对位 edit_paint.rs irregular_node_pick 弹窗)。
pub fn show_existing_tables_dialog(
    ctx: &egui::Context,
    sources: &[(i64, String)],
) -> ExistingTablesDialogAction {
    use crate::render::strings::resolve_string;
    let mut action = ExistingTablesDialogAction::None;
    egui::Window::new(resolve_string("add_course_from_existing"))
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .show(ctx, |ui| {
            // 预留高度口径同 irregular_node_pick(标题栏+列表/按钮间距+取消
            // 按钮默认 interact_size.y=20, 合计约 62)。
            let scroll_limit = crate::render::scroll_limit::scroll_area_height_limit(
                360.0,
                ctx.content_rect().height(),
                62.0,
            );
            egui::ScrollArea::vertical()
                .max_height(scroll_limit)
                .min_scrolled_height(scroll_limit)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    if sources.is_empty() {
                        ui.label(resolve_string("add_course_no_source"));
                    }
                    for (id, name) in sources {
                        if ui.add(egui::Button::new(name.as_str()).wrap()).clicked() {
                            action = ExistingTablesDialogAction::Selected(*id);
                        }
                    }
                });
            if ui.button(resolve_string("cancel")).clicked() {
                action = ExistingTablesDialogAction::Cancel;
            }
        });
    action
}
