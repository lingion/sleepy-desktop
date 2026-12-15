//! jw-5 长尾小校 Shtu2024 组: JwShtu2024Parser.kt(20 行, b356e2349)直译回归。
//! 基线 JwShtu2024OccurrenceTest.kt 3 例逐字搬入。
//! parseHtmlStatic/toCourseEntities 属宿主层不在本批接缝, parser_for/
//! select_best/draft 三锁; allCandidates 断言对位 candidate_types()。
//! parseJzPost 单点消费 core compat::jz::parse_jz_post(禁重复翻译)。

use sleepy_jw::course::Course;
use sleepy_jw::draft::{JwImportDraftCodec, JwImportDraftSnapshot};
use sleepy_jw::registry::{candidate_types, parser_for, select_best};

fn html(node: i32, span: i32) -> String {
    format!(
        "<table id=\"jsTbl_1\"><tr><td xq=\"5\" jc=\"{node}\" rowspan=\"{span}\">\n\
         <div class=\"arrage\"><p>研</p><p>第2-6双周(张老师)</p><p>研讨(一班)</p><p>C303</p><p>面授讲课</p></div>\n\
         </td></tr></table>"
    )
}

fn clocked(node: i32, last_node: i32, start: &str, end: &str) -> Course {
    let mut c = Course::new("研讨", "C303", "张老师", 5, node, last_node, 2, 6);
    c.course_type = 2;
    c.start_time = start.to_string();
    c.end_time = end.to_string();
    c
}

#[test]
fn every_official_shtu_period_carries_its_actual_time() {
    let expected = [
        ("08:15", "09:00"),
        ("09:10", "09:55"),
        ("10:15", "11:00"),
        ("11:10", "11:55"),
        ("13:00", "13:45"),
        ("13:55", "14:40"),
        ("15:00", "15:45"),
        ("15:55", "16:40"),
        ("16:50", "17:35"),
        ("18:00", "18:45"),
        ("18:55", "19:40"),
        ("19:50", "20:35"),
        ("20:45", "21:30"),
    ];
    for (index, (start, end)) in expected.iter().enumerate() {
        let node = index as i32 + 1;
        let courses = vec![clocked(node, node, start, end)];
        assert_eq!(
            courses,
            parser_for("shtu_post_2024", &html(node, 1))
                .unwrap()
                .courses,
            "{node}"
        );
        assert_eq!(
            courses,
            select_best(&html(node, 1), Some("shtu_post_2024")).0,
            "{node}"
        );
    }
    assert_eq!(
        vec![clocked(11, 13, "18:55", "21:30")],
        parser_for("shtu_post_2024", &html(11, 3)).unwrap().courses
    );
}

#[test]
fn school_clock_is_not_guessed_for_other_jz_tables_or_invalid_nodes() {
    assert!(!candidate_types().contains(&"shtu_post_2024"));
    assert!(select_best(&html(14, 1), Some("shtu_post_2024"))
        .0
        .is_empty());
    let jz = select_best(&html(1, 1), Some("jz")).0;
    assert_eq!(1, jz.len());
    assert_eq!("", jz[0].start_time);
}

#[test]
fn both_declared_school_entries_route_to_shtu_2024_and_draft_retains_its_clock() {
    let schools =
        sleepy_jw::catalog::parse_schools_json(include_str!("../assets/schools.json")).unwrap();
    for name in ["上海科技大学 - 研究生", "上海科技大学（新） - 研究生"] {
        let matches: Vec<_> = schools.iter().filter(|s| s.name == name).collect();
        assert_eq!(1, matches.len(), "{name}");
        let school = matches[0].clone();
        assert_eq!(Some("shtu_post_2024".to_string()), school.ty);
        let courses = parser_for("shtu_post_2024", &html(11, 3)).unwrap().courses;
        let snapshot = JwImportDraftSnapshot {
            school: school.clone(),
            courses: courses.clone(),
            ..Default::default()
        };
        let restored =
            JwImportDraftCodec::from_json(&JwImportDraftCodec::to_json(&snapshot)).unwrap();
        // toCourseEntities(ownTime=true) 属宿主层, 记档; 草稿保钟表在此锁。
        assert_eq!(courses, restored.courses);
        assert_eq!("18:55", restored.courses[0].start_time);
        assert_eq!("21:30", restored.courses[0].end_time);
    }
}
