//! 课程编辑批义务 2: AddCourseScreen 表单态纯逻辑段测试搬入。
//! 基线类: BuildCourseEntityAliasTest / GroupSlotsForEditTest /
//! WeekSelectionPickerTest / IrregularOptionsCollapseTest(A/B 节)。
//! 断言逐字对基线; assertSame 引用同一性折算为值相等+未触字段逐字一致。

use sleepy_app::screens::edit::meeting_block::{
    apply_group_color_draft, apply_saved_group_color_to_uncolored_rows, build_course_entity,
    find_same_name_course, group_slots_for_edit, irregular_options_summary, meeting_block_summary,
    toggle_week, week_bounds_for_save, week_span_of, weeks_from_range, MeetingBlockDraft,
};
use sleepy_core::model::{course_color_mode, Course};

fn row(id: i64, mode: i32, color: &str) -> Course {
    Course {
        id,
        table_id: 1,
        group_id: "math".into(),
        course_name: "Math".into(),
        day: 1,
        start_node: 1,
        step: 2,
        start_week: 1,
        end_week: 16,
        week_type: 0,
        color: color.into(),
        color_mode: mode,
        ..Course::default()
    }
}

fn drafts() -> Vec<Course> {
    vec![
        row(1, course_color_mode::GROUP, "#FF3399DD"),
        row(2, course_color_mode::GROUP, "#FF3399DD"),
        row(3, course_color_mode::AUTO, ""),
        row(4, course_color_mode::CUSTOM, "#FFAA0000"),
    ]
}

// ---- ApplyGroupColorDraftTest ----

#[test]
fn apply_group_color_draft_rows_that_follow_the_group_take_the_draft_color_and_nothing_else_changes(
) {
    let d = drafts();
    let applied = apply_group_color_draft(&d, Some("#FF00FF00"));
    assert_eq!(
        applied[0],
        Course {
            color: "#FF00FF00".into(),
            ..d[0].clone()
        }
    );
    assert_eq!(
        applied[1],
        Course {
            color: "#FF00FF00".into(),
            ..d[1].clone()
        }
    );
}

#[test]
fn apply_group_color_draft_auto_and_custom_rows_keep_their_own_color_and_mode() {
    let d = drafts();
    let applied = apply_group_color_draft(&d, Some("#FF00FF00"));
    assert_eq!(applied[2], d[2]);
    assert_eq!(applied[2].color, "");
    assert_eq!(applied[2].color_mode, course_color_mode::AUTO);
    assert_eq!(applied[3], d[3]);
    assert_eq!(applied[3].color, "#FFAA0000");
    assert_eq!(applied[3].color_mode, course_color_mode::CUSTOM);
}

#[test]
fn apply_group_color_draft_group_rows_that_drifted_apart_are_all_brought_to_the_draft_color() {
    let drifted = vec![
        row(1, course_color_mode::GROUP, "#FF3399DD"),
        row(2, course_color_mode::GROUP, "#FF112233"),
    ];
    let applied = apply_group_color_draft(&drifted, Some("#FF00FF00"));
    assert_eq!(
        applied.iter().map(|c| c.color.clone()).collect::<Vec<_>>(),
        vec!["#FF00FF00", "#FF00FF00"]
    );
}

#[test]
fn apply_group_color_draft_without_a_draft_the_rows_are_returned_untouched() {
    let d = drafts();
    assert_eq!(apply_group_color_draft(&d, None), d);
}

// ---- SavedGroupColorFollowTest ----

const GROUP_COLOR: &str = "#FF3399DD";
const UNSET: &str = "#FF6750A4";

#[test]
fn saved_group_color_rows_that_follow_the_group_without_a_color_take_the_saved_group_color() {
    let rows = vec![
        row(1, course_color_mode::GROUP, ""),
        row(2, course_color_mode::GROUP, UNSET),
        row(3, course_color_mode::GROUP, &UNSET.to_lowercase()),
    ];
    let filled = apply_saved_group_color_to_uncolored_rows(&rows, Some(GROUP_COLOR));
    assert_eq!(
        filled.iter().map(|c| c.color.clone()).collect::<Vec<_>>(),
        vec![GROUP_COLOR, GROUP_COLOR, GROUP_COLOR]
    );
    // 只改颜色值, 颜色模式和其它字段原样。
    assert_eq!(
        rows.iter()
            .map(|c| Course {
                color: String::new(),
                ..c.clone()
            })
            .collect::<Vec<_>>(),
        filled
            .iter()
            .map(|c| Course {
                color: String::new(),
                ..c.clone()
            })
            .collect::<Vec<_>>()
    );
}

#[test]
fn saved_group_color_rows_that_already_carry_a_color_are_returned_as_they_are() {
    let rows = vec![
        row(1, course_color_mode::GROUP, "#FF112233"),
        row(2, course_color_mode::GROUP, GROUP_COLOR),
        row(3, course_color_mode::AUTO, ""),
        row(4, course_color_mode::CUSTOM, "#FFAA0000"),
    ];
    let filled = apply_saved_group_color_to_uncolored_rows(&rows, Some(GROUP_COLOR));
    assert_eq!(filled, rows);
}

#[test]
fn saved_group_color_without_a_saved_group_color_the_rows_are_returned_untouched() {
    let rows = vec![row(1, course_color_mode::GROUP, UNSET)];
    assert_eq!(apply_saved_group_color_to_uncolored_rows(&rows, None), rows);
}

// ---- BuildCourseEntityAliasTest ----

fn block() -> MeetingBlockDraft {
    MeetingBlockDraft::new(1, vec![1], 1, 2, "08:00", "09:40")
}

#[test]
fn build_course_entity_alias_trims_and_lands_on_entity() {
    let e = build_course_entity(1, "g1", "高等数学", &block(), 1, "  高数  ", "");
    assert_eq!(e.alias, "高数");
    assert_eq!(e.course_name, "高等数学");
}

#[test]
fn build_course_entity_blank_alias_normalizes_to_empty_string() {
    let e = build_course_entity(1, "g1", "大学英语", &block(), 2, "   ", "");
    assert_eq!(e.alias, "");
}

#[test]
fn build_course_entity_default_alias_keeps_original_name() {
    let e = build_course_entity(1, "g1", "数据结构", &block(), 3, "", "");
    assert_eq!(e.alias, "");
    assert_eq!(e.course_name, "数据结构");
}

#[test]
fn build_course_entity_other_fields_untouched_by_alias_param() {
    let e = build_course_entity(7, "g9", "高等数学", &block(), 1, "高数", "");
    assert_eq!(e.table_id, 7);
    assert_eq!(e.group_id, "g9");
    assert_eq!(e.day, 1);
    assert_eq!(e.start_node, 1);
    assert_eq!(e.step, 2);
}

// ---- GroupSlotsForEditTest ----

fn slot_course(
    start_node: i32,
    step: i32,
    start_week: i32,
    end_week: i32,
    week_type: i32,
    day: i32,
    own_time: bool,
    start_time: &str,
    end_time: &str,
) -> Course {
    Course {
        group_id: "g".into(),
        table_id: 1,
        course_name: "课".into(),
        day,
        start_node,
        step,
        start_week,
        end_week,
        week_type,
        color: "#FF6750A4".into(),
        own_time,
        start_time: start_time.into(),
        end_time: end_time.into(),
        ..Course::default()
    }
}

#[test]
fn group_slots_for_edit_user_reported_case_two_groups() {
    let courses = vec![
        slot_course(1, 3, 1, 5, 0, 1, false, "", ""),
        slot_course(5, 3, 6, 10, 0, 1, false, "", ""),
    ];
    assert_eq!(group_slots_for_edit(&courses).len(), 2);
}

#[test]
fn group_slots_for_edit_same_slot_different_days_two_groups() {
    let courses = vec![
        slot_course(1, 2, 1, 16, 0, 1, false, "", ""),
        slot_course(1, 2, 1, 16, 0, 3, false, "", ""),
    ];
    assert_eq!(group_slots_for_edit(&courses).len(), 2);
}

#[test]
fn group_slots_for_edit_same_node_different_weeks_two_groups() {
    let courses = vec![
        slot_course(1, 2, 1, 8, 0, 1, false, "", ""),
        slot_course(1, 2, 9, 16, 0, 1, false, "", ""),
    ];
    assert_eq!(group_slots_for_edit(&courses).len(), 2);
}

#[test]
fn group_slots_for_edit_same_range_different_type_two_groups() {
    let courses = vec![
        slot_course(1, 2, 1, 16, 1, 1, false, "", ""),
        slot_course(1, 2, 1, 16, 2, 1, false, "", ""),
    ];
    assert_eq!(group_slots_for_edit(&courses).len(), 2);
}

#[test]
fn group_slots_for_edit_own_time_different_times_two_groups() {
    let courses = vec![
        slot_course(1, 2, 1, 16, 0, 1, true, "08:00", "09:40"),
        slot_course(1, 2, 1, 16, 0, 1, true, "10:00", "11:40"),
    ];
    assert_eq!(group_slots_for_edit(&courses).len(), 2);
}

#[test]
fn group_slots_for_edit_group_members_preserved() {
    let courses = vec![
        slot_course(1, 2, 1, 16, 0, 1, false, "", ""),
        slot_course(1, 2, 1, 16, 0, 3, false, "", ""),
        slot_course(5, 2, 1, 16, 0, 1, false, "", ""),
    ];
    let groups = group_slots_for_edit(&courses);
    assert_eq!(groups.len(), 3);
    assert_eq!(
        groups.iter().find(|g| g[0].start_node == 1).unwrap().len(),
        1
    );
}

// ---- FindSameNameCourseTest ----

fn named(id: i64, name: &str) -> Course {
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

fn existing() -> Vec<Course> {
    vec![
        named(1, "线性代数"),
        named(2, "Math 101"),
        named(3, "Physics"),
        named(9, "math 101"),
    ]
}

#[test]
fn find_same_name_course_returns_the_course_with_the_same_name() {
    assert_eq!(
        find_same_name_course(&existing(), "Math 101").unwrap().id,
        2
    );
    assert_eq!(
        find_same_name_course(&existing(), "线性代数").unwrap().id,
        1
    );
}

#[test]
fn find_same_name_course_ignores_case_surrounding_spaces_and_repeated_spaces() {
    assert_eq!(
        find_same_name_course(&existing(), "MATH 101").unwrap().id,
        2
    );
    assert_eq!(
        find_same_name_course(&existing(), "  Math   101 ")
            .unwrap()
            .id,
        2
    );
    assert_eq!(
        find_same_name_course(&existing(), " 线性代数 ").unwrap().id,
        1
    );
}

#[test]
fn find_same_name_course_an_inner_space_still_makes_a_different_name() {
    assert!(find_same_name_course(&existing(), "线性 代数").is_none());
    assert!(find_same_name_course(&existing(), "Math101").is_none());
}

#[test]
fn find_same_name_course_with_two_same_name_courses_the_one_created_first_is_returned() {
    let mut reversed = existing();
    reversed.reverse();
    assert_eq!(find_same_name_course(&reversed, "math 101").unwrap().id, 2);
}

#[test]
fn find_same_name_course_blank_unknown_or_nothing_to_compare_against_returns_null() {
    assert!(find_same_name_course(&existing(), "   ").is_none());
    assert!(find_same_name_course(&existing(), "Chemistry").is_none());
    assert!(find_same_name_course(&[], "Math 101").is_none());
}

// ---- WeekSelectionPickerTest ----

fn week_block(
    week_type: i32,
    start_week: i32,
    end_week: i32,
    selected: Vec<i32>,
) -> MeetingBlockDraft {
    MeetingBlockDraft::builder(1, vec![1], 1, 2, "08:00", "09:40")
        .start_week(start_week)
        .end_week(end_week)
        .week_type(week_type)
        .selected_weeks(selected)
        .build()
}

#[test]
fn week_selection_toggle_adds_and_removes_one_week() {
    assert_eq!(toggle_week(&[2], 5), vec![2, 5]);
    assert_eq!(toggle_week(&[2, 5], 5), vec![2]);
}

#[test]
fn week_selection_span_is_min_and_max_of_in_range_selection() {
    assert_eq!(week_span_of(&[9, 1, 4], 16), Some((1, 9)));
    assert_eq!(week_span_of(&[3, 5, 40], 16), Some((3, 5)));
}

#[test]
fn week_selection_span_is_null_when_no_week_in_range() {
    assert_eq!(week_span_of(&[], 16), None);
    assert_eq!(week_span_of(&[20], 16), None);
}

#[test]
fn week_selection_range_seed_clamps_to_max_week() {
    assert_eq!(weeks_from_range(14, 20, 16), vec![14, 15, 16]);
}

#[test]
fn week_selection_custom_mode_seeds_selection_from_range_when_no_explicit_list() {
    assert_eq!(week_block(3, 3, 5, vec![]).selected_weeks, vec![3, 4, 5]);
}

#[test]
fn week_selection_explicit_selection_is_kept_and_not_overwritten_by_seed() {
    assert_eq!(
        week_block(3, 1, 16, vec![2, 7, 11]).selected_weeks,
        vec![2, 7, 11]
    );
}

#[test]
fn week_selection_save_bounds_use_explicit_selection_in_custom_mode() {
    assert_eq!(
        week_bounds_for_save(&week_block(3, 1, 16, vec![2, 7, 11])),
        (2, 11)
    );
}

#[test]
fn week_selection_save_bounds_use_range_in_regular_modes() {
    assert_eq!(
        week_bounds_for_save(&week_block(0, 1, 16, vec![2, 3])),
        (1, 16)
    );
}

// ---- IrregularOptionsCollapseTest A/B ----

fn irregular_draft(node: bool, time: bool) -> MeetingBlockDraft {
    MeetingBlockDraft::builder(1, vec![1], 1, 2, "08:00", "09:40")
        .is_irregular_node(node)
        .is_irregular_time(time)
        .build()
}

#[test]
fn irregular_options_new_normal_block_collapsed_by_default() {
    assert!(!irregular_draft(false, false).irregular_options_expanded);
}

#[test]
fn irregular_options_editing_irregular_node_block_expands_by_default() {
    assert!(irregular_draft(true, false).irregular_options_expanded);
}

#[test]
fn irregular_options_editing_irregular_time_block_expands_by_default() {
    assert!(irregular_draft(false, true).irregular_options_expanded);
}

#[test]
fn irregular_options_editing_both_irregular_block_expands_by_default() {
    assert!(irregular_draft(true, true).irregular_options_expanded);
}

#[test]
fn irregular_options_summary_blank_when_no_option_active() {
    assert_eq!(
        irregular_options_summary(
            false,
            false,
            "08:00",
            "09:40",
            "非常规节次",
            "第 0 节",
            "非常规时间"
        ),
        ""
    );
}

#[test]
fn irregular_options_summary_lists_node_when_only_node_active() {
    assert_eq!(
        irregular_options_summary(true, false, "", "", "非常规节次", "第 0 节", "非常规时间"),
        "非常规节次 · 第 0 节"
    );
}

#[test]
fn irregular_options_summary_lists_time_when_only_time_active() {
    assert_eq!(
        irregular_options_summary(
            false,
            true,
            "19:00",
            "20:40",
            "非常规节次",
            "第 0 节",
            "非常规时间"
        ),
        "非常规时间 · 19:00–20:40"
    );
}

#[test]
fn irregular_options_summary_lists_both_joined_with_slash() {
    assert_eq!(
        irregular_options_summary(
            true,
            true,
            "19:00",
            "20:40",
            "非常规节次",
            "第 -1 节",
            "非常规时间"
        ),
        "非常规节次 · 第 -1 节 / 非常规时间 · 19:00–20:40"
    );
}

#[test]
fn irregular_options_summary_time_without_valid_range_shows_label_only() {
    assert_eq!(
        irregular_options_summary(
            false,
            true,
            "23:00",
            "",
            "非常规节次",
            "第 0 节",
            "非常规时间"
        ),
        "非常规时间"
    );
}
// ---- 修复轮 1 P1: ColorPickerDialog 模型面(基线 ui/component/ColorPickerDialog.kt:54-152) ----

#[test]
fn color_picker_seeds_hsv_from_initial_hex_and_confirms_argb_hex() {
    use sleepy_app::screens::edit::color_picker::ColorPickerState;
    let p = ColorPickerState::new("#FF6750A4");
    // 确认不改色 → 原样 #FF6750A4(大写 8 位 ARGB)。
    assert_eq!(p.current_hex(), "#FF6750A4");
    // 色相拖到正中(180°) → 色相分量对位, alpha 恒 FF。
    let mut q = ColorPickerState::new("#FF6750A4");
    q.set_hue(180.0);
    let hex = q.current_hex();
    assert!(hex.starts_with("#FF"), "alpha 恒 FF: {hex}");
    assert_eq!(hex.len(), 9);
    // 非法 initialHex → 回落默认紫(基线 getOrDefault(0xFF6750A4))。
    let bad = ColorPickerState::new("not-a-color");
    assert_eq!(bad.current_hex(), "#FF6750A4");
}

#[test]
fn color_picker_ghost_baseline_is_open_moment_hue() {
    use sleepy_app::screens::edit::color_picker::ColorPickerState;
    let mut p = ColorPickerState::new("#FF6750A4");
    assert!(!p.ghost_visible(), "静置无幽灵");
    let base = p.hue_baseline;
    p.set_hue(base + 30.0);
    assert!(p.ghost_visible(), "拖离基线幽灵出现");
    p.set_hue(base);
    assert!(!p.ghost_visible(), "拖回基线幽灵消失");
    // 重开随 initialHex 重算(新实例)。
    let q = ColorPickerState::new(&p.current_hex());
    assert!(!q.ghost_visible());
}

// ---- MeetingBlockSummary(:1679-1760): 卡头两行摘要 ----

#[test]
fn meeting_block_summary_standard_card_joins_calendar_and_period() {
    let block = MeetingBlockDraft::builder(1, vec![1, 3], 2, 2, "", "")
        .start_week(3)
        .end_week(3)
        .week_type(0)
        .build();
    let (calendar, detail) = meeting_block_summary(&block, None);
    assert_eq!(calendar, "周一 / 周三 · 第 3 周 · 每周");
    assert_eq!(detail, "第 2–3 节（共 2 节）");
}

#[test]
fn meeting_block_summary_empty_days_shows_select_prompt() {
    let block = MeetingBlockDraft::builder(1, vec![], 1, 1, "", "").build();
    let (calendar, _detail) = meeting_block_summary(&block, None);
    assert!(
        calendar.starts_with("至少选一天"),
        "空星期回落提示: {calendar}"
    );
}

#[test]
fn meeting_block_summary_irregular_time_uses_placeholder_when_blank() {
    let block = MeetingBlockDraft::builder(1, vec![1], 1, 1, "", "")
        .is_irregular_time(true)
        .build();
    let (_calendar, detail) = meeting_block_summary(&block, None);
    assert_eq!(detail, "--:--–--:--");
}

#[test]
fn meeting_block_summary_irregular_node_appends_effective_range_when_present() {
    let block = MeetingBlockDraft::builder(1, vec![1], 1, 1, "", "")
        .is_irregular_node(true)
        .selected_edge_node(0)
        .build();
    let (_calendar, without_range) = meeting_block_summary(&block, None);
    assert_eq!(without_range, "第 0 节");
    let (_calendar, with_range) = meeting_block_summary(&block, Some(("07:30", "08:15")));
    assert_eq!(with_range, "第 0 节 · 07:30–08:15");
}

#[test]
fn meeting_block_summary_appends_teacher_and_room_when_present() {
    let block = MeetingBlockDraft::builder(1, vec![1], 1, 1, "", "")
        .teacher("张老师")
        .room("A101")
        .build();
    let (_calendar, detail) = meeting_block_summary(&block, None);
    assert_eq!(detail, "第 1 节 · 老师：张老师 · 地点：A101");
}
