//! jw-5 长尾 SEU: JwSeuParser.kt(193 行, b356e2349)直译回归。
//! 基线 JwSeuParserTest.kt 18 例逐字搬入(v1 数组/v2 datas.xskcb.rows 双形态,
//! SKZC 位图优先/全 0 停课不回退/混字符回退 ZCMC, 按段单双检测)。
//! seu 在 TYPE_PRIORITY(32), allCandidates 断言方向为正。
//! 上游协议参考 sakimidare/SEUTimetable(Apache-2.0), 仅字段映射。

use sleepy_jw::course::Course;
use sleepy_jw::parsers::seu;
use sleepy_jw::registry::{candidate_types, parser_for, select_best};

fn fixture() -> String {
    std::fs::read_to_string(format!(
        "{}/../../tests/fixtures/android/jw/fixtures/seu/courses.sample.json",
        env!("CARGO_MANIFEST_DIR")
    ))
    .expect("fixture")
}

fn seu(source: &str) -> Vec<Course> {
    let courses = parser_for("seu", source).unwrap().courses;
    assert_eq!(
        courses,
        select_best(source, Some("seu")).0,
        "selectBest seu"
    );
    assert!(candidate_types().contains(&"seu"));
    courses
}

// 基线: parses SEU courses - total count is correct。
#[test]
fn seu_total_count_is_correct() {
    assert_eq!(
        6,
        seu(&fixture()).len(),
        "1-16周 1 + 2-15单 1 + 2,4,6周 3 + 1-16双 1 = 6"
    );
}

// 基线: parses SEU courses - 高等数学 maps to correct fields。
#[test]
fn seu_math_maps_to_correct_fields() {
    let courses = seu(&fixture());
    let c = courses
        .iter()
        .find(|c| c.name == "高等数学")
        .expect("应找到 高等数学");
    assert_eq!(
        (1, 1, 2, 1, 16, 0),
        (
            c.day,
            c.start_node,
            c.end_node,
            c.start_week,
            c.end_week,
            c.course_type
        )
    );
    assert_eq!(
        ("张老师", "九龙湖A楼301"),
        (c.teacher.as_str(), c.room.as_str())
    );
}

// 基线: parses SEU courses - 大学物理 weekday 3 nodes 5-6。
#[test]
fn seu_physics_odd_week_start_adjusted() {
    let courses = seu(&fixture());
    let c = courses.iter().find(|c| c.name == "大学物理").unwrap();
    // 2-15周(单): 2 偶不在单周集合 → 段首 3。
    assert_eq!(
        (3, 5, 6, 3, 15, 1),
        (
            c.day,
            c.start_node,
            c.end_node,
            c.start_week,
            c.end_week,
            c.course_type
        )
    );
}

// 基线: parses SEU courses - 离散周 2,4,6 expands to three entries。
#[test]
fn seu_discrete_weeks_expand_to_three_entries() {
    let courses = seu(&fixture());
    let lab: Vec<&Course> = courses
        .iter()
        .filter(|c| c.name == "数据结构实验")
        .collect();
    assert_eq!(3, lab.len());
    assert_eq!(
        vec![2, 4, 6],
        lab.iter().map(|c| c.start_week).collect::<Vec<_>>()
    );
    for c in lab {
        assert_eq!((5, 7, 8), (c.day, c.start_node, c.end_node));
    }
}

// 基线: parses SEU courses - 双周课 type 2。
#[test]
fn seu_even_week_course_type_2() {
    let courses = seu(&fixture());
    let c = courses.iter().find(|c| c.name == "英语口语").unwrap();
    assert_eq!((2, 2, 16), (c.course_type, c.start_week, c.end_week));
}

// 基线: parses SEU courses - null or missing fields tolerate。
#[test]
fn seu_null_or_missing_fields_tolerate() {
    let source = r#"
        [
          {
            "KCM": "测试课",
            "SKXQ": 4,
            "KSJC": 3,
            "JSJC": 4,
            "ZCMC": "1-8周",
            "SKJS": null,
            "JASMC": "null"
          }
        ]"#;
    let courses = seu(source);
    assert_eq!(1, courses.len());
    assert_eq!("", courses[0].teacher, "null teacher → ''");
    assert_eq!("", courses[0].room, "字符串 'null' room → ''");
}

// 基线: confidence is high when JSON shape matches。
#[test]
fn seu_confidence_high_when_shape_matches() {
    let out = parser_for("seu", &fixture()).unwrap();
    assert!(out.confidence >= 80, "confidence was {}", out.confidence);
}

// 基线: matchedFeatures lists KCM anchor。
#[test]
fn seu_matched_features_lists_kcm_anchor() {
    let out = parser_for("seu", &fixture()).unwrap();
    assert!(out.matched_features.iter().any(|f| f.contains("KCM")));
}

// 基线: mixed parity string applies marker per segment。
#[test]
fn seu_mixed_parity_string_applies_marker_per_segment() {
    let ranges = seu::parse_week_ranges("1-8(单),9-16(双)");
    assert_eq!(vec![(1, 8, 1), (10, 16, 2)], ranges);
}

// 基线: single week segment equal endpoints does not invert。
#[test]
fn seu_single_week_segment_equal_endpoints_does_not_invert() {
    assert_eq!(vec![(7, 7, 1)], seu::parse_week_ranges("6-6(单)"));
}

// 基线: scalar root json returns empty list not exception。
#[test]
fn seu_scalar_root_json_returns_empty() {
    assert!(seu("42").is_empty());
}

// 基线: data object shape returns empty list not exception。
#[test]
fn seu_data_object_shape_returns_empty() {
    assert!(seu(r#"{"data":{"nested":1}}"#).is_empty());
}

// 基线: v2 wrapped format parses correctly。
#[test]
fn seu_v2_wrapped_format_parses_correctly() {
    let source = r#"
        {
          "datas": {
            "xskcb": {
              "rows": [
                {
                  "KCM": "数据结构",
                  "SKJS": "张老师",
                  "JASMC": "教一楼301",
                  "SKXQ": 3,
                  "KSJC": 3,
                  "JSJC": 4,
                  "ZCMC": "1-16周"
                }
              ]
            }
          }
        }"#;
    let courses = seu(source);
    assert_eq!(1, courses.len());
    let c = &courses[0];
    assert_eq!(
        ("数据结构", "张老师", "教一楼301"),
        (c.name.as_str(), c.teacher.as_str(), c.room.as_str())
    );
    assert_eq!((3, 3, 4), (c.day, c.start_node, c.end_node));
}

// 基线: v2 bitmap takes precedence over incomplete week label。
#[test]
fn seu_v2_bitmap_takes_precedence_over_incomplete_week_label() {
    let source = r#"{"datas":{"xskcb":{"rows":[{"KCM":"高等数学","SKXQ":2,"KSJC":1,"JSJC":2,"ZCMC":"1-16周","SKZC":"1010100000000000"}]}}}"#;
    let courses = seu(source);
    assert_eq!(1, courses.len());
    assert_eq!(
        (1, 5, 1),
        (
            courses[0].start_week,
            courses[0].end_week,
            courses[0].course_type
        )
    );
}

// 基线: v2 bitmap preserves holes as separate week ranges。
#[test]
fn seu_v2_bitmap_preserves_holes_as_separate_ranges() {
    let source = r#"{"datas":{"xskcb":{"rows":[{"KCM":"实验课","SKXQ":4,"KSJC":3,"JSJC":4,"SKZC":"110110"}]}}}"#;
    let courses = seu(source);
    assert_eq!(2, courses.len());
    assert_eq!(
        vec![(1, 2), (4, 5)],
        courses
            .iter()
            .map(|c| (c.start_week, c.end_week))
            .collect::<Vec<_>>()
    );
}

// 基线: v2 malformed wrapper safely returns no courses。
#[test]
fn seu_v2_malformed_wrapper_returns_no_courses() {
    assert!(seu(r#"{"datas":[],"data":{"nested":1}}"#).is_empty());
    assert!(seu(r#"{"datas":{"xskcb":null}}"#).is_empty());
}

// 基线: v2 valid all zero bitmap overrides conflicting week label。
#[test]
fn seu_v2_all_zero_bitmap_overrides_conflicting_week_label() {
    let source = r#"{"datas":{"xskcb":{"rows":[{"KCM":"停课","SKXQ":2,"KSJC":1,"JSJC":2,"ZCMC":"1-16周","SKZC":"0000000000000000"}]}}}"#;
    assert!(seu(source).is_empty());
}

// 基线: v2 invalid bitmap falls back to week label without accepting mixed characters。
#[test]
fn seu_v2_invalid_bitmap_falls_back_to_week_label() {
    let source = r#"{"datas":{"xskcb":{"rows":[{"KCM":"物理","SKXQ":2,"KSJC":1,"JSJC":2,"ZCMC":"2-3周","SKZC":"1x01"}]}}}"#;
    let courses = seu(source);
    assert_eq!(1, courses.len());
    assert_eq!((2, 3), (courses[0].start_week, courses[0].end_week));
}
