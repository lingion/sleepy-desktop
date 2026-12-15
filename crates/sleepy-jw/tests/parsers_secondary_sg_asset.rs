//! sg_asset 族: JwSgAssetParserTest 8 / JwSgAssetSourceMetadataTest 5
//! (日历解析面消费 calendar 单点; 草稿 Codec/落库往返对位 draft 纯决策单点) /
//! JwProtocolOccurrenceParityTest 九周 511 掩码 1 / JwActualTimeImportTest
//! 自定义时间桥接 1(HFU 半归 jw-2, 记档)。基线 b356e2349。
//! JS 脚本执行等价物需 boa/quickjs 新依赖, 纯字符串协议先落, 报 concerns。

use sleepy_jw::calendar::{resolve_start_date, resolve_week_count};
use sleepy_jw::course::Course;
use sleepy_jw::draft::{to_course_entities, JwImportDraftCodec, JwImportDraftSnapshot};
use sleepy_jw::parsers::sg_asset::{confidence, generate, matched_features};
use sleepy_jw::registry::{parser_for, select_best};

fn courses(json: &str) -> Vec<Course> {
    generate(json)
}

fn weeks_set(list: &[Course]) -> Vec<i32> {
    let mut out: Vec<i32> = list
        .iter()
        .flat_map(|c| {
            (c.start_week..=c.end_week).filter(|w| {
                c.course_type == 0
                    || (c.course_type == 1 && w % 2 == 1)
                    || (c.course_type == 2 && w % 2 == 0)
            })
        })
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

fn school(name: &str) -> sleepy_jw::catalog::School {
    sleepy_jw::catalog::School {
        sort_key: "T".into(),
        name: name.into(),
        ..Default::default()
    }
}

// ─── JwSgAssetParserTest ─────────────────────────────────

#[test]
fn maps_contiguous_week_range_to_one_weekly_course() {
    let c = courses(
        r#"[{"name":"高等数学","teacher":"张","position":"A101","day":1,"startSection":1,"endSection":2,"weeks":[1,2,3,4,5,6,7,8],"credit":4}]"#,
    );
    assert_eq!(1, c.len());
    assert_eq!(
        ("高等数学", "张", "A101"),
        (
            c[0].name.as_str(),
            c[0].teacher.as_str(),
            c[0].room.as_str()
        )
    );
    assert_eq!(
        (1, 1, 2, 1, 8, 0),
        (
            c[0].day,
            c[0].start_node,
            c[0].end_node,
            c[0].start_week,
            c[0].end_week,
            c[0].course_type
        )
    );
    assert_eq!(4.0, c[0].credit);
}

#[test]
fn odd_only_week_set_becomes_single_week_course() {
    let c =
        courses(r#"[{"name":"实验","day":3,"startSection":5,"endSection":6,"weeks":[1,3,5,7,9]}]"#);
    assert_eq!(1, c.len());
    assert_eq!(1, c[0].course_type);
    assert_eq!((1, 9), (c[0].start_week, c[0].end_week));
}

#[test]
fn even_only_week_set_becomes_double_week_course() {
    let c =
        courses(r#"[{"name":"研讨","day":5,"startSection":7,"endSection":8,"weeks":[2,4,6,8]}]"#);
    assert_eq!(1, c.len());
    assert_eq!(2, c[0].course_type);
    assert_eq!((2, 8), (c[0].start_week, c[0].end_week));
}

#[test]
fn mixed_non_contiguous_weeks_split_into_contiguous_runs() {
    let weeks: Vec<i32> = (1..=4).chain([7, 8]).chain(11..=14).collect();
    let json = format!(
        r#"[{{"name":"体育","day":2,"startSection":1,"endSection":1,"weeks":{}}}]"#,
        serde_json::to_string(&weeks).unwrap()
    );
    let mut c = courses(&json);
    c.sort_by_key(|it| it.start_week);
    assert_eq!(3, c.len());
    assert_eq!(
        vec![(1, 4), (7, 8), (11, 14)],
        c.iter()
            .map(|it| (it.start_week, it.end_week))
            .collect::<Vec<_>>()
    );
    assert!(c.iter().all(|it| it.course_type == 0));
}

#[test]
fn custom_time_entries_without_sections_retain_their_actual_times() {
    let json = r#"[
      {"name":"讲座","day":6,"isCustomTime":true,"customStartTime":"19:00","customEndTime":"20:30","weeks":[1,2]},
      {"name":"正常课","day":1,"startSection":3,"endSection":4,"weeks":[1,2,3]}
    ]"#;
    let c = courses(json);
    assert_eq!(2, c.len());
    assert_eq!("讲座", c[0].name);
    assert_eq!(
        ("19:00", "20:30"),
        (c[0].start_time.as_str(), c[0].end_time.as_str())
    );
    assert_eq!("正常课", c[1].name);
}

#[test]
fn dirty_entries_are_skipped_and_good_ones_kept() {
    let json = r#"[
      {"name":"缺节次","day":1,"weeks":[1,2]},
      {"name":"非法星期","day":8,"startSection":1,"endSection":2,"weeks":[1]},
      {"name":"空周次","day":2,"startSection":1,"endSection":2,"weeks":[]},
      {"name":"颠倒区间","day":3,"startSection":6,"endSection":2,"weeks":[1]},
      {"name":"好课","day":4,"startSection":1,"endSection":2,"weeks":[1,2],"teacher":"","position":""}
    ]"#;
    let c = courses(json);
    assert_eq!(1, c.len());
    assert_eq!("好课", c[0].name);
}

#[test]
fn malformed_json_returns_empty_list() {
    assert!(courses("not json").is_empty());
    assert!(courses("").is_empty());
    assert!(courses(r#"{"name":"object not array"}"#).is_empty());
}

#[test]
fn confidence_is_high_for_course_json_array_and_zero_otherwise() {
    assert!(
        confidence(r#"[{"name":"x","day":1,"startSection":1,"endSection":1,"weeks":[1]}]"#) >= 80
    );
    assert_eq!(0, confidence("<html></html>"));
    assert_eq!(
        vec!["sg-asset-courses-json".to_string()],
        matched_features(r#"[{"name":"x","day":1,"weeks":[1]}]"#)
    );
    assert!(matched_features("<html></html>").is_empty());
}

// ─── JwSgAssetSourceMetadataTest ─────────────────────────

const COURSE_JSON: &str = r#"[{"name":"离散数学","teacher":"王老师","position":"教学楼301","day":3,"startSection":5,"endSection":6,"weeks":[1,3,7],"credit":3.5}]"#;

fn payload(config: &str) -> String {
    serde_json::json!({
        "sleepySgAsset": true,
        "coursesJson": COURSE_JSON,
        "config": serde_json::from_str::<serde_json::Value>(config).unwrap(),
    })
    .to_string()
}

#[test]
fn explicit_semester_count_includes_empty_weeks_and_survives_draft() {
    let source = payload(r#"{"semesterTotalWeeks":24,"semesterStartDate":"2026-09-07"}"#);
    let parsed = courses(&source);
    assert_eq!(3, parsed.len());
    assert!(parsed.iter().all(|it| it.name == "离散数学"
        && it.teacher == "王老师"
        && it.room == "教学楼301"
        && it.day == 3
        && it.start_node == 5
        && it.end_node == 6
        && it.credit == 3.5));
    assert_eq!(
        vec![1, 3, 7],
        parsed.iter().map(|it| it.start_week).collect::<Vec<_>>()
    );
    assert!(parsed.iter().all(|it| it.start_week == it.end_week));
    let count = resolve_week_count(&source, Some("sg_asset"), "");
    let date = resolve_start_date(&source, Some("sg_asset"), "");
    assert_eq!(24, count);
    assert_eq!("2026-09-07", date);
    let draft = JwImportDraftSnapshot {
        school: school("桥接回归"),
        courses: parsed.clone(),
        term_start_date: date.clone(),
        term_week_count: count,
        ..Default::default()
    };
    let restored = JwImportDraftCodec::from_json(&JwImportDraftCodec::to_json(&draft)).unwrap();
    assert_eq!(draft.courses, restored.courses);
    let entities = to_course_entities(&restored.courses, 9, "#FF6750A4").unwrap();
    assert_eq!(
        vec![1, 3, 7],
        entities.iter().map(|it| it.start_week).collect::<Vec<_>>()
    );
    assert!(entities.iter().all(|it| it.course_name == "离散数学"
        && it.teacher == "王老师"
        && it.room == "教学楼301"
        && it.day == 3
        && it.credit == 3.5));
}

#[test]
fn legacy_course_arrays_retain_credits_without_a_config_wrapper() {
    let parsed = courses(COURSE_JSON);
    assert_eq!(3, parsed.len());
    assert!(parsed.iter().all(|it| it.credit == 3.5));
    assert_eq!(0, resolve_week_count(COURSE_JSON, Some("sg_asset"), ""));
    assert_eq!("", resolve_start_date(COURSE_JSON, Some("sg_asset"), ""));
}

#[test]
fn invalid_or_missing_counts_never_manufacture_the_upstream_default() {
    for count in ["0", "-1", "367", "24.5", "null", "\"bad\""] {
        let source = payload(&format!(r#"{{"semesterTotalWeeks":{count}}}"#));
        assert_eq!(
            0,
            resolve_week_count(&source, Some("sg_asset"), ""),
            "{count}"
        );
    }
    assert_eq!(0, resolve_week_count(&payload("{}"), Some("sg_asset"), ""));
    assert_eq!(
        0,
        resolve_week_count(
            &payload(r#"{"semesterTotalWeeks":24}"#),
            Some("unknown"),
            ""
        )
    );
}

#[test]
fn unmarked_objects_cannot_be_interpreted_as_bridge_courses_or_calendar() {
    let mut root: serde_json::Value =
        serde_json::from_str(&payload(r#"{"semesterTotalWeeks":24}"#)).unwrap();
    root["sleepySgAsset"] = serde_json::json!(false);
    let source = root.to_string();
    assert!(courses(&source).is_empty());
    assert_eq!(0, resolve_week_count(&source, Some("sg_asset"), ""));
    assert_eq!("", resolve_start_date(&source, Some("sg_asset"), ""));
}

#[test]
fn explicit_null_semester_date_clears_a_previously_captured_suggestion() {
    assert_eq!(
        "",
        resolve_start_date(
            &payload(r#"{"semesterStartDate":null}"#),
            Some("sg_asset"),
            "2026-09-07"
        )
    );
    assert_eq!(
        "2026-09-07",
        resolve_start_date(&payload("{}"), Some("sg_asset"), "2026-09-07")
    );
}

// ─── JwProtocolOccurrenceParityTest 511 掩码 ─────────────

#[test]
fn every_subset_of_nine_weeks_survives_the_imported_course_bridge_unchanged() {
    for mask in 1..(1 << 9) {
        let selected: Vec<i32> = (1..=9).filter(|w| mask & (1 << (w - 1)) != 0).collect();
        let source = format!(
            r#"[{{"name":"实验","day":1,"startSection":1,"endSection":2,"weeks":{}}}]"#,
            serde_json::to_string(&selected).unwrap()
        );
        assert_eq!(selected, weeks_set(&courses(&source)), "weeks={selected:?}");
    }
}

// ─── JwActualTimeImportTest 自定义时间桥接 ───────────────

#[test]
fn custom_time_bridge_courses_survive_even_without_section_numbers() {
    let parsed = courses(
        r#"[
      {"name":"晚间实验","teacher":"李老师","position":"实验楼","day":6,
       "isCustomTime":true,"customStartTime":"19:15","customEndTime":"21:05","weeks":[1,5,9]}
    ]"#,
    );
    assert_eq!(
        vec![1, 5, 9],
        parsed.iter().map(|it| it.start_week).collect::<Vec<_>>()
    );
    let draft = JwImportDraftSnapshot {
        school: school("时间回归"),
        courses: parsed.clone(),
        ..Default::default()
    };
    let json: serde_json::Value =
        serde_json::from_str(&JwImportDraftCodec::to_json(&draft)).unwrap();
    for course in json["courses"].as_array().unwrap() {
        assert_eq!("19:15", course["startTime"].as_str().unwrap());
        assert_eq!("21:05", course["endTime"].as_str().unwrap());
    }
    assert_eq!(
        parsed,
        JwImportDraftCodec::from_json(&json.to_string())
            .unwrap()
            .courses
    );
}

// ─── registry 接缝 ───────────────────────────────────────

#[test]
fn registry_sg_asset_routes_and_adjudicates_without_stringing_types() {
    let source = r#"[{"name":"实验","day":1,"startSection":1,"endSection":2,"weeks":[1,2,3]}]"#;
    let out = parser_for("sg_asset", source).unwrap();
    assert_eq!(1, out.courses.len());
    assert_eq!(90, out.confidence);
    assert_eq!(
        vec!["sg-asset-courses-json".to_string()],
        out.matched_features
    );
    assert_eq!(out.courses, select_best(source, Some("sg_asset")).0);
    assert_eq!(out.courses, select_best(source, None).0);
}
// ─── fix1 F3: hex 浮点字符串(消费 calendar stringToInt 单点) ──

/// 桥接 JSON 任意字符串值经 org.json stringToInt: "0x1.0p0" 得 1.0 截断为 1。
/// day 与 weeks 元素同形态都必须产课, 白名单缺 x/p 会整课丢弃。
#[test]
fn hex_float_strings_coerce_through_java_double_semantics() {
    let c = courses(
        r#"[{"name":"课","day":"0x1.0p0","startSection":1,"endSection":2,"weeks":["0x1.0p0","0x1.0p1"]}]"#,
    );
    assert_eq!(1, c.len(), "hex day/weeks 不得丢课");
    assert_eq!(
        (1, 1, 2, 1, 2, 0),
        (
            c[0].day,
            c[0].start_node,
            c[0].end_node,
            c[0].start_week,
            c[0].end_week,
            c[0].course_type
        )
    );
}

/// 小数/指数/后缀字符串节次同走 Java double 截断(org.json stringToInt 合同)。
#[test]
fn decimal_exponent_suffix_strings_coerce_like_org_json() {
    let c = courses(
        r#"[{"name":"课","day":"2.0","startSection":"1e1","endSection":"11d","weeks":[1]}]"#,
    );
    assert_eq!(1, c.len());
    assert_eq!((2, 10, 11), (c[0].day, c[0].start_node, c[0].end_node));
}

// ─── fix1 F2/F3 单点接缝 oracle(calendar opt_int/stringToInt 合同) ──

#[test]
fn calendar_single_point_matches_org_json_string_to_int_contract() {
    use serde_json::json;
    // stringToInt: 先 Integer.parseInt, 失败 Java double 截断(向零)。
    for (raw, expected) in [
        ("7", Some(7)),
        (" 7 ", Some(7)),
        ("1.0", Some(1)),
        ("1.9", Some(1)),
        ("-1.9", Some(-1)),
        ("1e1", Some(10)),
        ("1d", Some(1)),
        ("2F", Some(2)),
        ("0x1.0p0", Some(1)),
        ("0x1.8p1", Some(3)),
        ("+3", Some(3)),
        ("NaN", Some(0)),
        ("Infinity", Some(i32::MAX)),
        ("-Infinity", Some(i32::MIN)),
        ("abc", None),
        ("", None),
        ("1.2.3", None),
    ] {
        assert_eq!(
            expected,
            sleepy_jw::calendar::string_to_int(raw),
            "raw={raw:?}"
        );
    }
    // optInt: Number 截断, String 同上, Boolean/null/缺失回默认。
    let map = json!({"n": 2.9, "s": "1e1", "b": true, "z": null})
        .as_object()
        .unwrap()
        .clone();
    assert_eq!(2, sleepy_jw::calendar::opt_int(&map, "n", -1));
    assert_eq!(10, sleepy_jw::calendar::opt_int(&map, "s", -1));
    assert_eq!(-1, sleepy_jw::calendar::opt_int(&map, "b", -1));
    assert_eq!(-1, sleepy_jw::calendar::opt_int(&map, "z", -1));
    assert_eq!(-1, sleepy_jw::calendar::opt_int(&map, "missing", -1));
}
