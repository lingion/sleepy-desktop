//! ImportedPeriodTableDraftTest.kt(7 用例)+ ImportPeriodValidationTest.kt(4 用例)
//! 逐条移植。Robolectric 资源文案折算为 core error_message()/slot_time_required
//! 的同一期望字符串(期望值独立字面量)。

use chrono::NaiveDate;
use sleepy_core::model::{Course, PeriodTable};
use sleepy_core::time_table::{parse_time_slot_rows, validate_period_rows, TimeSlotRow};
use sleepy_jw::pipeline::import_policy::effective_time_json;
use sleepy_jw::pipeline::periods::imported_period_table_draft;
use sleepy_jw::pipeline::preview::import_period_validation_error;

const CONFIRMED: &str =
    r#"[{"node":1,"start":"09:10","end":"10:00"},{"node":2,"start":"10:15","end":"11:05"}]"#;

const VALID_COMBO: &str = r#"{"name":"s","publicSchedules":[{"name":"summer","startDate":"2026-05-01","endDate":"2026-09-30","timeSlots":[{"number":2,"startTime":"10:00","endTime":"10:50"}]}]}"#;

fn date(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap()
}

// ---- ImportedPeriodTableDraftTest ----

#[test]
fn confirmed_rows_own_new_schedule_and_count() {
    let draft = imported_period_table_draft(None, "Imported", CONFIRMED, "")
        .unwrap()
        .expect("私有草稿必须存在");
    assert_eq!(draft.name, "Imported");
    assert_eq!(draft.time_json, CONFIRMED);
    assert_eq!(draft.nodes_per_day, 2);
    assert_eq!(parse_time_slot_rows(&draft.time_json)[0].start, "09:10");
}

#[test]
fn explicit_shared_binding_does_not_create_or_overwrite_period_table() {
    assert_eq!(
        imported_period_table_draft(Some(7), "Imported", CONFIRMED, "").unwrap(),
        None
    );
}

#[test]
fn combination_cannot_be_dropped_when_binding_shared_period_table() {
    let err =
        imported_period_table_draft(Some(7), "Imported", CONFIRMED, r#"{"publicSchedules":[]}"#)
            .unwrap_err();
    assert_eq!(err, "组合时段不能绑定已有共享作息表，请选择新建作息表");
}

#[test]
fn separate_imports_have_independent_unsaved_drafts() {
    let a = imported_period_table_draft(None, "A", CONFIRMED, "")
        .unwrap()
        .unwrap();
    let b = imported_period_table_draft(None, "B", &CONFIRMED.replace("09:10", "09:20"), "")
        .unwrap()
        .unwrap();
    assert_eq!(a.id, 0);
    assert_eq!(b.id, 0);
    assert_eq!(parse_time_slot_rows(&a.time_json)[0].start, "09:10");
    assert_eq!(parse_time_slot_rows(&b.time_json)[0].start, "09:20");
}

#[test]
fn valid_combination_is_kept_on_new_schedule() {
    let draft = imported_period_table_draft(None, "Imported", CONFIRMED, VALID_COMBO)
        .unwrap()
        .unwrap();
    assert_eq!(draft.combo_schedule_json, VALID_COMBO);
    let summer = parse_time_slot_rows(&effective_time_json(&draft, date(2026, 6, 1)));
    assert_eq!(summer.last().unwrap().start, "10:00");
    assert_eq!(effective_time_json(&draft, date(2026, 1, 1)), CONFIRMED);
}

#[test]
fn unusable_combination_is_skipped_and_courses_still_import_on_base_schedule() {
    // endDate 早于 startDate → 组合不可用。
    let broken = VALID_COMBO.replace("2026-09-30", "2026-04-01");
    let draft = imported_period_table_draft(None, "Imported", CONFIRMED, &broken)
        .unwrap()
        .unwrap();
    assert_eq!(draft.combo_schedule_json, "", "不可用组合必须清空");
    assert_eq!(draft.time_json, CONFIRMED, "课程仍按确认的 base 作息导入");
    assert_eq!(effective_time_json(&draft, date(2026, 6, 1)), CONFIRMED);
}

#[test]
fn corrupt_stored_combination_falls_back_to_base_schedule_on_every_date() {
    let stored = PeriodTable {
        name: "stored".into(),
        nodes_per_day: 2,
        time_json: CONFIRMED.into(),
        combo_schedule_json: "{not json".into(),
        ..PeriodTable::default()
    };
    assert_eq!(effective_time_json(&stored, date(2026, 6, 1)), CONFIRMED);
    assert_eq!(effective_time_json(&stored, date(2026, 1, 1)), CONFIRMED);
}

// ---- ImportPeriodValidationTest ----

fn course(node: i32, step: i32) -> Course {
    Course {
        table_id: 0,
        group_id: String::new(),
        course_name: "实验".into(),
        day: 2,
        start_node: node,
        step,
        start_week: 13,
        end_week: 16,
        week_type: 0,
        color: "#123456".into(),
        ..Course::default()
    }
}

fn row(node: i32, start: &str, end: &str) -> TimeSlotRow {
    TimeSlotRow {
        node,
        start: start.into(),
        end: end.into(),
        edge_class: None,
    }
}

#[test]
fn overlapping_rows_cannot_be_confirmed_even_when_each_row_has_valid_clocks() {
    let rows = vec![row(1, "21:35", "22:20"), row(2, "21:45", "22:30")];
    assert_eq!(
        import_period_validation_error(&[course(1, 1)], &rows),
        Some(validate_period_rows(&rows).error_message())
    );
    // 期望文案独立字面量(基线 PeriodValidationResult.errorMessage Overlap 分支)。
    assert_eq!(
        import_period_validation_error(&[course(1, 1)], &rows).unwrap(),
        "第 1 节与第 2 节时间冲突：第 1 节于 22:20 结束，晚于第 2 节开始时间 21:45"
    );
}

#[test]
fn out_of_range_clock_cannot_be_confirmed() {
    let rows = vec![row(1, "24:00", "25:00")];
    assert_eq!(
        import_period_validation_error(&[course(1, 1)], &rows),
        Some(validate_period_rows(&rows).error_message())
    );
    assert_eq!(
        import_period_validation_error(&[course(1, 1)], &rows),
        Some("第 1 节时间格式不正确，需为 HH:mm".to_string())
    );
}

#[test]
fn deleting_a_required_period_still_reports_it_before_saving() {
    let rows = vec![row(1, "08:30", "09:15")];
    assert_eq!(
        import_period_validation_error(&[course(1, 2)], &rows),
        Some("第 2 节时间不能为空".to_string())
    );
}

#[test]
fn valid_touching_periods_and_actual_time_course_can_be_confirmed() {
    let rows = vec![row(1, "08:30", "09:15"), row(2, "09:15", "10:00")];
    let actual = Course {
        own_time: true,
        start_time: "18:00".into(),
        end_time: "19:00".into(),
        ..course(13, 1)
    };
    assert_eq!(
        import_period_validation_error(&[course(1, 2), actual], &rows),
        None
    );
}
