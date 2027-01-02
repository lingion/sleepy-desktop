//! ManualTimeSlotSmartInsertionTest.kt(7 用例)逐条移植(b356e2349)。
//! 手动编辑智能插入契约: updateManualRowTime 完成/插入 +
//! insertEdgeNode/appendEmptyRow/remapCourseNodes/inferSmartPeriodConfig 联链。
//! DeletionRegression 3 例已收口(core manual_time_slot_editor_tests), 本文件零重复;
//! 第 6 例消费 inferSmartPeriodConfig(sleepy-jw 单点), 故落 jw 测试域。
//! pendingManualInsertion 第五存储字段由 ManualEditorRow 承载, From 对位默认值。

use sleepy_core::time_table::{
    append_empty_row, build_time_json_from_rows, insert_edge_node, parse_time_slot_rows,
    remap_course_nodes, update_manual_row_time, validate_period_rows, EdgeClass, ManualEditorRow,
    PeriodValidationResult, TimeSlotRow,
};
use sleepy_jw::pipeline::smart_config::infer_smart_period_config;

fn row(node: i32, start: &str, end: &str) -> TimeSlotRow {
    TimeSlotRow {
        node,
        start: start.into(),
        end: end.into(),
        edge_class: None,
    }
}

fn initial() -> Vec<ManualEditorRow> {
    [
        row(1, "08:00", "08:45"),
        row(2, "10:00", "10:45"),
        row(3, "", ""),
    ]
    .iter()
    .cloned()
    .map(ManualEditorRow::from)
    .collect()
}

fn plain(rows: &[ManualEditorRow]) -> Vec<TimeSlotRow> {
    rows.iter().map(|r| r.row.clone()).collect()
}

fn starts(rows: &[ManualEditorRow]) -> Vec<String> {
    rows.iter().map(|r| r.row.start.clone()).collect()
}

fn nodes(rows: &[ManualEditorRow]) -> Vec<i32> {
    rows.iter().map(|r| r.row.node).collect()
}

#[test]
fn android_new_card_waits_for_both_clocks_then_joins_its_chronological_position() {
    let partial = update_manual_row_time(&initial(), 3, Some("09:00"), None);
    assert_eq!(vec!["08:00", "10:00", "09:00"], starts(&partial));

    let complete = update_manual_row_time(&partial, 3, None, Some("09:45"));
    assert_eq!(vec!["08:00", "09:00", "10:00"], starts(&complete));
    assert_eq!(vec![1, 2, 3], nodes(&complete));
    let plain_rows = plain(&complete);
    assert_eq!(
        plain_rows,
        parse_time_slot_rows(&build_time_json_from_rows(&plain_rows)),
    );
}

#[test]
fn android_end_can_be_filled_before_start_and_another_blank_card_stays_at_the_tail() {
    let mut with_another_blank = initial();
    with_another_blank.push(ManualEditorRow::from(row(4, "", "")));
    let partial = update_manual_row_time(&with_another_blank, 3, None, Some("07:45"));
    assert_eq!(starts(&with_another_blank), starts(&partial));

    let complete = update_manual_row_time(&partial, 3, Some("07:00"), None);
    assert_eq!(vec!["07:00", "08:00", "10:00", ""], starts(&complete));
    assert_eq!(vec![1, 2, 3, 4], nodes(&complete));
}

#[test]
fn android_reversed_invalid_or_overnight_clocks_keep_the_card_in_place_for_correction() {
    for (start, end) in [("09:45", "09:00"), ("09:00", "09:00"), ("26:00", "26:45")] {
        let changed = update_manual_row_time(&initial(), 3, Some(start), Some(end));
        assert_eq!(vec![1, 2, 3], nodes(&changed));
        assert_eq!(start, changed.last().unwrap().row.start);
        assert_eq!(end, changed.last().unwrap().row.end);
    }
}

#[test]
fn android_editing_an_established_card_retains_its_section_instead_of_reordering_all_courses() {
    let changed = update_manual_row_time(&initial(), 2, Some("07:00"), None);
    assert_eq!(vec!["08:00", "07:00", ""], starts(&changed));
    assert_eq!(vec![1, 2, 3], nodes(&changed));
}

#[test]
fn android_edge_identities_and_metadata_survive_standard_card_insertion() {
    let before = TimeSlotRow {
        node: 0,
        start: "06:00".into(),
        end: "06:30".into(),
        edge_class: Some(EdgeClass::Before),
    };
    let after = TimeSlotRow {
        node: 4,
        start: "22:00".into(),
        end: "22:30".into(),
        edge_class: Some(EdgeClass::After),
    };
    let mut rows = vec![ManualEditorRow::from(before.clone())];
    rows.extend(initial());
    rows.push(ManualEditorRow::from(after.clone()));
    let changed = update_manual_row_time(&rows, 3, Some("09:00"), Some("09:45"));

    assert_eq!(before, changed.first().unwrap().row);
    assert_eq!(after, changed.last().unwrap().row);
    assert_eq!(vec![0, 1, 2, 3, 4], nodes(&changed));
    assert_eq!(
        vec!["06:00", "08:00", "09:00", "10:00", "22:00"],
        starts(&changed)
    );
}

#[test]
fn android_real_edge_creation_append_and_completion_keep_standard_nodes_contiguous() {
    let first_two: Vec<TimeSlotRow> = plain(&initial()).into_iter().take(2).collect();
    let old_json = insert_edge_node(
        &build_time_json_from_rows(&first_two),
        EdgeClass::After,
        "22:00",
        "22:30",
    );
    let appended = append_empty_row(
        &parse_time_slot_rows(&old_json)
            .iter()
            .cloned()
            .map(ManualEditorRow::from)
            .collect::<Vec<_>>(),
    );
    assert_eq!(3, appended.last().unwrap().row.node);
    let after_rows: Vec<&ManualEditorRow> = appended
        .iter()
        .filter(|r| r.row.edge_class == Some(EdgeClass::After))
        .collect();
    assert_eq!(1, after_rows.len());
    assert_eq!(4, after_rows[0].row.node);
    let partial = update_manual_row_time(
        &appended,
        appended.last().unwrap().row.node,
        Some("09:00"),
        None,
    );
    let complete = update_manual_row_time(
        &partial,
        appended.last().unwrap().row.node,
        None,
        Some("09:45"),
    );

    assert_eq!(vec![1, 2, 3, 4], nodes(&complete));
    assert_eq!(vec!["08:00", "09:00", "10:00", "22:00"], starts(&complete));
    assert_eq!(
        Some(EdgeClass::After),
        complete.last().unwrap().row.edge_class
    );
    let plain_rows = plain(&complete);
    assert_eq!(
        PeriodValidationResult::Valid,
        validate_period_rows(&plain_rows)
    );
    let new_json = build_time_json_from_rows(&plain_rows);
    assert_eq!(plain_rows, parse_time_slot_rows(&new_json));
    assert_eq!((4, 1), remap_course_nodes(3, 1, &old_json, &new_json));
    assert_eq!(
        3,
        infer_smart_period_config(&plain_rows, None)
            .unwrap()
            .total_periods
    );
}

#[test]
fn android_multiple_after_edges_shift_together_while_before_node_identities_remain_unchanged() {
    let first_two: Vec<TimeSlotRow> = plain(&initial()).into_iter().take(2).collect();
    let mut json = build_time_json_from_rows(&first_two);
    json = insert_edge_node(&json, EdgeClass::Before, "06:30", "07:00");
    json = insert_edge_node(&json, EdgeClass::After, "22:00", "22:30");
    json = insert_edge_node(&json, EdgeClass::After, "22:30", "23:00");
    let appended = append_empty_row(
        &parse_time_slot_rows(&json)
            .iter()
            .cloned()
            .map(ManualEditorRow::from)
            .collect::<Vec<_>>(),
    );
    let complete = update_manual_row_time(
        &appended,
        appended.last().unwrap().row.node,
        Some("09:00"),
        Some("09:45"),
    );

    assert_eq!(vec![0, 1, 2, 3, 4, 5], nodes(&complete));
    let classes: Vec<Option<EdgeClass>> = complete.iter().map(|r| r.row.edge_class).collect();
    assert_eq!(
        vec![
            Some(EdgeClass::Before),
            None,
            None,
            None,
            Some(EdgeClass::After),
            Some(EdgeClass::After)
        ],
        classes,
    );
    assert_eq!(
        PeriodValidationResult::Valid,
        validate_period_rows(&plain(&complete))
    );
}
