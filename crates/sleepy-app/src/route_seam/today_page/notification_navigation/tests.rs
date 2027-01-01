use super::*;
use sleepy_app::host::repo::Repo;
use sleepy_app::shell::tabs::ShellRoute;
use sleepy_core::migration::database::{CourseDao, SqliteDaos};
use sleepy_core::model::{Course, TimeTable};
use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs};

const EXPIRES: i64 = 2000;

fn action() -> AgendaNotificationAction {
    AgendaNotificationAction {
        date: chrono::NaiveDate::from_ymd_opt(2027, 1, 2).unwrap(),
        expires_at_epoch_ms: EXPIRES,
    }
}

fn app() -> (ShellApp, i64) {
    let conn = sleepy_core::db::open_memory().unwrap();
    let prefs = AppPrefs::new(JsonFilePrefs::in_memory());
    let mut app = ShellApp::with_repo(Repo::new(conn, prefs, || 1000), None);
    app.test_now = Some(
        action()
            .date
            .pred_opt()
            .unwrap()
            .and_hms_opt(10, 0, 0)
            .unwrap(),
    );
    let id = app
        .repo
        .insert_table(TimeTable {
            name: "原课表".to_owned(),
            start_date: "2027-01-01".to_owned(),
            max_week: 20,
            time_json: sleepy_core::time_table::DEFAULT_TIME_JSON.to_owned(),
            ..TimeTable::default()
        })
        .unwrap();
    app.reload_data();
    app.host.session_mut().select(Tab::Manage);
    (app, id)
}

fn open_existing_course(app: &mut ShellApp, table_id: i64) {
    CourseDao::insert(
        &mut SqliteDaos::new(app.repo.connection()),
        Course {
            table_id,
            course_name: "原课程".to_owned(),
            group_id: "original-group".to_owned(),
            day: 1,
            start_node: 1,
            step: 2,
            start_week: 1,
            end_week: 20,
            ..Course::default()
        },
    );
    app.reload_data();
    let course = app.repo.get_all_courses().pop().unwrap();
    app.open_course_edit(Some(course), None);
}

#[test]
fn notification_waits_for_new_table_and_existing_back_discards_the_draft() {
    let (mut app, original_id) = app();
    let ctx = egui::Context::default();
    app.push_subpage(Subpage::Mine(MineRoute::AllTables));
    let original_count = app.repo.get_all_tables().len();
    app.create_table_and_edit();
    let new_id = app.edit_pending_new.unwrap();
    app.edit_form.name = "尚未保存的输入".to_owned();
    let pages = app.subpages.clone();

    poll(&mut app, &ctx, Some(action()), 1000);
    assert_eq!(app.subpages, pages);
    assert_eq!(app.host.session().selected(), Tab::Manage);
    assert_eq!(app.edit_form.name, "尚未保存的输入");
    assert_eq!(app.edit_pending_new, Some(new_id));
    assert!(app.repo.get_table(new_id).is_some());
    assert_eq!(app.repo.get_all_tables().len(), original_count + 1);
    assert_eq!(app.pending_notification_agenda, Some(action()));
    assert_eq!(app.notification_agenda_date, None);

    // A deliberate user back still runs discard_new_table, including its fallback.
    assert!(app.handle_subpage_esc());
    assert!(app.repo.get_table(new_id).is_none());
    assert!(app.repo.get_table(original_id).is_some());
    assert_eq!(app.repo.get_all_tables().len(), original_count);
    assert_eq!(app.edit_pending_new, None);
    poll(&mut app, &ctx, None, 1001);
    assert_eq!(app.notification_agenda_date, Some(action().date));
    assert!(app.subpages.is_empty());
}

#[test]
fn notification_waits_for_new_period_and_back_removes_its_row() {
    let (mut app, _) = app();
    let ctx = egui::Context::default();
    app.push_subpage(Subpage::Mine(MineRoute::PeriodTables));
    let original_count = app.repo.get_all_period_tables().len();
    app.create_period_table_and_edit();
    let state = app.period_edit.as_mut().unwrap();
    let new_id = state.table.id;
    state.form.name = "待保存作息".to_owned();

    poll(&mut app, &ctx, Some(action()), 1000);
    assert_eq!(app.subpages.last(), Some(&Subpage::PeriodEdit));
    assert_eq!(app.period_edit.as_ref().unwrap().form.name, "待保存作息");
    assert!(app.repo.get_period(new_id).is_some());
    assert_eq!(app.notification_agenda_date, None);
    assert!(app.handle_subpage_esc());
    assert!(app.repo.get_period(new_id).is_none());
    assert_eq!(app.repo.get_all_period_tables().len(), original_count);
    assert!(app.period_edit.is_none());
    poll(&mut app, &ctx, None, 1001);
    assert_eq!(app.notification_agenda_date, Some(action().date));
}

#[test]
fn notification_keeps_changed_course_until_user_leaves_editor() {
    let (mut app, table_id) = app();
    let ctx = egui::Context::default();
    open_existing_course(&mut app, table_id);
    let before = app.repo.get_all_courses();
    let editor = app.course_editor.as_mut().unwrap();
    editor.course_name = "编辑中的课名".to_owned();
    editor.blocks[0].room = "尚未保存的教室".to_owned();

    poll(&mut app, &ctx, Some(action()), 1000);
    assert_eq!(app.subpages.last(), Some(&Subpage::CourseEdit));
    let editor = app.course_editor.as_ref().unwrap();
    assert_eq!(editor.course_name, "编辑中的课名");
    assert_eq!(editor.blocks[0].room, "尚未保存的教室");
    assert_eq!(app.repo.get_all_courses(), before);
    assert_eq!(app.notification_agenda_date, None);
    assert_eq!(app.pending_notification_agenda, Some(action()));

    assert!(app.handle_subpage_esc());
    poll(&mut app, &ctx, None, 1001);
    assert_eq!(app.notification_agenda_date, Some(action().date));
    assert_eq!(app.host.session().selected(), Tab::Today);
    assert_eq!(app.repo.get_all_courses(), before);
}

#[test]
fn notification_checks_parent_drafts_before_popping_a_clean_child() {
    let (mut app, table_id) = app();
    let ctx = egui::Context::default();
    app.open_edit_table(table_id);
    app.edit_form.name = "父页未保存".to_owned();
    app.push_subpage(Subpage::Mine(MineRoute::About));
    let pages = app.subpages.clone();
    poll(&mut app, &ctx, Some(action()), 1000);
    assert_eq!(app.subpages, pages);
    assert_eq!(app.edit_form.name, "父页未保存");
    assert_eq!(app.pending_notification_agenda, Some(action()));
}

#[test]
fn notification_unwinds_clean_nested_pages_through_existing_back() {
    let (mut app, _) = app();
    let ctx = egui::Context::default();
    app.push_subpage(Subpage::Mine(MineRoute::PeriodTables));
    app.create_period_table_and_edit();
    let state = app.period_edit.as_mut().unwrap();
    state.unsaved_new = false;
    let saved_id = state.table.id;

    poll(&mut app, &ctx, Some(action()), 1000);
    assert!(app.subpages.is_empty());
    assert_eq!(app.host.session().route(), ShellRoute::Main);
    assert_eq!(app.host.session().selected(), Tab::Today);
    assert_eq!(app.notification_agenda_date, Some(action().date));
    assert_eq!(app.pending_notification_agenda, None);
    // A raw stack clear would leave PeriodEditState behind. The real back clears it.
    assert!(app.period_edit.is_none());
    assert!(app.repo.get_period(saved_id).is_some());
}

#[test]
fn notification_leaves_unchanged_course_and_table_editors_immediately() {
    let (mut app, table_id) = app();
    let ctx = egui::Context::default();
    app.open_edit_table(table_id);
    poll(&mut app, &ctx, Some(action()), 1000);
    assert!(app.subpages.is_empty());
    assert_eq!(app.notification_agenda_date, Some(action().date));

    app.host.session_mut().select(Tab::Manage);
    open_existing_course(&mut app, table_id);
    poll(&mut app, &ctx, Some(action()), 1001);
    assert!(app.subpages.is_empty());
    assert_eq!(app.host.session().selected(), Tab::Today);
    assert_eq!(app.notification_agenda_date, Some(action().date));
}

#[test]
fn notification_drops_pending_click_at_its_original_expiry() {
    let (mut app, _) = app();
    let ctx = egui::Context::default();
    app.create_table_and_edit();
    let new_id = app.edit_pending_new.unwrap();
    poll(&mut app, &ctx, Some(action()), 1000);
    assert_eq!(app.pending_notification_agenda, Some(action()));
    poll(&mut app, &ctx, None, EXPIRES);
    assert_eq!(app.pending_notification_agenda, None);
    assert_eq!(app.notification_agenda_date, None);
    assert_eq!(app.subpages.last(), Some(&Subpage::EditTable));
    assert!(app.repo.get_table(new_id).is_some());
    assert!(app.handle_subpage_esc());
    assert!(app.repo.get_table(new_id).is_none());
    poll(&mut app, &ctx, None, EXPIRES + 1);
    assert_eq!(app.host.session().selected(), Tab::Manage);
    assert_eq!(app.notification_agenda_date, None);
}

#[test]
fn notification_drops_pending_click_when_editor_exits_after_deadline() {
    let (mut app, _) = app();
    let ctx = egui::Context::default();
    app.create_table_and_edit();
    poll(&mut app, &ctx, Some(action()), 1000);
    assert_eq!(app.pending_notification_agenda, Some(action()));
    assert!(app.handle_subpage_esc());
    // No intervening expiry poll: the first frame after leaving must reject it too.
    poll(&mut app, &ctx, None, EXPIRES);
    assert_eq!(app.pending_notification_agenda, None);
    assert_eq!(app.notification_agenda_date, None);
    assert_eq!(app.host.session().selected(), Tab::Manage);
}

#[test]
fn notification_waits_while_period_save_is_in_flight() {
    let (mut app, _) = app();
    let ctx = egui::Context::default();
    app.create_period_table_and_edit();
    let state = app.period_edit.as_mut().unwrap();
    state.unsaved_new = false;
    state.saving = true;
    poll(&mut app, &ctx, Some(action()), 1000);
    assert_eq!(app.subpages.last(), Some(&Subpage::PeriodEdit));
    assert!(app.period_edit.as_ref().unwrap().saving);
    assert_eq!(app.pending_notification_agenda, Some(action()));
    app.period_edit.as_mut().unwrap().saving = false;
    poll(&mut app, &ctx, None, 1001);
    assert!(app.period_edit.is_none());
    assert_eq!(app.notification_agenda_date, Some(action().date));
}

#[test]
fn notification_preserves_import_input_and_in_flight_import() {
    let (mut app, _) = app();
    let ctx = egui::Context::default();
    app.push_subpage(Subpage::ImportEntry);
    app.import_state.as_mut().unwrap().set_loading(true);
    poll(&mut app, &ctx, Some(action()), 1000);
    assert_eq!(app.subpages.last(), Some(&Subpage::ImportEntry));
    assert!(!app.import_state.as_ref().unwrap().dismiss_allowed());
    app.import_state.as_mut().unwrap().set_loading(false);
    app.import_text = "待确认的导入内容".to_owned();
    poll(&mut app, &ctx, None, 1001);
    assert_eq!(app.subpages.last(), Some(&Subpage::ImportEntry));
    assert_eq!(app.import_text, "待确认的导入内容");
    assert_eq!(app.notification_agenda_date, None);
    assert!(app.handle_subpage_esc());
    poll(&mut app, &ctx, None, 1002);
    assert_eq!(app.notification_agenda_date, Some(action().date));
}

#[test]
fn notification_preserves_import_confirmation_without_committing_it() {
    let (mut app, _) = app();
    let ctx = egui::Context::default();
    app.push_subpage(Subpage::ImportEntry);
    let parsed = sleepy_core::format::schedule_parser::parse(
        r#"{"name":"T","courses":[{"name":"C","day":1,"startNode":1,"step":1,"startWeek":1,"endWeek":2,"type":0}],"tableInfo":{"timeList":[{"node":1,"startTime":"08:00","endTime":"08:45"}],"nodesPerDay":1}}"#,
        0,
        "#FF6750A4",
    )
    .unwrap();
    app.import_preview = Some(sleepy_jw::pipeline::preview::create_import_preview(
        parsed,
        0,
        "T",
        &[],
        Vec::new(),
        "",
    ));
    app.confirmed_table_name = "还在确认的表名".to_owned();
    let count = app.repo.get_all_tables().len();
    poll(&mut app, &ctx, Some(action()), 1000);
    assert_eq!(app.subpages.last(), Some(&Subpage::ImportEntry));
    assert!(app.import_preview.is_some());
    assert_eq!(app.confirmed_table_name, "还在确认的表名");
    assert_eq!(app.repo.get_all_tables().len(), count);
    assert_eq!(app.notification_agenda_date, None);
    assert_eq!(app.pending_notification_agenda, Some(action()));
}
