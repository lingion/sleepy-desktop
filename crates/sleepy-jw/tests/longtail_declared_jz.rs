//! DeclaredJinZhi 五键族: JwDeclaredJinZhiAliasesTest 5(kg_zx 归 jw-3 已收口) /
//! JwJinZhiFallbackBoundaryTest 4 / JwJinZhiWistXmuOccurrenceTest 5
//! (含 jw-4 悬空 XMU 2 例, 本批落地)。基线 b356e2349;
//! JwDeclaredJinZhiParser(JwDeclaredJinZhiParser.kt 13 行)的 sleepy-jw 接缝:
//! jz_1→parseJzHtml / jz_x→parseJzX / wist→parseJzWist / xmu→parseJzXmu /
//! swjtu_post→parseJzNativeChain; confidence/matchedFeatures 继承 JwParser
//! 基类默认 0/空。parseHtmlStatic/assertDeclaredHtmlFrame 属宿主层, 记档。

use sleepy_jw::catalog::School;
use sleepy_jw::course::Course;
use sleepy_jw::draft::{JwImportDraftCodec, JwImportDraftSnapshot};
use sleepy_jw::parsers::declared_jz;
use sleepy_jw::parsers::jz;
use sleepy_jw::registry::{parser_for, select_best};

fn course(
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

fn weeks_courses(
    name: &str,
    room: &str,
    teacher: &str,
    day: i32,
    sn: i32,
    en: i32,
    weeks: &[i32],
) -> Vec<Course> {
    weeks
        .iter()
        .map(|w| course(name, room, teacher, day, sn, en, *w, *w))
        .collect()
}

/// 基线 verify(): parserFor == selectBest(declared) == 草稿 codec 往返。
fn verify(ty: &str, source: &str, expected: &[Course]) {
    assert_eq!(
        expected,
        parser_for(ty, source).unwrap().courses,
        "parserFor {ty}"
    );
    assert_eq!(expected, select_best(source, Some(ty)).0, "selectBest {ty}");
    let snapshot = JwImportDraftSnapshot {
        school: School {
            sort_key: "T".into(),
            name: "声明协议回归".into(),
            ty: Some(ty.into()),
            ..Default::default()
        },
        courses: expected.to_vec(),
        ..Default::default()
    };
    let restored = JwImportDraftCodec::from_json(&JwImportDraftCodec::to_json(&snapshot)).unwrap();
    assert_eq!(expected, restored.courses, "draft {ty}");
}

// ─── JwDeclaredJinZhiAliasesTest ─────────────────────────

#[test]
fn jz_one_reads_only_course_form_table() {
    let source = "<table id='CourseFormTable'><tr><td>数学<br>1-3周<br>第3-4节<br>王老师<br>A</td></tr></table>";
    verify(
        "jz_1",
        source,
        &[course("数学", "A", "王老师", 1, 3, 4, 1, 3)],
    );
    verify("jz_x", source, &[]);
}

#[test]
fn jz_x_keeps_own_field_order() {
    let source = "<table class='wut_tablex'><tr><td data-role='course' data-week='4'><div><i></i><b>《材料》</b><p>王老师&nbsp;2,6周&nbsp;第5节&nbsp;A</p></div></td></tr></table>";
    verify(
        "jz_x",
        source,
        &weeks_courses("材料", "A", "王老师", 4, 5, 5, &[2, 6]),
    );
    verify("jz_1", source, &[]);
}

#[test]
fn wist_keeps_noon_and_sparse_weeks() {
    let source = "<table><tr><td data-role='item' data-week='2'><div class='mtt_arrange_item'><div class='mtt_item_kcmc'>船舶实验</div><div class='mtt_item_jxbmc'>王老师</div><div class='mtt_item_bjmc'>船舶一班</div><div class='mtt_item_room'>1-5单周，9周，中1-中2，船舶实验室</div></div></td></tr></table>";
    verify(
        "wist",
        source,
        &weeks_courses("船舶实验", "船舶实验室", "王老师", 2, 5, 6, &[1, 3, 5, 9]),
    );
    verify("xmu", source, &[]);
}

#[test]
fn xmu_reads_only_arranged_bitmap() {
    let source = r#"<script>var scheduleList=[{"KCM":"数学","SKJS":"王老师","SKDD":"A","SKZC":"10101","KSJC":3,"JSJC":4,"SKXQ":7}];var notArrangedList=[];</script>"#;
    verify(
        "xmu",
        source,
        &weeks_courses("数学", "A", "王老师", 7, 3, 4, &[1, 3, 5]),
    );
    verify("wist", source, &[]);
}

#[test]
fn swjtu_post_uses_native_jin_zhi_chain() {
    let source = "<table id='jsTbl_123'><tr><td xq='5' jc='7' rowspan='3'><div class='arrage'><p>研</p><p>第2-6双周(王老师)</p><p>研讨(教学班)</p><p>A</p><p>面授讲课</p></div></td></tr></table>";
    let mut expected = course("研讨", "A", "王老师", 5, 7, 9, 2, 6);
    expected.course_type = 2;
    verify("swjtu_post", source, &[expected]);
    verify("jz_1", source, &[]);
}

// ─── JwJinZhiFallbackBoundaryTest ────────────────────────

const BROKEN_POST: &str = r#"<table id="jsTbl_bad"><tr><td xq="5" jc="7" rowspan="3"><div class="arrage"><p>研</p><p>第999999999999999999999周(甲老师)</p><p>坏安排(教学班)</p><p>A</p><p>面授讲课</p></div></td></tr></table>"#;
const XMU_SCRIPT: &str = r#"<script>var scheduleList=[{"KCM":"材料力学","SKJS":"乙老师","SKDD":"B202","SKZC":"10101","KSJC":3,"JSJC":4,"SKXQ":7}];var notArrangedList=[];</script>"#;

#[test]
fn early_native_failure_does_not_hide_later_valid_schedule() {
    let expected = weeks_courses("材料力学", "B202", "乙老师", 7, 3, 4, &[1, 3, 5]);
    let source = format!("{BROKEN_POST}{XMU_SCRIPT}");
    for ty in ["jz", "swjtu_post"] {
        assert_eq!(expected, parser_for(ty, &source).unwrap().courses, "{ty}");
        assert_eq!(
            expected,
            select_best(&source, Some(ty)).0,
            "selectBest {ty}"
        );
    }
}

#[test]
fn failed_native_chain_keeps_its_parser_diagnostic() {
    for ty in ["jz", "swjtu_post"] {
        let out = parser_for(ty, BROKEN_POST).unwrap();
        assert!(out.courses.is_empty(), "{ty}");
        let exception = out.exception.unwrap_or_default();
        assert!(exception.contains("JinZhiPost"), "{ty}: {exception}");
        assert!(exception.contains("For input string"), "{ty}: {exception}");
    }
}

fn wist_source(weeks: &str) -> String {
    format!("<table><tr><td data-role=\"item\" data-week=\"2\" data-begin-unit=\"5\" data-end-unit=\"6\"><div class=\"mtt_arrange_item\"><div class=\"mtt_item_kcmc\">船舶实验</div><div class=\"mtt_item_jxbmc\">甲老师</div><div class=\"mtt_item_room\">{weeks},船舶实验室</div></div></td></tr></table>")
}

#[test]
fn wist_rejects_whole_bad_week_arrangement() {
    for weeks in [
        "1周,bad5周",
        "1周,5-2周",
        "1周,0周",
        "1周,367周",
        "1周,1-367周",
        "1周,999999999999999999999周",
    ] {
        verify("wist", &wist_source(weeks), &[]);
    }
}

#[test]
fn wist_keeps_independent_parity_and_sparse_week_fields() {
    verify(
        "wist",
        &wist_source("第1-5单周,8-10双周,13周"),
        &weeks_courses(
            "船舶实验",
            "船舶实验室",
            "甲老师",
            2,
            5,
            6,
            &[1, 3, 5, 8, 10, 13],
        ),
    );
}

// ─── JwJinZhiWistXmuOccurrenceTest(含 jw-4 悬空 XMU 2 例) ─

/// 基线 assertJinZhiImportRoutes: direct == selectBest(jz) == selectBest(无声明),
/// 非空时 confidence>=90 且 matchedFeatures 非空。
fn assert_jz_routes(source: &str) -> Vec<Course> {
    let direct = jz::generate(source);
    assert_eq!(
        direct,
        select_best(source, Some("jz")).0,
        "declared registry"
    );
    assert_eq!(direct, select_best(source, None).0, "automatic registry");
    if !direct.is_empty() {
        assert!(
            jz::confidence(source) >= 90,
            "native JZ page must have its own strong detection evidence"
        );
        assert!(
            !jz::matched_features(source).is_empty(),
            "native JZ page must explain its detection evidence"
        );
    }
    direct
}

#[test]
fn xmu_missing_and_noninteger_sections_do_not_invent_first_two_periods() {
    for fields in [
        "",
        "\"KSJC\":3",
        "\"JSJC\":4",
        "\"KSJC\":1.5,\"JSJC\":2",
        "\"KSJC\":0,\"JSJC\":2",
    ] {
        let extra = if fields.is_empty() {
            String::new()
        } else {
            format!(",{fields}")
        };
        let source = format!(
            r#"<script>var scheduleList = [{{"KCM":"课程","SKXQ":3,"SKZC":"10001"{extra}}}]; var notArrangedList=[];</script>"#
        );
        assert!(jz::generate(&source).is_empty(), "{fields}");
    }
}

#[test]
fn wist_joins_adjacent_sections_but_keeps_different_teachers_and_gaps() {
    let cell = |node: i32, teacher: &str| {
        format!(
        "<td data-role=\"item\" data-week=\"2\" data-begin-unit=\"{node}\" data-end-unit=\"{node}\"><div class=\"mtt_arrange_item\"><div class=\"mtt_item_kcmc\">实验</div><div class=\"mtt_item_jxbmc\">{teacher}</div><div class=\"mtt_item_room\">2周,A101</div></div></td>")
    };
    let source = format!(
        "<table><tr>{}{}{}{}</tr></table>",
        cell(3, "甲"),
        cell(4, "甲"),
        cell(6, "甲"),
        cell(5, "乙")
    );
    let mut expected = vec![
        course("实验", "A101", "甲", 2, 3, 4, 2, 2),
        course("实验", "A101", "甲", 2, 6, 6, 2, 2),
        course("实验", "A101", "乙", 2, 5, 5, 2, 2),
    ];
    let mut actual = assert_jz_routes(&source);
    expected.sort_by_key(|c| (c.start_node, c.teacher.clone()));
    actual.sort_by_key(|c| (c.start_node, c.teacher.clone()));
    assert_eq!(expected, actual);
}

#[test]
fn wist_maps_noon_labels_without_changing_course_name_to_class_name() {
    let source = "<table><tr><td data-role=\"item\" data-week=\"2\"><div class=\"mtt_arrange_item\"><div class=\"mtt_item_kcmc\">船舶实验</div><div class=\"mtt_item_jxbmc\">甲老师</div><div class=\"mtt_item_bjmc\">船舶一班</div><div class=\"mtt_item_room\">1-5单周，9周，中1-中2，备注，船舶实验室</div></div></td></tr></table>";
    assert_eq!(
        weeks_courses("船舶实验", "船舶实验室", "甲老师", 2, 5, 6, &[1, 3, 5, 9]),
        assert_jz_routes(source)
    );
}

#[test]
fn wist_attributes_override_numeric_room_line_section_token() {
    let source = "<table><tr><td data-role=\"item\" data-week=\"6\" data-begin-unit=\"7\" data-end-unit=\"8\"><div class=\"mtt_arrange_item\"><div class=\"mtt_item_kcmc\">训练</div><div class=\"mtt_item_jxbmc\">乙老师</div><div class=\"mtt_item_room\">2周,6周,3-4,B202</div></div></td></tr></table>";
    assert_eq!(
        weeks_courses("训练", "B202", "乙老师", 6, 7, 8, &[2, 6]),
        assert_jz_routes(source)
    );
}

#[test]
fn xmu_embedded_schedule_bitmap_starts_at_week_one_and_keeps_alternate_location() {
    let source = r#"<script>var scheduleList = [
        {"KCM":"高数","SKJS":"丙老师","SKDD":"","YPSJDD":"A303",
         "SKZC":"10101","KSJC":3,"JSJC":4,"SKXQ":7},
        {"KCM":"无课周","SKZC":"00000","KSJC":1,"JSJC":2,"SKXQ":1}
        ];
        var notArrangedList = [{"KCM":"未安排课","SKZC":"11111"}];</script>"#;
    assert_eq!(
        weeks_courses("高数", "A303", "丙老师", 7, 3, 4, &[1, 3, 5]),
        assert_jz_routes(source)
    );
}

// ─── 基类默认 confidence/matchedFeatures ─────────────────

#[test]
fn declared_jz_inherits_base_zero_confidence_and_empty_features() {
    let source = "<table id='CourseFormTable'><tr><td>数学<br>1-3周<br>第3-4节<br>王老师<br>A</td></tr></table>";
    for ty in ["jz_1", "jz_x", "wist", "xmu", "swjtu_post"] {
        assert_eq!(0, declared_jz::confidence(ty, source), "{ty}");
        assert!(declared_jz::matched_features(ty, source).is_empty(), "{ty}");
    }
}
