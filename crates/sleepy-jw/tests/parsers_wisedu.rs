//! JwWiseduParserTest(5) + JwWhutParserTest(10) + JwWhutExplicitPeriodTest(4)
//! + JwWhutCollectorIntegrityTest(2) + WHUT Occurrence(2) + NUIT 直译。
//!   HUST/AIC 邻接测试归他人协议键, parseHtmlStatic/JwImportDraftCodec 归宿主批,
//!   WHUT schools.json 登录入口归 catalog 批; 报告记档。

use std::collections::BTreeSet;

use serde_json::Value;
use sleepy_jw::course::Course;
use sleepy_jw::parsers::{nuit, whut, wisedu};
use sleepy_jw::registry::{parser_for, select_best};

fn fixture(path: &str) -> String {
    let full = format!(
        "{}/../../tests/fixtures/android/{path}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&full).unwrap_or_else(|e| panic!("fixture {full}: {e}"))
}

fn wc(
    name: &str,
    room: &str,
    teacher: &str,
    day: i32,
    sn: i32,
    en: i32,
    sw: i32,
    ew: i32,
    ty: i32,
) -> Course {
    let mut course = Course::new(name, room, teacher, day, sn, en, sw, ew);
    course.course_type = ty;
    course
}

// ══ JwWiseduParserTest ══

#[test]
fn parses_real_heu_schedule_total_count() {
    assert_eq!(46, wisedu::generate(&fixture("xskcb_heu.json")).len());
}

#[test]
fn single_week_compression_shape_and_policy() {
    let courses = wisedu::generate(&fixture("xskcb_heu.json"));
    let odd: Vec<_> = courses.iter().filter(|c| c.course_type == 1).collect();
    assert_eq!(1, odd.len());
    assert_eq!("形势与政策", odd[0].name);
    assert_eq!(
        (11, 17, 1),
        (odd[0].start_week, odd[0].end_week, odd[0].course_type)
    );
}

#[test]
fn field_mapping_physical_education_two() {
    let courses = wisedu::generate(&fixture("xskcb_heu.json"));
    let pe = courses
        .iter()
        .find(|c| c.name == "体育（二）")
        .expect("体育（二）");
    assert_eq!(
        ("篮球训练馆", "鲍伟"),
        (pe.room.as_str(), pe.teacher.as_str())
    );
    assert_eq!(
        (4, 3, 4, 2, 17, 0),
        (
            pe.day,
            pe.start_node,
            pe.end_node,
            pe.start_week,
            pe.end_week,
            pe.course_type
        )
    );
}

#[test]
fn multi_segment_split_circuit_and_electronics_one() {
    let courses = wisedu::generate(&fixture("xskcb_heu.json"));
    let ranges: BTreeSet<(i32, i32)> = courses
        .iter()
        .filter(|c| c.name == "电路与电子I" && c.day == 1)
        .map(|c| (c.start_week, c.end_week))
        .collect();
    for range in [(2, 5), (7, 9), (11, 14)] {
        assert!(ranges.contains(&range), "{range:?}");
    }
}

#[test]
fn empty_and_malformed_input_graceful() {
    assert!(wisedu::generate("").is_empty());
    assert!(wisedu::generate("not json").is_empty());
    assert!(wisedu::generate(r#"{"code":"0","datas":{}}"#).is_empty());
}

// ══ JwWhutParserTest ══

const WHUT_ROWS: &str = r#"{
  "datas": {
    "cxxskcb": {
      "rows": [
        {"KCM": "高等数学", "SKJS": "张教授", "JASMC": "南湖教1-101",
         "SKXQ": "1", "KSJC": "1", "JSJC": "2", "SKZC": "1111111111111111"},
        {"KCM": "大学英语", "SKJS": "李老师/王老师", "JASMC": "鉴湖教2-203",
         "SKXQ": "3", "KSJC": "8", "JSJC": "9", "SKZC": "0101010101010101"},
        {"KCM": "数据结构", "SKJS": "赵老师", "JASMC": "马房山教4-302",
         "SKXQ": "5", "KSJC": "14", "JSJC": "15", "SKZC": "0011111111111100"}
      ]
    }
  }
}"#;

#[test]
fn parses_whut_cxxskcb_rows_path() {
    assert_eq!(3, whut::generate(WHUT_ROWS).len());
}

#[test]
fn section_dm_mapped_to_physical_nodes_morning_direct() {
    let courses = whut::generate(WHUT_ROWS);
    let math = courses
        .iter()
        .find(|c| c.name == "高等数学")
        .expect("高等数学");
    assert_eq!((1, 2), (math.start_node, math.end_node));
}

#[test]
fn section_dm_mapped_to_physical_nodes_afternoon_offset() {
    let courses = whut::generate(WHUT_ROWS);
    let eng = courses
        .iter()
        .find(|c| c.name == "大学英语")
        .expect("大学英语");
    assert_eq!((6, 7), (eng.start_node, eng.end_node));
}

#[test]
fn section_dm_mapped_to_physical_nodes_evening_offset() {
    let courses = whut::generate(WHUT_ROWS);
    let ds = courses
        .iter()
        .find(|c| c.name == "数据结构")
        .expect("数据结构");
    assert_eq!((11, 12), (ds.start_node, ds.end_node));
}

#[test]
fn skzc_bitmap_keeps_parity_even_weeks_course() {
    let courses = whut::generate(WHUT_ROWS);
    let eng = courses
        .iter()
        .find(|c| c.name == "大学英语")
        .expect("大学英语");
    assert_eq!((2, 2, 16), (eng.course_type, eng.start_week, eng.end_week));
}

#[test]
fn multi_teacher_slash_separator_kept_whole() {
    let courses = whut::generate(WHUT_ROWS);
    assert_eq!(
        "李老师/王老师",
        courses
            .iter()
            .find(|c| c.name == "大学英语")
            .expect("大学英语")
            .teacher
    );
}

#[test]
fn heu_xskcb_path_still_parses_via_shared_kernel() {
    let heu = r#"{"datas":{"xskcb":{"rows":[{"KCM":"体育（二）","SKJS":"钱教练","JASMC":"体育馆","SKXQ":"2","KSJC":"3","JSJC":"4","SKZC":"1010101010101010"}]}}}"#;
    let courses = whut::generate(heu);
    assert_eq!(1, courses.len());
    assert_eq!(3, courses[0].start_node);
}

#[test]
fn live_timetable_expands_weeks_and_maps_evening_periods() {
    let courses = whut::generate(&fixture("jw/whut-live/whut_cxxszhxqkb_live.json"));
    assert_eq!(31, courses.len());
    let art: Vec<_> = courses
        .iter()
        .filter(|c| c.name.starts_with("世界美术欣赏"))
        .collect();
    assert!(!art.is_empty());
    assert_eq!((11, 13), (art[0].start_node, art[0].end_node));
    let analog: Vec<_> = courses
        .iter()
        .filter(|c| c.name == "模拟电子技术基础B" && c.day == 2 && c.start_node == 1)
        .collect();
    assert!(!analog.is_empty());
    assert_eq!(
        (6, 15, 0),
        (
            analog[0].start_week,
            analog[0].end_week,
            analog[0].course_type
        )
    );
}

#[test]
fn confidence_recognizes_cxxskcb_anchor() {
    let with_url = r#"{"trace":"cxxskcb.do","datas":{"cxxskcb":{"rows":[]}}}"#;
    assert!(whut::confidence(with_url) >= 80);
    assert!(whut::confidence(WHUT_ROWS) >= 80);
    assert_eq!(0, whut::confidence(r#"{"other":1}"#));
}

#[test]
fn unknown_section_dm_falls_back_to_identity() {
    let odd = r#"{"datas":{"cxxskcb":{"rows":[{"KCM":"新课","SKJS":"","JASMC":"","SKXQ":"4","KSJC":"6","JSJC":"6","SKZC":"1100000000000000"}]}}}"#;
    let courses = whut::generate(odd);
    assert_eq!(1, courses.len());
    assert_eq!(6, courses[0].start_node);
}

// ══ JwWhutExplicitPeriodTest ══

fn parse_map(first: Value, last: Value) -> Vec<Course> {
    let mut root: Value = serde_json::from_str(r#"{"datas":{"cxxszhxqkb":{"rows":[{"KCM":"专题","SKJS":"王","JASMC":"A101","SKXQ":2,"KSJC":8,"JSJC":9,"SKZC":"101"}]}}}"#).expect("json");
    root["sleepyWhutSectionMap"] = serde_json::json!({"8": first, "9": last});
    whut::generate(&root.to_string())
}

#[test]
fn dynamic_physical_periods_above_thirty_override_legacy_dm_mapping() {
    assert_eq!(
        vec![wc("专题", "A101", "王", 2, 35, 37, 1, 3, 1)],
        parse_map(Value::from(35), Value::from(37))
    );
}

#[test]
fn dynamic_map_accepts_the_resource_boundary() {
    assert_eq!(
        vec![wc("专题", "A101", "王", 2, 366, 366, 1, 3, 1)],
        parse_map(Value::from(366), Value::from(366))
    );
}

#[test]
fn invalid_dynamic_values_retain_existing_fallback_mapping() {
    for invalid in [
        Value::from(0),
        Value::from(-1),
        Value::from(367),
        Value::from(2147483648i64),
        Value::from("待定"),
    ] {
        assert_eq!(
            vec![wc("专题", "A101", "王", 2, 6, 7, 1, 3, 1)],
            parse_map(invalid.clone(), invalid.clone()),
            "{invalid}"
        );
    }
}

#[test]
fn legacy_html_physical_periods_are_not_mapped_as_dms() {
    let html = "<div id='xqkb'><table class='table-class-even'><tr><td style='x'>\
        <a>专题<span>@A101</span><span>1-3单周(35-37节)</span></a></td></tr></table></div>";
    assert_eq!(
        vec![wc("专题", "A101", "", 1, 35, 37, 1, 3, 1)],
        whut::generate(html)
    );
}

// ══ JwWhutCollectorIntegrityTest: 解析层对位(快照 roundtrip 归宿主批) ══

fn occurrences(rows: &[Course]) -> Vec<String> {
    let mut out = Vec::new();
    for r in rows {
        for w in r.start_week..=r.end_week {
            if r.course_type != 0 && w % 2 != r.course_type % 2 {
                continue;
            }
            for n in r.start_node..=r.end_node {
                out.push(format!(
                    "{}|{}|{}|{}|{}|{}",
                    r.name, r.teacher, r.room, r.day, n, w
                ));
            }
        }
    }
    out.sort();
    out
}

#[test]
fn production_collector_output_matches_every_occurrence_in_original_response() {
    let raw: Value =
        serde_json::from_str(&fixture("jw/whut-live/whut_cxxszhxqkb_live.json")).expect("json");
    let rows = raw["datas"]["cxxszhxqkb"]["rows"].as_array().expect("rows");
    let physical = [1, 2, 3, 4, 5, 8, 9, 10, 11, 12, 14, 15, 16];
    let mut expected = Vec::new();
    for row in rows {
        let dm = |key: &str| row[key].as_i64().expect(key) as usize;
        let first = physical
            .iter()
            .position(|&d| d as i64 == row["KSJC"].as_i64().expect("KSJC"))
            .expect("KSJC map")
            + 1;
        let last = physical
            .iter()
            .position(|&d| d as i64 == row["JSJC"].as_i64().expect("JSJC"))
            .expect("JSJC map")
            + 1;
        let _ = dm;
        let text = |key: &str| row.get(key).and_then(Value::as_str).unwrap_or("");
        for (i, bit) in text("SKZC").chars().enumerate() {
            if bit != '1' {
                continue;
            }
            for node in first..=last {
                expected.push(format!(
                    "{}|{}|{}|{}|{}|{}",
                    text("KCM"),
                    text("SKJS"),
                    text("JASMC"),
                    row["SKXQ"].as_i64().expect("SKXQ"),
                    node,
                    i + 1
                ));
            }
        }
    }
    expected.sort();
    for name in ["dynamic", "fallback"] {
        let source = fixture(&format!("jw/fixtures/whut-collector/{name}.json"));
        let rows = whut::generate(&source);
        assert_eq!(expected, occurrences(&rows), "{name}");
        let art: Vec<_> = rows
            .iter()
            .filter(|c| c.name.starts_with("世界美术欣赏"))
            .collect();
        assert!(!art.is_empty(), "{name}");
        assert!(
            art.iter().all(|c| c.start_node == 11 && c.end_node == 13),
            "{name}"
        );
        assert_eq!(
            parser_for("whut", &source).expect("parserFor").courses,
            rows
        );
    }
}

#[test]
fn dynamic_section_mapping_is_applied_once_at_the_kotlin_boundary() {
    let source = r#"{"sleepyWhutSectionMap":{"14":12,"15":13},"datas":{"cxxszhxqkb":{"rows":[{"KCM":"晚课","SKJS":"张","JASMC":"A","SKXQ":3,"KSJC":14,"JSJC":15,"SKZC":"101"}]}}}"#;
    let rows = whut::generate(source);
    assert!(!rows.is_empty());
    assert!(rows.iter().all(|c| c.start_node == 12 && c.end_node == 13));
    let invalid = r#"{"sleepyWhutSectionMap":{"14":-1,"15":2.5},"datas":{"cxxszhxqkb":{"rows":[{"KCM":"晚课","SKJS":"张","JASMC":"A","SKXQ":3,"KSJC":14,"JSJC":15,"SKZC":"101"}]}}}"#;
    let rows = whut::generate(invalid);
    assert!(!rows.is_empty());
    assert!(rows.iter().all(|c| c.start_node == 11 && c.end_node == 12));
}

// ══ WHUT legacy occurrence(归 whut; HUST/AIC 归他人协议键, 报告记档) ══

fn whut_course(name: &str, room: &str, time: &str) -> String {
    format!("<a>{name}<span>@{room}</span><span>{time}</span></a>")
}

fn verify_whut(html: &str, expected: &[String]) {
    for rows in [
        whut::generate(html),
        parser_for("whut", html).expect("parserFor").courses,
        select_best(html, Some("whut")).0,
    ] {
        let mut actual = occurrences(&rows);
        let mut expected = expected.to_vec();
        expected.sort();
        assert_eq!(expected, actual);
        actual.clear();
    }
}

#[test]
fn whut_legacy_uses_own_text_and_first_styled_cell_keeping_sparse_weeks_nodes() {
    let html = format!("<div id=xqkb><table class=table-class-even><tr><td>上午</td><td>忽略标签</td><td style=''>{}{}{}</td><td></td><td>{}</td></tr><tr><td>下午</td><td style=''>{}</td></tr></table></div>",
        whut_course("力学&amp;实验", "东1", "第1-5单周,第8-10双周(1-2节)"),
        whut_course("力学&amp;实验", "西2", "第12周(5,7节)"),
        "",
        whut_course("课程乙", "南3", "第3周(8-9节)"),
        whut_course("课程丙", "北4", "第6周(11-12节)"));
    let mut expected = Vec::new();
    for w in [1, 3, 5, 8, 10] {
        for n in [1, 2] {
            expected.push(format!("力学&实验||东1|1|{n}|{w}"));
        }
    }
    for n in [5, 7] {
        expected.push(format!("力学&实验||西2|1|{n}|12"));
    }
    for n in [8, 9] {
        expected.push(format!("课程乙||南3|3|{n}|3"));
    }
    for n in [11, 12] {
        expected.push(format!("课程丙||北4|1|{n}|6"));
    }
    verify_whut(&html, &expected);
}

#[test]
fn whut_legacy_does_not_infer_missing_periods_or_apply_dm_remapping_to_html() {
    let html = format!("<div id=xqkb><table class=table-class-even><tr><td style=''>{}{}{}</td></tr></table></div>",
        whut_course("缺节", "A", "第1-4周"),
        whut_course("坏周", "A", "第1-4,待定周(1-2节)"),
        whut_course("物理第八节", "B", "第9周(8节)"));
    verify_whut(&html, &["物理第八节||B|1|8|9".to_string()]);
}

// ══ NUIT: FourSchoolParserTest + classDateAndPlace 结构锁 ══

#[test]
fn nuit_expands_every_week_from_class_date_strings() {
    let courses = nuit::generate(&fixture("jw/fixtures/wisedu/nuit-courses.json"));
    assert_eq!(26, courses.len());
    assert!(courses
        .iter()
        .all(|c| c.name == "程序设计基础" && c.teacher == "穆天朔"));
    assert_eq!(
        nuit::generate(&fixture("jw/fixtures/wisedu/nuit-courses.json")),
        parser_for("nuit", &fixture("jw/fixtures/wisedu/nuit-courses.json"))
            .expect("parserFor")
            .courses
    );
}

#[test]
fn nuit_appointments_preserve_room_commas_and_sparse_weeks() {
    // 基线语义锁: appointments 前缀要求周次文本数字开头(第N周形态不识别);
    // 教室内逗号+数字段会被下一 appointment 前缀吸走(缺陷保留):
    // "A,101,8周" 切开 → 前段教室截成 "A", 后段周次字段 = "101,8周"
    // (NUIT parseWeeks 无学期上限, 101 周原样保留)。
    let source = r#"{"datas":[
      {"courseName":"程序设计","classDateAndPlace":"1-3周(单)/星期一/第1节-第2节/张老师[主讲]/A,101,8周/星期三/第3节-第4节/李老师[主讲]/B,202"},
      {"courseName":"坏周","classDateAndPlace":"1-3,待定周/星期一/第1节-第2节/张[主讲]/A"},
      {"courseName":"缺周","classDateAndPlace":"星期一/第1节-第2节/张[主讲]/A"}
    ]}"#;
    let courses = nuit::generate(source);
    assert_eq!(4, courses.len());
    assert_eq!(
        vec![1, 3, 101, 8],
        courses.iter().map(|c| c.start_week).collect::<Vec<_>>()
    );
    assert_eq!(
        ("A", "张老师", 1, 1, 2),
        (
            courses[0].room.as_str(),
            courses[0].teacher.as_str(),
            courses[0].day,
            courses[0].start_node,
            courses[0].end_node
        )
    );
    assert_eq!(
        ("B,202", "李老师", 3, 3, 4),
        (
            courses[3].room.as_str(),
            courses[3].teacher.as_str(),
            courses[3].day,
            courses[3].start_node,
            courses[3].end_node
        )
    );
}

#[test]
fn nuit_confidence_requires_datas_array_and_class_date_anchor() {
    let valid = r#"{"datas":[{"courseName":"课","classDateAndPlace":"第1周/星期一/第1节-第2节/张[主讲]/A"}]}"#;
    assert_eq!(90, nuit::confidence(valid));
    assert_eq!(
        0,
        nuit::confidence(r#"{"datas":{},"classDateAndPlace":"x"}"#)
    );
    assert_eq!(0, nuit::confidence("not json"));
    assert_eq!(
        vec!["classDateAndPlace", "courseName"],
        nuit::matched_features(valid)
    );
}

#[test]
fn wisedu_static_anchors_and_registry_key() {
    let source = fixture("xskcb_heu.json");
    assert_eq!(
        wisedu::generate(&source),
        parser_for("wisedu", &source).expect("parserFor").courses
    );
    assert_eq!(100, wisedu::confidence("/jwapp/sys/wdkb/xskcb.do"));
    assert_eq!(90, wisedu::confidence("xskcb.do"));
    assert_eq!(80, wisedu::confidence("datas.xskcb"));
    assert_eq!(0, wisedu::confidence("xskcb"));
    assert_eq!(
        vec!["jwapp/sys/wdkb", "xskcb.do", "datas.xskcb.rows"],
        wisedu::matched_features("/jwapp/sys/wdkb/xskcb.do datas.xskcb")
    );
}
