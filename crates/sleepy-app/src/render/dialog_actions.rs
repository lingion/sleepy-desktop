//! 弹窗按钮组(`DialogActionButtons.kt` 折算): 取消/第三键/确认键共用一套
//! 排版与配色规则, 供 `course_edit_modal` 系三个弹窗(保存管线/删除课程/
//! 改组色)复用。宽度分配拆成纯函数 [`dialog_action_layout`], 不依赖界面,
//! 便于单独测试。

use egui::{Color32, Ui};

use crate::theme::palette::WakeUpColorScheme;
use crate::theme::shape::{corner_radius, ShapeToken};
use crate::theme::type_scale::{text_format, TypeToken};

/// 本帧被点击的键。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogActionChoice {
    Dismiss,
    Third,
    Confirm,
}

/// 三键内容与语气描述; `dismiss`/`third` 缺省时跳过对应键, `confirm` 必有。
pub struct DialogActionSpec<'a> {
    pub dismiss: Option<&'a str>,
    pub third: Option<&'a str>,
    pub confirm: &'a str,
    pub destructive: bool,
    pub third_destructive: bool,
}

/// 键高 48, 圆角 `ShapeToken::Large`, 键间 8。
const DIALOG_ACTION_HEIGHT_DP: f32 = 48.0;
const DIALOG_ACTION_SPACING_DP: f32 = 8.0;
/// 单键必需宽 = 字符数 × 14 + 32。
const DIALOG_ACTION_DP_PER_CHAR: f32 = 14.0;
const DIALOG_ACTION_H_PADDING_DP: f32 = 32.0;

pub fn dialog_action_required_width(label: &str) -> f32 {
    label.chars().count() as f32 * DIALOG_ACTION_DP_PER_CHAR + DIALOG_ACTION_H_PADDING_DP
}

/// 宽度分配结果: 横排给出各键宽度(与入参顺序一一对应), 竖排给出统一整宽。
#[derive(Debug, Clone, PartialEq)]
pub enum DialogActionLayout {
    Horizontal(Vec<f32>),
    Vertical(f32),
}

/// 纯函数: 必需宽之和加间距不超过 `available` 时横排按比例分权重, 否则
/// 整组竖排每键占满 `available`, 顺序不变。
pub fn dialog_action_layout(required: &[f32], spacing: f32, available: f32) -> DialogActionLayout {
    let gaps = spacing * required.len().saturating_sub(1) as f32;
    let total: f32 = required.iter().sum();
    if total > 0.0 && total + gaps <= available {
        let row = available - gaps;
        DialogActionLayout::Horizontal(required.iter().map(|w| row * w / total).collect())
    } else {
        DialogActionLayout::Vertical(available)
    }
}

/// 从左到右固定为取消、第三键、确认; 缺的键跳过。放不下时整组竖排, 顺序
/// 不变(仍是取消在上、确认在下)。返回本帧被点的键。
pub fn show_dialog_actions(
    ui: &mut Ui,
    scheme: &WakeUpColorScheme,
    spec: &DialogActionSpec,
    available: f32,
) -> Option<DialogActionChoice> {
    let mut entries: Vec<(DialogActionChoice, &str, Color32, Color32)> = Vec::new();
    if let Some(label) = spec.dismiss {
        entries.push((
            DialogActionChoice::Dismiss,
            label,
            scheme.secondary_container,
            scheme.on_secondary_container,
        ));
    }
    if let Some(label) = spec.third {
        let (bg, fg) = if spec.third_destructive {
            (scheme.error_container, scheme.on_error_container)
        } else {
            (scheme.secondary_container, scheme.on_secondary_container)
        };
        entries.push((DialogActionChoice::Third, label, bg, fg));
    }
    {
        let (bg, fg) = if spec.destructive {
            (scheme.error_container, scheme.on_error_container)
        } else {
            (scheme.primary, scheme.on_primary)
        };
        entries.push((DialogActionChoice::Confirm, spec.confirm, bg, fg));
    }

    let required: Vec<f32> = entries
        .iter()
        .map(|(_, label, _, _)| dialog_action_required_width(label))
        .collect();
    let layout = dialog_action_layout(&required, DIALOG_ACTION_SPACING_DP, available);

    let mut clicked = None;
    let mut draw_button = |ui: &mut Ui, index: usize, width: f32| {
        let (choice, label, bg, fg) = entries[index];
        let mut format = text_format(TypeToken::LabelLarge);
        format.color = fg;
        let job = egui::text::LayoutJob::single_section(label.to_string(), format);
        let button = egui::Button::new(egui::WidgetText::from(job))
            .fill(bg)
            .stroke(egui::Stroke::NONE)
            .corner_radius(corner_radius(ShapeToken::Large))
            .min_size(egui::vec2(width, DIALOG_ACTION_HEIGHT_DP));
        if ui
            .add_sized([width, DIALOG_ACTION_HEIGHT_DP], button)
            .clicked()
        {
            clicked = Some(choice);
        }
    };

    match layout {
        DialogActionLayout::Horizontal(widths) => {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = DIALOG_ACTION_SPACING_DP;
                for (index, width) in widths.iter().enumerate() {
                    draw_button(ui, index, *width);
                }
            });
        }
        DialogActionLayout::Vertical(width) => {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = DIALOG_ACTION_SPACING_DP;
                for index in 0..entries.len() {
                    draw_button(ui, index, width);
                }
            });
        }
    }
    clicked
}
