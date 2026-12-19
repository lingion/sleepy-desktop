//! jw-5 长尾小校 AhmuGdeiJlu 组: JwAhmuParser.kt(26 行)/JwGdeiParser.kt(43 行)/
//! JwJluPostParser.kt(28 行)(b356e2349)直译回归。
//! 基线 JwAhmuGdeiJluOccurrenceTest.kt 10 例 + JwAhmuNodeBoundsTest.kt 5 例逐字搬入。
//! parseHtmlStatic 属宿主层不在本批接缝(与既有批同口径), parser_for/select_best/
//! draft 三锁; allCandidates(source) 断言对位 candidate_types()(TYPE_PRIORITY.keys
//! 与页面无关, ahmu/gdei/jlu_post 均不在其中)。
//! NodeBounds 直构造断言对位 run_factory("ahmu")。

use sleepy_jw::course::Course;
use sleepy_jw::draft::{JwImportDraftCodec, JwImportDraftSnapshot};
use sleepy_jw::registry::{candidate_types, parser_for, run_factory, select_best};

fn occurrences(rows: &[Course]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for r in rows {
        for week in r.start_week..=r.end_week {
            if r.course_type != 0 && week % 2 != r.course_type % 2 {
                continue;
            }
            for node in r.start_node..=r.end_node {
                out.push(format!(
                    "{}|{}|{}|{}|{node}|{week}",
                    r.name, r.teacher, r.room, r.day
                ));
            }
        }
    }
    out.sort();
    out
}

fn verify(ty: &str, source: &str, expected: &[&str]) {
    let mut want: Vec<String> = expected.iter().map(|s| s.to_string()).collect();
    want.sort();
    let out = parser_for(ty, source).unwrap();
    assert_eq!(want, occurrences(&out.courses), "parserFor {ty}");
    assert_eq!(
        want,
        occurrences(&select_best(source, Some(ty)).0),
        "selectBest {ty}"
    );
    // parseHtmlStatic 宿主层记档; draft 编解码往返锁。
    let snapshot = JwImportDraftSnapshot {
        school: sleepy_jw::catalog::School {
            sort_key: "T".into(),
            name: "长尾协议回归".into(),
            ty: Some(ty.into()),
            ..Default::default()
        },
        courses: out.courses.clone(),
        ..Default::default()
    };
    assert_eq!(
        out.courses,
        JwImportDraftCodec::from_json(&JwImportDraftCodec::to_json(&snapshot))
            .unwrap()
            .courses
    );
    assert!(!candidate_types().contains(&ty), "allCandidates 不含 {ty}");
}

fn ahmu(
    name: Option<&str>,
    teacher: Option<&str>,
    room: &str,
    day: i32,
    first: i32,
    length: i32,
    from: i32,
    to: i32,
) -> String {
    let name = name
        .map(|s| format!("\"{s}\""))
        .unwrap_or_else(|| "null".into());
    let teacher = teacher
        .map(|s| format!("\"{s}\""))
        .unwrap_or_else(|| "null".into());
    format!(
        "{{\"kcmc\":{name},\"xm\":{teacher},\"jsmc\":\"{room}\",\"xqj\":{day},\"sjd\":{first},\"skcd\":{length},\"qsz\":{from},\"jsz\":{to}}}"
    )
}

#[test]
fn ahmu_preserves_entire_week_ranges_repeated_meetings_and_trailing_null_record() {
    let source = format!(
        "[{},{},{},{}]",
        ahmu(Some("课程甲"), Some("张"), "A", 1, 3, 2, 1, 3),
        ahmu(Some("课程甲"), Some("张"), "A", 1, 3, 2, 7, 9),
        ahmu(Some("课程甲"), Some("李"), "B", 7, 11, 3, 4, 4),
        ahmu(None, None, "", 0, 0, 0, 0, 0),
    );
    let mut want: Vec<String> = Vec::new();
    for week in [1, 2, 3, 7, 8, 9] {
        for node in [3, 4] {
            want.push(format!("课程甲|张|A|1|{node}|{week}"));
        }
    }
    for node in [11, 12, 13] {
        want.push(format!("课程甲|李|B|7|{node}|4"));
    }
    let refs: Vec<&str> = want.iter().map(String::as_str).collect();
    verify("ahmu", &source, &refs);
}

#[test]
fn ahmu_does_not_truncate_fractions_clamp_coordinates_or_overflow_length() {
    let fraction =
        ahmu(Some("小数"), Some("T"), "A", 1, 1, 2, 1, 2).replace("\"qsz\":1,", "\"qsz\":1.5,");
    let source = format!(
        "[{},{},{},{},{}]",
        fraction,
        ahmu(Some("反周"), Some("T"), "A", 1, 1, 2, 4, 2),
        ahmu(Some("坏日"), Some("T"), "A", 0, 1, 2, 1, 2),
        ahmu(Some("溢出"), Some("T"), "A", 1, 1, 2147483647, 1, 2),
        ahmu(Some("好课"), None, "B", 3, 5, 1, 9, 9),
    );
    verify("ahmu", &source, &["好课||B|3|5|9"]);
}

#[test]
fn ahmu_explicit_high_periods_survive_declared_registry_and_import_paths() {
    let source = format!(
        "[{},{}]",
        ahmu(Some("集中实践"), Some("张"), "实训楼", 3, 30, 3, 2, 3),
        ahmu(Some("晚课"), Some("李"), "实验楼", 7, 31, 1, 6, 6),
    );
    let mut want: Vec<String> = Vec::new();
    for week in 2..=3 {
        for node in 30..=32 {
            want.push(format!("集中实践|张|实训楼|3|{node}|{week}"));
        }
    }
    want.push("晚课|李|实验楼|7|31|6".into());
    let refs: Vec<&str> = want.iter().map(String::as_str).collect();
    verify("ahmu", &source, &refs);
}

fn gdei(name: &str, week: &str, node: Option<&str>, room: &str, teacher: &str) -> String {
    let node = node
        .map(|s| format!("<span>{s}</span>"))
        .unwrap_or_default();
    format!(
        "<div><div>{name}</div><div><span>{week}</span>{node}</div><div>未用</div><div>{room}</div><div>{teacher}</div></div>"
    )
}

#[test]
fn gdei_node_override_is_local_to_each_course_and_room_suffix_is_independent() {
    let html = format!(
        "<table><tbody><tr><td>第1-2节(上午)</td><td>{}{}</td><td>{}</td></tr></tbody></table>",
        gdei(
            "课甲",
            "第1-5单周;第8-10双周",
            Some("第5,7节"),
            "实验楼(A座)(40人)",
            "张"
        ),
        gdei("课乙", "第12周", None, "主楼(30人)", "李"),
        gdei("课丙", "第6周", None, "工坊", "王"),
    );
    let mut want: Vec<String> = Vec::new();
    for week in [1, 3, 5, 8, 10] {
        for node in [5, 7] {
            want.push(format!("课甲|张|实验楼(A座)|1|{node}|{week}"));
        }
    }
    for node in [1, 2] {
        want.push(format!("课乙|李|主楼|1|{node}|12"));
    }
    for node in [1, 2] {
        want.push(format!("课丙|王|工坊|2|{node}|6"));
    }
    let refs: Vec<&str> = want.iter().map(String::as_str).collect();
    verify("gdei", &html, &refs);
}

#[test]
fn gdei_malformed_overrides_cannot_fall_back_to_previous_or_row_periods() {
    let html = format!(
        "<table><tbody><tr><td>第3-4节</td><td>{}{}{}</td></tr></tbody></table>",
        gdei("坏节", "第1-4周", Some("第-1-2节"), "A", "张"),
        gdei("坏周", "第1-4周;待定", None, "B", "李"),
        gdei("好课", "第9周", None, "C", "王"),
    );
    verify("gdei", &html, &["好课|王|C|1|3|9", "好课|王|C|1|4|9"]);
}

fn jlu_row(name: &str, teacher: Option<&str>, schedule: Option<&str>) -> String {
    let teacher = teacher
        .map(|s| format!("\"{s}\""))
        .unwrap_or_else(|| "null".into());
    let schedule = schedule
        .map(|s| format!("\"{s}\""))
        .unwrap_or_else(|| "null".into());
    format!("{{\"KCMC\":\"{name}\",\"RKJS\":{teacher},\"PKSJDD\":{schedule}}}")
}

fn jlu(rows: &[String]) -> String {
    format!(
        "{{\"datas\":{{\"xsjxrwcx\":{{\"rows\":[{}]}}}}}}",
        rows.join(",")
    )
}

#[test]
fn jlu_multiple_schedules_preserve_distinct_rooms_parity_and_single_weeks() {
    let source = jlu(&[
        jlu_row(
            "课程甲",
            Some("张"),
            Some("[1-5单周,8-10双周 星期一 1-2节]A楼;[12周 星期日 9节]B楼"),
        ),
        jlu_row("课程甲", Some("李"), Some("[6周 星期三 5-6节]C楼")),
        jlu_row("无安排", None, None),
    ]);
    let mut want: Vec<String> = Vec::new();
    for week in [1, 3, 5, 8, 10] {
        for node in [1, 2] {
            want.push(format!("课程甲|张|A楼|1|{node}|{week}"));
        }
    }
    want.push("课程甲|张|B楼|7|9|12".into());
    for node in [5, 6] {
        want.push(format!("课程甲|李|C楼|3|{node}|6"));
    }
    let refs: Vec<&str> = want.iter().map(String::as_str).collect();
    verify("jlu_post", &source, &refs);
}

#[test]
fn jlu_invalid_text_and_signed_numbers_cannot_be_partially_matched_as_valid_ranges() {
    let source = jlu(&[
        jlu_row("坏课", Some("张"), Some("[-1-4周 星期一 1-2节]A;[1-4周,待定 星期一 1-2节]B;[1-4周 星期一 -1-2节]C;[4-1周 星期一 1-2节]D")),
        jlu_row("好课", None, Some("[9周 星期七 3节]")),
    ]);
    verify("jlu_post", &source, &["好课|||7|3|9"]);
}

#[test]
fn jlu_production_collector_feeds_exact_fields_to_parser_and_draft() {
    let path = format!(
        "{}/../../tests/fixtures/android/jw/fixtures/school-api/jlu-offline-envelope.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let source = std::fs::read_to_string(&path).unwrap();
    let mut want: Vec<String> = Vec::new();
    for week in 1..=3 {
        for node in [5, 6] {
            want.push(format!("研究方法|张|研教楼|3|{node}|{week}"));
        }
    }
    let refs: Vec<&str> = want.iter().map(String::as_str).collect();
    verify("jlu_post", &source, &refs);
}

#[test]
fn jlu_bracket_variants_keep_independent_week_and_node_lists() {
    for text in ["1-3周 星期一[1,3节]A", "[1-3周] 星期一 [1,3节]A"] {
        let source = jlu(&[jlu_row("课程", Some("张"), Some(text))]);
        let mut want: Vec<String> = Vec::new();
        for week in 1..=3 {
            for node in [1, 3] {
                want.push(format!("课程|张|A|1|{node}|{week}"));
            }
        }
        let refs: Vec<&str> = want.iter().map(String::as_str).collect();
        verify("jlu_post", &source, &refs);
    }
}

#[test]
fn declared_catalog_routes_replace_only_existing_registration_placeholders() {
    let schools =
        sleepy_jw::catalog::parse_schools_json(include_str!("../assets/schools.json")).unwrap();
    let expected = [
        ("上海出版印刷高等专科学校", "aic"),
        ("广东女子职业技术学院", "aic"),
        ("成都职业技术学院", "aic"),
        ("湖北城市建设职业技术学院", "aic"),
        ("湖北生物科技职业学院", "aic"),
        ("湘潭医卫职业技术学院", "aic"),
        ("赣州师范高等专科学校", "aic"),
        ("辽宁职业学院", "aic"),
        ("恩施职业技术学院", "hbmzu"),
        ("南京艺术学院", "nua"),
        ("广东省外语艺术职业学院", "gdei"),
        ("广东第二师范学院", "gdei"),
        ("广西信息职业技术学院", "gdei"),
        ("江西应用科技学院", "gdei"),
        ("泸州医疗器械职业学院", "gdei"),
        ("吉林大学新研究生管理系统2022 - 研究生", "jlu_post"),
    ];
    for (name, ty) in expected {
        let matches: Vec<_> = schools.iter().filter(|s| s.name == name).collect();
        assert_eq!(1, matches.len(), "{name}");
        assert_eq!(Some(ty.to_string()), matches[0].ty, "{name}");
        assert!(matches[0].is_unverified(), "{name}");
    }
    let ahxx: Vec<_> = schools
        .iter()
        .filter(|s| s.name == "安徽信息工程学院")
        .collect();
    assert_eq!(1, ahxx.len());
    assert_eq!(Some("zf_new".to_string()), ahxx[0].ty);
    let hust: Vec<_> = schools
        .iter()
        .filter(|s| s.name == "华中科技大学")
        .collect();
    assert_eq!(1, hust.len());
    assert_eq!(Some("sg_asset".to_string()), hust[0].ty);
}

fn bounds_row(name: &str, first: i32, length: i32) -> String {
    format!(
        "{{\"kcmc\":\"{name}\",\"xm\":\"张老师\",\"jsmc\":\"实验楼\",\"xqj\":3,\"sjd\":{first},\"skcd\":{length},\"qsz\":2,\"jsz\":3}}"
    )
}

fn bounds_parse(rows: &[String]) -> Vec<Course> {
    run_factory("ahmu", &format!("[{}]", rows.join(","))).courses
}

fn bounds_course(name: &str, first: i32, last: i32) -> Course {
    Course::new(name, "实验楼", "张老师", 3, first, last, 2, 3)
}

#[test]
fn explicit_node_after_thirty_is_preserved() {
    assert_eq!(
        vec![bounds_course("晚课", 31, 32)],
        bounds_parse(&[bounds_row("晚课", 31, 2)])
    );
}

#[test]
fn block_crossing_thirty_keeps_every_declared_node() {
    assert_eq!(
        vec![bounds_course("实验", 30, 32)],
        bounds_parse(&[bounds_row("实验", 30, 3)])
    );
}

#[test]
fn length_after_thirty_is_a_length_and_is_not_clamped() {
    assert_eq!(
        vec![bounds_course("集中实践", 2, 32)],
        bounds_parse(&[bounds_row("集中实践", 2, 31)])
    );
}

#[test]
fn nonpositive_fractional_and_overflowing_nodes_cannot_create_courses() {
    let fractional = bounds_row("小数", 1, 2).replace("\"sjd\":1,", "\"sjd\":1.5,");
    let fractional_length = bounds_row("小数长度", 1, 2).replace("\"skcd\":2,", "\"skcd\":2.5,");
    let rows = vec![
        bounds_row("负节次", -1, 2),
        bounds_row("零长度", 1, 0),
        bounds_row("负长度", 1, -1),
        fractional,
        fractional_length,
        bounds_row("溢出起点", 2147483647, 2),
        bounds_row("溢出长度", 1, 2147483647),
        bounds_row("正常", 5, 2),
    ];
    assert_eq!(vec![bounds_course("正常", 5, 6)], bounds_parse(&rows));
}

#[test]
fn explicit_resource_boundary_is_accepted_but_excessive_expansion_is_rejected() {
    let rows = vec![
        bounds_row("边界", 366, 1),
        bounds_row("超界起点", 367, 1),
        bounds_row("超界终点", 366, 2),
        bounds_row("超界长度", 1, 367),
    ];
    assert_eq!(vec![bounds_course("边界", 366, 366)], bounds_parse(&rows));
}
