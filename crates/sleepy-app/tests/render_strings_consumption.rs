//! render-1 修复轮 P2-4 消费面契约: 全部绘制消费点经 resolve_string
//! 单点后, 无资源键形态文本上屏(下划线蛇形键即裸键), 已知键出基线中文。
//! 数据面文本(课程名/表名)不受影响。

use egui::{Context, RawInput, Shape};
use sleepy_app::render::choice_menu::ChoiceSession;
use sleepy_app::theme::fonts::install_fonts;
use sleepy_app::theme::palette::light_scheme;

/// 批次固定"今天", 仅影响开始日期弹窗的"今天"描边, 与
/// render/date_time_pickers.rs 模块文档所述金像夹具基准同值。
fn edit_table_today() -> chrono::NaiveDate {
    chrono::NaiveDate::from_ymd_opt(2026, 12, 7).unwrap()
}

/// 裸键形态判定: ASCII 蛇形键(含下划线, 全小写字母数字)。
/// 中文文案/版本串/数据面名称都不命中。
fn is_bare_key(t: &str) -> bool {
    t.contains('_')
        && t.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

fn record(mut f: impl FnMut(&mut egui::Ui)) -> Vec<String> {
    let ctx = Context::default();
    install_fonts(&ctx);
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
            .show(ui, |ui| f(ui));
    });
    output.textures_delta.clear();
    output
        .shapes
        .iter()
        .filter_map(|c| match &c.shape {
            Shape::Text(t) => Some(t.galley.job.text.clone()),
            _ => None,
        })
        .collect()
}

fn assert_no_bare_keys(texts: &[String]) {
    for t in texts {
        assert!(!is_bare_key(t), "裸键上屏: {t}");
    }
}

fn style() -> sleepy_app::screens::mine::settings::layout::SettingsStyle {
    sleepy_app::screens::mine::settings::layout::SettingsStyle::resolve(false, false)
}

#[test]
fn settings_row_resolves_title_key_to_zh() {
    let scheme = light_scheme();
    let texts = record(|ui| {
        sleepy_app::render::settings::show_settings_row(
            ui,
            &scheme,
            style(),
            "settings_language",
            Some("简体中文"),
            true,
            false,
            false,
            false,
        );
    });
    assert!(
        texts.iter().any(|t| t == "语言 / Language"),
        "标题应出中文: {texts:?}"
    );
    assert_no_bare_keys(&texts);
}

#[test]
fn general_page_paints_zh_labels() {
    let scheme = light_scheme();
    let texts = record(|ui| {
        let mut high_refresh = false;
        let mut undo = sleepy_app::screens::mine::settings::general::UndoState::initial(20);
        let mut language_menu = ChoiceSession::idle();
        sleepy_app::render::settings::show_general_page(
            ui,
            &scheme,
            style(),
            "zh-CN",
            &mut language_menu,
            &mut high_refresh,
            &mut undo,
        );
    });
    assert!(
        texts.iter().any(|t| t == "高刷新率"),
        "开关行应出中文: {texts:?}"
    );
    assert_no_bare_keys(&texts);
}

#[test]
fn backup_page_paints_zh_labels() {
    let scheme = light_scheme();
    let texts = record(|ui| {
        sleepy_app::render::settings::show_backup_page(ui, &scheme, style(), false, false);
    });
    assert!(
        texts.iter().any(|t| t == "创建完整备份"),
        "备份行应出中文: {texts:?}"
    );
    assert!(
        texts.iter().any(|t| t.contains(".sleepybackup")),
        "描述应出基线长文案: {texts:?}"
    );
    assert_no_bare_keys(&texts);
}

#[test]
fn about_page_paints_zh_labels_and_version_slots() {
    let scheme = light_scheme();
    let version = sleepy_app::render::strings::resolve_string("about_version_detail")
        .replacen("%1$s", sleepy_app::screens::mine::about::VERSION_NAME, 1)
        .replacen(
            "%2$d",
            &sleepy_app::screens::mine::about::VERSION_CODE.to_string(),
            1,
        );
    let texts = record(|ui| {
        sleepy_app::render::settings::show_about_page(
            ui,
            &scheme,
            style(),
            &version,
            &mut sleepy_app::render::settings::AboutUpdateUi {
                update_version: None,
                update_check_enabled: true,
                checking: false,
            },
        );
    });
    assert!(
        texts.iter().any(|t| t == "获取更新"),
        "关于行应出中文: {texts:?}"
    );
    assert!(
        texts.iter().any(|t| t == "作者"),
        "作者卡应出中文: {texts:?}"
    );
    assert!(
        texts.iter().any(|t| t == "开源地址"),
        "开源地址卡应出中文: {texts:?}"
    );
    assert!(
        texts.iter().any(|t| t == "隐私政策"),
        "隐私政策卡应出中文: {texts:?}"
    );
    assert!(
        texts.iter().any(|t| t == "版本 1.1.0（构建 10100）"),
        "版本详情双槽应填充: {texts:?}"
    );
    assert_no_bare_keys(&texts);
}

#[test]
fn import_entry_paints_zh_buttons_and_parse_label() {
    use sleepy_app::screens::import::entry::{EntryContext, ImportEntryState};
    let scheme = light_scheme();
    let texts = record(|ui| {
        let mut state = ImportEntryState::new(EntryContext {
            adding_courses: true,
            target_table_id: 0,
            has_target_table: false,
        });
        state.toggle_paste();
        state.set_input_text("周一 1-2 高等数学".to_owned());
        let mut text = String::from("周一 1-2 高等数学");
        sleepy_app::render::import::show_import_entry(
            ui,
            &scheme,
            &mut state,
            &mut text,
            true,
            true,
            sleepy_core::prefs::store::UiStyle::Classic,
        );
    });
    assert!(
        texts.iter().any(|t| t == "教务直连"),
        "入口按钮应出中文: {texts:?}"
    );
    assert!(
        texts.iter().any(|t| t == "预览导入"),
        "解析按钮应出中文: {texts:?}"
    );
    assert!(
        texts
            .iter()
            .any(|t| t == "点击下方“添加课表”导入或创建课表"),
        "缺目标提示应出中文: {texts:?}"
    );
    assert_no_bare_keys(&texts);
}

#[test]
fn edit_table_form_paints_zh_labels_and_pending_policy_banner() {
    use sleepy_app::screens::manage::edit_table::{EditTableForm, SchedulePolicy};
    let scheme = light_scheme();
    let texts = record(|ui| {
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
            SchedulePolicy::DetachCopy,
            true,
        );
    });
    assert!(
        texts.iter().any(|t| t == "课表名称"),
        "字段标签应出中文: {texts:?}"
    );
    assert!(
        texts.iter().any(|t| t == "作息表"),
        "作息标签应出中文: {texts:?}"
    );
    assert!(
        texts
            .iter()
            .any(|t| t == "待执行：只改本课表作息 · 再次保存后生效"),
        "待执行提示条应出整句: {texts:?}"
    );
    assert!(
        texts.iter().any(|t| t == "删除课表"),
        "删除按钮应出中文: {texts:?}"
    );
    assert_no_bare_keys(&texts);
}

#[test]
fn edit_table_form_none_policy_paints_no_pending_banner() {
    use sleepy_app::screens::manage::edit_table::{EditTableForm, SchedulePolicy};
    let scheme = light_scheme();
    let texts = record(|ui| {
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
    assert!(
        !texts.iter().any(|t| t.starts_with("待执行：")),
        "None 策略不应画提示条: {texts:?}"
    );
    assert!(
        !texts.iter().any(|t| t == "只改本课表作息"
            || t == "新建独立作息表并绑定"
            || t == "仅此课表使用该作息"
            || t == "修改"),
        "None 策略不应出现策略文案或修改按钮: {texts:?}"
    );
    assert_no_bare_keys(&texts);
}

#[test]
fn edit_table_form_pending_banner_modify_click_returns_modify_policy_action() {
    use egui::{Context, Event, Modifiers, PointerButton, RawInput, Shape};
    use sleepy_app::render::manage::EditTableAction;
    use sleepy_app::screens::manage::edit_table::{
        EditTableForm, SchedulePolicy, TimeSlotEditorUiState,
    };
    use sleepy_app::theme::fonts::install_fonts;

    fn base_input() -> RawInput {
        RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(600.0, 1200.0),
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
    let (laid_out, _) = frame(&ctx, base.clone(), &mut form, &mut editor);
    let pos = laid_out
        .shapes
        .iter()
        .find_map(|cl| match &cl.shape {
            Shape::Text(t) if t.galley.job.text == "修改" => Some(t.pos + t.galley.size() / 2.0),
            _ => None,
        })
        .expect("待执行提示条应画出修改按钮");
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
    assert_eq!(action, Some(EditTableAction::ModifyPolicy));
}

#[test]
fn widget_gallery_paints_zh_cards_and_group_heads() {
    use sleepy_app::screens::widgets::gallery::{build_gallery_rows, GalleryInteraction};
    use sleepy_app::widgets::gallery::build_groups;
    let scheme = light_scheme();
    let groups = build_groups();
    let multi_key = groups
        .iter()
        .find(|g| g.is_multi_size)
        .map(|g| g.key.to_string())
        .expect("画廊应有多尺寸组");
    let texts = record(|ui| {
        let rows = build_gallery_rows(&groups, Some(&multi_key));
        let interaction = GalleryInteraction::default();
        sleepy_app::screens::widgets::ui::show_gallery(
            ui,
            &scheme,
            &groups,
            &rows,
            &interaction,
            style(),
        );
    });
    // N3(基线 WidgetGalleryScreen.kt:375-378/:431-433):
    // 折叠卡标题 = collapsed_display_name(base+多尺寸后缀);
    // 展开组头 = expanded_display_name(仅基名, 无后缀)。期望值全部取自已锁单点。
    use sleepy_app::screens::widgets::gallery::{collapsed_display_name, expanded_display_name};
    let rows = build_gallery_rows(&groups, Some(&multi_key));
    for row in &rows {
        match row {
            sleepy_app::screens::widgets::gallery::GalleryRow::Collapsed {
                first, second, ..
            } => {
                for group in [Some(first), second.as_ref()].into_iter().flatten() {
                    let full = sleepy_app::render::strings::resolve_string(
                        group.primary_variant.display_name_res,
                    );
                    let suffix_format =
                        sleepy_app::render::strings::resolve_string("widget_multi_size_suffix");
                    let want = collapsed_display_name(group, &full, &suffix_format);
                    assert!(
                        texts.contains(&want),
                        "折叠卡应消费已锁 collapsed_display_name({want}): {texts:?}"
                    );
                }
            }
            sleepy_app::screens::widgets::gallery::GalleryRow::Expanded { group } => {
                let full = sleepy_app::render::strings::resolve_string(
                    group.primary_variant.display_name_res,
                );
                let base = expanded_display_name(group, &full);
                assert!(
                    texts.contains(&base),
                    "展开组头应为纯基名({base}): {texts:?}"
                );
                assert!(
                    !texts.iter().any(|t| *t == format!("{base}（多尺寸）")),
                    "展开组头禁带（多尺寸）后缀(基线 :431-433): {texts:?}"
                );
            }
        }
    }
    // N2: 大档标签 zh 无「· 大」后缀; 完整尺寸标签以 zh 小档/4×2 的「· 」为准
    // (values-zh-rCN 小档「（网格）· 小」无前导空格)。
    assert!(
        texts.iter().any(|t| t.contains("· ")),
        "变体卡应出完整尺寸标签: {texts:?}"
    );
    assert_no_bare_keys(&texts);
}

#[test]
fn widget_management_empty_paints_zh() {
    let scheme = light_scheme();
    let texts = record(|ui| {
        sleepy_app::screens::widgets::ui::show_management_page(ui, &scheme, Vec::new(), style());
    });
    assert!(
        texts.iter().any(|t| t == "添加或管理桌面小组件"),
        "管理页标题应出中文: {texts:?}"
    );
    assert_no_bare_keys(&texts);
}

#[test]
fn widget_behavior_rows_paint_zh_desktop_new() {
    let scheme = light_scheme();
    let texts = record(|ui| {
        let settings = sleepy_app::screens::widgets::settings::DesktopWidgetSettings::default();
        let _ = sleepy_app::screens::widgets::ui::show_behavior_settings(
            ui,
            &scheme,
            style(),
            &settings,
        );
    });
    for want in ["总在最前", "点击穿透", "锁定位置"] {
        assert!(
            texts.iter().any(|t| t == want),
            "行为行应出 {want}: {texts:?}"
        );
    }
    assert_no_bare_keys(&texts);
}
// ---- B2 单元 14: AllTables 三行图标钮真标签(app-closeout concerns 7 / 8d 先例) ----

#[test]
fn all_tables_row_icon_labels_resolve_zh_and_en_verbatim() {
    // AllTablesScreen.kt:210/:228 all_tables_duplicate; :237/:240 update_from_jw; :245/:249 action_settings。
    for (key, zh, en) in [
        ("all_tables_duplicate", "创建副本", "Duplicate"),
        ("update_from_jw", "从教务更新", "Update from school"),
        ("action_settings", "设置", "Settings"),
    ] {
        assert_eq!(
            sleepy_app::render::strings::resolve_string(key),
            zh,
            "{key} zh"
        );
        assert_eq!(
            sleepy_app::render::strings::resolve_string_locale(key, "en"),
            en,
            "{key} en"
        );
    }
}
