//! screens-3 courses: CourseListScreen.kt:195-207 与 CourseListGroupingTest.kt 对位。

use sleepy_app::screens::manage::courses::{group_courses_for_list, CourseGroup};
use sleepy_core::model::Course;

fn course(id: i64, name: &str, teacher: &str, room: &str) -> Course {
    Course {
        id,
        group_id: format!("group-{id}"),
        course_name: name.into(),
        teacher: teacher.into(),
        room: room.into(),
        ..Course::default()
    }
}

#[test]
fn shared_teacher_and_room_uses_kotlin_trim() {
    let rows = vec![
        course(1, "高数", " 张三 ", "21B4115"),
        course(2, "高数", "张三", " 21B4115 "),
        course(3, "高数", "\u{2007}张三\u{2007}", "\u{3000}21B4115\u{3000}"),
    ];
    let groups = group_courses_for_list(&rows);
    assert_eq!(1, groups.len());
    assert!(groups[0].has_shared_teacher_and_room());
}

#[test]
fn same_name_stays_one_group_and_rows_keep_input_order() {
    let rows = vec![
        course(1, "高数", "甲", "A"),
        course(2, "高数", "乙", "B"),
        course(3, "高数", "甲", ""),
    ];
    let groups = group_courses_for_list(&rows);
    assert_eq!(1, groups.len());
    assert_eq!(
        vec![1, 2, 3],
        groups[0].rows.iter().map(|c| c.id).collect::<Vec<_>>()
    );
    assert!(!groups[0].has_shared_teacher_and_room());
}

#[test]
fn group_by_first_appearance_then_case_insensitive_sort_is_stable() {
    let rows = vec![
        course(1, "beta", "T", "R"),
        course(2, "Alpha", "T", "R"),
        course(3, "beta", "T", "R"),
        course(4, "alpha", "T", "R"),
        course(5, "中文", "T", "R"),
    ];
    let groups = group_courses_for_list(&rows);
    assert_eq!(
        vec!["Alpha", "alpha", "beta", "中文"],
        groups.iter().map(|g| g.name.as_str()).collect::<Vec<_>>()
    );
    assert_eq!(
        vec![2],
        groups[0].rows.iter().map(|c| c.id).collect::<Vec<_>>()
    );
    assert_eq!(
        vec![4],
        groups[1].rows.iter().map(|c| c.id).collect::<Vec<_>>()
    );
    assert_eq!(
        vec![1, 3],
        groups[2].rows.iter().map(|c| c.id).collect::<Vec<_>>()
    );
}

#[test]
fn blank_course_name_falls_back_to_group_id_without_trimming_real_name() {
    let rows = vec![
        Course {
            group_id: "fallback".into(),
            ..course(1, "\u{2007}", "T", "R")
        },
        course(2, " beta ", "T", "R"),
    ];
    let groups = group_courses_for_list(&rows);
    assert!(groups.iter().any(|g| g.name == "fallback"));
    assert!(groups.iter().any(|g| g.name == " beta "));
}

#[test]
fn empty_input_produces_no_synthetic_group() {
    let groups: Vec<CourseGroup> = group_courses_for_list(&[]);
    assert!(groups.is_empty());
}
