//! 课程编辑批义务 2: OccurrenceRoomEditPipelineTest(5 例)与
//! OccurrenceNodeSliderPipelineTest(5 例)搬入。
//! Compose 语义树折算为模型+内存 SQLite 管线(控制器裁决): dismissed 是
//! saveOccurrence 返 true 的唯一终态信号; 滑杆/文本框存在性以 standard_range
//! 判定锁; 幽灵生命周期以基线重算锁。

use std::cell::Cell;
use std::rc::Rc;

use chrono::NaiveDate;
use sleepy_app::host::repo::Repo;
use sleepy_app::screens::edit::course_occurrence::resolve;
use sleepy_app::screens::edit::occurrence_editor::{
    node_summary, range_ghost_visible, slider_display, standard_range, OccurrenceEditor,
};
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

fn seed(r: &mut Repo<JsonFilePrefs, impl Fn() -> i64 + Clone>, c: Course) {
    let tid = r.insert_table(table()).unwrap();
    assert_eq!(tid, 1);
    {
        let mut daos = SqliteDaos::new(r.connection());
        CourseDao::insert_keep_id(&mut daos, c);
    }
    r.undo_mut().clear();
}

fn show(r: &mut Repo<JsonFilePrefs, impl Fn() -> i64 + Clone>, c: &Course) -> OccurrenceEditor {
    let occ = resolve(c, date("2026-10-05"), &[]).unwrap();
    OccurrenceEditor::new(occ, table(), true)
}

// ---- OccurrenceRoomEditPipelineTest ----

#[test]
fn occurrence_room_field_seeds_from_course_and_saves_only_this_occurrence_to_the_new_room() {
    let mut r = repo();
    seed(&mut r, course());
    let mut ed = show(&mut r, &course());
    assert_eq!(ed.room, "A101");
    ed.room = "B202".into();
    ed.save(&mut r, false);
    assert!(ed.dismissed);
    let rows = r.get_courses(1);
    assert_eq!(rows.len(), 3);
    let remaining = rows.iter().find(|c| c.id == 7).unwrap();
    assert_eq!(remaining.room, "A101");
    assert!(remaining.in_week(1) && remaining.in_week(4));
    assert!(!remaining.in_week(5), "第 5 周必须已从剩余行移除");
    let moved = rows
        .iter()
        .find(|c| c.start_week == 5 && c.end_week == 5)
        .unwrap();
    assert_eq!(moved.room, "B202");
    assert_eq!((moved.start_node, moved.step), (1, 2));
    assert!(r.restore_last_snapshot());
    assert_eq!(r.get_courses(1), vec![course()]);
}

#[test]
fn occurrence_room_keeping_room_verbatim_merges_back_into_one_row() {
    let mut r = repo();
    seed(&mut r, course());
    let mut ed = show(&mut r, &course());
    ed.save(&mut r, false);
    assert!(ed.dismissed);
    assert_eq!(r.get_courses(1), vec![course()]);
}

#[test]
fn occurrence_room_dirty_stored_room_left_byte_identical_when_untouched_so_row_merges_back() {
    let mut r = repo();
    let dirty = Course {
        room: "A101 ".into(),
        ..course()
    };
    seed(&mut r, dirty.clone());
    let mut ed = show(&mut r, &dirty);
    ed.save(&mut r, false);
    assert!(ed.dismissed);
    let rows = r.get_courses(1);
    assert_eq!(rows.len(), 1, "未改地点必须并回一条, 不得半 trim 拆行");
    assert_eq!(rows[0].room, "A101 ");
}

#[test]
fn occurrence_room_editing_room_normalizes_leading_and_trailing_whitespace() {
    let mut r = repo();
    let dirty = Course {
        room: "A101 ".into(),
        ..course()
    };
    seed(&mut r, dirty.clone());
    let mut ed = show(&mut r, &dirty);
    ed.room = " B202 ".into();
    ed.save(&mut r, false);
    assert!(ed.dismissed);
    let moved = r
        .get_courses(1)
        .into_iter()
        .find(|c| c.start_week == 5 && c.end_week == 5)
        .unwrap();
    assert_eq!(moved.room, "B202");
}

#[test]
fn occurrence_room_concurrent_room_change_rejects_the_save_as_stale() {
    let mut r = repo();
    seed(&mut r, course());
    let mut ed = show(&mut r, &course());
    ed.room = "B202".into();
    // 打开弹窗后并发改库(模拟另一端编辑)。
    let changed = Course {
        room: "C303".into(),
        ..course()
    };
    {
        let mut daos = SqliteDaos::new(r.connection());
        CourseDao::insert_keep_id(&mut daos, changed.clone());
    }
    ed.save(&mut r, false);
    assert_eq!(
        ed.error.as_deref(),
        Some("课程或作息已变化，请关闭后重新选择课程。")
    );
    assert_eq!(r.get_courses(1), vec![changed]);
    assert!(!ed.dismissed, "STALE 拒绝不得走 onDismiss");
}

// ---- OccurrenceNodeSliderPipelineTest(模型面) ----

fn slider_course(start_node: i32, step: i32, irregular: bool) -> Course {
    Course {
        id: 7,
        table_id: 1,
        group_id: "math".into(),
        course_name: "GestureMath".into(),
        day: 2,
        start_node,
        step,
        start_week: 1,
        end_week: 16,
        week_type: 0,
        color: "#FF6750A4".into(),
        is_irregular_node: irregular,
        ..Course::default()
    }
}

fn show_slider(c: Course) -> OccurrenceEditor {
    let occ = resolve(&c, date("2026-09-08"), &[]).unwrap();
    OccurrenceEditor::new(occ, table(), true)
}

#[test]
fn occurrence_slider_standard_course_replaces_both_fields_with_slider() {
    let ed = show_slider(slider_course(3, 2, false));
    assert!(ed.standard_range, "标准区间卡: 滑杆在, 两文本框整体消失");
    assert_eq!(ed.display_range(), (3, 4));
    assert_eq!(node_summary(3, 4), "第 3–4 节（共 2 节）");
}

#[test]
fn occurrence_slider_no_ghost_at_rest_appears_on_drag_away_and_back_hides() {
    let mut ed = show_slider(slider_course(3, 2, false));
    assert!(!ed.ghost_visible(), "基线=打开时刻区间, 静置不得有幽灵");
    ed.set_slider_values(3, 6);
    assert_eq!(node_summary(3, 6), "第 3–6 节（共 4 节）");
    assert!(ed.ghost_visible(), "拖离基线后幽灵必须出现");
    ed.set_slider_values(3, 4);
    assert!(!ed.ghost_visible(), "原路拖回基线幽灵必须消失");
}

#[test]
fn occurrence_slider_reopen_recomputes_baseline_ghost_gone() {
    let c = slider_course(3, 2, false);
    let mut ed = show_slider(c.clone());
    ed.set_slider_values(3, 6);
    assert!(ed.ghost_visible());
    // 离页重开: 整棵子树拆走重建, remember(course) 基线随实体重算。
    let ed2 = show_slider(c);
    assert!(!ed2.ghost_visible(), "重开即基线重算, 幽灵不得残留");
}

#[test]
fn occurrence_slider_irregular_node_keeps_text_fields_no_slider() {
    let ed = show_slider(slider_course(3, 2, true));
    assert!(!ed.standard_range, "非常规路径: 滑杆不存在, 两文本框保留");
    // 非常规路径永不接幽灵(无滑杆即无幽灵层)。
    assert!(!range_ghost_visible(ed.display_range(), None));
}

#[test]
fn occurrence_slider_out_of_domain_start_keeps_text_fields_no_slider() {
    let ed = show_slider(slider_course(13, 1, false));
    assert!(!ed.standard_range, "起始节落标准连续域外 → 文本框保留");
}

#[test]
fn occurrence_slider_display_clamps_dirty_data_like_baseline() {
    // 显示口径夹取: nodeEnd 下界=nodeStart ⇒ count ≥ 1 恒成立。
    assert_eq!(slider_display(0, 2, 12), (1, 1));
    assert_eq!(slider_display(11, 4, 12), (11, 12));
    assert_eq!(slider_display(13, 1, 12), (12, 12));
    assert_eq!(slider_display(3, -5, 12), (3, 3));
}

// ---- 修复轮 2 P2: 日期行编辑闸(SetDate 生产发射点的解析/变更判据) ----

#[test]
fn occurrence_editor_date_edit_gate_parses_and_emits_only_on_valid_change() {
    use sleepy_app::render::edit_paint::{date_edit_action, OccurrenceEditAction};
    let current = date("2026-09-21");
    // 合法且变更 → SetDate。
    assert_eq!(
        date_edit_action("2026-09-23", current),
        Some(OccurrenceEditAction::SetDate(date("2026-09-23")))
    );
    // 同值不发射(避免每帧重复动作)。
    assert_eq!(date_edit_action("2026-09-21", current), None);
    // 非法格式/非法日期不发射(基线 DatePicker selectableDates 拒非法)。
    assert_eq!(date_edit_action("2026-9-23", current), None);
    assert_eq!(date_edit_action("bad", current), None);
    assert_eq!(date_edit_action("2026-02-31", current), None);
}
