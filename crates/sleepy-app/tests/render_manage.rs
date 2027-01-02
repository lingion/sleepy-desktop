//! render-1 义务4: screens-3 管理页族绘制接线纯逻辑锁。
//! 真源: manage/{courses,tables,periods,edit_table} 已锁模型 +
//! 基线 CourseListScreen.kt / AllTablesScreen.kt / PeriodTablesScreen.kt 视觉常量。
//! 只锁配色决议/宽度档位/文案折算, 绘制面 cargo check 编译验证。

use sleepy_app::render::manage::{
    arrangement_label, course_card_corner, group_title_text, period_row_corner,
    table_actions_layout, table_card_colors, table_marker_size, TableActionsLayout,
};
use sleepy_app::theme::palette::light_scheme;
use sleepy_core::model::Course;
use sleepy_core::prefs::store::UiStyle;

/// 批次固定"今天", 仅影响开始日期弹窗的"今天"描边, 与
/// render/date_time_pickers.rs 模块文档所述金像夹具基准同值。
fn edit_table_today() -> chrono::NaiveDate {
    chrono::NaiveDate::from_ymd_opt(2026, 12, 7).unwrap()
}

#[test]
fn group_title_falls_back_to_detail_title_only_when_blank() {
    // CourseListScreen.kt:105 group.name.ifBlank { course_detail_title }。
    assert_eq!(group_title_text("高等数学"), "高等数学");
    assert_eq!(group_title_text("  \n "), "课程详情");
}

#[test]
fn course_and_period_cards_use_26dp_liquid_and_16dp_classic() {
    // CourseListScreen.kt:99-100 / PeriodTablesScreen.kt:164-165:
    // LiquidGlass FlClashGlassShape(26) / classic shapes.large=16。
    assert_eq!(course_card_corner(UiStyle::LiquidGlass), 26.0);
    assert_eq!(course_card_corner(UiStyle::Classic), 16.0);
    assert_eq!(period_row_corner(UiStyle::LiquidGlass), 26.0);
    assert_eq!(period_row_corner(UiStyle::Classic), 16.0);
}

#[test]
fn arrangement_label_joins_day_and_week_range_with_middle_dot() {
    // CourseListScreen.kt:169-186: dayLabel · course_week_range。
    let course = Course {
        day: 3,
        start_node: 1,
        step: 2,
        start_week: 1,
        end_week: 16,
        ..Default::default()
    };
    let label = arrangement_label(&course);
    assert!(label.starts_with("三 · "), "label = {label}");
    assert!(label.ends_with("(1-16周)"), "label = {label}");
}

#[test]
fn table_card_colors_follow_current_row_pairing() {
    // AllTablesScreen.kt:145 底色 + :186-190 M3 对比度配对:
    // 当前行 primaryContainer / onPrimaryContainer(副标题 0.8),
    // 非当前行 surfaceContainer / onSurface + onSurfaceVariant。
    let scheme = light_scheme();
    let current = table_card_colors(&scheme, true);
    assert_eq!(current.background, scheme.primary_container);
    assert_eq!(current.title, scheme.on_primary_container);
    assert_eq!(
        current.subtitle.to_srgba_unmultiplied()[3],
        (0.8f32 * 255.0).round() as u8
    );
    let other = table_card_colors(&scheme, false);
    assert_eq!(other.background, scheme.surface_container);
    assert_eq!(other.title, scheme.on_surface);
    assert_eq!(other.subtitle, scheme.on_surface_variant);
}

#[test]
fn table_header_widths_follow_24_20_marker_ladder() {
    // AllTablesScreen.kt:157-163: actionsWidth=48*3;
    // regularHeaderFits = maxWidth >= 24+12+minTitle+actions;
    // markerSize = fits ? 24 : 20; titleGap = fits ? 12 : 8;
    // actionsBelow = maxWidth < marker+gap+minTitle+actions。
    // minTitle=40, actions=144: fits 门槛 220, below 门槛 212。
    let wide = table_actions_layout(300.0, 40.0);
    assert_eq!(wide.marker_size, 24.0);
    assert_eq!(wide.title_gap, 12.0);
    assert_eq!(wide.layout, TableActionsLayout::Inline);
    let mid = table_actions_layout(215.0, 40.0);
    assert_eq!(mid.marker_size, 20.0);
    assert_eq!(mid.title_gap, 8.0);
    assert_eq!(mid.layout, TableActionsLayout::Inline);
    let narrow = table_actions_layout(150.0, 40.0);
    assert_eq!(narrow.marker_size, 20.0);
    assert_eq!(narrow.title_gap, 8.0);
    assert_eq!(narrow.layout, TableActionsLayout::Below);
}

#[test]
fn marker_size_helper_matches_ladder() {
    assert_eq!(table_marker_size(true), 24.0);
    assert_eq!(table_marker_size(false), 20.0);
}
// ==================== 修复轮 P3-4: 节次列只读标签 ====================

#[test]
fn edit_form_node_column_paints_readonly_baseline_label_not_dead_textedit() {
    // 基线 TimeSlotEditor.kt:455 courseNodeLabel = course_node_format(index+1)
    // 是只读 Text; 死绑定 TextEdit(row.node.to_string() 临时值) 删除。
    use egui::{Context, RawInput, Shape};
    use sleepy_app::screens::manage::edit_table::{
        EditTableForm, SchedulePolicy, TimeSlotEditorUiState,
    };
    use sleepy_app::theme::fonts::install_fonts;
    use sleepy_app::theme::palette::light_scheme;
    let ctx = Context::default();
    install_fonts(&ctx);
    let scheme = light_scheme();
    let input = RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(600.0, 3000.0),
        )),
        ..Default::default()
    };
    let mut output = ctx.run_ui(input, |ui| {
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let mut form = EditTableForm {
                    name: "大三上".to_owned(),
                    start_date: "2026-09-07".to_owned(),
                    max_week_text: "20".to_owned(),
                    rows: vec![sleepy_core::time_table::TimeSlotRow {
                        node: 1,
                        start: "08:00".to_owned(),
                        end: "08:45".to_owned(),
                        edge_class: None,
                    }],
                    stored_config: None,
                    baseline_time_json: String::new(),
                    baseline_config_json: String::new(),
                };
                let mut editor = TimeSlotEditorUiState {
                    slots_expanded: true,
                    ..Default::default()
                };
                sleepy_app::render::manage::show_edit_table_form_with_editor(
                    ui,
                    &scheme,
                    &mut form,
                    SchedulePolicy::None,
                    false,
                    false,
                    None,
                    &mut editor,
                    &[],
                    None,
                    edit_table_today(),
                );
            });
    });
    output.textures_delta.clear();
    let texts: Vec<String> = output
        .shapes
        .iter()
        .filter_map(|c| match &c.shape {
            Shape::Text(t) => Some(t.galley.job.text.clone()),
            _ => None,
        })
        .collect();
    assert!(
        texts.iter().any(|t| t == "第1节"),
        "节次列应画基线只读标签: {texts:?}"
    );
}

/// 节次卡默认收起(进页重建): 看不到节次只读标签; 点表头后展开, 能看到。
#[test]
fn edit_table_slots_card_collapsed_by_default_then_expands_on_header_click() {
    use egui::{Context, Event, Modifiers, PointerButton, RawInput, Shape};
    use sleepy_app::screens::manage::edit_table::{
        EditTableForm, SchedulePolicy, TimeSlotEditorUiState,
    };
    use sleepy_app::theme::fonts::install_fonts;
    use sleepy_app::theme::palette::light_scheme;

    fn base_input() -> RawInput {
        RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(600.0, 1400.0),
            )),
            ..Default::default()
        }
    }

    fn frame(
        c: &Context,
        input: RawInput,
        form: &mut EditTableForm,
        editor: &mut TimeSlotEditorUiState,
    ) -> egui::FullOutput {
        let scheme = light_scheme();
        let mut out = c.run_ui(input, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    sleepy_app::render::manage::show_edit_table_form_with_editor(
                        ui,
                        &scheme,
                        form,
                        SchedulePolicy::None,
                        false,
                        false,
                        None,
                        editor,
                        &[],
                        None,
                        edit_table_today(),
                    );
                });
        });
        out.textures_delta.clear();
        out
    }

    fn has_text(out: &egui::FullOutput, text: &str) -> bool {
        out.shapes
            .iter()
            .any(|cl| matches!(&cl.shape, Shape::Text(t) if t.galley.job.text == text))
    }

    let ctx = Context::default();
    install_fonts(&ctx);
    let mut form = EditTableForm {
        name: "大三上".to_owned(),
        start_date: "2026-09-07".to_owned(),
        max_week_text: "20".to_owned(),
        rows: vec![sleepy_core::time_table::TimeSlotRow {
            node: 1,
            start: "08:00".to_owned(),
            end: "08:45".to_owned(),
            edge_class: None,
        }],
        stored_config: None,
        baseline_time_json: String::new(),
        baseline_config_json: String::new(),
    };
    let mut editor = TimeSlotEditorUiState::default();
    let base = base_input();
    frame(&ctx, base.clone(), &mut form, &mut editor);
    let collapsed = frame(&ctx, base.clone(), &mut form, &mut editor);
    assert!(
        !has_text(&collapsed, "第1节"),
        "默认收起不应看到节次只读标签"
    );
    let title_pos = collapsed
        .shapes
        .iter()
        .find_map(|cl| match &cl.shape {
            Shape::Text(t) if t.galley.job.text == "作息表" => {
                Some(t.pos + t.galley.size() / 2.0)
            }
            _ => None,
        })
        .expect("节次卡表头应画标题「作息表」");
    let press = RawInput {
        events: vec![
            Event::PointerMoved(title_pos),
            Event::PointerButton {
                pos: title_pos,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::default(),
            },
        ],
        ..base.clone()
    };
    frame(&ctx, press, &mut form, &mut editor);
    let release = RawInput {
        events: vec![Event::PointerButton {
            pos: title_pos,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::default(),
        }],
        ..base
    };
    frame(&ctx, release, &mut form, &mut editor);
    assert!(editor.slots_expanded, "点表头应切到展开态");
    let expanded = frame(&ctx, base_input(), &mut form, &mut editor);
    assert!(has_text(&expanded, "第1节"), "展开后应看到节次只读标签");
}

/// 保存按钮在删除按钮上方(EditTableScreen.kt :506-535 顺序), 且文案是
/// 「保存课表设置」。
#[test]
fn edit_table_save_button_above_delete_button_with_correct_label() {
    use egui::{Context, RawInput, Shape};
    use sleepy_app::screens::manage::edit_table::{EditTableForm, SchedulePolicy};
    use sleepy_app::theme::fonts::install_fonts;
    use sleepy_app::theme::palette::light_scheme;
    let ctx = Context::default();
    install_fonts(&ctx);
    let scheme = light_scheme();
    let input = RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(600.0, 1400.0),
        )),
        ..Default::default()
    };
    let mut output = ctx.run_ui(input, |ui| {
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let mut form = EditTableForm {
                    name: "大三上".to_owned(),
                    start_date: "2026-09-07".to_owned(),
                    max_week_text: "20".to_owned(),
                    rows: Vec::new(),
                    stored_config: None,
                    baseline_time_json: String::new(),
                    baseline_config_json: String::new(),
                };
                sleepy_app::render::manage::show_edit_table_form(
                    ui,
                    &scheme,
                    &mut form,
                    SchedulePolicy::None,
                    true,
                );
            });
    });
    output.textures_delta.clear();
    let save_text = sleepy_app::render::strings::resolve_string("edit_table_save");
    assert_eq!(
        "保存课表设置", save_text,
        "保存按钮文案应是「保存课表设置」"
    );
    let save_y = output
        .shapes
        .iter()
        .find_map(|cl| match &cl.shape {
            Shape::Text(t) if t.galley.job.text == save_text => Some(t.pos.y),
            _ => None,
        })
        .expect("保存按钮应上屏");
    let delete_y = output
        .shapes
        .iter()
        .find_map(|cl| match &cl.shape {
            Shape::Text(t) if t.galley.job.text == "删除课表" => Some(t.pos.y),
            _ => None,
        })
        .expect("删除按钮应上屏");
    assert!(save_y < delete_y, "保存按钮应排在删除按钮上方");
}

/// 待执行提示条窄宽度(360): 按钮文字完整落在卡片内, 不与说明文字重叠;
/// 点按钮得到 ModifyPolicy(点击前先空画两帧)。
#[test]
fn pending_policy_banner_modify_button_fits_card_at_narrow_width() {
    use egui::{Context, Event, Modifiers, PointerButton, RawInput, Shape};
    use sleepy_app::render::manage::EditTableAction;
    use sleepy_app::screens::manage::edit_table::{
        EditTableForm, SchedulePolicy, TimeSlotEditorUiState,
    };
    use sleepy_app::theme::fonts::install_fonts;
    use sleepy_app::theme::palette::light_scheme;

    const SCREEN_W: f32 = 360.0;
    // 页面外边距16 + 提示条卡内边距16, 两侧各一次 = 卡内容右边界。
    const CARD_RIGHT_EDGE: f32 = SCREEN_W - 16.0 - 16.0;

    fn base_input() -> RawInput {
        RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(SCREEN_W, 900.0),
            )),
            ..Default::default()
        }
    }

    fn frame(
        c: &Context,
        input: RawInput,
        form: &mut EditTableForm,
        editor: &mut TimeSlotEditorUiState,
    ) -> (egui::FullOutput, Option<EditTableAction>) {
        let scheme = light_scheme();
        let mut action = None;
        let mut out = c.run_ui(input, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    action = sleepy_app::render::manage::show_edit_table_form_with_editor(
                        ui,
                        &scheme,
                        form,
                        SchedulePolicy::DetachCopy,
                        true,
                        false,
                        None,
                        editor,
                        &[],
                        None,
                        edit_table_today(),
                    );
                });
        });
        out.textures_delta.clear();
        (out, action)
    }

    fn find_text_rect(out: &egui::FullOutput, text: &str) -> egui::Rect {
        out.shapes
            .iter()
            .find_map(|cl| match &cl.shape {
                Shape::Text(t) if t.galley.job.text == text => {
                    Some(egui::Rect::from_min_size(t.pos, t.galley.size()))
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("应画出文本 {text}"))
    }

    let ctx = Context::default();
    install_fonts(&ctx);
    let mut form = EditTableForm {
        name: "大三上".to_owned(),
        start_date: "2026-09-07".to_owned(),
        max_week_text: "20".to_owned(),
        rows: Vec::new(),
        stored_config: None,
        baseline_time_json: String::new(),
        baseline_config_json: String::new(),
    };
    let mut editor = TimeSlotEditorUiState::default();
    let base = base_input();
    // 点击前先空画两帧。
    frame(&ctx, base.clone(), &mut form, &mut editor);
    let (laid_out, _) = frame(&ctx, base.clone(), &mut form, &mut editor);

    let button_rect = find_text_rect(&laid_out, "修改");
    let banner_text = "待执行：只改本课表作息 · 再次保存后生效";
    let text_rect = find_text_rect(&laid_out, banner_text);
    assert!(
        button_rect.max.x <= CARD_RIGHT_EDGE + 0.5,
        "按钮文字必须完整落在卡片右边界之内, 实得 {button_rect:?}, 卡右边界 {CARD_RIGHT_EDGE}",
    );
    assert!(
        !button_rect.intersects(text_rect),
        "按钮矩形不得与说明文字矩形重叠: 按钮 {button_rect:?}, 文字 {text_rect:?}",
    );

    let pos = button_rect.center();
    let press = RawInput {
        events: vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::default(),
            },
        ],
        ..base.clone()
    };
    frame(&ctx, press, &mut form, &mut editor);
    let release = RawInput {
        events: vec![Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::default(),
        }],
        ..base
    };
    let (_, action) = frame(&ctx, release, &mut form, &mut editor);
    assert_eq!(Some(EditTableAction::ModifyPolicy), action);
}

/// 开始日期行: 点日历图标弹日期弹窗(整宽遮罩), 选一天点确定写回
/// `form.start_date`; 点取消不改值(DateTimePickers.kt `DatePickerField`
/// 对照)。弹窗第一帧只量尺寸, 点击前先空画至少两帧。
#[test]
fn start_date_calendar_dialog_confirms_selected_day() {
    use egui::{Context, Event, Modifiers, PointerButton, RawInput, Shape};
    use sleepy_app::screens::manage::edit_table::{
        EditTableForm, SchedulePolicy, TimeSlotEditorUiState,
    };
    use sleepy_app::theme::fonts::install_fonts;
    use sleepy_app::theme::palette::light_scheme;

    fn base_input() -> RawInput {
        RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(600.0, 1400.0),
            )),
            ..Default::default()
        }
    }

    fn frame(
        c: &Context,
        input: RawInput,
        form: &mut EditTableForm,
        editor: &mut TimeSlotEditorUiState,
    ) -> egui::FullOutput {
        let scheme = light_scheme();
        let mut out = c.run_ui(input, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    sleepy_app::render::manage::show_edit_table_form_with_editor(
                        ui,
                        &scheme,
                        form,
                        SchedulePolicy::None,
                        false,
                        false,
                        None,
                        editor,
                        &[],
                        None,
                        edit_table_today(),
                    );
                });
        });
        out.textures_delta.clear();
        out
    }

    fn find_text_rect(out: &egui::FullOutput, text: &str) -> Option<egui::Rect> {
        out.shapes.iter().find_map(|cl| match &cl.shape {
            Shape::Text(t) if t.galley.job.text == text => {
                Some(egui::Rect::from_min_size(t.pos, t.galley.size()))
            }
            _ => None,
        })
    }

    fn click_release(
        c: &Context,
        form: &mut EditTableForm,
        editor: &mut TimeSlotEditorUiState,
        pos: egui::Pos2,
    ) -> egui::FullOutput {
        let base = base_input();
        let press = RawInput {
            events: vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::default(),
                },
            ],
            ..base.clone()
        };
        frame(c, press, form, editor);
        let release = RawInput {
            events: vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::default(),
            }],
            ..base
        };
        frame(c, release, form, editor)
    }

    let ctx = Context::default();
    install_fonts(&ctx);
    let mut form = EditTableForm {
        name: "大三上".to_owned(),
        start_date: "2026-09-07".to_owned(),
        max_week_text: "20".to_owned(),
        rows: Vec::new(),
        stored_config: None,
        baseline_time_json: String::new(),
        baseline_config_json: String::new(),
    };
    let mut editor = TimeSlotEditorUiState::default();
    let base = base_input();
    // 点击前先空画两帧。
    frame(&ctx, base.clone(), &mut form, &mut editor);
    let laid_out = frame(&ctx, base.clone(), &mut form, &mut editor);

    // 开始日期标签浮到框内上部(值非空恒浮动), 图标按钮紧随框右侧(4dp 间距
    // + 48dp 触控目标), 框右边界 = 页右边界(卡内边距 16 已在框宽折算里扣除)。
    let label_rect = find_text_rect(&laid_out, "学期开始日期").expect("开始日期标签应上屏");
    let icon_center = egui::pos2(600.0 - 16.0 - 16.0 - 24.0, label_rect.top() + 20.0);

    let opened = click_release(&ctx, &mut form, &mut editor, icon_center);
    // 弹窗首帧只量尺寸, 再空画两帧让布局稳定。
    frame(&ctx, base.clone(), &mut form, &mut editor);
    let settled = frame(&ctx, base.clone(), &mut form, &mut editor);
    let _ = opened;
    // 用 21 号格: 表单 max_week_text 也是 "20", 避免 find_text_rect 命中
    // 弹窗后面的总周数输入框导致点击落在遮罩上把弹窗关掉。
    let day_rect = find_text_rect(&settled, "21").expect("日历弹窗应画出 21 号格");
    click_release(&ctx, &mut form, &mut editor, day_rect.center());

    let ok_label = sleepy_app::render::strings::resolve_string("ok");
    let after_pick = frame(&ctx, base.clone(), &mut form, &mut editor);
    let confirm_rect = find_text_rect(&after_pick, &ok_label).expect("弹窗应画出确定按钮");
    click_release(&ctx, &mut form, &mut editor, confirm_rect.center());

    assert_eq!(
        "2026-09-21", form.start_date,
        "确认后应写回选中的 2026-09-21"
    );

    // 取消: 重开弹窗, 点取消不改值。
    frame(&ctx, base.clone(), &mut form, &mut editor);
    let reopened_label = find_text_rect(
        &frame(&ctx, base.clone(), &mut form, &mut editor),
        "学期开始日期",
    )
    .expect("开始日期标签应上屏");
    let icon_center2 = egui::pos2(600.0 - 16.0 - 16.0 - 24.0, reopened_label.top() + 20.0);
    click_release(&ctx, &mut form, &mut editor, icon_center2);
    frame(&ctx, base.clone(), &mut form, &mut editor);
    let settled2 = frame(&ctx, base.clone(), &mut form, &mut editor);
    let _ = settled2;
    let cancel_label = sleepy_app::render::strings::resolve_string("cancel");
    let after_open2 = frame(&ctx, base.clone(), &mut form, &mut editor);
    let cancel_rect = find_text_rect(&after_open2, &cancel_label).expect("弹窗应画出取消按钮");
    click_release(&ctx, &mut form, &mut editor, cancel_rect.center());
    assert_eq!("2026-09-21", form.start_date, "取消不应改动已确认的值");
}

#[test]
fn start_date_calendar_dialog_escape_cancels_without_changing_value() {
    use egui::{Context, Event, Key, Modifiers, PointerButton, RawInput, Shape};
    use sleepy_app::screens::manage::edit_table::{
        EditTableForm, SchedulePolicy, TimeSlotEditorUiState,
    };
    use sleepy_app::theme::fonts::install_fonts;
    use sleepy_app::theme::palette::light_scheme;

    fn base_input() -> RawInput {
        RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(600.0, 1400.0),
            )),
            ..Default::default()
        }
    }

    fn frame(
        c: &Context,
        input: RawInput,
        form: &mut EditTableForm,
        editor: &mut TimeSlotEditorUiState,
    ) -> egui::FullOutput {
        let scheme = light_scheme();
        let mut out = c.run_ui(input, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    sleepy_app::render::manage::show_edit_table_form_with_editor(
                        ui,
                        &scheme,
                        form,
                        SchedulePolicy::None,
                        false,
                        false,
                        None,
                        editor,
                        &[],
                        None,
                        edit_table_today(),
                    );
                });
        });
        out.textures_delta.clear();
        out
    }

    fn find_text_rect(out: &egui::FullOutput, text: &str) -> Option<egui::Rect> {
        out.shapes.iter().find_map(|cl| match &cl.shape {
            Shape::Text(t) if t.galley.job.text == text => {
                Some(egui::Rect::from_min_size(t.pos, t.galley.size()))
            }
            _ => None,
        })
    }

    fn click_release(
        c: &Context,
        form: &mut EditTableForm,
        editor: &mut TimeSlotEditorUiState,
        pos: egui::Pos2,
    ) -> egui::FullOutput {
        let base = base_input();
        let press = RawInput {
            events: vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::default(),
                },
            ],
            ..base.clone()
        };
        frame(c, press, form, editor);
        let release = RawInput {
            events: vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::default(),
            }],
            ..base
        };
        frame(c, release, form, editor)
    }

    fn press_escape(
        c: &Context,
        form: &mut EditTableForm,
        editor: &mut TimeSlotEditorUiState,
    ) -> egui::FullOutput {
        let input = RawInput {
            events: vec![Event::Key {
                key: Key::Escape,
                physical_key: Some(Key::Escape),
                pressed: true,
                repeat: false,
                modifiers: Modifiers::default(),
            }],
            ..base_input()
        };
        frame(c, input, form, editor)
    }

    let ctx = Context::default();
    install_fonts(&ctx);
    let mut form = EditTableForm {
        name: "大三上".to_owned(),
        start_date: "2026-09-07".to_owned(),
        max_week_text: "20".to_owned(),
        rows: Vec::new(),
        stored_config: None,
        baseline_time_json: String::new(),
        baseline_config_json: String::new(),
    };
    let mut editor = TimeSlotEditorUiState::default();
    let base = base_input();
    frame(&ctx, base.clone(), &mut form, &mut editor);
    let laid_out = frame(&ctx, base.clone(), &mut form, &mut editor);

    let label_rect = find_text_rect(&laid_out, "学期开始日期").expect("开始日期标签应上屏");
    let icon_center = egui::pos2(600.0 - 16.0 - 16.0 - 24.0, label_rect.top() + 20.0);
    click_release(&ctx, &mut form, &mut editor, icon_center);
    frame(&ctx, base.clone(), &mut form, &mut editor);
    let settled = frame(&ctx, base.clone(), &mut form, &mut editor);

    let ok_label = sleepy_app::render::strings::resolve_string("ok");
    assert!(
        find_text_rect(&settled, &ok_label).is_some(),
        "点日历按钮后弹窗应画出确定按钮"
    );

    press_escape(&ctx, &mut form, &mut editor);
    let after_escape = frame(&ctx, base.clone(), &mut form, &mut editor);
    assert!(
        find_text_rect(&after_escape, &ok_label).is_none(),
        "按 Esc 后日期弹窗应关闭"
    );
    assert_eq!("2026-09-07", form.start_date, "按 Esc 取消不应改动开始日期");
}

/// 错误态分流(EditTableScreen.kt 保存校验分支): 周数错误只高亮周数框,
/// 其余任意错误只高亮日期框, 课表名框恒不出错——用 filled_text_field
/// 出错色(scheme.error)上屏与否间接验证(出错态标签/supporting 文案走
/// error 色, 本测试借标签文字颜色断言)。
#[test]
fn edit_table_error_highlights_only_matching_field() {
    use egui::{Context, RawInput, Shape};
    use sleepy_app::screens::manage::edit_table::{
        EditTableForm, SchedulePolicy, TimeSlotEditorUiState,
    };
    use sleepy_app::theme::fonts::install_fonts;
    use sleepy_app::theme::palette::light_scheme;

    fn label_color(out: &egui::FullOutput, text: &str) -> Option<egui::Color32> {
        out.shapes.iter().find_map(|cl| match &cl.shape {
            Shape::Text(t) if t.galley.job.text == text => t
                .galley
                .job
                .sections
                .first()
                .map(|section| section.format.color),
            _ => None,
        })
    }

    fn paint(error: Option<&str>) -> egui::FullOutput {
        let ctx = Context::default();
        install_fonts(&ctx);
        let scheme = light_scheme();
        let mut form = EditTableForm {
            name: "大三上".to_owned(),
            start_date: "2026-09-07".to_owned(),
            max_week_text: "20".to_owned(),
            rows: Vec::new(),
            stored_config: None,
            baseline_time_json: String::new(),
            baseline_config_json: String::new(),
        };
        let mut editor = TimeSlotEditorUiState::default();
        let input = RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(600.0, 1400.0),
            )),
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    sleepy_app::render::manage::show_edit_table_form_with_editor(
                        ui,
                        &scheme,
                        &mut form,
                        SchedulePolicy::None,
                        false,
                        false,
                        error,
                        &mut editor,
                        &[],
                        None,
                        edit_table_today(),
                    );
                });
        });
        out.textures_delta.clear();
        out
    }

    let scheme = light_scheme();
    let week_count_error = sleepy_app::render::strings::resolve_string("edit_table_max_week_error");
    let other_error = sleepy_app::render::strings::resolve_string("edit_table_validation_error");

    let week_err_out = paint(Some(&week_count_error));
    assert_eq!(
        Some(scheme.error),
        label_color(&week_err_out, "总周数"),
        "周数错误应高亮周数框标签"
    );
    assert_ne!(
        Some(scheme.error),
        label_color(&week_err_out, "学期开始日期"),
        "周数错误不应高亮日期框标签"
    );

    let other_err_out = paint(Some(&other_error));
    assert_eq!(
        Some(scheme.error),
        label_color(&other_err_out, "学期开始日期"),
        "其余错误应高亮日期框标签"
    );
    assert_ne!(
        Some(scheme.error),
        label_color(&other_err_out, "总周数"),
        "其余错误不应高亮周数框标签"
    );
    assert_ne!(
        Some(scheme.error),
        label_color(&other_err_out, "课表名称"),
        "课表名框恒不出错"
    );
}

/// PeriodTablesScreen.kt:134-158: 玻璃主题整行(`SettingsListRow(onClick =
/// openEdit)`)可点进入编辑, 经典主题的 `Row` 没有 `clickable`, 点行中部
/// (非编辑/复制图标)不应产生任何动作, 只能点编辑图标。
#[test]
fn classic_period_row_middle_click_produces_no_action() {
    use egui::{Context, Event, Modifiers, PointerButton, RawInput, Shape};
    use sleepy_app::render::manage::{show_period_tables, PeriodsPageAction};
    use sleepy_app::theme::fonts::install_fonts;
    use sleepy_app::theme::palette::light_scheme;
    use sleepy_core::model::PeriodTable;
    use sleepy_core::prefs::store::UiStyle;

    fn base_input() -> RawInput {
        RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(600.0, 900.0),
            )),
            ..Default::default()
        }
    }

    fn frame(
        c: &Context,
        input: RawInput,
        scheme: &sleepy_app::theme::palette::WakeUpColorScheme,
        periods: &[PeriodTable],
    ) -> (egui::FullOutput, Option<PeriodsPageAction>) {
        let mut action = None;
        let mut out = c.run_ui(input, |ui| {
            action = show_period_tables(ui, scheme, UiStyle::Classic, periods, &[]);
        });
        out.textures_delta.clear();
        (out, action)
    }

    fn name_pos(out: &egui::FullOutput, name: &str) -> egui::Pos2 {
        out.shapes
            .iter()
            .find_map(|cl| match &cl.shape {
                Shape::Text(t) if t.galley.job.text == name => Some(t.pos + t.galley.size() / 2.0),
                _ => None,
            })
            .expect("应画出作息表名称")
    }

    let ctx = Context::default();
    install_fonts(&ctx);
    let scheme = light_scheme();
    let periods = [PeriodTable {
        id: 7,
        name: "作息甲".to_owned(),
        ..PeriodTable::default()
    }];

    // 空画两帧, 定位行中部文字。
    let (_warmup, _) = frame(&ctx, base_input(), &scheme, &periods);
    let (located, _) = frame(&ctx, base_input(), &scheme, &periods);
    let row_pos = name_pos(&located, "作息甲");

    let press = RawInput {
        events: vec![
            Event::PointerMoved(row_pos),
            Event::PointerButton {
                pos: row_pos,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::default(),
            },
        ],
        ..base_input()
    };
    let (_pressed_out, pressed_action) = frame(&ctx, press, &scheme, &periods);
    assert_eq!(None, pressed_action, "经典主题按下行中部不应产生动作");

    let release = RawInput {
        events: vec![Event::PointerButton {
            pos: row_pos,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::default(),
        }],
        ..base_input()
    };
    let (_released_out, released_action) = frame(&ctx, release, &scheme, &periods);
    assert_eq!(None, released_action, "经典主题点行中部不应产生动作");
}

/// 对照用例: 玻璃主题下点同一行中部应进入编辑
/// (PeriodTablesScreen.kt:134-158 `SettingsListRow` 整行可点)。
#[test]
fn liquid_glass_period_row_middle_click_produces_edit_action() {
    use egui::{Context, Event, Modifiers, PointerButton, RawInput, Shape};
    use sleepy_app::render::manage::{show_period_tables, PeriodsPageAction};
    use sleepy_app::theme::fonts::install_fonts;
    use sleepy_app::theme::palette::light_scheme;
    use sleepy_core::model::PeriodTable;
    use sleepy_core::prefs::store::UiStyle;

    fn base_input() -> RawInput {
        RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(600.0, 900.0),
            )),
            ..Default::default()
        }
    }

    fn frame(
        c: &Context,
        input: RawInput,
        scheme: &sleepy_app::theme::palette::WakeUpColorScheme,
        periods: &[PeriodTable],
    ) -> (egui::FullOutput, Option<PeriodsPageAction>) {
        let mut action = None;
        let mut out = c.run_ui(input, |ui| {
            action = show_period_tables(ui, scheme, UiStyle::LiquidGlass, periods, &[]);
        });
        out.textures_delta.clear();
        (out, action)
    }

    fn name_pos(out: &egui::FullOutput, name: &str) -> egui::Pos2 {
        out.shapes
            .iter()
            .find_map(|cl| match &cl.shape {
                Shape::Text(t) if t.galley.job.text == name => Some(t.pos + t.galley.size() / 2.0),
                _ => None,
            })
            .expect("应画出作息表名称")
    }

    let ctx = Context::default();
    install_fonts(&ctx);
    let scheme = light_scheme();
    let periods = [PeriodTable {
        id: 9,
        name: "作息乙".to_owned(),
        ..PeriodTable::default()
    }];

    let (_warmup, _) = frame(&ctx, base_input(), &scheme, &periods);
    let (located, _) = frame(&ctx, base_input(), &scheme, &periods);
    let row_pos = name_pos(&located, "作息乙");

    let press = RawInput {
        events: vec![
            Event::PointerMoved(row_pos),
            Event::PointerButton {
                pos: row_pos,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::default(),
            },
        ],
        ..base_input()
    };
    let (_pressed_out, _) = frame(&ctx, press, &scheme, &periods);

    let release = RawInput {
        events: vec![Event::PointerButton {
            pos: row_pos,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::default(),
        }],
        ..base_input()
    };
    let (_released_out, released_action) = frame(&ctx, release, &scheme, &periods);
    assert_eq!(
        Some(PeriodsPageAction::Edit(9)),
        released_action,
        "玻璃主题点行中部应进入编辑"
    );
}
