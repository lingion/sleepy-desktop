//! screens-1 conflict: ConflictDetailReporterTest.kt(13) + ConflictDetailWeekScopeTest.kt(4)
//! + ConflictDefaultTopPruneTest.kt 补充项逐条直译(基线 b356e2349)。
//!   core 已覆盖的聚簇/主序/簇键/prune 基本规则不重复; 此处锁详情报告与周域契约。

use std::collections::HashMap;

use sleepy_app::screens::schedule::conflict::{
    draft_conflict_details, format_detail, ConflictDetail,
};
use sleepy_core::conflict::{
    chain_groups, conflict_cluster_key, conflict_cluster_key_of, find_clusters,
    prune_conflict_default_top,
};
use sleepy_core::model::Course;
use sleepy_core::time_table::DEFAULT_TIME_JSON;

fn course(id: i64, name: &str, day: i32, start_node: i32, step: i32) -> Course {
    Course {
        id,
        group_id: format!("g{id}"),
        table_id: 1,
        course_name: name.to_string(),
        day,
        start_node,
        step,
        start_week: 1,
        end_week: 16,
        week_type: 0,
        color: String::new(),
        ..Course::default()
    }
}

fn weeks(mut c: Course, start_week: i32, end_week: i32, week_type: i32) -> Course {
    c.start_week = start_week;
    c.end_week = end_week;
    c.week_type = week_type;
    c
}

const DAY_NAMES: [&str; 7] = ["周一", "周二", "周三", "周四", "周五", "周六", "周日"];
const TEMPLATE: &str = "%1$s 第%2$s节 %3$s 与「%4$s」冲突";

/// 一条周次边界用例: (已存课程周次, 草稿课程周次, 期望的冲突周次文案, None 表示不冲突);
/// 周次三元组依次为 (start_week, end_week, week_type)。
type WeekRangeCase<'a> = ((i32, i32, i32), (i32, i32, i32), Option<&'a str>);

// ===== week_range_boundaries_use_the_actual_conflict_reporter =====
#[test]
fn week_range_boundaries_use_the_actual_conflict_reporter() {
    let cases: Vec<WeekRangeCase<'_>> = vec![
        ((1, 5, 0), (6, 10, 0), None),
        ((1, 5, 0), (3, 8, 0), Some("第3-5周")),
        ((1, 5, 1), (2, 8, 2), None),
        ((1, 5, 1), (3, 8, 1), Some("单周 第3-5周")),
        ((1, 5, 0), (3, 8, 1), Some("单周 第3-5周")),
        ((2, 6, 0), (1, 5, 2), Some("双周 第2-4周")),
        ((1, 5, 2), (6, 10, 1), None),
        ((5, 5, 0), (5, 10, 0), Some("第5周")),
    ];
    for (a, b, text) in cases {
        let stored = weeks(course(1, "stored", 1, 1, 1), a.0, a.1, a.2);
        let draft = weeks(course(2, "draft", 1, 1, 1), b.0, b.1, b.2);
        let details = draft_conflict_details(&[draft], &[stored], &DAY_NAMES, DEFAULT_TIME_JSON);
        let ctx = format!("{a:?} {b:?}");
        assert_eq!(if text.is_none() { 0 } else { 1 }, details.len(), "{ctx}");
        assert_eq!(
            text.map(|s| s.to_string()),
            details.first().map(|d| d.week_text.clone()),
            "{ctx}"
        );
    }
}

#[test]
fn reports_existing_course_hit_by_new_draft_with_full_detail() {
    let stored = vec![course(1, "高等数学", 5, 3, 2)];
    let draft = course(100, "大学英语", 5, 4, 2);
    let details = draft_conflict_details(&[draft], &stored, &DAY_NAMES, DEFAULT_TIME_JSON);
    assert_eq!(1, details.len());
    let d = &details[0];
    assert_eq!("高等数学", d.existing_name);
    assert_eq!("大学英语", d.draft_name);
    assert_eq!(5, d.day);
    assert_eq!("4", d.node_range_text);
    assert_eq!("第1-16周", d.week_text);
}

#[test]
fn single_node_conflict_shows_single_node_text() {
    let stored = vec![course(1, "体育", 1, 5, 1)];
    let draft = course(100, "选修", 1, 5, 1);
    let details = draft_conflict_details(&[draft], &stored, &DAY_NAMES, DEFAULT_TIME_JSON);
    assert_eq!("5", details[0].node_range_text);
}

#[test]
fn odd_even_week_types_disjoint_no_report() {
    let stored = vec![weeks(course(1, "物理", 2, 1, 2), 1, 16, 1)];
    let draft = weeks(course(100, "化学", 2, 1, 2), 1, 16, 2);
    assert!(draft_conflict_details(&[draft], &stored, &DAY_NAMES, DEFAULT_TIME_JSON).is_empty());
}

#[test]
fn partial_week_overlap_reports_common_week_range() {
    let stored = vec![weeks(course(1, "操作系统", 3, 6, 2), 1, 8, 0)];
    let draft = weeks(course(100, "编译原理", 3, 7, 2), 5, 12, 0);
    let details = draft_conflict_details(&[draft], &stored, &DAY_NAMES, DEFAULT_TIME_JSON);
    assert_eq!(1, details.len());
    assert_eq!("第5-8周", details[0].week_text);
}

#[test]
fn custom_week_set_conflict_lists_only_the_actual_weeks() {
    let mut stored = weeks(course(1, "实验课", 3, 1, 2), 1, 10, 3);
    stored.selected_weeks = "2,5,8".to_string();
    let mut draft = weeks(course(100, "课程", 3, 1, 2), 1, 10, 3);
    draft.selected_weeks = "3,5,9".to_string();
    let details = draft_conflict_details(&[draft], &[stored], &DAY_NAMES, DEFAULT_TIME_JSON);
    assert_eq!(1, details.len());
    assert_eq!("第5周", details[0].week_text);
}

#[test]
fn custom_week_set_conflict_lists_consecutive_weeks_individually() {
    let mut stored = weeks(course(1, "实验课", 3, 1, 2), 1, 10, 3);
    stored.selected_weeks = "4,5,6".to_string();
    let mut draft = weeks(course(100, "课程", 3, 1, 2), 1, 10, 3);
    draft.selected_weeks = "4,5,6".to_string();
    let details = draft_conflict_details(&[draft], &[stored], &DAY_NAMES, DEFAULT_TIME_JSON);
    assert_eq!("第4,5,6周", details[0].week_text);
}

#[test]
fn type_three_without_explicit_set_keeps_range_text() {
    let stored = weeks(course(1, "实验课", 3, 1, 2), 3, 8, 3);
    let draft = weeks(course(100, "课程", 3, 1, 2), 5, 10, 3);
    let details = draft_conflict_details(&[draft], &[stored], &DAY_NAMES, DEFAULT_TIME_JSON);
    assert_eq!("第5-8周", details[0].week_text);
}

#[test]
fn odd_type_common_weeks_reported_as_odd_weeks() {
    let stored = vec![weeks(course(1, "毛概", 4, 1, 2), 1, 16, 1)];
    let draft = weeks(course(100, "法语", 4, 2, 2), 1, 16, 0);
    let details = draft_conflict_details(&[draft], &stored, &DAY_NAMES, DEFAULT_TIME_JSON);
    assert_eq!(1, details.len());
    assert_eq!("单周 第1-15周", details[0].week_text);
}

#[test]
fn stored_pairs_conflicting_with_each_other_not_reported() {
    let a = course(1, "甲", 1, 1, 2);
    let b = course(2, "乙", 1, 2, 2);
    let draft = course(100, "丙", 6, 1, 2);
    assert!(draft_conflict_details(&[draft], &[a, b], &DAY_NAMES, DEFAULT_TIME_JSON).is_empty());
}

#[test]
fn one_draft_hitting_two_courses_reports_both() {
    let s1 = course(1, "高数", 1, 1, 4);
    let s2 = course(2, "线代", 1, 3, 4);
    let draft = course(100, "大物", 1, 2, 4);
    let details = draft_conflict_details(&[draft], &[s1, s2], &DAY_NAMES, DEFAULT_TIME_JSON);
    assert_eq!(2, details.len());
    // 顺序锁: 按存量课真实节点起点升序(高数1 在 线代3 前)。
    assert_eq!("高数", details[0].existing_name);
    assert_eq!("线代", details[1].existing_name);
}

#[test]
fn same_group_edit_excluded_via_group_ids() {
    let s1 = course(1, "旧课", 1, 1, 2);
    let draft = course(100, "新课", 1, 2, 2);
    let details = draft_conflict_details(&[draft], &[s1], &DAY_NAMES, DEFAULT_TIME_JSON);
    assert_eq!(1, details.len());
}

#[test]
fn format_line_uses_day_name_node_and_week() {
    let line = format_detail(
        &ConflictDetail {
            existing_name: "高等数学".to_string(),
            draft_name: "大学英语".to_string(),
            day: 5,
            day_text: "周五".to_string(),
            node_range_text: "3-4".to_string(),
            week_text: "第1-16周".to_string(),
        },
        TEMPLATE,
    );
    assert_eq!("周五 第3-4节 第1-16周 与「高等数学」冲突", line);
}

#[test]
fn format_line_places_every_slot_even_when_fields_repeat_shape() {
    let line = format_detail(
        &ConflictDetail {
            existing_name: "体育".to_string(),
            draft_name: "选修".to_string(),
            day: 1,
            day_text: "周一".to_string(),
            node_range_text: "3-4".to_string(),
            week_text: "第3-4周".to_string(),
        },
        TEMPLATE,
    );
    assert_eq!("周一 第3-4节 第3-4周 与「体育」冲突", line);
}

#[test]
fn empty_drafts_or_stored_returns_empty() {
    let c1 = course(1, "甲", 1, 1, 2);
    assert!(draft_conflict_details(
        &[],
        std::slice::from_ref(&c1),
        &DAY_NAMES,
        DEFAULT_TIME_JSON
    )
    .is_empty());
    assert!(draft_conflict_details(&[c1], &[], &DAY_NAMES, DEFAULT_TIME_JSON).is_empty());
}

#[test]
fn day_name_out_of_range_falls_back_to_empty_string() {
    let stored = vec![course(1, "课", 8, 1, 2)];
    let draft = course(100, "新", 8, 1, 2);
    let details = draft_conflict_details(&[draft], &stored, &DAY_NAMES, DEFAULT_TIME_JSON);
    assert_eq!("", details[0].day_text);
}

// ==================== ConflictDetailWeekScopeTest.kt ====================

fn thursday_rows() -> Vec<Course> {
    let row = |id: i64, sn: i32, en: i32, sw: i32, ew: i32, name: &str| {
        weeks(course(id, name, 4, sn, en - sn + 1), sw, ew, 0)
    };
    vec![
        row(1, 1, 2, 2, 4, "工程设计与计算"),
        row(2, 1, 4, 16, 16, "电路与电子II"),
        row(3, 3, 4, 1, 4, "大学物理C（二）"),
        row(12, 3, 4, 6, 13, "大学物理C（二）"),
        row(4, 6, 9, 16, 16, "电路与电子II"),
        row(5, 8, 10, 1, 4, "电路与电子II"),
        row(6, 8, 10, 6, 13, "电路与电子II"),
        row(7, 11, 13, 6, 6, "迈克尔逊"),
    ]
}

#[test]
fn week_filtered_thursday_has_no_phantom_conflict_at_nodes_8_10() {
    let week2: Vec<Course> = thursday_rows()
        .into_iter()
        .filter(|c| c.in_week(2))
        .collect();
    let nodes89: Vec<&Course> = week2
        .iter()
        .filter(|c| c.start_node <= 8 && 8 < c.start_node + c.step)
        .collect();
    assert_eq!(1, nodes89.iter().filter(|c| c.start_node == 8).count());
    let clusters = find_clusters(&week2, None);
    assert!(clusters
        .iter()
        .all(|cl| cl.courses.iter().all(|c| c.id != 5)));
}

#[test]
fn week_filtered_week6_keeps_real_layering_for_tapped_course() {
    let week6: Vec<Course> = thursday_rows()
        .into_iter()
        .filter(|c| c.in_week(6))
        .collect();
    let clusters = find_clusters(&week6, None);
    assert!(clusters
        .iter()
        .all(|cl| cl.courses.iter().all(|c| c.id != 6)));
}

#[test]
fn unfiltered_courses_reproduce_reported_three_layers() {
    let clusters = find_clusters(&thursday_rows(), None);
    let tapped = clusters
        .iter()
        .find(|cl| cl.courses.iter().any(|c| c.id == 6))
        .unwrap();
    assert_eq!(3, chain_groups(&tapped.courses).len());
}

#[test]
fn week16_lab_rows_form_no_phantom_cluster() {
    let week16: Vec<Course> = thursday_rows()
        .into_iter()
        .filter(|c| c.in_week(16))
        .collect();
    assert_eq!(2, week16.len());
    let clusters = find_clusters(&week16, None);
    assert!(clusters
        .iter()
        .all(|cl| cl.courses.iter().all(|c| c.id != 4)));
}

// ==================== ConflictDefaultTopPruneTest.kt(core 补充项) ====================

#[test]
fn prune_removes_entries_when_cluster_dissolves() {
    let a = course(1, "a", 1, 1, 3);
    let b = course(2, "b", 1, 2, 4);
    let solo = course(3, "c", 1, 5, 2);
    let stored: HashMap<String, i64> = [("1:2:4".to_string(), 1), ("1:5:2".to_string(), 3)]
        .into_iter()
        .collect();
    let kept = prune_conflict_default_top(&stored, &[a, b, solo], None);
    assert_eq!(Some(&1), kept.get("1:2:4"));
    assert!(!kept.contains_key("1:5:2"));
}

#[test]
fn prune_drops_stale_keys_whose_anchor_no_longer_exists() {
    let other = course(2, "other", 2, 3, 3);
    let stored: HashMap<String, i64> = [("2:3:2".to_string(), 2)].into_iter().collect();
    let pruned = prune_conflict_default_top(&stored, &[other], None);
    assert!(!pruned.contains_key("2:3:2"));
}

#[test]
fn prune_empty_inputs_are_safe() {
    let stored: HashMap<String, i64> = [("1:1:3".to_string(), 1)].into_iter().collect();
    assert!(prune_conflict_default_top(&stored, &[], None).is_empty());
    assert!(
        prune_conflict_default_top(&HashMap::new(), &[course(1, "x", 1, 1, 2)], None).is_empty()
    );
}

#[test]
fn cluster_key_formula_matches_ui_string_template() {
    let anchor = course(7, "锚", 3, 5, 4);
    assert_eq!("3:5:4", conflict_cluster_key_of(&anchor));
    let a = course(1, "a", 1, 1, 3);
    let b = course(2, "b", 1, 1, 3);
    let clusters = find_clusters(&[a, b], None);
    assert_eq!(
        conflict_cluster_key_of(&clusters[0].courses[0]),
        conflict_cluster_key(&clusters[0])
    );
}
