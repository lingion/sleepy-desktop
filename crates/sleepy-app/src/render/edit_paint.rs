//! 课程编辑批 render 面: AddCourseScreen / OccurrenceEditor / 删表确认对话框绘制。
//! 本层只做像素折算与控件绘制; 决策一律消费 screens/edit 已锁模型,
//! 禁重写判定/文案/顺序逻辑。文案单点 = render::strings(禁裸键)。
//! 视觉/金像归 CI(本机禁 GUI/GPU 执行)。

use egui::Ui;

use crate::render::strings::resolve_string;
use crate::screens::edit::course_editor::CourseEditor;
use crate::screens::edit::save_dialogs::Question;
use crate::theme::metrics::REGULAR_BUTTON_HEIGHT_DP;
use crate::theme::palette::WakeUpColorScheme;
use crate::theme::shape::{corner_radius, ShapeToken};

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

/// 保存管线对话框(destinations/冲突审批/删除确认): 标题+消息+确认/返回/第三键。
/// DialogActionButtons 顺序: 确认在前, 返回修改, 第三键在后。
pub fn show_save_dialog(
    ui: &mut Ui,
    scheme: &WakeUpColorScheme,
    q: &Question,
) -> Option<CourseEditAction> {
    let mut action = None;
    egui::Window::new(&q.title)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .show(ui.ctx(), |ui| {
            ui.colored_label(scheme.on_surface_variant, &q.message);
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                let confirm_color = if q.destructive {
                    scheme.error
                } else {
                    scheme.primary
                };
                if ui
                    .add(
                        egui::Button::new(q.choices.first().cloned().unwrap_or_default())
                            .fill(confirm_color),
                    )
                    .clicked()
                {
                    action = Some(CourseEditAction::DialogAnswer(Some(0)));
                }
                if ui
                    .button(resolve_string("conflict_detail_go_back"))
                    .clicked()
                {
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

/// DialogActionButtons 色块按钮(本文件内复用, block_button.kt 对照):
/// 固定高 regularHeight(48)、圆角 Large, 文字色随 content 传入。
fn dialog_action_button(
    ui: &mut Ui,
    label: &str,
    container: egui::Color32,
    content: egui::Color32,
) -> bool {
    ui.add(
        egui::Button::new(egui::RichText::new(label).color(content))
            .fill(container)
            .corner_radius(corner_radius(ShapeToken::Large))
            .min_size(egui::vec2(0.0, REGULAR_BUTTON_HEIGHT_DP)),
    )
    .clicked()
}

pub fn show_delete_table_confirm(
    ui: &mut Ui,
    scheme: &WakeUpColorScheme,
    message: &str,
) -> DeleteTableAnswer {
    let mut answer = DeleteTableAnswer::None;
    egui::Window::new(resolve_string("edit_table_delete_confirm"))
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .show(ui.ctx(), |ui| {
            ui.colored_label(scheme.on_surface_variant, message);
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                // DialogActionButtons 横排顺序: dismiss(取消)在前, confirm 在后;
                // destructive=true → confirm 键 errorContainer/on_error_container。
                if dialog_action_button(
                    ui,
                    &resolve_string("cancel"),
                    scheme.secondary_container,
                    scheme.on_secondary_container,
                ) {
                    answer = DeleteTableAnswer::Cancel;
                }
                if dialog_action_button(
                    ui,
                    &resolve_string("delete"),
                    scheme.error_container,
                    scheme.on_error_container,
                ) {
                    answer = DeleteTableAnswer::Confirm;
                }
            });
        });
    answer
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
) -> Vec<CourseEditAction> {
    let mut actions = Vec::new();
    let title_key = if editor.editing_course.is_some() {
        "edit_course"
    } else {
        "create_course"
    };
    if !editor.show_full_editor {
        // 简版表单(SingleOccurrenceCourseForm): 标题/摘要/课名/别名/老师/地点/备注 + 保存/更多。
        ui.heading(resolve_string("occurrence_add_title"));
        ui.colored_label(scheme.on_surface_variant, simple_summary);
        field(ui, scheme, "course_name_required", &mut editor.course_name);
        if same_name {
            actions.extend(show_same_name_prompt(ui, scheme));
        }
        field(ui, scheme, "course_alias", &mut editor.course_alias);
        if let Some(b) = editor.blocks.first_mut() {
            field(ui, scheme, "course_teacher", &mut b.teacher);
            field(ui, scheme, "course_room", &mut b.room);
            field(ui, scheme, "course_note", &mut b.note);
        }
        if ui
            .add_enabled(
                can_save && !editor.saving,
                egui::Button::new(resolve_string("save_course")),
            )
            .clicked()
        {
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
        egui::Frame::new()
            .fill(scheme.error_container)
            .inner_margin(egui::Margin::same(14))
            .show(ui, |ui| {
                ui.colored_label(
                    scheme.on_error_container,
                    resolve_string("fix_issues_first"),
                );
                for issue in editor.validation_issues.iter().take(4) {
                    ui.colored_label(scheme.on_error_container, format!("• {}", issue.message));
                }
                if editor.validation_issues.len() > 4 {
                    ui.colored_label(
                        scheme.on_error_container,
                        fill(
                            "more_unexpanded",
                            &[&(editor.validation_issues.len() - 4).to_string()],
                        ),
                    );
                }
            });
    }
    // 基础信息卡。
    section(
        ui,
        scheme,
        "course_basic_info",
        "course_basic_info_sub",
        |ui| {
            field(ui, scheme, "course_name_required", &mut editor.course_name);
            if same_name {
                actions.extend(show_same_name_prompt(ui, scheme));
            }
            field(ui, scheme, "course_alias", &mut editor.course_alias);
            // 组色节: 色块 + hex/自动 + 改组色/恢复默认。
            let source = editor.group_source_color_hex();
            let has_custom = crate::theme::course_color::has_custom_color_hex(&source);
            ui.horizontal(|ui| {
                ui.label(resolve_string("course_group_color"));
                ui.label(if has_custom {
                    source.clone()
                } else {
                    resolve_string("color_group_auto")
                });
                if has_custom && ui.button(resolve_string("reset_group_color")).clicked() {
                    actions.push(CourseEditAction::ResetGroupColor);
                }
                if ui.button(resolve_string("change_group_color")).clicked() {
                    // 修复轮 1 P1: 基线 :581-589 先 ColorPickerDialog 再全组确认, 禁直落常量。
                    actions.push(CourseEditAction::OpenGroupPicker);
                }
            });
        },
    );
    // 周次范围卡。
    section(ui, scheme, "week_range", "week_range_sub", |ui| {
        let summary = if editor.start_week == editor.end_week {
            fill(
                "slot_summary_week_single",
                &[&editor.start_week.to_string()],
            )
        } else {
            fill(
                "slot_summary_week_range",
                &[&editor.start_week.to_string(), &editor.end_week.to_string()],
            )
        };
        ui.label(summary);
        if ui.button(resolve_string("apply_to_all_slots")).clicked() {
            actions.push(CourseEditAction::ApplyWeeksToAll);
        }
    });
    // 时段卡。生效时间表 = 课表 timeJson + 暂存新建槽位 + 槽位时间编辑(:315-323)。
    let time_json = editor.effective_time_json(Some(base_time_json));
    let max_std = sleepy_core::time_table::max_standard_node(&time_json);
    let candidates = sleepy_core::time_table::edge_candidates(&time_json);
    let source_hex = editor.group_source_color_hex();
    ui.label(resolve_string("meeting_slots"));
    ui.colored_label(
        scheme.on_surface_variant,
        resolve_string("meeting_slots_sub"),
    );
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
        egui::Frame::new()
            .fill(fill_color)
            .inner_margin(egui::Margin::same(14))
            .show(ui, |ui| {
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
                            let label = crate::screens::today::model::localized_day(
                                day,
                                &crate::screens::today::model::DAY_NAMES,
                            );
                            if ui.selectable_label(selected, label).clicked() {
                                if selected {
                                    block.days.retain(|d| *d != day);
                                } else {
                                    block.days.push(day);
                                }
                            }
                        }
                    });
                    // ---- 修复轮 1 接线: 逐卡节次双头滑杆(MeetingBlockEditor :1518-1549) ----
                    // 标准卡才渲染滑杆; 非常规节次卡走槽位选择。
                    if !block.is_irregular_node {
                        let (node_start, node_end) =
                            crate::screens::edit::occurrence_editor::slider_display(
                                block.start_node,
                                block.step,
                                max_std,
                            );
                        ui.label(crate::screens::edit::occurrence_editor::node_summary(
                            node_start, node_end,
                        ));
                        range_drag(ui, node_start, node_end, 1, max_std, |s, e| {
                            actions.push(CourseEditAction::BlockNodeSlider(id, s, e));
                        });
                        // 幽灵基线: 两值皆非 null 才有(新卡 null → 无幽灵)。
                        if let (Some(i0), Some(i1)) = (block.initial_start_node, block.initial_step)
                        {
                            let ghost =
                                crate::screens::edit::occurrence_editor::range_ghost_visible(
                                    (node_start, node_end),
                                    Some((i0, i0 + i1 - 1)),
                                );
                            if ghost {
                                ui.colored_label(scheme.on_surface_variant, "◌ 原位置");
                            }
                        }
                    }
                    // ---- 非常规选项折叠栏(:1761-1968): 栏头摘要消费已锁 irregular_options_summary ----
                    let summary = crate::screens::edit::meeting_block::irregular_options_summary(
                        block.is_irregular_node,
                        block.is_irregular_time,
                        &block.start_time,
                        &block.end_time,
                        &resolve_string("irregular_node_switch"),
                        &if block.selected_edge_node != 0 {
                            fill("edge_node_label", &[&block.selected_edge_node.to_string()])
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
                    if ui
                        .button(format!(
                            "{} {sub}",
                            if block.irregular_options_expanded {
                                "▴"
                            } else {
                                "▾"
                            }
                        ))
                        .clicked()
                    {
                        block.irregular_options_expanded = !block.irregular_options_expanded;
                        actions.push(CourseEditAction::ToggleIrregularOptions(id));
                    }
                    if block.irregular_options_expanded {
                        ui.horizontal(|ui| {
                            ui.label(resolve_string("irregular_node_switch"));
                            let mut node_on = block.is_irregular_node;
                            if ui.checkbox(&mut node_on, "").changed() {
                                actions.push(CourseEditAction::ToggleIrregularNode(id, node_on));
                            }
                        });
                        ui.colored_label(
                            scheme.on_surface_variant,
                            resolve_string("irregular_node_switch_sub"),
                        );
                        if block.is_irregular_node {
                            let candidates = &candidates;
                            if let Some(selected) = candidates
                                .iter()
                                .find(|c| c.node == block.selected_edge_node && c.exists)
                            {
                                ui.label(fill(
                                    "edge_node_range",
                                    &[&selected.node.to_string(), &selected.start, &selected.end],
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
                        ui.horizontal(|ui| {
                            ui.label(resolve_string("irregular_time_switch"));
                            let mut time_on = block.is_irregular_time;
                            if ui.checkbox(&mut time_on, "").changed() {
                                actions.push(CourseEditAction::ToggleIrregularTime(id, time_on));
                            }
                        });
                        ui.colored_label(
                            scheme.on_surface_variant,
                            resolve_string("irregular_time_switch_sub"),
                        );
                        if block.is_irregular_time {
                            ui.horizontal(|ui| {
                                // B04/G07-011 接线: 起止时间改走 TimePickerField(弹 24h 表盘)。
                                crate::render::time_picker_field::time_field_with_dialog(
                                    ui,
                                    scheme,
                                    egui::Id::unique(("block_start_time", id)),
                                    &mut block.start_time,
                                    &resolve_string("start_time"),
                                    60.0,
                                    false,
                                );
                                crate::render::time_picker_field::time_field_with_dialog(
                                    ui,
                                    scheme,
                                    egui::Id::unique(("block_end_time", id)),
                                    &mut block.end_time,
                                    &resolve_string("end_time"),
                                    60.0,
                                    false,
                                );
                            });
                            field(
                                ui,
                                scheme,
                                "irregular_duration_label",
                                &mut block.duration_text,
                            );
                        }
                    }
                    // ---- 每卡周次(:1566-1584): 按周次(3)时隐藏滑杆改多选 ----
                    if block.week_type != 3 {
                        let bw_start = block.start_week.clamp(1, max_week);
                        let bw_end = (block.end_week).clamp(bw_start, max_week);
                        ui.label(if bw_start == bw_end {
                            fill("slot_summary_week_single", &[&bw_start.to_string()])
                        } else {
                            fill(
                                "slot_summary_week_range",
                                &[&bw_start.to_string(), &bw_end.to_string()],
                            )
                        });
                        range_drag(ui, bw_start, bw_end, 1, max_week, |s, e| {
                            actions.push(CourseEditAction::BlockWeekSlider(id, s, e));
                        });
                        // 修复轮 2 P3: 周次幽灵基线 = 本卡打开页面时周次(:1580-1583
                        // initialStartWeek/initialEndWeek), 与节次滑杆同判据; 新卡 null 永不画。
                        if let (Some(i0), Some(i1)) =
                            (block.initial_start_week, block.initial_end_week)
                        {
                            if crate::screens::edit::occurrence_editor::range_ghost_visible(
                                (bw_start, bw_end),
                                Some((i0, i1)),
                            ) {
                                ui.colored_label(scheme.on_surface_variant, "◌ 原周次");
                            }
                        }
                    }
                    // 单双周 + 按周次 4 态(:1587-1604)。
                    ui.horizontal(|ui| {
                        for (ty, key) in [
                            (0, "week_every"),
                            (1, "week_odd"),
                            (2, "week_even"),
                            (3, "week_custom"),
                        ] {
                            if ui
                                .selectable_label(block.week_type == ty, resolve_string(key))
                                .clicked()
                            {
                                actions.push(CourseEditAction::SetWeekType(id, ty));
                            }
                        }
                    });
                    if block.week_type == 3 {
                        ui.label(fill(
                            "week_pick_summary",
                            &[&block
                                .selected_weeks
                                .iter()
                                .filter(|w| **w >= 1 && **w <= max_week)
                                .count()
                                .to_string()],
                        ));
                        ui.horizontal_wrapped(|ui| {
                            for week in 1..=max_week {
                                let selected = block.selected_weeks.contains(&week);
                                if ui.selectable_label(selected, week.to_string()).clicked() {
                                    actions.push(CourseEditAction::ToggleWeekOnBlock(id, week));
                                }
                            }
                        });
                    }
                    field(ui, scheme, "course_teacher", &mut block.teacher);
                    field(ui, scheme, "course_room", &mut block.room);
                    field(ui, scheme, "course_note", &mut block.note);
                    // ---- 每卡颜色三态(ColorSection :2200-2312) ----
                    ui.horizontal(|ui| {
                        ui.label(resolve_string("course_color"));
                        ui.label(resolve_string("color_custom_switch"));
                        let use_different =
                            block.color_mode != sleepy_core::model::course_color_mode::GROUP;
                        let mut diff_on = use_different;
                        if ui.checkbox(&mut diff_on, "").changed() {
                            let next = if diff_on {
                                sleepy_core::model::course_color_mode::AUTO
                            } else {
                                sleepy_core::model::course_color_mode::GROUP
                            };
                            actions.push(CourseEditAction::BlockColorMode(id, next));
                        }
                    });
                    if block.color_mode == sleepy_core::model::course_color_mode::GROUP {
                        ui.label(
                            if crate::theme::course_color::has_custom_color_hex(&source_hex) {
                                source_hex.clone()
                            } else {
                                resolve_string("color_group_auto")
                            },
                        );
                    } else {
                        ui.horizontal(|ui| {
                            if ui
                                .selectable_label(
                                    block.color_mode == sleepy_core::model::course_color_mode::AUTO,
                                    "自",
                                )
                                .clicked()
                            {
                                actions.push(CourseEditAction::BlockColorMode(
                                    id,
                                    sleepy_core::model::course_color_mode::AUTO,
                                ));
                            }
                            if ui.button("＋").clicked() {
                                actions.push(CourseEditAction::OpenBlockPicker(id));
                            }
                            if !block.color.is_empty() {
                                ui.label(&block.color);
                            }
                        });
                    }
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
    let save_label = if editor.editing_course.is_some() {
        "save_course"
    } else {
        "create_course_btn"
    };
    if ui
        .add_enabled(
            can_save && !editor.saving,
            egui::Button::new(resolve_string(save_label)),
        )
        .clicked()
    {
        actions.push(CourseEditAction::Save);
    }
    if editor.editing_course.is_some() && ui.button(resolve_string("delete_course")).clicked() {
        actions.push(CourseEditAction::DeleteCourse);
    }
    // 删除课程确认弹窗。
    if editor.delete_confirm {
        let name = editor
            .editing_course
            .as_ref()
            .map(|c| c.course_name.clone())
            .unwrap_or_default();
        egui::Window::new(resolve_string("confirm_delete"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ui.ctx(), |ui| {
                ui.colored_label(
                    scheme.on_surface_variant,
                    fill("delete_course_confirm", &[&name]),
                );
                ui.horizontal(|ui| {
                    if ui
                        .add(egui::Button::new(resolve_string("delete")).fill(scheme.error))
                        .clicked()
                    {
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
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ui.ctx(), |ui| {
                ui.label(&hex);
                ui.colored_label(
                    scheme.on_surface_variant,
                    resolve_string("group_color_confirm_msg"),
                );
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
    // 已有槽位显示默认时间, 新建候选点击进 NewEdgeSlotDialog。
    if let Some(block_id) = editor.edge_pick_target {
        let mut answer = None;
        egui::Window::new(resolve_string("irregular_node_pick"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ui.ctx(), |ui| {
                // 预留高度: 该弹窗用 egui::Window(带默认标题栏), 不是自定义
                // Frame, 口径换一套对应常量: Window 默认 window_margin 上下
                // 2*6=12(egui 0.38.0 style/spacing.rs:118) + 标题栏按钮分配
                // 高度取 TextStyle::Heading 字号 18pt(style/text_style.rs:240)
                // 的通常行高, 近似 18*1.25≈22(containers/window.rs:1355
                // heading_font_height, 与 icon_width=14 比较取较大者仍是
                // 该近似值) + 标题栏与正文、列表与取消按钮两条默认
                // item_spacing.y=4(style/spacing.rs:117) 共 8 + 取消按钮默认
                // interact_size.y=20, 合计 12+22+8+20=62。
                let scroll_limit = crate::render::scroll_limit::scroll_area_height_limit(
                    360.0,
                    ui.ctx().content_rect().height(),
                    62.0,
                );
                egui::ScrollArea::vertical()
                    .max_height(scroll_limit)
                    .min_scrolled_height(scroll_limit)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for c in &candidates {
                            let label = if c.exists {
                                fill("edge_node_range", &[&c.node.to_string(), &c.start, &c.end])
                            } else {
                                fill("irregular_node_new", &[&c.node.to_string()])
                            };
                            if ui.selectable_label(false, label).clicked() {
                                answer = Some(if c.exists {
                                    CourseEditAction::PickExistingEdge(c.node)
                                } else {
                                    CourseEditAction::OpenNewSlot(block_id, c.node)
                                });
                            }
                        }
                    });
                if ui.button(resolve_string("cancel")).clicked() {
                    answer = Some(CourseEditAction::CancelEdgePick);
                }
            });
        actions.extend(answer);
    }
    // 新建槽位对话框(NewEdgeSlotDialog :2038-2083): 起止时间两输入 + 添加。
    if let Some((block_id, candidate)) = editor.new_slot_target.as_mut() {
        let mut start = candidate.start.clone();
        let mut end = candidate.end.clone();
        let mut valid = true;
        egui::Window::new(fill(
            "irregular_node_new_title",
            &[&candidate.node.to_string()],
        ))
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .show(ui.ctx(), |ui| {
            ui.label(resolve_string("edge_insert_start_label"));
            ui.text_edit_singleline(&mut start);
            ui.label(resolve_string("edge_insert_end_label"));
            ui.text_edit_singleline(&mut end);
            valid = parse_ok(&start) && parse_ok(&end);
            if ui
                .add_enabled(valid, egui::Button::new(resolve_string("edge_insert_ok")))
                .clicked()
            {
                actions.push(CourseEditAction::ConfirmNewSlot(start.clone(), end.clone()));
                let _ = block_id;
            }
            if ui.button(resolve_string("cancel")).clicked() {
                actions.push(CourseEditAction::CancelNewSlot);
            }
        });
    }
    // 槽位默认时间编辑对话框(SlotEditDialog :2087-2134)。
    if let Some((node, start, end)) = editor.slot_edit_target.as_mut() {
        let mut valid = true;
        egui::Window::new(
            resolve_string("irregular_slot_edit_title").replace("%1$d", &node.to_string()),
        )
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .show(ui.ctx(), |ui| {
            ui.label(resolve_string("edge_insert_start_label"));
            ui.text_edit_singleline(start);
            ui.label(resolve_string("edge_insert_end_label"));
            ui.text_edit_singleline(end);
            valid = parse_ok(start) && parse_ok(end);
            if ui
                .add_enabled(valid, egui::Button::new(resolve_string("edge_insert_ok")))
                .clicked()
            {
                actions.push(CourseEditAction::ConfirmSlotEdit(
                    *node,
                    start.clone(),
                    end.clone(),
                ));
            }
            if ui.button(resolve_string("cancel")).clicked() {
                actions.push(CourseEditAction::CancelSlotEdit);
            }
        });
    }
    actions
}

fn parse_ok(v: &str) -> bool {
    crate::screens::edit::validation::parse_hm(v).is_some()
}

/// ColorPickerDialog 绘制(:54-152): SV 面板 + 色相滑条 + 预览/hex + 确定/取消。
pub fn show_color_picker(
    ui: &mut Ui,
    scheme: &WakeUpColorScheme,
    picker: &mut crate::screens::edit::color_picker::ColorPickerState,
    title: &str,
) -> Option<CourseEditAction> {
    let mut action = None;
    egui::Window::new(title)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .show(ui.ctx(), |ui| {
            // 内容列 spacedBy(12.dp)(:95)。
            ui.spacing_mut().item_spacing = egui::vec2(12.0, 12.0);
            // SV 面板: 横=饱和度, 纵=明度(背景=当前色相), height(200.dp)(:108)。
            let (w, h) = (260.0, 200.0);
            let (resp, painter) =
                ui.allocate_painter(egui::vec2(w, h), egui::Sense::click_and_drag());
            let rect = resp.rect;
            let base =
                crate::theme::custom::CustomSchemeDeriver::hsv_to_color(picker.hue, 1.0, 1.0);
            let n = 16;
            for i in 0..n {
                for j in 0..n {
                    let s = (i as f32 + 0.5) / n as f32;
                    let v = 1.0 - (j as f32 + 0.5) / n as f32;
                    painter.rect_filled(
                        egui::Rect::from_min_max(
                            egui::pos2(
                                rect.left() + rect.width() * i as f32 / n as f32,
                                rect.top() + rect.height() * j as f32 / n as f32,
                            ),
                            egui::pos2(
                                rect.left() + rect.width() * (i as f32 + 1.0) / n as f32,
                                rect.top() + rect.height() * (j as f32 + 1.0) / n as f32,
                            ),
                        ),
                        0.0,
                        crate::theme::custom::CustomSchemeDeriver::hsv_to_color(picker.hue, s, v),
                    );
                }
            }
            let _ = base;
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
                        (crate::theme::mode::alpha::HAIRLINE * 255.0).round() as u8,
                    ),
                ),
            );
            if resp.dragged() {
                if let Some(p) = resp.interact_pointer_pos() {
                    picker.set_sv(
                        ((p.x - rect.left()) / rect.width()).clamp(0.0, 1.0),
                        (1.0 - (p.y - rect.top()) / rect.height()).clamp(0.0, 1.0),
                    );
                }
            }
            // 色相滑条 height(48.dp)(:120)。
            let (slider, painter) =
                ui.allocate_painter(egui::vec2(w, 48.0), egui::Sense::click_and_drag());
            let r = slider.rect;
            for i in 0..64 {
                painter.rect_filled(
                    egui::Rect::from_min_max(
                        egui::pos2(r.left() + r.width() * i as f32 / 64.0, r.top()),
                        egui::pos2(r.left() + r.width() * (i as f32 + 1.0) / 64.0, r.bottom()),
                    ),
                    0.0,
                    crate::theme::custom::CustomSchemeDeriver::hsv_to_color(
                        360.0 * i as f32 / 64.0,
                        1.0,
                        1.0,
                    ),
                );
            }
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
            // 预览 + hex + 幽灵基线标记。
            ui.horizontal(|ui| {
                // 预览 Box size(40.dp) clip(CircleShape)(:131-132)。
                let (preview, _) =
                    ui.allocate_exact_size(egui::vec2(40.0, 40.0), egui::Sense::hover());
                ui.painter()
                    .circle_filled(preview.center(), 20.0, picker.current_color());
                // hex 文本 labelLarge + onSurfaceVariant(:136-140)。
                let mut hex_format = crate::theme::type_scale::text_format(
                    crate::theme::type_scale::TypeToken::LabelLarge,
                );
                hex_format.color = scheme.on_surface_variant;
                ui.label(egui::text::LayoutJob::single_section(
                    picker.current_hex(),
                    hex_format,
                ));
            });
            ui.horizontal(|ui| {
                if ui
                    .add(egui::Button::new(resolve_string("ok")).fill(scheme.primary))
                    .clicked()
                {
                    action = Some(CourseEditAction::PickerConfirm);
                }
                if ui.button(resolve_string("cancel")).clicked() {
                    action = Some(CourseEditAction::PickerCancel);
                }
            });
        });
    action
}

/// 整数双头滑杆(IntRangeSlider 整数档): 起点/终点两柄 + steps 离散; snapRangeToInt 对位。
fn range_drag(
    ui: &mut Ui,
    start: i32,
    end: i32,
    min: i32,
    max: i32,
    mut on_change: impl FnMut(i32, i32),
) {
    if max < min + 1 {
        return;
    }
    let (resp, painter) = ui.allocate_painter(
        egui::vec2(ui.available_width(), 28.0),
        egui::Sense::click_and_drag(),
    );
    let r = resp.rect.shrink2(egui::vec2(10.0, 9.0));
    let x_of = |v: i32| r.left() + (v - min) as f32 / (max - min) as f32 * r.width();
    painter.line_segment(
        [
            egui::pos2(r.left(), r.center().y),
            egui::pos2(r.right(), r.center().y),
        ],
        egui::Stroke::new(4.0, egui::Color32::from_gray(120)),
    );
    painter.line_segment(
        [
            egui::pos2(x_of(start), r.center().y),
            egui::pos2(x_of(end), r.center().y),
        ],
        egui::Stroke::new(6.0, ui.visuals().selection.bg_fill),
    );
    for v in [start, end] {
        painter.circle_filled(
            egui::pos2(x_of(v), r.center().y),
            10.0,
            ui.visuals().selection.bg_fill,
        );
    }
    if resp.dragged() || resp.clicked() {
        if let Some(p) = resp.interact_pointer_pos() {
            // 按下即吸附最近 thumb, 绝对落档(material3 RangeSlider 口径)。
            let frac = ((p.x - r.left()) / r.width()).clamp(0.0, 1.0);
            let v = min + (frac * (max - min) as f32).round() as i32;
            let pick_start = (p.x - x_of(start)).abs() <= (p.x - x_of(end)).abs();
            let (s, e) = if pick_start {
                (v, end.max(v))
            } else {
                (start.min(v), v)
            };
            on_change(s.clamp(min, max), e.clamp(min, max));
        }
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
        .fill(scheme.surface_container)
        .inner_margin(egui::Margin::same(16))
        .show(ui, |ui| {
            ui.label(resolve_string(title));
            ui.colored_label(scheme.on_surface_variant, resolve_string(sub));
            ui.add_space(8.0);
            content(ui);
        });
}

fn field(ui: &mut Ui, scheme: &WakeUpColorScheme, label_key: &str, value: &mut String) {
    let label = resolve_string(label_key);
    crate::render::filled_text_field::filled_text_field(
        ui,
        scheme,
        value,
        crate::render::filled_text_field::FilledTextFieldOptions {
            label: Some(&label),
            id_salt: Some(label_key),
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

/// 修复轮 2 P2: 日期行编辑闸 — 合法 yyyy-MM-dd 且与当前值不同才发 SetDate。
/// 基线日期行 onClick → DatePicker(OccurrenceEditor.kt:158-175), selectableDates 拒
/// 非学期内日期; 桌面以最小文本编辑+解析闸对位(控制器裁决允许的等价交互)。
pub fn date_edit_action(raw: &str, current: chrono::NaiveDate) -> Option<OccurrenceEditAction> {
    let parsed = chrono::NaiveDate::parse_from_str(raw.trim(), "%Y-%m-%d").ok()?;
    // SMART 解析同口径: 非法月日拒(如 02-31)。
    if parsed.format("%Y-%m-%d").to_string() != raw.trim() {
        return None;
    }
    if parsed == current {
        return None;
    }
    Some(OccurrenceEditAction::SetDate(parsed))
}

/// 单次课调整弹窗(OccurrenceEditor ModalBottomSheet :135-243):
/// 菜单态(调整本次/删除本次) vs 表单态(日期/节次滑杆或文本框/自定义时间/地点/保存)。
/// 决策全消费 screens/edit::occurrence_editor 已锁模型。
pub fn show_occurrence_editor(
    ui: &mut Ui,
    scheme: &WakeUpColorScheme,
    editor: &mut crate::screens::edit::occurrence_editor::OccurrenceEditor,
) -> Vec<OccurrenceEditAction> {
    use OccurrenceEditAction as A;
    let mut actions = Vec::new();
    let title = editor.occurrence.course.course_name.clone();
    let subtitle = format!(
        "{} · {}",
        editor.occurrence.display_date.format("%Y-%m-%d"),
        crate::screens::today::model::node_string(&editor.occurrence.course),
    );
    egui::Window::new(title)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, 0.0))
        .show(ui.ctx(), |ui| {
            ui.colored_label(scheme.on_surface_variant, subtitle);
            if !editor.editing {
                // 菜单态(:151-156): 调整本次 → 表单态; 删除本次 → 删除确认。
                // G15: 两钮 busy 门禁(基线 :145-152 玻璃/经典双分支 confirmEnabled/
                // dismissEnabled=!busy), 沿 fix3 c88efca 取消钮先例。
                if ui
                    .add_enabled(
                        !editor.busy,
                        egui::Button::new(resolve_string("occurrence_adjust")),
                    )
                    .clicked()
                {
                    actions.push(A::Adjust);
                }
                if ui
                    .add_enabled(
                        !editor.busy,
                        egui::Button::new(resolve_string("occurrence_delete"))
                            .fill(scheme.error_container),
                    )
                    .clicked()
                {
                    actions.push(A::Delete);
                }
                // 修复轮 2 P2: 菜单态同样可关(基线 scrim/返回键 dismiss)。
                // 修复轮 3: 两态 dismiss 一律 if(!busy)(基线 :135), 与表单态同判据。
                if ui
                    .add_enabled(!editor.busy, egui::Button::new(resolve_string("cancel")))
                    .clicked()
                {
                    actions.push(A::Dismiss);
                }
            } else {
                // 表单态: 日期 + 节次(标准域滑杆/非常规文本框) + 自定义时间 + 地点。
                // 修复轮 2 P2: 日期行可编辑(基线 :158-175 可点开日期选择器)。
                {
                    let date_label = resolve_string("occurrence_date");
                    let mut date_text = editor.date.format("%Y-%m-%d").to_string();
                    if crate::render::filled_text_field::filled_text_field(
                        ui,
                        scheme,
                        &mut date_text,
                        crate::render::filled_text_field::FilledTextFieldOptions {
                            label: Some(&date_label),
                            supporting_text: Some("yyyy-MM-dd"),
                            enabled: !editor.busy,
                            width: Some(160.0),
                            id_salt: Some("occurrence_date"),
                            ..Default::default()
                        },
                    )
                    .text
                    .changed()
                    {
                        if let Some(a) = date_edit_action(&date_text, editor.date) {
                            actions.push(a);
                        }
                    }
                }
                if editor.standard_range {
                    // 标准区间卡: 双头滑杆替换两文本框(:176-205, 用户裁决「跟编辑节次完全对齐」)。
                    let (s, e) = editor.display_range();
                    ui.label(crate::screens::edit::occurrence_editor::node_summary(s, e));
                    range_drag(ui, s, e, 1, editor.max_std, |ns, ne| {
                        editor.set_slider_values(ns, ne);
                    });
                    if editor.ghost_visible() {
                        ui.colored_label(scheme.on_surface_variant, "◌ 原节次");
                    }
                } else {
                    ui.horizontal(|ui| {
                        let node_label = resolve_string("occurrence_node");
                        crate::render::filled_text_field::filled_text_field(
                            ui,
                            scheme,
                            &mut editor.node,
                            crate::render::filled_text_field::FilledTextFieldOptions {
                                label: Some(&node_label),
                                enabled: !editor.busy,
                                width: Some(120.0),
                                id_salt: Some("occurrence_node"),
                                ..Default::default()
                            },
                        );
                        let step_label = resolve_string("occurrence_step");
                        crate::render::filled_text_field::filled_text_field(
                            ui,
                            scheme,
                            &mut editor.step,
                            crate::render::filled_text_field::FilledTextFieldOptions {
                                label: Some(&step_label),
                                enabled: !editor.busy,
                                width: Some(120.0),
                                id_salt: Some("occurrence_step"),
                                ..Default::default()
                            },
                        );
                    });
                }
                let mut custom = editor.custom;
                ui.horizontal(|ui| {
                    if ui
                        .checkbox(&mut custom, resolve_string("occurrence_custom_time"))
                        .changed()
                    {
                        editor.set_custom(custom);
                    }
                });
                if editor.custom {
                    ui.horizontal(|ui| {
                        // G07-011 核对: OccurrenceEditor.kt:223-225 起止是带标签的裸 TextField
                        // (非 TimePickerField), 桌面只补标签, 不接表盘弹窗(以安卓源码为准)。
                        let start_label = resolve_string("occurrence_start");
                        crate::render::filled_text_field::filled_text_field(
                            ui,
                            scheme,
                            &mut editor.start,
                            crate::render::filled_text_field::FilledTextFieldOptions {
                                label: Some(&start_label),
                                enabled: !editor.busy,
                                width: Some(120.0),
                                id_salt: Some("occurrence_start"),
                                ..Default::default()
                            },
                        );
                        let end_label = resolve_string("occurrence_end");
                        crate::render::filled_text_field::filled_text_field(
                            ui,
                            scheme,
                            &mut editor.end,
                            crate::render::filled_text_field::FilledTextFieldOptions {
                                label: Some(&end_label),
                                enabled: !editor.busy,
                                width: Some(120.0),
                                id_salt: Some("occurrence_end"),
                                ..Default::default()
                            },
                        );
                    });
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
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(
                            !editor.busy,
                            egui::Button::new(resolve_string("occurrence_save")),
                        )
                        .clicked()
                    {
                        actions.push(A::Save);
                    }
                    // 修复轮 2 P2: 取消/关闭口(busy 时禁, 基线 :135 if (!busy) onDismiss)。
                    if ui
                        .add_enabled(!editor.busy, egui::Button::new(resolve_string("cancel")))
                        .clicked()
                    {
                        actions.push(A::Dismiss);
                    }
                });
            }
            if let Some(err) = &editor.error {
                ui.colored_label(scheme.error, err);
            }
        });
    actions
}
