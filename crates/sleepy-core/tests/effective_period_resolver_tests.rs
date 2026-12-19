//! EffectivePeriodResolverTest.kt(419 行, b356e2349)逐条移植。
//! 七校实测作息夹具来自 shiguang_warehouse 7c9e1907 采集(含 QDU 季节差异)。
//! fail-closed: 非法输入一律 Err 带可诊断文案, 禁静默 base 兜底。
//! Kotlin UnsupportedOperationException 不可变列表用例以 Rust 所有权快照语义对位。

use chrono::NaiveDate;
use serde_json::{json, Value};
use sleepy_core::effective_period::{resolve, resolve_date_str, validate};
use sleepy_core::time_table::{build_time_json_from_rows, parse_time_slot_rows, TimeSlotRow};

const HZU_SUMMER: &str = "08:00-08:50 09:00-09:50 10:10-11:00 11:10-12:00 14:30-15:20 15:30-16:20 16:40-17:30 17:40-18:30 19:30-20:20 20:30-21:20";
const HZU_WINTER: &str = "08:00-08:50 09:00-09:50 10:10-11:00 11:10-12:00 14:00-14:50 15:00-15:50 16:10-17:00 17:10-18:00 19:30-20:20 20:30-21:20";
const NWAFU_WINTER: &str = "08:00-08:45 08:55-09:40 10:10-10:55 11:05-11:50 14:00-14:45 14:55-15:40 16:00-16:45 16:55-17:40 19:00-19:45 19:50-20:35 20:40-21:25";
const NWAFU_SUMMER: &str = "08:00-08:45 08:55-09:40 10:10-10:55 11:05-11:50 14:30-15:15 15:25-16:10 16:30-17:15 17:25-18:10 19:30-20:15 20:20-21:05 21:10-21:55";
const QDU_SUMMER: &str = "08:00-08:50 09:00-09:50 10:10-11:00 11:10-12:00 14:00-14:50 15:00-15:50 16:00-16:50 17:00-17:50 19:00-19:50 20:00-20:50 21:00-21:50";
const QDU_WINTER_DIFF: &str =
    "13:30-14:20 14:30-15:20 15:30-16:20 16:30-17:20 18:30-19:20 19:30-20:20 20:30-21:20";
const TSU_SUMMER: &str = "08:00-08:45 08:55-09:40 10:00-10:45 10:55-11:40 14:30-15:15 15:25-16:10 16:30-17:15 17:25-18:10 19:00-19:45 19:55-20:40";
const TSU_WINTER_DIFF: &str = "14:00-14:45 14:55-15:40 16:00-16:45 16:55-17:40";
const UJS_SUMMER: &str = "08:00-08:45 08:55-09:40 10:10-10:55 11:05-11:50 14:00-14:45 14:55-15:40 16:00-16:45 16:55-17:40 19:00-19:45 19:55-20:40 20:50-21:35";
const UJS_WINTER: &str = "08:00-08:45 08:55-09:40 10:10-10:55 11:05-11:50 13:30-14:15 14:25-15:10 15:30-16:15 16:25-17:10 18:30-19:15 19:25-20:10 20:20-21:05";
const USC_WINTER: &str = "08:20-09:05 09:15-10:00 10:20-11:05 11:15-12:00 14:30-15:15 15:25-16:10 16:30-17:15 17:25-18:10 19:30-20:15 20:25-21:10";
const USC_SUMMER: &str = "08:00-08:45 08:55-09:40 10:00-10:45 10:55-11:40 15:00-15:45 15:55-16:40 17:00-17:45 17:55-18:40 20:00-20:45 20:55-21:40";
const ZWU_WINTER: &str = "08:00-08:45 08:50-09:35 09:50-10:35 10:40-11:25 11:30-12:15 13:30-14:15 14:20-15:05 15:20-16:05 16:10-16:55 18:00-18:45 18:50-19:35 19:40-20:25 20:30-21:15 21:20-22:05";
const ZWU_SUMMER: &str = "08:00-08:45 08:50-09:35 09:50-10:35 10:40-11:25 11:30-12:15 14:00-14:45 14:50-15:35 15:50-16:35 16:40-17:25 18:30-19:15 19:20-20:05 20:10-20:55 21:00-21:45 21:50-22:35";
const BASIC: &str = "08:00-08:45 09:00-09:45";

fn slots(spec: &str, first: i32) -> Value {
    Value::Array(
        spec.split(' ')
            .enumerate()
            .map(|(i, clock)| {
                let (s, e) = clock.split_once('-').unwrap();
                json!({"number": first + i as i32, "startTime": s, "endTime": e})
            })
            .collect(),
    )
}

fn basic() -> Value {
    slots(BASIC, 1)
}

fn select(arr: &Value, lo: i32, hi: i32) -> Value {
    Value::Array(
        arr.as_array()
            .unwrap()
            .iter()
            .filter(|slot| {
                let n = slot["number"].as_i64().unwrap() as i32;
                (lo..=hi).contains(&n)
            })
            .cloned()
            .collect(),
    )
}

fn rule(start: &str, end: &str, time_slots: Value) -> Value {
    json!({"name": "source rule", "startDate": start, "endDate": end, "timeSlots": time_slots})
}

fn combo(rules: Vec<Value>) -> String {
    json!({"publicSchedules": rules}).to_string()
}

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

fn rows(json: &str) -> Vec<TimeSlotRow> {
    parse_time_slot_rows(json)
}

fn invalid(base: &str, combo: &str) {
    let r = validate(base, combo);
    assert!(r.is_err(), "应拒绝: base={base} combo={combo} got={r:?}");
}

#[test]
fn hzu_partial_summer_has_closed_bounds_and_falls_back_to_winter_in_gaps() {
    let mut summer = rule(
        "2026-05-01",
        "2026-10-04",
        select(&slots(HZU_SUMMER, 1), 5, 8),
    );
    summer["defaultClassDuration"] = json!(50);
    summer["defaultBreakDuration"] = json!(10);
    let plan = validate(&slots(HZU_WINTER, 1).to_string(), &combo(vec![summer])).unwrap();
    assert_eq!(50, plan.public_schedules[0].default_class_duration);
    for date in [d(2026, 5, 1), d(2026, 10, 4)] {
        let r = rows(&plan.resolve(date));
        assert_eq!(10, r.len());
        assert_eq!("14:30", r[4].start);
        assert_eq!("19:30", r[8].start);
    }
    for date in [d(2026, 4, 30), d(2026, 10, 5), d(2027, 5, 1)] {
        assert_eq!("14:00", rows(&plan.resolve(date))[4].start);
    }
}

#[test]
fn nwafu_full_season_rules_use_their_concrete_years() {
    let plan = validate(
        &slots(NWAFU_WINTER, 1).to_string(),
        &combo(vec![
            rule("2026-10-01", "2027-04-30", slots(NWAFU_WINTER, 1)),
            rule("2027-05-01", "2027-09-30", slots(NWAFU_SUMMER, 1)),
        ]),
    )
    .unwrap();
    assert_eq!("20:40", rows(&plan.resolve(d(2027, 4, 30)))[10].start);
    assert_eq!("21:10", rows(&plan.resolve(d(2027, 5, 1)))[10].start);
    assert_eq!("20:40", rows(&plan.resolve(d(2028, 5, 1)))[10].start);
}

#[test]
fn qdu_eleven_periods_switch_afternoon_by_date_and_keep_morning_stable() {
    let plan = validate(
        &slots(QDU_SUMMER, 1).to_string(),
        &combo(vec![
            rule(
                "2026-05-01",
                "2026-09-30",
                select(&slots(QDU_SUMMER, 1), 5, 9),
            ),
            rule("2026-10-01", "2027-04-30", slots(QDU_WINTER_DIFF, 5)),
        ]),
    )
    .unwrap();
    let summer = rows(&plan.resolve(d(2026, 5, 1)));
    assert_eq!(11, summer.len());
    assert_eq!("08:00", summer[0].start);
    assert_eq!("14:00", summer[4].start);
    assert_eq!("19:00", summer[8].start);
    assert_eq!("19:50", summer[8].end);
    assert_eq!("21:50", summer[10].end);
    let winter = rows(&plan.resolve(d(2026, 10, 1)));
    assert_eq!(11, winter.len());
    assert_eq!("08:00", winter[0].start);
    assert_eq!("13:30", winter[4].start);
    assert_eq!("14:20", winter[4].end);
    assert_eq!("18:30", winter[8].start);
    assert_eq!("19:20", winter[8].end);
    assert_eq!("21:20", winter[10].end);
    assert_eq!("14:00", rows(&plan.resolve(d(2026, 9, 30)))[4].start);
    assert_eq!("13:30", rows(&plan.resolve(d(2027, 4, 30)))[4].start);
    assert_eq!("14:00", rows(&plan.resolve(d(2027, 5, 1)))[4].start);
    assert_eq!("10:10", rows(&plan.resolve(d(2027, 5, 1)))[2].start);
}

#[test]
fn tsu_empty_summer_differences_and_october_eighth_switch_are_preserved() {
    let plan = validate(
        &slots(TSU_SUMMER, 1).to_string(),
        &combo(vec![
            rule("2026-05-01", "2026-10-07", json!([])),
            rule("2026-10-08", "2027-04-30", slots(TSU_WINTER_DIFF, 5)),
        ]),
    )
    .unwrap();
    assert!(plan.public_schedules[0].time_slots.is_empty());
    assert_eq!("14:30", rows(&plan.resolve(d(2026, 10, 7)))[4].start);
    assert_eq!("14:00", rows(&plan.resolve(d(2026, 10, 8)))[4].start);
    assert_eq!("19:00", rows(&plan.resolve(d(2027, 4, 30)))[8].start);
    assert_eq!("14:30", rows(&plan.resolve(d(2027, 5, 1)))[4].start);
}

#[test]
fn qdu_combination_can_store_only_season_differences() {
    let plan = validate(
        &slots(QDU_SUMMER, 1).to_string(),
        &combo(vec![
            rule("2026-05-01", "2026-09-30", json!([])),
            rule("2026-10-01", "2027-04-30", slots(QDU_WINTER_DIFF, 5)),
        ]),
    )
    .unwrap();
    assert!(plan.public_schedules[0].time_slots.is_empty());
    assert_eq!("14:00", rows(&plan.resolve(d(2026, 9, 30)))[4].start);
    assert_eq!("13:30", rows(&plan.resolve(d(2026, 10, 1)))[4].start);
    assert_eq!("08:00", rows(&plan.resolve(d(2026, 10, 1)))[0].start);
}

#[test]
fn ujs_semester_intersections_are_not_expanded_to_the_whole_season() {
    let mut r1 = rule("2026-09-07", "2026-10-06", slots(UJS_SUMMER, 1));
    r1["defaultClassDuration"] = json!(45);
    r1["defaultBreakDuration"] = json!(10);
    let mut r2 = rule("2026-10-07", "2027-02-07", slots(UJS_WINTER, 1));
    r2["defaultClassDuration"] = json!(45);
    r2["defaultBreakDuration"] = json!(10);
    let plan = validate(&slots(UJS_SUMMER, 1).to_string(), &combo(vec![r1, r2])).unwrap();
    assert_eq!("14:00", rows(&plan.resolve(d(2026, 10, 6)))[4].start);
    assert_eq!("13:30", rows(&plan.resolve(d(2026, 10, 7)))[4].start);
    assert_eq!("20:20", rows(&plan.resolve(d(2027, 2, 7)))[10].start);
    assert_eq!("14:00", rows(&plan.resolve(d(2027, 2, 8)))[4].start);
}

#[test]
fn usc_empty_winter_rule_keeps_the_distinct_morning_base() {
    let plan = validate(
        &slots(USC_WINTER, 1).to_string(),
        &combo(vec![
            rule("2026-05-01", "2026-09-30", slots(USC_SUMMER, 1)),
            rule("2026-10-01", "2027-04-30", json!([])),
        ]),
    )
    .unwrap();
    assert_eq!("08:00", rows(&plan.resolve(d(2026, 9, 30)))[0].start);
    assert_eq!("08:20", rows(&plan.resolve(d(2026, 10, 1)))[0].start);
    assert_eq!("21:10", rows(&plan.resolve(d(2027, 4, 30)))[9].end);
}

#[test]
fn zwu_fourteen_periods_keep_unsorted_source_order_and_dates_independent_of_name() {
    let mut c: Value = serde_json::from_str(&combo(vec![
        rule("2027-05-01", "2027-09-30", slots(ZWU_SUMMER, 1)),
        rule("2026-10-01", "2027-04-30", slots(ZWU_WINTER, 1)),
    ]))
    .unwrap();
    c["name"] = json!("2020-2021 学年作息方案");
    let plan = validate(&slots(ZWU_WINTER, 1).to_string(), &c.to_string()).unwrap();
    assert_eq!(d(2027, 5, 1), plan.public_schedules[0].start_date);
    assert_eq!(d(2026, 10, 1), plan.public_schedules[1].start_date);
    assert_eq!(14, rows(&plan.resolve(d(2027, 5, 1))).len());
    assert_eq!("22:35", rows(&plan.resolve(d(2027, 5, 1)))[13].end);
    assert_eq!("22:05", rows(&plan.resolve(d(2020, 5, 1)))[13].end);
}

#[test]
fn overlapping_rules_use_original_first_match_even_when_first_difference_is_empty() {
    let changed = slots("10:00-10:45 11:00-11:45", 1);
    let mut first = rule("2026-05-20", "2026-06-05", changed);
    first["name"] = json!("first");
    let mut second = rule("2026-05-01", "2026-06-30", json!([]));
    second["name"] = json!("second");
    assert_eq!(
        "10:00",
        rows(
            &validate(
                &basic().to_string(),
                &combo(vec![first.clone(), second.clone()])
            )
            .unwrap()
            .resolve(d(2026, 5, 20))
        )[0]
        .start
    );
    assert_eq!(
        "08:00",
        rows(
            &validate(&basic().to_string(), &combo(vec![second, first]))
                .unwrap()
                .resolve(d(2026, 5, 20))
        )[0]
        .start
    );
}

#[test]
fn leap_day_and_single_day_rule_do_not_move_to_monday() {
    let plan = validate(
        &basic().to_string(),
        &combo(vec![rule(
            "2028-02-29",
            "2028-02-29",
            slots("10:00-10:45", 2),
        )]),
    )
    .unwrap();
    assert_eq!("09:00", rows(&plan.resolve(d(2028, 2, 28)))[1].start);
    assert_eq!("10:00", rows(&plan.resolve(d(2028, 2, 29)))[1].start);
    assert_eq!("09:00", rows(&plan.resolve(d(2028, 3, 1)))[1].start);
}

#[test]
fn native_base_and_source_base_produce_complete_native_json_using_real_time_helpers() {
    let native =
        r#"[{"node":1,"start":"08:00","end":"08:45"},{"node":2,"start":"09:00","end":"09:45"}]"#;
    let json = combo(vec![rule(
        "2026-01-01",
        "2026-12-31",
        slots("10:00-10:45", 2),
    )]);
    let expected = vec![
        TimeSlotRow {
            node: 1,
            start: "08:00".into(),
            end: "08:45".into(),
            edge_class: None,
        },
        TimeSlotRow {
            node: 2,
            start: "10:00".into(),
            end: "10:45".into(),
            edge_class: None,
        },
    ];
    let output = resolve(native, &json, d(2026, 6, 1)).unwrap();
    assert_eq!(expected, rows(&output));
    assert_eq!(build_time_json_from_rows(&expected), output);
    assert_eq!(
        output,
        resolve_date_str(&basic().to_string(), &json, "2026-06-01").unwrap()
    );
    let first: Value = serde_json::from_str::<Vec<Value>>(&output).unwrap()[0].clone();
    let mut keys: Vec<&str> = first
        .as_object()
        .unwrap()
        .keys()
        .map(|s| s.as_str())
        .collect();
    keys.sort_unstable();
    assert_eq!(vec!["end", "node", "start"], keys);
}

#[test]
fn difference_array_order_does_not_renumber_or_reorder_the_base() {
    let diff = json!([slots("10:00-10:45", 2)[0], slots("08:15-09:00", 1)[0],]);
    let result = rows(
        &validate(
            &basic().to_string(),
            &combo(vec![rule("2026-01-01", "2026-12-31", diff)]),
        )
        .unwrap()
        .resolve(d(2026, 1, 1)),
    );
    assert_eq!(
        vec![1, 2],
        result.iter().map(|r| r.node).collect::<Vec<_>>()
    );
    assert_eq!(
        vec!["08:15", "10:00"],
        result.iter().map(|r| r.start.as_str()).collect::<Vec<_>>()
    );
}

#[test]
fn missing_durations_are_metadata_defaults_and_explicit_durations_never_rebuild_clocks() {
    let mut r = rule("2026-01-01", "2026-12-31", json!([]));
    r["defaultClassDuration"] = json!(9_007_199_254_740_991_i64);
    r["defaultBreakDuration"] = json!(0);
    let plan = validate(&basic().to_string(), &combo(vec![r])).unwrap();
    assert_eq!(
        9_007_199_254_740_991,
        plan.public_schedules[0].default_class_duration
    );
    assert_eq!(0, plan.public_schedules[0].default_break_duration);
    assert_eq!("08:45", rows(&plan.resolve(d(2026, 1, 1)))[0].end);
    let defaults = validate(
        &basic().to_string(),
        &combo(vec![rule("2026-01-01", "2026-12-31", json!([]))]),
    )
    .unwrap();
    assert_eq!(45, defaults.public_schedules[0].default_class_duration);
    assert_eq!(10, defaults.public_schedules[0].default_break_duration);
}

#[test]
fn no_rules_and_optional_empty_name_return_the_validated_base() {
    let mut c: Value = serde_json::from_str(&combo(vec![])).unwrap();
    c["name"] = json!("");
    let plan = validate(&basic().to_string(), &c.to_string()).unwrap();
    assert_eq!(Some("".to_string()), plan.name);
    assert!(plan.public_schedules.is_empty());
    assert_eq!(plan.base_time_json, plan.resolve(d(2026, 1, 1)));
    assert_eq!(
        None,
        validate(&basic().to_string(), &combo(vec![])).unwrap().name
    );
}

#[test]
fn accepts_366_base_periods_without_an_arbitrary_thirty_period_limit() {
    let mut periods: Vec<Value> = Vec::new();
    for index in 0..366i32 {
        let sh = index / 60;
        let sm = index % 60;
        let eh = (index + 1) / 60;
        let em = (index + 1) % 60;
        periods.push(json!({
            "number": index + 1,
            "startTime": format!("{sh:02}:{sm:02}"),
            "endTime": format!("{eh:02}:{em:02}"),
        }));
    }
    let base = Value::Array(periods.clone());
    assert_eq!(
        366,
        rows(
            &validate(&base.to_string(), &combo(vec![]))
                .unwrap()
                .base_time_json
        )
        .len()
    );
    periods.push(json!({"number": 367, "startTime": "06:06", "endTime": "06:07"}));
    invalid(&Value::Array(periods).to_string(), &combo(vec![]));
    invalid("[]", &combo(vec![]));
}

#[test]
fn rejects_missing_duplicate_gapped_unordered_and_out_of_range_base_identities() {
    for numbers in [vec![0, 1], vec![1, 1], vec![1, 3], vec![2, 1], vec![1, 367]] {
        let mut base = basic();
        for (index, number) in numbers.iter().enumerate() {
            base[index]["number"] = json!(number);
        }
        invalid(&base.to_string(), &combo(vec![]));
    }
    let mut base = basic();
    base[0].as_object_mut().unwrap().remove("number");
    invalid(&base.to_string(), &combo(vec![]));
}

#[test]
fn rejects_duplicate_and_unknown_difference_identities() {
    let dup = json!([slots("10:00-10:45", 2)[0], slots("11:00-11:45", 2)[0]]);
    for diff in [dup, slots("10:00-10:45", 0), slots("10:00-10:45", 3)] {
        invalid(
            &basic().to_string(),
            &combo(vec![rule("2026-01-01", "2026-12-31", diff)]),
        );
    }
}

#[test]
fn rejects_wrong_numeric_types_without_coercion() {
    for value in [json!("1"), json!(true), json!(null), json!(1.5)] {
        let mut base = basic();
        base[0]["number"] = value.clone();
        invalid(&base.to_string(), &combo(vec![]));
        let mut diff = slots("10:00-10:45", 2);
        diff[0]["number"] = value.clone();
        invalid(
            &basic().to_string(),
            &combo(vec![rule("2026-01-01", "2026-12-31", diff)]),
        );
    }
    invalid(
        r#"[{"node":"1","start":"08:00","end":"08:45"}]"#,
        &combo(vec![]),
    );
    invalid(
        &basic()
            .to_string()
            .replace("\"number\":1", "\"number\":1e0"),
        &combo(vec![]),
    );
    invalid(
        &basic()
            .to_string()
            .replace("\"number\":1", "\"number\":1.0"),
        &combo(vec![]),
    );
}

#[test]
fn rejects_missing_empty_wrong_type_and_non_minute_clocks() {
    for value in [
        json!(""),
        json!("8:00"),
        json!("08:0"),
        json!(" 08:00"),
        json!("08:00 "),
        json!("24:00"),
        json!("08:60"),
        json!("08:00:00"),
        json!(800),
        json!(true),
        json!(null),
    ] {
        for key in ["startTime", "endTime"] {
            let mut base = basic();
            base[0][key] = value.clone();
            invalid(&base.to_string(), &combo(vec![]));
            let mut diff = slots("10:00-10:45", 2);
            diff[0][key] = value.clone();
            invalid(
                &basic().to_string(),
                &combo(vec![rule("2026-01-01", "2026-12-31", diff)]),
            );
        }
    }
    for key in ["startTime", "endTime"] {
        let mut base = basic();
        base[0].as_object_mut().unwrap().remove(key);
        invalid(&base.to_string(), &combo(vec![]));
    }
}

#[test]
fn rejects_non_positive_durations_and_complete_table_overlaps_including_unchanged_neighbors() {
    for bad in ["08:00-08:00", "08:45-08:00", "23:30-00:15"] {
        invalid(&slots(bad, 1).to_string(), &combo(vec![]));
    }
    invalid(
        &slots("08:00-09:01 09:00-09:45", 1).to_string(),
        &combo(vec![]),
    );
    for bad in ["08:30-09:15", "07:00-07:45"] {
        invalid(
            &basic().to_string(),
            &combo(vec![rule("2026-01-01", "2026-12-31", slots(bad, 2))]),
        );
    }
    invalid(
        &basic().to_string(),
        &combo(vec![rule(
            "2026-01-01",
            "2026-12-31",
            slots("08:00-09:01", 1),
        )]),
    );
}

#[test]
fn rejects_invalid_rules_even_when_they_never_match_the_query_date() {
    let json = combo(vec![
        rule("2026-01-01", "2026-12-31", json!([])),
        rule("2030-01-01", "2030-12-31", slots("08:30-09:15", 2)),
    ]);
    assert!(resolve(&basic().to_string(), &json, d(2026, 1, 1)).is_err());
}

#[test]
fn rejects_malformed_dates_and_inverted_ranges_without_normalizing_them() {
    for date in [
        "2026-02-29",
        "2028-02-30",
        "2026-04-31",
        "2026-13-01",
        "2026-00-01",
        "2026-1-01",
        "2026-01-1",
        " 2026-01-01",
        "2026-01-01 ",
        "2026-01-01T00:00:00",
        "0000-01-01",
    ] {
        invalid(
            &basic().to_string(),
            &combo(vec![rule(date, "2028-12-31", json!([]))]),
        );
        invalid(
            &basic().to_string(),
            &combo(vec![rule("2026-01-01", date, json!([]))]),
        );
        assert!(resolve_date_str(&basic().to_string(), &combo(vec![]), date).is_err());
    }
    invalid(
        &basic().to_string(),
        &combo(vec![rule("2026-10-08", "2026-10-07", json!([]))]),
    );
}

#[test]
fn rejects_missing_null_or_wrong_type_rule_fields_and_metadata() {
    for key in ["name", "startDate", "endDate", "timeSlots"] {
        let mut missing = rule("2026-01-01", "2026-12-31", json!([]));
        missing.as_object_mut().unwrap().remove(key);
        invalid(&basic().to_string(), &combo(vec![missing]));
        let mut null_rule = rule("2026-01-01", "2026-12-31", json!([]));
        null_rule[key] = json!(null);
        invalid(&basic().to_string(), &combo(vec![null_rule]));
    }
    for key in ["defaultClassDuration", "defaultBreakDuration"] {
        for value in [
            json!("45"),
            json!(1.5),
            json!(true),
            json!(null),
            json!(-1),
            json!(9_007_199_254_740_992_i64),
        ] {
            let mut r = rule("2026-01-01", "2026-12-31", json!([]));
            r[key] = value.clone();
            invalid(&basic().to_string(), &combo(vec![r]));
        }
    }
    let mut zero = rule("2026-01-01", "2026-12-31", json!([]));
    zero["defaultClassDuration"] = json!(0);
    invalid(&basic().to_string(), &combo(vec![zero]));
    for json in [
        "{}",
        "[]",
        "null",
        "{\"publicSchedules\":null}",
        "{\"publicSchedules\":{}}",
        "{\"publicSchedules\":[null]}",
        "{\"publicSchedules\":[],\"name\":null}",
    ] {
        invalid(&basic().to_string(), json);
    }
}

#[test]
fn rejects_malformed_and_lenient_json_instead_of_falling_back_to_default_periods() {
    let basic_str = basic().to_string();
    for json in [
        "",
        "[",
        "null",
        "{}",
        "[null]",
        "[1]",
        "[{}]",
        "[{'number':1,'startTime':'08:00','endTime':'08:45'}]",
        "[{number:1,startTime:\"08:00\",endTime:\"08:45\"}]",
    ] {
        invalid(json, &combo(vec![]));
    }
    invalid(&format!("{basic_str} trailing"), &combo(vec![]));
    invalid(&format!("[{basic_str},]"), &combo(vec![]));
    for json in [
        "",
        "{",
        "{'publicSchedules':[]}",
        "{publicSchedules:[]}",
        "{\"publicSchedules\":[],}",
        "{\"publicSchedules\":[]} trailing",
        "{\"publicSchedules\":[],\"publicSchedules\":[]}",
    ] {
        invalid(&basic_str, json);
    }
    invalid(
        r#"[{"number":1,"number":1,"startTime":"08:00","endTime":"08:45"}]"#,
        &combo(vec![]),
    );
    // number 解码后与 number 撞键(控制/转义字符必须 \u 转义进夹具)。
    invalid(
        "[{\"number\":1,\"num\\u0062er\":1,\"startTime\":\"08:00\",\"endTime\":\"08:45\"}]",
        &combo(vec![]),
    );
}

#[test]
fn rejects_mixed_base_dialects_and_incomplete_native_rows() {
    invalid(
        r#"[{"node":1,"number":1,"start":"08:00","end":"08:45"}]"#,
        &combo(vec![]),
    );
    invalid(
        r#"[{"node":1,"start":"08:00","end":"08:45"},{"number":2,"startTime":"09:00","endTime":"09:45"}]"#,
        &combo(vec![]),
    );
    invalid(r#"[{"node":1,"start":"08:00"}]"#, &combo(vec![]));
    invalid(
        r#"[{"node":1,"start":"08:00","end":"08:45","edge":"unknown"}]"#,
        &combo(vec![]),
    );
}

/// Kotlin 用例断言 unmodifiableList 抛 UnsupportedOperationException;
/// Rust 对位 = 所有权快照: clone 后清空副本不影响原 plan, resolve 仍可用。
#[test]
fn validated_rule_lists_are_owned_snapshots() {
    let plan = validate(
        &basic().to_string(),
        &combo(vec![rule(
            "2026-01-01",
            "2026-12-31",
            slots("10:00-10:45", 2),
        )]),
    )
    .unwrap();
    let mut rules_copy = plan.public_schedules.clone();
    rules_copy.clear();
    assert_eq!(1, plan.public_schedules.len());
    let mut slots_copy = plan.public_schedules[0].time_slots.clone();
    slots_copy.clear();
    assert_eq!(1, plan.public_schedules[0].time_slots.len());
    assert!(!sleepy_core::format::kotlin_is_blank(
        &plan.resolve(d(2026, 1, 1))
    ));
}

/// fail-closed 可诊断文案抽查(逐字对齐 IllegalArgumentException message)。
#[test]
fn fail_closed_error_messages_are_verbatim() {
    let b = basic().to_string();
    assert_eq!(
        Err("base must be an array".to_string()),
        validate("{}", &combo(vec![]))
    );
    assert_eq!(
        Err("base must contain 1..366 periods".to_string()),
        validate("[]", &combo(vec![]))
    );
    assert_eq!(
        Err("base[0] must be an object".to_string()),
        validate("[1]", &combo(vec![]))
    );
    assert_eq!(
        Err("base must be valid JSON".to_string()),
        validate("[", &combo(vec![]))
    );
    assert_eq!(
        Err("combination must be an object".to_string()),
        validate(&b, "[]")
    );
    assert_eq!(
        Err("combination.publicSchedules must be an array".to_string()),
        validate(&b, "{\"publicSchedules\":{}}")
    );
    assert_eq!(
        Err("combination must be valid JSON".to_string()),
        validate(&b, "{")
    );
    let bad_clock = slots("8:00-08:45", 1).to_string();
    assert_eq!(
        Err("base[0] clocks must be strict HH:mm".to_string()),
        validate(&bad_clock, &combo(vec![]))
    );
    let mut r = rule("2026-02-30", "2026-12-31", json!([]));
    r["name"] = json!("x");
    assert_eq!(
        Err("publicSchedules[0].startDate must be an existing calendar date".to_string()),
        validate(&b, &combo(vec![r]))
    );
    assert_eq!(
        Err("date must be strict YYYY-MM-DD".to_string()),
        resolve_date_str(&b, &combo(vec![]), "2026-1-01")
    );
    let mut inverted = rule("2026-10-08", "2026-10-07", json!([]));
    inverted["name"] = json!("x");
    assert_eq!(
        Err("publicSchedules[0].endDate must not precede startDate".to_string()),
        validate(&b, &combo(vec![inverted]))
    );
}
