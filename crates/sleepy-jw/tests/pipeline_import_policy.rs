//! CourseImportPolicyTest.kt(9 用例)+ ImportCoursePeriodCoverageTest.kt(7 用例)
//! 逐条移植。期望值全部为独立字面量, 不复用实现产物。

use sleepy_core::format::native_parser::ParseResult;
use sleepy_core::model::Course;
use sleepy_core::time_table::{
    build_time_json_from_rows, parse_time_slot_rows, EdgeClass, TimeSlotRow,
};
use sleepy_jw::pipeline::import_policy::{
    conflicts, effective_rows_for_confirm, first_missing_course_node, is_table_name_taken,
    merge_time_json, select_incoming, suggest_unique_name, time_json_for_append,
};
use sleepy_jw::pipeline::preview::{create_import_preview, ImportDecision};

fn course(name: &str, node: i32) -> Course {
    Course {
        group_id: name.to_string(),
        table_id: 42,
        course_name: name.to_string(),
        day: 1,
        start_node: node,
        step: 1,
        start_week: 1,
        end_week: 20,
        week_type: 0,
        color: "#FF6750A4".into(),
        ..Course::default()
    }
}

fn time_json() -> String {
    build_time_json_from_rows(&[
        TimeSlotRow {
            node: 1,
            start: "08:00".into(),
            end: "08:45".into(),
            edge_class: None,
        },
        TimeSlotRow {
            node: 2,
            start: "08:55".into(),
            end: "09:40".into(),
            edge_class: None,
        },
    ])
}

// ---- CourseImportPolicyTest ----

#[test]
fn backup_is_enabled_and_conflicting_courses_are_skipped_by_default() {
    assert_eq!(
        ImportDecision::default(),
        ImportDecision {
            backup_original: true,
            append_conflicts: false
        }
    );
}

#[test]
fn existing_overlap_does_not_reject_an_unrelated_incoming_course() {
    let existing = vec![course("A", 1), course("B", 1), course("C", 1)];
    let conflict = course("Same period", 1);
    let free = course("Later period", 2);
    let incoming = vec![conflict, free.clone()];
    assert_eq!(
        select_incoming(&incoming, &existing, false, &time_json()),
        vec![free]
    );
    assert_eq!(
        select_incoming(&incoming, &existing, true, &time_json()),
        incoming
    );
}

#[test]
fn opposite_week_parity_is_not_a_conflict() {
    let odd = Course {
        week_type: 1,
        ..course("Odd", 1)
    };
    let even = Course {
        week_type: 2,
        ..course("Even", 1)
    };
    let every = course("Every", 1);
    assert!(!conflicts(&odd, &even, &time_json()));
    assert!(conflicts(&odd, &every, &time_json()));
    let odd_w2 = Course {
        start_week: 2,
        end_week: 2,
        ..odd.clone()
    };
    assert!(!conflicts(&odd_w2, &every, &time_json()));
}

#[test]
fn custom_times_override_nodes_and_touching_endpoints_do_not_overlap() {
    let own = Course {
        own_time: true,
        start_time: "08:30".into(),
        end_time: "08:55".into(),
        ..course("Custom", 15)
    };
    assert!(conflicts(&own, &course("First", 1), &time_json()));
    assert!(!conflicts(&own, &course("Second", 2), &time_json()));
    // core Course.isIrregularTime 派生自 ownTime(不变量), isIrregularTime=true 等价 ownTime=true。
    assert!(conflicts(&own, &course("First", 1), &time_json()));
}

#[test]
fn conflict_switch_keeps_all_or_skips_overlaps_without_editing_original_courses() {
    let original = vec![course("Existing", 1)];
    let incoming = vec![course("Overlap", 1), course("Free", 2)];
    for backup in [false, true] {
        for append in [false, true] {
            let decision = ImportDecision {
                backup_original: backup,
                append_conflicts: append,
            };
            let accepted = select_incoming(
                &incoming,
                &original,
                decision.append_conflicts,
                &time_json(),
            );
            let expected = if append {
                incoming.clone()
            } else {
                vec![incoming[1].clone()]
            };
            assert_eq!(accepted, expected);
            assert_eq!(original, vec![course("Existing", 1)]);
        }
    }
}

#[test]
fn conflicting_source_courses_are_retained_when_target_is_empty() {
    let incoming = vec![course("A", 1), course("B", 1)];
    assert_eq!(
        select_incoming(&incoming, &[], false, &time_json()),
        incoming
    );
}

#[test]
fn all_conflicts_disabled_produces_no_courses_to_save() {
    assert!(select_incoming(
        &[course("New", 1)],
        &[course("Old", 1)],
        false,
        &time_json()
    )
    .is_empty());
}

fn parsed(courses: Vec<Course>) -> ParseResult {
    ParseResult {
        table_name: "Source".into(),
        start_date: "2026-09-07".into(),
        courses,
        time_json: String::new(),
        nodes_per_day: 12,
        dropped_lines: Vec::new(),
        warnings: Vec::new(),
        max_week: 20,
        group_ids_authoritative: false,
        period_table: None,
        import_source_json: String::new(),
        combo_schedule_json: String::new(),
        jw_school_source_json: String::new(),
        undeclared: Default::default(),
    }
}

#[test]
fn preview_and_commit_filter_agree_for_mixed_parity_and_custom_times() {
    let existing = vec![Course {
        week_type: 2,
        ..course("Even", 1)
    }];
    let incoming = vec![
        Course {
            week_type: 1,
            ..course("Odd", 1)
        },
        Course {
            own_time: true,
            start_time: "08:20".into(),
            end_time: "08:35".into(),
            ..course("Custom", 15)
        },
        course("Free", 2),
    ];
    let preview = create_import_preview(
        parsed(incoming.clone()),
        42,
        "Target",
        &existing,
        Vec::new(),
        &time_json(),
    );
    let accepted = select_incoming(&incoming, &existing, false, &time_json());
    assert_eq!(
        preview
            .conflicts
            .iter()
            .map(|c| c.incoming.clone())
            .collect::<Vec<_>>(),
        vec![incoming[1].clone()]
    );
    assert_eq!(preview.clean_count(), accepted.len());
    assert_eq!(accepted, vec![incoming[0].clone(), incoming[2].clone()]);
}

#[test]
fn adding_courses_preserves_current_times_and_edge_slots_while_extending_missing_slots() {
    let original_rows = vec![
        TimeSlotRow {
            node: 0,
            start: "07:00".into(),
            end: "07:40".into(),
            edge_class: Some(EdgeClass::Before),
        },
        TimeSlotRow {
            node: 1,
            start: "08:00".into(),
            end: "08:45".into(),
            edge_class: None,
        },
    ];
    let current = build_time_json_from_rows(&original_rows);
    let incoming = build_time_json_from_rows(&[
        TimeSlotRow {
            node: 1,
            start: "10:00".into(),
            end: "10:45".into(),
            edge_class: None,
        },
        TimeSlotRow {
            node: 2,
            start: "10:55".into(),
            end: "11:40".into(),
            edge_class: None,
        },
    ]);
    let merged = parse_time_slot_rows(&merge_time_json(&current, &incoming, 2));
    assert_eq!(
        merged
            .iter()
            .filter(|r| r.node <= 1)
            .cloned()
            .collect::<Vec<_>>(),
        original_rows
    );
    let node2: Vec<&TimeSlotRow> = merged.iter().filter(|r| r.node == 2).collect();
    assert_eq!(node2.len(), 1);
    assert_eq!(node2[0].start, "10:55");
    assert_eq!(merge_time_json(&current, "", 1), current);
}

// ---- ImportCoursePeriodCoverageTest ----

fn coverage_course(node: i32, step: i32) -> Course {
    Course {
        group_id: "high".into(),
        table_id: 0,
        course_name: "实验".into(),
        day: 1,
        start_node: node,
        step,
        start_week: 1,
        end_week: 20,
        week_type: 0,
        color: "#123456".into(),
        ..Course::default()
    }
}

fn rows_of(nodes: &[i32]) -> Vec<TimeSlotRow> {
    nodes
        .iter()
        .map(|n| TimeSlotRow {
            node: *n,
            start: "08:00".into(),
            end: "08:45".into(),
            edge_class: None,
        })
        .collect()
}

#[test]
fn selected_short_schedule_cannot_hide_higher_course_nodes() {
    let manual = rows_of(&(1..=32).collect::<Vec<_>>());
    let bound = build_time_json_from_rows(&rows_of(&(1..=12).collect::<Vec<_>>()));
    let selected = effective_rows_for_confirm(&manual, Some(7), &[(7, bound.clone())]);
    assert_eq!(
        first_missing_course_node(&[coverage_course(31, 2)], &selected),
        Some(31)
    );
    assert_eq!(manual.len(), 32);
    assert_eq!(build_time_json_from_rows(&selected), bound);
}

#[test]
fn final_and_interior_nodes_must_exist_even_when_start_and_maximum_exist() {
    assert_eq!(
        first_missing_course_node(&[coverage_course(31, 2)], &rows_of(&[31])),
        Some(32)
    );
    assert_eq!(
        first_missing_course_node(&[coverage_course(3, 3)], &rows_of(&[3, 5, 32])),
        Some(4)
    );
}

#[test]
fn actual_time_courses_do_not_require_nominal_nodes() {
    let actual = Course {
        own_time: true,
        start_time: "18:00".into(),
        end_time: "19:30".into(),
        ..coverage_course(31, 2)
    };
    assert_eq!(
        first_missing_course_node(std::slice::from_ref(&actual), &[]),
        None
    );
    assert_eq!(
        first_missing_course_node(std::slice::from_ref(&actual), &rows_of(&[1])),
        None
    );
    assert_eq!(
        first_missing_course_node(&[actual, coverage_course(31, 2)], &rows_of(&[1])),
        Some(31)
    );
}

#[test]
fn complete_high_and_edge_slots_are_accepted_without_rewriting_anything() {
    let courses = vec![
        coverage_course(365, 2),
        coverage_course(0, 2),
        coverage_course(-1, 1),
    ];
    let selected = rows_of(&[366, 0, 365, 1, -1]);
    let before = selected.clone();
    assert_eq!(first_missing_course_node(&courses, &selected), None);
    assert_eq!(selected, before);
    assert_eq!(courses[0].start_node, 365);
    assert_eq!(courses[0].step, 2);
}

#[test]
fn huge_course_span_reports_first_gap_without_overflow_or_expanding_the_range() {
    assert_eq!(
        first_missing_course_node(&[coverage_course(31, i32::MAX)], &rows_of(&[31])),
        Some(32)
    );
    assert_eq!(
        first_missing_course_node(&[coverage_course(i32::MAX, 2)], &rows_of(&[i32::MAX])),
        Some(i32::MAX as i64 + 1)
    );
}

#[test]
fn unused_missing_nodes_and_empty_course_lists_do_not_block_import() {
    assert_eq!(
        first_missing_course_node(&[coverage_course(31, 1)], &rows_of(&[31])),
        None
    );
    assert_eq!(first_missing_course_node(&[], &[]), None);
}

#[test]
fn appending_cannot_borrow_imported_periods_to_extend_the_selected_shared_schedule() {
    let current = build_time_json_from_rows(&rows_of(&(1..=12).collect::<Vec<_>>()));
    let incoming = build_time_json_from_rows(&rows_of(&[31, 32]));
    let selected = time_json_for_append(&current, &incoming, 32, true);
    assert_eq!(selected, current);
    assert_eq!(
        first_missing_course_node(&[coverage_course(31, 2)], &parse_time_slot_rows(&selected)),
        Some(31)
    );
    let private_schedule = time_json_for_append(&current, &incoming, 32, false);
    assert_eq!(
        first_missing_course_node(
            &[coverage_course(31, 2)],
            &parse_time_slot_rows(&private_schedule)
        ),
        None
    );
}
// ---- suggestUniqueName / isTableNameTaken 回归锁(TimeTableUtils.kt:1192-1237) ----
// 红证据: 移植初版给 isTableNameTaken 加了基线不存在的 "(N)" 剥后缀匹配,
// 使 "默认(N)" 全部命中既有 "默认" → import_new_table 的作息命名 while 死循环
// (sample 栈: preview.rs:429 → suggest_unique_name → is_table_name_taken)。
// 以下用例锁基线精确 contains 语义与双形态占用顺延。

#[test]
fn taken_name_suggests_plain_index_two_not_paren_form() {
    assert_eq!(
        suggest_unique_name("默认", &["默认".into()], &[], "默认"),
        "默认2"
    );
}

#[test]
fn both_plain_and_paren_history_forms_are_treated_as_taken() {
    assert_eq!(
        suggest_unique_name(
            "默认",
            &["默认".into(), "默认2".into(), "默认(2)".into()],
            &[],
            "默认"
        ),
        "默认3"
    );
    assert_eq!(
        suggest_unique_name(
            "课表",
            &["课表".into()],
            &["课表2".into(), "课表(3)".into()],
            "默认"
        ),
        "课表4"
    );
}

#[test]
fn exact_contains_only_but_suggestion_still_skips_both_forms() {
    // isTableNameTaken 是精确 contains: "默认(2)" 只占用自身。
    assert!(is_table_name_taken("默认(2)", &["默认(2)".into()], &[]));
    assert!(!is_table_name_taken(
        "默认2",
        &["默认".into(), "默认(2)".into()],
        &[]
    ));
    // 但 suggestUniqueName 的 while 双查仍跳过 plain 与 paren 两种形态。
    assert_eq!(
        suggest_unique_name("默认", &["默认".into(), "默认(2)".into()], &[], "默认"),
        "默认3"
    );
}

#[test]
fn blank_name_is_never_taken_and_blank_base_falls_back_to_default() {
    assert!(!is_table_name_taken("", &["".into()], &["".into()]));
    assert!(!is_table_name_taken("   ", &["   ".into()], &[]));
    assert_eq!(
        suggest_unique_name("", &["默认".into()], &[], "默认"),
        "默认2"
    );
    assert_eq!(suggest_unique_name("  ", &[], &[], "默认"), "默认");
    assert_eq!(suggest_unique_name("我的表", &[], &[], "默认"), "我的表");
}

// ---- parseFlexibleLocalTime toIntOrNull Unicode Nd 语义(修复轮 1 Important 2) ----
// TimeTableUtils.kt:1035-1037 三段全走 toIntOrNull; BMP Nd 合法, 增补平面拒绝。

#[test]
fn fullwidth_clock_digits_are_accepted_in_flexible_time() {
    use sleepy_jw::pipeline::import_policy::effective_course_time;
    // 全角 "８:５" → 08:05(段宽不限怪癖保留)。
    assert_eq!(
        effective_course_time(true, "８:５", "９:４５", 1, 1, ""),
        Some(("08:05".to_string(), "09:45".to_string()))
    );
    // 全角两位 "１６:００"。
    assert_eq!(
        effective_course_time(true, "１６:００", "１７:３０", 1, 1, ""),
        Some(("16:00".to_string(), "17:30".to_string()))
    );
}

#[test]
fn supplementary_plane_single_digit_minute_is_rejected_in_flexible_time() {
    use sleepy_jw::pipeline::import_policy::effective_course_time;
    // U+1D7E0=8(单位数分钟, 不会被 0..59 范围检查偶然拒): 安卓 toIntOrNull
    // 按 UTF-16 char 迭代, 增补平面代理对 Character.digit(char) = -1 → null。
    assert_eq!(
        effective_course_time(true, "8:\u{1D7E0}", "9:00", 1, 1, ""),
        None
    );
    // 小时位同理(U+1D7D8=0, 单位数小时)。
    assert_eq!(
        effective_course_time(true, "\u{1D7D8}:00", "9:00", 1, 1, ""),
        None
    );
    // 第三段(秒)解析失败怪癖保留: parts.getOrNull(2)?.toIntOrNull() ?: 0 —
    // 段存在但 toIntOrNull=null 时 ?: 0 兜底, 秒回退 0 而非整卡拒绝。
    assert_eq!(
        effective_course_time(true, "8:00:\u{1D7E0}", "9:00", 1, 1, ""),
        Some(("08:00".to_string(), "09:00".to_string()))
    );
}

#[test]
fn flexible_time_ascii_quirks_are_preserved_after_unicode_fix() {
    use sleepy_jw::pipeline::import_policy::effective_course_time;
    // 分量内不 trim; 缺第三段补 0; 越界拒绝。
    assert_eq!(effective_course_time(true, "8: 5", "9:00", 1, 1, ""), None);
    assert_eq!(
        effective_course_time(true, "8:5", "9:0:30", 1, 1, ""),
        Some(("08:05".to_string(), "09:00:30".to_string()))
    );
    assert_eq!(
        effective_course_time(true, "24:00", "25:00", 1, 1, ""),
        None
    );
}
