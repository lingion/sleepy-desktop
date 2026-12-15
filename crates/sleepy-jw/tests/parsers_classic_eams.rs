//! JwClassicEamsParserTest / StringLiteralTest / OccurrenceTest /
//! InputIntegrityTest / ClassicEamsWebVpnTest 直译(b356e2349)。
//! 解析主体消费 ecupl/classic.rs(前批已落), 本批锁 confidence/matched_features
//! 静态锚 + registry classic_eams 键 + WebVpn UA 判据。
//! detectProtocolFromHtml/FrameTraversalTree 用例属宿主层, 记档。
//! nbcc-shuwei-mixed 裁决用例依赖 JwShuweiParser 接线(jw-2), core 侧锚先锁。

use std::collections::BTreeSet;

use sleepy_jw::catalog::School;
use sleepy_jw::course::Course;
use sleepy_jw::ecupl::classic;
use sleepy_jw::parsers::classic_eams;
use sleepy_jw::registry::{parser_for, select_best};

fn fixture(name: &str) -> String {
    let full = format!(
        "{}/../../tests/fixtures/android/jw/fixtures/classic_eams/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&full).unwrap_or_else(|e| panic!("fixture {full}: {e}"))
}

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

const TJU_LIKE: &str = r#"<table id="manualArrangeCourseTable" class="gridtable"><tr><td id="TD0_0"></td></tr></table>
<script>
var table0 = new CourseTable(2019,84);
var unitCount = 12;
var index=0;
var activity=null;
    var teachers = [{id:6540,name:"曲老师",lab:false},{id:7396,name:"张老师",lab:true}];
    var actTeachers = [{id:7396,name:"张老师",lab:true}];
    var assistantName = "";
        activity = new TaskActivity(actTeacherId.join(','),actTeacherName.join(','),"39603(04127)","离散数学","3883","23楼506","00000000010000000000000000000000000000000000000000000",null,"",assistantName,"","","");
        index =3*unitCount+0;
        table0.activities[index][table0.activities[index].length]=activity;
        index =3*unitCount+1;
        table0.activities[index][table0.activities[index].length]=activity;
    var teachers = [{id:100,name:"李老师",lab:false}];
    var actTeachers = [{id:100,name:"李老师",lab:false}];
    var assistantName = "";
        activity = new TaskActivity(actTeacherId.join(','),actTeacherName.join(','),"39605(04131)","程序设计原理","3901","23楼214","00000000000001010101000000000000000000000000000000000",null,"",assistantName,"","","");
        index =1*unitCount+2;
        table0.activities[index][table0.activities[index].length]=activity;
table0.marshalTable(2,1,21);
</script>"#;

const LITERAL_LIKE: &str = r#"<script>
var table0 = new CourseTable(2025,300);
var unitCount = 13;
var activity=null;
    activity = new TaskActivity("9766","韦老师","11870(G0102030.01)","局域网与城域网(G0102030.01)","364","A108","00000000010000000000000000000000000000000000000000000",null,"","","","","");
    index =0*unitCount+0;
    table0.activities[index][table0.activities[index].length]=activity;
    index =0*unitCount+1;
    table0.activities[index][table0.activities[index].length]=activity;
table0.marshalTable(2,1,21);
</script>"#;

// ══ JwClassicEamsParserTest ══

#[test]
fn parses_task_activity_blocks_with_expression_teacher_resolved_from_act_teachers() {
    let courses = classic::generate(TJU_LIKE);
    assert_eq!(5, courses.len());
    let discrete = courses
        .iter()
        .find(|c| c.name == "离散数学")
        .expect("离散数学");
    assert_eq!(
        ("张老师", "23楼506"),
        (discrete.teacher.as_str(), discrete.room.as_str())
    );
}

#[test]
fn index_expr_maps_to_day_and_node_one_based() {
    let courses = classic::generate(TJU_LIKE);
    let discrete: Vec<_> = courses.iter().filter(|c| c.name == "离散数学").collect();
    assert_eq!(1, discrete.len());
    assert_eq!(
        (4, 1, 2),
        (
            discrete[0].day,
            discrete[0].start_node,
            discrete[0].end_node
        )
    );
}

#[test]
fn week_bitmap_index_i_equals_week_i_no_off_by_one() {
    let courses = classic::generate(TJU_LIKE);
    let discrete = courses
        .iter()
        .find(|c| c.name == "离散数学")
        .expect("离散数学");
    assert_eq!(
        (9, 9, 0),
        (discrete.start_week, discrete.end_week, discrete.course_type)
    );
}

#[test]
fn sparse_bitmap_weeks_expand_to_per_week_rows() {
    let courses = classic::generate(TJU_LIKE);
    let prog: Vec<_> = courses
        .iter()
        .filter(|c| c.name == "程序设计原理")
        .collect();
    assert_eq!(
        vec![13, 15, 17, 19],
        prog.iter().map(|c| c.start_week).collect::<Vec<_>>()
    );
    assert!(prog
        .iter()
        .all(|c| c.day == 2 && c.start_node == 3 && c.end_node == 3));
}

#[test]
fn parses_literal_string_args_teacher_is_quoted_directly() {
    let courses = classic::generate(LITERAL_LIKE);
    assert_eq!(1, courses.len());
    let lan = &courses[0];
    assert_eq!("局域网与城域网(G0102030.01)", lan.name);
    assert_eq!(
        ("韦老师", "A108"),
        (lan.teacher.as_str(), lan.room.as_str())
    );
    assert_eq!(
        (1, 1, 2, 9, 9, 0),
        (
            lan.day,
            lan.start_node,
            lan.end_node,
            lan.start_week,
            lan.end_week,
            lan.course_type
        )
    );
}

#[test]
fn unit_count_is_read_from_page_not_hardcoded() {
    let courses = classic::generate(LITERAL_LIKE);
    assert_eq!(1, courses[0].start_node);
}

#[test]
fn parses_course_name_lesson_no_expression_as_4th_arg() {
    let sufe = r#"<script>
var table0 = new CourseTable(2026,401);
var unitCount = 12;
var activity=null;
    var teachers = [{id:9,name:"陈老师",lab:false}];
    var actTeachers = [{id:9,name:"陈老师",lab:false}];
    activity = new TaskActivity(actTeacherId.join(','),actTeacherName.join(','),"20401(X090101.01)",this.courseNameLessonNo,"4002","会计学院201","00000000010000000000000000000000000000000000000000000",null,"","","","","");
    index =4*unitCount+0;
    table0.activities[index][table0.activities[index].length]=activity;
    index =4*unitCount+1;
    table0.activities[index][table0.activities[index].length]=activity;
var courseNameLessonNo = "会计学原理(ACCT1001)";
table0.marshalTable(2,1,21);
</script>"#;
    let courses = classic::generate(sufe);
    assert_eq!(1, courses.len());
    assert_eq!(
        ("会计学原理(ACCT1001)", 5, 1, 2, "陈老师"),
        (
            courses[0].name.as_str(),
            courses[0].day,
            courses[0].start_node,
            courses[0].end_node,
            courses[0].teacher.as_str()
        )
    );
}

#[test]
fn activity_with_negative_one_teacher_marker_is_skipped() {
    let bad = r#"<script>
var table0 = new CourseTable(2025,1);
var unitCount = 12;
var activity=null;
    activity = new TaskActivity("","-1","","停课数据","","","00000000100000000000000000000000000000000000000000000",null,"","","","","");
    index =0*unitCount+0;
    table0.activities[index][table0.activities[index].length]=activity;
    var teachers = [{id:1,name:"好老师",lab:false}];
    var actTeachers = [{id:1,name:"好老师",lab:false}];
    activity = new TaskActivity(actTeacherId.join(','),actTeacherName.join(','),"1(01)","正常课程","11","教1-101","00000000100000000000000000000000000000000000000000000",null,"","","","","");
    index =1*unitCount+0;
    table0.activities[index][table0.activities[index].length]=activity;
table0.marshalTable(2,1,21);
</script>"#;
    let courses = classic::generate(bad);
    assert_eq!(1, courses.len());
    assert_eq!("正常课程", courses[0].name);
}

#[test]
fn suspended_class_room_value_excludes_that_week_row() {
    let suspended = r#"<script>
var table0 = new CourseTable(2025,2);
var unitCount = 12;
var activity=null;
    activity = new TaskActivity("1","王老师","2(02)","课程甲","100","停课","00000000100000000000000000000000000000000000000000000",null,"","","","","");
    index =2*unitCount+0;
    table0.activities[index][table0.activities[index].length]=activity;
table0.marshalTable(2,1,21);
</script>"#;
    assert!(classic::generate(suspended).is_empty());
}

#[test]
fn numeric_index_form_is_converted_via_unit_count_modulo() {
    let numeric = r#"<script>
var table0 = new CourseTable(2025,3);
var unitCount = 12;
var activity=null;
    activity = new TaskActivity("2","赵老师","3(03)","课程乙","101","教2-201","00000000100000000000000000000000000000000000000000000",null,"","","","","");
    index =26;
    table0.activities[index][table0.activities[index].length]=activity;
table0.marshalTable(2,1,21);
</script>"#;
    let courses = classic::generate(numeric);
    assert_eq!(1, courses.len());
    assert_eq!((3, 3), (courses[0].day, courses[0].start_node));
}

#[test]
fn page_without_task_activity_yields_empty_list() {
    let empty = r#"<html><body><table id="manualArrangeCourseTable"></table>
<script>var table0 = new CourseTable(2025,4); var unitCount = 12; table0.marshalTable(2,1,21);</script>
</body></html>"#;
    assert!(classic::generate(empty).is_empty());
    assert_eq!(0, classic_eams::confidence(empty));
}

#[test]
fn course_name_containing_comma_survives_arg_splitting() {
    let comma = r#"<script>
var table0 = new CourseTable(2025,5);
var unitCount = 12;
var activity=null;
    activity = new TaskActivity("3","钱老师","4(04)","概率论与数理统计,上","102","教3-301","00000000100000000000000000000000000000000000000000000",null,"","","","","");
    index =0*unitCount+4;
    table0.activities[index][table0.activities[index].length]=activity;
table0.marshalTable(2,1,21);
</script>"#;
    assert_eq!("概率论与数理统计,上", classic::generate(comma)[0].name);
}

#[test]
fn confidence_anchors_table_plus_task_activity_plus_unit_count() {
    assert_eq!(95, classic_eams::confidence(TJU_LIKE));
    let partial =
        r#"<script>activity = new TaskActivity("1","t","c","n","r","p","01",null);</script>"#;
    let c = classic_eams::confidence(partial);
    assert!((50..=79).contains(&c), "{c}");
}

#[test]
fn matched_features_reports_script_anchors() {
    let feats = classic_eams::matched_features(TJU_LIKE);
    assert!(feats.iter().any(|f| f.contains("TaskActivity")));
    assert!(feats.iter().any(|f| f.contains("manualArrangeCourseTable")));
}

#[test]
fn trailing_course_code_parenthetical_is_preserved_verbatim_for_uestc() {
    let uestc = r#"<script>
var table0 = new CourseTable(2025,1);
var unitCount = 12;
var activity=null;
    activity = new TaskActivity("1","王老师","2(02)","大学物理Ⅱ(D1200440.18)","100","教1-101","00000000100000000000000000000000000000000000000000000",null,"","","","","");
    index =2*unitCount+0;
    table0.activities[index][table0.activities[index].length]=activity;
table0.marshalTable(2,1,21);
</script>"#;
    let courses = classic::generate(uestc);
    assert_eq!(1, courses.len());
    assert_eq!("大学物理Ⅱ(D1200440.18)", courses[0].name);
}

#[test]
fn brackets_in_task_activity_name_field_are_preserved_verbatim() {
    let page = r#"<script>
var table0 = new CourseTable(2025,1);
var unitCount = 12;
var activity=null;
    activity = new TaskActivity("1","A","x","市场营销学(理论)","100","R1","00000000100000000000000000000000000000000000000000000",null,"","","","","");
    index =1*unitCount+0;
    table0.activities[index][table0.activities[index].length]=activity;
    activity = new TaskActivity("1","B","x","数据库实验(上机)","100","R2","00000000100000000000000000000000000000000000000000000",null,"","","","","");
    index =1*unitCount+1;
    table0.activities[index][table0.activities[index].length]=activity;
    activity = new TaskActivity("1","C","x","《红楼梦》导读","100","R3","00000000100000000000000000000000000000000000000000000",null,"","","","","");
    index =1*unitCount+2;
    table0.activities[index][table0.activities[index].length]=activity;
table0.marshalTable(2,1,21);
</script>"#;
    let courses = classic::generate(page);
    assert_eq!(3, courses.len());
    assert_eq!("市场营销学(理论)", courses[0].name);
    assert_eq!("数据库实验(上机)", courses[1].name);
    assert_eq!("《红楼梦》导读", courses[2].name);
}

// ══ NBCC / 南开 fixture ══

#[test]
fn nbcc_success_sample_join_lookup_literal_teacher_numeric_index_three_blocks() {
    let page = fixture("nbcc-course-table-action.html");
    let courses = classic::generate(&page);
    assert_eq!(
        21,
        courses.len(),
        "三块按周展开总行数不符: {}",
        courses.len()
    );

    let pe: Vec<_> = courses
        .iter()
        .filter(|c| c.name == "体育健康-1(020D01G35)")
        .collect();
    assert_eq!(12, pe.len());
    assert_eq!(
        ("赵老师/钱老师", "体育馆-201乒乓球馆"),
        (pe[0].teacher.as_str(), pe[0].room.as_str())
    );
    assert_eq!((4, 3, 4), (pe[0].day, pe[0].start_node, pe[0].end_node));
    assert_eq!(
        vec![5, 6, 7, 8, 10, 11, 12, 13, 14, 15, 16, 17],
        pe.iter().map(|c| c.start_week).collect::<Vec<_>>()
    );
    assert!(pe.iter().all(|c| c.start_week == c.end_week));
    assert!(pe.iter().all(|c| c.course_type == 0));

    let mao: Vec<_> = courses
        .iter()
        .filter(|c| c.name.starts_with("毛泽东思想"))
        .collect();
    assert_eq!(5, mao.len());
    assert_eq!("孙老师", mao[0].teacher);
    assert_eq!(
        (1, 10, 11),
        (mao[0].day, mao[0].start_node, mao[0].end_node)
    );
    assert_eq!(
        vec![1, 3, 5, 7, 9],
        mao.iter().map(|c| c.start_week).collect::<Vec<_>>()
    );

    let math: Vec<_> = courses
        .iter()
        .filter(|c| c.name.starts_with("高等数学"))
        .collect();
    assert_eq!(4, math.len());
    assert_eq!("李老师", math[0].teacher);
    assert_eq!(
        (4, 7, 7),
        (math[0].day, math[0].start_node, math[0].end_node)
    );
    assert_eq!(
        vec![2, 4, 6, 8],
        math.iter().map(|c| c.start_week).collect::<Vec<_>>()
    );
}

#[test]
fn nbcc_success_sample_unit_count_comes_from_page_not_hardcoded() {
    let page = fixture("nbcc-course-table-action.html");
    let rewritten = page.replace("var unitCount = 12;", "var unitCount = 13;");
    assert_ne!(rewritten, page, "改写锚必须命中(fixture 漂移预警)");
    let courses = classic::generate(&rewritten);
    let math = courses
        .iter()
        .find(|c| c.name.starts_with("高等数学"))
        .expect("高等数学");
    assert_eq!((4, 4), (math.day, math.start_node));
    let pe = courses
        .iter()
        .find(|c| c.name == "体育健康-1(020D01G35)")
        .expect("体育");
    assert_eq!((4, 3), (pe.day, pe.start_node));
}

#[test]
fn nbcc_success_sample_confidence_95_five_anchors() {
    let page = fixture("nbcc-course-table-action.html");
    assert_eq!(95, classic_eams::confidence(&page));
    assert_eq!(
        vec![
            "table#manualArrangeCourseTable",
            "new TaskActivity(...)",
            "var unitCount = N",
            "table0.marshalTable",
            "courseTableForStd"
        ],
        classic_eams::matched_features(&page)
    );
    assert_eq!(
        classic::generate(&page),
        parser_for("classic_eams", &page)
            .expect("parserFor")
            .courses
    );
}

#[test]
fn nankai_success_sample_confidence_95_and_both_arrangements_retained() {
    let page = fixture("nankai-course-table-action.html");
    assert_eq!(95, classic_eams::confidence(&page));
    assert_eq!(
        vec![
            "table#manualArrangeCourseTable",
            "new TaskActivity(...)",
            "var unitCount = N",
            "table0.marshalTable",
            "courseTableForStd"
        ],
        classic_eams::matched_features(&page)
    );
    let courses = classic::generate(&page);
    let mut expected = Vec::new();
    for week in [5, 6, 7, 8, 10, 11, 12, 13, 14, 15, 16, 17] {
        expected.push(jc(
            "数学分析A(100101G1)",
            "伯苓楼-101",
            "李老师/王老师",
            1,
            2,
            2,
            week,
            week,
        ));
        expected.push(jc(
            "数学分析A(100101G1)",
            "伯苓楼-101",
            "李老师/王老师",
            4,
            10,
            10,
            week,
            week,
        ));
    }
    for week in 1..=10 {
        expected.push(jc(
            "高等代数B(100202G2)",
            "省身楼-205",
            "张老师",
            2,
            5,
            5,
            week,
            week,
        ));
    }
    expected.push(jc(
        "形势与政策(100303G3)",
        "主楼-报告厅",
        "陈老师",
        4,
        7,
        7,
        20,
        20,
    ));
    assert_eq!(35, courses.len());
    let a: BTreeSet<String> = courses.iter().map(|c| format!("{c:?}")).collect();
    let b: BTreeSet<String> = expected.iter().map(|c| format!("{c:?}")).collect();
    assert_eq!(b, a);
}

#[test]
fn nbcc_empty_shell_zero_courses_zero_confidence() {
    let page = fixture("nbcc-empty-shell.html");
    assert_eq!(0, classic_eams::confidence(&page));
    assert!(classic::generate(&page).is_empty());
    let (best, _) = select_best(&page, None);
    assert!(best.is_empty(), "全链裁决必须拒收空壳: {best:?}");
}

#[test]
fn nbcc_shuwei_mixed_json_classic_zero_anchor_shuwei_hits() {
    let json = fixture("nbcc-shuwei-mixed.json");
    assert_eq!(0, classic_eams::confidence(&json));
    assert!(classic::generate(&json).is_empty());
    // JwShuweiParser 接线归 jw-2; core 侧 parseShuwei/markers 锚先锁,
    // selectBest 裁决赢家断言待 shuwei 键接线后补(报告记档)。
    let markers = &sleepy_core::wakeup::compat::shuwei::MARKERS;
    assert_eq!(90, sleepy_core::wakeup::compat::confidence(&json, markers));
    assert_eq!(
        2,
        sleepy_core::wakeup::compat::shuwei::generate(&json).len()
    );
}

// ══ JwNbccOccurrenceParityTest(1 例): 38 period occurrences 全集双路 ══

#[test]
fn nbcc_fixture_and_declared_registry_preserve_all_38_period_occurrences() {
    let html = fixture("nbcc-course-table-action.html");
    type Occ = (String, String, String, i32, i32, i32);
    let mut expected: Vec<Occ> = Vec::new();
    for week in [5, 6, 7, 8, 10, 11, 12, 13, 14, 15, 16, 17] {
        for node in 3..=4 {
            expected.push((
                "体育健康-1(020D01G35)".into(),
                "赵老师/钱老师".into(),
                "体育馆-201乒乓球馆".into(),
                week,
                4,
                node,
            ));
        }
    }
    for week in [1, 3, 5, 7, 9] {
        for node in 10..=11 {
            expected.push((
                "毛泽东思想和中国特色社会主义理论体系概论(032A04C02)".into(),
                "孙老师".into(),
                "教学楼-101".into(),
                week,
                1,
                node,
            ));
        }
    }
    for week in [2, 4, 6, 8] {
        expected.push((
            "高等数学(下)(032A04C03)".into(),
            "李老师".into(),
            "教学楼-202".into(),
            week,
            4,
            7,
        ));
    }
    let expand = |courses: &[Course]| -> Vec<Occ> {
        let mut out = Vec::new();
        for c in courses {
            for week in c.start_week..=c.end_week {
                if c.course_type != 0 && week % 2 != c.course_type % 2 {
                    continue;
                }
                for node in c.start_node..=c.end_node {
                    out.push((
                        c.name.clone(),
                        c.teacher.clone(),
                        c.room.clone(),
                        week,
                        c.day,
                        node,
                    ));
                }
            }
        }
        out
    };
    let expected_set: BTreeSet<Occ> = expected.iter().cloned().collect();
    for courses in [
        classic::generate(&html),
        select_best(&html, Some("classic_eams")).0,
    ] {
        let actual = expand(&courses);
        assert_eq!(38, actual.len());
        let actual_set: BTreeSet<Occ> = actual.into_iter().collect();
        assert_eq!(expected_set, actual_set);
    }
}

// ══ JwClassicEamsStringLiteralTest ══

#[test]
fn literal_fields_decode_escaped_unicode_quotes_and_backslashes_exactly_once() {
    // 源串自基线 Kotlin raw 串逐字导出(\u 不预解码, JS 解析层解码一次)。
    let source = r#"<script>var unitCount=12;
            activity=new TaskActivity("T1",'O\'Neil',"C1","\u6570\u5b66,\"实验\"\\一","R1","A\\B\u6559室","01");
            index=2*unitCount+4; table0.marshalTable(2,1,20);</script>"#;
    assert_eq!(
        vec![jc("数学,\"实验\"\\一", "A\\B教室", "O'Neil", 3, 5, 5, 1, 1)],
        classic::generate(source)
    );
}

#[test]
fn teacher_array_json_names_use_decoded_values() {
    // 源串自基线 Kotlin raw 串逐字导出(\u 不预解码, JS 解析层解码一次)。
    let source = r#"<script>var unitCount=12;
            var actTeachers=[{"name":"\u7532老师"},{"name":"乙\\老师"}];
            activity=new TaskActivity(actTeacherId.join(','),actTeacherName.join(','),"C1","代数","R1","A101","001");
            index=1*unitCount+2; table0.marshalTable(2,1,20);</script>"#;
    assert_eq!(
        vec![jc("代数", "A101", "甲老师/乙\\老师", 2, 3, 3, 2, 2)],
        classic::generate(source)
    );
}

#[test]
fn name_expression_resolves_its_quoted_declaration_without_truncating_escaped_quotes() {
    // 源串自基线 Kotlin raw 串逐字导出(\u 不预解码, JS 解析层解码一次)。
    let source = r#"<script>var unitCount=12;
            var courseNameLessonNo='\u6982率论\'实验\'';
            activity=new TaskActivity("T1","甲","C1",this.courseNameLessonNo,"R1","A101","01");
            index=0*unitCount+0; table0.marshalTable(2,1,20);</script>"#;
    assert_eq!(
        vec![jc("概率论'实验'", "A101", "甲", 1, 1, 1, 1, 1)],
        classic::generate(source)
    );
}

#[test]
fn escaped_cancellation_and_literal_backslash_sequences_keep_their_separate_meanings() {
    // 源串自基线 Kotlin raw 串逐字导出(\u 不预解码, JS 解析层解码一次)。
    let source = r#"<script>var unitCount=12;
            activity=new TaskActivity("T1","甲","C1","停课记录","R1","\u505c\u8bfe","01");
            index=0*unitCount+0;
            activity=new TaskActivity("T1","甲","C2","\\u6570","R1","A101","001");
            index=0*unitCount+2; table0.marshalTable(2,1,20);</script>"#;
    assert_eq!(
        vec![jc("\\u6570", "A101", "甲", 1, 3, 3, 2, 2)],
        classic::generate(source)
    );
}

// ══ JwClassicEamsOccurrenceTest ══

fn page(indices: &str, name: &str) -> String {
    format!(
        "<table id=\"manualArrangeCourseTable\"></table><script>\nvar unitCount = 12;\nactivity = new TaskActivity(\"1\",\"教师甲\",\"C01\",{name},\"R01\",\"教室甲\",\"0101\",null);\n{indices}\ntable0.marshalTable(2,1,20);\n</script>"
    )
}

fn occurrences(source: &str) -> BTreeSet<(i32, i32, i32)> {
    classic::generate(source)
        .iter()
        .flat_map(|c| {
            (c.start_week..=c.end_week).flat_map(move |week| {
                (c.start_node..=c.end_node).map(move |node| (week, c.day, node))
            })
        })
        .collect()
}

#[test]
fn one_activity_retains_every_weekday_and_disconnected_period() {
    let source = page("index = 0*unitCount+0;\nindex = 0*unitCount+1;\nindex = 0*unitCount+4;\nindex = 0*unitCount+5;\nindex = 2*unitCount+2;\nindex = 2*unitCount+3;", "\"离散数学\"");
    let expected: BTreeSet<(i32, i32, i32)> = [1, 3]
        .into_iter()
        .flat_map(|week| {
            [(1, 1), (1, 2), (1, 5), (1, 6), (3, 3), (3, 4)].map(|(day, node)| (week, day, node))
        })
        .collect();
    assert_eq!(expected, occurrences(&source));
}

#[test]
fn single_quoted_comma_and_parentheses_remain_inside_course_name() {
    let courses = classic::generate(&page("index = 1*unitCount+2;", "'概率论,下(实验)'"));
    assert_eq!(2, courses.len());
    assert!(courses
        .iter()
        .all(|c| c.name == "概率论,下(实验)" && c.teacher == "教师甲" && c.room == "教室甲"));
}

#[test]
fn duplicate_assignments_do_not_duplicate_occurrences_or_bridge_gaps() {
    let source = page("index = 25; index = 25; index = 28;", "\"离散数学\"");
    let expected: BTreeSet<(i32, i32, i32)> = [(1, 3, 2), (1, 3, 5), (3, 3, 2), (3, 3, 5)]
        .into_iter()
        .collect();
    assert_eq!(expected, occurrences(&source));
}

#[test]
fn missing_teacher_does_not_discard_a_scheduled_class() {
    let source = page("index = 0*unitCount+0;", "\"离散数学\"").replace("\"教师甲\"", "\"\"");
    let courses = classic::generate(&source);
    assert_eq!(2, courses.len());
    assert!(courses.iter().all(|c| c.teacher.is_empty()));
}

#[test]
fn each_course_name_expression_uses_its_own_preceding_declaration() {
    let source = r#"<script>var unitCount = 12;
var courseNameLessonNo = "课程甲";
activity = new TaskActivity("1","教师甲","C1",this.courseNameLessonNo,"R1","教室甲","01",null);
index = 0*unitCount+0;
var courseNameLessonNo = "课程乙";
activity = new TaskActivity("2","教师乙","C2",this.courseNameLessonNo,"R2","教室乙","001",null);
index = 1*unitCount+2;
table0.marshalTable(2,1,20);</script>"#;
    assert_eq!(
        vec![
            jc("课程甲", "教室甲", "教师甲", 1, 1, 1, 1, 1),
            jc("课程乙", "教室乙", "教师乙", 2, 3, 3, 2, 2)
        ],
        classic::generate(source)
    );
}

// ══ JwClassicEamsInputIntegrityTest ══

fn integrity_page(bitmap: &str, unit_count: i32, indices: &str) -> String {
    format!("<script>var unitCount={unit_count};\nactivity=new TaskActivity(\"T1\",\"甲\",\"C1\",\"数学\",\"R1\",\"A101\",\"{bitmap}\");\n{indices} table0.marshalTable(2,1,20);</script>")
}

#[test]
fn corrupt_binary_week_strings_cannot_yield_partial_believable_weeks() {
    for bitmap in ["01x1", "01 1", "1-16", "111111111111111111111118"] {
        assert!(
            classic::generate(&integrity_page(bitmap, 12, "index=0*unitCount+0;")).is_empty(),
            "{bitmap}"
        );
    }
}

#[test]
fn zero_unit_count_and_invalid_coordinates_cannot_enter_the_import_draft() {
    assert!(classic::generate(&integrity_page("0111", 0, "index=1;")).is_empty());
    assert!(classic::generate(&integrity_page(
        "0111",
        12,
        "index=7*unitCount+0; index=0*unitCount+12;"
    ))
    .is_empty());
}

#[test]
fn teacher_array_resolves_beyond_arbitrary_text_window_and_supports_quoted_keys() {
    let source = integrity_page("0111", 12, "index=0*unitCount+0;")
        .replace("activity=new", &format!("var actTeachers=[{{'id':1,'name':'甲'}},{{\"name\":\"乙\"}}];\n/*{}*/\nactivity=new", "注".repeat(2600)))
        .replace("\"T1\",\"甲\"", "actTeacherId.join(','),actTeacherName.join(',')");
    assert_eq!(
        (1..=3)
            .map(|w| jc("数学", "A101", "甲/乙", 1, 1, 1, w, w))
            .collect::<Vec<_>>(),
        classic::generate(&source)
    );
}

#[test]
fn explicit_numeric_multiplier_is_evaluated_before_decoding_linear_position() {
    assert_eq!(
        (1..=3)
            .map(|w| jc("数学", "A101", "甲", 2, 3, 3, w, w))
            .collect::<Vec<_>>(),
        classic::generate(&integrity_page("0111", 12, "index=1*14+0;"))
    );
}

// ══ ClassicEamsWebVpnTest ══

#[test]
fn initial_desktop_ua_only_nbcc_q1_portal_shape_is_true() {
    let school = |url: &str, ty: Option<&str>, enable_fetch: bool| School {
        url: url.to_string(),
        ty: ty.map(str::to_string),
        enable_fetch,
        ..School::new("测", "测试校", url, ty)
    };
    assert!(classic_eams::initial_desktop_ua(&school(
        "https://webvpn.nbcc.edu.cn/login",
        Some("classic_eams"),
        true
    )));
    assert!(classic_eams::initial_desktop_ua(&school(
        "https://webvpn.nbcc.edu.cn/https/77726476/eams/courseTableForStd.action",
        Some("classic_eams"),
        true
    )));
    assert!(!classic_eams::initial_desktop_ua(&school(
        "https://jwgl.webvpn.nbcc.cn/eams/courseTableForStd.action",
        Some("classic_eams"),
        true
    )));
    assert!(!classic_eams::initial_desktop_ua(&school(
        "https://jwgl.hpu.edu.cn/eams/courseTableForStd.action",
        Some("classic_eams"),
        false
    )));
    assert!(!classic_eams::initial_desktop_ua(&school(
        "https://webvpn.other.edu.cn/login",
        Some("classic_eams"),
        true
    )));
    assert!(!classic_eams::initial_desktop_ua(&school(
        "https://webvpn.nbcc.edu.cn/login",
        Some("shuwei_json"),
        true
    )));
    assert!(!classic_eams::initial_desktop_ua(&school(
        "",
        Some("classic_eams"),
        true
    )));
    assert!(!classic_eams::initial_desktop_ua(&school(
        "ht tp://bad url",
        Some("classic_eams"),
        true
    )));
}

// ══ G9 classic 追加单元: resolve_teachers 安卓构造词法负例锁 ══
// 基线 JwClassicEamsParser.kt:207 names() = runCatching { JSONArray(raw) }.getOrNull()
// ?: return null — 对象尾逗号/NaN 构造期抛 → names null; resolveTeachers 回退链
// (value?.let { names(it,true) } ?: 继续) 最终 :236 orEmpty() → 教师空串, 课程仍产出。
// JVM strict_array 收这些输入 → 教师字段错误解析出名字(红)。与 ecupl_script 的
// 整表回退不同: 这里是 resolveTeachers 的基线回退行为(orEmpty, 非丢课)。

fn teacher_page(act_teachers: &str) -> String {
    format!(
        r#"<script>
var table0 = new CourseTable(2025,98);
var unitCount = 12;
var index=0;
var activity=null;
    var actTeachers = {act_teachers};
    var actTeacherId = [];
    var actTeacherName = [];
    for (var i = 0; i < actTeachers.length; i++) {{
            actTeacherId.push(actTeachers[i].id);
            actTeacherName.push(actTeachers[i].name);
    }}
    activity = new TaskActivity(actTeacherId.join(','),actTeacherName.join(','),"20001(100101G1)","数学分析A(100101G1)","701","伯苓楼-101","0000011110111111110000000000000000000000000000",null,null,"","","");
    index =0*unitCount+1;
    table0.activities[index][table0.activities[index].length]=activity;
table0.marshalTable(2,1,21);
</script>"#
    )
}

#[test]
fn classic_teachers_object_trailing_comma_falls_back_to_empty_teacher_via_registry() {
    // 对象尾逗号 → JSONArray 构造抛 → names null → orEmpty: 教师空, 课程保留。
    let ok = teacher_page(r#"[{id:1,name:"李老师",lab:false},{id:2,name:"王老师",lab:false}]"#);
    let expected = classic::generate(&ok);
    assert!(!expected.is_empty(), "正例对照前提: 页面可产课");
    assert!(
        expected.iter().all(|c| c.teacher == "李老师/王老师"),
        "正例对照: names 正常 join 出双教师, 实际 {:?}",
        expected
            .iter()
            .map(|c| c.teacher.as_str())
            .collect::<Vec<_>>()
    );
    // 对象尾逗号 → JSONArray 构造抛 → names null → orEmpty: 教师空, 课程保留。
    let bad = teacher_page(r#"[{id:1,name:"李老师",lab:false},]"#);
    let direct = classic::generate(&bad);
    assert_eq!(expected.len(), direct.len(), "基线 orEmpty 回退不丢课");
    assert!(
        direct.iter().all(|c| c.teacher.is_empty()),
        "对象尾逗号 → 构造失败 → 教师回退空串(基线 :207/:236), 实际 {:?}",
        direct
            .iter()
            .map(|c| c.teacher.as_str())
            .collect::<Vec<_>>()
    );
    let via_registry = parser_for("classic_eams", &bad).unwrap().courses;
    assert_eq!(expected.len(), via_registry.len());
    assert!(
        via_registry.iter().all(|c| c.teacher.is_empty()),
        "registry classic_eams 分派必须吃到新词法, 实际 {:?}",
        via_registry
            .iter()
            .map(|c| c.teacher.as_str())
            .collect::<Vec<_>>()
    );
    // NaN 同层构造抛。
    let nan = teacher_page(r#"[{id:1,name:NaN,lab:false}]"#);
    let direct = classic::generate(&nan);
    assert_eq!(expected.len(), direct.len());
    assert!(
        direct.iter().all(|c| c.teacher.is_empty()),
        "NaN → 构造失败 → 教师空串, 实际 {:?}",
        direct
            .iter()
            .map(|c| c.teacher.as_str())
            .collect::<Vec<_>>()
    );
}
