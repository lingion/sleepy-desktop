//! CourseUpdate.kt diffImportedCourses 移植锁(基线 CourseUpdateTest.kt 2 用例,
//! 不在 brief 24 类清单内, 属 update.rs 交付物的配套回归)。

use sleepy_core::model::Course;
use sleepy_jw::pipeline::update::diff_imported_courses;

fn course(name: &str, day: i32, node: i32, id: i64) -> Course {
    Course {
        id,
        group_id: format!("group-{name}-{day}-{node}"),
        table_id: 1,
        course_name: name.to_string(),
        teacher: "Teacher".into(),
        room: "Room".into(),
        day,
        start_node: node,
        step: 2,
        start_week: 1,
        end_week: 16,
        color: "#FF000000".into(),
        ..Course::default()
    }
}

#[test]
fn matches_changed_course_and_preserves_local_fields() {
    let existing = Course {
        alias: "My Math".into(),
        note: "Bring book".into(),
        color: "#FF00FF00".into(),
        ..course("Math", 1, 1, 42)
    };
    let incoming = Course {
        teacher: "New teacher".into(),
        room: "New room".into(),
        ..course("Math", 1, 1, 0)
    };
    let diff = diff_imported_courses(&[existing], &[incoming]);
    assert_eq!(diff.changed.len(), 1);
    assert_eq!(diff.merged.len(), 1);
    let m = &diff.merged[0];
    assert_eq!(m.id, 42);
    assert_eq!(m.teacher, "New teacher");
    assert_eq!(m.room, "New room");
    assert_eq!(m.alias, "My Math");
    assert_eq!(m.note, "Bring book");
    assert_eq!(m.color, "#FF00FF00");
    assert!(diff.added.is_empty());
    assert!(diff.removed.is_empty());
}

#[test]
fn ambiguous_candidates_remain_added_and_removed() {
    let existing = [course("Math", 1, 1, 1), course("Math", 1, 3, 2)];
    let incoming = [course("Math", 1, 5, 0)];
    let diff = diff_imported_courses(&existing, &incoming);
    assert_eq!(diff.added.len(), 1);
    assert_eq!(diff.removed.len(), 2);
    assert_eq!(diff.changed.len(), 0);
}
