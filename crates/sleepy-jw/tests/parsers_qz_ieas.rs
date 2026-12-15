//! JwQzIeasParserTest.kt(3 用例)与真实 queryGrkb 夹具的契约测试。

use sleepy_jw::parsers::qz_ieas;
use sleepy_jw::registry::run_factory;

fn fixture() -> String {
    let full = format!(
        "{}/../../tests/fixtures/android/jw/fixtures/qz_ieas/query-grkb.sample.html",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&full).expect("queryGrkb fixture")
}

#[test]
fn parses_structured_rows_and_expands_weeks() {
    let courses = qz_ieas::generate(&fixture());
    assert_eq!(5, courses.len());
    let math = courses
        .iter()
        .filter(|c| c.name == "高等数学")
        .collect::<Vec<_>>();
    assert_eq!(1, math.len());
    assert_eq!(1, math[0].day);
    assert_eq!((1, 2), (math[0].start_node, math[0].end_node));
    assert_eq!((1, 16), (math[0].start_week, math[0].end_week));
    assert_eq!("张老师", math[0].teacher);
    assert_eq!("主楼101", math[0].room);
}

#[test]
fn preserves_parity_and_discrete_week_semantics() {
    let courses = qz_ieas::generate(&fixture());
    let english = courses
        .iter()
        .find(|c| c.name == "大学英语")
        .expect("english");
    assert_eq!(1, english.course_type);
    assert_eq!((3, 15), (english.start_week, english.end_week));
    let programming = courses
        .iter()
        .filter(|c| c.name == "程序设计")
        .map(|c| c.start_week)
        .collect::<Vec<_>>();
    assert_eq!(vec![2, 4, 6], programming);
}

#[test]
fn confidence_features_and_registry() {
    assert!(qz_ieas::confidence(&fixture()) >= 80);
    assert!(qz_ieas::matched_features(&fixture()).contains(&"table#queryGrkb".to_string()));
    let output = run_factory("qz_ieas", &fixture());
    assert_eq!(5, output.courses.len());
    assert_eq!(90, output.confidence);
}
