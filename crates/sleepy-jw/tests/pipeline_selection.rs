//! CourseSelectionContractTest.kt(4 用例)逐条移植 +
//! CourseSelectionActionsTest.kt(2 Compose 用例)折算为决策函数契约:
//! 全选开关 → toggle_select_all; 取消全选后单组勾选 → 确认集合 = {english};
//! 工具栏布局断言(confirm 宽度/两控件分离)属 UI-only, 见报告折算表。

use std::collections::HashSet;

use sleepy_core::model::Course;
use sleepy_jw::pipeline::selection::{
    filter_courses_by_selected_keys, group_courses_for_import_selection, import_course_group_key,
    toggle_select_all,
};

fn course(
    group_id: &str,
    name: &str,
    teacher: &str,
    room: &str,
    day: i32,
    start_node: i32,
) -> Course {
    Course {
        id: 0,
        group_id: group_id.to_string(),
        table_id: 0,
        course_name: name.to_string(),
        teacher: teacher.to_string(),
        room: room.to_string(),
        day,
        start_node,
        step: 1,
        start_week: 1,
        end_week: 16,
        week_type: 0,
        color: "#FF6750A4".to_string(),
        ..Course::default()
    }
}

// ---- CourseSelectionContractTest ----

#[test]
fn group_key_prefers_group_id_when_authoritative() {
    let a = course("g1", "高等数学", "", "", 1, 1);
    let b = course("g1", "高等数学", "", "", 3, 1);
    assert_eq!(import_course_group_key(&a), import_course_group_key(&b));
}

#[test]
fn blank_group_id_falls_back_to_trimmed_name_plus_teacher_as_one_key() {
    let a = course("", " 高等数学 ", " 张三 ", "", 1, 1);
    let b = course("", "高等数学", "张三", "", 1, 1);
    assert_eq!(import_course_group_key(&a), import_course_group_key(&b));
    let other_teacher = course("", "高等数学", "李四", "", 1, 1);
    assert_ne!(
        import_course_group_key(&a),
        import_course_group_key(&other_teacher)
    );
}

#[test]
fn grouping_aggregates_every_arrangement_of_one_course_group() {
    let courses = vec![
        course("g1", "英语", "", "A101", 1, 1),
        course("g1", "英语", "", "A102", 2, 1),
        course("g2", "体育", "", "", 1, 1),
    ];
    let groups = group_courses_for_import_selection(&courses);
    assert_eq!(groups.len(), 2);
    let english = groups.iter().find(|g| g.id == "g1").unwrap();
    assert_eq!(english.rows.len(), 2);
    assert_eq!(english.rooms, vec!["A101".to_string(), "A102".to_string()]);
}

#[test]
fn rooms_follow_android_utf16_natural_order_after_trim_and_distinct() {
    // Android b356e2349 CourseSelectionSheet.kt:85 为 trim/filter/distinct/sorted。
    // Java String.compareTo 比较 UTF-16 码元: 𠮷 的 D842 小于全角 Ａ 的 FF21;
    // 同时 A < B < a, A10 < A2, 不能套用组名忽略大小写或数字感知排序。
    for (rooms, expected) in [
        (vec!["Ａ101", "𠮷101"], vec!["𠮷101", "Ａ101"]),
        (vec!["楼Ａ", "楼𠮷"], vec!["楼𠮷", "楼Ａ"]),
        (
            vec![" a101 ", "B101", "A101", "a101", "B101", " "],
            vec!["A101", "B101", "a101"],
        ),
        (vec!["B2", "A2", "A10"], vec!["A10", "A2", "B2"]),
    ] {
        let courses: Vec<Course> = rooms
            .iter()
            .map(|room| course("g1", "Math", "A", room, 1, 1))
            .collect();
        let groups = group_courses_for_import_selection(&courses);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].rows.len(), rooms.len());
        let expected: Vec<String> = expected.into_iter().map(str::to_string).collect();
        assert_eq!(groups[0].rooms, expected);
    }
}

#[test]
fn group_names_keep_android_case_insensitive_stable_order() {
    // 同文件 :88 只对组名使用 CASE_INSENSITIVE_ORDER, 等键保留首现顺序。
    let groups = group_courses_for_import_selection(&[
        course("g1", "beta", "", "", 1, 1),
        course("g2", "Alpha", "", "", 1, 1),
        course("g3", "alpha", "", "", 1, 1),
    ]);
    assert_eq!(
        groups
            .iter()
            .map(|g| g.course_name.as_str())
            .collect::<Vec<_>>(),
        vec!["Alpha", "alpha", "beta"]
    );
}

#[test]
fn filter_by_selected_keys_keeps_whole_groups_only() {
    let courses = vec![
        course("g1", "英语", "", "", 1, 1),
        course("g1", "英语", "", "", 3, 1),
        course("g2", "体育", "", "", 1, 1),
    ];
    let selected: HashSet<String> = ["g1".to_string()].into_iter().collect();
    let filtered = filter_courses_by_selected_keys(&courses, &selected);
    assert_eq!(
        filtered
            .iter()
            .map(|c| c.course_name.clone())
            .collect::<Vec<_>>(),
        vec!["英语".to_string(), "英语".to_string()]
    );
}

// ---- CourseSelectionActionsTest 折算(两风格同一决策语义) ----

#[test]
fn select_all_then_deselect_all_disables_confirm_and_single_group_reenables() {
    for _style in ["liquid_glass", "classic"] {
        let courses = vec![
            course("math", "math", "", "", 1, 1),
            course("english", "english", "", "", 1, 1),
        ];
        let groups = group_courses_for_import_selection(&courses);
        let all_ids: Vec<String> = groups.iter().map(|g| g.id.clone()).collect();
        // 初始全选 → 确认 enabled。
        assert!(!all_ids.is_empty());
        // 点击全选(当前已全选) → 全不选 → 确认 disabled。
        let none = toggle_select_all(&groups, &all_ids);
        assert!(none.is_empty(), "全选后点击必须清空");
        // 勾选 english(排序后第 0 组) → 确认 enabled, 确认集合 = {english}。
        let mut selected = none;
        let first = groups
            .iter()
            .find(|g| g.course_name == "english")
            .expect("english 必须是首组(CASE_INSENSITIVE 排序)");
        assert_eq!(groups[0].id, first.id);
        selected.push(first.id.clone());
        let result: HashSet<String> = selected.into_iter().collect();
        assert_eq!(
            result,
            ["english".to_string()].into_iter().collect::<HashSet<_>>()
        );
        assert_eq!(
            filter_courses_by_selected_keys(&courses, &result)
                .iter()
                .map(|c| c.course_name.clone())
                .collect::<Vec<_>>(),
            vec!["english".to_string()]
        );
    }
}

#[test]
fn partial_selection_click_selects_all_groups() {
    let groups = group_courses_for_import_selection(&[
        course("math", "math", "", "", 1, 1),
        course("english", "english", "", "", 1, 1),
    ]);
    let out = toggle_select_all(&groups, &["math".to_string()]);
    assert_eq!(out, vec!["english".to_string(), "math".to_string()]);
}
