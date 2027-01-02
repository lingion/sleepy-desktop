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
    show_dialog_actions_enabled(ui, scheme, spec, available, true)
}

/// 与普通动作组共用顺序和几何，只控制确认键是否可用。
pub fn show_dialog_actions_enabled(
    ui: &mut Ui,
    scheme: &WakeUpColorScheme,
    spec: &DialogActionSpec,
    available: f32,
    confirm_enabled: bool,
) -> Option<DialogActionChoice> {
    if crate::render::dialog_shell::glass_actions_active(ui) {
        return show_glass_dialog_actions(ui, scheme, spec, available, confirm_enabled);
    }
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
        let (bg, fg) = if !confirm_enabled {
            (
                scheme.on_surface.gamma_multiply(0.12),
                scheme.on_surface.gamma_multiply(0.38),
            )
        } else if spec.destructive {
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
        let enabled = choice != DialogActionChoice::Confirm || confirm_enabled;
        let response = if enabled {
            ui.add_sized([width, DIALOG_ACTION_HEIGHT_DP], button)
        } else {
            let opacity = ui.opacity();
            ui.add_enabled_ui(false, |ui| {
                // 禁用色已按 12%/38% 指定，避免 egui 再乘禁用透明度。
                ui.set_opacity(opacity);
                ui.add_sized([width, DIALOG_ACTION_HEIGHT_DP], button)
            })
            .inner
        };
        if response.clicked() {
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

pub(crate) fn glass_action_format(color: Color32) -> egui::TextFormat {
    egui::TextFormat {
        font_id: egui::FontId::new(17.0, crate::theme::fonts::medium_family()),
        line_height: Some(21.0),
        color,
        ..Default::default()
    }
}

/// 两个原生动作以最宽文案能否放进等宽单元决定横排；三键和长文案
/// 整组竖排。普通主题的比例宽度规则保留在 dialog_action_layout。
pub fn glass_action_layout(required: &[f32], available: f32) -> DialogActionLayout {
    let available = available.max(0.0);
    let count = required.len();
    let cell = ((available - DIALOG_ACTION_SPACING_DP * count.saturating_sub(1) as f32)
        / count.max(1) as f32)
        .max(0.0);
    if count <= 2 && required.iter().all(|width| *width <= cell) {
        DialogActionLayout::Horizontal(vec![cell; count])
    } else {
        DialogActionLayout::Vertical(available)
    }
}

/// 玻璃动作区的 16 内缩由外壳独占；这里仅负责 12/8 文本内距、48 最小
/// 高度与 17/21 字阶。正文内的按钮不会进入此路径。
pub fn show_glass_dialog_actions(
    ui: &mut Ui,
    scheme: &WakeUpColorScheme,
    spec: &DialogActionSpec,
    available: f32,
    confirm_enabled: bool,
) -> Option<DialogActionChoice> {
    let mut entries = Vec::new();
    if let Some(label) = spec.dismiss {
        entries.push((DialogActionChoice::Dismiss, label, false));
    }
    if let Some(label) = spec.third {
        entries.push((DialogActionChoice::Third, label, spec.third_destructive));
    }
    entries.push((DialogActionChoice::Confirm, spec.confirm, spec.destructive));
    let required: Vec<f32> = entries
        .iter()
        .map(|(_, label, _)| {
            ui.painter()
                .layout_job(egui::text::LayoutJob::single_section(
                    (*label).to_string(),
                    glass_action_format(scheme.primary),
                ))
                .size()
                .x
                + 24.0
        })
        .collect();
    let layout = glass_action_layout(&required, available);
    let widths = match &layout {
        DialogActionLayout::Horizontal(widths) => widths.clone(),
        DialogActionLayout::Vertical(width) => vec![*width; entries.len()],
    };
    let jobs: Vec<_> = entries
        .iter()
        .zip(&widths)
        .map(|((_, label, destructive), width)| {
            let color = if *destructive {
                scheme.error
            } else {
                scheme.primary
            };
            let mut job = egui::text::LayoutJob::single_section(
                (*label).to_string(),
                glass_action_format(color),
            );
            job.wrap.max_width = (*width - 24.0).max(1.0);
            job.halign = egui::Align::Center;
            job
        })
        .collect();
    let height = jobs
        .iter()
        .map(|job| ui.painter().layout_job(job.clone()).size().y + 16.0)
        .fold(DIALOG_ACTION_HEIGHT_DP, f32::max);
    let mut clicked = None;
    let mut draw = |ui: &mut Ui, index: usize| {
        let (choice, _, destructive) = entries[index];
        let color = if destructive {
            scheme.error
        } else {
            scheme.primary
        };
        let fill = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 31);
        let button = egui::Button::new(jobs[index].clone())
            .wrap()
            .fill(fill)
            .stroke(egui::Stroke::NONE)
            .corner_radius(egui::CornerRadius::same(255))
            .min_size(egui::vec2(widths[index], height));
        let response = ui
            .add_enabled_ui(
                choice != DialogActionChoice::Confirm || confirm_enabled,
                |ui| {
                    ui.spacing_mut().button_padding = egui::vec2(12.0, 8.0);
                    ui.add_sized([widths[index], height], button)
                },
            )
            .inner;
        crate::render::dialog_shell::register_action_press(ui, &response);
        if response.clicked() {
            clicked = Some(choice);
        }
    };
    match layout {
        DialogActionLayout::Horizontal(_) => {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = DIALOG_ACTION_SPACING_DP;
                for index in 0..entries.len() {
                    draw(ui, index);
                }
            });
        }
        DialogActionLayout::Vertical(_) => {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = DIALOG_ACTION_SPACING_DP;
                for index in 0..entries.len() {
                    draw(ui, index);
                }
            });
        }
    }
    clicked
}
