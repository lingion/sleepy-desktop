//! 课程编辑批义务 3/5: 课程写方法落库引擎锁。
//! 基线 ScheduleRepository.kt:752-839 saveCourseDraft/saveOccurrence/
//! mergeMatchingCourseRows/deleteCourseGroup + data/diff/RowKeyDiffer 全 88 行。
//! 断言口径取自消费方基线测试(OccurrenceRoomEditPipelineTest 拆行/并回/STALE、
//! GroupColorSavePipelineTest 单撤回快照/不保存零写入)。

use std::cell::Cell;
use std::rc::Rc;

use sleepy_app::host::repo::Repo;
use sleepy_app::screens::edit::course_occurrence::resolve;
use sleepy_app::screens::edit::row_key_differ::{diff, RowKey};
use sleepy_core::db::open_memory;
use sleepy_core::migration::database::{CourseDao, SqliteDaos};
use sleepy_core::model::{course_color_mode, Course, TimeTable};
use sleepy_core::prefs::holiday::HolidayTransferEntry;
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

fn date(s: &str) -> chrono::NaiveDate {
    chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
}

/// 基线 OccurrenceRoomEditPipelineTest.table。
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

/// 基线 course: id7 周一 1-2 节 1-16 周 A101。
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

fn seed(r: &mut Repo<JsonFilePrefs, impl Fn() -> i64 + Clone>, courses: &[Course]) {
    let tid = r.insert_table(table()).unwrap();
    assert_eq!(tid, 1);
    let mut daos = SqliteDaos::new(r.connection());
    for c in courses {
        CourseDao::insert_keep_id(&mut daos, c.clone());
    }
    // 基线 @Before UndoManager.clear(): 播种(含 insertTable 捕获)不算用户撤回步。
    r.undo_mut().clear();
}

/// 基线 assertEquals(originals.toSet(), rows().toSet()) 的集合比较折算。
fn same_set(a: &[Course], b: &[Course]) -> bool {
    let mut x = a.to_vec();
    let mut y = b.to_vec();
    x.sort_by_key(|c| c.id);
    y.sort_by_key(|c| c.id);
    x == y
}

fn effective(r: &Repo<JsonFilePrefs, impl Fn() -> i64 + Clone>) -> TimeTable {
    let t = r.get_table(1).unwrap();
    let bound = t.period_table_id.and_then(|id| r.get_period(id));
    t.hydrated_with(bound.as_ref(), date("2026-10-05"))
}

// ---- RowKeyDiffer ----

#[test]
fn row_key_differ_matching_key_with_changed_fields_updates_in_place_keeping_server_id() {
    let server = vec![course()];
    let mut draft = course();
    draft.id = 0;
    draft.color = "#FF00FF00".into();
    let d = diff(&[draft.clone()], &server);
    assert!(d.to_insert.is_empty());
    assert!(d.to_delete.is_empty());
    assert_eq!(d.to_update, vec![Course { id: 7, ..draft }]);
}

#[test]
fn row_key_differ_identical_rows_are_skipped_entirely() {
    let server = vec![course()];
    let mut draft = course();
    draft.id = 0;
    let d = diff(&[draft], &server);
    assert!(d.to_insert.is_empty());
    assert!(d.to_update.is_empty());
    assert!(d.to_delete.is_empty());
}

#[test]
fn row_key_differ_room_and_teacher_are_identity_fields() {
    let server = vec![course()];
    let mut draft = course();
    draft.id = 0;
    draft.room = "B202".into();
    let d = diff(&[draft.clone()], &server);
    assert_eq!(d.to_insert, vec![draft]);
    assert_eq!(d.to_delete, vec![7]);
    assert!(d.to_update.is_empty());
}

#[test]
fn row_key_differ_unmatched_server_rows_are_deleted() {
    let server = vec![course()];
    let d = diff(&[], &server);
    assert_eq!(d.to_delete, vec![7]);
}

#[test]
fn row_key_differ_blank_group_falls_back_to_whole_insert_and_delete() {
    let mut s = course();
    s.group_id = " ".into();
    let mut draft = s.clone();
    draft.id = 0;
    draft.color = "#FF112233".into();
    let d = diff(&[draft.clone()], &[s]);
    assert_eq!(d.to_insert, vec![Course { id: 0, ..draft }]);
    assert_eq!(d.to_delete, vec![7]);
    assert!(d.to_update.is_empty());
}

#[test]
fn row_key_differ_alias_change_still_updates_though_not_in_key() {
    let server = vec![course()];
    let mut draft = course();
    draft.id = 0;
    draft.alias = "高数".into();
    let d = diff(&[draft.clone()], &server);
    assert_eq!(d.to_update, vec![Course { id: 7, ..draft }]);
}

#[test]
fn row_key_of_carries_nine_identity_fields() {
    let c = course();
    let k = RowKey::of(&c);
    assert_eq!(
        (k.day, k.start_node, k.step, k.start_week, k.end_week),
        (1, 1, 2, 1, 16)
    );
    assert_eq!(
        (k.week_type, k.room.as_str(), k.teacher.as_str()),
        (0, "A101", "")
    );
    assert_eq!(k.fixed_date, None);
}

// ---- saveOccurrence ----

#[test]
fn save_occurrence_room_edit_splits_remaining_and_only_this_week_gets_new_room() {
    let mut r = repo();
    seed(&mut r, &[course()]);
    let c = course();
    let occ = resolve(&c, date("2026-10-05"), &[]).unwrap();
    let mut replacement = c.clone();
    replacement.id = 0;
    replacement.room = "B202".into();
    replacement.start_week = 5;
    replacement.end_week = 5;
    replacement.week_type = 0;
    let snapshot = r.get_courses(1);
    let saved = r.save_occurrence(&occ, Some(replacement), &snapshot, &effective(&r), &[]);
    assert!(saved);
    let rows = r.get_courses(1);
    assert_eq!(rows.len(), 3);
    let remaining = rows.iter().find(|c| c.id == 7).unwrap();
    assert_eq!(remaining.room, "A101");
    assert!(remaining.in_week(1) && remaining.in_week(4));
    assert!(!remaining.in_week(5), "第 5 周必须已从剩余行移除");
    let moved = rows.iter().find(|c| c.room == "B202").unwrap();
    assert_eq!((moved.start_node, moved.step), (1, 2));
    // 一次撤回回到拆分前的整条原行。
    assert!(r.restore_last_snapshot());
    assert_eq!(r.get_courses(1), vec![course()]);
}

#[test]
fn save_occurrence_keeping_room_verbatim_merges_back_into_one_row() {
    let mut r = repo();
    seed(&mut r, &[course()]);
    let c = course();
    let occ = resolve(&c, date("2026-10-05"), &[]).unwrap();
    let mut replacement = c.clone();
    replacement.id = 0;
    replacement.start_week = 5;
    replacement.end_week = 5;
    replacement.week_type = 0;
    let snapshot = r.get_courses(1);
    assert!(r.save_occurrence(&occ, Some(replacement), &snapshot, &effective(&r), &[]));
    assert_eq!(r.get_courses(1), vec![course()]);
}

#[test]
fn save_occurrence_dirty_stored_room_left_byte_identical_still_merges_back() {
    let mut r = repo();
    let dirty = Course {
        room: "A101 ".into(),
        ..course()
    };
    seed(&mut r, std::slice::from_ref(&dirty));
    let occ = resolve(&dirty, date("2026-10-05"), &[]).unwrap();
    let mut replacement = dirty.clone();
    replacement.id = 0;
    replacement.start_week = 5;
    replacement.end_week = 5;
    replacement.week_type = 0;
    let snapshot = r.get_courses(1);
    assert!(r.save_occurrence(&occ, Some(replacement), &snapshot, &effective(&r), &[]));
    let rows = r.get_courses(1);
    assert_eq!(rows.len(), 1, "未改地点必须并回一条, 不得半 trim 拆行");
    assert_eq!(rows[0].room, "A101 ");
}

#[test]
fn save_occurrence_concurrent_room_change_rejects_as_stale_with_zero_writes() {
    let mut r = repo();
    seed(&mut r, &[course()]);
    let c = course();
    let occ = resolve(&c, date("2026-10-05"), &[]).unwrap();
    let snapshot = r.get_courses(1);
    let expected_table = effective(&r);
    // 打开弹窗后并发改库里 room(模拟另一端编辑)。
    let changed = Course {
        room: "C303".into(),
        ..c.clone()
    };
    {
        let mut daos = SqliteDaos::new(r.connection());
        CourseDao::insert_keep_id(&mut daos, changed.clone());
    }
    let mut replacement = c.clone();
    replacement.room = "B202".into();
    replacement.start_week = 5;
    replacement.end_week = 5;
    let before = r.refresh_widgets_requests();
    assert!(!r.save_occurrence(&occ, Some(replacement), &snapshot, &expected_table, &[]));
    assert_eq!(r.get_courses(1), vec![changed]);
    assert_eq!(r.refresh_widgets_requests(), before, "STALE 拒绝零通知");
    assert!(!r.undo().has_snapshot(), "STALE 拒绝不留撤回快照");
}

#[test]
fn save_occurrence_delete_branch_removes_week_and_notifies_once() {
    let mut r = repo();
    seed(&mut r, &[course()]);
    let c = course();
    let occ = resolve(&c, date("2026-10-05"), &[]).unwrap();
    let snapshot = r.get_courses(1);
    let before = r.refresh_widgets_requests();
    assert!(r.save_occurrence(&occ, None, &snapshot, &effective(&r), &[]));
    let rows = r.get_courses(1);
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|c| !c.in_week(5)));
    assert_eq!(r.refresh_widgets_requests(), before + 1);
}

#[test]
fn save_occurrence_expected_transfer_mismatch_rejects() {
    let mut r = repo();
    seed(&mut r, &[course()]);
    let c = course();
    let occ = resolve(&c, date("2026-10-05"), &[]).unwrap();
    let snapshot = r.get_courses(1);
    let stale_transfers = vec![HolidayTransferEntry {
        source_date: date("2026-10-05"),
        target_date: date("2026-10-11"),
        segment_id: "h".into(),
    }];
    assert!(!r.save_occurrence(&occ, None, &snapshot, &effective(&r), &stale_transfers));
}

// ---- saveCourseDraft ----

fn draft_row(day: i32, node: i32, color: &str, mode: i32) -> Course {
    Course {
        id: 0,
        table_id: 1,
        group_id: "math".into(),
        course_name: "Math".into(),
        day,
        start_node: node,
        step: 2,
        start_week: 1,
        end_week: 16,
        week_type: 0,
        color: color.into(),
        color_mode: mode,
        ..Course::default()
    }
}

#[test]
fn save_course_draft_editing_group_updates_follow_rows_and_keeps_custom_auto() {
    let mut r = repo();
    let originals = vec![
        Course {
            id: 1,
            day: 1,
            start_node: 1,
            ..draft_row(1, 1, "#FF3399DD", course_color_mode::GROUP)
        },
        Course {
            id: 2,
            day: 3,
            start_node: 3,
            ..draft_row(3, 3, "#FF3399DD", course_color_mode::GROUP)
        },
        Course {
            id: 3,
            day: 5,
            start_node: 5,
            ..draft_row(5, 5, "#FFAA0000", course_color_mode::CUSTOM)
        },
        Course {
            id: 4,
            day: 2,
            start_node: 7,
            ..draft_row(2, 7, "", course_color_mode::AUTO)
        },
    ];
    seed(&mut r, &originals);
    let picked = "#FF00FF00";
    let drafts: Vec<Course> = originals
        .iter()
        .map(|c| {
            let mut d = Course { id: 0, ..c.clone() };
            if d.color_mode == course_color_mode::GROUP {
                d.color = picked.into();
            }
            d
        })
        .collect();
    let snapshot = r.get_courses(1);
    let before = r.refresh_widgets_requests();
    assert!(r.save_course_draft(
        &drafts,
        Some("math"),
        &snapshot,
        &effective(&r),
        &effective(&r).time_json,
        &[]
    ));
    let rows = r.get_courses(1);
    assert_eq!(rows.iter().find(|c| c.id == 1).unwrap().color, picked);
    assert_eq!(rows.iter().find(|c| c.id == 2).unwrap().color, picked);
    assert_eq!(rows.iter().find(|c| c.id == 3).unwrap().color, "#FFAA0000");
    assert_eq!(rows.iter().find(|c| c.id == 4).unwrap().color, "");
    assert_eq!(r.refresh_widgets_requests(), before + 1);
    // 改色与保存共用一份撤回快照: 撤回一次整体回到保存前。
    assert!(r.restore_last_snapshot());
    assert!(same_set(&r.get_courses(1), &originals));
    assert!(!r.undo().has_snapshot());
}

#[test]
fn save_course_draft_unchanged_draft_is_byte_identical_and_notifies_once() {
    let mut r = repo();
    let originals = vec![Course {
        id: 1,
        ..draft_row(1, 1, "#FF3399DD", course_color_mode::GROUP)
    }];
    seed(&mut r, &originals);
    let drafts: Vec<Course> = originals
        .iter()
        .map(|c| Course { id: 0, ..c.clone() })
        .collect();
    let before = r.refresh_widgets_requests();
    assert!(r.save_course_draft(
        &drafts,
        Some("math"),
        &r.get_courses(1),
        &effective(&r),
        &effective(&r).time_json,
        &[]
    ));
    assert_eq!(r.get_courses(1), originals);
    assert_eq!(
        r.refresh_widgets_requests(),
        before + 1,
        "基线 saved=true 无条件通知"
    );
}

#[test]
fn save_course_draft_stale_snapshot_rejects_with_zero_writes() {
    let mut r = repo();
    let originals = vec![Course {
        id: 1,
        ..draft_row(1, 1, "#FF3399DD", course_color_mode::GROUP)
    }];
    seed(&mut r, &originals);
    let drafts = vec![Course {
        color: "#FF00FF00".into(),
        ..draft_row(1, 1, "", course_color_mode::GROUP)
    }];
    let stale_snapshot: Vec<Course> = vec![];
    let before = r.refresh_widgets_requests();
    assert!(!r.save_course_draft(
        &drafts,
        Some("math"),
        &stale_snapshot,
        &effective(&r),
        &effective(&r).time_json,
        &[]
    ));
    assert_eq!(r.get_courses(1), originals);
    assert_eq!(r.refresh_widgets_requests(), before);
    assert!(!r.undo().has_snapshot());
}

#[test]
fn save_course_draft_new_course_assigns_group_and_persists_hues() {
    let mut r = repo();
    seed(&mut r, &[]);
    let drafts = vec![
        Course {
            group_id: String::new(),
            course_name: "Physics".into(),
            ..draft_row(1, 1, "#FF00FF00", course_color_mode::GROUP)
        },
        Course {
            group_id: String::new(),
            course_name: "Physics".into(),
            ..draft_row(3, 3, "#FF00FF00", course_color_mode::GROUP)
        },
    ];
    assert!(r.save_course_draft(
        &drafts,
        None,
        &[],
        &effective(&r),
        &effective(&r).time_json,
        &[]
    ));
    let rows = r.get_courses(1);
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].group_id, rows[1].group_id);
    assert!(!rows[0].group_id.is_empty());
}

#[test]
fn save_course_draft_time_json_change_writes_table_when_unbound() {
    let mut r = repo();
    seed(&mut r, &[]);
    let new_json = sleepy_core::time_table::insert_edge_node(
        &effective(&r).time_json,
        sleepy_core::time_table::EdgeClass::Before,
        "07:30",
        "08:00",
    );
    let drafts = vec![Course {
        start_node: 0,
        step: 1,
        is_irregular_node: true,
        ..draft_row(1, 1, "#FF3399DD", course_color_mode::GROUP)
    }];
    assert!(r.save_course_draft(&drafts, None, &[], &effective(&r), &new_json, &[]));
    assert_eq!(r.get_table(1).unwrap().time_json, new_json);
    let rows = r.get_courses(1);
    assert_eq!((rows[0].start_node, rows[0].step), (0, 1));
}

// ---- deleteCourseGroup ----

#[test]
fn delete_course_group_removes_group_and_notifies_once_with_single_undo() {
    let mut r = repo();
    let group_rows = vec![
        Course {
            id: 1,
            ..draft_row(1, 1, "#FF3399DD", course_color_mode::GROUP)
        },
        Course {
            id: 2,
            ..draft_row(3, 3, "#FF3399DD", course_color_mode::GROUP)
        },
    ];
    let other = Course {
        id: 3,
        group_id: "other".into(),
        course_name: "Other".into(),
        ..draft_row(5, 5, "#FFAA0000", course_color_mode::CUSTOM)
    };
    let mut all = group_rows.clone();
    all.push(other.clone());
    seed(&mut r, &all);
    let before = r.refresh_widgets_requests();
    r.delete_course_group(1, "math");
    assert_eq!(r.get_courses(1), vec![other]);
    assert_eq!(r.refresh_widgets_requests(), before + 1);
    assert!(r.restore_last_snapshot());
    assert!(same_set(&r.get_courses(1), &all));
}

#[test]
fn delete_course_group_blank_group_is_rejected_but_baseline_captures_first() {
    let mut r = repo();
    let blank = Course {
        id: 1,
        group_id: " ".into(),
        ..draft_row(1, 1, "#FF3399DD", course_color_mode::GROUP)
    };
    seed(&mut r, std::slice::from_ref(&blank));
    let before = r.refresh_widgets_requests();
    r.delete_course_group(1, " ");
    assert_eq!(r.get_courses(1), vec![blank], "空 groupId 拒删");
    assert_eq!(r.refresh_widgets_requests(), before, "拒删零通知");
    // 基线 :833 captureForUndo 在空组守卫之前 — 快照已捕获(缺陷原样保留)。
    assert!(r.undo().has_snapshot());
}
// ---- 修复轮 1 P2(升必修): 事务失败对位基线 catch → STALE, 禁 panic ----

fn block_delete_of(r: &Repo<JsonFilePrefs, impl Fn() -> i64 + Clone>, id: i64) {
    r.connection()
        .execute_batch(&format!(
            "CREATE TRIGGER block_delete BEFORE DELETE ON courses WHEN OLD.id = {id} \
             BEGIN SELECT RAISE(ABORT, 'blocked'); END;"
        ))
        .unwrap();
}

#[test]
fn save_occurrence_transaction_failure_returns_stale_not_panic() {
    // 基线 FloatOccurrenceHandler.kt:121-123 / OccurrenceEditor.kt:126 catch(e) → STALE/错误文案。
    let mut r = repo();
    seed(&mut r, &[course()]);
    let c = course();
    let occ = resolve(&c, date("2026-10-05"), &[]).unwrap();
    let snapshot = r.get_courses(1);
    let expected_table = effective(&r);
    block_delete_of(&r, c.id);
    let before = r.refresh_widgets_requests();
    let saved = r.save_occurrence(&occ, None, &snapshot, &expected_table, &[]);
    assert!(!saved, "事务失败 → STALE(false), 不得 panic");
    assert_eq!(r.get_courses(1), vec![course()], "回滚后库行原样");
    assert_eq!(r.refresh_widgets_requests(), before, "失败零通知");
}

#[test]
fn save_course_draft_transaction_failure_returns_stale_not_panic() {
    // 基线 performSave catch(e) → saveError 文案, 不崩。
    let mut r = repo();
    let originals = vec![Course {
        id: 1,
        ..draft_row(1, 1, "#FF3399DD", course_color_mode::GROUP)
    }];
    seed(&mut r, &originals);
    let drafts = vec![Course {
        day: 3,
        color: "#FF00FF00".into(),
        ..draft_row(3, 1, "", course_color_mode::GROUP)
    }];
    block_delete_of(&r, 1);
    let before = r.refresh_widgets_requests();
    let saved = r.save_course_draft(
        &drafts,
        Some("math"),
        &r.get_courses(1),
        &effective(&r),
        &effective(&r).time_json,
        &[],
    );
    assert!(!saved, "事务失败 → STALE(false), 不得 panic");
    assert_eq!(r.get_courses(1), originals, "回滚后库行原样");
    assert_eq!(r.refresh_widgets_requests(), before, "失败零通知");
}
