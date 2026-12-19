//! jw-5 长尾 SimcKustZju 组: JwSimcParser.kt(99 行)/JwKustParser.kt(63 行)/
//! JwZjuParser.kt(117 行)(b356e2349)直译回归。
//! 基线 JwSimcOccurrenceTest.kt 7 例 + JwZjuParserTest.kt 9 例 +
//! FourSchoolParserTest.kt KMUST 1 例(NWUPL/LIXIN 已由
//! registry_fixture_adjudication.rs 覆盖, NUIT 已由 parsers_wisedu.rs 覆盖, 记档) +
//! JwJsonDataResilienceTest.kt KUST 4 例 + ZJU 2 例逐字搬入
//! (同文件 NUIT/Wisedu/SCU/YETHAN 例归各自批次, 报告记档)。
//! JwZjuPostExplicitPeriodTest.kt 5 例已由 longtail_postgrad.rs 同名覆盖, 记档。
//! parseHtmlStatic/toCourseEntities 宿主层记档, parser_for/select_best/draft 三锁替代。
//! allCandidates 断言对位 candidate_types()(三键均不在 TYPE_PRIORITY)。

use serde_json::{json, Value};

use sleepy_jw::catalog::{parse_schools_json, School};
use sleepy_jw::course::Course;
use sleepy_jw::draft::{JwImportDraftCodec, JwImportDraftSnapshot};
use sleepy_jw::registry::{candidate_types, parser_for, select_best};

fn fixture(path: &str) -> String {
    std::fs::read_to_string(format!(
        "{}/../../tests/fixtures/android/jw/{path}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .expect("fixture")
}

fn typed(
    name: &str,
    room: &str,
    teacher: &str,
    day: i32,
    sn: i32,
    en: i32,
    sw: i32,
    ew: i32,
    start: &str,
    end: &str,
    credit: f32,
) -> Course {
    let mut c = Course::new(name, room, teacher, day, sn, en, sw, ew);
    c.start_time = start.into();
    c.end_time = end.into();
    c.credit = credit;
    c
}

fn simc_routes(html: &str) -> Vec<Course> {
    let courses = parser_for("simc", html).unwrap().courses;
    assert_eq!(
        courses,
        select_best(html, Some("simc")).0,
        "selectBest simc"
    );
    courses
}

// ══ SIMC: JwSimcOccurrenceTest 7 例 ══

fn simc_task(bitmap: &str, indices: &[(i32, i32)], name: &str, teacher: &str) -> String {
    let mut out = format!(
        "activity = new TaskActivity(\"t\",\"{teacher}\",\"c\",\"{name}\",\"r\",\"实训楼301\",\"{bitmap}\");\n"
    );
    for (day, node) in indices {
        out.push_str(&format!(
            "index = {day}*unitCount+{node}; table.activities[index].push(activity);\n"
        ));
    }
    out
}

fn simc_default_task(bitmap: &str, indices: &[(i32, i32)]) -> String {
    simc_task(bitmap, indices, "机电(1001)(A班)", "张老师")
}

fn simc_page(tasks: &str, marshal: &str, unit_count: bool) -> String {
    format!(
        "<div class=\"grid\"><table><tr><th>代码</th><th>类别</th><th>课程</th><th>学分</th></tr>\n<tr><td>1001</td><td>必修</td><td>机电</td><td>2.5</td></tr></table></div>\n<script>{}{tasks} {marshal}</script>",
        if unit_count { "var unitCount = 14;" } else { "" }
    )
}

// 基线: offset repeated bitmap and remapped sections preserve each occurrence。
#[test]
fn simc_offset_repeated_bitmap_and_remapped_sections_preserve_each_occurrence() {
    let html = simc_page(
        &simc_default_task(
            "010101",
            &[(0, 0), (0, 1), (0, 3), (0, 4), (0, 8), (0, 13), (2, 6)],
        ),
        "table.marshalTable(5,2,8);",
        true,
    );
    let mut expected = Vec::new();
    for week in [2, 4, 6, 8] {
        for (start, end) in [(1, 2), (4, 4), (5, 5), (9, 10)] {
            let (st, en) = match start {
                1 => ("08:30", "10:00"),
                4 => ("11:00", "11:45"),
                5 => ("13:00", "13:45"),
                _ => ("16:15", "17:45"),
            };
            expected.push(typed(
                "机电",
                "实训楼301",
                "张老师",
                1,
                start,
                end,
                week,
                week,
                st,
                en,
                2.5,
            ));
        }
    }
    for week in [2, 4, 6, 8] {
        expected.push(typed(
            "机电",
            "实训楼301",
            "张老师",
            3,
            7,
            7,
            week,
            week,
            "14:45",
            "15:30",
            2.5,
        ));
    }
    assert_eq!(expected, simc_routes(&html));
}

// 基线: four extended session types preserve actual times and lunch boundary。
#[test]
fn simc_four_extended_session_types_preserve_actual_times_and_lunch_boundary() {
    type NodeRanges = Vec<(i32, i32)>;
    let cases: [(i32, NodeRanges, (&str, &str)); 4] = [
        (9, vec![(1, 4), (5, 5)], ("07:00", "13:30")),
        (10, vec![(6, 10)], ("14:00", "20:30")),
        (11, vec![(1, 4), (5, 8)], ("08:15", "15:30")),
        (12, vec![(9, 10)], ("16:00", "22:00")),
    ];
    for (raw, ranges, (st, en)) in cases {
        let html = simc_page(
            &simc_default_task("10", &[(6, raw)]),
            "table.marshalTable(1,1,2);",
            false,
        );
        let expected: Vec<Course> = ranges
            .iter()
            .map(|&(first, last)| {
                typed(
                    "机电",
                    "实训楼301",
                    "张老师",
                    7,
                    first,
                    last,
                    1,
                    1,
                    st,
                    en,
                    2.5,
                )
            })
            .collect();
        assert_eq!(expected, simc_routes(&html), "raw={raw}");
    }
}

// 基线: overlapping blocks merge only matching weeks teachers and places。
#[test]
fn simc_overlapping_blocks_merge_only_matching_weeks_teachers_and_places() {
    let html = simc_page(
        &format!(
            "{}{}{}",
            simc_default_task("101", &[(0, 0)]),
            simc_default_task("011", &[(0, 1)]),
            simc_task("001", &[(0, 2)], "机电(1001)(A班)", "李老师")
        ),
        "table.marshalTable(1,1,3);",
        true,
    );
    assert_eq!(
        vec![
            typed(
                "机电",
                "实训楼301",
                "张老师",
                1,
                1,
                1,
                1,
                1,
                "08:30",
                "09:15",
                2.5
            ),
            typed(
                "机电",
                "实训楼301",
                "张老师",
                1,
                2,
                2,
                2,
                2,
                "09:15",
                "10:00",
                2.5
            ),
            typed(
                "机电",
                "实训楼301",
                "张老师",
                1,
                1,
                2,
                3,
                3,
                "08:30",
                "10:00",
                2.5
            ),
            typed(
                "机电",
                "实训楼301",
                "李老师",
                1,
                3,
                3,
                3,
                3,
                "10:15",
                "11:00",
                2.5
            ),
        ],
        simc_routes(&html)
    );
}

// 基线: missing or invalid marshal and bitmap never fall back to classic semantics。
#[test]
fn simc_missing_or_invalid_marshal_and_bitmap_never_fall_back_to_classic_semantics() {
    for html in [
        simc_page(&simc_default_task("010101", &[(0, 0)]), "", true),
        simc_page(
            &simc_default_task("010101", &[(0, 0)]),
            "table.marshalTable(0,1,6);",
            true,
        ),
        simc_page(
            &simc_default_task("010101", &[(0, 0)]),
            "table.marshalTable(1,9,3);",
            true,
        ),
        simc_page(
            &simc_default_task("01x101", &[(0, 0)]),
            "table.marshalTable(5,2,8);",
            true,
        ),
        simc_page(
            &simc_default_task("010101", &[(0, 0)]),
            "table.marshalTable(12,2,8);",
            true,
        ),
    ] {
        assert!(simc_routes(&html).is_empty(), "{html}");
    }
}

// 基线: simc does not claim ordinary TaskActivity pages automatically。
#[test]
fn simc_does_not_claim_ordinary_task_activity_pages_automatically() {
    assert!(!candidate_types().contains(&"simc"));
}

// 基线: mixed ordinary and extended slots never emit half a clock range。
#[test]
fn simc_mixed_ordinary_and_extended_slots_never_emit_half_a_clock_range() {
    let html = simc_page(
        &simc_default_task("10", &[(0, 13), (0, 9)]),
        "table.marshalTable(1,1,2);",
        true,
    );
    // 映射槽位非单值不给扩展钟点; 10..11 混段在十节钟点表无完整定义。
    assert_eq!(
        vec![typed(
            "机电",
            "实训楼301",
            "张老师",
            1,
            10,
            11,
            1,
            1,
            "",
            "",
            2.5
        )],
        simc_routes(&html)
    );
}

// 基线: school selection and draft restore retain SIMC times and credits。
// toCourseEntities/ownTime 宿主层记档, draft codec 锁钟点学分往返。
#[test]
fn simc_school_selection_and_draft_restore_retain_times_and_credits() {
    let schools = parse_schools_json(include_str!("../assets/schools.json")).expect("schools.json");
    let html = simc_page(
        &simc_default_task("10", &[(2, 4), (2, 5)]),
        "table.marshalTable(1,1,2);",
        true,
    );
    for name in ["上海工程技术大学高等职业技术学院", "上海市高级技工学校"]
    {
        let matches: Vec<&School> = schools.iter().filter(|s| s.name == name).collect();
        assert_eq!(1, matches.len(), "{name}");
        assert_eq!(Some("simc"), matches[0].ty.as_deref(), "{name}");
        let courses = parser_for("simc", &html).unwrap().courses;
        let snapshot = JwImportDraftSnapshot {
            school: matches[0].clone(),
            courses: courses.clone(),
            ..Default::default()
        };
        let restored =
            JwImportDraftCodec::from_json(&JwImportDraftCodec::to_json(&snapshot)).unwrap();
        assert_eq!(courses, restored.courses);
        assert_eq!(1, restored.courses.len());
        let c = &restored.courses[0];
        assert_eq!(
            (
                "机电",
                "张老师",
                "实训楼301",
                3,
                5,
                6,
                1,
                1,
                "13:00",
                "14:30",
                2.5f32
            ),
            (
                c.name.as_str(),
                c.teacher.as_str(),
                c.room.as_str(),
                c.day,
                c.start_node,
                c.end_node,
                c.start_week,
                c.end_week,
                c.start_time.as_str(),
                c.end_time.as_str(),
                c.credit
            )
        );
    }
}

// ══ KUST: FourSchoolParserTest 1 例 + JwJsonDataResilienceTest 4 例 ══

// 基线 FourSchoolParserTest: KMUST grid deduplicates rowspan cells and merges sections。
#[test]
fn kust_grid_deduplicates_rowspan_cells_and_merges_sections() {
    let courses =
        sleepy_jw::parsers::kust::generate(&fixture("fixtures/kmust/queryAWeekSchedule.json"));
    assert_eq!(2, courses.len());
    let day1: Vec<&Course> = courses.iter().filter(|c| c.day == 1).collect();
    assert_eq!(1, day1[0].start_node);
    assert_eq!(2, day1[0].end_node);
}

fn kust_source(cells: Vec<Value>) -> String {
    let mut rows = vec![json!([]), json!([])];
    for cell in cells {
        rows.push(json!(["", cell]));
    }
    json!({"data": {"zs": "3", "resultsJsonArr": rows}}).to_string()
}

// 基线 Resilience: KUST keeps repeated lessons separated by an empty period。
#[test]
fn kust_keeps_repeated_lessons_separated_by_an_empty_period() {
    let rows = parser_for(
        "kust",
        &kust_source(vec![
            json!("专题,A;甲"),
            json!("专题,A;甲"),
            json!(""),
            json!("专题,A;甲"),
        ]),
    )
    .unwrap()
    .courses;
    assert_eq!(
        vec![
            Course::new("专题", "A", "甲", 1, 1, 2, 3, 3),
            Course::new("专题", "A", "甲", 1, 4, 4, 3, 3),
        ],
        rows
    );
}

// 基线 Resilience: KUST skips a malformed cell without losing following good lessons。
#[test]
fn kust_skips_a_malformed_cell_without_losing_following_good_lessons() {
    assert_eq!(
        vec![Course::new("专题", "A", "甲", 1, 2, 2, 3, 3)],
        parser_for("kust", &kust_source(vec![json!({}), json!("专题,A;甲")]))
            .unwrap()
            .courses
    );
}

// 基线 Resilience: KUST out of range weekday columns cannot overwrite Sunday。
#[test]
fn kust_out_of_range_weekday_columns_cannot_overwrite_sunday() {
    let mut row = vec![json!("")];
    for _ in 0..7 {
        row.push(json!(""));
    }
    row.push(json!("坏课,A;甲"));
    let source =
        json!({"data": {"zs": 3, "resultsJsonArr": [json!([]), json!([]), row]}}).to_string();
    assert!(parser_for("kust", &source).unwrap().courses.is_empty());
}

// 基线 Resilience: KUST lesson identity preserves delimiters inside actual fields。
#[test]
fn kust_lesson_identity_preserves_delimiters_inside_actual_fields() {
    assert_eq!(
        vec![
            Course::new("专题|A", "B", "甲", 1, 1, 1, 3, 3),
            Course::new("专题", "A|B", "甲", 1, 2, 2, 3, 3),
        ],
        parser_for(
            "kust",
            &kust_source(vec![json!("专题|A,B;甲"), json!("专题,A|B;甲")])
        )
        .unwrap()
        .courses
    );
}

// ══ ZJU: JwZjuParserTest 9 例 + JwJsonDataResilienceTest 2 例 ══

fn zju_sample() -> String {
    fixture("fixtures/zju/courses.sample.json")
}

// 基线: parses ZJU courses - total count is correct。
#[test]
fn zju_total_count_is_correct() {
    // 4 行: 1-16周(全)1 + 2-15周(单)1 + 2,4,..16 8 + 1-16周(双)1 = 11。
    assert_eq!(11, sleepy_jw::parsers::zju::generate(&zju_sample()).len());
}

// 基线: parses ZJU courses - 高等数学 maps to correct fields。
#[test]
fn zju_math_maps_to_correct_fields() {
    let courses = sleepy_jw::parsers::zju::generate(&zju_sample());
    let math = courses
        .iter()
        .find(|c| c.name == "高等数学")
        .expect("高等数学");
    assert_eq!(
        ("王教授", "紫金港东1A-301", 1, 1, 2, 1, 16, 0),
        (
            math.teacher.as_str(),
            math.room.as_str(),
            math.day,
            math.start_node,
            math.end_node,
            math.start_week,
            math.end_week,
            math.course_type
        )
    );
}

// 基线: parses ZJU courses - 大学物理 weekday 3 nodes 5-6 单周。
#[test]
fn zju_physics_weekday_three_nodes_five_six_odd_weeks() {
    let courses = sleepy_jw::parsers::zju::generate(&zju_sample());
    let phys = courses
        .iter()
        .find(|c| c.name == "大学物理")
        .expect("大学物理");
    // 单周=奇数, 2-15(单) → 起点 3 (2 偶校正为 3), 终点 15。
    assert_eq!(
        (3, 5, 6, 3, 15, 1),
        (
            phys.day,
            phys.start_node,
            phys.end_node,
            phys.start_week,
            phys.end_week,
            phys.course_type
        )
    );
}

// 基线: parses ZJU courses - 离散周 2,4,6,8,10,12,14,16 expands to eight entries。
#[test]
fn zju_discrete_weeks_expand_to_eight_entries() {
    let courses = sleepy_jw::parsers::zju::generate(&zju_sample());
    let lab: Vec<&Course> = courses
        .iter()
        .filter(|c| c.name == "数据结构实验")
        .collect();
    assert_eq!(8, lab.len());
    assert_eq!(5, lab[0].day);
    assert_eq!(7, lab[0].start_node);
    let mut weeks: Vec<i32> = lab.iter().map(|c| c.start_week).collect();
    weeks.sort();
    assert_eq!(vec![2, 4, 6, 8, 10, 12, 14, 16], weeks);
}

// 基线: parses ZJU courses - 双周课 type 2。
#[test]
fn zju_even_week_course_type_two() {
    let courses = sleepy_jw::parsers::zju::generate(&zju_sample());
    let eng = courses
        .iter()
        .find(|c| c.name == "英语口语")
        .expect("英语口语");
    // 双周=偶数, 1-16(双) → 起点 2 (1 奇校正为 2), 终点 16。
    assert_eq!(
        (2, 9, 10, 2, 16, 2),
        (
            eng.day,
            eng.start_node,
            eng.end_node,
            eng.start_week,
            eng.end_week,
            eng.course_type
        )
    );
}

// 基线: parses ZJU courses - teacher falls back when missing in kcb。
#[test]
fn zju_teacher_falls_back_when_missing_in_kcb() {
    let source = r#"{"kbList":[{"xkkh":"TEST0000000000000001","xqj":"4","dsz":"2","djj":"1","skcd":"2","kcb":"微积分<br>1-8周<br> ","xxq":"秋冬"}]}"#;
    let courses = sleepy_jw::parsers::zju::generate(source);
    assert_eq!(1, courses.len());
    assert_eq!("微积分", courses[0].name);
    assert_eq!("", courses[0].teacher);
}

// 基线: parses ZJU courses - confidence is high when kbList anchor present。
#[test]
fn zju_confidence_is_high_when_kb_list_anchor_present() {
    assert!(sleepy_jw::parsers::zju::confidence(&zju_sample()) >= 80);
}

// 基线: parses ZJU courses - confidence is zero when kbList missing。
#[test]
fn zju_confidence_is_zero_when_kb_list_missing() {
    assert_eq!(0, sleepy_jw::parsers::zju::confidence(r#"{"other":[]}"#));
}

// 基线: parses ZJU courses - matchedFeatures lists kbList anchor。
#[test]
fn zju_matched_features_lists_kb_list_anchor() {
    assert!(sleepy_jw::parsers::zju::matched_features(&zju_sample())
        .iter()
        .any(|f| f.to_lowercase().contains("kblist")));
}

fn zju_resilience_source(br: &str) -> Value {
    let kcb = ["专题", "1,3周", "甲", "A"].join(br);
    json!({"kbList": [{"xqj": 3, "dsz": "2", "djj": 1, "skcd": 2, "kcb": kcb}]})
}

// 基线 Resilience: ZJU break tag case and closing style do not lose fields。
#[test]
fn zju_break_tag_case_and_closing_style_do_not_lose_fields() {
    let expected = parser_for("zju", &zju_resilience_source("<br>").to_string())
        .unwrap()
        .courses;
    assert!(!expected.is_empty());
    for br in ["<BR>", "<br/>", "<br />", "<Br >"] {
        assert_eq!(
            expected,
            parser_for("zju", &zju_resilience_source(br).to_string())
                .unwrap()
                .courses,
            "{br}"
        );
    }
}

// 基线 Resilience: ZJU explicit malformed duration cannot silently become one period。
#[test]
fn zju_explicit_malformed_duration_cannot_silently_become_one_period() {
    let mut source = zju_resilience_source("<br>");
    source["kbList"][0]["skcd"] = json!("broken");
    assert!(parser_for("zju", &source.to_string())
        .unwrap()
        .courses
        .is_empty());
}
