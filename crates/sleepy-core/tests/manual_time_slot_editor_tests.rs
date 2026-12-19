//! ManualTimeSlotDeletionRegressionTest.kt(3 用例) +
//! PeriodTableBindConfirmRowsTest.kt(4 用例)逐条移植(b356e2349)。
//!
//! pendingManualInsertion 是 Kotlin 编辑器行第五存储字段(:369):
//! pending 卡填回绕钟面完成失败保持 true, 已确立卡改非法钟面保持 false,
//! 无法从钟面纯派生 → ManualEditorRow 包装承载(core TimeSlotRow 四字段
//! 不动, jw 四字段字面量构造禁破坏)。From<TimeSlotRow> 对位 Kotlin 默认值。
//! assertSame(引用穿透)以内容相等对位(Rust 值语义)。

use sleepy_core::model::Course;
use sleepy_core::time_table::{
    append_empty_row, build_time_json_from_rows, effective_rows_for_confirm, insert_edge_node,
    parse_time_slot_rows, remap_renumbered_edge_courses, remove_and_renumber,
    update_manual_row_time, validate_period_rows, EdgeClass, ManualEditorRow,
    PeriodValidationResult, TimeSlotRow,
};

fn row(node: i32, start: &str, end: &str) -> TimeSlotRow {
    TimeSlotRow {
        node,
        start: start.into(),
        end: end.into(),
        edge_class: None,
    }
}

fn edge(node: i32, start: &str, end: &str, class: EdgeClass) -> TimeSlotRow {
    TimeSlotRow {
        node,
        start: start.into(),
        end: end.into(),
        edge_class: Some(class),
    }
}

fn editor_rows(rows: &[TimeSlotRow]) -> Vec<ManualEditorRow> {
    rows.iter().cloned().map(ManualEditorRow::from).collect()
}

fn plain(rows: &[ManualEditorRow]) -> Vec<TimeSlotRow> {
    rows.iter().map(|r| r.row.clone()).collect()
}

fn course(id: i64, node: i32, irregular: bool) -> Course {
    Course {
        id,
        table_id: 1,
        group_id: format!("group-{id}"),
        course_name: format!("Course {id}"),
        day: 1,
        start_node: node,
        step: 1,
        start_week: 1,
        end_week: 16,
        color: "#FF6750A4".into(),
        is_irregular_node: irregular,
        ..Default::default()
    }
}

#[test]
fn deleting_then_appending_with_a_before_edge_leaves_a_valid_unique_node_range() {
    let before = edge(0, "06:00", "06:30", EdgeClass::Before);
    let standard = vec![row(1, "08:00", "08:45"), row(2, "10:00", "10:45")];
    let original = parse_time_slot_rows(&insert_edge_node(
        &build_time_json_from_rows(&standard),
        EdgeClass::Before,
        &before.start,
        &before.end,
    ));
    assert_eq!(
        vec![1, 2, 0],
        original.iter().map(|r| r.node).collect::<Vec<_>>()
    );

    let deleted = remove_and_renumber(&editor_rows(&original), 2);
    assert_eq!(vec![before.clone(), standard[0].clone()], plain(&deleted));

    let appended = append_empty_row(&deleted);
    let complete = update_manual_row_time(
        &appended,
        appended.last().unwrap().row.node,
        Some("09:00"),
        Some("09:45"),
    );

    assert_eq!(
        vec![0, 1, 2],
        complete.iter().map(|r| r.row.node).collect::<Vec<_>>()
    );
    assert_eq!(before, complete[0].row);
    assert_eq!(
        PeriodValidationResult::Valid,
        validate_period_rows(&plain(&complete))
    );
    assert_eq!(
        plain(&complete),
        parse_time_slot_rows(&build_time_json_from_rows(&plain(&complete)))
    );
}

#[test]
fn deleting_a_standard_keeps_before_identities_and_shifts_after_courses_together() {
    let original = vec![
        edge(-1, "06:00", "06:30", EdgeClass::Before),
        edge(0, "07:00", "07:30", EdgeClass::Before),
        row(1, "08:00", "08:45"),
        row(2, "10:00", "10:45"),
        row(3, "12:00", "12:45"),
        edge(4, "20:00", "20:30", EdgeClass::After),
        edge(5, "21:00", "21:30", EdgeClass::After),
    ];
    let deleted = remove_and_renumber(&editor_rows(&original), 2);
    let deleted_plain = plain(&deleted);

    assert_eq!(
        vec![-1, 0, 1, 2, 3, 4],
        deleted.iter().map(|r| r.row.node).collect::<Vec<_>>()
    );
    assert_eq!(original[..2], deleted_plain[..2]);
    let shifted: Vec<TimeSlotRow> = original[5..]
        .iter()
        .enumerate()
        .map(|(index, r)| TimeSlotRow {
            node: index as i32 + 3,
            ..r.clone()
        })
        .collect();
    assert_eq!(shifted, deleted_plain[4..]);
    assert_eq!(
        PeriodValidationResult::Valid,
        validate_period_rows(&deleted_plain)
    );

    let courses = vec![
        course(1, -1, true),
        course(2, 0, true),
        course(3, 4, true),
        course(4, 5, true),
        course(5, 2, false),
    ];
    assert_eq!(
        vec![
            courses[0].clone(),
            courses[1].clone(),
            Course {
                start_node: 3,
                ..courses[2].clone()
            },
            Course {
                start_node: 4,
                ..courses[3].clone()
            },
            courses[4].clone(),
        ],
        remap_renumbered_edge_courses(
            &courses,
            &build_time_json_from_rows(&original),
            &build_time_json_from_rows(&deleted_plain),
        )
    );
}

#[test]
fn deleting_a_standard_retains_unfinished_tail_and_an_established_invalid_card() {
    let before = edge(0, "06:00", "06:30", EdgeClass::Before);
    let established = row(1, "11:00", "08:45"); // 已确立但钟面非法的卡
    let after = edge(5, "22:00", "22:30", EdgeClass::After);
    let first_pending = row(3, "", "");
    let second_pending = row(4, "", "");
    let original = vec![
        before.clone(),
        established.clone(),
        row(2, "10:00", "10:45"),
        after.clone(),
        first_pending.clone(),
        second_pending.clone(),
    ];

    let deleted = remove_and_renumber(&editor_rows(&original), 2);

    assert_eq!(
        vec![
            before,
            established,
            TimeSlotRow { node: 4, ..after },
            TimeSlotRow {
                node: 2,
                ..first_pending
            },
            TimeSlotRow {
                node: 3,
                ..second_pending
            },
        ],
        plain(&deleted)
    );
    assert_eq!(
        vec![false, false, false, true, true],
        deleted
            .iter()
            .map(|r| r.pending_manual_insertion)
            .collect::<Vec<_>>()
    );
}

// ===== updateManualRowTime 增量分支 =====

#[test]
fn partial_or_reversed_input_stays_in_place_and_unknown_node_is_noop() {
    let rows = editor_rows(&[
        row(1, "08:00", "08:45"),
        row(2, "", ""),
        row(3, "10:00", "10:45"),
    ]);
    // 只填 start: 卡不动(不能移到用户第二个选择器下面)。
    let partial = update_manual_row_time(&rows, 2, Some("09:00"), None);
    assert_eq!(
        vec![1, 2, 3],
        partial.iter().map(|r| r.row.node).collect::<Vec<_>>()
    );
    assert_eq!("09:00", partial[1].row.start);
    assert!(partial[1].pending_manual_insertion);
    // 双钟面齐但回绕: 仍留原位, 存储 flag 保持 true(非派生)。
    let reversed = update_manual_row_time(&rows, 2, Some("12:00"), Some("09:00"));
    assert_eq!(2, reversed[1].row.node);
    assert!(reversed[1].pending_manual_insertion);
    // 未知 node 原样。
    assert_eq!(
        rows,
        update_manual_row_time(&rows, 99, Some("09:00"), Some("09:45"))
    );
    // 已确立卡改时间保持 node。
    let edited = update_manual_row_time(&rows, 3, Some("11:00"), Some("11:45"));
    assert_eq!(3, edited[2].row.node);
    assert_eq!("11:00", edited[2].row.start);
    // 已确立卡改成回绕钟面: flag 保持 false(存储语义, 不可派生)。
    let broken = update_manual_row_time(&rows, 3, Some("12:00"), Some("09:00"));
    assert!(!broken[2].pending_manual_insertion);
    assert_eq!(3, broken[2].row.node);
}

#[test]
fn newly_completed_card_joins_clock_order_and_equal_starts_keep_existing_ahead() {
    // 完成卡按钟面插入既有确立卡之间; 相等 start 既有卡在前。
    let rows = editor_rows(&[
        row(1, "08:00", "08:45"),
        row(2, "10:00", "10:45"),
        row(3, "", ""),
    ]);
    let completed = update_manual_row_time(&rows, 3, Some("09:00"), Some("09:45"));
    assert_eq!(
        vec!["08:00", "09:00", "10:00"],
        completed
            .iter()
            .map(|r| r.row.start.as_str())
            .collect::<Vec<_>>()
    );
    assert_eq!(
        vec![1, 2, 3],
        completed.iter().map(|r| r.row.node).collect::<Vec<_>>()
    );
    assert!(
        completed.iter().all(|r| !r.pending_manual_insertion),
        "完成成功显式置 false"
    );
    let equal = update_manual_row_time(&rows, 3, Some("08:00"), Some("08:45"));
    assert_eq!(
        vec!["08:00", "08:00", "10:00"],
        equal
            .iter()
            .map(|r| r.row.start.as_str())
            .collect::<Vec<_>>()
    );
    // 新完成卡在既有卡之后(相等不抢占)。
    assert_eq!("", rows[2].row.start);
    assert!(!equal[1].pending_manual_insertion);
}

// ===== PeriodTableBindConfirmRowsTest =====

fn feedback_schedule_json() -> String {
    let starts = [
        (1, "08:10"),
        (2, "08:55"),
        (3, "09:40"),
        (4, "10:35"),
        (5, "11:20"),
        (6, "14:50"),
        (7, "15:35"),
        (8, "16:20"),
        (9, "17:05"),
        (10, "19:00"),
        (11, "19:45"),
        (12, "20:30"),
        (13, "21:15"),
    ];
    let rows: Vec<TimeSlotRow> = starts
        .iter()
        .map(|(n, s)| {
            let (sh, sm) = s.split_once(':').unwrap();
            let (sh, sm): (i32, i32) = (sh.parse().unwrap(), sm.parse().unwrap());
            let em = sm + 40;
            let eh = sh + if em >= 60 { 1 } else { 0 };
            row(*n, s, &format!("{:02}:{:02}", eh, em % 60))
        })
        .collect();
    build_time_json_from_rows(&rows)
}

/// 教务协议没回节次时间 → 手动 rows 全空 → 绑了表 → 校验必须用表 timeJson。
#[test]
fn bind_existing_table_hydrates_manual_blank_rows_with_table_times() {
    let manual_blank: Vec<TimeSlotRow> = (1..=13).map(|it| row(it, "", "")).collect();
    let tables = vec![(42i64, feedback_schedule_json())];
    let effective = effective_rows_for_confirm(&manual_blank, Some(42), &tables);
    assert_eq!(
        13,
        effective.len(),
        "绑表时 rows 必须来自该表, 与手动 rows 全空无关"
    );
    assert_eq!(
        "08:10", effective[0].start,
        "第1节必须是表的时间, 不能再是空串"
    );
    assert_eq!("08:50", effective[0].end);
    assert_eq!("21:15", effective[12].start);
    assert_eq!("21:55", effective[12].end);
}

/// None(未绑) → 维持手动 rows 原值(旧逻辑)。
#[test]
fn bind_none_returns_manual_rows_unchanged() {
    let manual = vec![row(1, "09:00", "09:45")];
    let tables = vec![(42i64, feedback_schedule_json())];
    assert_eq!(manual, effective_rows_for_confirm(&manual, None, &tables));
}

/// -1(本次导入自动建表) → 维持手动 rows(落库即建, 不引表)。
#[test]
fn bind_minus_one_synthetic_uses_manual_rows() {
    let manual = vec![row(1, "09:00", "09:45")];
    let tables = vec![(42i64, feedback_schedule_json())];
    assert_eq!(
        manual,
        effective_rows_for_confirm(&manual, Some(-1), &tables)
    );
}

/// id>0 但表列表里找不到 → 兜底用手动 rows, 不抛异常。
#[test]
fn bind_existing_table_not_in_list_falls_back_to_manual() {
    let manual = vec![row(1, "09:00", "09:45")];
    let tables = vec![(42i64, feedback_schedule_json())];
    assert_eq!(
        manual,
        effective_rows_for_confirm(&manual, Some(999), &tables)
    );
}
