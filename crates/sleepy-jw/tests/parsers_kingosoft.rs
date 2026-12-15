//! JwKingosoftParser.kt(39 行, b356e2349)直译: 数组位置 = 学期周,
//! week1..week7 = 星期; 同一 course identity 的周集合用
//! JwChengFangParser.weekIntList2WeekBeanList 合段。测试 JwKingosoftOccurrenceTest 4。

use sleepy_jw::course::Course;
use sleepy_jw::parsers::kingosoft;
use sleepy_jw::registry::{parser_for, select_best};

fn lesson(nodes: &str, room: &str, credit_text: &str) -> String {
    format!(
        r#"{{"kcmc":"实验","skdd":"{room}","rkjs":"张/李","jcxx":"{nodes}","xf":"{credit_text}"}}"#
    )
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

fn typed(mut course: Course, ty: i32) -> Course {
    course.course_type = ty;
    course
}

fn credit(mut course: Course, value: f32) -> Course {
    course.credit = value;
    course
}

fn assert_routes(source: &str, expected: &[Course]) {
    assert_eq!(expected, kingosoft::generate(source));
    assert_eq!(
        expected,
        parser_for("kingosoft", source)
            .expect("kingosoft registered")
            .courses
    );
    assert_eq!(expected, select_best(source, Some("kingosoft")).0);
}

#[test]
fn null_and_empty_week_buckets_keep_their_original_week_positions() {
    let l = lesson("3-4", "A", "2.5");
    let source = format!(r#"[null,"",{{"week7":[{l},{l}]}},null,{{"week7":[{l}]}}]"#);
    assert_routes(
        &source,
        &[credit(
            typed(jc("实验", "A", "张/李", 7, 3, 4, 3, 5), 1),
            2.5,
        )],
    );
}

#[test]
fn section_and_room_changes_never_cross_product_with_weeks() {
    let source = format!(
        r#"[{{"week1":[{}],"week2":[{}]}},{{"week1":[{}]}},{{"week1":[{}]}}]"#,
        lesson("3-4", "A", "2.5"),
        lesson("7", "A", "2.5"),
        lesson("5-6", "B", "2.5"),
        lesson("3-4", "A", "2.5")
    );
    assert_routes(
        &source,
        &[
            credit(typed(jc("实验", "A", "张/李", 1, 3, 4, 1, 3), 1), 2.5),
            credit(jc("实验", "A", "张/李", 2, 7, 7, 1, 1), 2.5),
            credit(jc("实验", "B", "张/李", 1, 5, 6, 2, 2), 2.5),
        ],
    );
}

#[test]
fn invalid_sections_never_manufacture_a_period() {
    for nodes in ["", "0", "-1", "5-2", "1,3", "1-x", "1-2-5"] {
        let source = format!(r#"[{{"week1":[{}]}}]"#, lesson(nodes, "A", "2.5"));
        assert_routes(&source, &[]);
    }
}

#[test]
fn non_finite_credits_cannot_enter_course_entities() {
    for credit_text in ["NaN", "Infinity", "-1", "invalid"] {
        let source = format!(r#"[{{"week1":[{}]}}]"#, lesson("3-4", "A", credit_text));
        assert_routes(&source, &[jc("实验", "A", "张/李", 1, 3, 4, 1, 1)]);
    }
}

// confidence/features 静态锚。
#[test]
fn kingosoft_confidence_and_features_match_baseline_anchors() {
    let source = format!(r#"[{{"week1":[{}]}}]"#, lesson("3-4", "A", "2.5"));
    assert_eq!(100, kingosoft::confidence(&source));
    assert_eq!(
        vec!["kingosoft-week-array".to_string(), "jcxx".to_string()],
        kingosoft::matched_features(&source)
    );
    assert_eq!(0, kingosoft::confidence("[{\"foo\":1}]"));
    assert!(kingosoft::matched_features("[{\"foo\":1}]").is_empty());
}
