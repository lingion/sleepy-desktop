//! jw-5 容器韧性独立单元: JwTableContainerResilienceTest.kt(11 例, b356e2349)
//! 逐字搬入 + JwOld19ExplicitBoundsTest.kt 的 GLIET 行 15 显式单节 31 一例随此落地
//! (gliet 解析器已在 04a99d3, 本单元补齐其 Old19 归属)。
//! 六布局解析器 bfa/sdu/jxau/gdei/nua/dhu 均已接线;
//! courseTableCandidates 首选命中/重复取一/异课歧义整体拒绝语义在此锁。
//! parseHtmlStatic/assertDeclaredHtmlFrame 宿主层记档, parser_for/select_best 双锁。

use sleepy_jw::course::Course;
use sleepy_jw::draft::{JwImportDraftCodec, JwImportDraftSnapshot};
use sleepy_jw::registry::{parser_for, select_best};

const NOISE: &str = "<table id='menu'><tr><td>菜单</td><td>公告</td></tr></table>";

fn rows(cells: &[&str]) -> String {
    format!(
        "<tr>{}</tr>",
        cells
            .iter()
            .map(|c| format!("<td>{c}</td>"))
            .collect::<String>()
    )
}

fn bfa() -> String {
    format!(
        "<table id='studentRecordTable'>{}{}</table>",
        rows(&["课程", "教师", "周次", "星期", "节次", "教室"]),
        rows(&["专题", "甲", "1,3周", "3", "1,3", "A"]),
    )
}

fn sdu_header() -> String {
    rows(&["表头"; 12])
}

fn sdu() -> String {
    format!(
        "<table id='ysjddDataTableId'>{}{}</table>",
        sdu_header(),
        rows(&[
            "序号", "代码", "专题", "类别", "学分", "院系", "班级", "甲", "1,3周", "3", "1", "A"
        ]),
    )
}

fn jxau() -> String {
    format!(
        "<table id='KebiaoTable1'><tr><th>课表</th></tr><tr><th>星期</th></tr>\
         <tr><td class='left1'>星期三</td><td><dl><a>农业</a><dd>李</dd><dd>3-4(周)</dd><b>B</b></dl></td></tr>\
         {}</table>",
        "<tr><td class='left1'>星期一</td></tr>".repeat(6),
    )
}

fn gdei() -> String {
    format!(
        "<table>{}</table>",
        rows(&["第1,3节", "<div><span>专题</span><div><span>第1,3周</span></div><i>类别</i><span>A</span><span>甲</span></div>"]),
    )
}

fn nua() -> String {
    format!(
        "<table><tr><th>表头</th></tr>{}</table>",
        rows(&["专题", "甲", "学分", "1,3周 周三1,3", "A"]),
    )
}

fn dhu() -> String {
    format!(
        "<table>{}{}</table>",
        rows(&[
            "节次",
            "星期一",
            "星期二",
            "星期三",
            "星期四",
            "星期五",
            "星期六",
            "星期日"
        ]),
        rows(&["一节", "专题 1,3周 甲 A", "", "", "", "", "", ""]),
    )
}

fn cases() -> Vec<(&'static str, String, Option<&'static str>)> {
    vec![
        ("bfa", bfa(), Some("studentRecordTable")),
        ("sdu", sdu(), Some("ysjddDataTableId")),
        ("jxau", jxau(), Some("KebiaoTable1")),
        ("gdei", gdei(), None),
        ("nua", nua(), None),
        ("dhu", dhu(), None),
    ]
}

fn verify(ty: &str, source: &str, id: Option<&str>) {
    let expected = parser_for(ty, source).unwrap().courses;
    assert!(!expected.is_empty(), "{ty} 基准非空");
    let renamed = match id {
        None => source.to_string(),
        Some(id) => source.replace(&format!("id='{id}'"), "id='arbitraryContainer'"),
    };
    for variant in [
        renamed.clone(),
        format!("{NOISE}{renamed}"),
        format!("{renamed}{NOISE}"),
        format!("<section>{NOISE}{renamed}</section>"),
    ] {
        assert_eq!(
            expected,
            parser_for(ty, &variant).unwrap().courses,
            "parserFor {ty}"
        );
        assert_eq!(
            expected,
            select_best(&variant, Some(ty)).0,
            "selectBest {ty}"
        );
    }
    assert!(
        parser_for(ty, NOISE).unwrap().courses.is_empty(),
        "{ty} 噪声空"
    );
}

// 基线: BFA six field row schema survives container rename and surrounding tables。
#[test]
fn bfa_six_field_row_schema_survives_container_rename_and_surrounding_tables() {
    verify("bfa", &bfa(), Some("studentRecordTable"));
}

// 基线: SDU twelve field row schema survives container rename and surrounding tables。
#[test]
fn sdu_twelve_field_row_schema_survives_container_rename_and_surrounding_tables() {
    verify("sdu", &sdu(), Some("ysjddDataTableId"));
}

// 基线: JXAU weekday and lesson structure survive container rename。
#[test]
fn jxau_weekday_and_lesson_structure_survive_container_rename() {
    verify("jxau", &jxau(), Some("KebiaoTable1"));
}

// 基线: JXAU semantic weekday does not require a decorative class。
#[test]
fn jxau_semantic_weekday_does_not_require_a_decorative_class() {
    let expected = parser_for("jxau", &jxau()).unwrap().courses;
    let changed = jxau().replace("class='left1'", "class='changed'");
    assert_eq!(expected, parser_for("jxau", &changed).unwrap().courses);
}

// 基线: duplicate complete layouts are selected once and different candidates are ambiguous。
#[test]
fn duplicate_complete_layouts_are_selected_once_and_different_candidates_are_ambiguous() {
    for (ty, source, id) in cases() {
        let renamed = match id {
            None => source.clone(),
            Some(id) => source.replace(&format!("id='{id}'"), "id='changed'"),
        };
        let expected = parser_for(ty, &source).unwrap().courses;
        assert_eq!(
            expected,
            parser_for(ty, &format!("{renamed}{renamed}"))
                .unwrap()
                .courses,
            "重复取一 {ty}"
        );
        let other = renamed.replace("专题", "另一课").replace("农业", "另一课");
        assert!(
            parser_for(ty, &format!("{renamed}{other}"))
                .unwrap()
                .courses
                .is_empty(),
            "异课歧义 {ty}"
        );
    }
}

// 基线: GDEI selects the only full semantic grid around unrelated tables。
#[test]
fn gdei_selects_the_only_full_semantic_grid_around_unrelated_tables() {
    verify("gdei", &gdei(), None);
}

// 基线: NUA selects the only full semantic list around unrelated tables。
#[test]
fn nua_selects_the_only_full_semantic_list_around_unrelated_tables() {
    verify("nua", &nua(), None);
}

// 基线: DHU selects the only full Chinese period grid around unrelated tables。
#[test]
fn dhu_selects_the_only_full_chinese_period_grid_around_unrelated_tables() {
    verify("dhu", &dhu(), None);
}

// 基线: SDU data rows do not require a preceding decoration row。
#[test]
fn sdu_data_rows_do_not_require_a_preceding_decoration_row() {
    let without_header = sdu().replace(&sdu_header(), "");
    assert_eq!(
        parser_for("sdu", &sdu()).unwrap().courses,
        parser_for("sdu", &without_header).unwrap().courses
    );
}

// 基线: JXAU extra title rows do not truncate weekdays。
#[test]
fn jxau_extra_title_rows_do_not_truncate_weekdays() {
    let shifted = jxau().replace(
        "<tr><th>课表</th></tr>",
        &"<tr><th>额外标题</th></tr>".repeat(8),
    );
    assert_eq!(
        parser_for("jxau", &jxau()).unwrap().courses,
        parser_for("jxau", &shifted).unwrap().courses
    );
}

// 基线: explicit existing containers keep priority over other structural candidates。
#[test]
fn explicit_existing_containers_keep_priority_over_other_structural_candidates() {
    for (ty, source, id) in cases().into_iter().filter(|c| c.2.is_some()) {
        let id = id.unwrap();
        let other = source
            .replace(&format!("id='{id}'"), "id='different'")
            .replace("专题", "另一课")
            .replace("农业", "另一课");
        assert_eq!(
            parser_for(ty, &source).unwrap().courses,
            parser_for(ty, &format!("{other}{source}")).unwrap().courses,
            "显式容器优先 {ty}"
        );
    }
}

// 基线 Old19: GLIET row index fifteen is explicit single period thirty one。
// routes(): parserFor/selectBest/draft 三锁(宿主层两腿记档)。
#[test]
fn gliet_row_index_fifteen_is_explicit_single_period_thirty_one() {
    let mut source = String::from("<table role='presentation'>");
    for i in 0..=15 {
        source.push_str(&format!(
            "<tr><td>第{}、{}节</td><td>",
            i * 2 + 1,
            i * 2 + 2
        ));
        if i == 15 {
            source.push_str("<div>课号:101甲老师<br>课程甲<br>(1-2)A101</div>");
        }
        source.push_str("</td></tr>");
    }
    source.push_str("</table>");
    let courses = parser_for("gliet", &source).unwrap().courses;
    assert_eq!(
        vec![Course::new("课程甲", "A101", "甲老师", 1, 31, 31, 1, 2)],
        courses
    );
    assert_eq!(courses, select_best(&source, Some("gliet")).0);
    let snapshot = JwImportDraftSnapshot {
        school: sleepy_jw::catalog::School {
            sort_key: "T".into(),
            name: "显式课次回归".into(),
            ty: Some("gliet".into()),
            ..Default::default()
        },
        courses: courses.clone(),
        ..Default::default()
    };
    assert_eq!(
        courses,
        JwImportDraftCodec::from_json(&JwImportDraftCodec::to_json(&snapshot))
            .unwrap()
            .courses
    );
}
