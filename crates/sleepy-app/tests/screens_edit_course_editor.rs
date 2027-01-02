//! 课程编辑批义务 1/2: CourseEditor 保存管线与页面状态机锁。
//! 基线类: GroupColorSavePipelineTest(14 例) / EditCourseAddSlotTest(1 例) /
//! MeetingBlockHeaderLayoutTest(4 例模型面) / SingleOccurrenceCourseFormTest(4 例)。
//! Compose 语义树折算为模型+内存 SQLite 管线(控制器裁决); 色值/读屏/像素间距
//! 归 CI/金像(报告记档)。saved 是 onSaved 的唯一终态信号。

use std::cell::Cell;
use std::rc::Rc;

use chrono::NaiveDate;
use sleepy_app::host::repo::Repo;
use sleepy_app::screens::edit::course_editor::{
    fresh_block_id, is_untouched_blank_card, landing_block_index, saved_rows_of, CarriedDraft,
    CourseEditor, InitialCourseSlot,
};
use sleepy_app::screens::edit::meeting_block::MeetingBlockDraft;
use sleepy_core::db::open_memory;
use sleepy_core::migration::database::{CourseDao, SqliteDaos};
use sleepy_core::model::{course_color_mode, Course, TimeTable};
use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs};
use sleepy_core::time_table::DEFAULT_TIME_JSON;

const GROUP_COLOR: &str = "#FF3399DD";
const OWN_COLOR: &str = "#FFAA0000";
const UNSET: &str = "#FF6750A4";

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

fn today() -> NaiveDate {
    NaiveDate::parse_from_str("2026-10-05", "%Y-%m-%d").unwrap()
}

fn table() -> TimeTable {
    TimeTable {
        id: 1,
        name: "Table".into(),
        start_date: "2026-09-07".into(),
        max_week: 16,
        created_at: 0,
        is_default: true,
        ..TimeTable::default()
    }
}

fn row(id: i64, day: i32, node: i32, color: &str, mode: i32) -> Course {
    Course {
        id,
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

/// 基线 originals: 两行 GROUP、一行 CUSTOM、一行 AUTO。
fn originals() -> Vec<Course> {
    vec![
        row(1, 1, 1, GROUP_COLOR, course_color_mode::GROUP),
        row(2, 3, 3, GROUP_COLOR, course_color_mode::GROUP),
        row(3, 5, 5, OWN_COLOR, course_color_mode::CUSTOM),
        row(4, 2, 7, "", course_color_mode::AUTO),
    ]
}

fn seed(r: &mut Repo<JsonFilePrefs, impl Fn() -> i64 + Clone>, courses: &[Course]) {
    let tid = r.insert_table(table()).unwrap();
    assert_eq!(tid, 1);
    {
        let mut daos = SqliteDaos::new(r.connection());
        for c in courses {
            CourseDao::insert_keep_id(&mut daos, c.clone());
        }
    }
    r.undo_mut().clear();
}

fn same_set(a: &[Course], b: &[Course]) -> bool {
    let mut x = a.to_vec();
    let mut y = b.to_vec();
    x.sort_by_key(|c| c.id);
    y.sort_by_key(|c| c.id);
    x == y
}

/// show(editingCourse): 进编辑页 + 回填。
fn show_editing(
    r: &mut Repo<JsonFilePrefs, impl Fn() -> i64 + Clone>,
    editing: Option<Course>,
) -> CourseEditor {
    let time_json = r
        .get_table(1)
        .map(|t| t.time_json)
        .unwrap_or_else(|| DEFAULT_TIME_JSON.to_string());
    let mut ed = CourseEditor::new(editing, None, None, 12);
    ed.backfill(r, 1, &time_json);
    ed
}

/// 改组色: 选色 → 确认对话框 → 确认进草稿。
fn pick_and_confirm(ed: &mut CourseEditor, picked: &str) {
    ed.pending_group_color_hex = Some(picked.into());
    ed.confirm_group_color();
}

fn save(r: &mut Repo<JsonFilePrefs, impl Fn() -> i64 + Clone>, ed: &mut CourseEditor) {
    let t = r.get_table(1).unwrap();
    ed.perform_save(r, Some(1), Some(&t), "new-group-uuid", None, today());
}

// ---- GroupColorSavePipelineTest ----

#[test]
fn group_color_saving_after_changing_keeps_new_color_on_rows_that_follow_the_group() {
    let mut r = repo();
    seed(&mut r, &originals());
    let mut ed = show_editing(&mut r, Some(originals()[0].clone()));
    assert_eq!(ed.saved_group_color_hex, GROUP_COLOR);
    let picked = "#FF00FF00";
    pick_and_confirm(&mut ed, picked);
    assert_eq!(ed.group_source_color_hex(), picked, "确认后页面预览新色");
    save(&mut r, &mut ed);
    assert!(ed.saved);
    let rows = r.get_courses(1);
    assert_eq!(rows.iter().find(|c| c.id == 1).unwrap().color, picked);
    assert_eq!(rows.iter().find(|c| c.id == 2).unwrap().color, picked);
    let own = rows.iter().find(|c| c.id == 3).unwrap();
    assert_eq!(
        (own.color.as_str(), own.color_mode),
        (OWN_COLOR, course_color_mode::CUSTOM)
    );
    let auto = rows.iter().find(|c| c.id == 4).unwrap();
    assert_eq!(
        (auto.color.as_str(), auto.color_mode),
        ("", course_color_mode::AUTO)
    );
    // 改色与保存共用一份撤回快照: 撤回一次整体回到保存前。
    assert!(r.restore_last_snapshot());
    assert!(same_set(&r.get_courses(1), &originals()));
    assert!(!r.undo().has_snapshot());
}

#[test]
fn group_color_leaving_without_saving_discards_the_change() {
    let mut r = repo();
    seed(&mut r, &originals());
    let mut ed = show_editing(&mut r, Some(originals()[0].clone()));
    pick_and_confirm(&mut ed, "#FF00FF00");
    // onBack = 直接丢弃编辑器实例, 不触任何 repo 写。
    drop(ed);
    assert!(same_set(&r.get_courses(1), &originals()));
    assert!(!r.undo().has_snapshot(), "不保存就退出, 不得留下撤回快照");
}

#[test]
fn group_color_cancelling_confirmation_keeps_saved_color_even_after_saving() {
    let mut r = repo();
    seed(&mut r, &originals());
    let mut ed = show_editing(&mut r, Some(originals()[0].clone()));
    ed.pending_group_color_hex = Some("#FF00FF00".into());
    ed.cancel_group_color();
    assert_eq!(ed.group_source_color_hex(), GROUP_COLOR);
    assert!(same_set(&r.get_courses(1), &originals()));
    assert!(!r.undo().has_snapshot());
    save(&mut r, &mut ed);
    assert!(ed.saved);
    assert!(same_set(&r.get_courses(1), &originals()));
}

#[test]
fn group_color_saving_without_touching_leaves_every_row_byte_identical() {
    let mut r = repo();
    seed(&mut r, &originals());
    let mut ed = show_editing(&mut r, Some(originals()[0].clone()));
    save(&mut r, &mut ed);
    assert!(ed.saved);
    assert!(same_set(&r.get_courses(1), &originals()));
}

#[test]
fn group_color_slot_added_while_editing_follows_the_saved_group_color() {
    let mut r = repo();
    seed(&mut r, &originals());
    let mut ed = show_editing(&mut r, Some(originals()[0].clone()));
    ed.add_slot();
    save(&mut r, &mut ed);
    assert!(ed.saved);
    let rows = r.get_courses(1);
    let added = rows
        .iter()
        .find(|c| c.day == 2 && c.start_node == 3)
        .unwrap();
    assert_eq!(added.color_mode, course_color_mode::GROUP);
    assert_eq!(added.color, GROUP_COLOR);
    assert!(same_set(
        &rows
            .iter()
            .filter(|c| c.id <= 4)
            .cloned()
            .collect::<Vec<_>>(),
        &originals()
    ));
}

#[test]
fn group_color_saving_fills_rows_that_follow_the_group_without_a_color() {
    let mut r = repo();
    let mut rows = originals();
    rows.push(row(5, 4, 1, UNSET, course_color_mode::GROUP));
    seed(&mut r, &rows);
    let mut ed = show_editing(&mut r, Some(rows[0].clone()));
    save(&mut r, &mut ed);
    assert!(ed.saved);
    let after = r.get_courses(1);
    assert_eq!(after.iter().find(|c| c.id == 5).unwrap().color, GROUP_COLOR);
    assert!(same_set(
        &after
            .iter()
            .filter(|c| c.id <= 4)
            .cloned()
            .collect::<Vec<_>>(),
        &originals()
    ));
}

#[test]
fn group_color_slot_added_to_course_without_group_rows_takes_color_shown_as_group_color() {
    let mut r = repo();
    let existing = vec![
        row(1, 1, 1, OWN_COLOR, course_color_mode::CUSTOM),
        row(2, 3, 3, "", course_color_mode::AUTO),
    ];
    seed(&mut r, &existing);
    let mut ed = show_editing(&mut r, Some(existing[0].clone()));
    assert_eq!(
        ed.saved_group_color_hex, OWN_COLOR,
        "无 GROUP 行时组色源=第一节自己的颜色"
    );
    ed.add_slot();
    save(&mut r, &mut ed);
    assert!(ed.saved);
    let rows = r.get_courses(1);
    let added = rows
        .iter()
        .find(|c| c.day == 2 && c.start_node == 3)
        .unwrap();
    assert_eq!(added.color_mode, course_color_mode::GROUP);
    assert_eq!(added.color, OWN_COLOR);
    assert!(same_set(
        &rows
            .iter()
            .filter(|c| c.id <= 2)
            .cloned()
            .collect::<Vec<_>>(),
        &existing
    ));
}

#[test]
fn group_color_creating_course_applies_picked_color_to_rows_that_follow_the_group() {
    let mut r = repo();
    seed(&mut r, &[]);
    let mut ed = CourseEditor::new(None, None, None, 12);
    ed.course_name = "Physics".into();
    pick_and_confirm(&mut ed, "#FF00FF00");
    // 确认后只进草稿: 库里一行没有, 也不留撤回快照。
    assert!(r.get_courses(1).is_empty());
    assert!(!r.undo().has_snapshot());
    save(&mut r, &mut ed);
    assert!(ed.saved);
    let rows = r.get_courses(1);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].course_name, "Physics");
    assert_eq!(rows[0].color_mode, course_color_mode::GROUP);
    assert_eq!(rows[0].color, "#FF00FF00");
}

#[test]
fn group_color_creating_keeps_slot_on_automatic_color_automatic() {
    let mut r = repo();
    seed(&mut r, &[]);
    let mut ed = CourseEditor::new(None, None, None, 12);
    ed.course_name = "Physics".into();
    pick_and_confirm(&mut ed, "#FF00FF00");
    ed.toggle_block(1);
    ed.add_slot();
    ed.blocks[1].color_mode = course_color_mode::AUTO;
    save(&mut r, &mut ed);
    assert!(ed.saved);
    let rows = r.get_courses(1);
    assert_eq!(rows.iter().find(|c| c.day == 1).unwrap().color, "#FF00FF00");
    let auto = rows.iter().find(|c| c.day == 2).unwrap();
    assert_eq!(auto.color_mode, course_color_mode::AUTO);
    assert_eq!(auto.color, "");
}

#[test]
fn group_color_creating_keeps_slot_with_its_own_color_on_its_own_color() {
    let mut r = repo();
    seed(&mut r, &[]);
    let mut ed = CourseEditor::new(None, None, None, 12);
    ed.course_name = "Physics".into();
    pick_and_confirm(&mut ed, "#FF00FF00");
    ed.toggle_block(1);
    ed.add_slot();
    ed.blocks[1].color_mode = course_color_mode::CUSTOM;
    ed.blocks[1].color = "#FF123456".into();
    save(&mut r, &mut ed);
    assert!(ed.saved);
    let rows = r.get_courses(1);
    assert_eq!(rows.iter().find(|c| c.day == 1).unwrap().color, "#FF00FF00");
    let custom = rows.iter().find(|c| c.day == 2).unwrap();
    assert_eq!(custom.color_mode, course_color_mode::CUSTOM);
    assert_eq!(custom.color, "#FF123456");
}

#[test]
fn group_color_leaving_new_course_page_without_creating_discards_the_change() {
    let mut r = repo();
    seed(&mut r, &[]);
    let mut ed = CourseEditor::new(None, None, None, 12);
    ed.course_name = "Physics".into();
    pick_and_confirm(&mut ed, "#FF00FF00");
    drop(ed);
    assert!(r.get_courses(1).is_empty());
    assert!(!r.undo().has_snapshot(), "不创建就退出, 不得留下撤回快照");
}

#[test]
fn group_color_cancelling_in_new_page_keeps_automatic_even_after_creating() {
    let mut r = repo();
    seed(&mut r, &[]);
    let mut ed = CourseEditor::new(None, None, None, 12);
    ed.course_name = "Physics".into();
    ed.pending_group_color_hex = Some("#FF00FF00".into());
    ed.cancel_group_color();
    assert!(r.get_courses(1).is_empty());
    save(&mut r, &mut ed);
    assert!(ed.saved);
    let created = &r.get_courses(1)[0];
    assert_eq!(created.color_mode, course_color_mode::GROUP);
    assert!(!sleepy_app::theme::course_color::has_custom_color(created));
}

#[test]
fn group_color_untouched_default_card_is_not_added_to_the_existing_course() {
    let mut r = repo();
    let existing: Vec<Course> = originals().into_iter().filter(|c| c.day != 1).collect();
    seed(&mut r, &existing);
    let mut ed = CourseEditor::new(None, None, None, 12);
    ed.course_name = "Math".into();
    let same = ed.same_name_course(&existing).unwrap();
    let mut ed2 = ed.adopt(same, 12);
    let tj = r.get_table(1).unwrap().time_json;
    ed2.backfill(&r, 1, &tj);
    save(&mut r, &mut ed2);
    assert!(ed2.saved);
    assert!(same_set(&r.get_courses(1), &existing));
}

#[test]
fn group_color_untouched_default_card_does_not_clash_with_slot_course_already_has() {
    let mut r = repo();
    let existing: Vec<Course> = originals()
        .into_iter()
        .map(|c| {
            if c.day == 1 {
                Course {
                    room: "A101".into(),
                    teacher: "Ms. Li".into(),
                    note: "Bring the book".into(),
                    color: OWN_COLOR.into(),
                    color_mode: course_color_mode::CUSTOM,
                    ..c
                }
            } else {
                c
            }
        })
        .collect();
    seed(&mut r, &existing);
    let mut ed = CourseEditor::new(None, None, None, 12);
    ed.course_name = "Math".into();
    let same = ed.same_name_course(&existing).unwrap();
    let mut ed2 = ed.adopt(same, 12);
    let tj = r.get_table(1).unwrap().time_json;
    ed2.backfill(&r, 1, &tj);
    save(&mut r, &mut ed2);
    assert!(ed2.saved, "保存应直接完成, 没动过的空白卡不撞车");
    assert!(same_set(&r.get_courses(1), &existing));
}

#[test]
fn group_color_second_slot_added_but_never_filled_is_not_carried_either() {
    let mut r = repo();
    let existing: Vec<Course> = originals().into_iter().filter(|c| c.day != 1).collect();
    seed(&mut r, &existing);
    let mut ed = CourseEditor::new(None, None, None, 12);
    ed.course_name = "Math".into();
    ed.blocks[0].days.push(7); // 首卡勾周日 → 算填过
    ed.add_slot(); // 第二张一直没填
    let same = ed.same_name_course(&existing).unwrap();
    let mut ed2 = ed.adopt(same, 12);
    let tj = r.get_table(1).unwrap().time_json;
    ed2.backfill(&r, 1, &tj);
    save(&mut r, &mut ed2);
    assert!(ed2.saved);
    let rows = r.get_courses(1);
    let added: Vec<&Course> = rows
        .iter()
        .filter(|c| !existing.iter().any(|e| e.id == c.id))
        .collect();
    let days: std::collections::HashSet<i32> = added.iter().map(|c| c.day).collect();
    assert_eq!(days, [1, 7].into_iter().collect());
    assert_eq!(added.len(), 2, "周一和周日各一行, 没有周二 3-4 节");
    assert!(same_set(
        &rows
            .iter()
            .filter(|c| existing.iter().any(|e| e.id == c.id))
            .cloned()
            .collect::<Vec<_>>(),
        &existing,
    ));
}

#[test]
fn group_color_only_slot_opens_expanded_and_stays_collapsed_after_slot_added() {
    let mut r = repo();
    let one = vec![row(1, 3, 3, GROUP_COLOR, course_color_mode::GROUP)];
    seed(&mut r, &one);
    let mut ed = show_editing(&mut r, Some(one[0].clone()));
    assert!(ed.blocks[0].expanded, "回填后落地展开命中卡");
    ed.toggle_block(ed.blocks[0].id);
    assert!(!ed.blocks[0].expanded);
    ed.add_slot();
    // 新增时段不触发重新落地 — 收起的卡不被强行撑开。
    assert!(!ed.blocks[0].expanded);
    assert!(ed.blocks[1].expanded);
}

#[test]
fn group_color_carried_card_stays_collapsed_after_slot_added_to_course_with_one_slot() {
    let mut r = repo();
    let one = vec![row(1, 3, 3, GROUP_COLOR, course_color_mode::GROUP)];
    seed(&mut r, &one);
    let mut ed = CourseEditor::new(None, None, None, 12);
    ed.course_name = "Math".into();
    ed.blocks[0].days.push(7);
    let same = ed.same_name_course(&one).unwrap();
    let mut ed2 = ed.adopt(same, 12);
    let tj = r.get_table(1).unwrap().time_json;
    ed2.backfill(&r, 1, &tj);
    // 带过来的卡排最后并落地展开。
    let carried = ed2.blocks.last().unwrap();
    assert!(carried.expanded);
    let carried_id = carried.id;
    ed2.toggle_block(carried_id);
    ed2.add_slot();
    assert!(
        !ed2.blocks
            .iter()
            .find(|b| b.id == carried_id)
            .unwrap()
            .expanded
    );
    assert!(ed2.blocks.last().unwrap().expanded);
}

// ---- EditCourseAddSlotTest ----

#[test]
fn edit_add_slot_validation_message_hangs_on_its_own_card_only() {
    let mut r = repo();
    let existing = vec![
        row(1, 1, 1, GROUP_COLOR, course_color_mode::GROUP),
        row(2, 3, 3, GROUP_COLOR, course_color_mode::GROUP),
    ];
    seed(&mut r, &existing);
    let mut ed = show_editing(&mut r, Some(existing[0].clone()));
    ed.add_slot();
    assert_eq!(ed.blocks.len(), 3);
    assert_eq!(ed.blocks[2].id, 3, "新卡编号接着已有往下排");
    ed.toggle_block(ed.blocks[0].id); // 收起时段 1
    ed.blocks[2].days.clear(); // 取消新卡唯一星期
    ed.toggle_block(3); // 收起新卡
    save(&mut r, &mut ed);
    let messages: Vec<&str> = ed
        .validation_issues
        .iter()
        .map(|i| i.message.as_str())
        .collect();
    assert_eq!(
        messages
            .iter()
            .filter(|m| **m == "时段 3 至少选择一天")
            .count(),
        1
    );
    assert!(ed.validation_issues.iter().all(|i| i.block_id == Some(3)));
    assert!(!ed.saved, "新卡没填完整, 保存被拦下");
    assert!(same_set(&r.get_courses(1), &existing), "库里一行不动");
}

// ---- MeetingBlockHeaderLayoutTest(模型面) ----

#[test]
fn header_layout_title_then_delete_then_chevron_targets_exist() {
    let mut r = repo();
    seed(&mut r, &originals());
    let ed = show_editing(&mut r, Some(originals()[0].clone()));
    assert!(ed.can_remove(), "多卡才有删除叉");
    assert!(ed
        .blocks
        .iter()
        .all(|b| !b.expanded || ed.auto_expanded_block_id == Some(b.id)));
}

#[test]
fn header_layout_single_block_keeps_only_trailing_chevron() {
    let mut r = repo();
    let one = vec![row(1, 3, 3, GROUP_COLOR, course_color_mode::GROUP)];
    seed(&mut r, &one);
    let ed = show_editing(&mut r, Some(one[0].clone()));
    assert!(!ed.can_remove(), "单卡无删除叉");
}

#[test]
fn header_layout_text_and_chevron_toggle_while_delete_only_removes() {
    let mut r = repo();
    seed(&mut r, &originals());
    let mut ed = show_editing(&mut r, Some(originals()[0].clone()));
    let id = ed.auto_expanded_block_id.unwrap();
    // 落地卡展开 → 点标题收起 → 点箭头展开。
    assert!(ed.blocks.iter().find(|b| b.id == id).unwrap().expanded);
    ed.toggle_block(id);
    assert!(!ed.blocks.iter().find(|b| b.id == id).unwrap().expanded);
    ed.toggle_block(id);
    assert!(ed.blocks.iter().find(|b| b.id == id).unwrap().expanded);
    let n = ed.blocks.len();
    ed.remove_block(id);
    assert_eq!(ed.blocks.len(), n - 1);
    // 删除只删卡 — 其他卡展开态不动。
    let other_expanded: Vec<bool> = ed.blocks.iter().map(|b| b.expanded).collect();
    ed.remove_block(ed.blocks[0].id);
    assert_eq!(
        ed.blocks.iter().map(|b| b.expanded).collect::<Vec<_>>(),
        other_expanded[1..].to_vec(),
    );
}

#[test]
fn header_layout_delete_leaves_expanded_header_expanded() {
    let mut r = repo();
    seed(&mut r, &originals());
    let mut ed = show_editing(&mut r, Some(originals()[0].clone()));
    let keep_id = ed.blocks[1].id;
    ed.toggle_block(keep_id);
    assert!(ed.blocks.iter().find(|b| b.id == keep_id).unwrap().expanded);
    let remove_id = ed.blocks[0].id;
    ed.remove_block(remove_id);
    assert!(
        ed.blocks.iter().find(|b| b.id == keep_id).unwrap().expanded,
        "删除别的卡不改本卡展开态"
    );
}

// ---- SingleOccurrenceCourseFormTest ----

fn slot() -> InitialCourseSlot {
    InitialCourseSlot {
        table_id: 1,
        week: 5,
        day: 2,
        node: 3,
        step: 3,
    }
}

#[test]
fn single_occurrence_name_alone_saves_only_the_selected_date_and_periods() {
    let mut r = repo();
    seed(&mut r, &[]);
    let mut ed = CourseEditor::new(None, Some(slot()), None, 12);
    assert!(!ed.show_full_editor, "空格子入口 = 简版表单");
    assert_eq!(ed.schedule_summary(&table()), "2026-10-06 · 周二 · 第3-5节");
    assert!(!ed.can_save(&[]), "课名空 → 保存不可点");
    ed.course_name = "Math".into();
    assert!(ed.can_save(&[]));
    save(&mut r, &mut ed);
    assert!(ed.saved);
    let rows = r.get_courses(1);
    assert_eq!(rows.len(), 1);
    let row = &rows[0];
    assert_eq!(row.course_name, "Math");
    assert_eq!((row.start_week, row.end_week), (5, 5));
    assert_eq!((row.day, row.start_node, row.step), (2, 3, 3));
    assert_eq!(
        (
            row.alias.as_str(),
            row.teacher.as_str(),
            row.room.as_str(),
            row.note.as_str()
        ),
        ("", "", "", "")
    );
    assert_eq!(row.fixed_date, None);
}

#[test]
fn single_occurrence_more_preserves_every_field_and_slot_without_saving_early() {
    let mut r = repo();
    seed(&mut r, &[]);
    let mut ed = CourseEditor::new(None, Some(slot()), None, 12);
    ed.course_name = "Math".into();
    ed.course_alias = "M".into();
    ed.blocks[0].teacher = "Teacher".into();
    ed.blocks[0].room = "A101".into();
    ed.blocks[0].note = "Bring a book".into();
    ed.blocks[0].color_mode = course_color_mode::CUSTOM;
    ed.blocks[0].color = UNSET.into();
    ed.show_more();
    assert!(ed.show_full_editor);
    assert!(r.get_courses(1).is_empty(), "更多不提前保存");
    save(&mut r, &mut ed);
    assert!(ed.saved);
    let rows = r.get_courses(1);
    let row = &rows[0];
    assert_eq!(row.course_name, "Math");
    assert_eq!(row.alias, "M");
    assert_eq!(row.teacher, "Teacher");
    assert_eq!(row.room, "A101");
    assert_eq!(row.note, "Bring a book");
    assert_eq!(row.color_mode, course_color_mode::CUSTOM);
    assert_eq!(row.color, UNSET);
    assert_eq!(
        (
            row.start_week,
            row.end_week,
            row.day,
            row.start_node,
            row.step
        ),
        (5, 5, 2, 3, 3)
    );
}

#[test]
fn single_occurrence_regular_add_entry_still_opens_full_editor() {
    let mut r = repo();
    seed(&mut r, &[]);
    let ed = CourseEditor::new(None, None, None, 12);
    assert!(ed.show_full_editor);
}

#[test]
fn single_occurrence_color_uses_group_auto_and_custom_modes() {
    let mut r = repo();
    seed(&mut r, &[]);
    let mut ed = CourseEditor::new(None, Some(slot()), None, 12);
    assert_eq!(ed.blocks[0].color_mode, course_color_mode::GROUP);
    // 开关 ON → AUTO; 再切自定义选色; 再切回 AUTO。
    ed.blocks[0].color_mode = course_color_mode::AUTO;
    ed.blocks[0].color_mode = course_color_mode::CUSTOM;
    ed.blocks[0].color = UNSET.into();
    ed.blocks[0].color_mode = course_color_mode::AUTO;
    ed.blocks[0].color = String::new();
    ed.course_name = "Auto course".into();
    save(&mut r, &mut ed);
    assert!(ed.saved);
    let row = &r.get_courses(1)[0];
    assert_eq!(row.color_mode, course_color_mode::AUTO);
    assert_eq!(row.color, "");
}

#[test]
fn single_occurrence_table_changed_rejects_save() {
    let mut r = repo();
    seed(&mut r, &[]);
    let mut ed = CourseEditor::new(None, Some(slot()), None, 12);
    ed.course_name = "Math".into();
    let t = r.get_table(1).unwrap();
    ed.perform_save(&mut r, Some(2), Some(&t), "uuid", None, today());
    assert_eq!(
        ed.save_error.as_deref(),
        Some("当前课表已变化，请返回后重新选择课位。")
    );
    assert!(!ed.saved);
}

// ---- 空白卡判等/落地纯函数 ----

#[test]
fn blank_card_identity_helpers_follow_baseline() {
    let mut b = MeetingBlockDraft::builder(1, vec![1], 1, 2, "08:00", "09:40").build();
    assert!(
        !is_untouched_blank_card(&b),
        "回填卡无 blankRows → 不算空白卡"
    );
    b.blank_rows = Some(saved_rows_of(&b));
    assert!(is_untouched_blank_card(&b));
    b.days.push(7);
    assert!(!is_untouched_blank_card(&b), "勾了周日就算填过");
    assert_eq!(fresh_block_id(&[]), 1);
    assert_eq!(fresh_block_id(std::slice::from_ref(&b)), 2);
    // landing: 带草稿落第一张带来的卡。
    let carried = CarriedDraft {
        blocks: vec![b.clone()],
        ..Default::default()
    };
    let mut other = MeetingBlockDraft::builder(9, vec![3], 3, 2, "10:00", "11:40").build();
    other.source_ids = vec![7];
    let blocks = vec![other, b];
    assert_eq!(landing_block_index(&blocks, Some(&carried), None), 1);
    assert_eq!(
        landing_block_index(&blocks, None, Some(&row(7, 3, 3, "", 0))),
        0
    );
}
// ---- 修复轮 1 P1 接线: 调色盘两段式/逐卡周次与节次/非常规弹层/每卡颜色 ----

#[test]
fn group_color_picker_two_stage_confirm_then_draft() {
    // 基线 :581-599: 先 ColorPickerDialog 选色暂存 pendingGroupColorHex, 再确认进草稿。
    let mut ed = CourseEditor::new(None, None, None, 12);
    ed.open_group_picker();
    assert!(ed.group_picker.is_some(), "改组色先开调色盘, 禁直落常量");
    ed.group_picker.as_mut().unwrap().set_hue(120.0);
    let picked = ed.confirm_picker();
    assert!(ed.group_picker.is_none());
    assert_eq!(ed.pending_group_color_hex.as_deref(), Some(picked.as_str()));
    assert!(
        ed.draft_group_color_hex.is_none(),
        "调色盘确认只进 pending, 未进草稿"
    );
    ed.confirm_group_color();
    assert_eq!(ed.draft_group_color_hex.as_deref(), Some(picked.as_str()));
}

#[test]
fn block_week_type_switch_seeds_custom_selection_once() {
    let mut ed = CourseEditor::new(None, None, None, 12);
    ed.blocks[0].start_week = 3;
    ed.blocks[0].end_week = 5;
    ed.set_week_type(1, 3, 16);
    assert_eq!(
        ed.blocks[0].selected_weeks,
        vec![3, 4, 5],
        "首次切按周次以起止周为初值"
    );
    ed.toggle_week_on_block(1, 9, 16);
    assert_eq!(ed.blocks[0].selected_weeks, vec![3, 4, 5, 9]);
    assert_eq!(
        (ed.blocks[0].start_week, ed.blocks[0].end_week),
        (3, 9),
        "跨度随选中周更新"
    );
    ed.set_week_type(1, 0, 16);
    ed.set_week_type(1, 3, 16);
    assert_eq!(
        ed.blocks[0].selected_weeks,
        vec![3, 4, 5, 9],
        "已有显式选择不被重播种"
    );
}

#[test]
fn block_node_slider_writeback_and_summary_consume_locked_model() {
    use sleepy_app::screens::edit::meeting_block::MeetingBlockDraft;
    let mut b = MeetingBlockDraft::builder(1, vec![1], 11, 4, "08:00", "09:40").build();
    let (s, e) =
        sleepy_app::screens::edit::occurrence_editor::slider_display(b.start_node, b.step, 12);
    assert_eq!((s, e), (11, 12), "显示口径夹取(落库仍按原值)");
    b.start_node = s;
    b.step = e - s + 1;
    assert_eq!((b.start_node, b.step), (11, 2));
}

#[test]
fn irregular_node_toggle_opens_picker_and_deselect_reclaims_owned_insert() {
    let mut ed = CourseEditor::new(None, None, None, 12);
    ed.toggle_irregular_node(1, true);
    assert_eq!(ed.edge_pick_target, Some(1), "开启非常规节次 → 候选弹层");
    assert!(ed.blocks[0].is_irregular_node);
    // 新建槽位确认: 暂存 insert 记归属 + 卡绑槽位。
    let candidates = ed.edge_candidates(Some(DEFAULT_TIME_JSON));
    let new_before = candidates
        .iter()
        .find(|c| !c.exists && c.node <= 0)
        .unwrap()
        .clone();
    ed.open_new_slot(1, new_before.clone());
    ed.confirm_new_slot("07:30", "08:00");
    assert_eq!(ed.pending_edge_inserts.len(), 1);
    assert_eq!(ed.pending_edge_inserts[0].owner_block_id, 1);
    assert_eq!(ed.blocks[0].selected_edge_node, new_before.node);
    assert!(ed.new_slot_target.is_none());
    // 取消勾选且无他卡引用 → 回收暂存项(基线 :876-884)。
    ed.toggle_irregular_node(1, false);
    assert!(ed.pending_edge_inserts.is_empty(), "owned 暂存槽位回收");
    assert_eq!(ed.blocks[0].selected_edge_node, 0);
}

#[test]
fn slot_edit_confirm_replaces_same_node_entry() {
    let mut ed = CourseEditor::new(None, None, None, 12);
    ed.confirm_slot_edit(0, "07:00", "07:40");
    ed.confirm_slot_edit(0, "07:10", "07:50");
    assert_eq!(ed.pending_edge_edits.len(), 1, "同节点旧编辑项覆盖");
    assert_eq!(ed.pending_edge_edits[0].start, "07:10");
}

#[test]
fn irregular_time_toggle_prefills_effective_range_and_clears_on_off() {
    let mut ed = CourseEditor::new(None, None, None, 12);
    ed.blocks[0].start_time = String::new();
    ed.blocks[0].end_time = String::new();
    ed.toggle_irregular_time(1, true, DEFAULT_TIME_JSON);
    assert_eq!(ed.blocks[0].start_time, "08:00", "首次开启预填本卡生效时间");
    assert_eq!(ed.blocks[0].duration_text, "100", "派生时长文本");
    ed.toggle_irregular_time(1, false, DEFAULT_TIME_JSON);
    assert!(!ed.blocks[0].is_irregular_time);
    assert_eq!(ed.blocks[0].start_time, "");
    assert_eq!(ed.blocks[0].duration_text, "");
}

#[test]
fn block_color_switch_and_custom_picker_flow() {
    let mut ed = CourseEditor::new(None, None, None, 12);
    ed.set_block_color_mode(1, course_color_mode::AUTO);
    assert_eq!(ed.blocks[0].color_mode, course_color_mode::AUTO);
    ed.open_block_picker(1);
    assert!(ed.block_picker.is_some());
    ed.block_picker.as_mut().unwrap().1.set_hue(0.0);
    ed.confirm_block_picker();
    assert!(ed.block_picker.is_none());
    assert_eq!(ed.blocks[0].color_mode, course_color_mode::CUSTOM);
    assert!(ed.blocks[0].color.starts_with("#FF"));
}

/// 安卓 2264-2267: 切到 AUTO 同时清空本卡的固定色, 不留上一次 CUSTOM 的 hex。
#[test]
fn switching_block_to_auto_clears_custom_color() {
    let mut ed = CourseEditor::new(None, None, None, 12);
    ed.blocks[0].color_mode = course_color_mode::CUSTOM;
    ed.blocks[0].color = "#FFAA0000".to_string();
    ed.set_block_color_mode(1, course_color_mode::AUTO);
    assert_eq!(ed.blocks[0].color_mode, course_color_mode::AUTO);
    assert_eq!(ed.blocks[0].color, "", "切到自动应清空上一次的自定义色");
}

// ---- 修复轮 2 P3: 周次种子/toggle 域用课表 maxWeek(基线 :328/:1598/:1612), 非课程 end_week ----

#[test]
fn week_seed_and_toggle_use_table_max_week_not_course_end_week() {
    let mut ed = CourseEditor::new(None, None, None, 12);
    // 导入脏数据: 卡 end_week=40 越课表上界 16。
    ed.blocks[0].start_week = 14;
    ed.blocks[0].end_week = 40;
    ed.set_week_type(1, 3, 16);
    assert_eq!(
        ed.blocks[0].selected_weeks,
        vec![14, 15, 16],
        "种子夹进课表域 1..16, 不播越界周"
    );
    // toggle 域同样用课表 maxWeek: 勾 40(域外) → week_span_of 只计域内。
    ed.toggle_week_on_block(1, 40, 16);
    assert_eq!(
        (ed.blocks[0].start_week, ed.blocks[0].end_week),
        (14, 16),
        "跨度按域内选中周"
    );
    // 域内 toggle 正常。
    ed.toggle_week_on_block(1, 10, 16);
    assert_eq!((ed.blocks[0].start_week, ed.blocks[0].end_week), (10, 16));
}

// ---- 修复轮 2 P3: 每卡周次滑杆幽灵基线(基线 :1580-1583 initialStartWeek/initialEndWeek) ----

#[test]
fn block_week_slider_ghost_baseline_follows_initial_weeks() {
    use sleepy_app::screens::edit::occurrence_editor::range_ghost_visible;
    let mut r = repo();
    let one = vec![Course {
        start_week: 3,
        end_week: 9,
        ..row(1, 3, 3, GROUP_COLOR, course_color_mode::GROUP)
    }];
    seed(&mut r, &one);
    let ed = show_editing(&mut r, Some(one[0].clone()));
    let b = &ed.blocks[0];
    assert_eq!(
        (b.initial_start_week, b.initial_end_week),
        (Some(3), Some(9)),
        "回填卡带原周次快照"
    );
    // 静置: 显示区间 == 基线 → 无幽灵。
    assert!(!range_ghost_visible((3, 9), Some((3, 9))));
    // 拖离 → 有幽灵; 拖回 → 消失(与节次滑杆同判据)。
    assert!(range_ghost_visible((3, 12), Some((3, 9))));
    assert!(!range_ghost_visible((3, 9), Some((3, 9))));
    // 新卡无原值 → 永不画幽灵。
    let mut fresh = CourseEditor::new(None, None, None, 12);
    fresh.add_slot();
    let nb = fresh.blocks.last().unwrap();
    assert_eq!((nb.initial_start_week, nb.initial_end_week), (None, None));
    assert!(!range_ghost_visible((1, 16), None));
}
