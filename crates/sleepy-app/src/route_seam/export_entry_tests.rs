//! 从管理卡片进入导出页的回归测试；不直接注入导出动作。
use super::*;
use crate::{Subpage, Tab};
use egui::{Event, Modifiers, PointerButton, Pos2, RawInput, Shape};
use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs};

fn app() -> ShellApp {
    let mut app = ShellApp::with_repo(
        sleepy_app::host::repo::Repo::new(
            sleepy_core::db::open_memory().unwrap(),
            AppPrefs::new(JsonFilePrefs::in_memory()),
            || 1_700_000_000_000,
        ),
        None,
    );
    app.test_now = Some(
        chrono::NaiveDate::from_ymd_opt(2026, 9, 21)
            .unwrap()
            .and_hms_opt(10, 0, 0)
            .unwrap(),
    );
    app.host.session_mut().select(Tab::Manage);
    app
}

fn context() -> egui::Context {
    let ctx = egui::Context::default();
    sleepy_app::theme::fonts::install_fonts(&ctx);
    ctx
}

fn frame(ctx: &egui::Context, app: &mut ShellApp, events: Vec<Event>) -> egui::FullOutput {
    let input = RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            Pos2::ZERO,
            egui::vec2(900.0, 1800.0),
        )),
        time: Some(ctx.input(|i| i.time) + 0.05),
        events,
        ..Default::default()
    };
    let scheme = sleepy_app::theme::palette::light_scheme();
    let mut output = ctx.run_ui(input, |ui| {
        if let Some(page) = app.subpages.last().copied() {
            app.paint_subpage(
                ui,
                page,
                &scheme,
                sleepy_app::screens::mine::settings::layout::SettingsStyle::resolve(false, false),
            );
        } else {
            app.paint_manage(ui, &scheme, UiStyle::Classic);
        }
    });
    output.textures_delta.clear();
    output
}

fn text_position(output: &egui::FullOutput, text: &str) -> Pos2 {
    fn find(shape: &Shape, text: &str) -> Option<Pos2> {
        match shape {
            Shape::Text(t) if t.galley.job.text == text => Some(t.pos + t.galley.size() / 2.0),
            Shape::Vec(shapes) => shapes.iter().find_map(|shape| find(shape, text)),
            _ => None,
        }
    }
    output
        .shapes
        .iter()
        .find_map(|shape| find(&shape.shape, text))
        .unwrap_or_else(|| panic!("未绘制入口文字: {text}"))
}

fn click(ctx: &egui::Context, app: &mut ShellApp, text: &str) {
    frame(ctx, app, Vec::new());
    let output = frame(ctx, app, Vec::new());
    let pos = text_position(&output, text);
    frame(
        ctx,
        app,
        vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::default(),
            },
        ],
    );
    frame(
        ctx,
        app,
        vec![Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::default(),
        }],
    );
}

fn enter_export(ctx: &egui::Context, app: &mut ShellApp) {
    click(ctx, app, &resolve_string("manage_export"));
    assert_eq!(app.subpages, [Subpage::Export]);
    assert_eq!(app.host.session().selected(), Tab::Manage);
}

fn add_table(app: &mut ShellApp, name: &str) -> i64 {
    app.repo
        .insert_table(TimeTable {
            name: name.to_owned(),
            start_date: "2026-09-07".to_owned(),
            max_week: 1,
            nodes_per_day: 12,
            time_json: sleepy_core::time_table::DEFAULT_TIME_JSON.to_owned(),
            ..TimeTable::default()
        })
        .unwrap()
}

fn add_monday_course(app: &mut ShellApp, table_id: i64, name: &str) {
    use sleepy_core::migration::database::{CourseDao, SqliteDaos};
    CourseDao::insert(
        &mut SqliteDaos::new(app.repo.connection()),
        Course {
            table_id,
            course_name: name.to_owned(),
            day: 1,
            start_node: 1,
            step: 1,
            start_week: 1,
            end_week: 1,
            group_id: name.to_owned(),
            ..Course::default()
        },
    );
}

fn select_target(ctx: &egui::Context, app: &mut ShellApp, id: i64) {
    let name = app.repo.get_table(id).unwrap().name;
    click(ctx, app, "⌄");
    click(ctx, app, &name);
    assert_eq!(load_state(ctx).export_table_id, Some(id));
}

#[test]
fn ics_from_manage_uses_selected_targets_transfers_and_courses() {
    use sleepy_core::prefs::holiday::HolidayTransferEntry;
    let mut app = app();
    let current = add_table(&mut app, "主页课表");
    let target = add_table(&mut app, "导出目标");
    add_monday_course(&mut app, current, "主页课程");
    add_monday_course(&mut app, target, "目标课程");
    let date = |day| chrono::NaiveDate::from_ymd_opt(2026, 9, day).unwrap();
    let transfer = |day| HolidayTransferEntry {
        source_date: date(7),
        target_date: date(day),
        segment_id: format!("transfer-{day}"),
    };
    app.repo.prefs_mut().set_current_table_id(current);
    app.repo
        .prefs_mut()
        .set_holiday_transfers(current, vec![transfer(12)]);
    app.repo
        .prefs_mut()
        .set_holiday_transfers(target, vec![transfer(13)]);
    app.reload_data();
    assert_eq!(app.pipeline.transfers(), [transfer(12)]);

    let ctx = context();
    enter_export(&ctx, &mut app);
    select_target(&ctx, &mut app, target);
    click(&ctx, &mut app, &ScheduleExportEntry::Ics.text().title);
    let Some(PendingExport::File { file_name, content }) = load_state(&ctx).pending else {
        panic!("ICS 入口应生成待保存文件");
    };
    assert!(file_name.ends_with(".ics"));
    assert!(file_name.contains("导出目标"));
    assert!(content.contains("SUMMARY:目标课程"));
    assert!(
        content.contains("20260913T"),
        "目标调休应在 13 日上课: {content}"
    );
    assert!(!content.contains("20260912T"), "不能套用主页的 12 日调休");
    assert!(!content.contains("20260907T"), "目标源日的课程应移走");
    assert!(!content.contains("主页课程"));
    assert_eq!(app.pipeline.selected_table_id(), Some(current));
    assert_eq!(app.pipeline.transfers(), [transfer(12)]);
}

#[test]
fn manage_export_card_opens_export_and_back_returns_to_manage_without_writes() {
    let mut app = app();
    let ctx = context();
    let tables = app.repo.get_all_tables();
    let selected = app.pipeline.selected_table_id();
    enter_export(&ctx, &mut app);
    click(&ctx, &mut app, "←");
    assert!(app.subpages.is_empty());
    assert_eq!(app.host.session().selected(), Tab::Manage);
    assert_eq!(app.pipeline.selected_table_id(), selected);
    assert_eq!(app.repo.get_all_tables(), tables);
}
