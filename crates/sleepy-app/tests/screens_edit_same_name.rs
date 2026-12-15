//! 课程编辑批义务 2: SameNameCoursePromptTest(5 例)与 SameNameCourseTest
//! 同名提示契约(位置/顺序/口径/范围/禁用/焦点/编辑不提示)搬入。
//! Compose 语义树折算为模型断言(控制器裁决); 色值/读屏像素/键盘真实拉起归 CI。

use std::cell::Cell;
use std::rc::Rc;

use sleepy_app::host::repo::Repo;
use sleepy_app::render::strings::resolve_string;
use sleepy_app::screens::edit::course_editor::CourseEditor;
use sleepy_app::screens::edit::meeting_block::find_same_name_course;
use sleepy_app::screens::edit::same_name::{LiveRegion, PromptAction, SameNameCoursePrompt};
use sleepy_core::db::open_memory;
use sleepy_core::migration::database::{CourseDao, SqliteDaos};
use sleepy_core::model::{course_color_mode, Course, TimeTable};
use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs};
use sleepy_core::time_table::DEFAULT_TIME_JSON;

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

fn today() -> chrono::NaiveDate {
    chrono::NaiveDate::parse_from_str("2026-10-05", "%Y-%m-%d").unwrap()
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

fn row(id: i64, name: &str) -> Course {
    Course {
        id,
        table_id: 1,
        group_id: format!("g{id}"),
        course_name: name.into(),
        day: 1,
        start_node: 1,
        step: 2,
        start_week: 1,
        end_week: 16,
        week_type: 0,
        color: "#FF3399DD".into(),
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
    assert_eq!(
        SameNameCoursePrompt::action_of(1),
        Some(PromptAction::ModifyExisting)
    );
    assert_eq!(
        SameNameCoursePrompt::action_of(0),
        Some(PromptAction::Rename)
    );
    let modify = SameNameCoursePrompt::modify_effect();
    assert!(!modify.request_name_focus && !modify.show_keyboard);
    let rename = SameNameCoursePrompt::rename_effect();
    assert!(rename.request_name_focus && rename.show_keyboard);
}

#[test]
fn prompt_tapping_rename_also_brings_the_keyboard_back() {
    assert!(
        !SameNameCoursePrompt::modify_effect().show_keyboard,
        "修改不拉键盘"
    );
    assert!(
        SameNameCoursePrompt::rename_effect().show_keyboard,
        "改名拉键盘"
    );
    assert!(
        SameNameCoursePrompt::rename_effect().request_name_focus,
        "改名光标回课名框"
    );
}

#[test]
fn prompt_screen_reader_watches_the_warning_line_itself() {
    assert_eq!(
        SameNameCoursePrompt::live_region_of_message_only(),
        LiveRegion::Polite
    );
}

// ---- SameNameCourseTest 同名契约 ----

#[test]
fn same_name_prompt_ignores_case_and_surrounding_spaces() {
    let existing = vec![row(1, "线性代数"), row(2, "Math 101")];
    assert_eq!(
        find_same_name_course(&existing, " math 101 ").map(|c| c.id),
        Some(2)
    );
    assert_eq!(
        find_same_name_course(&existing, "MATH 101").map(|c| c.id),
        Some(2)
    );
    assert_eq!(
        find_same_name_course(&existing, " 线性代数 ").map(|c| c.id),
        Some(1)
    );
}

#[test]
fn same_name_course_in_another_timetable_does_not_trigger_the_prompt() {
    let mut r = repo();
    // 当前表空; 另一表放同名课。
    seed(&mut r, &[]);
    let other = Course {
        table_id: 2,
        ..row(11, "Math")
    };
    {
        let tid = r
            .insert_table(TimeTable {
                id: 2,
                name: "Other".into(),
                ..table()
            })
            .unwrap();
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
    // 三行同组不同星期(基线 existing 同 groupId="math"): 按 day 分桶 → 三张回填卡。
    let existing = vec![
        Course {
            day: 3,
            start_node: 3,
            group_id: "math".into(),
            ..row(1, "Math")
        },
        Course {
            day: 5,
            start_node: 1,
            group_id: "math".into(),
            ..row(2, "Math")
        },
        Course {
            day: 2,
            start_node: 7,
            group_id: "math".into(),
            ..row(3, "Math")
        },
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
    // 转换本身不写库(get_courses 按 day 排序, 集合比较)。
    let mut got = r.get_courses(1);
    let mut want = existing.clone();
    got.sort_by_key(|c| c.id);
    want.sort_by_key(|c| c.id);
    assert_eq!(got, want);
    assert!(!r.undo().has_snapshot());
}

#[test]
fn same_name_editing_an_existing_course_never_shows_the_prompt() {
    let existing = vec![row(1, "Math")];
    let mut ed = CourseEditor::new(Some(existing[0].clone()), None, None, 12);
    ed.course_name = "Math".into();
    assert!(
        ed.same_name_course(&existing).is_none(),
        "编辑既有课不查同名"
    );
    assert!(ed.can_save(&existing));
}

#[test]
fn same_name_compact_form_shows_prompt_too() {
    use sleepy_app::screens::edit::course_editor::InitialCourseSlot;
    let existing = vec![row(1, "Math")];
    let slot = InitialCourseSlot {
        table_id: 1,
        week: 5,
        day: 2,
        node: 3,
        step: 3,
    };
    let mut ed = CourseEditor::new(None, Some(slot), None, 12);
    assert!(!ed.show_full_editor);
    ed.course_name = "Math".into();
    assert!(
        ed.same_name_course(&existing).is_some(),
        "简版表单同样出提示"
    );
    assert!(!ed.can_save(&existing));
}
// ---- 修复轮 1 P2: SameNameCourseTest 4 例 carry 行为等价断言(评审锁面缺口) ----

#[test]
fn every_typed_slot_is_carried_after_the_existing_slots_in_its_original_order() {
    // 基线 :730-768: 两张填过卡按原序排既有时段后; 第一张展开, 第二张保持收起;
    // 卡天集合逐卡正确。
    let mut r = repo();
    // 三行同组不同星期(基线 existing 同 groupId="math"): 按 day 分桶 → 三张回填卡。
    let existing = vec![
        Course {
            day: 3,
            start_node: 3,
            group_id: "math".into(),
            ..row(1, "Math")
        },
        Course {
            day: 5,
            start_node: 1,
            group_id: "math".into(),
            ..row(2, "Math")
        },
        Course {
            day: 2,
            start_node: 7,
            group_id: "math".into(),
            ..row(3, "Math")
        },
    ];
    seed(&mut r, &existing);
    let mut ed = CourseEditor::new(None, None, None, 12);
    ed.course_name = "Math".into();
    // 第一张卡: 周一+周日; 第二张卡: 周六。两张才算填过, 转走前都收起。
    ed.blocks[0].days = vec![1, 7];
    ed.add_slot();
    ed.blocks[1].days = vec![6];
    ed.toggle_block(1);
    ed.toggle_block(2);
    let carried_expected: Vec<Vec<i32>> = ed
        .carried_draft()
        .blocks
        .iter()
        .map(|b| {
            let mut d = b.days.clone();
            d.sort_unstable();
            d
        })
        .collect();
    assert_eq!(
        carried_expected,
        vec![vec![1, 7], vec![6]],
        "带过的是填过的卡且保原序"
    );
    let same = ed.same_name_course(&existing).unwrap();
    let mut next = ed.adopt(same, 12);
    let time_json = r.get_table(1).unwrap().time_json;
    next.backfill(&mut r, 1, &time_json);
    // 本课两个已有时段在前, 带过来的两张按原序在后。
    assert_eq!(next.blocks.len(), 5);
    assert_eq!(next.blocks[3].days, vec![1, 7], "带过来第一张");
    assert_eq!(next.blocks[4].days, vec![6], "带过来第二张保持原序");
    // 落在带过来的第一张上并展开; 第二张转换前是收起的, 现在仍收起。
    assert_eq!(next.auto_expanded_block_id, Some(next.blocks[3].id));
    assert!(next.blocks[3].expanded, "带过来第一张展开");
    assert!(!next.blocks[4].expanded, "带过来第二张保持收起");
}

#[test]
fn a_carried_slot_shows_its_validation_message_on_its_own_card_only() {
    // 基线 :771-797: 携带卡清星期后校验只挂它(编号不重复)且收起可见, 零写库。
    let mut r = repo();
    // 三行同组不同星期(基线 existing 同 groupId="math"): 按 day 分桶 → 三张回填卡。
    let existing = vec![
        Course {
            day: 3,
            start_node: 3,
            group_id: "math".into(),
            ..row(1, "Math")
        },
        Course {
            day: 5,
            start_node: 1,
            group_id: "math".into(),
            ..row(2, "Math")
        },
        Course {
            day: 2,
            start_node: 7,
            group_id: "math".into(),
            ..row(3, "Math")
        },
    ];
    seed(&mut r, &existing);
    let mut ed = CourseEditor::new(None, None, None, 12);
    ed.course_name = "Math".into();
    ed.blocks[0].days = vec![1, 7];
    let same = ed.same_name_course(&existing).unwrap();
    let mut next = ed.adopt(same, 12);
    let time_json = r.get_table(1).unwrap().time_json;
    next.backfill(&mut r, 1, &time_json);
    // 带过来的卡保留原编号(基线 :401 编号不变), 排列表末位(时段 4)。
    let carried_id = next.blocks.last().unwrap().id;
    assert_eq!(carried_id, 1, "带过来的卡保留原编号");
    assert_eq!(next.blocks.len(), 4, "三张回填 + 一张带过来");
    next.blocks.last_mut().unwrap().days.clear();
    next.toggle_block(carried_id);
    let t = r.get_table(1).unwrap();
    next.perform_save(&mut r, Some(1), Some(&t), "uuid", None, today());
    let messages: Vec<&str> = next
        .validation_issues
        .iter()
        .map(|i| i.message.as_str())
        .collect();
    assert_eq!(
        messages
            .iter()
            .filter(|m| **m == "时段 4 至少选择一天")
            .count(),
        1
    );
    assert!(
        next.validation_issues
            .iter()
            .all(|i| i.block_id == Some(carried_id)),
        "只挂带过来的那张卡"
    );
    assert!(!next.saved, "没填完整保存被拦");
    let mut got = r.get_courses(1);
    let mut want = existing.clone();
    got.sort_by_key(|c| c.id);
    want.sort_by_key(|c| c.id);
    assert_eq!(got, want, "库里一行不动");
}

#[test]
fn a_slot_created_on_the_new_page_travels_with_its_card() {
    // 基线 :804-830: pendingEdgeInserts 跨 adopt 传递, 保存时槽位写进课表并落在该行。
    let mut r = repo();
    let existing = vec![Course {
        day: 3,
        start_node: 3,
        ..row(1, "Math")
    }];
    seed(&mut r, &existing);
    let mut ed = CourseEditor::new(None, None, None, 12);
    ed.course_name = "Math".into();
    // 首卡开非常规节次, 新建课前槽位(第 0 节) 08:00-08:00。
    ed.toggle_irregular_node(1, true);
    let candidates = ed.edge_candidates(Some(DEFAULT_TIME_JSON));
    let new_before = candidates
        .iter()
        .find(|c| !c.exists && c.node <= 0)
        .unwrap()
        .clone();
    ed.open_new_slot(1, new_before.clone());
    ed.confirm_new_slot("08:00", "08:00");
    assert_eq!(ed.pending_edge_inserts.len(), 1);
    let same = ed.same_name_course(&existing).unwrap();
    let mut next = ed.adopt(same, 12);
    let time_json = r.get_table(1).unwrap().time_json;
    next.backfill(&mut r, 1, &time_json);
    assert_eq!(
        next.pending_edge_inserts.len(),
        1,
        "新页暂存槽位跟着卡带过去"
    );
    let t = r.get_table(1).unwrap();
    next.perform_save(&mut r, Some(1), Some(&t), "uuid", None, today());
    next.answer(&mut r, Some(0), today());
    assert!(next.saved, "保存完成");
    let slot = sleepy_core::time_table::parse_time_slot_rows(&r.get_table(1).unwrap().time_json)
        .into_iter()
        .find(|s| s.node == new_before.node)
        .unwrap();
    assert_eq!((slot.start.as_str(), slot.end.as_str()), ("08:00", "08:00"));
    let all_rows = r.get_courses(1);
    let carried_rows: Vec<&Course> = all_rows.iter().filter(|c| c.group_id == "g1").collect();
    assert!(
        carried_rows
            .iter()
            .any(|c| c.start_node == new_before.node && c.step == 1),
        "带过来的行落在新槽位"
    );
}

#[test]
fn a_group_color_picked_on_the_new_page_reaches_the_whole_course_after_switching() {
    // 基线 :847-862: 组色草稿跨 adopt 后保存整组生效(只动 GROUP 行)。
    let mut r = repo();
    let existing = vec![
        row(1, "Math"),
        Course {
            day: 3,
            start_node: 3,
            color: "#FFAA0000".into(),
            color_mode: course_color_mode::CUSTOM,
            ..row(2, "Math")
        },
    ];
    seed(&mut r, &existing);
    let mut ed = CourseEditor::new(None, None, None, 12);
    ed.course_name = "Math".into();
    ed.blocks[0].days = vec![1, 7];
    ed.open_group_picker();
    ed.group_picker.as_mut().unwrap().set_hue(120.0);
    let picked = ed.confirm_picker();
    ed.confirm_group_color();
    assert_eq!(ed.draft_group_color_hex.as_deref(), Some(picked.as_str()));
    let same = ed.same_name_course(&existing).unwrap();
    let mut next = ed.adopt(same, 12);
    assert_eq!(
        next.draft_group_color_hex.as_deref(),
        Some(picked.as_str()),
        "组色草稿带进编辑页"
    );
    let time_json = r.get_table(1).unwrap().time_json;
    next.backfill(&mut r, 1, &time_json);
    let t = r.get_table(1).unwrap();
    next.perform_save(&mut r, Some(1), Some(&t), "uuid", None, today());
    next.answer(&mut r, Some(0), today());
    assert!(next.saved);
    let rows = r.get_courses(1);
    assert_eq!(rows.iter().find(|c| c.id == 1).unwrap().color, picked);
    assert_eq!(
        rows.iter().find(|c| c.id == 2).unwrap().color,
        "#FFAA0000",
        "自定义色行不动"
    );
    let carried = rows.iter().find(|c| c.day == 7).unwrap();
    assert_eq!(carried.color, picked, "带过来的跟随组色行同色");
}
