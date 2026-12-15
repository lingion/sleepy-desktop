//! PeriodTableEdgeRemappingTest.kt(2 用例, b356e2349)逐条移植 —
//! 39 行 remap 几何: 等量按序配对(时钟非稳定身份), 缺边只迁唯一时钟匹配。

use sleepy_core::model::Course;
use sleepy_core::time_table::{
    build_time_json_from_rows, remap_renumbered_edge_courses, EdgeClass, TimeSlotRow,
};

fn course(id: i64, node: i32, irregular: bool) -> Course {
    Course {
        id,
        table_id: 1,
        group_id: format!("group-{id}"),
        course_name: format!("Course {id}"),
        day: 1,
        start_node: node,
        step: 1,
        start_week: 1,
        end_week: 16,
        color: "#FF6750A4".into(),
        is_irregular_node: irregular,
        ..Default::default()
    }
}

fn row(node: i32, start: &str, end: &str, edge: Option<EdgeClass>) -> TimeSlotRow {
    TimeSlotRow {
        node,
        start: start.into(),
        end: end.into(),
        edge_class: edge,
    }
}

fn json(rows: Vec<TimeSlotRow>) -> String {
    build_time_json_from_rows(&rows)
}

#[test]
fn renumbering_and_editing_clocks_keeps_direction_order_and_standard_course_policy() {
    let old = json(vec![
        row(0, "06:00", "06:30", Some(EdgeClass::Before)),
        row(1, "08:00", "08:45", None),
        row(2, "20:00", "20:30", Some(EdgeClass::After)),
        row(3, "21:00", "21:30", Some(EdgeClass::After)),
    ]);
    let updated = json(vec![
        row(0, "06:15", "06:45", Some(EdgeClass::Before)),
        row(1, "08:00", "08:45", None),
        row(2, "09:00", "09:45", None),
        row(3, "19:30", "20:00", Some(EdgeClass::After)),
        row(4, "20:30", "21:00", Some(EdgeClass::After)),
    ]);
    let courses = vec![
        course(1, 0, true),
        course(2, 2, true),
        course(3, 3, true),
        course(4, 1, false),
    ];
    let expected = vec![
        courses[0].clone(),
        Course {
            start_node: 3,
            ..courses[1].clone()
        },
        Course {
            start_node: 4,
            ..courses[2].clone()
        },
        courses[3].clone(),
    ];
    assert_eq!(
        expected,
        remap_renumbered_edge_courses(&courses, &old, &updated)
    );
}

#[test]
fn deleted_edge_is_not_paired_with_surviving_neighbour() {
    let old = json(vec![
        row(1, "08:00", "08:45", None),
        row(2, "20:00", "20:30", Some(EdgeClass::After)),
        row(3, "21:00", "21:30", Some(EdgeClass::After)),
    ]);
    let updated = json(vec![
        row(1, "08:00", "08:45", None),
        row(2, "09:00", "09:45", None),
        row(3, "10:00", "10:45", None),
        row(4, "21:00", "21:30", Some(EdgeClass::After)),
    ]);
    let removed = course(1, 2, true);
    let surviving = course(2, 3, true);
    assert_eq!(
        vec![
            removed.clone(),
            Course {
                start_node: 4,
                ..surviving.clone()
            }
        ],
        remap_renumbered_edge_courses(&[removed, surviving], &old, &updated)
    );
}

/// 无旧边缘 → 原样; 跨节课程两端都命中且跨度一致才迁(源 :32-37)。
#[test]
fn no_old_edges_returns_courses_unchanged_and_multi_node_span_checked() {
    let plain = json(vec![row(1, "08:00", "08:45", None)]);
    let courses = vec![course(1, 1, true)];
    assert_eq!(
        courses,
        remap_renumbered_edge_courses(&courses, &plain, &plain)
    );

    let old = json(vec![
        row(1, "08:00", "08:45", None),
        row(2, "20:00", "20:30", Some(EdgeClass::After)),
        row(3, "21:00", "21:30", Some(EdgeClass::After)),
    ]);
    let updated = json(vec![
        row(1, "08:00", "08:45", None),
        row(2, "09:00", "09:45", None),
        row(3, "19:30", "20:00", Some(EdgeClass::After)),
        row(4, "20:30", "21:00", Some(EdgeClass::After)),
    ]);
    let span2 = Course {
        step: 2,
        ..course(9, 2, true)
    };
    assert_eq!(
        vec![Course {
            start_node: 3,
            ..span2.clone()
        }],
        remap_renumbered_edge_courses(&[span2], &old, &updated)
    );
    // step=0 不参与(:33)。
    let zero = Course {
        step: 0,
        ..course(9, 2, true)
    };
    assert_eq!(
        vec![zero.clone()],
        remap_renumbered_edge_courses(&[zero], &old, &updated)
    );
}
