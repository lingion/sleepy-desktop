//! 课程编辑批 render 面: AddCourseScreen / OccurrenceEditor / 删表确认对话框绘制。
//! 本层只做像素折算与控件绘制; 决策一律消费 screens/edit 已锁模型,
//! 禁重写判定/文案/顺序逻辑。文案单点 = render::strings(禁裸键)。
//! 视觉/金像归 CI(本机禁 GUI/GPU 执行)。

use egui::{Color32, Ui};

use crate::render::dialog_actions::{show_dialog_actions, DialogActionChoice, DialogActionSpec};
use crate::render::segmented::{show_segmented_at, SegmentOption};
use crate::render::strings::resolve_string;
use crate::render::time_picker_field::time_field_with_dialog;
use crate::screens::edit::course_editor::CourseEditor;
use crate::screens::edit::meeting_block::MeetingBlockDraft;
use crate::screens::edit::save_dialogs::Question;
use crate::theme::course_color::android_parse_color;
use crate::theme::palette::color_from_argb;
use crate::theme::palette::WakeUpColorScheme;
use crate::theme::shape::{corner_radius, ShapeToken};
use crate::theme::type_scale::{text_format, TypeToken};

/// 课程编辑页帧动作(消费方 = main.rs 接线)。
#[derive(Debug, Clone, PartialEq)]
pub enum CourseEditAction {
    Back,
    Save,
    AddSlot,
    ToggleBlock(i32),
    RemoveBlock(i32),
    DeleteCourse,
    ConfirmDeleteCourse,
    CancelDeleteCourse,
    /// 调色盘确认(暂存 → 全组影响确认对话框)。
    PickGroupColor(String),
    ConfirmGroupColor,
    CancelGroupColor,
    ResetGroupColor,
    ApplyWeeksToAll,
    ShowMore,
    ModifyExisting,
    Rename,
    /// 保存管线对话框回答: Some(0)=确认, Some(1)=第三键, None=返回修改。
    DialogAnswer(Option<usize>),
    /// 修复轮 1 接线: 打开改组色调色盘(两段式第一段)。
    OpenGroupPicker,
    PickerConfirm,
    PickerCancel,
    OpenBlockPicker(i32),
    BlockPickerConfirm,
    BlockPickerCancel,
    BlockColorMode(i32, i32),
    SetWeekType(i32, i32),
    ToggleWeekOnBlock(i32, i32),
    ToggleIrregularNode(i32, bool),
    PickExistingEdge(i32),
    OpenNewSlot(i32, i32),
    ConfirmNewSlot(String, String),
    CancelNewSlot,
    OpenSlotEdit(i32, String, String),
    ConfirmSlotEdit(i32, String, String),
    CancelSlotEdit,
    ToggleIrregularTime(i32, bool),
    CancelEdgePick,
    ToggleIrregularOptions(i32),
    /// 逐卡节次滑杆写回(卡 id, 起始节, 结束节): step = e-s+1。
    BlockNodeSlider(i32, i32, i32),
    /// 逐卡周次滑杆写回(卡 id, 起始周, 结束周)。
    BlockWeekSlider(i32, i32, i32),
}

fn fill(key: &str, args: &[&str]) -> String {
    let mut s = resolve_string(key);
    for (i, a) in args.iter().enumerate() {
        let n = i + 1;
        s = s
            .replace(&format!("%{n}$s"), a)
            .replace(&format!("%{n}$d"), a);
    }
    s
}

/// 保存管线对话框(destinations/冲突审批/删除确认): 标题+消息+确认/返回/第三键,
/// 外壳换成 `course_edit_modal`(带遮罩, 点遮罩/Esc 等同「返回修改」)。
/// 按钮组顺序(从左到右)=「返回修改」/第三键/确认, 由 [`show_dialog_actions`]
/// 统一排版。
pub fn show_save_dialog(
    ui: &mut Ui,
    scheme: &WakeUpColorScheme,
    q: &Question,
) -> Option<CourseEditAction> {
    if let Some(theme) = crate::render::dialog_shell::current_dialog_theme(ui.ctx())
        .filter(|theme| theme.style == crate::shell::nav::UiStyle::LiquidGlass)
    {
        let (response, answer) = crate::render::dialog_shell::themed_dialog(
            ui.ctx(),
            scheme,
            theme,
            egui::Id::unique("course_edit_save_dialog"),
            &q.title,
            |ui, _| {
                crate::render::dialog_shell::glass_body_label(
                    ui,
                    &q.message,
                    scheme.on_surface_variant,
                );
            },
            |ui, width, ()| {
                let dismiss = resolve_string("conflict_detail_go_back");
                let confirm = q.choices.first().map(String::as_str).unwrap_or_default();
                show_dialog_actions(
                    ui,
                    scheme,
                    &DialogActionSpec {
                        dismiss: Some(&dismiss),
                        third: q.choices.get(1).map(String::as_str),
                        confirm,
                        destructive: q.destructive,
                        third_destructive: false,
                    },
                    width,
                )
                .map(|choice| match choice {
                    DialogActionChoice::Dismiss => CourseEditAction::DialogAnswer(None),
                    DialogActionChoice::Third => CourseEditAction::DialogAnswer(Some(1)),
                    DialogActionChoice::Confirm => CourseEditAction::DialogAnswer(Some(0)),
                })
            },
        );
        return answer.or_else(|| {
            crate::render::dialog_shell::dismiss_requested(&response)
                .then_some(CourseEditAction::DialogAnswer(None))
        });
    }
    let mut answer = None;
    let should_close = course_edit_modal(
        ui,
        scheme,
        egui::Id::unique("course_edit_save_dialog"),
        &q.title,
        |ui, content_width| {
            egui::ScrollArea::vertical()
                .id_salt("course_edit_save_dialog_message")
                .max_height(300.0)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    styled_label(
                        ui,
                        &q.message,
                        TypeToken::BodyMedium,
                        scheme.on_surface_variant,
                    );
                });
            ui.add_space(16.0);
            let dismiss_label = resolve_string("conflict_detail_go_back");
            let confirm_label = q.choices.first().cloned().unwrap_or_default();
            let third_label = q.choices.get(1).cloned();
            let spec = DialogActionSpec {
                dismiss: Some(dismiss_label.as_str()),
                third: third_label.as_deref(),
                confirm: &confirm_label,
                destructive: q.destructive,
                third_destructive: false,
            };
            if let Some(choice) = show_dialog_actions(ui, scheme, &spec, content_width) {
                answer = Some(match choice {
                    DialogActionChoice::Dismiss => CourseEditAction::DialogAnswer(None),
                    DialogActionChoice::Third => CourseEditAction::DialogAnswer(Some(1)),
                    DialogActionChoice::Confirm => CourseEditAction::DialogAnswer(Some(0)),
                });
            }
        },
    );
    if should_close && answer.is_none() {
        answer = Some(CourseEditAction::DialogAnswer(None));
    }
    answer
}

/// 保存失败弹窗(`AddCourseScreen.kt:569-577`): 标题
/// `occurrence_save_error_title`, 正文是错误文字, 只有一个确定键, 点外部
/// 或确定都清空错误(由调用点据返回值清空 `editor.save_error`)。
pub fn show_save_error_dialog(ui: &mut Ui, scheme: &WakeUpColorScheme, message: &str) -> bool {
    if let Some(theme) = editor_glass_theme(ui, false) {
        let (response, confirmed) = crate::render::dialog_shell::themed_dialog(
            ui.ctx(),
            scheme,
            theme,
            egui::Id::unique("course_edit_save_error_dialog"),
            &resolve_string("occurrence_save_error_title"),
            |ui, _| {
                crate::render::dialog_shell::glass_body_label(
                    ui,
                    message,
                    scheme.on_surface_variant,
                )
            },
            |ui, width, ()| {
                show_dialog_actions(
                    ui,
                    scheme,
                    &DialogActionSpec {
                        dismiss: None,
                        third: None,
                        confirm: &resolve_string("ok"),
                        destructive: false,
                        third_destructive: false,
                    },
                    width,
                )
                .is_some()
            },
        );
        return confirmed || crate::render::dialog_shell::dismiss_requested(&response);
    }
    let mut confirmed = false;
    let should_close = course_edit_modal(
        ui,
        scheme,
        egui::Id::unique("course_edit_save_error_dialog"),
        &resolve_string("occurrence_save_error_title"),
        |ui, content_width| {
            egui::ScrollArea::vertical()
                .id_salt("course_edit_save_error_dialog_message")
                .max_height(300.0)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    styled_label(
                        ui,
                        message,
                        TypeToken::BodyMedium,
                        scheme.on_surface_variant,
                    );
                });
            ui.add_space(16.0);
            let confirm_label = resolve_string("ok");
            let spec = DialogActionSpec {
                dismiss: None,
                third: None,
                confirm: &confirm_label,
                destructive: false,
                third_destructive: false,
            };
            if show_dialog_actions(ui, scheme, &spec, content_width).is_some() {
                confirmed = true;
            }
        },
    );
    should_close || confirmed
}

/// 删表确认对话框: 文案消费 tables::table_delete_message(禁重写)。
pub enum DeleteTableAnswer {
    Confirm,
    Cancel,
    None,
}

pub fn show_delete_table_confirm(
    ui: &mut Ui,
    scheme: &WakeUpColorScheme,
    message: &str,
) -> DeleteTableAnswer {
    match show_page_confirm(
        ui,
        scheme,
        egui::Id::unique("delete_table_confirm"),
        &resolve_string("edit_table_delete_confirm"),
        message,
        &resolve_string("delete"),
        true,
    ) {
        Some(true) => DeleteTableAnswer::Confirm,
        Some(false) => DeleteTableAnswer::Cancel,
        None => DeleteTableAnswer::None,
    }
}

/// 换绑作息确认框(EditTableScreen.kt:587-631)。返回 Some(true) 为确认,
/// Some(false) 为取消, None 为本帧没有操作。
pub fn show_rebind_confirm(ui: &mut Ui, scheme: &WakeUpColorScheme) -> Option<bool> {
    show_page_confirm(
        ui,
        scheme,
        egui::Id::unique("period_rebind_dialog"),
        &resolve_string("period_table_bind_preview_title"),
        &resolve_string("period_table_bind_preview_body"),
        &resolve_string("period_table_preview_confirm"),
        false,
    )
}

fn show_page_confirm(
    ui: &mut Ui,
    scheme: &WakeUpColorScheme,
    id: egui::Id,
    title: &str,
    message: &str,
    confirm: &str,
    destructive: bool,
) -> Option<bool> {
    let theme = crate::render::dialog_shell::current_dialog_theme(ui.ctx()).unwrap_or(
        crate::render::dialog_shell::DialogTheme {
            style: crate::shell::nav::UiStyle::Classic,
            dark: ui.visuals().dark_mode,
            tier: None,
        },
    );
    let (response, answer) = crate::render::dialog_shell::themed_dialog(
        ui.ctx(),
        scheme,
        theme,
        id,
        title,
        |ui, _| {
            crate::render::dialog_shell::dialog_body_label(
                ui,
                theme.style,
                message,
                scheme.on_surface_variant,
            )
        },
        |ui, width, ()| {
            show_dialog_actions(
                ui,
                scheme,
                &DialogActionSpec {
                    dismiss: Some(&resolve_string("cancel")),
                    third: None,
                    confirm,
                    destructive,
                    third_destructive: false,
                },
                width,
            )
        },
    );
    match answer {
        Some(DialogActionChoice::Confirm) => Some(true),
        Some(DialogActionChoice::Dismiss | DialogActionChoice::Third) => Some(false),
        None if crate::render::dialog_shell::dismiss_requested(&response) => Some(false),
        None => None,
    }
}

/// 课程编辑页(完整编辑/简版表单二态由 editor.show_full_editor 决定)。
/// 文本字段直接绑定 editor 状态; 按钮回传动作。
pub fn show_course_editor(
    ui: &mut Ui,
    scheme: &WakeUpColorScheme,
    editor: &mut CourseEditor,
    can_save: bool,
    same_name: bool,
    simple_summary: &str,
    base_time_json: &str,
    max_week: i32,
    glass: bool,
) -> Vec<CourseEditAction> {
    let mut actions = Vec::new();
    let source_hex = editor.group_source_color_hex();
    let time_json = editor.effective_time_json(Some(base_time_json));
    let candidates = sleepy_core::time_table::edge_candidates(&time_json);
    if !editor.show_full_editor {
        // 简版表单(SingleOccurrenceCourseForm 56-150 + ColorSection 2201-2314):
        // 一张卡片(摘要/校验提示/课名/同名提示/别名/老师/地点/备注/颜色一节)
        // + 两个整宽按钮(保存/更多)。保存中时卡片内容不可编辑, 不叠加
        // add_enabled_ui 变淡(对照安卓 fieldColors() 禁用态与正常态同色)。
        let enabled = !editor.saving;
        egui::Frame::new()
            .corner_radius(corner_radius(ShapeToken::ExtraLarge))
            .fill(scheme.surface_container)
            .inner_margin(egui::Margin::same(16))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 0.0;
                styled_label(
                    ui,
                    simple_summary,
                    TypeToken::BodyMedium,
                    scheme.on_surface_variant,
                );
                ui.add_space(12.0);
                for issue in editor.validation_issues.iter() {
                    styled_label(ui, &issue.message, TypeToken::BodySmall, scheme.error);
                    ui.add_space(12.0);
                }
                field(
                    ui,
                    scheme,
                    "course_name_required",
                    &mut editor.course_name,
                    enabled,
                );
                ui.add_space(12.0);
                if same_name {
                    actions.extend(show_same_name_prompt(ui, scheme));
                    ui.add_space(12.0);
                }
                field(
                    ui,
                    scheme,
                    "course_alias",
                    &mut editor.course_alias,
                    enabled,
                );
                ui.add_space(12.0);
                if let Some(b) = editor.blocks.first_mut() {
                    field(ui, scheme, "course_teacher", &mut b.teacher, enabled);
                    ui.add_space(12.0);
                    field(ui, scheme, "course_room", &mut b.room, enabled);
                    ui.add_space(12.0);
                    // 简版表单安卓只写了 minLines = 2, 没有上限(:128-150), 内容多高
                    // 框就多高。
                    multiline_field(
                        ui,
                        scheme,
                        "course_note",
                        &mut b.note,
                        (2, usize::MAX),
                        enabled,
                    );
                    ui.add_space(12.0);
                    let id = b.id;
                    block_color_section(ui, scheme, b, id, &source_hex, enabled, &mut actions);
                }
            });
        ui.add_space(16.0);
        let save_label = if editor.saving {
            "occurrence_busy"
        } else {
            "save_course"
        };
        if action_button(
            ui,
            scheme,
            None,
            &resolve_string(save_label),
            scheme.primary,
            scheme.on_primary,
            can_save && !editor.saving,
        ) {
            actions.push(CourseEditAction::Save);
        }
        ui.add_space(8.0);
        if action_button(
            ui,
            scheme,
            None,
            &resolve_string("occurrence_add_more"),
            scheme.secondary_container,
            scheme.on_secondary_container,
            !editor.saving,
        ) {
            actions.push(CourseEditAction::ShowMore);
        }
    } else {
        if !editor.validation_issues.is_empty() {
            let validation_corner = if glass {
                26.0
            } else {
                corner_radius(ShapeToken::Large)
            };
            egui::Frame::new()
                .corner_radius(validation_corner)
                .fill(scheme.error_container)
                .inner_margin(egui::Margin::same(14))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 6.0;
                    styled_label(
                        ui,
                        &resolve_string("fix_issues_first"),
                        TypeToken::TitleSmall,
                        scheme.on_error_container,
                    );
                    for issue in editor.validation_issues.iter().take(4) {
                        styled_label(
                            ui,
                            &format!("• {}", issue.message),
                            TypeToken::BodySmall,
                            scheme.on_error_container,
                        );
                    }
                    if editor.validation_issues.len() > 4 {
                        styled_label(
                            ui,
                            &fill(
                                "more_unexpanded",
                                &[&(editor.validation_issues.len() - 4).to_string()],
                            ),
                            TypeToken::LabelSmall,
                            scheme.on_error_container,
                        );
                    }
                });
            ui.add_space(14.0);
        }
        // 基础信息卡。
        section(
            ui,
            scheme,
            "course_basic_info",
            "course_basic_info_sub",
            |ui| {
                field(
                    ui,
                    scheme,
                    "course_name_required",
                    &mut editor.course_name,
                    true,
                );
                if same_name {
                    actions.extend(show_same_name_prompt(ui, scheme));
                }
                field(ui, scheme, "course_alias", &mut editor.course_alias, true);
                // 组色节(安卓 2141-2199/2316-2333): 色块 + hex/自动 + 改组色/恢复默认。
                let source = editor.group_source_color_hex();
                let has_custom = crate::theme::course_color::has_custom_color_hex(&source);
                let (reset_clicked, change_clicked) =
                    group_color_section(ui, scheme, &source, has_custom);
                if reset_clicked {
                    actions.push(CourseEditAction::ResetGroupColor);
                }
                if change_clicked {
                    // 修复轮 1 P1: 基线 :581-589 先 ColorPickerDialog 再全组确认, 禁直落常量。
                    actions.push(CourseEditAction::OpenGroupPicker);
                }
            },
        );
        ui.add_space(14.0);
        // 周次范围卡。
        section(ui, scheme, "week_range", "week_range_sub", |ui| {
            let start = editor.start_week.clamp(1, max_week);
            let end = editor.end_week.clamp(start, max_week);
            let summary = if start == end {
                fill("slot_summary_week_single", &[&start.to_string()])
            } else {
                fill(
                    "slot_summary_week_range",
                    &[&start.to_string(), &end.to_string()],
                )
            };
            let baseline = editor
                .editing_course
                .as_ref()
                .map(|c| (c.start_week, c.end_week));
            int_range_slider(
                ui,
                scheme,
                &summary,
                (start, end),
                (1, max_week),
                baseline,
                glass,
                |s, e| {
                    editor.start_week = s;
                    editor.end_week = e;
                },
            );
            if action_button(
                ui,
                scheme,
                None,
                &resolve_string("apply_to_all_slots"),
                scheme.secondary_container,
                scheme.on_secondary_container,
                true,
            ) {
                actions.push(CourseEditAction::ApplyWeeksToAll);
            }
        });
        ui.add_space(14.0);
        // 时段卡。生效时间表 = 课表 timeJson + 暂存新建槽位 + 槽位时间编辑(:315-323)。
        let max_std = sleepy_core::time_table::max_standard_node(&time_json);
        ui.horizontal(|ui| {
            ui.add_space(4.0);
            ui.vertical(|ui| {
                styled_label(
                    ui,
                    &resolve_string("meeting_slots"),
                    TypeToken::TitleMedium,
                    scheme.on_surface,
                );
                ui.add_space(4.0);
                styled_label(
                    ui,
                    &resolve_string("meeting_slots_sub"),
                    TypeToken::BodySmall,
                    scheme.on_surface_variant,
                );
            });
            ui.add_space(4.0);
        });
        let ids: Vec<i32> = editor.blocks.iter().map(|b| b.id).collect();
        let can_remove = editor.can_remove();
        for (index, block) in editor.blocks.iter_mut().enumerate() {
            let id = block.id;
            let title = fill("slot_n", &[&(index + 1).to_string()]);
            let issues: Vec<String> = editor
                .validation_issues
                .iter()
                .filter(|i| i.block_id == Some(id))
                .map(|i| i.message.clone())
                .collect();
            let fill_color = if issues.is_empty() {
                scheme.surface_container_high
            } else {
                scheme.error_container
            };
            let effective_range = if block.is_irregular_node {
                candidates
                    .iter()
                    .find(|c| c.node == block.selected_edge_node && c.exists)
                    .map(|c| (c.start.clone(), c.end.clone()))
            } else {
                None
            };
            let (calendar_summary, detail_summary) =
                crate::screens::edit::meeting_block::meeting_block_summary(
                    block,
                    effective_range
                        .as_ref()
                        .map(|(s, e)| (s.as_str(), e.as_str())),
                );
            let card_corner = if glass {
                26.0
            } else {
                corner_radius(ShapeToken::Large)
            };
            let card_frame = egui::Frame::new()
                .corner_radius(card_corner)
                .fill(fill_color)
                .inner_margin(egui::Margin::same(14))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    // 卡头顺序不变量: 标题+摘要 [删除叉] [折叠箭头]; 三者互不重叠各自独立
                    // 命中区, 点删除叉只删除, 不会同时触发折叠。
                    let mut toggle_clicked = false;
                    let mut remove_clicked = false;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        ui.set_min_height(48.0);
                        let reserved = 48.0 + 8.0 + if can_remove { 48.0 + 8.0 } else { 0.0 };
                        let title_width = (ui.available_width() - reserved).max(1.0);
                        let title_area = ui.allocate_ui_with_layout(
                            egui::vec2(title_width, 0.0),
                            egui::Layout::top_down(egui::Align::Min),
                            |ui| {
                                ui.set_width(title_width);
                                styled_label(ui, &title, TypeToken::TitleSmall, scheme.on_surface);
                                ui.add_space(3.0);
                                styled_label_wrapped(
                                    ui,
                                    &calendar_summary,
                                    TypeToken::LabelSmall,
                                    scheme.on_surface_variant,
                                    title_width,
                                    2,
                                );
                                ui.add_space(3.0);
                                styled_label_wrapped(
                                    ui,
                                    &detail_summary,
                                    TypeToken::BodySmall,
                                    scheme.on_surface_variant,
                                    title_width,
                                    2,
                                );
                            },
                        );
                        let title_hit = ui.interact(
                            title_area.response.rect,
                            ui.scope_id().with(("block_header_toggle", id)),
                            egui::Sense::click(),
                        );
                        if title_hit.clicked() {
                            toggle_clicked = true;
                        }
                        if can_remove {
                            let delete_icon = if glass {
                                &crate::render::icons::CLOSE_ROUNDED
                            } else {
                                &crate::render::icons::CLOSE_OUTLINED
                            };
                            if icon_tap_button(ui, delete_icon, scheme.on_surface_variant).clicked()
                            {
                                remove_clicked = true;
                            }
                        }
                        if glass {
                            let chevron_icon = if block.expanded {
                                &crate::render::icons::KEYBOARD_ARROW_UP_ROUNDED
                            } else {
                                &crate::render::icons::KEYBOARD_ARROW_DOWN_ROUNDED
                            };
                            if icon_tap_button(ui, chevron_icon, scheme.on_surface_variant)
                                .clicked()
                            {
                                toggle_clicked = true;
                            }
                        } else {
                            // AccordionChevron(:74-90): 展开 0→180 度带动画, 经典主题
                            // 靠旋转而不是换图标表示状态。
                            let progress = ui.ctx().animate_bool(
                                ui.scope_id().with(("block_chevron", id)),
                                block.expanded,
                            );
                            if rotating_icon_tap_button(
                                ui,
                                &crate::render::icons::EXPAND_MORE_OUTLINED,
                                scheme.on_surface_variant,
                                progress,
                            )
                            .clicked()
                            {
                                toggle_clicked = true;
                            }
                        }
                    });
                    if toggle_clicked {
                        actions.push(CourseEditAction::ToggleBlock(id));
                    }
                    if remove_clicked {
                        actions.push(CourseEditAction::RemoveBlock(id));
                    }
                    if block.expanded {
                        let mut day_cells: Vec<Option<(bool, String)>> = (1..=7)
                            .map(|day| {
                                let selected = block.days.contains(&day);
                                let label = crate::screens::today::model::localized_day(
                                    day,
                                    &crate::screens::today::model::DAY_NAMES,
                                );
                                Some((selected, label))
                            })
                            .collect();
                        day_cells.push(None); // 周一到周四四格, 周五到周日补一个空位凑四格。
                        for flat in tile_grid(ui, scheme, &day_cells, 4, 8.0, 8.0, 40.0) {
                            let day = flat as i32 + 1;
                            if day <= 7 {
                                if block.days.contains(&day) {
                                    block.days.retain(|d| *d != day);
                                } else {
                                    block.days.push(day);
                                }
                            }
                        }
                        // ---- 修复轮 1 接线: 逐卡节次双头滑杆(MeetingBlockEditor :1518-1549) ----
                        // 标准卡才渲染滑杆; 非常规节次卡走槽位选择。
                        if !block.is_irregular_node {
                            let (node_start, node_end) =
                                crate::screens::edit::occurrence_editor::slider_display(
                                    block.start_node,
                                    block.step,
                                    max_std,
                                );
                            let node_summary_text =
                                crate::screens::edit::occurrence_editor::node_summary(
                                    node_start, node_end,
                                );
                            // 幽灵基线: 两值皆非 null 才有(新卡 null → 无幽灵)。
                            let baseline = match (block.initial_start_node, block.initial_step) {
                                (Some(i0), Some(i1)) => Some((i0, i0 + i1 - 1)),
                                _ => None,
                            };
                            int_range_slider(
                                ui,
                                scheme,
                                &node_summary_text,
                                (node_start, node_end),
                                (1, max_std),
                                baseline,
                                glass,
                                |s, e| {
                                    actions.push(CourseEditAction::BlockNodeSlider(id, s, e));
                                },
                            );
                        }
                        // ---- 非常规选项折叠栏(:1761-1968): 栏头摘要消费已锁 irregular_options_summary ----
                        let summary =
                            crate::screens::edit::meeting_block::irregular_options_summary(
                                block.is_irregular_node,
                                block.is_irregular_time,
                                &block.start_time,
                                &block.end_time,
                                &resolve_string("irregular_node_switch"),
                                &if block.selected_edge_node != 0 {
                                    fill(
                                        "edge_node_label",
                                        &[&block.selected_edge_node.to_string()],
                                    )
                                } else {
                                    String::new()
                                },
                                &resolve_string("irregular_time_switch"),
                            );
                        let sub = if summary.is_empty() {
                            resolve_string("irregular_options_section_sub")
                        } else {
                            summary
                        };
                        // 栏头(:1762-1830): 标题+摘要整行可点, 箭头只是视觉, 不另设命中区,
                        // 与命中区重叠会造成同一次点击被两个 Response 分别计一次。
                        let irregular_header_width = (ui.available_width() - 48.0 - 8.0).max(1.0);
                        let irregular_header = ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            ui.vertical(|ui| {
                                ui.set_width(irregular_header_width);
                                let mut title_format = text_format(TypeToken::BodyMedium);
                                title_format.color = scheme.on_surface;
                                title_format.font_id.family = crate::theme::fonts::medium_family();
                                let title_job = egui::text::LayoutJob::single_section(
                                    resolve_string("irregular_options_section"),
                                    title_format,
                                );
                                ui.add(egui::Label::new(title_job));
                                ui.add_space(2.0);
                                styled_label(
                                    ui,
                                    &sub,
                                    TypeToken::LabelSmall,
                                    scheme.on_surface_variant,
                                );
                            });
                            let (icon_rect, _) = ui
                                .allocate_exact_size(egui::vec2(48.0, 48.0), egui::Sense::hover());
                            if ui.is_rect_visible(icon_rect) {
                                let painted_rect = egui::Rect::from_center_size(
                                    icon_rect.center(),
                                    egui::vec2(24.0, 24.0),
                                );
                                if glass {
                                    let chevron_icon = if block.irregular_options_expanded {
                                        &crate::render::icons::KEYBOARD_ARROW_UP_ROUNDED
                                    } else {
                                        &crate::render::icons::KEYBOARD_ARROW_DOWN_ROUNDED
                                    };
                                    crate::render::icons::paint_icon(
                                        ui.painter(),
                                        chevron_icon,
                                        painted_rect,
                                        scheme.on_surface_variant,
                                    );
                                } else {
                                    // AccordionChevron(:74-90): 展开 0→180 度带动画。
                                    let progress = ui.ctx().animate_bool(
                                        ui.scope_id().with(("irregular_chevron", id)),
                                        block.irregular_options_expanded,
                                    );
                                    paint_rotating_icon(
                                        ui.painter(),
                                        &crate::render::icons::EXPAND_MORE_OUTLINED,
                                        painted_rect,
                                        scheme.on_surface_variant,
                                        progress,
                                    );
                                }
                            }
                        });
                        let irregular_header_hit = ui.interact(
                            irregular_header.response.rect,
                            ui.scope_id().with(("irregular_options_toggle", id)),
                            egui::Sense::click(),
                        );
                        if irregular_header_hit.clicked() {
                            block.irregular_options_expanded = !block.irregular_options_expanded;
                            actions.push(CourseEditAction::ToggleIrregularOptions(id));
                        }
                        if block.irregular_options_expanded {
                            if let Some(next) = switch_row(
                                ui,
                                scheme,
                                "irregular_node_switch",
                                Some("irregular_node_switch_sub"),
                                block.is_irregular_node,
                            ) {
                                actions.push(CourseEditAction::ToggleIrregularNode(id, next));
                            }
                            if block.is_irregular_node {
                                let candidates = &candidates;
                                if let Some(selected) = candidates
                                    .iter()
                                    .find(|c| c.node == block.selected_edge_node && c.exists)
                                {
                                    ui.label(fill(
                                        "edge_node_range",
                                        &[
                                            &selected.node.to_string(),
                                            &selected.start,
                                            &selected.end,
                                        ],
                                    ));
                                    if ui
                                        .button(
                                            resolve_string("irregular_slot_edit_title")
                                                .replace("%1$d", &selected.node.to_string()),
                                        )
                                        .clicked()
                                    {
                                        actions.push(CourseEditAction::OpenSlotEdit(
                                            id,
                                            selected.start.clone(),
                                            selected.end.clone(),
                                        ));
                                    }
                                } else {
                                    ui.label(fill(
                                        "edge_node_label",
                                        &[&block.selected_edge_node.to_string()],
                                    ));
                                }
                            }
                            if let Some(next) = switch_row(
                                ui,
                                scheme,
                                "irregular_time_switch",
                                Some("irregular_time_switch_sub"),
                                block.is_irregular_time,
                            ) {
                                actions.push(CourseEditAction::ToggleIrregularTime(id, next));
                            }
                            if block.is_irregular_time {
                                ui.horizontal(|ui| {
                                    // B04/G07-011 接线: 起止时间改走 TimePickerField(弹 24h 表盘)。
                                    let start_changed = crate::render::time_picker_field::time_field_with_dialog(
                                        ui,
                                        scheme,
                                        egui::Id::unique(("block_start_time", id)),
                                        &mut block.start_time,
                                        &resolve_string("start_time"),
                                        60.0,
                                        false,
                                    );
                                    let end_changed = crate::render::time_picker_field::time_field_with_dialog(
                                        ui,
                                        scheme,
                                        egui::Id::unique(("block_end_time", id)),
                                        &mut block.end_time,
                                        &resolve_string("end_time"),
                                        60.0,
                                        false,
                                    );
                                    if start_changed || end_changed {
                                        crate::screens::edit::course_editor::sync_irregular_duration(block);
                                    }
                                });
                                // NumberField 的输入原文独立于最后一次合法模型值。
                                let input_id = ui.scope_id().with(("irregular_duration_input", id));
                                let model = sleepy_core::format::kotlin_to_int(&block.duration_text).unwrap_or(0);
                                let (last_model, mut input) = ui.ctx().data_mut(|data| {
                                    data.get_temp::<(i32, String)>(input_id)
                                }).unwrap_or_else(|| (model, model.to_string()));
                                if model != last_model && !input.is_empty() {
                                    input = model.to_string();
                                }
                                let previous = input.clone();
                                field(
                                    ui,
                                    scheme,
                                    "irregular_duration_label",
                                    &mut input,
                                    true,
                                );
                                if input != previous {
                                    crate::screens::edit::course_editor::set_irregular_duration(block, &input);
                                }
                                ui.ctx().data_mut(|data| data.insert_temp(input_id, (model, input)));
                            }
                        }
                        // ---- 每卡周次(:1566-1584): 按周次(3)时隐藏滑杆改多选 ----
                        if block.week_type != 3 {
                            ui.add_space(4.0); // 每卡周次滑杆整体上方另加 4。
                            let bw_start = block.start_week.clamp(1, max_week);
                            let bw_end = (block.end_week).clamp(bw_start, max_week);
                            let bw_summary = if bw_start == bw_end {
                                fill("slot_summary_week_single", &[&bw_start.to_string()])
                            } else {
                                fill(
                                    "slot_summary_week_range",
                                    &[&bw_start.to_string(), &bw_end.to_string()],
                                )
                            };
                            // 幽灵基线(:1580-1583 initialStartWeek/initialEndWeek), 与节次
                            // 滑杆同判据; 新卡 null 永不画。
                            let bw_baseline =
                                match (block.initial_start_week, block.initial_end_week) {
                                    (Some(i0), Some(i1)) => Some((i0, i1)),
                                    _ => None,
                                };
                            int_range_slider(
                                ui,
                                scheme,
                                &bw_summary,
                                (bw_start, bw_end),
                                (1, max_week),
                                bw_baseline,
                                glass,
                                |s, e| {
                                    actions.push(CourseEditAction::BlockWeekSlider(id, s, e));
                                },
                            );
                        }
                        // 单双周 + 按周次 4 态(:1587-1604)。
                        let week_type_options = [
                            (0, "week_every"),
                            (1, "week_odd"),
                            (2, "week_even"),
                            (3, "week_custom"),
                        ]
                        .map(|(ty, key)| SegmentOption::new(ty, resolve_string(key)));
                        if let Some(next) = show_segmented_at(
                            ui,
                            scheme,
                            glass,
                            ("week_type", id),
                            &week_type_options,
                            &block.week_type,
                            ui.available_width(),
                            None,
                            Some(scheme.surface_container_highest),
                        ) {
                            actions.push(CourseEditAction::SetWeekType(id, next));
                        }
                        if block.week_type == 3 {
                            styled_label(
                                ui,
                                &fill(
                                    "week_pick_summary",
                                    &[&block
                                        .selected_weeks
                                        .iter()
                                        .filter(|w| **w >= 1 && **w <= max_week)
                                        .count()
                                        .to_string()],
                                ),
                                TypeToken::LabelMedium,
                                scheme.on_surface_variant,
                            );
                            ui.add_space(8.0);
                            let mut week_cells: Vec<Option<(bool, String)>> = (1..=max_week)
                                .map(|week| {
                                    let selected = block.selected_weeks.contains(&week);
                                    Some((selected, week.to_string()))
                                })
                                .collect();
                            let remainder = week_cells.len() % 7;
                            if remainder != 0 {
                                for _ in 0..(7 - remainder) {
                                    week_cells.push(None);
                                }
                            }
                            for flat in tile_grid(ui, scheme, &week_cells, 7, 6.0, 8.0, 40.0) {
                                let week = flat as i32 + 1;
                                if week <= max_week {
                                    actions.push(CourseEditAction::ToggleWeekOnBlock(id, week));
                                }
                            }
                        }
                        field(ui, scheme, "course_teacher", &mut block.teacher, true);
                        field(ui, scheme, "course_room", &mut block.room, true);
                        multiline_field(ui, scheme, "course_note", &mut block.note, (2, 4), true);
                        block_color_section(ui, scheme, block, id, &source_hex, true, &mut actions);
                    }
                    for (index, issue) in issues.iter().enumerate() {
                        if index > 0 {
                            ui.add_space(4.0);
                        }
                        styled_label(ui, issue, TypeToken::LabelSmall, scheme.error);
                    }
                });
            // 落地滚动(安卓 :472-486 animateScrollToItem, 对齐列表顶部): 卡片刚
            // 展开的第一帧高度可能还没稳定, 所以用卡片外框 Frame 的响应矩形(整张
            // 卡的顶边位置), 不依赖卡内内容高度; 滚一次就清空, 不会被新增时段
            // 再次触发(land() 只在命中新卡时才写入这个字段)。
            if editor.pending_scroll_block_id == Some(id) {
                // egui 0.38.0 containers/scroll_area.rs:1224-1235, 按 Align::TOP
                // 对齐时会在 offset 上再减去一个 item_spacing(该分支
                // center_factor=0.0, remap 到 -1.0, spacing 取负号), 卡片因此
                // 停在视口顶下方一个行间距处; 安卓 animateScrollToItem(:481)
                // 不带这个偏移, 经典样式列表 contentPadding 为 0(:731-740),
                // 目标卡顶边应紧贴列表顶。这里把传入的矩形整体下移一个
                // item_spacing.y 抵消前面的减法, 让卡片贴顶。取这个滚动区
                // 内容 ui(show_course_editor 收到的 ui, 不是卡片内部改过
                // 间距的那个 ui)当前的 item_spacing.y。
                let spacing_y = ui.spacing().item_spacing.y;
                let target_rect = card_frame
                    .response
                    .rect
                    .translate(egui::vec2(0.0, spacing_y));
                ui.scroll_to_rect(target_rect, Some(egui::Align::TOP));
                ui.ctx().request_repaint();
                editor.pending_scroll_block_id = None;
            }
            ui.add_space(12.0);
        }
        let _ = ids;
        let add_slot_icon = if glass {
            &crate::render::icons::ADD_ROUNDED
        } else {
            &crate::render::icons::ADD_OUTLINED
        };
        if action_button(
            ui,
            scheme,
            Some(add_slot_icon),
            &resolve_string("add_slot"),
            scheme.secondary_container,
            scheme.on_secondary_container,
            true,
        ) {
            actions.push(CourseEditAction::AddSlot);
        }
        ui.add_space(8.0);
        let save_label = if editor.editing_course.is_some() {
            "save_course"
        } else {
            "create_course_btn"
        };
        let check_icon = if glass {
            &crate::render::icons::CHECK_ROUNDED
        } else {
            &crate::render::icons::CHECK_OUTLINED
        };
        if action_button(
            ui,
            scheme,
            Some(check_icon),
            &resolve_string(save_label),
            scheme.primary,
            scheme.on_primary,
            can_save && !editor.saving,
        ) {
            actions.push(CourseEditAction::Save);
        }
        if editor.editing_course.is_some() {
            ui.add_space(8.0);
            let delete_icon = if glass {
                &crate::render::icons::DELETE_ROUNDED
            } else {
                &crate::render::icons::DELETE_OUTLINED
            };
            if action_button(
                ui,
                scheme,
                Some(delete_icon),
                &resolve_string("delete_course"),
                scheme.error_container,
                scheme.on_error_container,
                true,
            ) {
                actions.push(CourseEditAction::DeleteCourse);
            }
        }
    }
    // 删除课程确认弹窗。
    if editor.delete_confirm {
        if let Some(theme) = editor_glass_theme(ui, glass) {
            let name = editor
                .editing_course
                .as_ref()
                .map(|course| course.course_name.as_str())
                .unwrap_or_default();
            actions.extend(glass_editor_dialog(
                ui,
                scheme,
                theme,
                egui::Id::unique("course_edit_delete_confirm"),
                &resolve_string("confirm_delete"),
                |ui, _| {
                    crate::render::dialog_shell::glass_body_label(
                        ui,
                        &fill("delete_course_confirm", &[name]),
                        scheme.on_surface_variant,
                    )
                },
                |ui, width, ()| {
                    let dismiss = resolve_string("cancel");
                    let confirm = resolve_string("delete");
                    show_dialog_actions(
                        ui,
                        scheme,
                        &DialogActionSpec {
                            dismiss: Some(&dismiss),
                            third: None,
                            confirm: &confirm,
                            destructive: true,
                            third_destructive: false,
                        },
                        width,
                    )
                    .map(|choice| {
                        if choice == DialogActionChoice::Confirm {
                            CourseEditAction::ConfirmDeleteCourse
                        } else {
                            CourseEditAction::CancelDeleteCourse
                        }
                    })
                },
                CourseEditAction::CancelDeleteCourse,
            ));
        } else {
            let name = editor
                .editing_course
                .as_ref()
                .map(|c| c.course_name.clone())
                .unwrap_or_default();
            let mut answer = None;
            let should_close = course_edit_modal(
                ui,
                scheme,
                egui::Id::unique("course_edit_delete_confirm"),
                &resolve_string("confirm_delete"),
                |ui, content_width| {
                    styled_label(
                        ui,
                        &fill("delete_course_confirm", &[&name]),
                        TypeToken::BodyMedium,
                        scheme.on_surface_variant,
                    );
                    ui.add_space(28.0);
                    let confirm_label = resolve_string("delete");
                    let dismiss_label = resolve_string("cancel");
                    let spec = DialogActionSpec {
                        dismiss: Some(dismiss_label.as_str()),
                        third: None,
                        confirm: &confirm_label,
                        destructive: true,
                        third_destructive: false,
                    };
                    if let Some(choice) = show_dialog_actions(ui, scheme, &spec, content_width) {
                        answer = Some(match choice {
                            DialogActionChoice::Confirm => CourseEditAction::ConfirmDeleteCourse,
                            DialogActionChoice::Dismiss | DialogActionChoice::Third => {
                                CourseEditAction::CancelDeleteCourse
                            }
                        });
                    }
                },
            );
            if should_close && answer.is_none() {
                answer = Some(CourseEditAction::CancelDeleteCourse);
            }
            actions.extend(answer);
        }
    }
    // 改组色确认弹窗。
    if let Some(hex) = editor.pending_group_color_hex.clone() {
        if let Some(theme) = editor_glass_theme(ui, glass) {
            let answer = glass_editor_dialog(
                ui,
                scheme,
                theme,
                egui::Id::unique("course_edit_group_color_confirm"),
                &resolve_string("group_color_confirm_title"),
                |ui, _| {
                    let custom = crate::theme::course_color::has_custom_color_hex(&hex);
                    let color = android_parse_color(&hex)
                        .map(color_from_argb)
                        .unwrap_or(scheme.surface_variant);
                    ui.horizontal(|ui| {
                        color_swatch(ui, 20.0, color);
                        ui.add_space(8.0);
                        styled_label(
                            ui,
                            &if custom {
                                hex.clone()
                            } else {
                                resolve_string("color_group_auto")
                            },
                            TypeToken::BodySmall,
                            scheme.on_surface_variant,
                        );
                    });
                    ui.add_space(8.0);
                    crate::render::dialog_shell::glass_body_label(
                        ui,
                        &resolve_string("group_color_confirm_msg"),
                        scheme.on_surface_variant,
                    );
                },
                |ui, width, ()| {
                    show_dialog_actions(
                        ui,
                        scheme,
                        &DialogActionSpec {
                            dismiss: Some(&resolve_string("cancel")),
                            third: None,
                            confirm: &resolve_string("action_confirm"),
                            destructive: false,
                            third_destructive: false,
                        },
                        width,
                    )
                    .map(|choice| match choice {
                        DialogActionChoice::Confirm => CourseEditAction::ConfirmGroupColor,
                        DialogActionChoice::Dismiss | DialogActionChoice::Third => {
                            CourseEditAction::CancelGroupColor
                        }
                    })
                },
                CourseEditAction::CancelGroupColor,
            );
            actions.extend(answer);
        } else {
            let mut answer = None;
            let should_close = course_edit_modal(
                ui,
                scheme,
                egui::Id::unique("course_edit_group_color_confirm"),
                &resolve_string("group_color_confirm_title"),
                |ui, content_width| {
                    let has_custom = crate::theme::course_color::has_custom_color_hex(&hex);
                    let swatch_color = if has_custom {
                        android_parse_color(&hex)
                            .map(color_from_argb)
                            .unwrap_or(scheme.surface_variant)
                    } else {
                        scheme.surface_variant
                    };
                    ui.horizontal(|ui| {
                        color_swatch(ui, 20.0, swatch_color);
                        ui.add_space(8.0);
                        styled_label(
                            ui,
                            &if has_custom {
                                hex.clone()
                            } else {
                                resolve_string("color_group_auto")
                            },
                            TypeToken::BodySmall,
                            scheme.on_surface_variant,
                        );
                    });
                    ui.add_space(8.0);
                    styled_label(
                        ui,
                        &resolve_string("group_color_confirm_msg"),
                        TypeToken::BodySmall,
                        scheme.on_surface_variant,
                    );
                    ui.add_space(28.0);
                    let confirm_label = resolve_string("action_confirm");
                    let dismiss_label = resolve_string("cancel");
                    let spec = DialogActionSpec {
                        dismiss: Some(dismiss_label.as_str()),
                        third: None,
                        confirm: &confirm_label,
                        destructive: false,
                        third_destructive: false,
                    };
                    if let Some(choice) = show_dialog_actions(ui, scheme, &spec, content_width) {
                        answer = Some(match choice {
                            DialogActionChoice::Confirm => CourseEditAction::ConfirmGroupColor,
                            DialogActionChoice::Dismiss | DialogActionChoice::Third => {
                                CourseEditAction::CancelGroupColor
                            }
                        });
                    }
                },
            );
            if should_close && answer.is_none() {
                answer = Some(CourseEditAction::CancelGroupColor);
            }
            actions.extend(answer);
        }
    }
    // ---- 修复轮 1 接线: 调色盘(ColorPickerDialog)/候选弹层/新建槽位/槽位编辑 ----
    if let Some(picker) = editor.group_picker.as_mut() {
        if let Some(a) =
            show_color_picker(ui, scheme, picker, &resolve_string("course_group_color"))
        {
            match a {
                CourseEditAction::PickerConfirm => actions.push(CourseEditAction::PickerConfirm),
                CourseEditAction::PickerCancel => actions.push(CourseEditAction::PickerCancel),
                _ => {}
            }
        }
    }
    if let Some((_, picker)) = editor.block_picker.as_mut() {
        if let Some(a) = show_color_picker(ui, scheme, picker, &resolve_string("course_color")) {
            match a {
                CourseEditAction::PickerConfirm => {
                    actions.push(CourseEditAction::BlockPickerConfirm)
                }
                CourseEditAction::PickerCancel => actions.push(CourseEditAction::BlockPickerCancel),
                _ => {}
            }
        }
    }
    // 候选弹层(EdgeCandidatePickerDialog :1973-2034): Before 升序 + After 升序,
    // 已有槽位显示默认时间, 新建候选点击进 NewEdgeSlotDialog。三弹窗共用
    // `course_edit_modal` 外壳(带遮罩, 点遮罩/Esc 取消)。
    if let Some(block_id) = editor.edge_pick_target {
        if let Some(theme) = editor_glass_theme(ui, glass) {
            actions.extend(glass_editor_dialog(
                ui,
                scheme,
                theme,
                egui::Id::unique("course_edit_edge_pick").with(block_id),
                &resolve_string("irregular_node_pick"),
                |ui, _| {
                    let mut answer = None;
                    ui.spacing_mut().item_spacing.y = 8.0;
                    for candidate in &candidates {
                        let label = if candidate.exists {
                            fill(
                                "edge_node_range",
                                &[
                                    &candidate.node.to_string(),
                                    &candidate.start,
                                    &candidate.end,
                                ],
                            )
                        } else {
                            fill("irregular_node_new", &[&candidate.node.to_string()])
                        };
                        if edge_candidate_row(ui, scheme, &label, candidate.exists).clicked() {
                            answer = Some(if candidate.exists {
                                CourseEditAction::PickExistingEdge(candidate.node)
                            } else {
                                CourseEditAction::OpenNewSlot(block_id, candidate.node)
                            });
                        }
                    }
                    answer
                },
                |ui, width, answer| {
                    let cancel = resolve_string("cancel");
                    let cancelled = show_dialog_actions(
                        ui,
                        scheme,
                        &DialogActionSpec {
                            dismiss: None,
                            third: None,
                            confirm: &cancel,
                            destructive: false,
                            third_destructive: false,
                        },
                        width,
                    )
                    .is_some();
                    answer.or_else(|| cancelled.then_some(CourseEditAction::CancelEdgePick))
                },
                CourseEditAction::CancelEdgePick,
            ));
        } else {
            let mut answer = None;
            let should_close = course_edit_modal(
                ui,
                scheme,
                egui::Id::unique("course_edit_edge_pick").with(block_id),
                &resolve_string("irregular_node_pick"),
                |ui, content_width| {
                    // 预留高度推导见 `EDGE_PICK_SCROLL_RESERVED_DP` 注释。
                    let scroll_limit = crate::render::scroll_limit::scroll_area_height_limit(
                        360.0,
                        ui.ctx().content_rect().height(),
                        EDGE_PICK_SCROLL_RESERVED_DP,
                    );
                    egui::ScrollArea::vertical()
                        .max_height(scroll_limit)
                        .min_scrolled_height(scroll_limit)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 8.0;
                            for c in &candidates {
                                let label = if c.exists {
                                    fill(
                                        "edge_node_range",
                                        &[&c.node.to_string(), &c.start, &c.end],
                                    )
                                } else {
                                    fill("irregular_node_new", &[&c.node.to_string()])
                                };
                                if edge_candidate_row(ui, scheme, &label, c.exists).clicked() {
                                    answer = Some(if c.exists {
                                        CourseEditAction::PickExistingEdge(c.node)
                                    } else {
                                        CourseEditAction::OpenNewSlot(block_id, c.node)
                                    });
                                }
                            }
                        });
                    course_edit_modal_buttons(ui, content_width, |ui| {
                        if ui
                            .add(secondary_dialog_button(scheme, &resolve_string("cancel")))
                            .clicked()
                        {
                            answer = Some(CourseEditAction::CancelEdgePick);
                        }
                    });
                },
            );
            if should_close && answer.is_none() {
                answer = Some(CourseEditAction::CancelEdgePick);
            }
            actions.extend(answer);
        }
    }
    // 新建槽位对话框(NewEdgeSlotDialog :2038-2083): 起止时间两输入 + 添加。
    // 直接在 `candidate.start`/`candidate.end`(来自 `editor.new_slot_target`
    // 的 `&mut` 引用)上就地编辑, 不再克隆到帧内局部变量——此前克隆后只读不
    // 写回, 用户输入到下一帧就丢失, 这里一并修掉。
    if let Some((_, candidate)) = editor.new_slot_target.as_mut() {
        let node = candidate.node;
        if let Some(theme) = editor_glass_theme(ui, glass) {
            actions.extend(show_glass_slot_dialog(
                ui,
                scheme,
                theme,
                node,
                &mut candidate.start,
                &mut candidate.end,
                true,
            ));
        } else {
            let mut answer = None;
            let should_close = course_edit_modal(
                ui,
                scheme,
                egui::Id::unique("course_edit_new_slot").with(node),
                &fill("irregular_node_new_title", &[&node.to_string()]),
                |ui, content_width| {
                    time_field_with_dialog(
                        ui,
                        scheme,
                        egui::Id::unique("course_edit_new_slot_start").with(node),
                        &mut candidate.start,
                        &resolve_string("edge_insert_start_label"),
                        content_width,
                        false,
                    );
                    ui.add_space(12.0);
                    time_field_with_dialog(
                        ui,
                        scheme,
                        egui::Id::unique("course_edit_new_slot_end").with(node),
                        &mut candidate.end,
                        &resolve_string("edge_insert_end_label"),
                        content_width,
                        false,
                    );
                    let valid = parse_ok(&candidate.start) && parse_ok(&candidate.end);
                    course_edit_modal_buttons(ui, content_width, |ui| {
                        if ui
                            .add_enabled(
                                valid,
                                primary_dialog_button(scheme, &resolve_string("edge_insert_ok")),
                            )
                            .clicked()
                        {
                            answer = Some(CourseEditAction::ConfirmNewSlot(
                                candidate.start.clone(),
                                candidate.end.clone(),
                            ));
                        }
                        if ui
                            .add(secondary_dialog_button(scheme, &resolve_string("cancel")))
                            .clicked()
                        {
                            answer = Some(CourseEditAction::CancelNewSlot);
                        }
                    });
                },
            );
            if should_close && answer.is_none() {
                answer = Some(CourseEditAction::CancelNewSlot);
            }
            actions.extend(answer);
        }
    }
    // 槽位默认时间编辑对话框(SlotEditDialog :2087-2134)。
    if let Some((node, start, end)) = editor.slot_edit_target.as_mut() {
        let node_val = *node;
        if let Some(theme) = editor_glass_theme(ui, glass) {
            actions.extend(show_glass_slot_dialog(
                ui, scheme, theme, node_val, start, end, false,
            ));
        } else {
            let mut answer = None;
            let should_close = course_edit_modal(
                ui,
                scheme,
                egui::Id::unique("course_edit_slot_edit").with(node_val),
                &resolve_string("irregular_slot_edit_title").replace("%1$d", &node_val.to_string()),
                |ui, content_width| {
                    time_field_with_dialog(
                        ui,
                        scheme,
                        egui::Id::unique("course_edit_slot_edit_start").with(node_val),
                        start,
                        &resolve_string("edge_insert_start_label"),
                        content_width,
                        false,
                    );
                    ui.add_space(12.0);
                    time_field_with_dialog(
                        ui,
                        scheme,
                        egui::Id::unique("course_edit_slot_edit_end").with(node_val),
                        end,
                        &resolve_string("edge_insert_end_label"),
                        content_width,
                        false,
                    );
                    let valid = parse_ok(start) && parse_ok(end);
                    course_edit_modal_buttons(ui, content_width, |ui| {
                        if ui
                            .add_enabled(
                                valid,
                                primary_dialog_button(scheme, &resolve_string("edge_insert_ok")),
                            )
                            .clicked()
                        {
                            answer = Some(CourseEditAction::ConfirmSlotEdit(
                                node_val,
                                start.clone(),
                                end.clone(),
                            ));
                        }
                        if ui
                            .add(secondary_dialog_button(scheme, &resolve_string("cancel")))
                            .clicked()
                        {
                            answer = Some(CourseEditAction::CancelSlotEdit);
                        }
                    });
                },
            );
            if should_close && answer.is_none() {
                answer = Some(CourseEditAction::CancelSlotEdit);
            }
            actions.extend(answer);
        }
    }
    actions
}

fn editor_glass_theme(ui: &Ui, glass: bool) -> Option<crate::render::dialog_shell::DialogTheme> {
    crate::render::dialog_shell::current_dialog_theme(ui.ctx())
        .or_else(|| {
            glass.then_some(crate::render::dialog_shell::DialogTheme {
                style: crate::shell::nav::UiStyle::LiquidGlass,
                dark: ui.visuals().dark_mode,
                tier: None,
            })
        })
        .filter(|theme| theme.style == crate::shell::nav::UiStyle::LiquidGlass)
}

fn show_glass_slot_dialog(
    ui: &mut Ui,
    scheme: &WakeUpColorScheme,
    theme: crate::render::dialog_shell::DialogTheme,
    node: i32,
    start: &mut String,
    end: &mut String,
    new_slot: bool,
) -> Option<CourseEditAction> {
    let id = egui::Id::unique(if new_slot {
        "course_edit_new_slot"
    } else {
        "course_edit_slot_edit"
    })
    .with(node);
    let title = fill(
        if new_slot {
            "irregular_node_new_title"
        } else {
            "irregular_slot_edit_title"
        },
        &[&node.to_string()],
    );
    let cancel = if new_slot {
        CourseEditAction::CancelNewSlot
    } else {
        CourseEditAction::CancelSlotEdit
    };
    glass_editor_dialog(
        ui,
        scheme,
        theme,
        id,
        &title,
        |ui, width| {
            time_field_with_dialog(
                ui,
                scheme,
                id.with("start"),
                start,
                &resolve_string("edge_insert_start_label"),
                width,
                false,
            );
            ui.add_space(12.0);
            time_field_with_dialog(
                ui,
                scheme,
                id.with("end"),
                end,
                &resolve_string("edge_insert_end_label"),
                width,
                false,
            );
            (parse_ok(start) && parse_ok(end), start.clone(), end.clone())
        },
        |ui, width, (valid, start, end)| {
            let dismiss = resolve_string("cancel");
            let confirm = resolve_string("edge_insert_ok");
            crate::render::dialog_actions::show_glass_dialog_actions(
                ui,
                scheme,
                &DialogActionSpec {
                    dismiss: Some(&dismiss),
                    third: None,
                    confirm: &confirm,
                    destructive: false,
                    third_destructive: false,
                },
                width,
                valid,
            )
            .map(|choice| match choice {
                DialogActionChoice::Confirm if new_slot => {
                    CourseEditAction::ConfirmNewSlot(start, end)
                }
                DialogActionChoice::Confirm => CourseEditAction::ConfirmSlotEdit(node, start, end),
                _ if new_slot => CourseEditAction::CancelNewSlot,
                _ => CourseEditAction::CancelSlotEdit,
            })
        },
        cancel,
    )
}

fn glass_editor_dialog<B>(
    ui: &mut Ui,
    scheme: &WakeUpColorScheme,
    theme: crate::render::dialog_shell::DialogTheme,
    id: egui::Id,
    title: &str,
    body: impl FnOnce(&mut Ui, f32) -> B,
    buttons: impl FnOnce(&mut Ui, f32, B) -> Option<CourseEditAction>,
    cancel: CourseEditAction,
) -> Option<CourseEditAction> {
    let (response, action) = crate::render::dialog_shell::themed_dialog(
        ui.ctx(),
        scheme,
        theme,
        id,
        title,
        body,
        buttons,
    );
    action.or_else(|| crate::render::dialog_shell::dismiss_requested(&response).then_some(cancel))
}

fn parse_ok(v: &str) -> bool {
    crate::screens::edit::validation::parse_hm(v).is_some()
}

/// 弹窗外壳宽度: 280..560, 且不超过视口宽减 48(两侧各留 24, 与
/// `DIALOG_PADDING_DP` 同值)。
const COURSE_EDIT_MODAL_MIN_WIDTH_DP: f32 = 280.0;
const COURSE_EDIT_MODAL_MAX_WIDTH_DP: f32 = 560.0;
const COURSE_EDIT_MODAL_SIDE_MARGIN_DP: f32 = 48.0;
const COURSE_EDIT_MODAL_PADDING_DP: f32 = 24.0;
/// 标题(`headlineSmall`)与正文间距。
const COURSE_EDIT_MODAL_TITLE_GAP_DP: f32 = 16.0;
/// 正文与按钮行间距。
const COURSE_EDIT_MODAL_BUTTON_GAP_DP: f32 = 24.0;
/// 按钮行内按钮间距。
const COURSE_EDIT_MODAL_BUTTON_SPACING_DP: f32 = 8.0;
/// 候选弹层滚动区预留高度: 外壳上下内边距各 24(`COURSE_EDIT_MODAL_PADDING_DP`
/// 的两倍, 共 48) + 标题 `headlineSmall` 行高 32(`theme/type_scale.rs`
/// `HeadlineSmall` 规格) + 标题-正文间距 16 + 正文-按钮行间距 24 + 取消按钮
/// 高 40(`primary_dialog_button`/`secondary_dialog_button` 的
/// `min_size(vec2(0.0, 40.0))`), 合计 48+32+16+24+40=160。
const EDGE_PICK_SCROLL_RESERVED_DP: f32 = 160.0;

/// 候选弹层/新建槽位/槽位编辑三弹窗共用的外壳: `egui::Modal`(带遮罩),
/// 圆角 28(`ShapeToken::ExtraLarge`), 底色 `surface_container_high`,
/// 内边距 24, 标题 `headlineSmall`。`body` 画正文(含按钮行), 收到的
/// `content_width` 与外壳内边距后的可用宽一致, 供 `ui.set_width` 与
/// `course_edit_modal_buttons` 复用。
///
/// 返回 true 表示本帧点了遮罩或按了 Esc(取消): 对位安卓 `onDismissRequest`,
/// 值不写回。调用点据此关闭/清空自己持有的弹窗状态。
fn course_edit_modal(
    ui: &mut Ui,
    scheme: &WakeUpColorScheme,
    id: egui::Id,
    title: &str,
    body: impl FnOnce(&mut Ui, f32),
) -> bool {
    let viewport_width = ui.ctx().viewport_rect().width();
    let dialog_width = (viewport_width - COURSE_EDIT_MODAL_SIDE_MARGIN_DP).clamp(
        COURSE_EDIT_MODAL_MIN_WIDTH_DP,
        COURSE_EDIT_MODAL_MAX_WIDTH_DP,
    );
    let content_width = dialog_width - 2.0 * COURSE_EDIT_MODAL_PADDING_DP;
    let frame = egui::Frame::new()
        .fill(scheme.surface_container_high)
        .corner_radius(corner_radius(ShapeToken::ExtraLarge))
        .inner_margin(egui::Margin::same(COURSE_EDIT_MODAL_PADDING_DP as i8));
    let modal = egui::Modal::new(id).frame(frame).show(ui.ctx(), |ui| {
        ui.set_width(content_width);
        styled_label(ui, title, TypeToken::HeadlineSmall, scheme.on_surface);
        ui.add_space(COURSE_EDIT_MODAL_TITLE_GAP_DP);
        body(ui, content_width);
    });
    modal.should_close()
}

/// 按钮行: 右对齐, 间距 8, 与正文间距 24; `add_buttons` 按"从右到左"的视觉
/// 顺序画(先画的在最右边), 对位安卓 AlertDialog confirmButton 在右、
/// dismissButton 在左的顺序。
fn course_edit_modal_buttons(ui: &mut Ui, content_width: f32, add_buttons: impl FnOnce(&mut Ui)) {
    ui.add_space(COURSE_EDIT_MODAL_BUTTON_GAP_DP);
    ui.allocate_ui_with_layout(
        egui::vec2(content_width, 0.0),
        egui::Layout::right_to_left(egui::Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = COURSE_EDIT_MODAL_BUTTON_SPACING_DP;
            ui.spacing_mut().button_padding.x = COURSE_EDIT_DIALOG_BUTTON_H_PADDING_DP;
            add_buttons(ui);
        },
    );
}

/// 确认键: `primary` 底、`on_primary` 字(:1342-1372 一类弹窗的 confirmButton
/// 配色)。
const COURSE_EDIT_DIALOG_BUTTON_H_PADDING_DP: f32 = 24.0;

fn primary_dialog_button(scheme: &WakeUpColorScheme, label: &str) -> egui::Button<'static> {
    let mut format = text_format(TypeToken::LabelLarge);
    format.color = scheme.on_primary;
    let job = egui::text::LayoutJob::single_section(label.to_string(), format);
    egui::Button::new(egui::WidgetText::from(job))
        .fill(scheme.primary)
        .corner_radius(corner_radius(ShapeToken::Large))
        .min_size(egui::vec2(0.0, 40.0))
}

/// 取消/次键: `secondary_container` 底、`on_secondary_container` 字。
fn secondary_dialog_button(scheme: &WakeUpColorScheme, label: &str) -> egui::Button<'static> {
    let mut format = text_format(TypeToken::LabelLarge);
    format.color = scheme.on_secondary_container;
    let job = egui::text::LayoutJob::single_section(label.to_string(), format);
    egui::Button::new(egui::WidgetText::from(job))
        .fill(scheme.secondary_container)
        .corner_radius(corner_radius(ShapeToken::Large))
        .min_size(egui::vec2(0.0, 40.0))
}

/// 候选行(`EdgeCandidatePickerDialog` 列表项 :1990-2015): 整行可点, 最小高
/// 48, 整宽, 圆角 `ShapeToken::Medium`(12, 经典/玻璃同值), 横向内边距 16,
/// 文字 `bodyMedium`; 已有槽位 `secondary_container`/`on_secondary_container`,
/// 新建候选 `surface_container_highest`/`on_surface`。
fn edge_candidate_row(
    ui: &mut Ui,
    scheme: &WakeUpColorScheme,
    label: &str,
    exists: bool,
) -> egui::Response {
    let (bg, fg) = if exists {
        (scheme.secondary_container, scheme.on_secondary_container)
    } else {
        (scheme.surface_container_highest, scheme.on_surface)
    };
    let desired = egui::vec2(ui.available_width(), 48.0);
    let (rect, response) = ui.allocate_exact_size(desired, egui::Sense::click());
    if ui.is_rect_visible(rect) {
        ui.painter()
            .rect_filled(rect, corner_radius(ShapeToken::Medium), bg);
        let mut format = text_format(TypeToken::BodyMedium);
        format.color = fg;
        let job = egui::text::LayoutJob::single_section(label.to_string(), format);
        let galley = ui.fonts_mut(|f| f.layout_job(job));
        let text_pos = egui::pos2(rect.min.x + 16.0, rect.center().y - galley.size().y / 2.0);
        ui.painter().galley(text_pos, galley, fg);
    }
    response
}

/// 颜色选择弹窗(基线 ColorPickerDialog.kt:54-215): 外壳换成
/// `course_edit_modal`(带遮罩, 点遮罩/Esc 等同安卓 `onDismissRequest`对应
/// `PickerCancel`, 同一帧已有按钮动作时以按钮为准)。正文列间距 12(:95),
/// 宽度全等于 content_width。
pub fn show_color_picker(
    ui: &mut Ui,
    scheme: &WakeUpColorScheme,
    picker: &mut crate::screens::edit::color_picker::ColorPickerState,
    title: &str,
) -> Option<CourseEditAction> {
    let picker_id = ui.make_persistent_id(("color-picker", title));
    show_color_picker_with_id(ui, scheme, picker, title, picker_id)
}

/// 取色弹窗的带 id 入口。液态玻璃主题下外壳换成 `themed_dialog`(玻璃外壳), 正文
/// 走 `color_picker_controls(.., glass = true)`; 其余主题保持 `course_edit_modal`
/// 经典外壳, 画面与行为不变。
pub fn show_color_picker_with_id(
    ui: &mut Ui,
    scheme: &WakeUpColorScheme,
    picker: &mut crate::screens::edit::color_picker::ColorPickerState,
    title: &str,
    picker_id: egui::Id,
) -> Option<CourseEditAction> {
    let theme = crate::render::dialog_shell::current_dialog_theme(ui.ctx())
        .filter(|theme| theme.style == crate::shell::nav::UiStyle::LiquidGlass);
    if let Some(theme) = theme {
        let ctx = ui.ctx().clone();
        let (response, action) = crate::render::dialog_shell::themed_dialog(
            &ctx,
            scheme,
            theme,
            picker_id,
            title,
            |ui, _| {
                ui.push_id(picker_id, |ui| {
                    color_picker_controls(ui, scheme, picker, picker_id, true)
                });
            },
            |ui, width, ()| color_picker_buttons(ui, scheme, width),
        );
        return action.or_else(|| {
            crate::render::dialog_shell::dismiss_requested(&response)
                .then_some(CourseEditAction::PickerCancel)
        });
    }
    let mut action = None;
    let should_close = course_edit_modal(ui, scheme, picker_id, title, |ui, _| {
        action = show_color_picker_content(ui, scheme, picker, picker_id);
    });
    if should_close && action.is_none() {
        action = Some(CourseEditAction::PickerCancel);
    }
    action
}

/// 课程编辑和设置弹窗共用取色内容，宽度由宿主提供。
/// 面板及按钮的交互状态均归属传入的 picker_id。
pub fn show_color_picker_content(
    ui: &mut Ui,
    scheme: &WakeUpColorScheme,
    picker: &mut crate::screens::edit::color_picker::ColorPickerState,
    picker_id: egui::Id,
) -> Option<CourseEditAction> {
    ui.push_id(picker_id, |ui| {
        let content_width = ui.available_width();
        color_picker_controls(ui, scheme, picker, picker_id, false);
        color_picker_buttons(ui, scheme, content_width)
    })
    .inner
}

/// 取色面板正文: SV 面板、色相条、预览行。`glass` 为 true 时 SV 面板改用圆角网格
/// (`paint_sv_panel_rounded`), 色相条改用玻璃滑杆 `hue_slider`; 为 false 时与经典
/// 绘制完全一致。
fn color_picker_controls(
    ui: &mut Ui,
    scheme: &WakeUpColorScheme,
    picker: &mut crate::screens::edit::color_picker::ColorPickerState,
    picker_id: egui::Id,
    glass: bool,
) {
    let content_width = ui.available_width();
    ui.spacing_mut().item_spacing = egui::vec2(12.0, 12.0);
    // SV 面板: 横=饱和度, 纵=明度(背景=当前色相), height(200.dp)(:108)。
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(content_width, COLOR_PICKER_SV_HEIGHT_DP),
        egui::Sense::hover(),
    );
    let resp = ui.interact(
        rect,
        picker_id.with("color-picker-sv"),
        egui::Sense::click_and_drag(),
    );
    let painter = ui.painter_at(rect);
    if glass {
        paint_sv_panel_rounded(&painter, rect, picker.hue, corner_radius(ShapeToken::Large));
    } else {
        paint_sv_panel_gradient(&painter, rect, picker.hue);
        paint_rounded_corner_masks(
            &painter,
            rect,
            corner_radius(ShapeToken::Large),
            scheme.surface_container_high,
        );
    }
    // 指示器(:195-202): 白圆 r10 + 黑 hairline 描边 r10 / 2。
    let indicator = egui::pos2(
        rect.left() + picker.saturation * rect.width(),
        rect.top() + (1.0 - picker.value) * rect.height(),
    );
    painter.circle_filled(indicator, 10.0, egui::Color32::WHITE);
    painter.circle_stroke(
        indicator,
        10.0,
        egui::Stroke::new(
            2.0,
            egui::Color32::from_black_alpha(
                (crate::theme::mode::alpha::HAIRLINE * 255.0).round() as u8
            ),
        ),
    );
    // 面板除拖动外, 单击也取色(安卓 detectTapGestures :160-166)。
    if resp.dragged() || resp.clicked() {
        if let Some(p) = resp.interact_pointer_pos() {
            picker.set_sv(
                ((p.x - rect.left()) / rect.width()).clamp(0.0, 1.0),
                (1.0 - (p.y - rect.top()) / rect.height()).clamp(0.0, 1.0),
            );
        }
    }
    if glass {
        let outcome = crate::render::hue_slider::hue_slider(
            ui,
            crate::screens::mine::settings::layout::SettingsStyle::resolve(true, true),
            scheme,
            "color-picker-hue",
            picker.hue,
            Some(picker.hue_baseline),
        );
        if outcome.changed {
            picker.hue = outcome.hue;
        }
    } else {
        // 色相滑条 height(48.dp)(:120)。
        let (r, _) = ui.allocate_exact_size(
            egui::vec2(content_width, COLOR_PICKER_HUE_HEIGHT_DP),
            egui::Sense::hover(),
        );
        let slider = ui.interact(
            r,
            picker_id.with("color-picker-hue"),
            egui::Sense::click_and_drag(),
        );
        let painter = ui.painter_at(r);
        paint_hue_strip_gradient(&painter, r);
        // 指示器(:262-270): 白圆 r10 + 当前色相圆 r8, cy = height/2。
        let thumb = egui::pos2(r.left() + picker.hue / 360.0 * r.width(), r.center().y);
        painter.circle_filled(thumb, 10.0, egui::Color32::WHITE);
        painter.circle_filled(
            thumb,
            8.0,
            crate::theme::custom::CustomSchemeDeriver::hsv_to_color(picker.hue, 1.0, 1.0),
        );
        // 幽灵(:272-293): 基线刻度处满高双描条 — 黑 0.85 描边(宽 2+2*1) + 白 0.95 芯(宽 2)。
        if picker.ghost_visible() {
            let gx = r.left() + picker.hue_baseline.clamp(0.0, 360.0) / 360.0 * r.width();
            painter.rect_filled(
                egui::Rect::from_min_max(
                    egui::pos2(gx - 2.0, r.top()),
                    egui::pos2(gx + 2.0, r.bottom()),
                ),
                0.0,
                egui::Color32::from_black_alpha(217),
            );
            painter.rect_filled(
                egui::Rect::from_min_max(
                    egui::pos2(gx - 1.0, r.top()),
                    egui::pos2(gx + 1.0, r.bottom()),
                ),
                0.0,
                egui::Color32::from_white_alpha(242),
            );
        }
        if slider.dragged() || slider.clicked() {
            if let Some(p) = slider.interact_pointer_pos() {
                picker.set_hue(360.0 * ((p.x - r.left()) / r.width()).clamp(0.0, 1.0));
            }
        }
    }
    // 预览 + hex + 幽灵基线标记。
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = COLOR_PICKER_PREVIEW_GAP_DP;
        // 预览 Box size(40.dp) clip(CircleShape)(:131-132)。
        let (preview, _) = ui.allocate_exact_size(egui::vec2(40.0, 40.0), egui::Sense::hover());
        ui.painter()
            .circle_filled(preview.center(), 20.0, picker.current_color());
        // hex 文本 labelLarge + onSurfaceVariant(:136-140)。
        let mut hex_format = text_format(TypeToken::LabelLarge);
        hex_format.color = scheme.on_surface_variant;
        ui.label(egui::text::LayoutJob::single_section(
            picker.current_hex(),
            hex_format,
        ));
    });
}

/// 取消/确定两键(经典与玻璃共用): 取消在左、确定在右, 宽度由宿主给出。
fn color_picker_buttons(
    ui: &mut Ui,
    scheme: &WakeUpColorScheme,
    content_width: f32,
) -> Option<CourseEditAction> {
    let cancel_label = resolve_string("cancel");
    let confirm_label = resolve_string("ok");
    let spec = DialogActionSpec {
        dismiss: Some(cancel_label.as_str()),
        third: None,
        confirm: &confirm_label,
        destructive: false,
        third_destructive: false,
    };
    show_dialog_actions(ui, scheme, &spec, content_width).map(|choice| match choice {
        DialogActionChoice::Confirm => CourseEditAction::PickerConfirm,
        DialogActionChoice::Dismiss | DialogActionChoice::Third => CourseEditAction::PickerCancel,
    })
}

/// SV 面板高度(:108 `.height(200.dp)`)。
const COLOR_PICKER_SV_HEIGHT_DP: f32 = 200.0;
/// 色相滑条高度(:120 `.height(48.dp)`)。
const COLOR_PICKER_HUE_HEIGHT_DP: f32 = 48.0;
/// 预览圆与 hex 文字间距(:97 `spacedBy(12.dp)`)。
const COLOR_PICKER_PREVIEW_GAP_DP: f32 = 12.0;
/// SV 面板渐变网格细分数(每边顶点数-1); 细分越多渐变越连续。
const COLOR_PICKER_SV_GRID_N: usize = 16;
/// 色相条渐变色标数(0/60/120/180/240/300/360 度, 饱和度明度恒 1)。
const COLOR_PICKER_HUE_STOPS: usize = 7;
/// 圆角遮罩补片的弧线细分段数。
const COLOR_PICKER_CORNER_SEGMENTS: usize = 8;

/// SV 面板连续渐变(取代旧的 16x16 纯色块, 不再有可见格线): 17x17 顶点网格,
/// 每个顶点色 = hsv_to_color(hue, s, v), s=横向 0..1, v=纵向 1..0, 相邻顶点
/// 连成两个三角形。
fn paint_sv_panel_gradient(painter: &egui::Painter, rect: egui::Rect, hue: f32) {
    let n = COLOR_PICKER_SV_GRID_N;
    let mut mesh = egui::Mesh::default();
    mesh.reserve_vertices((n + 1) * (n + 1));
    mesh.reserve_triangles(2 * n * n);
    for j in 0..=n {
        let v = 1.0 - j as f32 / n as f32;
        for i in 0..=n {
            let s = i as f32 / n as f32;
            let pos = egui::pos2(
                rect.left() + rect.width() * i as f32 / n as f32,
                rect.top() + rect.height() * j as f32 / n as f32,
            );
            let color = crate::theme::custom::CustomSchemeDeriver::hsv_to_color(hue, s, v);
            mesh.colored_vertex(pos, color);
        }
    }
    let idx = |i: usize, j: usize| -> u32 { (j * (n + 1) + i) as u32 };
    for j in 0..n {
        for i in 0..n {
            let a = idx(i, j);
            let b = idx(i + 1, j);
            let c = idx(i, j + 1);
            let d = idx(i + 1, j + 1);
            mesh.add_triangle(a, b, c);
            mesh.add_triangle(b, d, c);
        }
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// 圆角 SV 面板: 网格按圆角收边, 不需要实色补角(玻璃外壳没有可用来补角的实色底)。
fn paint_sv_panel_rounded(painter: &egui::Painter, rect: egui::Rect, hue: f32, radius: f32) {
    let r = radius.min(rect.width() / 2.0).min(rect.height() / 2.0);
    let arc = COLOR_PICKER_CORNER_SEGMENTS;
    let n = COLOR_PICKER_SV_GRID_N;
    // 每行 = (距顶部的高度, 左右各收进多少)。
    let mut rows: Vec<(f32, f32)> = Vec::with_capacity(2 * arc + n + 1);
    let arc_row = |k: usize| {
        let angle = std::f32::consts::FRAC_PI_2 * k as f32 / arc as f32;
        (r * (1.0 - angle.cos()), r * (1.0 - angle.sin()))
    };
    for k in 0..=arc {
        rows.push(arc_row(k));
    }
    for m in 1..=n {
        rows.push((r + (rect.height() - 2.0 * r) * m as f32 / n as f32, 0.0));
    }
    for k in (0..arc).rev() {
        let (y, inset) = arc_row(k);
        rows.push((rect.height() - y, inset));
    }
    let mut mesh = egui::Mesh::default();
    for &(y, inset) in &rows {
        let value = 1.0 - y / rect.height();
        for i in 0..=n {
            let x = inset + (rect.width() - 2.0 * inset) * i as f32 / n as f32;
            mesh.colored_vertex(
                rect.left_top() + egui::vec2(x, y),
                crate::theme::custom::CustomSchemeDeriver::hsv_to_color(
                    hue,
                    x / rect.width(),
                    value,
                ),
            );
        }
    }
    let stride = n + 1;
    for j in 0..rows.len() - 1 {
        for i in 0..n {
            let a = (j * stride + i) as u32;
            let b = a + 1;
            let c = a + stride as u32;
            let d = c + 1;
            mesh.add_triangle(a, b, c);
            mesh.add_triangle(b, d, c);
        }
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// 色相条连续渐变(取代旧的 64 段纯色矩形): 7 个色标横向插值, 不加圆角(安卓
/// HueSlider 本就不裁角)。
pub(crate) fn paint_hue_strip_gradient(painter: &egui::Painter, rect: egui::Rect) {
    let stops = COLOR_PICKER_HUE_STOPS;
    let mut mesh = egui::Mesh::default();
    mesh.reserve_vertices(2 * stops);
    mesh.reserve_triangles(2 * (stops - 1));
    for k in 0..stops {
        let hue = 360.0 * k as f32 / (stops - 1) as f32;
        let x = rect.left() + rect.width() * k as f32 / (stops - 1) as f32;
        let color = crate::theme::custom::CustomSchemeDeriver::hsv_to_color(hue, 1.0, 1.0);
        mesh.colored_vertex(egui::pos2(x, rect.top()), color);
        mesh.colored_vertex(egui::pos2(x, rect.bottom()), color);
    }
    for k in 0..stops - 1 {
        let top_a = (2 * k) as u32;
        let bot_a = (2 * k + 1) as u32;
        let top_b = (2 * k + 2) as u32;
        let bot_b = (2 * k + 3) as u32;
        mesh.add_triangle(top_a, top_b, bot_a);
        mesh.add_triangle(top_b, bot_b, bot_a);
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// SV 面板四角圆角遮罩(安卓 `.clip(shapes.large)` :111, egui 矩形渐变不能按
/// 圆角裁剪, 改在四角画补片盖掉直角, 效果等价于圆角裁剪): 每个角一个小扇形
/// Mesh, 从矩形角点(`apex`)出发, 沿圆弧(半径=`radius`, 圆心在角内侧距两边
/// 各 `radius`)扫过两条切线间的范围, 补片色=`fill`(弹窗底色, 与面板外的
/// 背景一致)。
fn paint_rounded_corner_masks(
    painter: &egui::Painter,
    rect: egui::Rect,
    radius: f32,
    fill: egui::Color32,
) {
    let r = radius.min(rect.width() / 2.0).min(rect.height() / 2.0);
    if r <= 0.0 {
        return;
    }
    let corners = [
        // (角点, 圆心, 起始角度, 结束角度) 角度单位度, 屏幕坐标系(y 向下)。
        (
            rect.left_top(),
            rect.left_top() + egui::vec2(r, r),
            -90.0,
            -180.0,
        ),
        (
            rect.right_top(),
            rect.right_top() + egui::vec2(-r, r),
            -90.0,
            0.0,
        ),
        (
            rect.right_bottom(),
            rect.right_bottom() + egui::vec2(-r, -r),
            0.0,
            90.0,
        ),
        (
            rect.left_bottom(),
            rect.left_bottom() + egui::vec2(r, -r),
            90.0,
            180.0,
        ),
    ];
    for (apex, center, angle_start, angle_end) in corners {
        painter.add(egui::Shape::mesh(corner_mask_mesh(
            apex,
            center,
            r,
            angle_start,
            angle_end,
            COLOR_PICKER_CORNER_SEGMENTS,
            fill,
        )));
    }
}

/// 单个圆角补片 Mesh: 顶点 0=角点(扇心), 其余沿圆弧从 `angle_start` 到
/// `angle_end`(度)均匀取 `segments+1` 个点, 组成 `segments` 个以角点为扇心
/// 的三角形。
fn corner_mask_mesh(
    apex: egui::Pos2,
    center: egui::Pos2,
    radius: f32,
    angle_start: f32,
    angle_end: f32,
    segments: usize,
    fill: egui::Color32,
) -> egui::Mesh {
    let mut mesh = egui::Mesh::default();
    mesh.reserve_vertices(segments + 2);
    mesh.reserve_triangles(segments);
    mesh.colored_vertex(apex, fill);
    for k in 0..=segments {
        let t = k as f32 / segments as f32;
        let angle = (angle_start + (angle_end - angle_start) * t).to_radians();
        let p = center + radius * egui::vec2(angle.cos(), angle.sin());
        mesh.colored_vertex(p, fill);
    }
    for k in 0..segments {
        mesh.add_triangle(0, (k + 1) as u32, (k + 2) as u32);
    }
    mesh
}

/// 拖拽会话里正占用的那只拇指(响应 id 为键存进 ctx 临时数据); 整段拖拽只动
/// 这一只, 不会半途因为指针更靠近另一只而换手。
#[derive(Clone, Copy, PartialEq, Eq)]
enum ActiveThumb {
    Start,
    End,
}

/// 档位 v 的拇指中心 x(Material3 RangeSlider :283 的落点公式对位): min/max
/// 两端分别落在轨道左边+2、右边-2; 其余档位在轨道两端各收口 8(拇指半宽),
/// 不贴边, 按收口后的宽度线性插值再四舍五入。纯函数, 画拇指和算点击档位
/// 共用同一套坐标, 保证画和点一致。track_width 传入的是整宽减去拇指宽 4
/// 之后的值, 右边指 left + track_width + 4。
fn range_thumb_x(left: f32, track_width: f32, min: i32, max: i32, v: i32) -> f32 {
    let span = (max - min).max(1) as f32;
    let f = (v - min) as f32 / span;
    let offset = if max - min - 1 > 0 && f != 0.0 && f != 1.0 {
        ((track_width - 16.0) * f).round() + 8.0
    } else {
        (track_width * f).round()
    };
    left + 2.0 + offset
}

/// 指针 x 落档: 取离 `range_thumb_x` 最近的那个整数档位。
fn nearest_value(left: f32, track_width: f32, min: i32, max: i32, x: f32) -> i32 {
    (min..=max)
        .min_by(|&a, &b| {
            let da = (range_thumb_x(left, track_width, min, max, a) - x).abs();
            let db = (range_thumb_x(left, track_width, min, max, b) - x).abs();
            da.partial_cmp(&db).unwrap()
        })
        .unwrap_or(min)
}

/// 液态玻璃主题拇指静止尺寸(27.75x18 胶囊)与半宽 inset(GlassSliderThumb 对位)。
const GLASS_THUMB_W: f32 = 27.75;
const GLASS_THUMB_H: f32 = 18.0;
const GLASS_THUMB_INSET: f32 = GLASS_THUMB_W / 2.0;

/// 液态玻璃滑杆档位→拇指中心 x(GlassSliderThumb 对位): 两端各收口 inset(半
/// 拇指宽), 按收口后的宽度线性插值; 与经典 `range_thumb_x` 不同, 不额外
/// 四舍五入贴整数像素(玻璃拇指连续移动)。纯函数, 画拇指和算点击档位共用。
fn glass_thumb_x(left: f32, width: f32, inset: f32, min: i32, max: i32, v: i32) -> f32 {
    let span = (max - min).max(1) as f32;
    let ratio = (v - min) as f32 / span;
    left + inset + (width - 2.0 * inset) * ratio
}

/// 指针 x 落档(玻璃主题版, 几何换成 `glass_thumb_x`)。
fn glass_nearest_value(left: f32, width: f32, inset: f32, min: i32, max: i32, x: f32) -> i32 {
    (min..=max)
        .min_by(|&a, &b| {
            let da = (glass_thumb_x(left, width, inset, min, max, a) - x).abs();
            let db = (glass_thumb_x(left, width, inset, min, max, b) - x).abs();
            da.partial_cmp(&db).unwrap()
        })
        .unwrap_or(min)
}

/// 选中段贴近端点时往外平滑延伸的量(AppSliderTrack 对位 smoothstep 收尾):
/// t = clamp(1 - distance/8, 0, 1), 延伸量 = inset * t²(3-2t); distance=0
/// 时等于 inset, distance>=8 时为 0。纯函数。
fn glass_track_extend(distance: f32, inset: f32) -> f32 {
    let t = (1.0 - distance / 8.0).clamp(0.0, 1.0);
    inset * t * t * (3.0 - 2.0 * t)
}

/// 刻度点比例表(GlassSliderTrack 对位): requested = 档位总数(至少 2);
/// capacity 按宽度每 12pt 收纳一档估算(至少留 0/1 两端); count 取两者
/// 较小者; 第 i 个比例按 requested-1 等分格四舍五入到最近整格, 保证两端
/// 必落在 0 和 1。纯函数, 画刻度点用。
fn glass_tick_ratios(total_steps: i32, width: f32, inset: f32) -> Vec<f32> {
    let requested = total_steps.max(2);
    let capacity = (((width - 2.0 * inset) / 12.0).floor() as i32).max(1) + 1;
    let count = requested.min(capacity).max(1);
    if count <= 1 {
        return vec![0.0];
    }
    (0..count)
        .map(|i| {
            let idx = ((i * (requested - 1)) as f32 / (count - 1) as f32).round();
            idx / (requested - 1) as f32
        })
        .collect()
}

/// 整数双头滑杆(安卓 Material3 IntRangeSlider 样式/液态玻璃 GlassSlider 样式
/// 二选一, 由 `glass` 切换): 摘要(labelLarge 半粗) + 滑杆; `baseline` 命中
/// 且 `range_ghost_visible` 为真时叠画原值幽灵。`max < min + 1` 时只画摘要;
/// `glass` 为假时外观/行为与引入玻璃前完全一致。
fn int_range_slider(
    ui: &mut Ui,
    scheme: &WakeUpColorScheme,
    summary: &str,
    value: (i32, i32),
    bounds: (i32, i32),
    baseline: Option<(i32, i32)>,
    glass: bool,
    mut on_change: impl FnMut(i32, i32),
) {
    let (start, end) = value;
    let (min, max) = bounds;
    // 摘要: labelLarge 半粗, on_surface, 靠左(调用方都只给摘要, 没有另外
    // 的 label 文案, 安卓口径下这种情况摘要靠左)。两种主题相同。
    let mut format = text_format(TypeToken::LabelLarge);
    format.color = scheme.on_surface;
    format.font_id.family = crate::theme::fonts::bold_family();
    ui.add(egui::Label::new(egui::text::LayoutJob::single_section(
        summary.to_string(),
        format,
    )));
    if max < min + 1 {
        return;
    }
    ui.add_space(4.0);
    let height = if glass { 48.0 } else { 44.0 };
    let (resp, painter) = ui.allocate_painter(
        egui::vec2(ui.available_width(), height),
        egui::Sense::click_and_drag(),
    );
    let rect = resp.rect;
    let left = rect.left();
    let full_width = rect.width();
    let track_width = full_width - 4.0; // 经典主题几何; 玻璃主题直接用 full_width。
    let center_y = rect.center().y;
    let is_enabled = ui.is_enabled();
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, is_enabled, summary));

    // 拇指几何: 经典沿用 `range_thumb_x`(两端贴边整数收尾); 玻璃换成
    // `glass_thumb_x`(两端各收口 inset, 连续线性插值)。点击/拖拽落档与
    // 绘制共用同一套坐标(`thumb_x`/`nearest`), 保证画和点一致。
    let thumb_x = |v: i32| {
        if glass {
            glass_thumb_x(left, full_width, GLASS_THUMB_INSET, min, max, v)
        } else {
            range_thumb_x(left, track_width, min, max, v)
        }
    };
    let nearest = |x: f32| {
        if glass {
            glass_nearest_value(left, full_width, GLASS_THUMB_INSET, min, max, x)
        } else {
            nearest_value(left, track_width, min, max, x)
        }
    };
    let start_x = thumb_x(start);
    let end_x = thumb_x(end);
    let thumb_key = resp.id.with("active_thumb");
    if glass
        && resp.is_pointer_button_down_on()
        && ui
            .ctx()
            .data(|d| d.get_temp::<ActiveThumb>(thumb_key))
            .is_none()
    {
        if let Some(position) = ui.input(|input| input.pointer.press_origin()) {
            let thumb = if (position.x - start_x).abs() <= (position.x - end_x).abs() {
                ActiveThumb::Start
            } else {
                ActiveThumb::End
            };
            ui.ctx().data_mut(|d| d.insert_temp(thumb_key, thumb));
        }
    }

    if glass {
        paint_glass_slider(
            &mut *ui, &painter, scheme, &resp, rect, thumb_key, bounds, value, start_x, end_x,
            baseline, &thumb_x,
        );
    } else {
        const GAP: f32 = 8.0; // 拇指中心两侧各留 2(半厚)+6 的空隙不画轨道。

        // 轨道(高 16, 竖直居中; 从左边+2 到右边-2, 拇指中心两侧留空)。
        let track_top = center_y - 8.0;
        let track_bottom = center_y + 8.0;
        let track_left = left + 2.0;
        let track_right = left + track_width + 2.0;
        let seg1_right = start_x - GAP;
        if seg1_right > track_left {
            painter.rect_filled(
                egui::Rect::from_min_max(
                    egui::pos2(track_left, track_top),
                    egui::pos2(seg1_right, track_bottom),
                ),
                egui::CornerRadius {
                    nw: 8,
                    sw: 8,
                    ne: 2,
                    se: 2,
                },
                scheme.secondary_container,
            );
        }
        let sel_left = start_x + GAP;
        let sel_right = end_x - GAP;
        if sel_right > sel_left {
            painter.rect_filled(
                egui::Rect::from_min_max(
                    egui::pos2(sel_left, track_top),
                    egui::pos2(sel_right, track_bottom),
                ),
                egui::CornerRadius::same(2),
                scheme.primary,
            );
        }
        let seg3_left = end_x + GAP;
        if track_right > seg3_left {
            painter.rect_filled(
                egui::Rect::from_min_max(
                    egui::pos2(seg3_left, track_top),
                    egui::pos2(track_right, track_bottom),
                ),
                egui::CornerRadius {
                    nw: 2,
                    sw: 2,
                    ne: 8,
                    se: 8,
                },
                scheme.secondary_container,
            );
        }

        // 档位点(直径4): 选中段里用 secondary_container, 未选段里用 primary
        // (跟各自段底色反过来配, 保证对比); 离任一拇指中心<=8 的不画。
        if max - min - 1 > 0 {
            for v in min..=max {
                let x = thumb_x(v);
                if (x - start_x).abs() <= GAP || (x - end_x).abs() <= GAP {
                    continue;
                }
                let color = if x > start_x && x < end_x {
                    scheme.secondary_container
                } else {
                    scheme.primary
                };
                painter.circle_filled(egui::pos2(x, center_y), 2.0, color);
            }
        }

        // 幽灵(baseline 先夹到 min..=max, range_ghost_visible 为真才画, 叠在
        // 滑杆之上): 起止不同画高16圆角8的桥接色块(primary 25% 不透明度), 两端
        // 各画一道 4x44 圆角2 竖条(primary 40% 不透明度)。
        if let Some((b0, b1)) = baseline {
            let b0 = b0.clamp(min, max);
            let b1 = b1.clamp(min, max);
            if crate::screens::edit::occurrence_editor::range_ghost_visible(
                (start, end),
                Some((b0, b1)),
            ) {
                let g0 = thumb_x(b0);
                let g1 = thumb_x(b1);
                if b0 != b1 {
                    let (lo, hi) = (g0.min(g1), g0.max(g1));
                    painter.rect_filled(
                        egui::Rect::from_min_max(
                            egui::pos2(lo, center_y - 8.0),
                            egui::pos2(hi, center_y + 8.0),
                        ),
                        egui::CornerRadius::same(8),
                        scheme.primary.gamma_multiply(0.25),
                    );
                }
                for gx in [g0, g1] {
                    painter.rect_filled(
                        egui::Rect::from_center_size(
                            egui::pos2(gx, center_y),
                            egui::vec2(4.0, 44.0),
                        ),
                        egui::CornerRadius::same(2),
                        scheme.primary.gamma_multiply(0.40),
                    );
                }
            }
        }

        // 拇指(4x44, 圆角2, primary), 画在最上层。
        for x in [start_x, end_x] {
            painter.rect_filled(
                egui::Rect::from_center_size(egui::pos2(x, center_y), egui::vec2(4.0, 44.0)),
                egui::CornerRadius::same(2),
                scheme.primary,
            );
        }
    }

    // 拖拽/点击: 按下那一刻选定离指针最近的拇指, 存进这个响应 id 专属的临时
    // 数据; 整段拖拽只动存好的这一只, 松开清掉。中心重合或等距时指针在中心
    // 左侧选起点、右侧选终点。起点不能越过终点、终点不能越过起点(各自夹住,
    // 不换手不推另一只)。两种主题相同判据, 只是落档几何换成上面的 `nearest`。
    if resp.drag_started() || (resp.clicked() && !resp.dragged()) {
        if let Some(p) = ui
            .input(|i| i.pointer.press_origin())
            .or_else(|| resp.interact_pointer_pos())
        {
            let mid = (start_x + end_x) / 2.0;
            let pick_start = if (start_x - end_x).abs() < 0.01 {
                p.x <= mid
            } else {
                (p.x - start_x).abs() <= (p.x - end_x).abs()
            };
            let thumb = if pick_start {
                ActiveThumb::Start
            } else {
                ActiveThumb::End
            };
            ui.ctx().data_mut(|d| d.insert_temp(thumb_key, thumb));
        }
    }
    if resp.dragged() || resp.clicked() {
        if let Some(p) = resp.interact_pointer_pos() {
            let active = ui
                .ctx()
                .data_mut(|d| d.get_temp::<ActiveThumb>(thumb_key))
                .unwrap_or(ActiveThumb::Start);
            let v = nearest(p.x);
            let (new_start, new_end) = match active {
                ActiveThumb::Start => (v.min(end), end),
                ActiveThumb::End => (start, v.max(start)),
            };
            if (new_start, new_end) != (start, end) {
                on_change(new_start, new_end);
            }
        }
    }
    if resp.drag_stopped() || (glass && !resp.is_pointer_button_down_on() && !resp.dragged()) {
        ui.ctx().data_mut(|d| d.remove::<ActiveThumb>(thumb_key));
    }
}

/// 液态玻璃主题滑杆绘制(GlassSliderBody/AppSliderTrack/GlassSliderThumb 对
/// 位): 轨道(高8竖直居中占满控件宽, 圆角4, on_surface 12%)→选中段(primary,
/// 同高同圆角, 贴端点平滑延伸)→刻度点(直径2, 轨道中心下方14, on_surface
/// 18%, 不避让拇指)→原值幽灵(两端之间 primary 25% 横条 + 两端静止尺寸胶囊,
/// 白 40% 填充 + 1pt primary 30% 内描边)→拇指(白胶囊+淡阴影, 按住那只按
/// `ctx.animate_bool_with_time` 平滑放大到 1.55 倍)。控件禁用时整体透明度
/// 乘 0.38。抬升拇指经 SeatFrameExecutor 的 RangeSlider 材质采样当前轨道
/// 与其下场景；快照在绘制两只拇指前录制，避免自身进入采样图。参数共 12 个(`&dyn Fn` 复用同一
/// 坐标闭包, 不额外拆分出需要更多参数的小函数)。
fn paint_glass_slider(
    ui: &mut Ui,
    painter: &egui::Painter,
    scheme: &WakeUpColorScheme,
    resp: &egui::Response,
    rect: egui::Rect,
    thumb_key: egui::Id,
    bounds: (i32, i32),
    value: (i32, i32),
    start_x: f32,
    end_x: f32,
    baseline: Option<(i32, i32)>,
    thumb_x: &dyn Fn(i32) -> f32,
) {
    let (min, max) = bounds;
    let (start, end) = value;
    let inset = GLASS_THUMB_INSET;
    let left = rect.left();
    let full_width = rect.width();
    let center_y = rect.center().y;
    let is_enabled = ui.is_enabled();
    let disabled_mul = if is_enabled { 1.0 } else { 0.38 };
    let mul = |c: Color32| c.gamma_multiply(disabled_mul);

    // 轨道(高8, 竖直居中, 占满整个控件宽, 圆角4, on_surface 12% 不透明度)。
    painter.rect_filled(
        egui::Rect::from_min_max(
            egui::pos2(rect.left(), center_y - 4.0),
            egui::pos2(rect.right(), center_y + 4.0),
        ),
        egui::CornerRadius::same(4),
        mul(scheme.on_surface.gamma_multiply(0.12)),
    );

    // 选中段(primary, 同高同圆角), 贴近端点时平滑延伸(距离取到最近端点
    // 档位中心, 不是到控件边缘)。
    let dist_start = (start_x - thumb_x(min)).abs();
    let dist_end = (thumb_x(max) - end_x).abs();
    let sel_left = start_x - glass_track_extend(dist_start, inset);
    let sel_right = end_x + glass_track_extend(dist_end, inset);
    if sel_right > sel_left {
        painter.rect_filled(
            egui::Rect::from_min_max(
                egui::pos2(sel_left, center_y - 4.0),
                egui::pos2(sel_right, center_y + 4.0),
            ),
            egui::CornerRadius::same(4),
            mul(scheme.primary),
        );
    }

    // 刻度点(直径2, 中心在轨道中心下方14, on_surface 18% 不透明度, 不避让
    // 拇指)。
    let tick_color = mul(scheme.on_surface.gamma_multiply(0.18));
    for ratio in glass_tick_ratios(max - min + 1, full_width, inset) {
        let x = left + inset + (full_width - 2.0 * inset) * ratio;
        painter.circle_filled(egui::pos2(x, center_y + 14.0), 1.0, tick_color);
    }

    // 原值幽灵(baseline 先夹到 min..=max, range_ghost_visible 判据与经典
    // 主题相同; 画在轨道之上、拇指之下): 两端之间高8圆角4的横条(primary
    // 25%), 两端各一个与静止拇指同尺寸的胶囊(白 40% 填充 + 1pt primary
    // 30% 内描边)。
    if let Some((b0, b1)) = baseline {
        let b0 = b0.clamp(min, max);
        let b1 = b1.clamp(min, max);
        if crate::screens::edit::occurrence_editor::range_ghost_visible(
            (start, end),
            Some((b0, b1)),
        ) {
            let g0 = thumb_x(b0);
            let g1 = thumb_x(b1);
            if b0 != b1 {
                let (lo, hi) = (g0.min(g1), g0.max(g1));
                painter.rect_filled(
                    egui::Rect::from_min_max(
                        egui::pos2(lo, center_y - 4.0),
                        egui::pos2(hi, center_y + 4.0),
                    ),
                    egui::CornerRadius::same(4),
                    mul(scheme.primary.gamma_multiply(0.25)),
                );
            }
            let ghost_radius = egui::CornerRadius::same((GLASS_THUMB_H / 2.0).round() as u8);
            for gx in [g0, g1] {
                let ghost_rect = egui::Rect::from_center_size(
                    egui::pos2(gx, center_y),
                    egui::vec2(GLASS_THUMB_W, GLASS_THUMB_H),
                );
                painter.rect_filled(
                    ghost_rect,
                    ghost_radius,
                    mul(Color32::WHITE.gamma_multiply(0.4)),
                );
                painter.rect_stroke(
                    ghost_rect,
                    ghost_radius,
                    egui::Stroke::new(1.0, mul(scheme.primary.gamma_multiply(0.3))),
                    egui::StrokeKind::Inside,
                );
            }
        }
    }

    // 拇指(白胶囊+淡阴影, 画在最上层): 按住的那一只平滑放大到 1.55 倍,
    // 松开缩回(`ctx.animate_bool_with_time` 取 0..1 的 lift, 时长沿用
    // `ui.style().animation_time` 这个已有的 egui 动画常量, 不新开一个)。
    let active_thumb = ui.ctx().data(|d| d.get_temp::<ActiveThumb>(thumb_key));
    let anim_secs = ui.style().animation_time;
    let theme = editor_glass_theme(ui, true).unwrap_or(crate::render::dialog_shell::DialogTheme {
        style: crate::shell::nav::UiStyle::LiquidGlass,
        dark: ui.visuals().dark_mode,
        tier: None,
    });
    let resolution = crate::theme::mode::ThemeResolution {
        scheme: *scheme,
        dark: theme.dark,
        ui_style: sleepy_core::prefs::store::UiStyle::LiquidGlass,
    };
    let mut layers = vec![egui::LayerId::background()];
    for layer in ui
        .ctx()
        .memory(|memory| memory.layer_ids().collect::<Vec<_>>())
    {
        if !layers.contains(&layer)
            && !matches!(layer.order, egui::Order::Tooltip | egui::Order::Debug)
        {
            layers.push(layer);
        }
    }
    if !layers.contains(&ui.layer_id()) {
        layers.push(ui.layer_id());
    }
    let scene =
        crate::render::dialog_shell::glass_backdrop_shapes(ui.ctx(), &layers, egui::Pos2::ZERO);
    for (x, is_start) in [(start_x, true), (end_x, false)] {
        let this_thumb = if is_start {
            ActiveThumb::Start
        } else {
            ActiveThumb::End
        };
        let pressed =
            is_enabled && resp.is_pointer_button_down_on() && active_thumb == Some(this_thumb);
        let lift_id = thumb_key.with(if is_start {
            "glass_lift_start"
        } else {
            "glass_lift_end"
        });
        let lift = ui.ctx().animate_bool_with_time(lift_id, pressed, anim_secs);
        let scale = 1.0 + 0.55 * lift;
        let size = egui::vec2(GLASS_THUMB_W * scale, GLASS_THUMB_H * scale);
        let center = egui::pos2(x, center_y);
        let radius = egui::CornerRadius::same((size.y / 2.0).round() as u8);
        // 淡阴影(半径约2点, 无原生高斯模糊, 近似: 下偏1点、四周放大3点的
        // 低不透明度黑色层)。
        painter.rect_filled(
            egui::Rect::from_center_size(
                center + egui::vec2(0.0, 1.0),
                size + egui::vec2(3.0, 3.0),
            ),
            egui::CornerRadius::same(((size.y + 3.0) / 2.0).round() as u8),
            mul(Color32::BLACK.gamma_multiply(0.12)),
        );
        let thumb_rect = egui::Rect::from_center_size(center, size);
        let local_scene = scene
            .iter()
            .cloned()
            .map(|mut entry| {
                entry.shape.translate(-thumb_rect.min.to_vec2());
                entry.clip_rect = entry.clip_rect.translate(-thumb_rect.min.to_vec2());
                entry
            })
            .collect();
        let material = crate::glass_host::seat_frame::SeatFrameExecutor::for_component(
            ui.ctx().clone(),
            thumb_rect,
            &resolution,
            theme.tier,
            crate::glass_host::component::Backdrop::Host,
            sleepy_glass::control::Component::RangeSlider { lift },
            [size.y / 2.0; 4],
            true,
            local_scene,
        );
        let has_material = material.is_some();
        if let Some(material) = material {
            painter.add(material.into_shape());
        }
        painter.rect_filled(
            thumb_rect,
            radius,
            mul(Color32::WHITE.gamma_multiply(if has_material { 1.0 - lift } else { 1.0 })),
        );
    }
}

/// 同名课程提示(单段红字 + 改名在前/修改在后)。
fn show_same_name_prompt(ui: &mut Ui, scheme: &WakeUpColorScheme) -> Vec<CourseEditAction> {
    let mut actions = Vec::new();
    ui.colored_label(scheme.error, resolve_string("course_name_exists"));
    ui.horizontal(|ui| {
        if ui.button(resolve_string("course_name_rename")).clicked() {
            actions.push(CourseEditAction::Rename);
        }
        if ui
            .button(resolve_string("course_name_modify_existing"))
            .clicked()
        {
            actions.push(CourseEditAction::ModifyExisting);
        }
    });
    actions
}

fn section(
    ui: &mut Ui,
    scheme: &WakeUpColorScheme,
    title: &str,
    sub: &str,
    content: impl FnOnce(&mut Ui),
) {
    egui::Frame::new()
        .corner_radius(corner_radius(ShapeToken::ExtraLarge))
        .fill(scheme.surface_container)
        .inner_margin(egui::Margin::same(16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            styled_label(
                ui,
                &resolve_string(title),
                TypeToken::TitleMedium,
                scheme.on_surface,
            );
            ui.add_space(4.0);
            styled_label(
                ui,
                &resolve_string(sub),
                TypeToken::BodySmall,
                scheme.on_surface_variant,
            );
            ui.add_space(12.0);
            content(ui);
        });
}

fn styled_label(ui: &mut egui::Ui, text: &str, token: TypeToken, color: Color32) {
    let mut format = text_format(token);
    format.color = color;
    let job = egui::text::LayoutJob::single_section(text.to_string(), format);
    ui.add(egui::Label::new(job));
}

/// 两行摘要各自独立限行(MeetingBlockSummary :1679-1760 `maxLines = 2`、
/// `TextOverflow.Ellipsis`): 按可用宽度换行, 超过 `max_rows` 行用省略号
/// 收尾(`Galley::elided`), 不是字符截断。
fn styled_label_wrapped(
    ui: &mut egui::Ui,
    text: &str,
    token: TypeToken,
    color: Color32,
    max_width: f32,
    max_rows: usize,
) {
    let mut format = text_format(token);
    format.color = color;
    let mut job = egui::text::LayoutJob::single_section(text.to_string(), format);
    job.wrap.max_width = max_width;
    job.wrap.max_rows = max_rows;
    job.wrap.overflow_character = Some('…');
    ui.add(egui::Label::new(job));
}

/// 固定行高的横排(替代 `ui.horizontal_centered`): 后者会按
/// `available_size_before_wrap()` 占满剩余高度, 在竖向滚动区里剩余高度
/// 视为无穷大, 行会被错误地推到很远的地方。改用显式宽高分配 +
/// `Layout::left_to_right(Align::Center)`, 内容只在给定的 `height` 内垂直
/// 居中。
fn centered_row<R>(
    ui: &mut Ui,
    width: f32,
    height: f32,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> R {
    ui.allocate_ui_with_layout(
        egui::vec2(width, height),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.set_min_height(height);
            add_contents(ui)
        },
    )
    .inner
}

/// 48x48 点击区的图标按钮(AccordionIconButton/IconButton 共用口径, 图标本身
/// 24dp 居中), 只画图形与命中区, 不画背景态。
fn icon_tap_button(
    ui: &mut Ui,
    icon: &crate::render::icons::Icon,
    tint: Color32,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(48.0, 48.0), egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let icon_rect = egui::Rect::from_center_size(rect.center(), egui::vec2(24.0, 24.0));
        crate::render::icons::paint_icon(ui.painter(), icon, icon_rect, tint);
    }
    response
}

/// 旋转绘制图标(AccordionChevron :74-90: `Icons.Outlined.ExpandMore` 展开
/// 0→180 度, 带动画); `progress`∈[0,1] 对应旋转 0..π, 绕图标矩形中心转。
/// 复用 render/date_time_pickers.rs::paint_rotated_icon、
/// render/choice_menu.rs::paint_rotated_icon 同一手法(两处都是模块私有,
/// 不跨模块导出, 这里按同手法另起一份, 支持任意角度而非只有 0/180)。
fn paint_rotating_icon(
    painter: &egui::Painter,
    icon: &crate::render::icons::Icon,
    rect: egui::Rect,
    tint: Color32,
    progress: f32,
) {
    let rotation = progress * std::f32::consts::PI;
    if rotation == 0.0 {
        crate::render::icons::paint_icon(painter, icon, rect, tint);
        return;
    }
    let mut mesh = crate::render::icons::icon_mesh(icon, rect, tint);
    let center = rect.center();
    let cos = rotation.cos();
    let sin = rotation.sin();
    for vertex in &mut mesh.vertices {
        let v = vertex.pos - center;
        vertex.pos = center + egui::vec2(v.x * cos - v.y * sin, v.x * sin + v.y * cos);
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// 48x48 点击区的旋转图标按钮(折叠箭头专用): 经典主题按 `rotation_progress`
/// (通常取 `ctx.animate_bool` 的插值)把箭头绕中心转 0..180 度表示展开态;
/// 玻璃主题走上下箭头换图标不旋转, 调用方传 0.0 即可。
fn rotating_icon_tap_button(
    ui: &mut Ui,
    icon: &crate::render::icons::Icon,
    tint: Color32,
    rotation_progress: f32,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(48.0, 48.0), egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let icon_rect = egui::Rect::from_center_size(rect.center(), egui::vec2(24.0, 24.0));
        paint_rotating_icon(ui.painter(), icon, icon_rect, tint, rotation_progress);
    }
    response
}

/// 等分色块格(MultiDayPicker/MultiWeekPicker 共用, 安卓 2357-2445): `cells` 按行
/// 主序排布, `columns` 定每行格数, `None` 画空位占位不可点; 选中 primary 底
/// on_primary 字, 未选 surface_container_highest 底 on_surface 字, 圆角 Medium,
/// labelLarge 居中, 整格可点。返回被点击格的扁平下标(调用方按业务含义映射回天/周)。
fn tile_grid(
    ui: &mut Ui,
    scheme: &WakeUpColorScheme,
    cells: &[Option<(bool, String)>],
    columns: usize,
    column_gap: f32,
    row_gap: f32,
    cell_height: f32,
) -> Vec<usize> {
    let mut clicked = Vec::new();
    let columns = columns.max(1);
    let available = ui.available_width();
    let cell_width = ((available - column_gap * (columns - 1) as f32) / columns as f32).max(1.0);
    // 横排/竖排默认都自带 item_spacing(8.0, 4.0), 与显式 column_gap/row_gap
    // 叠加会让一行比可用宽度宽出 column_gap*(columns-1); 改前记下旧值, 用完
    // 原样还原, 不带出这个函数去影响调用方后续的间距。
    let previous_item_spacing = ui.spacing().item_spacing;
    ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
    for (row_index, row) in cells.chunks(columns).enumerate() {
        if row_index > 0 {
            ui.add_space(row_gap);
        }
        ui.horizontal(|ui| {
            for (col_index, cell) in row.iter().enumerate() {
                if col_index > 0 {
                    ui.add_space(column_gap);
                }
                let flat = row_index * columns + col_index;
                match cell {
                    Some((selected, label)) => {
                        let (rect, response) = ui.allocate_exact_size(
                            egui::vec2(cell_width, cell_height),
                            egui::Sense::click(),
                        );
                        if ui.is_rect_visible(rect) {
                            let (fill_color, text_color) = if *selected {
                                (scheme.primary, scheme.on_primary)
                            } else {
                                (scheme.surface_container_highest, scheme.on_surface)
                            };
                            ui.painter().rect_filled(
                                rect,
                                corner_radius(ShapeToken::Medium),
                                fill_color,
                            );
                            let mut format = text_format(TypeToken::LabelLarge);
                            format.color = text_color;
                            let galley =
                                ui.painter()
                                    .layout_job(egui::text::LayoutJob::single_section(
                                        label.clone(),
                                        format,
                                    ));
                            let pos = rect.center() - galley.size() / 2.0;
                            ui.painter().galley(pos, galley, text_color);
                        }
                        if response.clicked() {
                            clicked.push(flat);
                        }
                    }
                    None => {
                        ui.allocate_exact_size(
                            egui::vec2(cell_width, cell_height),
                            egui::Sense::hover(),
                        );
                    }
                }
            }
        });
    }
    ui.spacing_mut().item_spacing = previous_item_spacing;
    clicked
}

/// 开关行(SwitchRow 共用, 安卓 1407-1440): 左列标签 bodyMedium + 可选副标题
/// labelSmall on_surface_variant(行距 2), 右边距 12, 右侧 material_switch。
/// `material_switch` 会直接写本地副本, 本函数按翻转前后值比较决定是否发射,
/// 避免调用方对同一次点击重复发动作。
fn switch_row(
    ui: &mut Ui,
    scheme: &WakeUpColorScheme,
    label_key: &str,
    sub_key: Option<&str>,
    value: bool,
) -> Option<bool> {
    let mut next = value;
    ui.horizontal(|ui| {
        // 同 tile_grid 的叠加问题: 默认 item_spacing(8.0, 4.0) 会跟这里显式的
        // add_space(12.0)/add_space(2.0) 叠加。这两层都是 `.horizontal`/
        // `.with_layout`/`.vertical` 新建的子 Ui, 改它们的 spacing 不会带出
        // 本闭包, 不需要手动还原。
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            crate::render::settings::material_switch(ui, scheme, &mut next);
            ui.add_space(12.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ui.set_width(ui.available_width());
                styled_label(
                    ui,
                    &resolve_string(label_key),
                    TypeToken::BodyMedium,
                    scheme.on_surface,
                );
                if let Some(sub_key) = sub_key {
                    ui.add_space(2.0);
                    styled_label(
                        ui,
                        &resolve_string(sub_key),
                        TypeToken::LabelSmall,
                        scheme.on_surface_variant,
                    );
                }
            });
        });
    });
    if next != value {
        Some(next)
    } else {
        None
    }
}

/// 圆形色块(GroupColorSwatch, 安卓 2316-2333): 直径 `diameter`, 只画图形不接点击。
fn color_swatch(ui: &mut Ui, diameter: f32, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(diameter, diameter), egui::Sense::hover());
    if ui.is_rect_visible(rect) {
        ui.painter()
            .circle_filled(rect.center(), diameter / 2.0, color);
    }
}

/// 颜色模式点(AutoColorDot/CustomColorDot 共用骨架, 安卓 2493-2541): 32dp 圆
/// 套 48x48 命中区(IconButton 的 48dp 最小触达), 圆心可选文字字形(labelSmall);
/// 点击返回 true。
fn color_mode_dot(
    ui: &mut Ui,
    selected: bool,
    selected_fill: Color32,
    selected_text: Color32,
    unselected_fill: Color32,
    unselected_text: Color32,
    glyph: Option<&str>,
    glyph_font_size: f32,
) -> bool {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(48.0, 48.0), egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let (fill, text_color) = if selected {
            (selected_fill, selected_text)
        } else {
            (unselected_fill, unselected_text)
        };
        ui.painter().circle_filled(rect.center(), 16.0, fill);
        if let Some(text) = glyph {
            // 安卓 2493-2541: 自动点"自" 11sp、自定义点"＋" 16sp, 都是常规字重,
            // 不套 M3 字阶, 直接按给定字号走 proportional 字体。
            let format = egui::TextFormat {
                font_id: egui::FontId::proportional(glyph_font_size),
                color: text_color,
                ..Default::default()
            };
            let galley = ui
                .painter()
                .layout_job(egui::text::LayoutJob::single_section(
                    text.to_string(),
                    format,
                ));
            let pos = rect.center() - galley.size() / 2.0;
            ui.painter().galley(pos, galley, text_color);
        }
    }
    response.clicked()
}

/// 药丸按钮左右内边距(OutlinedButton/Button M3 1.5.0-rc01 默认横向内边距),
/// `pill_button` 与 `group_color_section` 量宽度时共用同一常量, 不许各写
/// 各的字面量。
const PILL_BUTTON_H_PAD: f32 = 24.0;

/// 药丸按钮(OutlinedButton/Button 共用骨架, 安卓 2141-2199 reset/change 两键):
/// 圆角 Medium, 文字 labelMedium 居中, 高度不小于 40、左右内边距 24;
/// `fill` 为 None 画描边按钮(安卓 2168-2173 OutlinedButton 的 M3 默认色:
/// 文字 on_surface_variant、描边 outline_variant), 否则画实心底(调用方给色)。
/// 返回 (按钮矩形, 是否被点击)。
fn pill_button(
    ui: &mut Ui,
    scheme: &WakeUpColorScheme,
    label: &str,
    fill: Option<Color32>,
    content: Color32,
) -> (egui::Rect, bool) {
    const V_PAD: f32 = 8.0;
    const MIN_HEIGHT: f32 = 40.0;
    let text_color = if fill.is_none() {
        scheme.on_surface_variant
    } else {
        content
    };
    let mut format = text_format(TypeToken::LabelMedium);
    format.color = text_color;
    let galley = ui
        .painter()
        .layout_job(egui::text::LayoutJob::single_section(
            label.to_string(),
            format,
        ));
    let size = egui::vec2(
        galley.size().x + PILL_BUTTON_H_PAD * 2.0,
        (galley.size().y + V_PAD * 2.0).max(MIN_HEIGHT),
    );
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    if ui.is_rect_visible(rect) {
        match fill {
            Some(color) => {
                ui.painter()
                    .rect_filled(rect, corner_radius(ShapeToken::Medium), color);
            }
            None => {
                ui.painter().rect_stroke(
                    rect,
                    corner_radius(ShapeToken::Medium),
                    egui::Stroke::new(1.0, scheme.outline_variant),
                    egui::StrokeKind::Inside,
                );
            }
        }
        let pos = rect.center() - galley.size() / 2.0;
        ui.painter().galley(pos, galley, text_color);
    }
    (rect, response.clicked())
}

/// 组色区(GroupColorSection, 安卓 2141-2199): 标题 labelLarge on_surface_variant;
/// 下面左侧色块+8间距+labelSmall 文字, 右侧(有自定义色先 reset 描边键再
/// change 实心键, 间距8); 一行放不下时右侧整组换到下一行, 行距8。
/// 返回 (reset 被点, change 被点)。
fn group_color_section(
    ui: &mut Ui,
    scheme: &WakeUpColorScheme,
    source_hex: &str,
    has_custom: bool,
) -> (bool, bool) {
    styled_label(
        ui,
        &resolve_string("course_group_color"),
        TypeToken::LabelLarge,
        scheme.on_surface_variant,
    );
    ui.add_space(8.0);

    let swatch_color = if has_custom {
        android_parse_color(source_hex)
            .map(color_from_argb)
            .unwrap_or(scheme.surface_variant)
    } else {
        scheme.surface_variant
    };
    let left_text = if has_custom {
        source_hex.to_string()
    } else {
        resolve_string("color_group_auto")
    };
    let mut left_format = text_format(TypeToken::LabelSmall);
    left_format.color = scheme.on_surface_variant;
    let left_galley = ui
        .painter()
        .layout_job(egui::text::LayoutJob::single_section(
            left_text.clone(),
            left_format,
        ));
    let left_width = 20.0 + 8.0 + left_galley.size().x;

    let reset_label = resolve_string("reset_group_color");
    let change_label = resolve_string("change_group_color");
    let button_text_width = |ui: &mut Ui, text: &str| -> f32 {
        ui.painter()
            .layout_job(egui::text::LayoutJob::single_section(
                text.to_string(),
                text_format(TypeToken::LabelMedium),
            ))
            .size()
            .x
            + PILL_BUTTON_H_PAD * 2.0
    };
    let reset_width = if has_custom {
        button_text_width(ui, &reset_label)
    } else {
        0.0
    };
    let change_width = button_text_width(ui, &change_label);
    let right_width = reset_width + if has_custom { 8.0 } else { 0.0 } + change_width;

    let available = ui.available_width();
    let fits_one_row = left_width + 8.0 + right_width <= available;

    let mut reset_clicked = false;
    let mut change_clicked = false;
    // 行高固定: 色块+文字那段行高 20, 按钮那段行高 40。放得下时整行高 40,
    // 色块/文字/按钮直接依次放进同一行, 不再嵌套子横排。
    const LEFT_ROW_HEIGHT: f32 = 20.0;
    const RIGHT_ROW_HEIGHT: f32 = 40.0;
    if fits_one_row {
        centered_row(ui, available, RIGHT_ROW_HEIGHT, |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            color_swatch(ui, 20.0, swatch_color);
            ui.add_space(8.0);
            styled_label(
                ui,
                &left_text,
                TypeToken::LabelSmall,
                scheme.on_surface_variant,
            );
            ui.add_space((available - left_width - right_width).max(8.0));
            if has_custom {
                reset_clicked =
                    pill_button(ui, scheme, &reset_label, None, scheme.on_surface_variant).1;
                ui.add_space(8.0);
            }
            change_clicked = pill_button(
                ui,
                scheme,
                &change_label,
                Some(scheme.secondary_container),
                scheme.on_secondary_container,
            )
            .1;
        });
    } else {
        centered_row(ui, available, LEFT_ROW_HEIGHT, |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            color_swatch(ui, 20.0, swatch_color);
            ui.add_space(8.0);
            styled_label(
                ui,
                &left_text,
                TypeToken::LabelSmall,
                scheme.on_surface_variant,
            );
        });
        ui.add_space(8.0);
        centered_row(ui, available, RIGHT_ROW_HEIGHT, |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            if has_custom {
                reset_clicked =
                    pill_button(ui, scheme, &reset_label, None, scheme.on_surface_variant).1;
                ui.add_space(8.0);
            }
            change_clicked = pill_button(
                ui,
                scheme,
                &change_label,
                Some(scheme.secondary_container),
                scheme.on_secondary_container,
            )
            .1;
        });
    }
    (reset_clicked, change_clicked)
}

/// 整宽动作按钮(SleepyGlassActionButton/FilledTonalButton 落点共用, 安卓
/// 895-960/829-840): 高度 48(Buttons.regularHeight), 圆角 Large(Buttons.shape);
/// 图标(可选)与文字相距 8, 整体居中; `enabled=false` 时套 Material 禁用色
/// (on_surface 12% 底/38% 字), 忽略传入的 fill/content。
fn action_button(
    ui: &mut Ui,
    scheme: &WakeUpColorScheme,
    icon: Option<&crate::render::icons::Icon>,
    label: &str,
    fill: Color32,
    content: Color32,
    enabled: bool,
) -> bool {
    const HEIGHT: f32 = 48.0;
    const ICON_SIZE: f32 = 24.0;
    const GAP: f32 = 8.0;
    let size = egui::vec2(ui.available_width(), HEIGHT);
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    if ui.is_rect_visible(rect) {
        let (fill_color, text_color) = if enabled {
            (fill, content)
        } else {
            (
                Color32::from_rgba_unmultiplied(
                    scheme.on_surface.r(),
                    scheme.on_surface.g(),
                    scheme.on_surface.b(),
                    (0.12_f32 * 255.0).round() as u8,
                ),
                Color32::from_rgba_unmultiplied(
                    scheme.on_surface.r(),
                    scheme.on_surface.g(),
                    scheme.on_surface.b(),
                    (crate::render::date_time_pickers::DISABLED_ALPHA * 255.0).round() as u8,
                ),
            )
        };
        ui.painter()
            .rect_filled(rect, corner_radius(ShapeToken::Large), fill_color);
        let mut format = text_format(TypeToken::LabelLarge);
        format.color = text_color;
        let galley = ui
            .painter()
            .layout_job(egui::text::LayoutJob::single_section(
                label.to_string(),
                format,
            ));
        let content_width = icon.map_or(0.0, |_| ICON_SIZE + GAP) + galley.size().x;
        let mut x = rect.center().x - content_width / 2.0;
        if let Some(icon) = icon {
            let icon_rect = egui::Rect::from_center_size(
                egui::pos2(x + ICON_SIZE / 2.0, rect.center().y),
                egui::vec2(ICON_SIZE, ICON_SIZE),
            );
            crate::render::icons::paint_icon(ui.painter(), icon, icon_rect, text_color);
            x += ICON_SIZE + GAP;
        }
        let text_pos = egui::pos2(x, rect.center().y - galley.size().y / 2.0);
        ui.painter().galley(text_pos, galley, text_color);
    }
    enabled && response.clicked()
}

/// 每卡颜色三态(ColorSection :2200-2312): 完整表单时段卡与简版表单共用
/// (简版表单只传第一张卡)。`enabled=false`(简版表单保存中)时不接受交互,
/// 但不叠加变淡(对照安卓 `fieldColors()` 禁用态与正常态同色的口径), 因此
/// 不经 `add_enabled_ui`, 只在 `enabled` 为真时才把点击结果写进 `actions`。
fn block_color_section(
    ui: &mut Ui,
    scheme: &WakeUpColorScheme,
    block: &mut MeetingBlockDraft,
    id: i32,
    source_hex: &str,
    enabled: bool,
    actions: &mut Vec<CourseEditAction>,
) {
    // 颜色开关行(安卓 2210-2245): 左标题 course_color(labelLarge),
    // 右侧 color_custom_switch(labelSmall)与开关相距 8, 不是标题的
    // 副标题, 这里不借 switch_row, 单独画。
    let mut use_different = block.color_mode != sleepy_core::model::course_color_mode::GROUP;
    let before_switch = use_different;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        styled_label(
            ui,
            &resolve_string("course_color"),
            TypeToken::LabelLarge,
            scheme.on_surface_variant,
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            crate::render::settings::material_switch(ui, scheme, &mut use_different);
            ui.add_space(8.0);
            styled_label(
                ui,
                &resolve_string("color_custom_switch"),
                TypeToken::LabelSmall,
                scheme.on_surface_variant,
            );
        });
    });
    if enabled && use_different != before_switch {
        let mode = if use_different {
            sleepy_core::model::course_color_mode::AUTO
        } else {
            sleepy_core::model::course_color_mode::GROUP
        };
        actions.push(CourseEditAction::BlockColorMode(id, mode));
    }
    if block.color_mode == sleepy_core::model::course_color_mode::GROUP {
        centered_row(ui, ui.available_width(), 20.0, |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let swatch_color = if crate::theme::course_color::has_custom_color_hex(source_hex) {
                android_parse_color(source_hex)
                    .map(color_from_argb)
                    .unwrap_or(scheme.surface_variant)
            } else {
                scheme.surface_variant
            };
            color_swatch(ui, 20.0, swatch_color);
            ui.add_space(8.0);
            styled_label(
                ui,
                &if crate::theme::course_color::has_custom_color_hex(source_hex) {
                    source_hex.to_string()
                } else {
                    resolve_string("color_group_auto")
                },
                TypeToken::LabelSmall,
                scheme.on_surface_variant,
            );
        });
    } else {
        // 自动色点(安卓 2493-2515)/自定义色点(安卓 2516-2541): 32dp 圆,
        // 自动点选中 primary_container 底+on_primary_container "自" 字,
        // 未选 surface_variant 底+on_surface_variant 字; 自定义点有色
        // 显示该色, 否则 surface_variant 底 + "＋"; "自" 11sp/"＋" 16sp
        // 都是常规字重, 不套字阶(安卓 2493-2541)。
        centered_row(ui, ui.available_width(), 48.0, |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let is_auto = block.color_mode == sleepy_core::model::course_color_mode::AUTO;
            if color_mode_dot(
                ui,
                is_auto,
                scheme.primary_container,
                scheme.on_primary_container,
                scheme.surface_variant,
                scheme.on_surface_variant,
                Some(&resolve_string("label_from")),
                11.0,
            ) && enabled
            {
                actions.push(CourseEditAction::BlockColorMode(
                    id,
                    sleepy_core::model::course_color_mode::AUTO,
                ));
            }
            ui.add_space(10.0);
            let is_custom = block.color_mode == sleepy_core::model::course_color_mode::CUSTOM
                && !block.color.is_empty();
            let custom_fill = if is_custom {
                android_parse_color(&block.color)
                    .map(color_from_argb)
                    .unwrap_or(scheme.surface_variant)
            } else {
                scheme.surface_variant
            };
            if color_mode_dot(
                ui,
                true,
                custom_fill,
                scheme.on_surface_variant,
                custom_fill,
                scheme.on_surface_variant,
                if is_custom { None } else { Some("＋") },
                16.0,
            ) && enabled
            {
                actions.push(CourseEditAction::OpenBlockPicker(id));
            }
            if is_custom {
                ui.add_space(10.0);
                styled_label(
                    ui,
                    &block.color,
                    TypeToken::LabelSmall,
                    scheme.on_surface_variant,
                );
            }
        });
    }
}

fn field(
    ui: &mut Ui,
    scheme: &WakeUpColorScheme,
    label_key: &str,
    value: &mut String,
    enabled: bool,
) {
    let label = resolve_string(label_key);
    crate::render::filled_text_field::filled_text_field(
        ui,
        scheme,
        value,
        crate::render::filled_text_field::FilledTextFieldOptions {
            label: Some(&label),
            id_salt: Some(label_key),
            enabled,
            ..Default::default()
        },
    );
}

/// 多行字段(备注): 对照安卓 `minLines`/`maxLines`(`AddCourseScreen.kt:1636-
/// 1645`/`SingleOccurrenceCourseForm.kt:128-150`)。不改 [`field`] 的签名,
/// 单独一个函数, 调用点按卡片/简版表单各传各自的 `lines` 范围。
fn multiline_field(
    ui: &mut Ui,
    scheme: &WakeUpColorScheme,
    label_key: &str,
    value: &mut String,
    lines: (usize, usize),
    enabled: bool,
) {
    let label = resolve_string(label_key);
    crate::render::filled_text_field::filled_text_field(
        ui,
        scheme,
        value,
        crate::render::filled_text_field::FilledTextFieldOptions {
            label: Some(&label),
            id_salt: Some(label_key),
            lines: Some(lines),
            enabled,
            ..Default::default()
        },
    );
}
/// 修复轮 1 接线: OccurrenceEditor 弹窗帧动作(OccurrenceEditor.kt:41-278)。
#[derive(Debug, Clone, PartialEq)]
pub enum OccurrenceEditAction {
    Dismiss,
    Adjust,
    Save,
    Delete,
    Answer(Option<usize>),
    SetDate(chrono::NaiveDate),
}

/// 单次课面板里的全宽色块按钮: 可见高至少 40, 点击区至少 48, 禁用时按 Material 规则变灰。
fn occurrence_tonal_button(
    ui: &mut Ui,
    text: &str,
    fill: Color32,
    content: Color32,
    enabled: bool,
    disabled_base: Color32,
) -> bool {
    let (fill, content) = if enabled {
        (fill, content)
    } else {
        (
            crate::render::theme::with_alpha(disabled_base, 0.12),
            crate::render::theme::with_alpha(disabled_base, 0.38),
        )
    };
    let mut format = text_format(TypeToken::LabelLarge);
    format.font_id.family = crate::theme::fonts::medium_family();
    format.color = content;
    let galley = ui
        .painter()
        .layout_job(egui::text::LayoutJob::single_section(
            text.to_owned(),
            format,
        ));
    let visible_height = (galley.size().y + 16.0).max(40.0);
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), visible_height.max(48.0)),
        sense,
    );
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, text.to_owned()));
    let visible =
        egui::Rect::from_center_size(rect.center(), egui::vec2(rect.width(), visible_height));
    ui.painter()
        .rect_filled(visible, corner_radius(ShapeToken::Large), fill);
    let text_pos = visible.center() - galley.size() / 2.0;
    ui.painter().galley(text_pos, galley, content);
    response.clicked()
}

/// 单次课表单的日期卡片: 整行可点, 左侧标签与完整日期, 右侧日历图标。
fn occurrence_date_card(
    ui: &mut Ui,
    scheme: &WakeUpColorScheme,
    glass: bool,
    date: chrono::NaiveDate,
    enabled: bool,
) -> bool {
    use crate::screens::mine::settings::layout::{group_corner_dp, SettingsStyle};
    let label = resolve_string("occurrence_date");
    let locale = crate::render::strings::current_ui_locale();
    let value = crate::render::date_time_pickers::full_date_text(date, &locale);
    let width = ui.available_width();
    let text_width = (width - 32.0 - 12.0 - 24.0).max(0.0);
    let layout = |text: &str, token: TypeToken, color: Color32| {
        let mut format = text_format(token);
        format.color = color;
        let mut job = egui::text::LayoutJob::single_section(text.to_owned(), format);
        job.wrap.max_width = text_width;
        ui.painter().layout_job(job)
    };
    let label_galley = layout(&label, TypeToken::LabelMedium, scheme.on_surface_variant);
    let value_galley = layout(&value, TypeToken::BodyLarge, scheme.on_surface);
    let text_height = label_galley.size().y + value_galley.size().y;
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(width, text_height.max(24.0) + 32.0), sense);
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Button, enabled, format!("{label} {value}"))
    });
    let style = SettingsStyle::resolve(glass, glass);
    ui.painter()
        .rect_filled(rect, group_corner_dp(style), scheme.surface_container);
    let text_top = rect.center().y - text_height / 2.0;
    let text_left = rect.left() + 16.0;
    let label_height = label_galley.size().y;
    ui.painter().galley(
        egui::pos2(text_left, text_top),
        label_galley,
        scheme.on_surface_variant,
    );
    ui.painter().galley(
        egui::pos2(text_left, text_top + label_height),
        value_galley,
        scheme.on_surface,
    );
    let icon = egui::Rect::from_center_size(
        egui::pos2(rect.right() - 16.0 - 12.0, rect.center().y),
        egui::vec2(24.0, 24.0),
    );
    crate::render::icons::paint_icon(
        ui.painter(),
        &crate::render::icons::CALENDAR_MONTH_TAB,
        icon,
        scheme.primary,
    );
    response.clicked()
}

/// 两个等宽文本框并排, 间距 12。每项为 (文案键, 值)。
fn occurrence_field_pair(
    ui: &mut Ui,
    scheme: &WakeUpColorScheme,
    enabled: bool,
    fields: [(&str, &mut String); 2],
) {
    let width = ((ui.available_width() - 12.0) / 2.0).max(0.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        for (key, value) in fields {
            let label = resolve_string(key);
            crate::render::filled_text_field::filled_text_field(
                ui,
                scheme,
                value,
                crate::render::filled_text_field::FilledTextFieldOptions {
                    label: Some(&label),
                    enabled,
                    width: Some(width),
                    id_salt: Some(key),
                    ..Default::default()
                },
            );
        }
    });
}

/// 勾选行: 48 见方热区居中 18 方框, 文字紧随其后; 只有方框可点。返回是否点击。
fn occurrence_check_row(
    ui: &mut Ui,
    scheme: &WakeUpColorScheme,
    glass: bool,
    checked: bool,
    enabled: bool,
    text: &str,
) -> bool {
    let width = ui.available_width();
    let mut format = text_format(TypeToken::BodyLarge);
    format.color = scheme.on_surface;
    let mut job = egui::text::LayoutJob::single_section(text.to_owned(), format);
    job.wrap.max_width = (width - 48.0).max(0.0);
    let galley = ui.painter().layout_job(job);
    let (row, _) = ui.allocate_exact_size(
        egui::vec2(width, galley.size().y.max(48.0)),
        egui::Sense::hover(),
    );
    let hit = egui::Rect::from_center_size(
        egui::pos2(row.left() + 24.0, row.center().y),
        egui::vec2(48.0, 48.0),
    );
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let response = ui.interact(hit, ui.scope_id().with("occurrence_check"), sense);
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::CheckBox, enabled, checked, text.to_owned())
    });
    let box_rect = egui::Rect::from_center_size(hit.center(), egui::vec2(18.0, 18.0));
    let corner = egui::CornerRadius::same(2);
    let tint = |color: Color32| {
        if enabled {
            color
        } else {
            crate::render::theme::with_alpha(scheme.on_surface, 0.38)
        }
    };
    if checked {
        ui.painter()
            .rect_filled(box_rect, corner, tint(scheme.primary));
        let icon = if glass {
            &crate::render::icons::CHECK_ROUNDED
        } else {
            &crate::render::icons::CHECK_OUTLINED
        };
        let mark = if enabled {
            scheme.on_primary
        } else {
            scheme.surface
        };
        crate::render::icons::paint_icon(ui.painter(), icon, box_rect, mark);
    } else {
        ui.painter().rect_stroke(
            box_rect,
            corner,
            egui::Stroke::new(2.0, tint(scheme.on_surface_variant)),
            egui::StrokeKind::Inside,
        );
    }
    ui.painter().galley(
        egui::pos2(row.left() + 48.0, row.center().y - galley.size().y / 2.0),
        galley,
        scheme.on_surface,
    );
    response.clicked()
}

/// 单次课调整弹窗(OccurrenceEditor ModalBottomSheet :135-243):
/// 菜单态(调整本次/删除本次) vs 表单态(日期/节次滑杆或文本框/自定义时间/地点/保存)。
/// 决策全消费 screens/edit::occurrence_editor 已锁模型。
pub fn show_occurrence_editor(
    ui: &mut Ui,
    scheme: &WakeUpColorScheme,
    editor: &mut crate::screens::edit::occurrence_editor::OccurrenceEditor,
    glass: bool,
) -> Vec<OccurrenceEditAction> {
    use OccurrenceEditAction as A;
    let mut actions = Vec::new();
    let title = editor.occurrence.course.course_name.clone();
    let subtitle = format!(
        "{} · {}",
        editor.occurrence.display_date.format("%Y-%m-%d"),
        crate::screens::today::model::node_string(&editor.occurrence.course),
    );
    let ctx = ui.ctx().clone();
    let theme = crate::render::dialog_shell::current_dialog_theme(&ctx);
    let glass = theme.map_or(glass, |theme| {
        theme.style == crate::shell::nav::UiStyle::LiquidGlass
    });
    let (dark, tier) = theme.map_or((false, None), |theme| (theme.dark, theme.tier));
    let style = if glass {
        sleepy_core::prefs::store::UiStyle::LiquidGlass
    } else {
        sleepy_core::prefs::store::UiStyle::Classic
    };
    let picker_was_open = editor.date_picker.is_some();
    let sheet = crate::render::sheet_shell::show_bottom_sheet_with_material(
        &ctx,
        scheme,
        style,
        dark,
        tier,
        egui::Id::unique("occurrence_editor_sheet"),
        |ui| {
            egui::Frame::new()
                .inner_margin(egui::Margin::same(16))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 12.0;
                    for (text, token, color) in [
                        (title, TypeToken::TitleLarge, scheme.on_surface),
                        (subtitle, TypeToken::BodyMedium, scheme.on_surface_variant),
                    ] {
                        let mut format = text_format(token);
                        format.color = color;
                        ui.add(
                            egui::Label::new(egui::text::LayoutJob::single_section(text, format))
                                .wrap()
                                .selectable(false),
                        );
                    }
                    if !editor.editing {
                        // 菜单态: 调整本次 → 表单态; 删除本次 → 删除确认。两键 busy 时都禁用。
                        let adjust = resolve_string("occurrence_adjust");
                        let delete = resolve_string("occurrence_delete");
                        if glass {
                            let busy = editor.busy;
                            let choice = ui
                                .add_enabled_ui(!busy, |ui| {
                                    let width = ui.available_width();
                                    crate::render::dialog_actions::show_glass_dialog_actions(
                                        ui,
                                        scheme,
                                        &DialogActionSpec {
                                            dismiss: Some(&adjust),
                                            third: None,
                                            confirm: &delete,
                                            destructive: true,
                                            third_destructive: false,
                                        },
                                        width,
                                        !busy,
                                    )
                                })
                                .inner;
                            match choice {
                                Some(DialogActionChoice::Dismiss) => actions.push(A::Adjust),
                                Some(DialogActionChoice::Confirm) => actions.push(A::Delete),
                                Some(DialogActionChoice::Third) | None => {}
                            }
                        } else {
                            if occurrence_tonal_button(
                                ui,
                                &adjust,
                                scheme.secondary_container,
                                scheme.on_secondary_container,
                                !editor.busy,
                                scheme.on_surface,
                            ) {
                                actions.push(A::Adjust);
                            }
                            if occurrence_tonal_button(
                                ui,
                                &delete,
                                scheme.error_container,
                                scheme.on_error_container,
                                !editor.busy,
                                scheme.on_surface,
                            ) {
                                actions.push(A::Delete);
                            }
                        }
                    } else {
                        // 表单态: 日期 + 节次(标准域滑杆/非常规文本框) + 自定义时间 + 地点。
                        if occurrence_date_card(ui, scheme, glass, editor.date, !editor.busy) {
                            editor.date_picker = Some(
                                crate::render::date_time_pickers::DatePickerState::from_value(
                                    &editor.date.format("%Y-%m-%d").to_string(),
                                    chrono::Local::now().date_naive(),
                                ),
                            );
                        }
                        if editor.standard_range {
                            // 标准区间卡: 双头滑杆替换两文本框(:176-205, 用户裁决「跟编辑节次完全对齐」)。
                            let (s, e) = editor.display_range();
                            let summary =
                                crate::screens::edit::occurrence_editor::node_summary(s, e);
                            let baseline = editor.ghost_baseline;
                            let max_std = editor.max_std;
                            int_range_slider(
                                ui,
                                scheme,
                                &summary,
                                (s, e),
                                (1, max_std),
                                baseline,
                                glass,
                                |ns, ne| {
                                    editor.set_slider_values(ns, ne);
                                },
                            );
                        } else {
                            occurrence_field_pair(
                                ui,
                                scheme,
                                !editor.busy,
                                [
                                    ("occurrence_node", &mut editor.node),
                                    ("occurrence_step", &mut editor.step),
                                ],
                            );
                        }
                        if occurrence_check_row(
                            ui,
                            scheme,
                            glass,
                            editor.custom,
                            !editor.busy,
                            &resolve_string("occurrence_custom_time"),
                        ) {
                            editor.set_custom(!editor.custom);
                        }
                        if editor.custom {
                            // G07-011 核对: OccurrenceEditor.kt:223-225 起止是带标签的裸 TextField
                            // (非 TimePickerField), 桌面只补标签, 不接表盘弹窗(以安卓源码为准)。
                            occurrence_field_pair(
                                ui,
                                scheme,
                                !editor.busy,
                                [
                                    ("occurrence_start", &mut editor.start),
                                    ("occurrence_end", &mut editor.end),
                                ],
                            );
                        }
                        {
                            let room_label = resolve_string("course_room");
                            crate::render::filled_text_field::filled_text_field(
                                ui,
                                scheme,
                                &mut editor.room,
                                crate::render::filled_text_field::FilledTextFieldOptions {
                                    label: Some(&room_label),
                                    enabled: !editor.busy,
                                    id_salt: Some("occurrence_room"),
                                    ..Default::default()
                                },
                            );
                        }
                        let save_text = resolve_string(if editor.busy {
                            "occurrence_busy"
                        } else {
                            "occurrence_save"
                        });
                        let save = if glass {
                            let width = ui.available_width();
                            crate::render::dialog_actions::show_glass_dialog_actions(
                                ui,
                                scheme,
                                &DialogActionSpec {
                                    dismiss: None,
                                    third: None,
                                    confirm: &save_text,
                                    destructive: false,
                                    third_destructive: false,
                                },
                                width,
                                !editor.busy,
                            ) == Some(DialogActionChoice::Confirm)
                        } else {
                            occurrence_tonal_button(
                                ui,
                                &save_text,
                                scheme.primary,
                                scheme.on_primary,
                                !editor.busy,
                                scheme.on_surface,
                            )
                        };
                        if save {
                            actions.push(A::Save);
                        }
                    }
                    if let Some(err) = &editor.error {
                        let mut format = text_format(TypeToken::BodyLarge);
                        format.color = scheme.error;
                        ui.label(egui::text::LayoutJob::single_section(err.clone(), format));
                    }
                    ui.add_space(16.0);
                });
        },
    );
    // 点遮罩、Esc、下拉都等同安卓 onDismissRequest: 忙时不关; 日期弹窗开着时只关日期弹窗。
    if sheet.dismissed && !editor.busy && !picker_was_open {
        actions.push(A::Dismiss);
    }
    if let Some(mut state) = editor.date_picker.take() {
        use crate::render::date_time_pickers::{show_date_picker_modal, DatePickerOutcome};
        let picker_theme = theme.unwrap_or(crate::render::dialog_shell::DialogTheme {
            style: if glass {
                crate::shell::nav::UiStyle::LiquidGlass
            } else {
                crate::shell::nav::UiStyle::Classic
            },
            dark,
            tier,
        });
        let original = editor.occurrence.display_date;
        let table = &editor.table;
        let outcome = show_date_picker_modal(
            &ctx,
            scheme,
            &mut state,
            picker_theme,
            egui::Id::unique("occurrence_date_picker"),
            &|date| {
                date == original
                    || sleepy_core::date_utils::semester_status(
                        &table.start_date,
                        table.max_week,
                        date,
                    ) == sleepy_core::date_utils::SemesterStatus::InRange
            },
        );
        match outcome {
            DatePickerOutcome::Confirm(text) => {
                if let Ok(date) = chrono::NaiveDate::parse_from_str(&text, "%Y-%m-%d") {
                    actions.push(A::SetDate(date));
                }
            }
            DatePickerOutcome::Cancel => {}
            DatePickerOutcome::None => editor.date_picker = Some(state),
        }
    }
    crate::render::dialog_shell::set_self_closing_dialog_open(&ctx, !actions.contains(&A::Dismiss));
    actions
}

#[cfg(test)]
mod tile_grid_spacing_tests {
    use super::*;
    use egui::{Context, RawInput};

    fn ctx() -> Context {
        let c = Context::default();
        crate::theme::fonts::install_fonts(&c);
        c
    }

    /// 挑出 tile_grid 画的格子底色矩形: 高度恰等于 cell_height(40), 与卡片/
    /// 分区卡这些大得多的背景矩形区分开。按行(top)再按列(left)排序, 对应
    /// cells 的扁平下标顺序。
    fn cell_rects(out: &egui::FullOutput) -> Vec<egui::Rect> {
        let mut rects: Vec<egui::Rect> = out
            .shapes
            .iter()
            .filter_map(|cl| match &cl.shape {
                egui::Shape::Rect(r) if (r.rect.height() - 40.0).abs() < 0.5 => Some(r.rect),
                _ => None,
            })
            .collect();
        rects.sort_by(|a, b| {
            a.top()
                .partial_cmp(&b.top())
                .unwrap()
                .then(a.left().partial_cmp(&b.left()).unwrap())
        });
        rects
    }

    /// 回归锁: tile_grid 内的 item_spacing 不再和显式 column_gap/row_gap 叠加
    /// (曾经两者相加会让一行比可用宽度宽出 column_gap*(columns-1))。
    #[test]
    fn week_tile_grid_360_width_seven_columns_matches_explicit_gaps() {
        let c = ctx();
        let scheme = crate::theme::palette::light_scheme();
        let cells: Vec<Option<(bool, String)>> = (1..=14)
            .map(|week| Some((false, week.to_string())))
            .collect();
        let column_gap = 6.0_f32;
        let row_gap = 8.0_f32;
        let input = RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(360.0, 400.0),
            )),
            ..Default::default()
        };
        // run_ui 给的 Ui 覆盖整个 content_rect, 无内边距; 先空画两帧暖身,
        // 再取形状验证几何。
        let mut warm = c.run_ui(input.clone(), |ui| {
            tile_grid(ui, &scheme, &cells, 7, column_gap, row_gap, 40.0);
        });
        warm.textures_delta.clear();
        let mut out = c.run_ui(input, |ui| {
            tile_grid(ui, &scheme, &cells, 7, column_gap, row_gap, 40.0);
        });
        out.textures_delta.clear();
        let rects = cell_rects(&out);
        assert_eq!(rects.len(), 14, "两行七列应画 14 个格: {}", rects.len());
        let first_row = &rects[0..7];
        let second_row = &rects[7..14];
        // 最右一格的右边 == 内容区右边(360), 误差 0.5 以内。
        assert!(
            (first_row[6].right() - 360.0).abs() < 0.5,
            "最右格右边应贴内容区右边: {}",
            first_row[6].right()
        );
        // 相邻两格间距 == column_gap。
        for pair in first_row.windows(2) {
            let gap = pair[1].left() - pair[0].right();
            assert!(
                (gap - column_gap).abs() < 0.5,
                "相邻格间距应等于 column_gap({column_gap}): {gap}"
            );
        }
        // 相邻两行间距 == row_gap。
        let row_vgap = second_row[0].top() - first_row[0].bottom();
        assert!(
            (row_vgap - row_gap).abs() < 0.5,
            "相邻行间距应等于 row_gap({row_gap}): {row_vgap}"
        );
    }
}

#[cfg(test)]
mod range_thumb_x_tests {
    use super::*;

    /// 首尾档位分别落在 左边+2 和 右边-2(右边 = 左边 + track_width)。
    #[test]
    fn endpoints_land_on_track_edges() {
        let left = 20.0_f32;
        let full_width = 300.0_f32;
        let track_width = full_width - 4.0;
        let min = 1;
        let max = 16;
        let start_x = range_thumb_x(left, track_width, min, max, min);
        let end_x = range_thumb_x(left, track_width, min, max, max);
        assert!(
            (start_x - (left + 2.0)).abs() < 0.01,
            "起点档位应落在左边+2: {start_x}"
        );
        assert!(
            (end_x - (left + full_width - 2.0)).abs() < 0.01,
            "终点档位应落在右边-2: {end_x}"
        );
    }
}

#[cfg(test)]
mod glass_slider_geometry_tests {
    use super::*;

    #[test]
    fn m198_range_thumb_material_follows_real_press_drag_release_and_fixed_time() {
        use crate::render::dialog_shell::{with_dialog_theme, DialogTheme};
        use egui::{Event, Modifiers, PointerButton};
        let ctx = egui::Context::default();
        crate::theme::fonts::install_fonts(&ctx);
        ctx.all_styles_mut(|style| style.animation_time = 0.2);
        let scheme = crate::theme::palette::light_scheme();
        let mut value = (2, 8);
        let mut frame = |time, events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(400.0, 240.0),
                    )),
                    time: Some(time),
                    events,
                    ..Default::default()
                },
                |ui| {
                    with_dialog_theme(
                        &ui.ctx().clone(),
                        DialogTheme {
                            style: crate::shell::nav::UiStyle::LiquidGlass,
                            dark: false,
                            tier: Some(sleepy_glass::pipeline::decide::PipelineTier::Full),
                        },
                        || {
                            int_range_slider(
                                ui,
                                &scheme,
                                "range",
                                value,
                                (1, 10),
                                None,
                                true,
                                |start, end| value = (start, end),
                            );
                        },
                    );
                },
            );
            output.textures_delta.clear();
            output
        };
        let rest = frame(0.0, vec![]);
        let thumb = rest
            .shapes
            .iter()
            .find_map(|entry| match &entry.shape {
                egui::Shape::Rect(rect) if rect.fill == Color32::WHITE => Some(rect.rect),
                _ => None,
            })
            .unwrap();
        let pos = thumb.center();
        let count = |output: &egui::FullOutput| {
            output
                .shapes
                .iter()
                .filter(|entry| matches!(entry.shape, egui::Shape::Callback(_)))
                .count()
        };
        assert_eq!(count(&rest), 0);
        let button = |pressed, pos| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::default(),
        };
        let _ = frame(0.1, vec![Event::PointerMoved(pos), button(true, pos)]);
        let moved = pos + egui::vec2(25.0, 0.0);
        let middle = frame(0.2, vec![Event::PointerMoved(moved)]);
        assert_eq!(count(&middle), 1);
        let held = frame(0.4, vec![]);
        assert_eq!(count(&held), 1);
        let release = frame(0.5, vec![button(false, moved)]);
        assert_eq!(count(&release), 1);
        let end = frame(0.9, vec![]);
        assert_eq!(count(&end), 0);
        assert!(value.0 > 2);
        assert_eq!(value.1, 8);
    }

    /// 两端档位分别落在 左边+inset 和 右边-inset(右边 = 左边 + width)。
    #[test]
    fn glass_thumb_x_endpoints_land_on_inset_edges() {
        let left = 10.0_f32;
        let width = 280.0_f32;
        let inset = GLASS_THUMB_INSET;
        let min = 1;
        let max = 20;
        let start_x = glass_thumb_x(left, width, inset, min, max, min);
        let end_x = glass_thumb_x(left, width, inset, min, max, max);
        assert!(
            (start_x - (left + inset)).abs() < 0.01,
            "起点档位应落在左边+inset: {start_x}"
        );
        assert!(
            (end_x - (left + width - inset)).abs() < 0.01,
            "终点档位应落在右边-inset: {end_x}"
        );
    }

    /// 延伸量在距离 0 时等于 inset, 距离>=8 时为 0(smoothstep 收尾)。
    #[test]
    fn glass_track_extend_bounds() {
        let inset = GLASS_THUMB_INSET;
        assert!(
            (glass_track_extend(0.0, inset) - inset).abs() < 0.01,
            "距离为0时延伸量应等于 inset"
        );
        assert!(
            glass_track_extend(8.0, inset).abs() < 0.01,
            "距离>=8时延伸量应为0"
        );
        assert!(
            glass_track_extend(20.0, inset).abs() < 0.01,
            "距离远大于8时延伸量应为0"
        );
    }

    /// 宽度不足时减少刻度数量, 但两端(比例 0 和 1)必须保留。
    #[test]
    fn glass_tick_ratios_shrinks_but_keeps_both_ends() {
        let inset = GLASS_THUMB_INSET;
        // 档位总数 20, 但给一个很窄的宽度, capacity 远小于 requested。
        let narrow = glass_tick_ratios(20, 60.0, inset);
        assert!(
            narrow.len() < 20,
            "窄宽度下刻度数量应少于档位总数: {}",
            narrow.len()
        );
        assert!(
            (narrow.first().copied().unwrap_or(-1.0) - 0.0).abs() < 1e-6,
            "首个刻度比例应为0: {narrow:?}"
        );
        assert!(
            (narrow.last().copied().unwrap_or(-1.0) - 1.0).abs() < 1e-6,
            "末个刻度比例应为1: {narrow:?}"
        );
    }
}
