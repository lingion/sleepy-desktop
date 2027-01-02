//! CF 族: JwChengFangParserTest 10 / JwParserRegistryTest cf_kbxx 1 /
//! JwCfNewParserTest 7 / JwCfOccurrenceTest 5 / JwCfNtssOccurrenceTest 5 /
//! JwCfNewCollectorIntegrityTest 2。基线 b356e2349, 七例 oracle 同步对账。
//! JwCfSourceCalendarTest 的 calendar 部分已由 shared_calendar.rs 覆盖。

use sleepy_jw::course::Course;
use sleepy_jw::parsers::cf::{
    self, confidence as cf_confidence, generate as cf_generate, matched_features as cf_features,
};
use sleepy_jw::parsers::cf_new::{
    self, confidence as new_confidence, generate as new_generate, matched_features as new_features,
};
use sleepy_jw::registry::select_best;

fn jc(
    name: &str,
    room: &str,
    teacher: &str,
    day: i32,
    sn: i32,
    en: i32,
    from: i32,
    to: i32,
) -> Course {
    Course::new(name, room, teacher, day, sn, en, from, to)
}

fn timed(mut course: Course, ty: i32, start: &str, end: &str) -> Course {
    course.course_type = ty;
    course.start_time = start.to_string();
    course.end_time = end.to_string();
    course
}

fn fixture(path: &str) -> String {
    let full = format!(
        "{}/../../tests/fixtures/android/{path}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&full).unwrap_or_else(|e| panic!("fixture {full}: {e}"))
}

fn assert_expected(name: &str, actual: &[Course]) {
    let raw = fixture(name);
    let root: serde_json::Value = serde_json::from_str(&raw).expect("expected.json");
    let expected = root.as_array().expect("courses array");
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

// ─── JwChengFangParserTest + 七例 oracle ─────────────────

#[test]
fn cf_typical_two_courses_and_oracle() {
    let courses = cf_generate(&fixture("jw/cf-chengfang/typical_two_courses.html"));
    assert_eq!(2, courses.len());
    let math = courses.iter().find(|c| c.name == "高等数学").unwrap();
    assert_eq!(jc("高等数学", "A101", "张老师", 1, 1, 2, 1, 16), *math);
    let eng = courses.iter().find(|c| c.name == "大学英语").unwrap();
    assert_eq!(
        (3, 3, 4, "B202"),
        (eng.day, eng.start_node, eng.end_node, eng.room.as_str())
    );
    assert_expected(
        "jw/cf-chengfang/typical_two_courses.expected.json",
        &courses,
    );
}

#[test]
fn cf_single_double_weeks_and_oracle() {
    let courses = cf_generate(&fixture("jw/cf-chengfang/single_double_weeks.html"));
    assert_eq!(2, courses.len());
    let pe = courses.iter().find(|c| c.name == "体育").unwrap();
    assert_eq!(
        (5, 6, 7, 1, 15, 1),
        (
            pe.day,
            pe.start_node,
            pe.end_node,
            pe.start_week,
            pe.end_week,
            pe.course_type
        )
    );
    let lab = courses.iter().find(|c| c.name == "程序设计实验").unwrap();
    assert_eq!(
        (2, 9, 10, 2, 16, 2),
        (
            lab.day,
            lab.start_node,
            lab.end_node,
            lab.start_week,
            lab.end_week,
            lab.course_type
        )
    );
    assert_expected(
        "jw/cf-chengfang/single_double_weeks.expected.json",
        &courses,
    );
}

#[test]
fn cf_multi_segment_weeks_three_node_blocks_and_oracle() {
    let courses = cf_generate(&fixture("jw/cf-chengfang/multi_segment_weeks.html"));
    assert_eq!(4, courses.len());
    let mut la: Vec<_> = courses.iter().filter(|c| c.name == "线性代数").collect();
    la.sort_by_key(|c| c.start_week);
    assert_eq!(2, la.len());
    assert_eq!(
        (1, 8, 0),
        (la[0].start_week, la[0].end_week, la[0].course_type)
    );
    assert_eq!(
        (10, 16, 0),
        (la[1].start_week, la[1].end_week, la[1].course_type)
    );
    let sz = courses.iter().find(|c| c.name == "思政课").unwrap();
    assert_eq!(
        (1, 5, 15, 11, 11),
        (
            sz.course_type,
            sz.start_week,
            sz.end_week,
            sz.start_node,
            sz.end_node
        )
    );
    let draw = courses.iter().find(|c| c.name == "工程制图").unwrap();
    assert_eq!((1, 3, 7), (draw.start_node, draw.end_node, draw.day));
    assert_expected(
        "jw/cf-chengfang/multi_segment_weeks.expected.json",
        &courses,
    );
}

#[test]
fn cf_escaped_quotes_multiline_and_oracle() {
    let courses = cf_generate(&fixture("jw/cf-chengfang/escaped_quotes_multiline.html"));
    assert_eq!(2, courses.len());
    let mao = courses
        .iter()
        .find(|c| c.name.contains("毛泽东思想"))
        .unwrap();
    assert_eq!(4, mao.day);
    assert_eq!("周老师 / 课程组", mao.teacher);
    assert!(mao.room.replace('"', "").contains("304"));
    let cpp = courses.iter().find(|c| c.name.contains("C++")).unwrap();
    assert_eq!(
        (9, 11, 2, 9),
        (cpp.start_node, cpp.end_node, cpp.start_week, cpp.end_week)
    );
    assert_expected(
        "jw/cf-chengfang/escaped_quotes_multiline.expected.json",
        &courses,
    );
}

#[test]
fn cf_empty_timetable_and_oracle() {
    let courses = cf_generate(&fixture("jw/cf-chengfang/empty_timetable.html"));
    assert!(courses.is_empty());
    assert_expected("jw/cf-chengfang/empty_timetable.expected.json", &courses);
}

#[test]
fn cf_login_page_no_kbxx_and_oracle() {
    let courses = cf_generate(&fixture("jw/cf-chengfang/login_page_no_kbxx.html"));
    assert!(courses.is_empty());
    assert_expected("jw/cf-chengfang/login_page_no_kbxx.expected.json", &courses);
}

#[test]
fn cf_missing_fields_and_oracle() {
    let courses = cf_generate(&fixture("jw/cf-chengfang/missing_fields.html"));
    assert_eq!(3, courses.len());
    assert!(courses.iter().all(|c| c.name != "缺周次"));
    assert!(courses
        .iter()
        .find(|c| c.name == "缺教室")
        .unwrap()
        .room
        .is_empty());
    assert!(courses
        .iter()
        .find(|c| c.name == "缺教师")
        .unwrap()
        .teacher
        .is_empty());
    assert_expected("jw/cf-chengfang/missing_fields.expected.json", &courses);
}

#[test]
fn cf_adversarial_authserver_login_is_empty() {
    assert!(cf_generate(&fixture("jw/adversarial/cf_qingguo_authserver_login.html")).is_empty());
}

#[test]
fn cf_extractor_keeps_semicolon_room_and_static_anchors() {
    let h1 = r#"<script>var kbxx = [{"kcmc":"A","teaxms":"t","jxcdmcs":"x;y","xq":"1","jcdm2":"1,2","zcs":"1,2"}];</script>"#;
    assert!(cf::extract_kbxx_json(h1).unwrap().ends_with(']'));
    assert_eq!(1, cf_generate(h1).len());
    assert_eq!(None, cf::extract_kbxx_json("<html>login</html>"));
    assert_eq!(100, cf_confidence(h1));
    assert_eq!(vec!["cf-course-schema"], cf_features(h1));
    assert_eq!(70, cf_confidence("<script>var kbxx=[];</script>"));
    assert_eq!(0, cf_confidence("<html></html>"));
}

#[test]
fn cf_week_int_list_merge_semantics() {
    use sleepy_jw::parsers::kingosoft::week_int_list_to_week_bean_list as merge;
    assert_eq!(vec![(1, 16, 0)], merge(&(1..=16).collect::<Vec<_>>()));
    let two: Vec<i32> = (1..=8).chain(10..=16).collect();
    assert_eq!(vec![(1, 8, 0), (10, 16, 0)], merge(&two));
    assert_eq!((5, 15, 1), merge(&[5, 7, 9, 11, 13, 15])[0]);
    assert_eq!((2, 16, 2), merge(&[2, 4, 6, 8, 10, 12, 14, 16])[0]);
    assert_eq!(vec![(11, 11, 0)], merge(&[11]));
    assert_eq!(vec![(1, 2, 0), (15, 16, 0)], merge(&[1, 2, 15, 16]));
}

#[test]
fn cf_registry_attempt_present_on_cross_fp_page() {
    let html = fixture("jw_fixtures/adversarial/cross-fp-parsers/cf_kbxx_into_newzf.html");
    let (_, attempts) = select_best(&html, None);
    assert_eq!(
        0,
        attempts
            .iter()
            .find(|a| a.parser_name == "JwNewZfParser")
            .unwrap()
            .course_count
    );
    assert!(attempts
        .iter()
        .any(|a| a.parser_name == "JwChengFangParser"));
}

// ─── JwCfNewParserTest ──────────────────────────────────

fn ntss_fixture() -> String {
    fixture("jw_fixtures/cf-new/ntss_mixed.synthetic.json")
}

#[test]
fn cf_new_parses_direct_periods_and_aggregates_full_bucket() {
    let courses = new_generate(&ntss_fixture()).unwrap();
    let math = courses.iter().find(|c| c.name == "高等数学").unwrap();
    assert_eq!(
        timed(
            jc("高等数学", "A101", "张老师", 1, 1, 2, 1, 3),
            0,
            "08:30",
            "10:10"
        ),
        *math
    );
}

#[test]
fn cf_new_infers_empty_nodes_from_periods_and_folds_weeks() {
    let courses = new_generate(&ntss_fixture()).unwrap();
    let mut os: Vec<_> = courses.iter().filter(|c| c.name == "操作系统").collect();
    os.sort_by_key(|c| c.start_week);
    assert_eq!(2, os.len());
    assert_eq!(
        (2, 1, 2, 1, 3, 0),
        (
            os[0].day,
            os[0].start_node,
            os[0].end_node,
            os[0].start_week,
            os[0].end_week,
            os[0].course_type
        )
    );
    assert_eq!(
        (5, 5, 0),
        (os[1].start_week, os[1].end_week, os[1].course_type)
    );
}

#[test]
fn cf_new_empty_zc_falls_back_to_bucket_week() {
    let courses = new_generate(&ntss_fixture()).unwrap();
    let row = courses.iter().find(|c| c.name == "逐周回退").unwrap();
    assert_eq!(
        (4, 4, 5, 4),
        (row.start_week, row.end_week, row.day, row.start_node)
    );
}

#[test]
fn cf_new_no_room_marker_and_malformed_rows() {
    let courses = new_generate(&ntss_fixture()).unwrap();
    assert_eq!(
        "不用场地",
        courses.iter().find(|c| c.name == "体育").unwrap().room
    );
    assert!(courses
        .iter()
        .all(|c| !["", "非法星期", "无时间映射"].contains(&c.name.as_str())));
}

#[test]
fn cf_new_invalid_source_and_missing_weeks_are_empty() {
    assert!(new_generate("not json").unwrap().is_empty());
    assert!(new_generate("{}").unwrap().is_empty());
}

#[test]
fn cf_new_confidence_and_features_require_envelope() {
    let src = ntss_fixture();
    assert_eq!(100, new_confidence(&src));
    for f in ["sleepyCfNtss", "weeks", "字段=kcmc", "字段=ps/pe"] {
        assert!(new_features(&src).contains(&f.to_string()), "{f}");
    }
    assert_eq!(0, new_confidence("{\"weeks\":[]}"));
    assert!(new_features("{\"weeks\":[]}").is_empty());
}

#[test]
fn cf_new_parse_week_list_forms() {
    assert_eq!(vec![3], cf_new::parse_week_list("3"));
    assert_eq!(vec![1, 2, 3], cf_new::parse_week_list("1-3"));
    assert_eq!(
        vec![1, 2, 4, 6, 7],
        cf_new::parse_week_list("1-2,4,bad,6~7")
    );
    assert!(cf_new::parse_week_list("3-1,0,-2").is_empty());
}

// ─── JwCfOccurrenceTest ─────────────────────────────────

fn assert_routes_cf(ty: &str, source: &str, expected: &[Course]) {
    let direct = if ty == "cf" {
        cf_generate(source)
    } else {
        new_generate(source).unwrap_or_default()
    };
    assert_eq!(expected, direct.as_slice(), "direct");
    assert_eq!(
        expected,
        select_best(source, Some(ty)).0.as_slice(),
        "declared"
    );
}

#[test]
fn cf_sparse_unordered_sections_and_repeated_weeks_keep_holes() {
    let source = r#"<script>var kbxx = [{"kcmc":"实验","xq":"7","jcdm2":"06,01,02,06","zcs":"5,1,3,3,9","teaxms":"张/李","jxcdmcs":"A;B"}];</script>"#;
    assert_routes_cf(
        "cf",
        source,
        &[
            {
                let mut c = jc("实验", "A;B", "张/李", 7, 1, 2, 1, 5);
                c.course_type = 1;
                c
            },
            jc("实验", "A;B", "张/李", 7, 1, 2, 9, 9),
            {
                let mut c = jc("实验", "A;B", "张/李", 7, 6, 6, 1, 5);
                c.course_type = 1;
                c
            },
            jc("实验", "A;B", "张/李", 7, 6, 6, 9, 9),
        ],
    );
}

#[test]
fn cf_invalid_explicit_coordinates_are_not_clamped() {
    for (day, nodes, weeks) in [
        ("0", "1", "1"),
        ("8", "1", "1"),
        ("1", "0", "1"),
        ("1", "-1,2", "1"),
        ("1", "1,x", "1"),
        ("1", "1", "0,1"),
        ("1", "1", "-1"),
        ("1", "1", "1,x"),
    ] {
        let source = format!(
            r#"<script>var kbxx = [{{"kcmc":"错误课","xq":"{day}","jcdm2":"{nodes}","zcs":"{weeks}"}}];</script>"#
        );
        assert_routes_cf("cf", &source, &[]);
    }
}

fn escape_attribute(raw: &str) -> String {
    raw.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn tooltip(name: &str, day: &str, nodes: &str, weeks: &str, teacher: &str, room: &str) -> String {
    let tip = format!("<h3>上课任务[123]</h3><table><tr><th>课程：</th><td>[C001]{name}</td></tr><tr><th>星期：</th><td>{day}</td></tr><tr><th>节次：</th><td>{nodes}</td></tr><tr><th>上课周次：</th><td>{weeks}</td></tr><tr><th>教学场地：</th><td>{room}</td></tr><tr><th>授课教师：</th><td>{teacher}</td></tr></table>");
    format!(
        "<span lay-tips=\"{}\">课表块</span>",
        escape_attribute(&tip)
    )
}

#[test]
fn cf_new_lay_tips_keep_local_parity_and_separate_blocks() {
    let source = tooltip(
        "实验",
        "3",
        "第3-5节",
        "第1-7单周,第10-12双周",
        "张老师",
        "A & B",
    ) + &tooltip("讨论", "5", "第8节", "第3周,第9周", "李老师", "线上");
    let mut first = jc("实验", "A & B", "张老师", 3, 3, 5, 1, 7);
    first.course_type = 1;
    let mut second = jc("实验", "A & B", "张老师", 3, 3, 5, 10, 12);
    second.course_type = 2;
    let expected = vec![
        first,
        second,
        jc("讨论", "线上", "李老师", 5, 8, 8, 3, 3),
        jc("讨论", "线上", "李老师", 5, 8, 8, 9, 9),
    ];
    assert_routes_cf("cf_new", &source, &expected);
    assert_eq!(expected, select_best(&source, None).0);
}

#[test]
fn cf_new_incomplete_tooltip_never_manufactures_coordinates() {
    let sources = vec![
        tooltip("错误", "0", "第3-5节", "第1-7单周", "张老师", "A"),
        tooltip("错误", "3", "", "第1-7单周", "张老师", "A"),
        tooltip("错误", "3", "第5-3节", "第1-7单周", "张老师", "A"),
        tooltip("错误", "3", "第3-5节", "", "张老师", "A"),
        tooltip("错误", "3", "第3-5节", "第0-4周", "张老师", "A"),
        tooltip("错误", "3", "第3-5节", "第1-3周,garbage", "张老师", "A"),
        tooltip("错误", "3", "第3-5节", "第1-7单周", "张老师", "A")
            .replace("&lt;th&gt;星期：&lt;/th&gt;", ""),
    ];
    for source in sources {
        assert_routes_cf("cf_new", &source, &[]);
    }
}

#[test]
fn cf_new_parenthesized_week_parity_stays_local() {
    for weeks in [
        "第1-7周(单周),第10-12周(双周)",
        "第1-7周（单周），第10-12周（双周）",
    ] {
        let source = tooltip("实验", "3", "第3-5节", weeks, "张老师", "A & B");
        let mut first = jc("实验", "A & B", "张老师", 3, 3, 5, 1, 7);
        first.course_type = 1;
        let mut second = jc("实验", "A & B", "张老师", 3, 3, 5, 10, 12);
        second.course_type = 2;
        assert_routes_cf("cf_new", &source, &[first, second]);
    }
}

// ─── JwCfNtssOccurrenceTest ─────────────────────────────

fn ntss_row(overrides: &[(&str, &str)]) -> serde_json::Value {
    let mut row = serde_json::json!({"kcmc":"实验","teaxms":"张/李","jxcdmc":"A & B","xq":"3","ps":"01","pe":"02","zc":"1,3,5"});
    for (key, value) in overrides {
        row[*key] = serde_json::Value::String((*value).to_string());
    }
    row
}

fn ntss_source(rows: Vec<serde_json::Value>, periods: serde_json::Value, bucket: i32) -> String {
    serde_json::json!({
        "sleepyCfNtss": true,
        "periods": periods,
        "weeks": [{"week": bucket, "rows": rows}]
    })
    .to_string()
}

#[test]
fn ntss_different_actual_time_ranges_stay_separate() {
    let source = ntss_source(
        vec![
            ntss_row(&[("qssj", "8:30:00"), ("jssj", "10:10:00")]),
            ntss_row(&[("qssj", "09:00"), ("jssj", "10:40"), ("zc", "2,4")]),
            ntss_row(&[("qssj", "8:30:00"), ("jssj", "10:10:00")]),
        ],
        serde_json::json!([]),
        0,
    );
    let mut odd = timed(
        jc("实验", "A & B", "张/李", 3, 1, 2, 1, 5),
        1,
        "08:30",
        "10:10",
    );
    odd.course_type = 1;
    let mut even = timed(
        jc("实验", "A & B", "张/李", 3, 1, 2, 2, 4),
        2,
        "09:00",
        "10:40",
    );
    even.course_type = 2;
    assert_eq!(
        vec![odd.clone(), even.clone()],
        new_generate(&source).unwrap()
    );
    assert_eq!(vec![odd, even], select_best(&source, Some("cf_new")).0);
}

#[test]
fn ntss_invalid_explicit_coordinates_never_hidden() {
    let invalid = [
        ("xq", "0"),
        ("xq", "8"),
        ("ps", "0"),
        ("ps", "-1"),
        ("ps", "bad"),
        ("pe", "0"),
        ("pe", "bad"),
        ("zc", "0"),
        ("zc", "bad"),
        ("zc", "1,bad"),
        ("zc", "3-1"),
        ("zc", "1,0"),
        ("zc", "1-2147483647"),
        ("qssj", "25:00"),
        ("jssj", "08:20"),
        ("jssj", "10:70"),
    ];
    for field in invalid {
        let row = ntss_row(&[("qssj", "08:30"), ("jssj", "10:10"), field]);
        let source = ntss_source(vec![row], serde_json::json!([]), 4);
        assert_routes_cf("cf_new", &source, &[]);
    }
    assert_routes_cf(
        "cf_new",
        &ntss_source(
            vec![ntss_row(&[("ps", "4"), ("pe", "2")])],
            serde_json::json!([]),
            0,
        ),
        &[],
    );
}

#[test]
fn ntss_missing_end_node_cannot_be_replaced_by_start() {
    assert_routes_cf(
        "cf_new",
        &ntss_source(vec![ntss_row(&[("pe", "")])], serde_json::json!([]), 0),
        &[],
    );
}

#[test]
fn ntss_time_inference_requires_unique_mapping() {
    let anchors = vec![
        ntss_row(&[
            ("qssj", "08:30"),
            ("jssj", "10:10"),
            ("ps", "1"),
            ("pe", "2"),
        ]),
        ntss_row(&[
            ("qssj", "08:30"),
            ("jssj", "10:10"),
            ("ps", "3"),
            ("pe", "4"),
        ]),
    ];
    let inferred = ntss_row(&[
        ("kcmc", "歧义课程"),
        ("qssj", "08:30"),
        ("jssj", "10:10"),
        ("ps", ""),
        ("pe", ""),
    ]);
    let mut rows = anchors.clone();
    rows.push(inferred.clone());
    assert!(new_generate(&ntss_source(rows, serde_json::json!([]), 0))
        .unwrap()
        .iter()
        .all(|c| c.name != "歧义课程"));
    let periods = serde_json::json!([{"node":3,"start":"08:30","end":"09:15"},{"node":4,"start":"09:25","end":"10:10"}]);
    let source = ntss_source(vec![anchors[0].clone(), inferred], periods, 0);
    assert!(new_generate(&source)
        .unwrap()
        .iter()
        .all(|c| c.name != "歧义课程"));
}

#[test]
fn ntss_unique_clock_mapping_infers_nodes_and_keeps_clock() {
    let anchor = ntss_row(&[("qssj", "08:30"), ("jssj", "10:10")]);
    let inferred = ntss_row(&[
        ("kcmc", "推导课程"),
        ("qssj", "08:30:00"),
        ("jssj", "10:10:00"),
        ("ps", ""),
        ("pe", ""),
        ("zc", ""),
    ]);
    let parsed = new_generate(&ntss_source(
        vec![anchor, inferred],
        serde_json::json!([]),
        7,
    ))
    .unwrap();
    assert_eq!(
        timed(
            jc("推导课程", "A & B", "张/李", 3, 1, 2, 7, 7),
            0,
            "08:30",
            "10:10"
        ),
        *parsed.iter().find(|c| c.name == "推导课程").unwrap()
    );
}

// ─── JwCfNewCollectorIntegrityTest ──────────────────────

fn envelope() -> serde_json::Value {
    serde_json::json!({
        "sleepyCfNtss": true,
        "requestedWeeks": [1,25],
        "weeks": [
            {"week":1,"rows":[{"kcmc":"实验","teaxms":"张","jxcdmc":"A","xq":"3","ps":"1","pe":"2","zc":"1"}]},
            {"week":25,"rows":[]}
        ]
    })
}

#[test]
fn collector_all_declared_weeks_required_including_empty_final() {
    let mut complete = envelope();
    assert_eq!(
        vec![jc("实验", "A", "张", 3, 1, 2, 1, 1)],
        new_generate(&complete.to_string()).unwrap()
    );
    complete["weeks"].as_array_mut().unwrap().remove(1);
    assert!(new_generate(&complete.to_string()).is_err());
}

#[test]
fn collector_malformed_duplicate_unexpected_and_missing_buckets_reject() {
    let mut invalid = Vec::new();
    let mut v = envelope();
    v["weeks"][1]["week"] = serde_json::json!(1);
    invalid.push(v);
    let mut v = envelope();
    v["weeks"][1]["week"] = serde_json::json!(24);
    invalid.push(v);
    let mut v = envelope();
    v["weeks"][1]["week"] = serde_json::json!(25.5);
    invalid.push(v);
    let mut v = envelope();
    v["weeks"][1].as_object_mut().unwrap().remove("rows");
    invalid.push(v);
    let mut v = envelope();
    v["weeks"][1]["rows"] = serde_json::json!({});
    invalid.push(v);
    let mut v = envelope();
    v["requestedWeeks"] = serde_json::json!([1, 1, 25]);
    invalid.push(v);
    let mut v = envelope();
    v["requestedWeeks"] = serde_json::json!([1, 25.5]);
    invalid.push(v);
    let mut v = envelope();
    v["requestedWeeks"] = serde_json::json!([1, 367]);
    invalid.push(v);
    for source in invalid {
        let text = source.to_string();
        assert!(new_generate(&text).is_err(), "{text}");
        assert!(select_best(&text, Some("cf_new")).0.is_empty(), "{text}");
    }
}
// ─── fix1 F2: 字符串 optInt 走 org.json stringToInt(消费 calendar 单点) ──

/// 周桶 week 为 "1.0" 字符串: 基线 stringToInt 先 Integer.parseInt 失败
/// 再 Double.parseDouble 截断得 1, 行无 zc 落周 1; "1e1" 同理落周 10。
#[test]
fn string_bucket_week_uses_java_double_truncation() {
    for (week, expected_week) in [("1.0", 1), ("1e1", 10), ("1d", 1)] {
        let row = serde_json::json!({"kcmc":"离散","teaxms":"王","jxcdmc":"B2","xq":"2","ps":"3","pe":"4","zc":""});
        let source = serde_json::json!({
            "sleepyCfNtss": true,
            "weeks": [{"week": week, "rows": [row]}]
        })
        .to_string();
        let courses = new_generate(&source).unwrap();
        assert_eq!(1, courses.len(), "week={week}");
        assert_eq!(
            (expected_week, expected_week),
            (courses[0].start_week, courses[0].end_week),
            "week={week}"
        );
        assert_eq!(
            ("离散", "B2", "王", 2, 3, 4),
            (
                courses[0].name.as_str(),
                courses[0].room.as_str(),
                courses[0].teacher.as_str(),
                courses[0].day,
                courses[0].start_node,
                courses[0].end_node
            ),
            "week={week}"
        );
    }
}

/// periods node 为 "1.0" 字符串: 基线建起时间到节点唯一映射,
/// 空 ps/pe 行反推成功; 纯整数解析会把 node=0 丢弃致课程丢失。
#[test]
fn string_period_node_builds_unique_time_mapping() {
    for node in ["1.0", "1e0", "1d"] {
        let periods = serde_json::json!([{"node": node, "start": "08:00", "end": "08:45"}]);
        let row = serde_json::json!({"kcmc":"讲座","teaxms":"","jxcdmc":"","xq":"1","ps":"","pe":"","zc":"1","qssj":"08:00","jssj":"08:45"});
        let source = serde_json::json!({"sleepyCfNtss": true, "periods": periods, "weeks": [{"week": 1, "rows": [row]}]}).to_string();
        let courses = new_generate(&source).unwrap();
        assert_eq!(1, courses.len(), "node={node}");
        assert_eq!(
            (1, 1),
            (courses[0].start_node, courses[0].end_node),
            "node={node}"
        );
    }
}
