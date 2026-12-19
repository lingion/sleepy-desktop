//! HolidayRangeTest.kt(11 用例) + HolidayTransferOpsTest.kt(14 用例) +
//! HolidayTransferDateSelectionTest.kt(4 用例) + HolidayTransferSourceDateTest.kt
//! (ops 部分 4 用例)逐条移植(b356e2349)。
//! 另锁 core-2 编解码三处口径偏差修复: org.json 宽容词法(非 serde 严格)、
//! Java ofPattern SMART 日期(单位月日拒/2月31钳)、Kotlin isBlank(JDK 空白集)。
//! 控制字符夹具一律 \u 转义。
//!
//! SourceDateTest 第 1 用例 currentMakeupAfterSemesterKeepsActualTargetWeek
//! 走 WeekDisplayResolver.resolve(app widgets 域), 归 widgets-1 契约, 见报告。

use std::collections::BTreeSet;

use chrono::NaiveDate;
use sleepy_core::model::Course;
use sleepy_core::prefs::holiday::{
    aggregate_segments, course_date_for_date, course_day_for_date, courses_for_date,
    decode_overrides, decode_transfers, effective_day_of_week, encode_overrides, encode_transfers,
    is_orphan_for, merge_segments, new_id, to_sets, transfer_for, with_target_exclusivity,
    HolidayEntry, HolidayRange, HolidayTransferEntry, REMOVED, TYPE_PUBLIC_HOLIDAY,
    TYPE_TRANSFER_WORKDAY,
};

fn d(m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2025, m, day).unwrap()
}

fn d26(m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, m, day).unwrap()
}

fn parse(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
}

fn entry(m: u32, day: u32, name: &str, kind: &str) -> HolidayEntry {
    HolidayEntry {
        date: d(m, day),
        name: name.into(),
        kind: kind.into(),
    }
}

fn range(
    id: &str,
    name: &str,
    start: NaiveDate,
    end: NaiveDate,
    kind: &str,
    sk: Option<&str>,
) -> HolidayRange {
    HolidayRange {
        id: id.into(),
        name: name.into(),
        start_date: start,
        end_date: end,
        kind: kind.into(),
        source_key: sk.map(str::to_string),
    }
}

fn transfer(a: NaiveDate, b: NaiveDate, seg: &str) -> HolidayTransferEntry {
    HolidayTransferEntry {
        source_date: a,
        target_date: b,
        segment_id: seg.into(),
    }
}

// ===== 网络段聚合 =====

#[test]
fn aggregate_merges_consecutive_same_name_same_type() {
    let segments = aggregate_segments(&[
        entry(2, 10, "春节", TYPE_PUBLIC_HOLIDAY),
        entry(2, 11, "春节", TYPE_PUBLIC_HOLIDAY),
        entry(2, 12, "春节", TYPE_PUBLIC_HOLIDAY),
    ]);
    assert_eq!(1, segments.len());
    assert_eq!(d(2, 10), segments[0].start_date);
    assert_eq!(d(2, 12), segments[0].end_date);
}

#[test]
fn aggregate_splits_on_gap_or_name_or_type_change() {
    let segments = aggregate_segments(&[
        entry(5, 1, "劳动节", TYPE_PUBLIC_HOLIDAY),
        entry(5, 2, "劳动节", TYPE_PUBLIC_HOLIDAY),
        entry(5, 4, "劳动节", TYPE_PUBLIC_HOLIDAY), // 5/3 断档
        entry(5, 5, "劳动节(青年节)", TYPE_PUBLIC_HOLIDAY), // 名称变
        entry(4, 27, "班", TYPE_TRANSFER_WORKDAY),  // 类型变+乱序
    ]);
    assert_eq!(4, segments.len());
}

#[test]
fn aggregate_empty_and_singleton() {
    assert!(aggregate_segments(&[]).is_empty());
    let one = aggregate_segments(&[entry(1, 1, "元旦", TYPE_PUBLIC_HOLIDAY)]);
    assert_eq!(1, one.len());
    assert_eq!(d(1, 1), one[0].start_date);
}

// ===== 合并 =====

#[test]
fn merge_adds_new_range() {
    let ov = range("id1", "校庆", d(3, 8), d(3, 9), TYPE_PUBLIC_HOLIDAY, None);
    let result = merge_segments(&[entry(1, 1, "元旦", TYPE_PUBLIC_HOLIDAY)], &[ov]);
    assert_eq!(2, result.active.len());
    assert!(result.removed.is_empty());
}

#[test]
fn merge_replaces_network_segment_via_source_key() {
    // 网络: 春节 2/10-2/14; 用户改成 2/10-2/12
    let ov = range(
        "id1",
        "春节",
        d(2, 10),
        d(2, 12),
        TYPE_PUBLIC_HOLIDAY,
        Some("holiday:2025-02-10"),
    );
    let network: Vec<HolidayEntry> = (10..=14)
        .map(|it| entry(2, it, "春节", TYPE_PUBLIC_HOLIDAY))
        .collect();
    let result = merge_segments(&network, &[ov]);
    assert_eq!(1, result.active.len());
    assert_eq!(d(2, 12), result.active[0].end_date);
}

#[test]
fn merge_removed_network_segment_goes_to_removed_list() {
    let ov = range(
        "id1",
        "元旦",
        d(1, 1),
        d(1, 1),
        REMOVED,
        Some("holiday:2025-01-01"),
    );
    let result = merge_segments(&[entry(1, 1, "元旦", TYPE_PUBLIC_HOLIDAY)], &[ov]);
    assert!(result.active.is_empty());
    assert_eq!(1, result.removed.len());
}

#[test]
fn merge_workday_source_key_only_kills_workday_segment() {
    let ov = range(
        "id1",
        "班",
        d(1, 26),
        d(1, 26),
        REMOVED,
        Some("workday:2025-01-26"),
    );
    let result = merge_segments(&[entry(1, 26, "班", TYPE_TRANSFER_WORKDAY)], &[ov]);
    assert!(result.active.is_empty());
}

#[test]
fn merge_same_source_key_twice_second_wins() {
    let a = range(
        "id1",
        "春节",
        d(2, 10),
        d(2, 12),
        TYPE_PUBLIC_HOLIDAY,
        Some("holiday:2025-02-10"),
    );
    let b = range(
        "id2",
        "寒假",
        d(2, 10),
        d(2, 14),
        TYPE_PUBLIC_HOLIDAY,
        Some("holiday:2025-02-10"),
    );
    let network: Vec<HolidayEntry> = (10..=14)
        .map(|it| entry(2, it, "春节", TYPE_PUBLIC_HOLIDAY))
        .collect();
    let result = merge_segments(&network, &[a, b]);
    // 后应用的覆盖前者: active 里只剩 id2
    assert_eq!(1, result.active.len());
    assert_eq!("id2", result.active[0].id);
}

// ===== 集合展开 =====

#[test]
fn to_sets_expands_ranges_and_splits_types() {
    let active = vec![
        range("id1", "春节", d(2, 10), d(2, 11), TYPE_PUBLIC_HOLIDAY, None),
        range("id2", "班", d(1, 26), d(1, 26), TYPE_TRANSFER_WORKDAY, None),
    ];
    let (holidays, workdays) = to_sets(&active);
    assert_eq!(BTreeSet::from([d(2, 10), d(2, 11)]), holidays);
    assert_eq!(BTreeSet::from([d(1, 26)]), workdays);
}

// ===== 序列化 =====

#[test]
fn overrides_roundtrip_through_json() {
    let overrides = vec![
        range("id1", "校庆", d(3, 8), d(3, 9), TYPE_PUBLIC_HOLIDAY, None),
        range(
            "id2",
            "调休",
            d(9, 28),
            d(9, 28),
            TYPE_TRANSFER_WORKDAY,
            Some("workday:2025-09-28"),
        ),
        range(
            "id3",
            "元旦",
            d(1, 1),
            d(1, 1),
            REMOVED,
            Some("holiday:2025-01-01"),
        ),
    ];
    let decoded = decode_overrides(&encode_overrides(&overrides));
    assert_eq!(overrides, decoded);
}

#[test]
fn decode_overrides_survives_garbage_and_bad_rows() {
    assert!(decode_overrides("{not json").is_empty());
    assert!(decode_overrides("[]").is_empty());
    // start > end 的段跳过
    assert!(decode_overrides(
        r#"[{"id":"x","name":"n","start":"2025-03-09","end":"2025-03-08","type":"public_holiday"}]"#
    )
    .is_empty());
    // 类型不认的跳过
    assert!(decode_overrides(
        r#"[{"id":"x","name":"n","start":"2025-03-08","end":"2025-03-08","type":"weird"}]"#
    )
    .is_empty());
}

#[test]
fn new_id_is_8_hex_chars_and_unique() {
    let ids: BTreeSet<String> = (0..100).map(|_| new_id()).collect();
    assert_eq!(100, ids.len());
    for id in &ids {
        assert_eq!(8, id.len());
        assert!(id
            .chars()
            .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c)));
    }
}

// ===== 编解码口径修复红证: org.json 宽容 / SMART 日期 / JDK isBlank =====

#[test]
fn decode_overrides_uses_orgjson_lenient_lexer_not_serde() {
    // org.json JSONArray 收单引号/尾逗号; serde 严格会整体拒。
    let text =
        "[{'id':'x','name':'n','start':'2025-03-08','end':'2025-03-08','type':'public_holiday'},]";
    let out = decode_overrides(text);
    assert_eq!(1, out.len());
    assert_eq!("x", out[0].id);
}

#[test]
fn decode_overrides_opt_string_coerces_non_strings() {
    // org.json optString: 数字 → "5"; serde as_str 只认字符串原语。
    let text = r#"[{"id":5,"name":7,"start":"2025-03-08","end":"2025-03-08","type":"public_holiday","sourceKey":9}]"#;
    let out = decode_overrides(text);
    assert_eq!(1, out.len());
    assert_eq!("5", out[0].id);
    assert_eq!("7", out[0].name);
    assert_eq!(Some("9".to_string()), out[0].source_key);
}

#[test]
fn decode_overrides_blank_checks_use_jdk_whitespace_set() {
    // U+001C: Kotlin isBlank=true(跳过), Rust trim 不剥(误保留)。
    let text = "[{\"id\":\"\\u001c\",\"name\":\"n\",\"start\":\"2025-03-08\",\"end\":\"2025-03-08\",\"type\":\"public_holiday\"}]";
    assert!(decode_overrides(text).is_empty());
    // U+0085 NEL: Kotlin isBlank=false(保留), Rust trim 剥(误跳过)。
    let text = "[{\"id\":\"\\u0085\",\"name\":\"n\",\"start\":\"2025-03-08\",\"end\":\"2025-03-08\",\"type\":\"public_holiday\"}]";
    assert_eq!(1, decode_overrides(text).len());
    // sourceKey ifBlank 同口径: U+001C → None。
    let text = "[{\"id\":\"x\",\"name\":\"n\",\"start\":\"2025-03-08\",\"end\":\"2025-03-08\",\"type\":\"public_holiday\",\"sourceKey\":\"\\u001c\"}]";
    assert_eq!(None, decode_overrides(text)[0].source_key);
}

#[test]
fn decode_overrides_dates_use_java_smart_pattern() {
    // 单位月日: Java MM/dd 定宽拒绝; chrono %m/%d 误收。
    let text =
        r#"[{"id":"x","name":"n","start":"2025-3-8","end":"2025-03-08","type":"public_holiday"}]"#;
    assert!(decode_overrides(text).is_empty());
    // 2025-02-31: SMART 钳到 02-28; chrono 拒绝导致误跳行。
    let text = r#"[{"id":"x","name":"n","start":"2025-02-31","end":"2025-03-01","type":"public_holiday"}]"#;
    let out = decode_overrides(text);
    assert_eq!(1, out.len());
    assert_eq!(parse("2025-02-28"), out[0].start_date);
}

#[test]
fn decode_transfers_lenient_and_coercion_and_smart_dates() {
    // 单引号 + 数字 segmentId + SMART 钳制日期。
    let text = "[{'sourceDate':'2026-02-31','targetDate':'2026-03-01','segmentId':5},]";
    let out = decode_transfers(text);
    assert_eq!(1, out.len());
    assert_eq!(parse("2026-02-28"), out[0].source_date);
    assert_eq!("5", out[0].segment_id);
    // 单位月日拒。
    let text = r#"[{"sourceDate":"2026-1-1","targetDate":"2026-01-04","segmentId":"a"}]"#;
    assert!(decode_transfers(text).is_empty());
}

// ===== issue#44 调休映射编解码/互斥 =====

#[test]
fn encode_decode_round_trips_list() {
    let input = vec![
        transfer(d26(1, 1), d26(1, 4), "seg-y"),
        transfer(d26(2, 15), d26(2, 14), "seg-c"),
    ];
    let out = decode_transfers(&encode_transfers(&input));
    assert_eq!(input, out);
}

#[test]
fn decode_skips_invalid_rows_and_dedupes_source_date() {
    let json = r#"[
      {"sourceDate":"2026-01-01","targetDate":"2026-01-04","segmentId":"a"},
      {"sourceDate":"bad","targetDate":"2026-01-04","segmentId":"skip"},
      {"sourceDate":"2026-01-02","targetDate":"not-a-date","segmentId":"skip"},
      {"sourceDate":"2026-01-03","targetDate":"2026-01-04","segmentId":"first"},
      {"sourceDate":"2026-01-03","targetDate":"2026-01-05","segmentId":"second"}
    ]"#;
    let out = decode_transfers(json);
    // 1/3 重复, 留 last "second" → 1/5
    assert_eq!(2, out.len());
    assert_eq!(transfer(d26(1, 1), d26(1, 4), "a"), out[0]);
    assert_eq!(transfer(d26(1, 3), d26(1, 5), "second"), out[1]);
}

#[test]
fn decode_empty_or_invalid_returns_empty_list() {
    assert!(decode_transfers("").is_empty());
    assert!(decode_transfers("not json").is_empty());
    assert!(decode_transfers("[]").is_empty());
}

#[test]
fn with_target_exclusivity_removes_prior_entry_with_same_target_date() {
    let prior = vec![
        transfer(d26(1, 1), d26(1, 4), "seg-y"),
        transfer(d26(1, 2), d26(1, 5), "seg-y"),
    ];
    let new = transfer(d26(1, 3), d26(1, 4), "seg-y");
    let out = with_target_exclusivity(&prior, new);
    assert_eq!(2, out.len());
    assert!(out
        .iter()
        .any(|t| t.source_date == d26(1, 3) && t.target_date == d26(1, 4)));
    assert!(out
        .iter()
        .any(|t| t.source_date == d26(1, 2) && t.target_date == d26(1, 5)));
    assert!(out.iter().all(|t| t.source_date != d26(1, 1)));
}

#[test]
fn with_target_exclusivity_appends_when_target_unused() {
    let prior = vec![transfer(d26(1, 1), d26(1, 4), "a")];
    let new = transfer(d26(1, 2), d26(1, 5), "a");
    let out = with_target_exclusivity(&prior, new.clone());
    assert_eq!(2, out.len());
    assert!(out.contains(&new));
    assert!(out.contains(&prior[0]));
}

#[test]
fn with_target_exclusivity_empty_prior_yields_singleton() {
    let new = transfer(d26(1, 1), d26(1, 4), "a");
    let out = with_target_exclusivity(&[], new.clone());
    assert_eq!(vec![new], out);
}

#[test]
fn transfer_for_returns_entry_for_source_date_or_none() {
    let t = vec![
        transfer(d26(1, 1), d26(1, 4), "a"),
        transfer(d26(1, 2), d26(1, 5), "a"),
    ];
    assert!(transfer_for(d26(1, 1), &t).is_some());
    assert!(transfer_for(d26(1, 3), &t).is_none());
}

#[test]
fn effective_day_of_week_uses_target_date_day_of_week() {
    // 1/1 是周四 → 映射到 1/4 周日 → 应取周日的星期 7
    let transfers = vec![transfer(d26(1, 1), d26(1, 4), "a")];
    assert_eq!(7, effective_day_of_week(d26(1, 1), &transfers));
}

#[test]
fn effective_day_of_week_falls_back_to_natural_when_unmapped() {
    let transfers = vec![transfer(d26(1, 1), d26(1, 4), "a")];
    // 1/2 是周五, 未映射 → 自然星期 5
    assert_eq!(5, effective_day_of_week(d26(1, 2), &transfers));
}

#[test]
fn is_orphan_for_returns_true_when_source_date_not_in_year_holidays() {
    let e = transfer(d26(1, 1), d26(1, 4), "a");
    let year_holidays = BTreeSet::from([d26(1, 2), d26(1, 3)]);
    assert!(is_orphan_for(&e, &year_holidays));
}

#[test]
fn is_orphan_for_returns_false_when_source_date_in_year_holidays() {
    let e = transfer(d26(1, 1), d26(1, 4), "a");
    let year_holidays = BTreeSet::from([d26(1, 1), d26(1, 2)]);
    assert!(!is_orphan_for(&e, &year_holidays));
}

// courseDayForDate 取课语义(反向查):
//   补班日(targetDate 命中) → 上 sourceDate 那天的课
//   放假日(sourceDate 命中, 课被调走) → None(当天无课)
//   未命中 → 自然星期

#[test]
fn course_day_for_date_makeup_day_takes_source_date_courses() {
    // 10-07(周三3) 调休到 10-11(周日7): 补班日 10-11 应取周三的课
    let transfers = vec![transfer(d26(10, 7), d26(10, 11), "seg-national")];
    assert_eq!(Some(3), course_day_for_date(d26(10, 11), &transfers));
}

#[test]
fn course_day_for_date_holiday_day_has_no_courses() {
    let transfers = vec![transfer(d26(10, 7), d26(10, 11), "seg-national")];
    assert_eq!(None, course_day_for_date(d26(10, 7), &transfers));
}

#[test]
fn course_day_for_date_unmapped_returns_natural() {
    let transfers = vec![transfer(d26(10, 7), d26(10, 11), "seg-national")];
    // 10-12 周一, 未映射 → 自然星期 1
    assert_eq!(Some(1), course_day_for_date(d26(10, 12), &transfers));
}

#[test]
fn course_day_for_date_empty_transfers_returns_natural() {
    assert_eq!(Some(7), course_day_for_date(d26(10, 11), &[]));
}

// ===== coursesForDate: 内容跟源日, 展示/闹钟时间保持目标日 =====

fn course(id: i64, week_type: i32, first: i32, last: i32) -> Course {
    Course {
        id,
        group_id: format!("g{id}"),
        table_id: 1,
        course_name: format!("c{id}"),
        day: 3,
        start_node: 1,
        step: 1,
        start_week: first,
        end_week: last,
        week_type,
        color: "#123456".into(),
        ..Default::default()
    }
}

fn selected(source: &str, target: &str, courses: &[Course], max: i32) -> Vec<Course> {
    courses_for_date(
        parse(target),
        "2026-09-07",
        max,
        courses,
        &[HolidayTransferEntry {
            source_date: parse(source),
            target_date: parse(target),
            segment_id: "test".into(),
        }],
    )
}

fn ids(courses: &[Course]) -> Vec<i64> {
    courses.iter().map(|c| c.id).collect()
}

#[test]
fn parity_is_filtered_independently_of_course_week_range() {
    // 两行区间相同: 单双周独立区分第 5 周与第 6 周。
    let odd = course(1, 1, 1, 20);
    let even = course(2, 2, 1, 20);
    let rows = vec![odd.clone(), even];
    let actual = selected("2026-10-07", "2026-10-14", &rows, 20);
    assert_eq!(vec![1], ids(&actual));
    assert_eq!(odd, actual[0]);
    assert_eq!(
        vec![2],
        ids(&courses_for_date(
            parse("2026-10-14"),
            "2026-09-07",
            20,
            &rows,
            &[]
        ))
    );
}

#[test]
fn source_before_semester_cannot_leak_clamped_week_one_course() {
    // 第一周的周三课: 若去掉学期检查会被 currentWeek 钳 1 误放行。
    let first_week = course(3, 0, 1, 1);
    assert!(selected(
        "2026-09-02",
        "2026-09-13",
        std::slice::from_ref(&first_week),
        20
    )
    .is_empty());
    assert_eq!(
        vec![3],
        ids(&selected("2026-09-09", "2026-09-13", &[first_week], 20))
    );
}

#[test]
fn source_after_semester_rejected_even_when_course_week_range_would_match() {
    // 课允许第 6 周, 但课表只到第 5 周。
    let sixth_week = course(4, 0, 6, 6);
    assert!(selected(
        "2026-10-14",
        "2026-10-11",
        std::slice::from_ref(&sixth_week),
        5
    )
    .is_empty());
    assert_eq!(
        vec![4],
        ids(&selected("2026-10-14", "2026-10-11", &[sixth_week], 6))
    );
}

#[test]
fn course_range_is_filtered_on_source_week_without_depending_on_parity() {
    let fifth_week = course(5, 0, 5, 5);
    let sixth_week = course(6, 0, 6, 6);
    assert_eq!(
        vec![5],
        ids(&selected(
            "2026-10-07",
            "2026-10-14",
            &[fifth_week, sixth_week],
            20
        ))
    );
}

// ===== HolidayTransferSourceDateTest(ops 部分) =====

fn source_fixture() -> Vec<Course> {
    let odd = Course {
        id: 1,
        group_id: "odd".into(),
        table_id: 1,
        course_name: "Source odd".into(),
        day: 3,
        start_node: 1,
        step: 1,
        start_week: 5,
        end_week: 5,
        week_type: 1,
        color: "#123456".into(),
        ..Default::default()
    };
    let even = Course {
        id: 2,
        group_id: "even".into(),
        course_name: "Target even".into(),
        start_week: 6,
        end_week: 6,
        week_type: 2,
        ..odd.clone()
    };
    let sunday = Course {
        id: 3,
        day: 7,
        start_week: 1,
        end_week: 20,
        week_type: 0,
        ..odd.clone()
    };
    vec![odd, even, sunday]
}

fn select(date: &str, rules: &[HolidayTransferEntry], max: i32) -> Vec<i64> {
    ids(&courses_for_date(
        parse(date),
        "2026-09-07",
        max,
        &source_fixture(),
        rules,
    ))
}

#[test]
fn cross_week_uses_source_parity_and_replaces_destination() {
    let rules = vec![transfer(d26(10, 7), d26(10, 18), "test")];
    assert!(select("2026-10-07", &rules, 20).is_empty());
    assert_eq!(vec![3], select("2026-10-11", &rules, 20));
    assert_eq!(vec![1], select("2026-10-18", &rules, 20));
}

#[test]
fn same_weekday_across_weeks_does_not_lose_source_date() {
    assert_eq!(
        vec![1],
        select(
            "2026-10-14",
            &[transfer(d26(10, 7), d26(10, 14), "test")],
            20
        )
    );
    assert_eq!(vec![2], select("2026-10-14", &[], 20));
}

#[test]
fn source_semester_bounds_apply_instead_of_target_bounds() {
    assert_eq!(
        vec![1],
        select(
            "2026-10-18",
            &[transfer(d26(10, 7), d26(10, 18), "test")],
            5
        )
    );
    assert!(select(
        "2026-10-18",
        &[transfer(d26(9, 2), d26(10, 18), "test")],
        20
    )
    .is_empty());
}

#[test]
fn mappings_are_simultaneous_not_recursive_and_last_target_wins() {
    let a = d26(10, 7);
    let b = d26(10, 14);
    let c = d26(10, 18);
    let chain = vec![transfer(a, b, "a"), transfer(b, c, "b")];
    assert_eq!(Some(a), course_date_for_date(b, &chain));
    assert_eq!(Some(b), course_date_for_date(c, &chain));
    let swap = vec![transfer(a, b, "a"), transfer(b, a, "b")];
    assert_eq!(Some(b), course_date_for_date(a, &swap));
    assert_eq!(Some(a), course_date_for_date(b, &swap));
    assert_eq!(Some(a), course_date_for_date(a, &[transfer(a, a, "self")]));
    assert_eq!(
        Some(b),
        course_date_for_date(c, &[transfer(a, c, "first"), transfer(b, c, "last")])
    );
}
