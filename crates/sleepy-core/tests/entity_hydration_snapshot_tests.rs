//! TimeTableBindingSnapshotTest.kt(4) + Issue40ContractTest.kt(4) +
//! ImportedPeriodTableDraftTest.corruptStoredCombinationFallsBackToBaseScheduleOnEveryDate
//! 逐条移植(b356e2349)。实体行为: effectiveTimeJson/hydratedWith/
//! snapshotForBind/restoredForUnbind。

use chrono::NaiveDate;
use sleepy_core::model::{Course, PeriodTable, TimeTable};
use sleepy_core::time_table::{effective_course_time, preview_period_table_change};

const OLD_JSON: &str = r#"[{"node":1,"start":"08:00","end":"08:45"},{"node":2,"start":"08:55","end":"09:40"},{"node":3,"start":"10:00","end":"10:45"}]"#;
const NEW_JSON: &str = r#"[{"node":1,"start":"08:30","end":"09:15"},{"node":2,"start":"09:25","end":"10:10"},{"node":3,"start":"10:20","end":"11:05"}]"#;

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

fn table(
    period_table_id: Option<i64>,
    time_json: &str,
    nodes_per_day: i32,
    smart_config_json: &str,
    pre_bind_snapshot_json: &str,
) -> TimeTable {
    TimeTable {
        id: 7,
        name: "正式课表".into(),
        start_date: "2026-02-23".into(),
        max_week: 16,
        nodes_per_day,
        time_json: time_json.into(),
        smart_config_json: smart_config_json.into(),
        period_table_id,
        pre_bind_snapshot_json: pre_bind_snapshot_json.into(),
        ..Default::default()
    }
}

fn snap_table() -> TimeTable {
    table(
        None,
        r#"[{"node":1,"start":"08:20","end":"09:05"}]"#,
        1,
        "manual",
        "",
    )
}

fn course(name: &str, start_node: i32, step: i32, own_time: bool) -> Course {
    Course {
        id: 0,
        group_id: format!("g-{name}"),
        table_id: 1,
        course_name: name.into(),
        day: 1,
        start_node,
        step,
        start_week: 1,
        end_week: 16,
        color: "#FF6750A4".into(),
        own_time,
        start_time: if own_time {
            "07:00".into()
        } else {
            String::new()
        },
        end_time: if own_time {
            "08:30".into()
        } else {
            String::new()
        },
        ..Default::default()
    }
}

// ---------------- TimeTableBindingSnapshotTest ----------------

#[test]
fn first_bind_keeps_compat_columns_and_records_snapshot() {
    let original = snap_table();
    let bound = original.snapshot_for_bind(42);
    assert_eq!(Some(42), bound.period_table_id);
    assert_eq!(original.time_json, bound.time_json);
    assert_eq!(original.nodes_per_day, bound.nodes_per_day);
    assert_eq!(original.smart_config_json, bound.smart_config_json);
    assert!(
        bound.pre_bind_snapshot_json.contains("08:20"),
        "快照必须带原 timeJson"
    );
    assert!(
        bound.pre_bind_snapshot_json.contains("\"n\":1"),
        "快照必须带原 nodesPerDay"
    );
}

#[test]
fn rebind_does_not_refresh_first_snapshot() {
    let first = snap_table().snapshot_for_bind(42);
    let rebound = TimeTable {
        period_table_id: Some(99),
        ..first.clone()
    };
    assert_eq!(first.pre_bind_snapshot_json, rebound.pre_bind_snapshot_json);
    assert_eq!(first.time_json, rebound.time_json);
}

#[test]
fn unbind_restores_manual_columns_and_clears_snapshot() {
    let original = snap_table();
    let mut bound = original.snapshot_for_bind(42);
    bound.time_json = r#"[{"node":1,"start":"08:10","end":"08:50"}]"#.into();
    bound.smart_config_json = "tampered".into();
    let unbound = bound.restored_for_unbind();
    assert_eq!(None, unbound.period_table_id);
    assert_eq!(original.time_json, unbound.time_json);
    assert_eq!(original.nodes_per_day, unbound.nodes_per_day);
    assert_eq!(original.smart_config_json, unbound.smart_config_json);
    assert_eq!("", unbound.pre_bind_snapshot_json);
}

#[test]
fn unbind_without_snapshot_falls_back_to_current_compat_columns() {
    let corrupted = table(Some(99), "[]", 1, "manual", "");
    let unbound = corrupted.restored_for_unbind();
    assert_eq!(None, unbound.period_table_id);
    assert_eq!("[]", unbound.time_json);
}

/// 快照损坏(非对象/坏 JSON)按原样解绑 — restoredForUnbind 的 runCatching null 分支。
#[test]
fn unbind_with_corrupt_snapshot_falls_back_too() {
    for bad in ["{not json", "[]", "null"] {
        let corrupted = table(Some(99), "[]", 5, "manual", bad);
        let unbound = corrupted.restored_for_unbind();
        assert_eq!(None, unbound.period_table_id);
        assert_eq!("[]", unbound.time_json);
        assert_eq!(5, unbound.nodes_per_day);
        assert_eq!("", unbound.pre_bind_snapshot_json);
    }
}

/// 快照缺字段走 optInt/optString 回退当前列(旧版本部分快照)。
#[test]
fn unbind_snapshot_missing_fields_fall_back_per_field() {
    let t = table(Some(9), "current-t", 5, "current-s", r#"{"n":2}"#);
    let unbound = t.restored_for_unbind();
    assert_eq!(2, unbound.nodes_per_day);
    assert_eq!("current-t", unbound.time_json);
    assert_eq!("current-s", unbound.smart_config_json);
}

// ---------------- Issue40ContractTest ----------------

#[test]
fn contract_bind_switch_keeps_course_nodes_unchanged() {
    let courses = vec![course("高数", 1, 2, false), course("英语", 3, 1, false)];
    let preview = preview_period_table_change(OLD_JSON, NEW_JSON, &courses);
    assert_eq!(2, preview.changed_courses.len());
    for change in &preview.changed_courses {
        let original = courses
            .iter()
            .find(|c| c.course_name == change.course_name)
            .unwrap();
        assert_eq!(
            original.start_node, change.start_node,
            "startNode 不得被改写(§9.1)"
        );
        assert_eq!(original.step, change.step, "step 不得被改写(§9.1)");
    }
}

#[test]
fn contract_shared_period_table_edit_reaches_all_bound_tables() {
    let period = PeriodTable {
        id: 7,
        name: "春季作息".into(),
        nodes_per_day: 3,
        time_json: NEW_JSON.into(),
        ..Default::default()
    };
    let date = d(2026, 6, 1);
    let bound: Vec<TimeTable> = [
        ("#111111", true, 1),
        ("#222222", false, 2),
        ("#333333", false, 3),
    ]
    .iter()
    .map(|(color, is_default, id)| TimeTable {
        id: *id,
        name: format!("课表{}", ["A", "B", "C"][(*id - 1) as usize]),
        start_date: "2026-02-23".into(),
        max_week: 16,
        nodes_per_day: 3,
        time_json: OLD_JSON.into(),
        color: (*color).into(),
        is_default: *is_default,
        period_table_id: Some(7),
        ..Default::default()
    })
    .collect();
    let hydrated: Vec<TimeTable> = bound
        .iter()
        .map(|t| t.hydrated_with(Some(&period), date))
        .collect();
    assert!(hydrated.iter().all(|t| t.time_json == NEW_JSON));
    assert!(hydrated.iter().all(|t| t.nodes_per_day == 3));
    assert_eq!("课表A", hydrated[0].name);
    assert!(hydrated[0].is_default);
    assert_eq!("#222222", hydrated[1].color);
}

#[test]
fn contract_unbound_table_falls_back_to_legacy_columns() {
    let t = TimeTable {
        id: 1,
        name: "T".into(),
        start_date: "2026-02-23".into(),
        max_week: 16,
        nodes_per_day: 3,
        time_json: OLD_JSON.into(),
        color: "#111111".into(),
        ..Default::default()
    };
    let hydrated = t.hydrated_with(None, d(2026, 6, 1));
    assert_eq!(OLD_JSON, hydrated.time_json);
    assert_eq!(3, hydrated.nodes_per_day);
    assert_eq!(t, hydrated);
}

#[test]
fn contract_own_time_courses_keep_absolute_times_after_period_edit() {
    let own = course("自定义课", 1, 2, true);
    let regular = course("高数", 1, 2, false);
    let preview = preview_period_table_change(OLD_JSON, NEW_JSON, &[own, regular]);
    assert!(preview
        .changed_courses
        .iter()
        .all(|c| c.course_name != "自定义课"));
    let from_old = effective_course_time(true, "07:00", "08:30", 1, 2, OLD_JSON);
    let from_new = effective_course_time(true, "07:00", "08:30", 1, 2, NEW_JSON);
    assert_eq!(from_old, from_new);
    assert_eq!(Some(("07:00".to_string(), "08:30".to_string())), from_new);
}

// ---------------- effectiveTimeJson(PeriodTableEntity.kt:48-55) ----------------

#[test]
fn corrupt_stored_combination_falls_back_to_base_schedule_on_every_date() {
    let confirmed =
        r#"[{"node":1,"start":"09:10","end":"10:00"},{"node":2,"start":"10:15","end":"11:05"}]"#;
    let stored = PeriodTable {
        name: "stored".into(),
        nodes_per_day: 2,
        time_json: confirmed.into(),
        combo_schedule_json: "{not json".into(),
        ..Default::default()
    };
    assert_eq!(confirmed, stored.effective_time_json(d(2026, 6, 1)));
    assert_eq!(confirmed, stored.effective_time_json(d(2026, 1, 1)));
}

#[test]
fn effective_time_json_resolves_valid_combo_and_blank_means_base() {
    let confirmed =
        r#"[{"node":1,"start":"09:10","end":"10:00"},{"node":2,"start":"10:15","end":"11:05"}]"#;
    let combo = r#"{"name":"s","publicSchedules":[{"name":"summer","startDate":"2026-05-01","endDate":"2026-09-30","timeSlots":[{"number":2,"startTime":"10:00","endTime":"10:50"}]}]}"#;
    let p = PeriodTable {
        nodes_per_day: 2,
        time_json: confirmed.into(),
        combo_schedule_json: combo.into(),
        ..Default::default()
    };
    let summer = p.effective_time_json(d(2026, 6, 1));
    assert!(summer.contains("\"start\":\"10:00\""));
    assert_eq!(confirmed, p.effective_time_json(d(2026, 1, 1)));
    let blank = PeriodTable {
        combo_schedule_json: "  ".into(),
        ..p.clone()
    };
    assert_eq!(confirmed, blank.effective_time_json(d(2026, 6, 1)));
}
