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
                sleepy_app::shell::nav::UiStyle::Classic,
                false,
            );
        } else if app.host.session().selected() == Tab::Schedule {
            let neutral = crate::course_neutral_argb(&scheme);
            app.paint_schedule(ui, &scheme, false, neutral);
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
    click_position(ctx, app, pos);
}

fn click_position(ctx: &egui::Context, app: &mut ShellApp, pos: Pos2) {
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

fn bind_period(app: &mut ShellApp, table_id: i64, name: &str, start: &str) -> PeriodTable {
    let id = app.repo.insert_period_table_stamped(PeriodTable {
        id: 0,
        name: name.to_owned(),
        nodes_per_day: 1,
        time_json: serde_json::json!([{
            "node": 1, "start": start, "end": "11:05"
        }])
        .to_string(),
        smart_config_json: String::new(),
        combo_schedule_json: String::new(),
        created_at: 0,
        updated_at: 0,
    });
    let mut table = app.repo.get_table(table_id).unwrap();
    table.period_table_id = Some(id);
    app.repo.update_table_row_for_test(&table);
    app.repo.get_period(id).unwrap()
}

fn decode_link(link: &str) -> String {
    let token = sleepy_core::share::extract_token(link).expect("真实链接应带分享 token");
    sleepy_core::share::decode_token(token).expect("生成的链接应可解码")
}

fn open_topbar_share(ctx: &egui::Context, app: &mut ShellApp) {
    app.host.session_mut().select(Tab::Schedule);
    frame(ctx, app, Vec::new());
    let output = frame(ctx, app, Vec::new());
    let scheme = sleepy_app::theme::palette::light_scheme();
    let pos = crate::host_topbar_icon_wiring::find_icon_center(
        &output,
        &sleepy_app::render::icons::IOS_SHARE_OUTLINED,
        20.0,
        scheme.on_surface_variant,
    )
    .expect("顶栏应绘制分享图标");
    click_position(ctx, app, pos);
    assert!(app.show_share_sheet);
}

#[test]
fn full_export_link_decodes_with_targets_bound_period_and_effective_times() {
    let mut app = app();
    let current = add_table(&mut app, "主页课表");
    let target = add_table(&mut app, "导出目标");
    bind_period(&mut app, current, "主页作息", "09:10");
    let period = bind_period(&mut app, target, "目标作息", "10:20");
    add_monday_course(&mut app, target, "目标课程");
    app.repo.prefs_mut().set_current_table_id(current);
    app.reload_data();
    let ctx = context();
    enter_export(&ctx, &mut app);
    select_target(&ctx, &mut app, target);
    click(&ctx, &mut app, &ScheduleExportEntry::WebLink.text().title);
    let Some(PendingExport::Text { content }) = load_state(&ctx).pending else {
        panic!("整页网页链接应产生文本");
    };
    let body = decode_link(&content);
    let period_header = format!("P目标作息|{}|1", period.id);
    assert!(body.lines().any(|line| line == period_header), "{body}");
    assert!(body.contains("Pn1|10:20|11:05"), "绑定作息 P 区块: {body}");
    assert!(body.contains("\nN1|10:20|11:05"), "有效兼容作息: {body}");
    assert!(!body.contains("主页作息"));
    assert!(!body.contains("09:10"));
    assert!(body.contains("目标课程"));
    assert_eq!(app.pipeline.selected_table_id(), Some(current));
}

#[test]
fn topbar_link_keeps_android_quick_share_without_period_block() {
    let mut app = app();
    let id = add_table(&mut app, "顶栏课表");
    bind_period(&mut app, id, "绑定作息", "10:20");
    add_monday_course(&mut app, id, "顶栏课程");
    app.repo.prefs_mut().set_current_table_id(id);
    app.reload_data();
    let ctx = context();
    open_topbar_share(&ctx, &mut app);
    click(&ctx, &mut app, "分享网页预览链接");
    let Some(SharePayload::Text { content, .. }) = app.last_share_payload.as_ref() else {
        panic!("快捷网页链接应为文本");
    };
    let body = decode_link(content);
    assert!(
        !body.lines().any(|line| line.starts_with('P')),
        "快捷入口不传作息表: {body}"
    );
    let table = app.repo.get_table(id).unwrap();
    assert_eq!(
        body,
        sleepy_core::format::native_exporter::export_raw_body(
            &table.name,
            &table.start_date,
            table.max_week,
            table.nodes_per_day,
            &table.time_json,
            &app.repo.get_courses(id),
            None,
        )
    );
}

fn quick_share_app() -> ShellApp {
    let mut app = app();
    let id = add_table(&mut app, "快捷分享");
    add_monday_course(&mut app, id, "分享课程");
    app.repo.prefs_mut().set_current_table_id(id);
    app.reload_data();
    app
}

#[test]
fn topbar_text_formats_copy_the_actual_payload_and_report_success() {
    use std::{cell::RefCell, rc::Rc};
    for format in [
        ShareFormat::WebLink,
        ShareFormat::Native,
        ShareFormat::ShareText,
    ] {
        let mut app = quick_share_app();
        let copied = Rc::new(RefCell::new(Vec::<String>::new()));
        let sink = copied.clone();
        app.share_clipboard = Box::new(move |text| {
            sink.borrow_mut().push(text.to_owned());
            Ok(())
        });
        let ctx = context();
        open_topbar_share(&ctx, &mut app);
        let entry = sleepy_app::screens::today::share::share_entries()
            .into_iter()
            .find(|entry| entry.format == format)
            .unwrap();
        click(&ctx, &mut app, &resolve_string(entry.title_key));
        let Some(SharePayload::Text { content, .. }) = &app.last_share_payload else {
            panic!("该快捷入口应交付文本");
        };
        assert_eq!(*copied.borrow(), vec![content.clone()]);
        assert_eq!(
            app.schedule_toast.as_deref(),
            Some(resolve_string("copied").as_str())
        );
        assert!(app.calendar_save.is_none());
        assert!(app.show_share_sheet);
        let output = frame(&ctx, &mut app, Vec::new());
        text_position(&output, &resolve_string("copied"));
    }
}

#[test]
fn topbar_copy_failure_is_visible_and_user_can_retry() {
    let mut app = quick_share_app();
    app.share_clipboard = Box::new(|_| Err("clipboard denied".to_owned()));
    let ctx = context();
    open_topbar_share(&ctx, &mut app);
    click(&ctx, &mut app, "Sleepy 原生格式");
    let error = app.schedule_toast.as_deref().expect("剪贴板失败须提示");
    assert!(error.starts_with(&resolve_string("export_failed")));
    assert!(error.contains("clipboard denied"));
    assert_ne!(error, resolve_string("copied"));
    let error = error.to_owned();
    let output = frame(&ctx, &mut app, Vec::new());
    text_position(&output, &error);
    assert!(app.calendar_save.is_none());
    app.share_clipboard = Box::new(|_| Ok(()));
    click(&ctx, &mut app, "Sleepy 原生格式");
    assert_eq!(app.schedule_toast, Some(resolve_string("copied")));
}

#[test]
fn topbar_json_uses_existing_save_dialog_and_preserves_files_on_failure_and_cancel() {
    let mut app = quick_share_app();
    let dir = crate::TestDataDir::new();
    let path = dir.paths().root().join("快捷.json");
    std::fs::write(&path, "已有文件").unwrap();
    let ctx = context();
    open_topbar_share(&ctx, &mut app);
    click(&ctx, &mut app, "WakeUp 兼容 JSON");
    let Some(SharePayload::File {
        file_name,
        mime,
        content,
        ..
    }) = app.last_share_payload.clone()
    else {
        panic!("JSON 入口应交付文件");
    };
    assert_eq!(mime, "application/json");
    assert!(file_name.ends_with(".json"));
    app.calendar_save
        .as_mut()
        .expect("应打开现有保存对话框")
        .path = path.display().to_string();
    click(&ctx, &mut app, &resolve_string("desktop_export_write_file"));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "已有文件");
    assert!(app.calendar_save.is_some(), "保存失败保留请求供重试");
    assert!(app
        .schedule_toast
        .as_deref()
        .unwrap()
        .starts_with("保存失败"));
    let message = app.schedule_toast.clone().unwrap();
    let output = frame(&ctx, &mut app, Vec::new());
    text_position(&output, &message);
    click(&ctx, &mut app, &resolve_string("cancel"));
    assert!(app.calendar_save.is_none());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "已有文件");

    click(&ctx, &mut app, "WakeUp 兼容 JSON");
    let retry_path = dir.paths().root().join("重新保存.json");
    app.calendar_save.as_mut().unwrap().path = retry_path.display().to_string();
    click(&ctx, &mut app, &resolve_string("desktop_export_write_file"));
    assert_eq!(std::fs::read_to_string(&retry_path).unwrap(), content);
    assert!(app.calendar_save.is_none());
    assert!(app
        .schedule_toast
        .as_deref()
        .unwrap()
        .contains(retry_path.to_str().unwrap()));
}

#[test]
fn cancelling_topbar_json_save_writes_nothing() {
    let mut app = quick_share_app();
    let dir = crate::TestDataDir::new();
    let path = dir.paths().root().join("取消.json");
    let ctx = context();
    open_topbar_share(&ctx, &mut app);
    click(&ctx, &mut app, "WakeUp 兼容 JSON");
    app.calendar_save.as_mut().unwrap().path = path.display().to_string();
    click(&ctx, &mut app, &resolve_string("cancel"));
    assert!(app.calendar_save.is_none());
    assert!(!path.exists());
    assert!(app.schedule_toast.is_none());
}

#[test]
fn xiaoai_from_manage_reports_unavailable_without_external_launch_or_writes() {
    use std::{cell::RefCell, rc::Rc};
    let mut app = app();
    let id = add_table(&mut app, "小爱目标");
    add_monday_course(&mut app, id, "目标课程");
    app.repo.prefs_mut().set_current_table_id(id);
    app.reload_data();
    let opened = Rc::new(RefCell::new(Vec::<String>::new()));
    let sink = opened.clone();
    app.external_opener = Box::new(move |target| {
        sink.borrow_mut().push(target.to_owned());
        Ok(())
    });
    let tables = app.repo.get_all_tables();
    let courses = app.repo.get_courses(id);
    let ctx = context();
    enter_export(&ctx, &mut app);
    click(&ctx, &mut app, &ScheduleExportEntry::Xiaoai.text().title);
    let state = load_state(&ctx);
    let message = "小爱课程表需要手机上的小爱 App，桌面版暂不支持。可以用「分享文本」或「Sleepy 原生文件」把课表传到手机。";
    assert_eq!(state.status.as_deref(), Some(message));
    text_position(&frame(&ctx, &mut app, Vec::new()), message);
    assert!(state.pending.is_none());
    assert!(app.calendar_save.is_none());
    assert!(app.last_share_payload.is_none());
    assert!(opened.borrow().is_empty(), "不能把交给系统等同于已导入小爱");
    assert_eq!(app.pipeline.selected_table_id(), Some(id));
    assert_eq!(app.repo.get_all_tables(), tables);
    assert_eq!(app.repo.get_courses(id), courses);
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
    frame(&ctx, &mut app, Vec::new());
    frame(&ctx, &mut app, Vec::new());
    click_position(&ctx, &mut app, Pos2::new(28.0, 32.0));
    assert!(app.subpages.is_empty());
    assert_eq!(app.host.session().selected(), Tab::Manage);
    assert_eq!(app.pipeline.selected_table_id(), selected);
    assert_eq!(app.repo.get_all_tables(), tables);
}

#[test]
fn manage_export_empty_state_remains_reachable_without_a_schedule_or_period_table() {
    let mut app = app();
    assert!(app.repo.get_all_tables().is_empty());
    assert!(app.repo.get_all_period_tables().is_empty());
    let ctx = context();
    enter_export(&ctx, &mut app);
    text_position(
        &frame(&ctx, &mut app, vec![]),
        &resolve_string("export_no_table"),
    );
    assert!(load_state(&ctx).pending.is_none());
    assert_eq!(app.pipeline.selected_table_id(), None);
    assert!(!app.backup_chain.migration_busy());
}

#[test]
fn manage_export_period_only_target_keeps_both_export_formats_reachable() {
    let mut app = app();
    let id = app.repo.insert_period_table_stamped(PeriodTable {
        id: 0,
        name: "只有作息表".into(),
        nodes_per_day: 1,
        time_json: r#"[{"node":1,"start":"08:00","end":"08:45"}]"#.into(),
        smart_config_json: String::new(),
        combo_schedule_json: String::new(),
        created_at: 0,
        updated_at: 0,
    });
    assert!(app.repo.get_all_tables().is_empty());
    let ctx = context();
    enter_export(&ctx, &mut app);
    click(&ctx, &mut app, "⌄");
    click(&ctx, &mut app, "只有作息表");
    assert_eq!(load_state(&ctx).export_period_table_id, Some(id));
    for entry in [
        PeriodTableExportEntry::NativeShare,
        PeriodTableExportEntry::Json,
    ] {
        click(&ctx, &mut app, &entry.text().title);
        let Some(PendingExport::File { file_name, content }) = load_state(&ctx).pending else {
            panic!("period export file")
        };
        let period = app.repo.get_period(id).unwrap();
        assert_eq!(
            (file_name, content),
            period_table_export_payload(entry, &period, &share_stamp(app.data_now()))
        );
        assert_eq!(app.pipeline.selected_table_id(), None);
    }
}

#[test]
fn manage_export_preserves_existing_file_then_saves_to_a_new_name() {
    let directory = crate::TestDataDir::new();
    let mut app = app();
    let id = add_table(&mut app, "安全导出");
    add_monday_course(&mut app, id, "课程数据");
    app.repo.prefs_mut().set_current_table_id(id);
    app.reload_data();
    let courses = app.repo.get_courses(id);
    let ctx = context();
    enter_export(&ctx, &mut app);
    click(
        &ctx,
        &mut app,
        &ScheduleExportEntry::NativeFile.text().title,
    );
    let mut state = load_state(&ctx);
    let Some(PendingExport::File { content, .. }) = state.pending.clone() else {
        panic!("schedule export file")
    };
    let existing = directory.paths().root().join("existing.sleepy");
    std::fs::write(&existing, b"original user file").unwrap();
    state.pending_path = existing.display().to_string();
    store_state(&ctx, state);
    click(&ctx, &mut app, &resolve_string("desktop_export_write_file"));
    let mut state = load_state(&ctx);
    assert_eq!(
        state.status.as_deref(),
        Some(resolve_string("desktop_export_file_exists").as_str())
    );
    text_position(
        &frame(&ctx, &mut app, vec![]),
        &resolve_string("desktop_export_file_exists"),
    );
    assert!(state.pending.is_some());
    assert_eq!(std::fs::read(&existing).unwrap(), b"original user file");
    let new_path = directory.paths().root().join("new.sleepy");
    state.pending_path = new_path.display().to_string();
    store_state(&ctx, state);
    click(&ctx, &mut app, &resolve_string("desktop_export_write_file"));
    assert_eq!(std::fs::read_to_string(new_path).unwrap(), content);
    assert!(load_state(&ctx).pending.is_none());
    assert_eq!(app.pipeline.selected_table_id(), Some(id));
    assert_eq!(app.repo.get_courses(id), courses);
    assert_eq!(std::fs::read(existing).unwrap(), b"original user file");
}

#[test]
fn export_path_errors_have_resource_text_in_all_repository_locales() {
    for locale in ["zh-CN", "en", "es", "ja", "zh-TW"] {
        for key in ["desktop_export_file_exists", "desktop_export_absolute_path"] {
            assert_ne!(
                sleepy_app::render::strings::resolve_string_locale(key, locale),
                key
            );
        }
    }
}
