//! 课程编辑批 render 面: AddCourseScreen / OccurrenceEditor / 删表确认对话框绘制。
//! 本层只做像素折算与控件绘制; 决策一律消费 screens/edit 已锁模型,
//! 禁重写判定/文案/顺序逻辑。文案单点 = render::strings(禁裸键)。
//! 视觉/金像归 CI(本机禁 GUI/GPU 执行)。

use egui::Ui;

use crate::render::strings::resolve_string;
use crate::theme::palette::WakeUpColorScheme;
use crate::screens::edit::course_editor::CourseEditor;
use crate::screens::edit::save_dialogs::Question;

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
}

fn fill(key: &str, args: &[&str]) -> String {
    let mut s = resolve_string(key);
    for (i, a) in args.iter().enumerate() {
        let n = i + 1;
        s = s.replace(&format!("%{n}$s"), a).replace(&format!("%{n}$d"), a);
    }
    s
}

/// 保存管线对话框(destinations/冲突审批/删除确认): 标题+消息+确认/返回/第三键。
/// DialogActionButtons 顺序: 确认在前, 返回修改, 第三键在后。
pub fn show_save_dialog(ui: &mut Ui, scheme: &WakeUpColorScheme, q: &Question) -> Option<CourseEditAction> {
    let mut action = None;
    egui::Window::new(&q.title)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .show(ui.ctx(), |ui| {
            ui.colored_label(scheme.on_surface_variant, &q.message);
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                let confirm_color = if q.destructive { scheme.error } else { scheme.primary };
                if ui.add(egui::Button::new(q.choices.first().cloned().unwrap_or_default()).fill(confirm_color)).clicked() {
                    action = Some(CourseEditAction::DialogAnswer(Some(0)));
                }
                if ui.button(resolve_string("conflict_detail_go_back")).clicked() {
                    action = Some(CourseEditAction::DialogAnswer(None));
                }
                if let Some(third) = q.choices.get(1) {
                    if ui.button(third).clicked() {
                        action = Some(CourseEditAction::DialogAnswer(Some(1)));
                    }
                }
            });
        });
    action
}

/// 删表确认对话框: 文案消费 tables::table_delete_message(禁重写)。
pub enum DeleteTableAnswer {
    Confirm,
    Cancel,
    None,
}

pub fn show_delete_table_confirm(ui: &mut Ui, scheme: &WakeUpColorScheme, message: &str) -> DeleteTableAnswer {
    let mut answer = DeleteTableAnswer::None;
    egui::Window::new(resolve_string("confirm_delete"))
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .show(ui.ctx(), |ui| {
            ui.colored_label(scheme.on_surface_variant, message);
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                if ui.add(egui::Button::new(resolve_string("delete")).fill(scheme.error)).clicked() {
                    answer = DeleteTableAnswer::Confirm;
                }
                if ui.button(resolve_string("cancel")).clicked() {
                    answer = DeleteTableAnswer::Cancel;
                }
            });
        });
    answer
}

/// 课程编辑页(完整编辑/简版表单二态由 editor.show_full_editor 决定)。
/// 文本字段直接绑定 editor 状态; 按钮回传动作。
pub fn show_course_editor(
    ui: &mut Ui, scheme: &WakeUpColorScheme, editor: &mut CourseEditor,
    can_save: bool, same_name: bool, simple_summary: &str,
) -> Vec<CourseEditAction> {
    let mut actions = Vec::new();
    let title_key = if editor.editing_course.is_some() { "edit_course" } else { "create_course" };
    if !editor.show_full_editor {
        // 简版表单(SingleOccurrenceCourseForm): 标题/摘要/课名/别名/老师/地点/备注 + 保存/更多。
        ui.heading(resolve_string("occurrence_add_title"));
        ui.colored_label(scheme.on_surface_variant, simple_summary);
        field(ui, "course_name_required", &mut editor.course_name);
        if same_name {
            actions.extend(show_same_name_prompt(ui, scheme));
        }
        field(ui, "course_alias", &mut editor.course_alias);
        if let Some(b) = editor.blocks.first_mut() {
            field(ui, "course_teacher", &mut b.teacher);
            field(ui, "course_room", &mut b.room);
            field(ui, "course_note", &mut b.note);
        }
        if ui.add_enabled(can_save && !editor.saving, egui::Button::new(resolve_string("save_course"))).clicked() {
            actions.push(CourseEditAction::Save);
        }
        if ui.button(resolve_string("occurrence_add_more")).clicked() {
            actions.push(CourseEditAction::ShowMore);
        }
        return actions;
    }
    ui.heading(resolve_string(title_key));
    // 校验卡(收起也可见, 前 4 条 + 剩余计数)。
    if !editor.validation_issues.is_empty() {
        egui::Frame::new().fill(scheme.error_container).inner_margin(egui::Margin::same(14)).show(ui, |ui| {
            ui.colored_label(scheme.on_error_container, resolve_string("fix_issues_first"));
            for issue in editor.validation_issues.iter().take(4) {
                ui.colored_label(scheme.on_error_container, format!("• {}", issue.message));
            }
            if editor.validation_issues.len() > 4 {
                ui.colored_label(
                    scheme.on_error_container,
                    fill("more_unexpanded", &[&(editor.validation_issues.len() - 4).to_string()]),
                );
            }
        });
    }
    // 基础信息卡。
    section(ui, scheme, "course_basic_info", "course_basic_info_sub", |ui| {
        field(ui, "course_name_required", &mut editor.course_name);
        if same_name {
            actions.extend(show_same_name_prompt(ui, scheme));
        }
        field(ui, "course_alias", &mut editor.course_alias);
        // 组色节: 色块 + hex/自动 + 改组色/恢复默认。
        let source = editor.group_source_color_hex();
        let has_custom = crate::theme::course_color::has_custom_color_hex(&source);
        ui.horizontal(|ui| {
            ui.label(resolve_string("course_group_color"));
            ui.label(if has_custom { source.clone() } else { resolve_string("color_group_auto") });
            if has_custom && ui.button(resolve_string("reset_group_color")).clicked() {
                actions.push(CourseEditAction::ResetGroupColor);
            }
            if ui.button(resolve_string("change_group_color")).clicked() {
                actions.push(CourseEditAction::PickGroupColor("#FF6750A4".into()));
            }
        });
    });
    // 周次范围卡。
    section(ui, scheme, "week_range", "week_range_sub", |ui| {
        let summary = if editor.start_week == editor.end_week {
            fill("slot_summary_week_single", &[&editor.start_week.to_string()])
        } else {
            fill("slot_summary_week_range", &[&editor.start_week.to_string(), &editor.end_week.to_string()])
        };
        ui.label(summary);
        if ui.button(resolve_string("apply_to_all_slots")).clicked() {
            actions.push(CourseEditAction::ApplyWeeksToAll);
        }
    });
    // 时段卡。
    ui.label(resolve_string("meeting_slots"));
    ui.colored_label(scheme.on_surface_variant, resolve_string("meeting_slots_sub"));
    let ids: Vec<i32> = editor.blocks.iter().map(|b| b.id).collect();
    let can_remove = editor.can_remove();
    for (index, block) in editor.blocks.iter_mut().enumerate() {
        let id = block.id;
        let title = fill("slot_n", &[&(index + 1).to_string()]);
        let issues: Vec<String> = editor.validation_issues.iter()
            .filter(|i| i.block_id == Some(id)).map(|i| i.message.clone()).collect();
        let fill_color = if issues.is_empty() { scheme.surface_container_high } else { scheme.error_container };
        egui::Frame::new().fill(fill_color).inner_margin(egui::Margin::same(14)).show(ui, |ui| {
            // 卡头顺序不变量: 标题+摘要 [删除叉] [折叠箭头]。
            ui.horizontal(|ui| {
                if ui.selectable_label(false, &title).clicked() {
                    actions.push(CourseEditAction::ToggleBlock(id));
                }
                if can_remove && ui.button("✕").clicked() {
                    actions.push(CourseEditAction::RemoveBlock(id));
                }
                if ui.button(if block.expanded { "▴" } else { "▾" }).clicked() {
                    actions.push(CourseEditAction::ToggleBlock(id));
                }
            });
            if block.expanded {
                ui.horizontal(|ui| {
                    for day in 1..=7 {
                        let selected = block.days.contains(&day);
                        let label = crate::screens::today::model::localized_day(day, &crate::screens::today::model::DAY_NAMES);
                        if ui.selectable_label(selected, label).clicked() {
                            if selected { block.days.retain(|d| *d != day); } else { block.days.push(day); }
                        }
                    }
                });
                field(ui, "course_teacher", &mut block.teacher);
                field(ui, "course_room", &mut block.room);
                field(ui, "course_note", &mut block.note);
            }
            for issue in &issues {
                ui.colored_label(scheme.error, issue);
            }
        });
    }
    let _ = ids;
    if ui.button(resolve_string("add_slot")).clicked() {
        actions.push(CourseEditAction::AddSlot);
    }
    let save_label = if editor.editing_course.is_some() { "save_course" } else { "create_course_btn" };
    if ui.add_enabled(can_save && !editor.saving, egui::Button::new(resolve_string(save_label))).clicked() {
        actions.push(CourseEditAction::Save);
    }
    if editor.editing_course.is_some() && ui.button(resolve_string("delete_course")).clicked() {
        actions.push(CourseEditAction::DeleteCourse);
    }
    // 删除课程确认弹窗。
    if editor.delete_confirm {
        let name = editor.editing_course.as_ref().map(|c| c.course_name.clone()).unwrap_or_default();
        egui::Window::new(resolve_string("confirm_delete"))
            .collapsible(false).resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ui.ctx(), |ui| {
                ui.colored_label(scheme.on_surface_variant, fill("delete_course_confirm", &[&name]));
                ui.horizontal(|ui| {
                    if ui.add(egui::Button::new(resolve_string("delete")).fill(scheme.error)).clicked() {
                        actions.push(CourseEditAction::ConfirmDeleteCourse);
                    }
                    if ui.button(resolve_string("cancel")).clicked() {
                        actions.push(CourseEditAction::CancelDeleteCourse);
                    }
                });
            });
    }
    // 改组色确认弹窗。
    if let Some(hex) = editor.pending_group_color_hex.clone() {
        egui::Window::new(resolve_string("group_color_confirm_title"))
            .collapsible(false).resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ui.ctx(), |ui| {
                ui.label(&hex);
                ui.colored_label(scheme.on_surface_variant, resolve_string("group_color_confirm_msg"));
                ui.horizontal(|ui| {
                    if ui.button(resolve_string("action_confirm")).clicked() {
                        actions.push(CourseEditAction::ConfirmGroupColor);
                    }
                    if ui.button(resolve_string("cancel")).clicked() {
                        actions.push(CourseEditAction::CancelGroupColor);
                    }
                });
            });
    }
    actions
}

/// 同名课程提示(单段红字 + 改名在前/修改在后)。
fn show_same_name_prompt(ui: &mut Ui, scheme: &WakeUpColorScheme) -> Vec<CourseEditAction> {
    let mut actions = Vec::new();
    ui.colored_label(scheme.error, resolve_string("course_name_exists"));
    ui.horizontal(|ui| {
        if ui.button(resolve_string("course_name_rename")).clicked() {
            actions.push(CourseEditAction::Rename);
        }
        if ui.button(resolve_string("course_name_modify_existing")).clicked() {
            actions.push(CourseEditAction::ModifyExisting);
        }
    });
    actions
}

fn section(ui: &mut Ui, scheme: &WakeUpColorScheme, title: &str, sub: &str, content: impl FnOnce(&mut Ui)) {
    egui::Frame::new().fill(scheme.surface_container).inner_margin(egui::Margin::same(16)).show(ui, |ui| {
        ui.label(resolve_string(title));
        ui.colored_label(scheme.on_surface_variant, resolve_string(sub));
        ui.add_space(8.0);
        content(ui);
    });
}

fn field(ui: &mut Ui, label_key: &str, value: &mut String) {
    ui.label(resolve_string(label_key));
    ui.add(egui::TextEdit::singleline(value));
}