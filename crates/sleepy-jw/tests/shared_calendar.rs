//! Contract tests for declared source calendar fields.
//! Kotlin parity: JwSourceCalendar.kt + JwThuCapturePayload.kt +
//! JwThuScriptParser.validSemesterData + JwShsmuCaptureCalendar.resolve +
//! DateUtils.mondayOf/dateOfWeek (b356e2349).
//! Cases ported from JwCfSourceCalendarTest /
//! JwCcibeCppuShccOccurrenceTest(calendar assertions) /
//! JwThuCalendarCaptureTest(calendar assertions). Draft-codec and parser-route
//! assertions belong to later batches and are intentionally outside this file.

use sleepy_jw::calendar::{
    date_of_week, parse_date, resolve_start_date, resolve_week_count, shsmu, thu,
};
use sleepy_jw::clock::monday_of;

fn object(entries: Vec<(&str, serde_json::Value)>) -> serde_json::Value {
    serde_json::Value::Object(
        entries
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect(),
    )
}

// ---- JwCfSourceCalendarTest: week-count assertions ----

fn cf_source(weeks: &str) -> String {
    format!(r#"{{"sleepyCfNtss":true,"requestedWeeks":{weeks},"weeks":[{{"week":1,"rows":[]}}]}}"#)
}

#[test]
fn cf_explicit_requested_weeks_preserve_empty_late_semester_weeks() {
    assert_eq!(
        resolve_week_count(&cf_source("[1,3,25,30]"), Some("cf_new"), ""),
        30
    );
}

#[test]
fn cf_invalid_week_list_never_truncates_or_defaults_semester_length() {
    for weeks in [
        "[]",
        "[0]",
        "[-1]",
        "[1.5]",
        "[1,367]",
        "[1,null]",
        "[1,\"bad\"]",
    ] {
        assert_eq!(
            resolve_week_count(&cf_source(weeks), Some("cf_new"), ""),
            0,
            "{weeks}"
        );
    }
    assert_eq!(resolve_week_count("{}", Some("cf_new"), ""), 0);
    assert_eq!(
        resolve_week_count(&cf_source("[30]"), Some("unknown"), ""),
        0
    );
}

// ---- JwCcibeCppuShccOccurrenceTest: source-calendar assertions ----

fn ccibe() -> String {
    object(vec![
        (
            "calendar",
            object(vec![
                ("startTime", serde_json::Value::from("2026-9-2")),
                ("allWeek", serde_json::Value::from(20)),
            ]),
        ),
        ("wdkb", serde_json::Value::Array(vec![])),
    ])
    .to_string()
}

#[test]
fn source_calendar_is_normalized_without_historical_hardcoded_defaults() {
    assert_eq!(
        resolve_start_date(&ccibe(), Some("ccibe"), ""),
        "2026-08-31"
    );
    let cppu = object(vec![("startDate", serde_json::Value::from("2026-09-02"))]).to_string();
    assert_eq!(
        resolve_start_date(&cppu, Some("cppu"), "2026-09-07"),
        "2026-08-31"
    );
    assert_eq!(resolve_start_date("{}", Some("ccibe"), ""), "");
    assert_eq!(
        resolve_start_date(
            r#"{"calendar":{"startTime":"2026-02-30"}}"#,
            Some("ccibe"),
            ""
        ),
        ""
    );
    assert_eq!(
        resolve_start_date("{}", Some("unknown"), "2026-09-07"),
        "2026-09-07"
    );
}

#[test]
fn ccibe_explicit_semester_length_and_invalid_values_follow_declared_bounds() {
    assert_eq!(resolve_week_count(&ccibe(), Some("ccibe"), ""), 20);
    for invalid in ["0", "-1", "2.5", "999999999999", "null"] {
        let source = format!(r#"{{"calendar":{{"allWeek":{invalid}}}}}"#);
        assert_eq!(
            resolve_week_count(&source, Some("ccibe"), ""),
            0,
            "{invalid}"
        );
    }
    assert_eq!(resolve_week_count(&ccibe(), Some("unknown"), ""), 0);
}

#[test]
fn cppu_absolute_dates_round_trip_across_monday_after_wednesday_term_start() {
    let cppu = object(vec![("startDate", serde_json::Value::from("2026-09-02"))]).to_string();
    let start = resolve_start_date(&cppu, Some("cppu"), "");
    assert_eq!(start, "2026-08-31");
    assert_eq!(
        date_of_week(&start, 1, 3).unwrap().to_string(),
        "2026-09-02"
    );
    assert_eq!(
        date_of_week(&start, 1, 7).unwrap().to_string(),
        "2026-09-06"
    );
    assert_eq!(
        date_of_week(&start, 2, 1).unwrap().to_string(),
        "2026-09-07"
    );
}

// ---- JwThuCalendarCaptureTest: capture-envelope and calendar assertions ----

fn thu_html(semester: &str) -> String {
    format!(
        "<input name='p_xnxq' value='{semester}'><script>function setInitValue() {{\n\
         strHTML += \"<a class='mainHref' href='/x;ABCDEFG1'>\";\n\
         strHTML += \"<b>清华课程</b>\";\n\
         strHTML1 += \"；王老师\";\n\
         strHTML1 += \"；全周\";\n\
         strHTML1 += \"；主楼\";\n\
         getElementById('a1_1').innerHTML += strHTML;\n\
         }} Event.observe(window,'load',setInitValue);</script>"
    )
}

const THU_CALENDAR: &str = r#"{"weekCount":18,"reschedule":[[1,1,2,7],[3,1]]}"#;

#[test]
fn thu_explicit_semester_selects_the_only_source_calendar_url() {
    let html = thu_html("2026-2027-1");
    assert_eq!(
        thu::calendar_url(&html).as_deref(),
        Some("https://schedule-data.netlify.app/2026-2027-1.json")
    );
    let envelope = thu::wrap(&html, THU_CALENDAR).unwrap();
    // org.json JSONObject key order is unspecified (HashMap-backed), so the
    // reserialized calendar must be compared as a parsed object, which is also
    // how every downstream consumer reads it.
    let round_trip = thu::semester_json(&envelope).expect("semesterData round trip");
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&round_trip).unwrap(),
        serde_json::from_str::<serde_json::Value>(THU_CALENDAR).unwrap()
    );
    assert_eq!(resolve_week_count(&envelope, Some("thu"), ""), 18);
}

#[test]
fn thu_wrong_semester_does_not_silently_fall_back_to_sixteen_weeks() {
    let envelope = thu::wrap(&thu_html("2026-2027-1"), THU_CALENDAR).unwrap();
    let mut wrong: serde_json::Value = serde_json::from_str(&envelope).unwrap();
    wrong["semester"] = serde_json::Value::from("2026-2027-2");
    let wrong = wrong.to_string();
    assert!(thu::semester_json(&wrong).is_none());
    assert_eq!(resolve_week_count(&wrong, Some("thu"), ""), 0);
}

#[test]
fn thu_selection_check_requires_one_unchanged_explicit_semester() {
    let original = thu_html("2026-2027-1");
    assert!(thu::same_semester(&original, &original));
    for changed in [
        thu_html("2026-2027-2"),
        "<html>login</html>".to_string(),
        format!("{}{}", original, thu_html("2026-2027-2")),
    ] {
        assert!(!thu::same_semester(&original, &changed));
    }
    assert!(!thu::same_semester("", ""));
}

#[test]
fn thu_unsafe_missing_and_ambiguous_semester_never_builds_a_calendar_url() {
    for raw in [
        thu_html("../../x"),
        thu_html(""),
        format!(
            "{}<input name='p_xnxq' value='2026-2027-2'>",
            thu_html("2026-2027-1")
        ),
    ] {
        assert!(thu::semester(&raw).is_none(), "{raw}");
        assert!(thu::calendar_url(&raw).is_none());
        assert!(thu::wrap(&raw, THU_CALENDAR).is_err());
    }
}

#[test]
fn thu_invalid_calendar_data_is_rejected_instead_of_defaulting_to_sixteen_weeks() {
    for raw in [
        "<html>error</html>",
        "{}",
        r#"{"ok":false}"#,
        r#"{"weekCount":2.5}"#,
        r#"{"reschedule":[[1,1,2]]}"#,
    ] {
        assert!(!thu::valid_calendar(raw), "{raw}");
        assert!(thu::wrap(&thu_html("2026-2027-1"), raw).is_err());
    }
    assert!(thu::valid_calendar(r#"{"weekCount":18}"#));
    assert!(thu::valid_calendar(r#"{"reschedule":[]}"#));
}

#[test]
fn thu_changed_semester_and_malformed_envelopes_are_rejected() {
    let valid = thu::wrap(&thu_html("2026-2027-1"), r#"{"weekCount":18}"#).unwrap();
    let root: serde_json::Value = serde_json::from_str(&valid).unwrap();
    let mut changed = root.clone();
    changed["semester"] = serde_json::Value::from("2026-2027-2");
    let mut bad_weeks = root.clone();
    bad_weeks["semesterData"] = object(vec![("weekCount", serde_json::Value::from(0))]);
    let mut string_flag = root.clone();
    string_flag["sleepyThuCapture"] = serde_json::Value::from("true");
    for raw in [
        changed.to_string(),
        bad_weeks.to_string(),
        string_flag.to_string(),
    ] {
        assert!(thu::semester_json(&raw).is_none(), "{raw}");
        assert_eq!(resolve_week_count(&raw, Some("thu"), ""), 0);
    }
}

// ---- SHSMU / sg_asset calendar gates ----

#[test]
fn shsmu_missing_capture_key_uses_reference_date_but_invalid_capture_has_no_fallback() {
    assert_eq!(resolve_start_date("{}", Some("shsmu"), ""), "2025-09-15");
    assert_eq!(
        resolve_start_date(r#"{"sleepyShsmuCapture":false}"#, Some("shsmu"), ""),
        ""
    );
    let capture = object(vec![
        ("sleepyShsmuCapture", serde_json::Value::from(true)),
        ("rangeStart", serde_json::Value::from("2025-09-15")),
        ("rangeEnd", serde_json::Value::from("2026-01-10")),
        (
            "semesterStartBasis",
            serde_json::Value::from("USER_CONFIRMED"),
        ),
        ("semesterStartDate", serde_json::Value::from("2025-09-15")),
    ]);
    assert_eq!(
        resolve_start_date(&capture.to_string(), Some("shsmu"), ""),
        "2025-09-15"
    );
    let mut non_monday = capture;
    non_monday["semesterStartDate"] = serde_json::Value::from("2025-09-16");
    assert_eq!(
        resolve_start_date(&non_monday.to_string(), Some("shsmu"), ""),
        ""
    );
    assert_eq!(shsmu::date("2025-02-30"), None);
}

#[test]
fn sg_asset_declared_calendar_fields_respect_presence_and_bounds() {
    let source = r#"{"sleepySgAsset":true,"config":{"semesterTotalWeeks":24,"semesterStartDate":"2026-09-02"}}"#;
    assert_eq!(resolve_week_count(source, Some("sg_asset"), ""), 24);
    assert_eq!(
        resolve_start_date(source, Some("sg_asset"), "2026-09-07"),
        "2026-08-31"
    );
    assert_eq!(resolve_week_count("{}", Some("sg_asset"), ""), 0);
    let invalid = r#"{"sleepySgAsset":true,"config":{"semesterTotalWeeks":367,"semesterStartDate":"2026-02-30"}}"#;
    assert_eq!(resolve_week_count(invalid, Some("sg_asset"), ""), 0);
    // The sg_asset branch owns the result once the key exists; capturedDate is not borrowed.
    assert_eq!(
        resolve_start_date(invalid, Some("sg_asset"), "2026-09-07"),
        ""
    );
}

#[test]
fn nwpu_post_and_wist_week_counts_precede_json_parsing() {
    assert_eq!(resolve_week_count("not-json", Some("nwpu_post"), ""), 22);
    assert_eq!(
        resolve_week_count("not-json", Some("wist"), "武汉船舶职业技术学院"),
        20
    );
    assert_eq!(resolve_week_count("not-json", Some("wist"), "其他学校"), 0);
}

#[test]
fn strict_date_parsing_and_monday_helpers_match_java_time() {
    assert_eq!(
        parse_date(Some("2026-9-2")).unwrap().to_string(),
        "2026-09-02"
    );
    assert_eq!(
        parse_date(Some(" 2026-09-02 ")).unwrap().to_string(),
        "2026-09-02"
    );
    for invalid in ["2026-02-30", "2026/09/02", "0000-01-01", "2026-9-02x", ""] {
        assert_eq!(parse_date(Some(invalid)), None, "{invalid}");
    }
    assert_eq!(parse_date(None), None);
    let wednesday = chrono::NaiveDate::from_ymd_opt(2026, 9, 2).unwrap();
    assert_eq!(monday_of(wednesday).to_string(), "2026-08-31");
    let monday = chrono::NaiveDate::from_ymd_opt(2026, 8, 31).unwrap();
    assert_eq!(monday_of(monday), monday);
}
// ---- optstring-microfix: calendar 安卓 API35 生产面 ----
// 显式 null → "null" → 日期解析失败(与 JVM 空串同拒绝, 行为锁);
// 对位 JwSourceCalendar.kt:58-59 / JwShsmuCaptureCalendar.kt:30-34。

// 判别点 = shsmu bind 的 Curriculum isBlank 守卫(JwShsmuCaptureCalendar.kt:50):
// Curriculum=null 安卓 optString → "null" 非 blank → 进入行处理, Start=null
// 取 "null".take(10) 非法日期 → 行跳过 → bind 成功; JVM 面 "" isBlank → 同样
// 跳过。为造判别, Start 给合法日期且早于第一周: 安卓进入行 → week 越界 Err;
// JVM 面 Curriculum="" blank 跳过 → Ok。resolve 的日期拒绝两侧同, 只作行为锁。
#[test]
fn android_calendar_null_curriculum_enters_row_processing_in_bind() {
    let source = r#"{"sleepyShsmuCapture":true,"rangeStart":"2025-09-01","rangeEnd":"2026-01-18","list":[{"Curriculum":null,"Start":"2025-08-25 08:00:00"}]}"#;
    let result = shsmu::bind(source, "2025-09-01", shsmu::Basis::UserConfirmed);
    assert_eq!(
        Err("第一周日期必须覆盖全部已采集课程，请核对开学日期".to_string()),
        result,
        "Curriculum=null 安卓口径 \"null\" 非 blank 进入行, Start 早于第一周 → Err; JVM 面空串 isBlank 跳过 → Ok"
    );
}

#[test]
fn android_calendar_null_date_fields_reject_same_as_missing() {
    let ccibe = r#"{"calendar":{"startTime":null,"allWeek":20}}"#;
    assert_eq!("", resolve_start_date(ccibe, Some("ccibe"), "not-a-date"));
    let cppu = r#"{"startDate":null}"#;
    assert_eq!("", resolve_start_date(cppu, Some("cppu"), "not-a-date"));
    let root: serde_json::Map<String, serde_json::Value> = serde_json::from_str(
        r#"{"sleepyShsmuCapture":true,"rangeStart":null,"rangeEnd":"2026-09-06","semesterStartBasis":"USER_CONFIRMED","semesterStartDate":"2026-08-31"}"#,
    ).unwrap();
    assert_eq!(
        None,
        shsmu::resolve(&root),
        "rangeStart=null → \"null\" 非法日期拒绝(两侧同拒绝行为锁)"
    );
}
