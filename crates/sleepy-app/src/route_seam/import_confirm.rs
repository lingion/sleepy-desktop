//! 导入确认页复用 TimeSlotEditor，配置由会话持有。
//! 安卓 b356e2349 JwImportActivity.kt:924-931、1050、1236-1247；
//! ImportSheet.kt:1833-1847、1936-1951。

use sleepy_app::render::manage::{show_time_slot_editor, EditTableAction};
use sleepy_app::screens::manage::edit_table::{EditTableForm, TimeSlotEditorUiState};
use sleepy_app::theme::palette::WakeUpColorScheme;
use sleepy_core::model::PeriodTable;
use sleepy_core::time_table::TimeSlotRow;
use sleepy_jw::pipeline::smart_config::{resolve_auto_period_config, SmartPeriodConfig};

#[derive(Default)]
pub(crate) struct ImportSlotEditor {
    config: SmartPeriodConfig,
    editor: TimeSlotEditorUiState,
}

impl ImportSlotEditor {
    pub(crate) fn from_rows(rows: &[TimeSlotRow]) -> Self {
        let config = resolve_auto_period_config(rows, None).unwrap_or_else(|| SmartPeriodConfig {
            total_periods: (rows.len() as i32).max(1),
            start_time: rows
                .first()
                .map(|row| row.start.clone())
                .filter(|start| !sleepy_core::format::kotlin_is_blank(start))
                .unwrap_or_else(|| "08:00".to_owned()),
            ..Default::default()
        });
        Self {
            config,
            editor: TimeSlotEditorUiState::default(),
        }
    }

    pub(crate) fn paint(
        &mut self,
        ui: &mut egui::Ui,
        scheme: &WakeUpColorScheme,
        rows: &mut Vec<TimeSlotRow>,
        periods: &[PeriodTable],
        selected_bind: &mut Option<i64>,
    ) {
        // 共用编辑器消费 rows/stored_config；其余课表元数据仍由导入页持有。
        let mut form = EditTableForm {
            name: String::new(),
            start_date: String::new(),
            max_week_text: String::new(),
            rows: std::mem::take(rows),
            stored_config: Some(self.config.clone()),
            baseline_time_json: String::new(),
            baseline_config_json: String::new(),
        };
        let options: Vec<_> = periods
            .iter()
            .map(|period| (period.id, period.name.clone(), period.nodes_per_day))
            .collect();
        if let Some(EditTableAction::SelectPeriodBind(id)) = show_time_slot_editor(
            ui,
            scheme,
            &mut form,
            &mut self.editor,
            &options,
            *selected_bind,
        ) {
            *selected_bind = id;
        }
        *rows = form.rows;
        if let Some(config) = form.stored_config {
            self.config = config;
        }
    }

    pub(crate) fn smart_config_json(&self) -> String {
        serde_json::to_string(&self.config).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ShellApp;
    use sleepy_app::desktop::wakeup_client::{PostReply, WakeUpTransport};
    use sleepy_app::jw_login::capture_bridge::ParsedCapture;
    use sleepy_app::render::strings::resolve_string;
    use sleepy_app::screens::manage::edit_table::TimeSlotEditorMode;
    use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs};

    struct NoNetwork;
    impl WakeUpTransport for NoNetwork {
        fn post_form(
            &self,
            _url: &str,
            _body: &str,
            _headers: &[(String, String)],
        ) -> Result<PostReply, String> {
            panic!("本地 JSON 导入不得请求网络")
        }
    }

    fn app() -> ShellApp {
        ShellApp::with_repo(
            sleepy_app::host::repo::Repo::new(
                sleepy_core::db::open_memory().unwrap(),
                AppPrefs::new(JsonFilePrefs::in_memory()),
                || 1_700_000_000_000,
            ),
            None,
        )
    }

    fn context() -> egui::Context {
        let ctx = egui::Context::default();
        sleepy_app::theme::fonts::install_fonts(&ctx);
        ctx.all_styles_mut(|style| style.animation_time = 0.0);
        ctx
    }

    fn mixed_periods() -> Vec<(i32, String, String)> {
        [
            ("08:00", "08:45"),
            ("08:55", "09:40"),
            ("09:50", "10:20"),
            ("10:30", "11:15"),
        ]
        .into_iter()
        .enumerate()
        .map(|(index, (start, end))| (index as i32 + 1, start.into(), end.into()))
        .collect()
    }

    fn open_capture(app: &mut ShellApp, periods: Vec<(i32, String, String)>) {
        // 从正常新建会话接收真实登录回调；不预置教务来源或确认配置。
        app.open_import_shell(false);
        assert!(!app.import_from_jw_activity);
        let school = app
            .catalog
            .iter()
            .find(|school| {
                school.can_import()
                    && !school.is_unverified()
                    && school.ty.as_deref() == Some("zf_new")
            })
            .expect("目录包含已核实的正方新教务学校")
            .clone();
        app.ingest_jw_login_parsed(ParsedCapture {
            courses: vec![sleepy_jw::course::Course::new(
                "数据结构",
                "A101",
                "张",
                1,
                1,
                4,
                1,
                16,
            )],
            attempts: Vec::new(),
            school,
            start_date: "2026-09-07".into(),
            snackbars: Vec::new(),
            protocol_type: "zf_new".into(),
            raw_source: String::new(),
            captured_periods: periods,
            dated_origin: None,
        });
        assert!(
            app.import_from_jw_activity,
            "新建抓取也必须进入教务确认分支"
        );
        assert!(app.import_preview.is_some());
        assert!(app.repo.get_all_tables().is_empty(), "确认前不落库");
    }

    fn open_file(app: &mut ShellApp) {
        app.open_import_shell(false);
        app.import_text = r#"{"name":"文件表","startDate":"2026-09-07","courses":[{"name":"高数","day":1,"startNode":1,"step":2,"startWeek":1,"endWeek":16,"type":0}],"tableInfo":{"timeList":[{"node":1,"startTime":"08:00","endTime":"08:45"},{"node":2,"startTime":"08:55","endTime":"09:40"}],"nodesPerDay":2}}"#.into();
        app.run_import_parse(&NoNetwork);
        assert!(app.import_preview.is_some());
        assert!(!app.import_from_jw_activity);
    }

    fn frame(
        ctx: &egui::Context,
        app: &mut ShellApp,
        events: Vec<egui::Event>,
    ) -> egui::FullOutput {
        frame_at_size(ctx, app, events, egui::vec2(1200.0, 1800.0))
    }

    fn frame_at_size(
        ctx: &egui::Context,
        app: &mut ShellApp,
        events: Vec<egui::Event>,
        size: egui::Vec2,
    ) -> egui::FullOutput {
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                events,
                // 同 render_import 的滚轮探针推进模拟时间，稳定帧耗尽滚轮余量。
                predicted_dt: 0.1,
                ..Default::default()
            },
            |ui| {
                app.paint_import_entry(
                    ui,
                    &sleepy_app::theme::palette::light_scheme(),
                    sleepy_app::shell::nav::UiStyle::Classic,
                    false,
                )
            },
        );
        out.textures_delta.clear();
        out
    }

    fn stable_frame(ctx: &egui::Context, app: &mut ShellApp) -> egui::FullOutput {
        // egui 0.38 Area::content_ui 的 sizing_pass 不可见，命中使用上一 pass。
        // 新弹层和模式切换后空画三帧，再从最后一帧提取控件位置。
        for _ in 0..3 {
            frame(ctx, app, Vec::new());
        }
        frame(ctx, app, Vec::new())
    }

    fn visible_text_rects(out: &egui::FullOutput, text: &str) -> Vec<egui::Rect> {
        out.shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::Text(painted) if painted.galley.job.text == text => {
                    let rect = egui::Rect::from_min_size(painted.pos, painted.galley.size());
                    shape.clip_rect.contains_rect(rect).then_some(rect)
                }
                _ => None,
            })
            .collect()
    }

    fn click_text(ctx: &egui::Context, app: &mut ShellApp, text: &str) {
        let out = stable_frame(ctx, app);
        let positions = visible_text_rects(&out, text);
        assert_eq!(
            positions.len(),
            1,
            "应有一个完整可见的控件 {text}: {positions:?}"
        );
        click_at(ctx, app, positions[0].center());
    }

    fn click_at(ctx: &egui::Context, app: &mut ShellApp, pos: egui::Pos2) {
        frame(ctx, app, vec![egui::Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            frame(
                ctx,
                app,
                vec![egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                }],
            );
        }
    }

    fn click_period_tab(ctx: &egui::Context, app: &mut ShellApp) {
        let out = stable_frame(ctx, app);
        let manual = visible_text_rects(&out, &resolve_string("mode_manual"));
        let auto = visible_text_rects(&out, &resolve_string("mode_auto"));
        assert_eq!(manual.len(), 1);
        assert_eq!(auto.len(), 1);
        let label = resolve_string("period_tables_tab");
        // time_slot_rows 的标题也叫“作息表”；Tab 与手动/自动同行。
        // egui 0.38 的 Shape::Text 包含标签和按钮，纯文本本身不表示可点击性。
        let tabs: Vec<_> = visible_text_rects(&out, &label)
            .into_iter()
            .filter(|rect| {
                manual[0].y_range().contains(rect.center().y)
                    && auto[0].y_range().contains(rect.center().y)
            })
            .collect();
        assert_eq!(tabs.len(), 1, "模式行应有一个完整可见的 {label}: {tabs:?}");
        click_at(ctx, app, tabs[0].center());
    }

    fn click_editor_text(ctx: &egui::Context, app: &mut ShellApp, text: &str) {
        let mut out = stable_frame(ctx, app);
        if visible_text_rects(&out, text).is_empty() {
            // 正文按安卓限高并滚动；从实际模式按钮的裁剪区取得滚轮位置。
            let auto = resolve_string("mode_auto");
            let scroll_rect = out
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Text(painted) if painted.galley.job.text == auto => {
                        Some(shape.clip_rect)
                    }
                    _ => None,
                })
                .expect("编辑器应已显示模式按钮");
            for _ in 0..20 {
                frame(
                    ctx,
                    app,
                    vec![
                        egui::Event::PointerMoved(scroll_rect.center()),
                        egui::Event::MouseWheel {
                            unit: egui::MouseWheelUnit::Point,
                            delta: egui::vec2(0.0, -80.0),
                            phase: egui::TouchPhase::Move,
                            source: egui::MouseWheelSource::Wheel,
                            modifiers: egui::Modifiers::NONE,
                        },
                    ],
                );
                out = stable_frame(ctx, app);
                if !visible_text_rects(&out, text).is_empty() {
                    break;
                }
            }
        }
        click_text(ctx, app, text);
    }

    fn set_duration_to_fifty(ctx: &egui::Context, app: &mut ShellApp) {
        click_text(ctx, app, &resolve_string("mode_auto"));
        assert_eq!(
            app.confirm_slot_editor.editor.mode,
            TimeSlotEditorMode::Auto
        );
        // 点击真实 TextEdit 画出的旧值，再执行全选和粘贴。
        click_editor_text(ctx, app, "45");
        frame(
            ctx,
            app,
            vec![
                egui::Event::Key {
                    key: egui::Key::A,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::COMMAND,
                },
                egui::Event::Key {
                    key: egui::Key::A,
                    physical_key: None,
                    pressed: false,
                    repeat: false,
                    modifiers: egui::Modifiers::COMMAND,
                },
                egui::Event::Paste("50".into()),
            ],
        );
        stable_frame(ctx, app);
        assert_eq!(app.confirm_slot_editor.config.period_minutes, 50);
        assert_eq!(app.confirm_rows[0].end, "08:50");
    }

    fn assert_database_config(app: &ShellApp, expected: Option<&SmartPeriodConfig>) {
        let tables = app.repo.get_all_tables();
        assert_eq!(tables.len(), 1);
        let table = &tables[0];
        assert_eq!(app.repo.get_courses(table.id).len(), 1);
        let periods = app.repo.get_all_period_tables();
        assert_eq!(periods.len(), 1);
        let period_id = table.period_table_id.expect("导入应创建独立作息表");
        let table_row: (String, String) = app
            .repo
            .connection()
            .query_row(
                "SELECT smartConfigJson, timeJson FROM time_tables WHERE id = ?1",
                [table.id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        let period_row: (String, String) = app
            .repo
            .connection()
            .query_row(
                "SELECT smartConfigJson, timeJson FROM period_tables WHERE id = ?1",
                [period_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert_eq!(table_row, period_row, "两张表必须写入同一份确认配置和节次");
        match expected {
            Some(config) => {
                assert_eq!(
                    serde_json::from_str::<SmartPeriodConfig>(&table_row.0).unwrap(),
                    *config
                );
                assert_eq!(
                    sleepy_core::time_table::parse_time_slot_rows(&table_row.1),
                    config.derive()
                );
            }
            None => assert!(table_row.0.is_empty(), "普通文件入口保持安卓默认空值"),
        }
    }

    #[test]
    fn fresh_jw_capture_confirm_persists_inferred_smart_config_to_both_tables() {
        let mut app = app();
        open_capture(&mut app, mixed_periods());
        let expected = app.confirm_slot_editor.config.clone();
        assert_eq!(expected.total_periods, 4);
        assert_eq!(expected.period_minutes, 45);
        assert_eq!(expected.durations.len(), 1);
        assert_eq!(expected.durations[0].minutes, 30);
        assert_eq!(expected.period_assignments, vec![None, None, Some(0), None]);
        assert_eq!(expected.derive(), app.confirm_rows);
        click_text(&context(), &mut app, &resolve_string("import_confirm"));
        assert!(app.confirm_error.is_none());
        assert!(app.import_preview.is_none());
        assert_database_config(&app, Some(&expected));
    }

    #[test]
    fn jw_auto_editor_changes_survive_frames_and_are_persisted() {
        let mut app = app();
        open_capture(&mut app, mixed_periods());
        let ctx = context();
        set_duration_to_fifty(&ctx, &mut app);
        let expected = app.confirm_slot_editor.config.clone();
        assert_eq!(
            expected.durations[0].minutes, 30,
            "编辑主时长保留混合时长分组"
        );
        click_text(&ctx, &mut app, &resolve_string("import_confirm"));
        assert_database_config(&app, Some(&expected));
    }

    #[test]
    fn binding_existing_period_from_confirm_does_not_overwrite_its_config() {
        let mut app = app();
        let existing = SmartPeriodConfig {
            start_time: "07:00".into(),
            period_minutes: 40,
            total_periods: 4,
            ..Default::default()
        };
        let existing_json = serde_json::to_string(&existing).unwrap();
        let existing_time = sleepy_core::time_table::build_time_json_from_rows(&existing.derive());
        let id = app.repo.insert_period_table_stamped(PeriodTable {
            name: "已有作息".into(),
            nodes_per_day: 4,
            time_json: existing_time.clone(),
            smart_config_json: existing_json.clone(),
            ..Default::default()
        });
        open_capture(&mut app, mixed_periods());
        let ctx = context();
        click_period_tab(&ctx, &mut app);
        let subtitle = resolve_string("period_table_nodes_count").replacen("%1$d", "4", 1);
        click_editor_text(&ctx, &mut app, &format!("已有作息 · {subtitle}"));
        assert_eq!(app.confirmed_bind_period_id, Some(id));
        click_text(&ctx, &mut app, &resolve_string("import_confirm"));
        let tables = app.repo.get_all_tables();
        assert_eq!(tables.len(), 1);
        assert_eq!(tables[0].period_table_id, Some(id));
        assert_eq!(tables[0].time_json, existing_time);
        assert_eq!(app.repo.get_all_period_tables().len(), 1);
        let unchanged = app.repo.get_period(id).unwrap();
        assert_eq!(unchanged.smart_config_json, existing_json);
        assert_eq!(unchanged.time_json, existing_time);
    }

    #[test]
    fn reopening_import_reseeds_smart_config_and_manual_mode() {
        let mut app = app();
        open_capture(&mut app, mixed_periods());
        let ctx = context();
        set_duration_to_fifty(&ctx, &mut app);
        click_text(&ctx, &mut app, &resolve_string("cancel"));
        assert!(app.import_preview.is_none());
        assert!(app.subpages.is_empty(), "新教务确认取消结束整个导入会话");
        assert!(app.repo.get_all_tables().is_empty());
        let periods = [
            ("09:00", "09:30"),
            ("09:40", "10:10"),
            ("10:20", "10:50"),
            ("11:00", "11:30"),
        ]
        .into_iter()
        .enumerate()
        .map(|(index, (start, end))| (index as i32 + 1, start.into(), end.into()))
        .collect();
        open_capture(&mut app, periods);
        assert_eq!(
            app.confirm_slot_editor.editor.mode,
            TimeSlotEditorMode::Manual
        );
        assert_eq!(app.confirm_slot_editor.config.period_minutes, 30);
        assert_eq!(app.confirm_slot_editor.config.start_time, "09:00");
        let expected = app.confirm_slot_editor.config.clone();
        click_text(&ctx, &mut app, &resolve_string("import_confirm"));
        assert_database_config(&app, Some(&expected));
    }

    #[test]
    fn file_import_uses_live_auto_editor_and_keeps_android_default_config_column() {
        let mut app = app();
        open_file(&mut app);
        let ctx = context();
        set_duration_to_fifty(&ctx, &mut app);
        click_text(&ctx, &mut app, &resolve_string("import_confirm"));
        assert_database_config(&app, None);
        let table = app.repo.get_all_tables().pop().unwrap();
        assert_eq!(
            sleepy_core::time_table::parse_time_slot_rows(&table.time_json)[0].end,
            "08:50"
        );
    }

    #[test]
    fn grouped_auto_editor_keeps_dialog_stable_and_actions_visible_in_short_window() {
        for from_jw in [false, true] {
            for size in [egui::vec2(1200.0, 1800.0), egui::vec2(800.0, 600.0)] {
                let mut app = app();
                if from_jw {
                    open_capture(&mut app, mixed_periods());
                } else {
                    open_file(&mut app);
                }
                let ctx = context();
                set_duration_to_fifty(&ctx, &mut app);
                assert!(!app.confirm_slot_editor.config.breaks.is_empty());
                if from_jw {
                    assert!(!app.confirm_slot_editor.config.durations.is_empty());
                }
                for _ in 0..4 {
                    frame_at_size(&ctx, &mut app, Vec::new(), size);
                }
                let viewport = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
                let dialog_id = egui::Id::unique("import_confirm_dialog");
                let initial_rect = egui::AreaState::load(&ctx, dialog_id).unwrap().rect();
                let mut cancel_pos = None;
                // 旧代码每 pass 继续增长 56/112dp；多帧必须保持同一矩形。
                for pass in 0..24 {
                    let out = frame_at_size(&ctx, &mut app, Vec::new(), size);
                    let rect = egui::AreaState::load(&ctx, dialog_id).unwrap().rect();
                    assert!(viewport.contains_rect(rect),
                        "弹窗必须留在视口内: from_jw={from_jw}, pass={pass}, {rect:?}, {viewport:?}");
                    assert_eq!(rect, initial_rect, "自动分组不得逐帧撑大或移动弹窗");
                    for key in ["import_confirm", "cancel"] {
                        let label = resolve_string(key);
                        let positions = visible_text_rects(&out, &label);
                        assert_eq!(
                            positions.len(),
                            1,
                            "动作必须完整可见: {label}, {positions:?}"
                        );
                        if key == "cancel" {
                            cancel_pos = Some(positions[0].center());
                        }
                    }
                }
                let pos = cancel_pos.unwrap();
                frame_at_size(&ctx, &mut app, vec![egui::Event::PointerMoved(pos)], size);
                for pressed in [true, false] {
                    frame_at_size(
                        &ctx,
                        &mut app,
                        vec![egui::Event::PointerButton {
                            pos,
                            button: egui::PointerButton::Primary,
                            pressed,
                            modifiers: egui::Modifiers::NONE,
                        }],
                        size,
                    );
                }
                assert!(app.import_preview.is_none(), "可见的取消按钮必须可点击");
                assert!(app.repo.get_all_tables().is_empty());
                assert!(app.repo.get_all_period_tables().is_empty());
                assert_eq!(app.subpages.is_empty(), from_jw, "保留两种来源的退出范围");
            }
        }
    }
}
