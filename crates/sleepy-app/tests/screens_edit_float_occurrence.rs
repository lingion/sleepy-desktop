//! 课程编辑批义务 3: FloatOccurrenceHandler 落库管线锁。
//! 断言口径对基线 FloatOccurrenceHandler.kt(:57-121 move / delete)与
//! CourseTableView.kt commitFloatDrop(:800-853): 触发面(几何未变零弹窗零写库)、
//! 落库次数(一次确认+一次冲突审批后恰一次 saveOccurrence)、
//! C/D 契约(saved → dismiss / 否决 → spring_back / revert_span)。

use std::cell::Cell;
use std::rc::Rc;

use chrono::{Datelike, NaiveDate};
use sleepy_app::host::repo::Repo;
use sleepy_app::screens::edit::float_occurrence::{
    span_label, week_span_label, FloatEditIntent, FloatOccurrenceHandler, Outcome,
};
use sleepy_app::screens::schedule::float_drag::CourseFloatState;
use sleepy_core::db::open_memory;
use sleepy_core::migration::database::{CourseDao, SqliteDaos};
use sleepy_core::model::{Course, TimeTable};
use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs};

fn clock() -> (Rc<Cell<i64>>, impl Fn() -> i64 + Clone) {
    let cell = Rc::new(Cell::new(1_760_000_000_000_i64));
    let c = cell.clone();
    (cell, move || c.get())
}

fn repo() -> Repo<JsonFilePrefs, impl Fn() -> i64 + Clone> {
    let (_t, now) = clock();
    Repo::new(
        open_memory().unwrap(),
        AppPrefs::new(JsonFilePrefs::in_memory()),
        now,
    )
}

fn date(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
}

fn table() -> TimeTable {
    TimeTable {
        id: 1,
        name: "Table".into(),
        start_date: "2026-09-07".into(),
        max_week: 16,
        created_at: 0,
        ..TimeTable::default()
    }
}

fn course() -> Course {
    Course {
        id: 7,
        table_id: 1,
        group_id: "math".into(),
        course_name: "Math".into(),
        room: "A101".into(),
        day: 1,
        start_node: 1,
        step: 2,
        start_week: 1,
        end_week: 16,
        week_type: 0,
        color: "#FF6750A4".into(),
        ..Course::default()
    }
}

fn seed(r: &mut Repo<JsonFilePrefs, impl Fn() -> i64 + Clone>) {
    let tid = r.insert_table(table()).unwrap();
    assert_eq!(tid, 1);
    {
        let mut daos = SqliteDaos::new(r.connection());
        CourseDao::insert_keep_id(&mut daos, course());
    }
    r.undo_mut().clear();
}

fn handler() -> FloatOccurrenceHandler {
    FloatOccurrenceHandler::new(table())
}

#[test]
fn float_occurrence_span_labels_follow_localized_day_and_node_format() {
    assert_eq!(span_label(2, 4, 2), "周二 第4-5节");
    assert_eq!(week_span_label(2, 2, 1, 2), "第 2 周 · 周二 第1-2节");
}

#[test]
fn float_occurrence_move_missing_course_is_not_found_with_zero_writes() {
    let mut r = repo();
    seed(&mut r);
    let mut h = handler();
    let ghost = Course { id: 99, ..course() };
    h.start_move(&mut r, &ghost, 5, 2, 3, 2, FloatEditIntent::Move, 5);
    assert_eq!(h.outcome(), Some(Outcome::NotFound));
    assert_eq!(r.refresh_widgets_requests(), 0);
    assert!(h.dialogs.question.is_none());
}

#[test]
fn float_occurrence_move_invalid_nodes_is_not_found() {
    let mut r = repo();
    seed(&mut r);
    let mut h = handler();
    // 越末节: 12 节表放不下 12..13。
    h.start_move(&mut r, &course(), 5, 1, 12, 2, FloatEditIntent::Move, 5);
    assert_eq!(h.outcome(), Some(Outcome::NotFound));
    assert!(h.dialogs.question.is_none());
    assert_eq!(r.refresh_widgets_requests(), 0);
}

#[test]
fn float_occurrence_move_unchanged_geometry_completes_without_dialog_or_write() {
    let mut r = repo();
    seed(&mut r);
    let mut h = handler();
    // 同周同列同节次同跨度: 直接完成, 不弹窗、不写库、不捕获快照。
    h.start_move(&mut r, &course(), 5, 1, 1, 2, FloatEditIntent::Move, 5);
    assert_eq!(h.outcome(), Some(Outcome::Saved));
    assert!(h.dialogs.question.is_none());
    assert_eq!(r.refresh_widgets_requests(), 0);
    assert!(!r.undo().has_snapshot());
    assert_eq!(r.get_courses(1), vec![course()]);
}

#[test]
fn float_occurrence_move_cancel_confirm_leaves_database_untouched() {
    let mut r = repo();
    seed(&mut r);
    let mut h = handler();
    h.start_move(&mut r, &course(), 5, 2, 1, 2, FloatEditIntent::Move, 5);
    assert!(h.outcome().is_none());
    assert_eq!(
        h.dialogs.question.as_ref().unwrap().title,
        "是否挪动这次课程?"
    );
    h.resume(&mut r, None);
    assert_eq!(h.outcome(), Some(Outcome::Canceled));
    assert_eq!(r.get_courses(1), vec![course()]);
    assert_eq!(r.refresh_widgets_requests(), 0);
}

#[test]
fn float_occurrence_move_span_resize_intent_uses_span_confirm_title() {
    let mut r = repo();
    seed(&mut r);
    let mut h = handler();
    // 同列同起点改跨度 + SpanResize → 「是否调整持续节次?」。
    h.start_move(
        &mut r,
        &course(),
        5,
        1,
        1,
        3,
        FloatEditIntent::SpanResize,
        5,
    );
    assert_eq!(
        h.dialogs.question.as_ref().unwrap().title,
        "是否调整持续节次?"
    );
}

#[test]
fn float_occurrence_move_same_day_same_node_span_change_still_uses_span_title() {
    let mut r = repo();
    seed(&mut r);
    let mut h = handler();
    h.start_move(&mut r, &course(), 5, 1, 1, 3, FloatEditIntent::Move, 5);
    assert_eq!(
        h.dialogs.question.as_ref().unwrap().title,
        "是否调整持续节次?"
    );
}

#[test]
fn float_occurrence_move_cross_week_shows_week_span_labels() {
    let mut r = repo();
    seed(&mut r);
    let mut h = handler();
    h.start_move(&mut r, &course(), 6, 1, 1, 2, FloatEditIntent::Move, 5);
    let q = h.dialogs.question.as_ref().unwrap();
    assert_eq!(q.title, "是否挪动这次课程?");
    assert!(q.message.contains("第 5 周 · 周一 第1-2节"));
    assert!(q.message.contains("第 6 周 · 周一 第1-2节"));
}

#[test]
fn float_occurrence_move_saved_lands_exactly_one_save_occurrence() {
    let mut r = repo();
    seed(&mut r);
    let mut h = handler();
    // 换列到周二 3-4 节, 第 5 周(2026-10-06)。
    h.start_move(&mut r, &course(), 5, 2, 3, 2, FloatEditIntent::Move, 5);
    let before = r.refresh_widgets_requests();
    h.resume(&mut r, Some(0));
    // 无撞车 → 冲突空明细直接放行 → 一次落库。
    assert_eq!(h.outcome(), Some(Outcome::Saved));
    assert_eq!(
        r.refresh_widgets_requests(),
        before + 1,
        "恰一次 onDataChanged"
    );
    let rows = r.get_courses(1);
    // 拆行: 剩余 1..4 + 6..16 + 第 5 周新格。
    assert_eq!(rows.len(), 3);
    let moved = rows
        .iter()
        .find(|c| c.start_week == 5 && c.end_week == 5)
        .unwrap();
    assert_eq!((moved.day, moved.start_node, moved.step), (2, 3, 2));
    let date_of_week5_tue = date("2026-10-06");
    assert_eq!(date_of_week5_tue.weekday().number_from_monday() as i32, 2);
    // 一次撤回回原行。
    assert!(r.restore_last_snapshot());
    assert_eq!(r.get_courses(1), vec![course()]);
}

#[test]
fn float_occurrence_move_conflict_needs_second_approval_and_cancel_aborts() {
    let mut r = repo();
    seed(&mut r);
    // 放一门周二 3-4 节的存量课制造撞车。
    let blocker = Course {
        id: 8,
        group_id: "other".into(),
        course_name: "Physics".into(),
        day: 2,
        start_node: 3,
        step: 2,
        start_week: 1,
        end_week: 16,
        week_type: 0,
        ..course()
    };
    {
        let mut daos = SqliteDaos::new(r.connection());
        CourseDao::insert_keep_id(&mut daos, blocker.clone());
    }
    r.undo_mut().clear();
    let mut h = handler();
    h.start_move(&mut r, &course(), 5, 2, 3, 2, FloatEditIntent::Move, 5);
    h.resume(&mut r, Some(0));
    // 停在冲突审批挂起点。
    assert!(h.outcome().is_none());
    assert_eq!(
        h.dialogs.question.as_ref().unwrap().title,
        "与已有课程时间冲突"
    );
    assert!(h.dialogs.question.as_ref().unwrap().destructive);
    assert!(h
        .dialogs
        .question
        .as_ref()
        .unwrap()
        .message
        .contains("与「Physics」冲突"));
    let before = r.refresh_widgets_requests();
    h.resume(&mut r, None);
    assert_eq!(h.outcome(), Some(Outcome::Canceled));
    assert_eq!(r.refresh_widgets_requests(), before, "取消零写入零通知");
}

#[test]
fn float_occurrence_move_conflict_approval_saves_once() {
    let mut r = repo();
    seed(&mut r);
    let blocker = Course {
        id: 8,
        group_id: "other".into(),
        course_name: "Physics".into(),
        day: 2,
        start_node: 3,
        step: 2,
        start_week: 1,
        end_week: 16,
        week_type: 0,
        ..course()
    };
    {
        let mut daos = SqliteDaos::new(r.connection());
        CourseDao::insert_keep_id(&mut daos, blocker.clone());
    }
    r.undo_mut().clear();
    let mut h = handler();
    h.start_move(&mut r, &course(), 5, 2, 3, 2, FloatEditIntent::Move, 5);
    h.resume(&mut r, Some(0));
    let before = r.refresh_widgets_requests();
    h.resume(&mut r, Some(0));
    assert_eq!(h.outcome(), Some(Outcome::Saved));
    assert_eq!(r.refresh_widgets_requests(), before + 1);
}

#[test]
fn float_occurrence_move_concurrent_change_rejects_as_stale() {
    let mut r = repo();
    seed(&mut r);
    let mut h = handler();
    h.start_move(&mut r, &course(), 5, 2, 3, 2, FloatEditIntent::Move, 5);
    // 挂起期间并发改库(另一端编辑)。
    let changed = Course {
        room: "C303".into(),
        ..course()
    };
    {
        let mut daos = SqliteDaos::new(r.connection());
        CourseDao::insert_keep_id(&mut daos, changed.clone());
    }
    h.resume(&mut r, Some(0));
    assert_eq!(h.outcome(), Some(Outcome::Stale));
    assert_eq!(r.get_courses(1), vec![changed]);
}

#[test]
fn float_occurrence_delete_needs_destructive_confirm_then_lands_once() {
    let mut r = repo();
    seed(&mut r);
    let mut h = handler();
    h.start_delete(&mut r, &course(), 5);
    let q = h.dialogs.question.as_ref().unwrap();
    assert_eq!(q.title, "删除本次课程");
    assert!(q.destructive);
    assert!(q.message.contains("Math\n2026-10-05 · 第1-2节"));
    let before = r.refresh_widgets_requests();
    h.resume_delete(&mut r, Some(0));
    assert_eq!(h.outcome(), Some(Outcome::Saved));
    assert_eq!(r.refresh_widgets_requests(), before + 1);
    let rows = r.get_courses(1);
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|c| !c.in_week(5)));
}

#[test]
fn float_occurrence_delete_cancel_is_zero_write() {
    let mut r = repo();
    seed(&mut r);
    let mut h = handler();
    h.start_delete(&mut r, &course(), 5);
    h.resume_delete(&mut r, None);
    assert_eq!(h.outcome(), Some(Outcome::Canceled));
    assert_eq!(r.get_courses(1), vec![course()]);
    assert_eq!(r.refresh_widgets_requests(), 0);
}

// ---- C/D 契约在已锁 float_drag 模型上的消费序 ----

#[test]
fn float_drop_submit_contract_saved_dismisses_rejected_springs_back() {
    // C 契约(网格松手): saved → dismiss; 否决 → spring_float_back。
    let mut state = CourseFloatState {
        course: Some(course()),
        dragging: true,
        snap_x: 40.0,
        snap_y: 80.0,
        ..Default::default()
    };
    state.begin_move_submit();
    assert!(!state.dragging);
    assert_eq!((state.x, state.y), (40.0, 80.0));
    // saved 分支。
    state.dismiss();
    assert!(state.course.is_none());
    // 否决分支(重来一次)。
    let mut state2 = CourseFloatState {
        course: Some(course()),
        dragging: true,
        ..Default::default()
    };
    state2.begin_move_submit();
    let tick_before = state2.return_tick;
    state2.spring_float_back();
    assert!(state2.course.is_some(), "否决 → 弹回原位浮着");
    assert_eq!(state2.return_tick, tick_before + 1);
}

#[test]
fn float_pending_resize_contract_saved_dismisses_rejected_reverts_span() {
    // D 契约(空白点击提交 pending 拉伸): saved → dismiss; 否决 → revert_span。
    let mut state = CourseFloatState {
        course: Some(course()),
        start_node: 1,
        end_node: 2,
        origin_start_node: 1,
        origin_end_node: 2,
        y: 10.0,
        height: 60.0,
        origin_y: 10.0,
        origin_height: 60.0,
        ..Default::default()
    };
    // 拉伸到 1..4。
    state.end_node = 4;
    state.height = 120.0;
    let outcome = state.pending_resize_outcome();
    assert!(matches!(
        outcome,
        sleepy_app::screens::schedule::float_drag::PendingResizeOutcome::Submit {
            day: 1,
            node: 1,
            step: 4
        }
    ));
    state.revert_span();
    assert_eq!((state.start_node, state.end_node), (1, 2));
    assert_eq!((state.y, state.height), (10.0, 60.0));
    assert_eq!((state.snap_y, state.snap_height), (10.0, 60.0));
}
