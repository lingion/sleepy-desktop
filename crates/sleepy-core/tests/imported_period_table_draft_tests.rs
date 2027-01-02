//! ImportedPeriodTableDraftTest.kt(7 用例, b356e2349)逐条移植。
//! 不可用组合不阻断导入(课程仍按 base 作息); 绑定共享表 + 非空组合 → Err(require)。

use chrono::NaiveDate;
use sleepy_core::effective_period::imported_period_table_draft;
use sleepy_core::time_table::parse_time_slot_rows;

const CONFIRMED: &str =
    r#"[{"node":1,"start":"09:10","end":"10:00"},{"node":2,"start":"10:15","end":"11:05"}]"#;
const VALID_COMBO: &str = r#"{"name":"s","publicSchedules":[{"name":"summer","startDate":"2026-05-01","endDate":"2026-09-30","timeSlots":[{"number":2,"startTime":"10:00","endTime":"10:50"}]}]}"#;

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

#[test]
fn confirmed_rows_own_new_schedule_and_count() {
    let draft = imported_period_table_draft(None, "Imported", CONFIRMED, "")
        .unwrap()
        .unwrap();
    assert_eq!("Imported", draft.name);
    assert_eq!(CONFIRMED, draft.time_json);
    assert_eq!(2, draft.nodes_per_day);
    assert_eq!("09:10", parse_time_slot_rows(&draft.time_json)[0].start);
}

#[test]
fn explicit_shared_binding_does_not_create_or_overwrite_period_table() {
    assert_eq!(
        Ok(None),
        imported_period_table_draft(Some(7), "Imported", CONFIRMED, "")
    );
}

#[test]
fn combination_cannot_be_dropped_when_binding_shared_period_table() {
    assert_eq!(
        Err("组合时段不能绑定已有共享作息表，请选择新建作息表".to_string()),
        imported_period_table_draft(Some(7), "Imported", CONFIRMED, r#"{"publicSchedules":[]}"#)
    );
}

#[test]
fn separate_imports_have_independent_unsaved_drafts() {
    let a = imported_period_table_draft(None, "A", CONFIRMED, "")
        .unwrap()
        .unwrap();
    let b = imported_period_table_draft(None, "B", &CONFIRMED.replace("09:10", "09:20"), "")
        .unwrap()
        .unwrap();
    assert_eq!(0, a.id);
    assert_eq!(0, b.id);
    assert_eq!("09:10", parse_time_slot_rows(&a.time_json)[0].start);
    assert_eq!("09:20", parse_time_slot_rows(&b.time_json)[0].start);
}

#[test]
fn valid_combination_is_kept_on_new_schedule() {
    let draft = imported_period_table_draft(None, "Imported", CONFIRMED, VALID_COMBO)
        .unwrap()
        .unwrap();
    assert_eq!(VALID_COMBO, draft.combo_schedule_json);
    let summer_rows = parse_time_slot_rows(&draft.effective_time_json(d(2026, 6, 1)));
    assert_eq!("10:00", summer_rows.last().unwrap().start);
    assert_eq!(CONFIRMED, draft.effective_time_json(d(2026, 1, 1)));
}

#[test]
fn unusable_combination_is_skipped_and_courses_still_import_on_base_schedule() {
    let broken = VALID_COMBO.replace("2026-09-30", "2026-04-01"); // endDate 早于 startDate
    let draft = imported_period_table_draft(None, "Imported", CONFIRMED, &broken)
        .unwrap()
        .unwrap();
    assert_eq!("", draft.combo_schedule_json, "不可用组合不得入库");
    assert_eq!(CONFIRMED, draft.time_json, "课程仍拿确认的 base 作息");
    assert_eq!(CONFIRMED, draft.effective_time_json(d(2026, 6, 1)));
}

#[test]
fn corrupt_stored_combination_falls_back_to_base_schedule_on_every_date() {
    // 与 entity_hydration_snapshot_tests 同源用例, 此处按导入草稿入口再锁一遍。
    let draft = imported_period_table_draft(None, "Imported", CONFIRMED, "{not json")
        .unwrap()
        .unwrap();
    assert_eq!("", draft.combo_schedule_json);
    assert_eq!(CONFIRMED, draft.effective_time_json(d(2026, 6, 1)));
    assert_eq!(CONFIRMED, draft.effective_time_json(d(2026, 1, 1)));
}

/// nodes 下限 coerceAtLeast(1): 确认行空数组时仍建 1 节表。
#[test]
fn empty_confirmed_rows_still_create_one_node_draft() {
    let draft = imported_period_table_draft(None, "E", "[]", "")
        .unwrap()
        .unwrap();
    assert_eq!(1, draft.nodes_per_day);
}
