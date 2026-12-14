//! 课程编辑批义务 2: SameNameCoursePromptTest(5 例)与 SameNameCourseTest
//! 同名提示契约(位置/顺序/口径/范围/禁用/焦点/编辑不提示)搬入。
//! Compose 语义树折算为模型断言(控制器裁决); 色值/读屏像素/键盘真实拉起归 CI。

use std::cell::Cell;
use std::rc::Rc;

use sleepy_app::host::repo::Repo;
use sleepy_app::screens::edit::course_editor::CourseEditor;
use sleepy_app::screens::edit::meeting_block::find_same_name_course;
use sleepy_app::screens::edit::same_name::{LiveRegion, PromptAction, SameNameCoursePrompt};
use sleepy_app::render::strings::resolve_string;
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
    Repo::new(open_memory().unwrap(), AppPrefs::new(JsonFilePrefs::in_memory()), now)
}

fn table() -> TimeTable {
    TimeTable {
        id: 1, name: "Table".into(), start_date: "2026-09-07".into(),
        max_week: 16, created_at: 0, is_default: true, ..TimeTable::default()
    }
}

fn row(id: i64, name: &str) -> Course {
    Course {
        id, table_id: 1, group_id: format!("g{id}"), course_name: name.into(),
        day: 1, start_node: 1, step: 2, start_week: 1, end_week: 16, week_type: 0,
        color: "#FF3399DD".into(), ..Course::default()
    }
}

fn seed(r: &mut Repo<JsonFilePrefs, impl Fn() -> i64 + Clone>, courses: &[Course]) {
    let tid = r.insert_table(table()).unwrap();
    assert_eq!(tid, 1);
    let mut daos = SqliteDaos::new(r.connection());
    for c in courses {
        CourseDao::insert_keep_id(&mut daos, c.clone());
    }
    // 基线 @Before UndoManager.clear(): 播种不算用户撤回步。
    r.undo_mut().clear();
}

// ---- SameNameCoursePromptTest(模型面) ----

#[test]
fn prompt_text_is_single_paragraph_no_forced_newline() {
    let msg = resolve_string("course_name_exists");
    assert!(!msg.contains('\n'), "提示文字不应强制换行");
    assert!(!msg.is_empty());
}

#[test]
fn prompt_rename_comes_before_modifying_the_existing_course() {
    let actions = SameNameCoursePrompt::actions();
    assert_eq!(actions[0], PromptAction::Rename);
    assert_eq!(actions[1], PromptAction::ModifyExisting);
}

#[test]
fn prompt_each_button_sends_its_own_action() {
    // 先点修改 → 只 modified; 再点改名 → renamed 也 1。动作不对调。
    assert_eq!(SameNameCoursePrompt::action_of(1), Some(PromptAction::ModifyExisting));
    assert_eq!(SameNameCoursePrompt::action_of(0), Some(PromptAction::Rename));
    let modify = SameNameCoursePrompt::modify_effect();
    assert!(!modify.request_name_focus && !modify.show_keyboard);
    let rename = SameNameCoursePrompt::rename_effect();
    assert!(rename.request_name_focus && rename.show_keyboard);
}

#[test]
fn prompt_tapping_rename_also_brings_the_keyboard_back() {
    assert!(!SameNameCoursePrompt::modify_effect().show_keyboard, "修改不拉键盘");
    assert!(SameNameCoursePrompt::rename_effect().show_keyboard, "改名拉键盘");
    assert!(SameNameCoursePrompt::rename_effect().request_name_focus, "改名光标回课名框");
}

#[test]
fn prompt_screen_reader_watches_the_warning_line_itself() {
    assert_eq!(SameNameCoursePrompt::live_region_of_message_only(), LiveRegion::Polite);
}

// ---- SameNameCourseTest 同名契约 ----

#[test]
fn same_name_prompt_ignores_case_and_surrounding_spaces() {
    let existing = vec![row(1, "线性代数"), row(2, "Math 101")];
    assert_eq!(find_same_name_course(&existing, " math 101 ").map(|c| c.id), Some(2));
    assert_eq!(find_same_name_course(&existing, "MATH 101").map(|c| c.id), Some(2));
    assert_eq!(find_same_name_course(&existing, " 线性代数 ").map(|c| c.id), Some(1));
}

#[test]
fn same_name_course_in_another_timetable_does_not_trigger_the_prompt() {
    let mut r = repo();
    // 当前表空; 另一表放同名课。
    seed(&mut r, &[]);
    let other = Course { table_id: 2, ..row(11, "Math") };
    {
        let tid = r.insert_table(TimeTable { id: 2, name: "Other".into(), ..table() }).unwrap();
        assert_eq!(tid, 2);
        let mut daos = SqliteDaos::new(r.connection());
        CourseDao::insert_keep_id(&mut daos, other);
    }
    let mut ed = CourseEditor::new(None, None, None, 12);
    ed.course_name = "Math".into();
    // 只看当前课表的课程。
    let current = r.get_courses(1);
    assert!(ed.same_name_course(&current).is_none());
    assert!(ed.can_save(&current));
}

#[test]
fn same_name_creating_stays_disabled_while_matching_and_comes_back_after_renaming() {
    let existing = vec![row(1, "Math")];
    let mut ed = CourseEditor::new(None, None, None, 12);
    ed.course_name = "Math".into();
    assert!(ed.same_name_course(&existing).is_some());
    assert!(!ed.can_save(&existing), "同名时创建不可点");
    ed.course_name = "Physics".into();
    assert!(ed.same_name_course(&existing).is_none());
    assert!(ed.can_save(&existing), "改名后恢复");
}

#[test]
fn same_name_tapping_rename_puts_cursor_back_in_name_field() {
    let eff = SameNameCoursePrompt::rename_effect();
    assert!(eff.request_name_focus);
    // 只是把光标放回去: 课名原样不动(模型不改 course_name)。
    let mut ed = CourseEditor::new(None, None, None, 12);
    ed.course_name = "Math".into();
    let before = ed.course_name.clone();
    let _ = SameNameCoursePrompt::rename_effect();
    assert_eq!(ed.course_name, before);
}

#[test]
fn same_name_modifying_existing_turns_page_into_editor_and_carries_typed_slot() {
    let mut r = repo();
    let existing = vec![
        Course { day: 3, start_node: 3, ..row(1, "Math") },
        Course { day: 5, start_node: 1, ..row(2, "Math") },
    ];
    seed(&mut r, &existing);
    let mut ed = CourseEditor::new(None, None, None, 12);
    ed.course_name = "Math".into();
    ed.blocks[0].days.push(7); // 首卡勾周日 → 算填过
    let same = ed.same_name_course(&existing).unwrap();
    let mut ed2 = ed.adopt(same, 12);
    assert!(ed2.editing_course.is_some(), "转成那门课的编辑页");
    // 带过来的卡排最后。
    let carried = ed2.blocks.last().unwrap();
    assert!(carried.days.contains(&7));
    // 转换本身不写库。
    assert_eq!(r.get_courses(1), existing);
    assert!(!r.undo().has_snapshot());
}

#[test]
fn same_name_editing_an_existing_course_never_shows_the_prompt() {
    let existing = vec![row(1, "Math")];
    let mut ed = CourseEditor::new(Some(existing[0].clone()), None, None, 12);
    ed.course_name = "Math".into();
    assert!(ed.same_name_course(&existing).is_none(), "编辑既有课不查同名");
    assert!(ed.can_save(&existing));
}

#[test]
fn same_name_compact_form_shows_prompt_too() {
    use sleepy_app::screens::edit::course_editor::InitialCourseSlot;
    let existing = vec![row(1, "Math")];
    let slot = InitialCourseSlot { table_id: 1, week: 5, day: 2, node: 3, step: 3 };
    let mut ed = CourseEditor::new(None, Some(slot), None, 12);
    assert!(!ed.show_full_editor);
    ed.course_name = "Math".into();
    assert!(ed.same_name_course(&existing).is_some(), "简版表单同样出提示");
    assert!(!ed.can_save(&existing));
}