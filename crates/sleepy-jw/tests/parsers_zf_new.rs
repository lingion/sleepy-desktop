//! zf_new 族契约: JwNewZfParserTest / JwNewZfParserMarkerTest /
//! JwNewZfCrossRepositoryTest / JwNewZfExplicitPeriodsTest / JwNewZfHtmlNodeBoundsTest /
//! JwZfRoundTwoParityTest。基线 b356e2349, expected.json 顺序敏感九字段断言。

use sleepy_jw::course::Course;
use sleepy_jw::parsers::zf_new::{confidence, generate, matched_features};

fn fixture(path: &str) -> String {
    let full = format!(
        "{}/../../tests/fixtures/android/{path}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&full).unwrap_or_else(|e| panic!("fixture {full}: {e}"))
}

/// 九字段 oracle: name/day/startNode/endNode/startWeek/endWeek/type/teacher/room,
/// 数组顺序即契约。
fn assert_expected(name: &str, actual: &[Course]) {
    let raw = fixture(name);
    let root: serde_json::Value = serde_json::from_str(&raw).expect("expected.json");
    let list = if let Some(c) = root.get("courses") {
        c
    } else {
        &root
    };
    let expected = list.as_array().expect("courses array");
    assert_eq!(expected.len(), actual.len(), "{name} 课程数");
    for (i, e) in expected.iter().enumerate() {
        let a = &actual[i];
        let s = |k: &str| e.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
        let n = |k: &str| e.get(k).and_then(|v| v.as_i64()).unwrap_or(0) as i32;
        assert_eq!(s("name"), a.name, "{name}[{i}].name");
        assert_eq!(n("day"), a.day, "{name}[{i}].day");
        assert_eq!(n("startNode"), a.start_node, "{name}[{i}].startNode");
        assert_eq!(n("endNode"), a.end_node, "{name}[{i}].endNode");
        assert_eq!(n("startWeek"), a.start_week, "{name}[{i}].startWeek");
        assert_eq!(n("endWeek"), a.end_week, "{name}[{i}].endWeek");
        assert_eq!(n("type"), a.course_type, "{name}[{i}].type");
        assert_eq!(s("teacher"), a.teacher, "{name}[{i}].teacher");
        assert_eq!(s("room"), a.room, "{name}[{i}].room");
    }
}

// ══ JwNewZfParserTest: JSON 真实采集 ══

#[test]
fn json_kblist_hzcu_issue90_full_expansion() {
    let src = fixture("zf-new/kblist_hzcu_issue90.json");
    let courses = generate(&src);
    assert_expected("zf-new/kblist_hzcu_issue90.expected.json", &courses);
    assert_eq!(29, courses.len());
}

#[test]
fn json_kblist_hzu_jc_suffix_and_odd_weeks() {
    let src = fixture("zf-new/kblist_hzu_huizhou_20261004.json");
    let courses = generate(&src);
    assert!(!courses.is_empty());
    assert_eq!("面向对象程序设计", courses[0].name);
    assert_eq!(8, courses[0].start_node);
    assert_eq!(9, courses[0].end_node);
    assert!(courses
        .iter()
        .any(|c| c.course_type == 1 || c.course_type == 2));
}

#[test]
fn json_kblist_hbsm_odd_weeks_and_sjk_skip() {
    let src = fixture("zf-new/kblist_hbsm_20261010.json");
    let courses = generate(&src);
    assert_expected("zf-new/kblist_hbsm_20261010.expected.json", &courses);
    assert_eq!(18, courses.len());
    assert!(courses.iter().any(|c| c.name == "形势与政策-1"
        && c.course_type == 1
        && c.start_week == 11
        && c.end_week == 17));
    assert!(courses.iter().any(|c| c.name == "军事理论"));
    assert!(courses.iter().all(|c| c.name != "军训"));
}

#[test]
fn cf_kbxx_teaxms_jxcdmcs_skipped_silently() {
    let src = fixture("jw_fixtures/cf-chengfang/typical_two_courses.html");
    assert!(generate(&src).is_empty());
}

#[test]
fn marker_xskbcx_url_substring_does_not_trigger_json() {
    let src = r#"<html><body>
<script>var url = "/jwglxt/kbcx/xskbcx_cxXsgrkb.html?gnmkdm=N2151";</script>
<table><tr><td>no data</td></tr></table>
</body></html>"#;
    assert!(generate(src).is_empty());
}

#[test]
fn marker_kblist_priority_over_kbxx() {
    let src = r#"{"kbList":[{"kcmc":"正课","xqj":1,"jc":"1-2","zcd":"1-16周","cdmc":"A101","xm":"张老师"}],
 "kbxx":[{"kcmc":"垃圾","xqj":9,"jc":"0","zcd":"","cdmc":"","xm":""}]}"#;
    let courses = generate(src);
    assert_eq!(1, courses.len());
    assert_eq!("正课", courses[0].name);
}

// ══ 节次/周次专项 ══

fn one_row(jc: &str, zcd: &str) -> String {
    format!(r#"{{"kbList":[{{"kcmc":"A","xqj":1,"jc":"{jc}","zcd":"{zcd}","cdmc":"","xm":""}}]}}"#)
}

#[test]
fn section_padded_01021314_two_courses() {
    let courses = generate(&one_row("01021314", "1-16周"));
    assert_eq!(2, courses.len());
    assert_eq!((1, 2), (courses[0].start_node, courses[0].end_node));
    assert_eq!((13, 14), (courses[1].start_node, courses[1].end_node));
}

#[test]
fn section_single_digit_5() {
    let courses = generate(&one_row("5", "1-16周"));
    assert_eq!((5, 5), (courses[0].start_node, courses[0].end_node));
}

#[test]
fn week_strip_braces_di_prefix() {
    let courses = generate(&one_row("1-2", "{第1-16周}"));
    assert_eq!((1, 16), (courses[0].start_week, courses[0].end_week));
}

#[test]
fn week_double_zhou_suffix() {
    assert_eq!(
        2,
        generate(&one_row("1-2", "第2-16周(双周)"))[0].course_type
    );
}

#[test]
fn week_comma_segments() {
    let courses = generate(&one_row("1-2", "1-8,11-16周(双)"));
    assert_eq!(2, courses.len());
    assert_eq!((1, 8), (courses[0].start_week, courses[0].end_week));
    assert_eq!((11, 16), (courses[1].start_week, courses[1].end_week));
}

#[test]
fn room_prefers_cdmc_over_jasmc() {
    let src = r#"{"kbList":[{"kcmc":"A","xqj":1,"jc":"1-2","zcd":"1-16周","jasmc":"甲上101","jxcd":"教学场地","cdmc":"真教室101","xm":"张老师"}]}"#;
    assert_eq!("真教室101", generate(src)[0].room);
}

#[test]
fn teacher_prefers_xm_over_jsxm() {
    let src = r#"{"kbList":[{"kcmc":"A","xqj":1,"jc":"1-2","zcd":"1-16周","cdmc":"","xm":"真教师","jsxm":"变体教师"}]}"#;
    assert_eq!("真教师", generate(src)[0].teacher);
}

#[test]
fn day_xqjmc_fallback_when_xqj_missing() {
    let src =
        r#"{"kbList":[{"kcmc":"A","jc":"1-2","zcd":"1-16周","cdmc":"","xm":"","xqjmc":"星期五"}]}"#;
    assert_eq!(5, generate(src)[0].day);
}

#[test]
fn day_zhou_tian_alias_for_sunday() {
    let src =
        r#"{"kbList":[{"kcmc":"A","jc":"1-2","zcd":"1-16周","cdmc":"","xm":"","xqjmc":"周天"}]}"#;
    assert_eq!(7, generate(src)[0].day);
}

#[test]
fn bracketed_kcmc_preserved_verbatim_theory() {
    let src = r#"{"kbList":[{"kcmc":"市场营销学(理论)","xqj":1,"jc":"1-2","zcd":"1-16周","cdmc":"","xm":""}]}"#;
    assert_eq!("市场营销学(理论)", generate(src)[0].name);
}

#[test]
fn bracketed_kcmc_preserved_verbatim_experiment() {
    let src = r#"{"kbList":[{"kcmc":"全口义齿工艺技术(实验)","xqj":2,"jc":"3-4","zcd":"1-16周","cdmc":"","xm":""}]}"#;
    assert_eq!("全口义齿工艺技术(实验)", generate(src)[0].name);
}

// ══ JwNewZfParserMarkerTest ══

#[test]
fn cf_multi_segment_weeks_not_parsed() {
    let src = fixture("jw_fixtures/cf-chengfang/multi_segment_weeks.html");
    assert!(generate(&src).is_empty());
}

#[test]
fn zf_new_kblist_detection_page_parsed() {
    let src = fixture("jw_fixtures/detection-pages/zf-new-xskbcx-kblist.html");
    assert!(generate(&src).len() >= 2);
}

#[test]
fn zf_new_kblist_missing_fields_empty_not_crash() {
    let src = fixture("jw_fixtures/detection-pages/zf-new-xskbcx-missing-fields.html");
    let courses = generate(&src);
    assert!(courses.is_empty() || courses.iter().all(|c| !c.name.trim().is_empty()));
}

#[test]
fn confidence_cf_page_low() {
    let src = fixture("jw_fixtures/cf-chengfang/typical_two_courses.html");
    assert!(confidence(&src) < 80);
}

#[test]
fn confidence_zf_new_kblist_high() {
    let src = fixture("jw_fixtures/detection-pages/zf-new-xskbcx-kblist.html");
    assert!(confidence(&src) >= 80);
}

#[test]
fn confidence_static_anchors() {
    assert_eq!(100, confidence("<div class='zftal-ui-v5'></div>"));
    assert_eq!(100, confidence(r#"{"kbList":[]}"#));
    assert_eq!(80, confidence("<table id='kblist_table'></table>"));
    assert_eq!(70, confidence("<table id='kbtable'></table>"));
    assert_eq!(70, confidence("<div id='kbgrid'></div>"));
    assert_eq!(0, confidence("<table></table>"));
}

#[test]
fn matched_features_anchor_order() {
    let src =
        r#"{"kbList":[]}<table id='kbgrid_table_0'></table><table id='kblist_table'></table>"#;
    assert_eq!(
        vec!["kbList", "kbgrid_table_0", "kblist_table"],
        matched_features(src)
    );
    assert!(matched_features("<table></table>").is_empty());
}

// ══ JwNewZfCrossRepositoryTest ══

fn cross_row() -> serde_json::Map<String, serde_json::Value> {
    serde_json::from_str::<serde_json::Value>(
        r#"{"kcmc":"离散数学","xm":"教师甲","cdmc":"教学楼301","xqj":3,"jcs":"3-4","zcd":"1,3,7-9周"}"#,
    ).unwrap().as_object().unwrap().clone()
}

fn cross_parse(row: serde_json::Map<String, serde_json::Value>) -> Vec<Course> {
    let src = serde_json::json!({"kbList": [serde_json::Value::Object(row)]}).to_string();
    generate(&src)
}

#[test]
fn invalid_weekdays_never_clamped() {
    for day in [-1, 0, 8, 367] {
        let mut row = cross_row();
        row.insert("xqj".into(), day.into());
        assert!(cross_parse(row).is_empty(), "weekday {day}");
    }
}

#[test]
fn malformed_weekday_cannot_be_repaired_by_text_alias() {
    for day in ["broken", "3.5", "null"] {
        let mut row = cross_row();
        row.insert("xqj".into(), day.into());
        row.insert("xqjmc".into(), "星期三".into());
        assert!(cross_parse(row).is_empty(), "{day}");
    }
}

// ══ optstring-microfix: kblist_null_fields 安卓 API35 生产面四断言 ══
// 夹具 tests/fixtures/android/jw_fixtures/adversarial/json-boundaries/
// kblist_null_fields.json 与基线 b356e2349 逐字节一致(sha256 53cb64ec…)。
// 夹具 _org_json_semantics 与 .case.json 断言系 JVM 测试面(org.json 20231013
// optString 对 NULL 回 fallback), 禁照抄; 本组按安卓运行时口径断言:
// optString(k)/optString(k,fb) 对显式 JSON null 均返回 "null"
// (双 oracle: /tmp/optstring_audit/optstring_null_android_sdk35.txt)。
// 对位 JwNewZfParser.kt:73-89 firstStr(:234-240)/day 守卫(:83-85)。

fn null_fields_fixture() -> String {
    fixture("jw_fixtures/adversarial/json-boundaries/kblist_null_fields.json")
}

#[test]
fn android_null_fields_kcmc_null_produces_dirty_course_named_null() {
    let courses = generate(&null_fields_fixture());
    let dirty = courses
        .iter()
        .find(|c| c.name == "null")
        .expect("kcmc=null 安卓口径产 name=\"null\" 脏课(JVM 面丢行)");
    assert_eq!(1, dirty.day);
    assert_eq!((1, 2), (dirty.start_node, dirty.end_node));
    assert_eq!((1, 16), (dirty.start_week, dirty.end_week));
    assert_eq!("张老师", dirty.teacher);
    assert_eq!("教一101", dirty.room);
    assert_eq!(0, dirty.course_type);
}

#[test]
fn android_null_fields_xm_and_cdmc_null_become_literal_null_text() {
    let courses = generate(&null_fields_fixture());
    let eng = courses
        .iter()
        .find(|c| c.name == "大学英语")
        .expect("课2 保留");
    assert_eq!(
        "null", eng.teacher,
        "xm=null → firstStr 命中 \"null\", 不落空串"
    );
    assert_eq!(
        "null", eng.room,
        "cdmc=null → firstStr 命中 \"null\", 不试后续别名"
    );
    assert_eq!(3, eng.day);
    assert_eq!((3, 4), (eng.start_node, eng.end_node));
    assert_eq!((1, 16), (eng.start_week, eng.end_week));
}

#[test]
fn android_null_fields_xqj_null_drops_row_even_with_xqjmc_text() {
    let mut fixture_value: serde_json::Value =
        serde_json::from_str(&null_fields_fixture()).unwrap();
    // 课3 补 xqjmc 文本: 安卓 numericDay="null" 非空 → toIntOrNull 失败 → 丢行,
    // 不进 xqjmc 兜底(JwNewZfParser.kt:83-85); JVM 面空串才走文本兜底。
    fixture_value["kbList"][2]["xqjmc"] = serde_json::json!("星期三");
    let courses = generate(&fixture_value.to_string());
    assert!(
        courses.iter().all(|c| c.name != "数据结构"),
        "xqj=null 必须丢行"
    );
    assert_eq!(2, courses.len(), "只剩课1(name=null)与课2(大学英语)");
}

#[test]
fn android_null_fields_jc_and_zcd_null_still_drop_row() {
    let courses = generate(&null_fields_fixture());
    assert!(
        courses.iter().all(|c| c.name != "物理学"),
        "jc=null 两侧同丢行"
    );
    assert_eq!(
        2,
        courses.len(),
        "基线 JVM case 的 courseCount=1 系测试面, 安卓面为 2"
    );
}

#[test]
fn missing_or_unrecognized_weeks_never_manufacture_semester() {
    let mut row = cross_row();
    row.remove("zcd");
    assert!(cross_parse(row).is_empty());
    for weeks in [
        "",
        "garbage",
        "1-3周,garbage",
        "第8garbage周",
        "0-4周",
        "9-2周",
        "367周",
    ] {
        let mut row = cross_row();
        row.insert("zcd".into(), weeks.into());
        assert!(cross_parse(row).is_empty(), "{weeks}");
    }
}

#[test]
fn bitmap_resource_bound_no_invented_tail() {
    let mut row = cross_row();
    row.insert("zcd".into(), format!("{}1", "0".repeat(366)).into());
    assert!(cross_parse(row).is_empty());
    let mut row = cross_row();
    row.insert("zcd".into(), format!("{}1", "0".repeat(365)).into());
    let weeks: Vec<i32> = cross_parse(row).iter().map(|c| c.start_week).collect();
    assert_eq!(vec![366], weeks);
}

#[test]
fn valid_separated_ranges_keep_fields_and_parity() {
    let mut row = cross_row();
    row.insert("zcd".into(), "1-4周(双),7-11周(单),14周".into());
    let courses = cross_parse(row);
    assert_eq!(3, courses.len());
    let weeks: std::collections::BTreeSet<i32> = courses
        .iter()
        .flat_map(|c| {
            (c.start_week..=c.end_week)
                .filter(move |w| c.course_type == 0 || w % 2 == c.course_type % 2)
        })
        .collect();
    assert_eq!(
        std::collections::BTreeSet::from([2, 4, 7, 9, 11, 14]),
        weeks
    );
    assert!(courses.iter().all(|c| c.name == "离散数学"
        && c.teacher == "教师甲"
        && c.room == "教学楼301"
        && c.day == 3
        && c.start_node == 3
        && c.end_node == 4));
}

#[test]
fn text_weekday_fallback_only_when_numeric_absent() {
    let mut row = cross_row();
    row.remove("xqj");
    row.insert("xqjmc".into(), "周天".into());
    assert_eq!(7, cross_parse(row)[0].day);
    let mut row = cross_row();
    row.remove("xqj");
    row.insert("xqjmc".into(), "坏一字段".into());
    assert!(cross_parse(row).is_empty());
}

// ══ JwNewZfExplicitPeriodsTest + JwNewZfHtmlNodeBoundsTest ══

fn expected_course(first: i32, last: i32) -> Course {
    Course::new("数学", "A", "王老师", 1, first, last, 1, 4)
}

fn festival_page(nodes: &str) -> String {
    format!(
        "<table id='table1'><tr><td id='1-1' class='festival'><div class='timetable_con'>\
<div class='title'>数学</div><p title='教师'>王老师</p><p title='上课地点'>A</p>\
<p title='节/周'>({nodes}节)1-4周</p></div></td></tr></table>"
    )
}

fn grid_page(nodes: &str) -> String {
    format!(
        "<table id='kbgrid_table_0'><tr><td id='1-1'><div class='timetable_con'>\
<div class='title'>数学</div><p>1-4周({nodes}节)</p><p>A</p><p>王老师</p>\
</div></td></tr></table>"
    )
}

fn list_page(nodes: &str) -> String {
    format!(
        "<table id='kblist_table'><tbody><tr><td>表头</td></tr></tbody>\
<tbody><tr><td>{nodes}</td><td><div class='title'>数学</div>\
周数：1-4周 上课地点：A 教师：王老师</td></tr></tbody></table>"
    )
}

#[test]
fn festival_view_explicit_periods_beyond_default_clock() {
    for (first, last) in [(17, 18), (31, 32), (366, 366)] {
        assert_eq!(
            vec![expected_course(first, last)],
            generate(&festival_page(&format!("{first}-{last}")))
        );
    }
}

#[test]
fn json_shares_explicit_period_boundary() {
    for (first, last) in [(17, 18), (31, 32), (366, 366)] {
        let src = format!(
            r#"{{"kbList":[{{"kcmc":"数学","xqj":1,"jc":"{first}-{last}","zcd":"1-4周","cdmc":"A","xm":"王老师"}}]}}"#
        );
        assert_eq!(vec![expected_course(first, last)], generate(&src));
    }
    let src = r#"{"kbList":[{"kcmc":"数学","xqj":1,"jc":"01121718","zcd":"1-4周","cdmc":"A","xm":"王老师"}]}"#;
    assert_eq!(
        vec![expected_course(1, 12), expected_course(17, 18)],
        generate(src)
    );
}

#[test]
fn invalid_explicit_ranges_produce_no_courses() {
    for nodes in ["0-1", "2-1", "0201", "366-367", "1-2147483648"] {
        assert!(
            generate(&festival_page(nodes)).is_empty(),
            "festival {nodes}"
        );
        let src = format!(
            r#"{{"kbList":[{{"kcmc":"数学","xqj":1,"jc":"{nodes}","zcd":"1-4周","cdmc":"A","xm":"王老师"}}]}}"#
        );
        assert!(generate(&src).is_empty(), "json {nodes}");
    }
}

#[test]
fn grid_list_reject_zero_and_reversed() {
    for nodes in ["0-1", "2-1"] {
        assert!(generate(&grid_page(nodes)).is_empty(), "grid {nodes}");
        assert!(generate(&list_page(nodes)).is_empty(), "list {nodes}");
    }
}

#[test]
fn html_views_reject_past_resource_boundary() {
    for nodes in ["366-367", "367"] {
        assert!(generate(&grid_page(nodes)).is_empty(), "grid {nodes}");
        assert!(generate(&list_page(nodes)).is_empty(), "list {nodes}");
    }
}

#[test]
fn grid_keeps_three_digit_explicit_start() {
    for (first, last) in [(100, 101), (366, 366)] {
        assert_eq!(
            vec![expected_course(first, last)],
            generate(&grid_page(&format!("{first}-{last}")))
        );
    }
}

#[test]
fn extra_minus_cannot_create_negative_end() {
    {
        let nodes = "1--2";
        assert!(generate(&grid_page(nodes)).is_empty());
        assert!(generate(&list_page(nodes)).is_empty());
    }
}

#[test]
fn missing_end_means_one_explicit_node() {
    for node in [2, 366] {
        assert_eq!(
            vec![expected_course(node, node)],
            generate(&grid_page(&node.to_string()))
        );
        assert_eq!(
            vec![expected_course(node, node)],
            generate(&list_page(&node.to_string()))
        );
    }
}

#[test]
fn invalid_explicit_end_no_fallback_to_start() {
    for nodes in ["1-2147483648", "1-"] {
        assert!(generate(&grid_page(nodes)).is_empty(), "grid {nodes}");
        assert!(generate(&list_page(nodes)).is_empty(), "list {nodes}");
    }
}

// ══ JwZfRoundTwoParityTest ══

fn parity_page(fields: &str, festival: bool) -> String {
    format!("<table id='table1'><tr>{}<td id='2-1' rowspan='2'><div><span class='title'>离散数学</span>{fields}</div></td></tr></table>",
        if festival { "<td class='festival'>1</td>" } else { "" })
}

fn parity_course(start: i32, end: i32, course_type: i32) -> Course {
    let mut c = Course::new("离散数学", "理科楼305", "陈老师", 2, start, end, 1, 4);
    c.course_type = course_type;
    c
}

#[test]
fn html_fields_retain_credit_and_note() {
    let html = parity_page(
        "<p title='教师'>陈老师</p><p title='上课地点'>理科楼305</p>\
<p title='节/周'>(1-2节)1-4周</p><p title='学分'>2.5</p><p title='选课备注'>合班教学</p>",
        true,
    );
    let mut expected = parity_course(1, 2, 0);
    expected.credit = 2.5;
    expected.note = "合班教学".into();
    assert_eq!(vec![expected], generate(&html));
}

#[test]
fn nested_title_icons_retain_fields() {
    let html = parity_page(
        "<p><i title='教师'></i>陈老师</p><p><i title='上课地点'></i>理科楼305</p>\
<p><i title='周/节'></i>(1-2节)1-4周</p>",
        true,
    );
    assert_eq!(vec![parity_course(1, 2, 0)], generate(&html));
}

#[test]
fn bootstrap_original_titles_preserved() {
    let html = parity_page(
        "<p title='' data-original-title='教师'>陈老师</p>\
<p title='' data-original-title='上课地点'>理科楼305</p>\
<p title='' data-original-title='节/周'>(1-2节)1-4周</p>",
        true,
    );
    assert_eq!(vec![parity_course(1, 2, 0)], generate(&html));
}

#[test]
fn discontinuous_periods_independent_occurrences() {
    let html = parity_page(
        "<p title='教师'>陈老师</p><p title='上课地点'>理科楼305</p>\
<p title='节/周'>(1-2,5-6节)1-4周(单)</p>",
        true,
    );
    let actual = generate(&html);
    let occurrences: std::collections::BTreeSet<(i32, i32, i32)> = actual
        .iter()
        .flat_map(|c| {
            let (sw, ew, d, sn, en, ty) = (
                c.start_week,
                c.end_week,
                c.day,
                c.start_node,
                c.end_node,
                c.course_type,
            );
            (sw..=ew)
                .filter(move |w| ty == 0 || w % 2 == ty % 2)
                .flat_map(move |w| (sn..=en).map(move |n| (w, d, n)))
        })
        .collect();
    let expected: std::collections::BTreeSet<(i32, i32, i32)> = [
        (1, 2, 1),
        (1, 2, 2),
        (1, 2, 5),
        (1, 2, 6),
        (3, 2, 1),
        (3, 2, 2),
        (3, 2, 5),
        (3, 2, 6),
    ]
    .into_iter()
    .collect();
    assert_eq!(expected, occurrences);
    assert_eq!(vec![parity_course(1, 2, 1), parity_course(5, 6, 1)], actual);
}

#[test]
fn explicit_cell_ids_no_festival_marker_required() {
    let html = parity_page(
        "<p title='教师'>陈老师</p><p title='上课地点'>理科楼305</p>\
<p title='节/周'>(1-2节)1-4周</p>",
        false,
    );
    assert_eq!(vec![parity_course(1, 2, 0)], generate(&html));
}

// ══ 真实 HTML 夹具九字段 oracle(zf-new-html 12 文件) ══

#[test]
fn html_fixtures_nine_field_oracle() {
    for name in [
        "grid_dual_view",
        "grid_empty_semester",
        "grid_missing_fields",
        "list_dual_view",
        "login_page",
        "table1_festival_view",
    ] {
        let src = fixture(&format!("jw_fixtures/zf-new-html/{name}.html"));
        assert_expected(
            &format!("jw_fixtures/zf-new-html/{name}.expected.json"),
            &generate(&src),
        );
    }
}

#[test]
fn kblist_fixtures_nine_field_oracle() {
    for name in [
        "kblist_bitmap_and_extremes",
        "kblist_missing_fields",
        "kblist_mobile_deeply_wrapped",
        "kblist_no_courses_this_semester",
        "kblist_range_sections",
        "kblist_single_double_weeks",
        "kblist_with_sjklist_and_empty",
    ] {
        let src = fixture(&format!("jw_fixtures/zf-new-kblist/{name}.json"));
        assert_expected(
            &format!("jw_fixtures/zf-new-kblist/{name}.expected.json"),
            &generate(&src),
        );
    }
    // kblist_empty_semester 是 HTML 形态
    let src = fixture("jw_fixtures/zf-new-kblist/kblist_empty_semester.html");
    assert_expected(
        "jw_fixtures/zf-new-kblist/kblist_empty_semester.expected.json",
        &generate(&src),
    );
}

#[test]
fn detection_page_kbgrid_view_ptitle_quirk_returns_empty() {
    // detection-pages/zf-new-kbgrid-view.html 的 title 是 p.title(非 div.title),
    // pList[0] 被 title 占据 → infoStr 无 (N-M节) → 整页空。expected.json 自注
    // _uncertain: 该 oracle 是 shiguang 适配器语义, 基线 JwNewZfParser 同样解析为空,
    // 此夹具在基线仅供 JwProtocolDetectionTest 判协议, 不在九字段矩阵内。缺陷保留。
    let src = fixture("jw_fixtures/detection-pages/zf-new-kbgrid-view.html");
    assert!(generate(&src).is_empty());
    assert_eq!(100, confidence(&src));
}

// ══ registry 接线契约 ══

#[test]
fn registry_zf_new_factory_wired() {
    let src = fixture("zf-new/kblist_hzcu_issue90.json");
    let out = sleepy_jw::registry::parser_for("zf_new", &src).expect("registered");
    assert_eq!(29, out.courses.len());
    assert_eq!(100, out.confidence);
    assert!(out.matched_features.contains(&"kbList".to_string()));
}

#[test]
fn registry_zf_cls_declared_only_consumes_jw4_old_zf() {
    // Table6 重写产物交 JwOldZfParser(jw-4 已接线): declared-only 路由
    // 命中真解析, 锁全字段输出与静态锚(JwZfRoundTwoVariantTest declared 例)。
    let html = "<table id='Table6'><tr><td>第1节</td><td rowspan='2'>\
<a href='#'>离散数学<br>1-5单(1-2节)<br>陈老师<br>理科楼305</a></td></tr></table>";
    let out = sleepy_jw::registry::parser_for("zf_cls", html).expect("registered");
    assert_eq!(100, out.confidence);
    assert_eq!(vec!["zf-class-table6".to_string()], out.matched_features);
    let (best, attempts) = sleepy_jw::registry::select_best(html, Some("zf_cls"));
    let mut expected = Course::new("离散数学", "理科楼305", "陈老师", 1, 1, 2, 1, 5);
    expected.course_type = 1;
    assert_eq!(vec![expected], best);
    let zf_cls = attempts
        .iter()
        .find(|a| a.ty.as_deref() == Some("zf_cls"))
        .expect("attempt");
    assert_eq!("JwZfClassParser", zf_cls.parser_name);
    assert_eq!(100, zf_cls.confidence);
}
