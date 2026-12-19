//! TimeTableUtils 渲染/预览/边缘节次层对位(core-4 单元 8b):
//! courseTimeString/courseTimeParts(:127-147)、timeSlotsFor(:103-121)、
//! timeToFractionalRows(:198-225)、buildRenderSlotPlan(:276-347)、
//! effectiveCourseTime(:1008-1040)、previewPeriodTableChange(:1126-1164)、
//! 边缘节次(:919-994/1042-1088)。基线 b356e2349。

use sleepy_core::model::Course;
use sleepy_core::time_table::{
    build_render_slot_plan, build_render_slot_plan_with_base, build_time_json_from_rows,
    course_time_parts, course_time_string, edge_candidates, edge_nodes_of, effective_course_time,
    insert_edge_node, max_standard_node, preview_period_table_change, reclaim_unused_edge_nodes,
    remove_edge_node_if_unused, time_slots_for, time_to_fractional_rows, update_edge_node_times,
    EdgeClass, TimeSlotRow, DEFAULT_TIME_JSON, PLACEHOLDER_MIN_WEIGHT,
};

/// ClusterOwnTimeGeometryTest 的作息: 节8=16:00-16:45, 节9=17:05-17:50, 中间 20 分钟空隙。
const TJ: &str = r#"[{"node":1,"start":"08:00","end":"08:45"},
        {"node":2,"start":"08:55","end":"09:40"},{"node":3,"start":"09:50","end":"10:35"},
        {"node":4,"start":"10:45","end":"11:30"},{"node":5,"start":"11:40","end":"12:25"},
        {"node":6,"start":"14:00","end":"14:45"},{"node":7,"start":"14:55","end":"15:40"},
        {"node":8,"start":"16:00","end":"16:45"},{"node":9,"start":"17:05","end":"17:50"},
        {"node":10,"start":"18:00","end":"18:45"},{"node":11,"start":"18:55","end":"19:40"},
        {"node":12,"start":"19:50","end":"20:35"}]"#;

fn own_course(id: i64, day: i32, sn: i32, step: i32, st: &str, en: &str) -> Course {
    Course {
        id,
        group_id: "g".into(),
        table_id: 1,
        course_name: "B".into(),
        day,
        start_node: sn,
        step,
        start_week: 1,
        end_week: 16,
        color: String::new(),
        own_time: true,
        start_time: st.into(),
        end_time: en.into(),
        ..Course::default()
    }
}

fn reg_course(id: i64, day: i32, sn: i32, step: i32) -> Course {
    Course {
        id,
        group_id: "g".into(),
        table_id: 1,
        course_name: "REG".into(),
        day,
        start_node: sn,
        step,
        start_week: 1,
        end_week: 16,
        color: String::new(),
        ..Course::default()
    }
}

// ---- courseTimeParts / courseTimeString ----

#[test]
fn course_time_parts_joins_first_start_and_last_end() {
    let parts = course_time_parts(1, 2, DEFAULT_TIME_JSON, false, "", "").unwrap();
    assert_eq!(("08:00".to_string(), "09:40".to_string()), parts);
    assert_eq!(
        Some("08:00-09:40".to_string()),
        course_time_string(1, 2, DEFAULT_TIME_JSON, false, "", "")
    );
}

#[test]
fn course_time_parts_own_time_returns_raw_unformatted_strings() {
    // ownTime 覆盖值原样返回, 不做 HH:mm 归一(基线 :135-137)
    let parts = course_time_parts(11, 2, DEFAULT_TIME_JSON, true, "8:05", "9:5").unwrap();
    assert_eq!(("8:05".to_string(), "9:5".to_string()), parts);
}

#[test]
fn course_time_parts_own_time_blank_falls_back_to_nodes() {
    let parts = course_time_parts(11, 2, DEFAULT_TIME_JSON, true, "", "22:00").unwrap();
    assert_eq!(("20:50".to_string(), "22:30".to_string()), parts);
}

#[test]
fn course_time_parts_missing_node_is_none() {
    assert_eq!(
        None,
        course_time_parts(11, 3, DEFAULT_TIME_JSON, false, "", "")
    );
    assert_eq!(None, course_time_parts(1, 1, "不是JSON", false, "", ""));
}

// ---- timeSlotsFor ----

#[test]
fn time_slots_for_maps_each_node_to_one_slot() {
    let slots = time_slots_for(DEFAULT_TIME_JSON);
    assert_eq!(12, slots.len());
    assert_eq!("1", slots[0].label);
    assert_eq!("08:00", slots[0].display_start);
    assert_eq!("08:45", slots[0].display_end);
    assert_eq!((1, 1), (slots[0].node_start, slots[0].node_end));
    assert_eq!("08:00-08:45", slots[0].time_string());
    assert!(!slots[0].is_placeholder());
}

#[test]
fn time_slots_for_invalid_json_is_empty_not_editor_fallback() {
    // timeSlotsFor 走 parseNodes(严格), 不是 parseTimeSlotRows(12 行 smart 兜底)
    assert!(time_slots_for("不是JSON").is_empty());
}

// ---- timeToFractionalRows ----

#[test]
fn fractional_rows_inside_slot_is_row_plus_minute_ratio() {
    let slots = time_slots_for(TJ);
    let (s, e) = time_to_fractional_rows("16:40", "16:50", &slots).unwrap();
    assert!((s - (7.0 + 40.0 / 45.0)).abs() < 0.001, "start={s}");
    // 16:50 落在空隙 → 归属下一行(节9)顶端 = 8.0
    assert_eq!(8.0, e);
}

#[test]
fn fractional_rows_boundaries_and_degenerate() {
    let slots = time_slots_for(TJ);
    let (s, e) = time_to_fractional_rows("07:00", "23:00", &slots).unwrap();
    assert_eq!(0.0, s, "早于首槽位 → 0");
    assert_eq!(12.0, e, "晚于末槽位 → 槽位总数");
    assert_eq!(None, time_to_fractional_rows("09:00", "08:00", &slots));
    assert_eq!(None, time_to_fractional_rows("不是时间", "09:00", &slots));
    assert_eq!(None, time_to_fractional_rows("08:00", "09:00", &[]));
}

// ---- buildRenderSlotPlan ----

#[test]
fn render_plan_without_own_time_equals_plain_slots_and_no_weights() {
    let plan = build_render_slot_plan(&[reg_course(1, 1, 8, 1)], TJ);
    assert_eq!(time_slots_for(TJ), plan.slots);
    assert_eq!(None, plan.slot_weights);
}

#[test]
fn render_plan_synthesizes_gap_placeholder_for_terminating_course() {
    let b = own_course(2, 1, 8, 1, "16:40", "16:50");
    let plan = build_render_slot_plan(&[reg_course(1, 1, 8, 1), b], TJ);
    assert_eq!(13, plan.slots.len());
    let ph = &plan.slots[8];
    assert!(ph.is_placeholder());
    assert_eq!("", ph.label);
    assert_eq!("16:45", ph.display_start);
    assert_eq!("16:50", ph.display_end);
    assert_eq!((8, 8), (ph.node_start, ph.node_end));
    let ws = plan.slot_weights.unwrap();
    assert_eq!(13, ws.len());
    assert_eq!(1.0, ws[7]);
    // 5/45 ≈ 0.111 低于可见下限 → 抬到 0.36
    assert_eq!(PLACEHOLDER_MIN_WEIGHT, ws[8]);
}

#[test]
fn render_plan_union_takes_longest_overflow_and_min_start() {
    let b1 = own_course(2, 1, 8, 1, "16:40", "16:50");
    let b2 = own_course(3, 1, 8, 1, "16:46", "16:55");
    let plan = build_render_slot_plan(&[b1, b2], TJ);
    let ph = plan.slots.iter().find(|s| s.is_placeholder()).unwrap();
    assert_eq!("16:45", ph.display_start);
    assert_eq!("16:55", ph.display_end, "谁长听谁的");
    let ws = plan.slot_weights.unwrap();
    // 10/45 ≈ 0.222 仍低于 0.36
    assert_eq!(PLACEHOLDER_MIN_WEIGHT, ws[8]);
}

#[test]
fn render_plan_no_placeholder_when_course_spans_gap_or_ends_at_left_edge() {
    // 课尾延伸过右节开始 → 连续跨节, 不合成
    let spanning = own_course(2, 1, 8, 2, "16:40", "17:10");
    assert_eq!(None, build_render_slot_plan(&[spanning], TJ).slot_weights);
    // 课尾恰在左节 end → 不满足 et > leftEnd
    let at_edge = own_course(3, 1, 8, 1, "16:00", "16:45");
    assert_eq!(None, build_render_slot_plan(&[at_edge], TJ).slot_weights);
    // 课尾恰在右节 start → 满足 et <= rightStart, 合成整空隙
    let at_right = own_course(4, 1, 8, 1, "16:40", "17:05");
    let plan = build_render_slot_plan(&[at_right], TJ);
    let ph = plan.slots.iter().find(|s| s.is_placeholder()).unwrap();
    assert_eq!(
        ("16:45", "17:05"),
        (ph.display_start.as_str(), ph.display_end.as_str())
    );
}

#[test]
fn render_plan_skips_unparseable_own_time_courses() {
    let bad = own_course(2, 1, 8, 1, "16:40", "不是时间");
    let reversed = own_course(3, 1, 8, 1, "16:50", "16:40");
    assert_eq!(
        None,
        build_render_slot_plan(&[bad, reversed], TJ).slot_weights
    );
}

#[test]
fn render_plan_with_caller_base_slots_uses_base_gaps() {
    let base = time_slots_for(TJ).into_iter().take(9).collect::<Vec<_>>();
    let b = own_course(2, 1, 8, 1, "16:40", "16:50");
    let plan = build_render_slot_plan_with_base(&[b], TJ, base);
    assert_eq!(10, plan.slots.len());
    assert!(plan.slots[8].is_placeholder());
}

#[test]
fn cluster_geometry_span_is_end_minus_start_not_end() {
    // ClusterOwnTimeGeometryTest.ownTime_cluster_span_is_endMinusStart_notEnd
    let reg = reg_course(1, 1, 8, 1);
    let b = own_course(2, 1, 8, 1, "16:40", "16:50");
    let plan = build_render_slot_plan(&[reg, b.clone()], TJ);
    let (s, e) = time_to_fractional_rows("16:40", "16:50", &plan.slots).unwrap();
    let span = e - s;
    assert!((span - 1.111).abs() < 0.01, "span={span}");
    assert!(span < 2.0, "span 严禁等于 endFrac(旧 bug 本体)");
}

#[test]
fn cluster_geometry_weighted_axis_b_top_above_1645_line() {
    // ClusterOwnTimeGeometryTest.weighted_axis_B_top_above_1645_line
    let reg = reg_course(1, 1, 8, 1);
    let b = own_course(2, 1, 8, 1, "16:40", "16:50");
    let plan = build_render_slot_plan(&[reg, b], TJ);
    let ws = plan.slot_weights.unwrap();
    let y_of_rows = |r: f32| -> f32 {
        let mut acc = 0.0f32;
        let full = (r as usize).min(ws.len());
        for w in &ws[..full] {
            acc += w;
        }
        if full < ws.len() && r > full as f32 {
            acc += ws[full] * (r - full as f32);
        }
        acc
    };
    let (s, _) = time_to_fractional_rows("16:40", "16:50", &plan.slots).unwrap();
    let idx8 = plan
        .slots
        .iter()
        .position(|x| x.node_start == 8 && !x.is_placeholder())
        .unwrap();
    let b_top = y_of_rows(s);
    let line1645 = y_of_rows((idx8 + 1) as f32);
    assert!(
        b_top < line1645,
        "B 顶端 {b_top} 必须在 16:45 线 {line1645} 之上"
    );
    assert!((s - (7.0 + 40.0 / 45.0)).abs() < 0.001);
}

// ---- effectiveCourseTime ----

#[test]
fn effective_course_time_irregular_normalizes_via_local_time_to_string() {
    assert_eq!(
        Some(("08:05".to_string(), "09:05".to_string())),
        effective_course_time(true, "8:05", "9:05", 1, 2, DEFAULT_TIME_JSON)
    );
    assert_eq!(
        Some(("20:50:30".to_string(), "22:00".to_string())),
        effective_course_time(true, "20:50:30", "22:00", 1, 2, DEFAULT_TIME_JSON)
    );
    // 秒段不可解析 → ?: 0 怪癖(基线 :1037)
    assert_eq!(
        Some(("20:50".to_string(), "22:00".to_string())),
        effective_course_time(true, "20:50:xx", "22:00", 1, 2, DEFAULT_TIME_JSON)
    );
    assert_eq!(
        None,
        effective_course_time(true, "24:00", "22:00", 1, 2, DEFAULT_TIME_JSON)
    );
    assert_eq!(
        None,
        effective_course_time(true, "", "22:00", 1, 2, DEFAULT_TIME_JSON)
    );
}

#[test]
fn effective_course_time_standard_reads_node_span() {
    assert_eq!(
        Some(("20:50".to_string(), "22:30".to_string())),
        effective_course_time(false, "", "", 11, 2, DEFAULT_TIME_JSON)
    );
    assert_eq!(
        None,
        effective_course_time(false, "", "", 11, 0, DEFAULT_TIME_JSON)
    );
    assert_eq!(
        None,
        effective_course_time(false, "", "", 11, 3, DEFAULT_TIME_JSON)
    );
    // endNode 超出 Int 范围 → None(基线 Long 防溢出, :1022-1023)
    assert_eq!(
        None,
        effective_course_time(false, "", "", i32::MAX, 2, DEFAULT_TIME_JSON)
    );
}

// ---- previewPeriodTableChange ----

#[test]
fn preview_detects_per_node_change_even_when_endpoints_unchanged() {
    // 2026-09-16 修复本体: 连堂课 1-2 只改第 1 节结束时间, 首尾对不变仍必须报变化
    let new_json = DEFAULT_TIME_JSON.replace("\"end\":\"08:45\"", "\"end\":\"08:50\"");
    let courses = vec![reg_course(7, 1, 1, 2)];
    let preview = preview_period_table_change(DEFAULT_TIME_JSON, &new_json, &courses);
    assert_eq!(0, preview.unchanged_count);
    assert_eq!(1, preview.changed_courses.len());
    let ch = &preview.changed_courses[0];
    assert_eq!(7, ch.course_id);
    assert_eq!(vec![1], ch.changed_nodes);
    assert_eq!(Some("08:00-09:40".to_string()), ch.old_time);
    assert_eq!(Some("08:00-09:40".to_string()), ch.new_time);
}

#[test]
fn preview_skips_own_time_courses_entirely() {
    let new_json = DEFAULT_TIME_JSON.replace("\"end\":\"08:45\"", "\"end\":\"08:50\"");
    let courses = vec![
        own_course(2, 1, 1, 2, "08:10", "09:30"),
        reg_course(3, 1, 5, 1),
    ];
    let preview = preview_period_table_change(DEFAULT_TIME_JSON, &new_json, &courses);
    assert_eq!(1, preview.unchanged_count, "ownTime 既不算变化也不算无变化");
    assert!(preview.changed_courses.is_empty());
}

#[test]
fn preview_missing_row_counts_as_change_with_null_side() {
    let new_json = r#"[{"node":1,"start":"08:00","end":"08:45"}]"#;
    let courses = vec![reg_course(9, 1, 1, 2)];
    let preview = preview_period_table_change(DEFAULT_TIME_JSON, new_json, &courses);
    assert_eq!(1, preview.changed_courses.len());
    let ch = &preview.changed_courses[0];
    assert_eq!(vec![2], ch.changed_nodes);
    assert_eq!(Some("08:00-09:40".to_string()), ch.old_time);
    assert_eq!(None, ch.new_time, "新表缺第 2 节 → 无法解释");
}

// ---- 边缘节次 ----

fn row(node: i32, start: &str, end: &str, edge: Option<EdgeClass>) -> TimeSlotRow {
    TimeSlotRow {
        node,
        start: start.into(),
        end: end.into(),
        edge_class: edge,
    }
}

#[test]
fn insert_edge_node_allocates_zero_then_negative_and_after_tail() {
    let j1 = insert_edge_node(DEFAULT_TIME_JSON, EdgeClass::Before, "07:00", "07:45");
    assert!(j1.contains(r#"{"node":0,"start":"07:00","end":"07:45","edge":"before"}"#));
    let j2 = insert_edge_node(&j1, EdgeClass::Before, "06:00", "06:45");
    assert!(j2.contains(r#"{"node":-1,"start":"06:00","end":"06:45","edge":"before"}"#));
    let j3 = insert_edge_node(DEFAULT_TIME_JSON, EdgeClass::After, "22:40", "23:25");
    assert!(j3.contains(r#"{"node":13,"start":"22:40","end":"23:25","edge":"after"}"#));
    let j4 = insert_edge_node(&j3, EdgeClass::After, "23:30", "23:59");
    assert!(j4.contains(r#"{"node":14,"#));
}

#[test]
fn max_standard_node_ignores_edges() {
    assert_eq!(12, max_standard_node(DEFAULT_TIME_JSON));
    let with_edges = insert_edge_node(
        &insert_edge_node(DEFAULT_TIME_JSON, EdgeClass::Before, "07:00", "07:45"),
        EdgeClass::After,
        "22:40",
        "23:25",
    );
    assert_eq!(12, max_standard_node(&with_edges));
    assert_eq!(0, max_standard_node("[]"));
}

#[test]
fn remove_edge_node_only_when_edge_and_unused() {
    let j = insert_edge_node(DEFAULT_TIME_JSON, EdgeClass::After, "22:40", "23:25");
    // 标准节点不回收
    assert_eq!(
        j,
        remove_edge_node_if_unused(&j, 1, &std::collections::HashSet::new())
    );
    // 有课程引用不回收
    assert_eq!(
        j,
        remove_edge_node_if_unused(&j, 13, &[13].into_iter().collect())
    );
    // 边缘且未引用 → 回收
    let removed = remove_edge_node_if_unused(&j, 13, &std::collections::HashSet::new());
    assert_eq!(
        build_time_json_from_rows(&[
            row(1, "08:00", "08:45", None),
            row(2, "08:55", "09:40", None),
            row(3, "10:00", "10:45", None),
            row(4, "10:55", "11:40", None),
            row(5, "14:00", "14:45", None),
            row(6, "14:55", "15:40", None),
            row(7, "16:00", "16:45", None),
            row(8, "16:55", "17:40", None),
            row(9, "19:00", "19:45", None),
            row(10, "19:55", "20:40", None),
            row(11, "20:50", "21:35", None),
            row(12, "21:45", "22:30", None),
        ]),
        removed
    );
    // 节点不存在 → 原样
    assert_eq!(
        j,
        remove_edge_node_if_unused(&j, 99, &std::collections::HashSet::new())
    );
}

#[test]
fn reclaim_unused_edge_nodes_walks_both_directions() {
    let j = insert_edge_node(
        &insert_edge_node(
            &insert_edge_node(DEFAULT_TIME_JSON, EdgeClass::Before, "07:00", "07:45"),
            EdgeClass::Before,
            "06:00",
            "06:45",
        ),
        EdgeClass::After,
        "22:40",
        "23:25",
    );
    let kept = reclaim_unused_edge_nodes(&j, &[0, 13].into_iter().collect());
    assert!(
        !kept.contains("\"node\":-1"),
        "被引用的 0/13 保留, 未引用的 -1 回收: {kept}"
    );
    assert!(kept.contains("\"node\":0"));
    assert!(kept.contains("\"node\":13"));
}

#[test]
fn edge_nodes_of_before_desc_after_asc() {
    let j = insert_edge_node(
        &insert_edge_node(
            &insert_edge_node(DEFAULT_TIME_JSON, EdgeClass::Before, "07:00", "07:45"),
            EdgeClass::Before,
            "06:00",
            "06:45",
        ),
        EdgeClass::After,
        "22:40",
        "23:25",
    );
    assert_eq!(vec![0, -1], edge_nodes_of(&j, EdgeClass::Before));
    assert_eq!(vec![13], edge_nodes_of(&j, EdgeClass::After));
}

#[test]
fn edge_candidates_group_order_and_new_slots() {
    let plain = edge_candidates(DEFAULT_TIME_JSON);
    assert_eq!(2, plain.len());
    assert_eq!((0, false), (plain[0].node, plain[0].exists));
    assert_eq!((13, false), (plain[1].node, plain[1].exists));
    assert_eq!(EdgeClass::Before, plain[0].edge_class());
    assert_eq!(EdgeClass::After, plain[1].edge_class());

    let j = insert_edge_node(
        &insert_edge_node(
            &insert_edge_node(DEFAULT_TIME_JSON, EdgeClass::Before, "07:00", "07:45"),
            EdgeClass::Before,
            "06:00",
            "06:45",
        ),
        EdgeClass::After,
        "22:40",
        "23:25",
    );
    let cands = edge_candidates(&j);
    assert_eq!(
        vec![(-2, false), (-1, true), (0, true), (13, true), (14, false)],
        cands.iter().map(|c| (c.node, c.exists)).collect::<Vec<_>>()
    );
    assert_eq!("06:00", cands[1].start);
}

#[test]
fn update_edge_node_times_only_touches_edge_rows() {
    let j = insert_edge_node(DEFAULT_TIME_JSON, EdgeClass::Before, "07:00", "07:45");
    assert_eq!(
        j,
        update_edge_node_times(&j, 1, "09:00", "09:45"),
        "标准行不可改"
    );
    assert_eq!(
        j,
        update_edge_node_times(&j, 99, "09:00", "09:45"),
        "不存在原样"
    );
    let updated = update_edge_node_times(&j, 0, "06:30", "07:15");
    assert!(updated.contains(r#"{"node":0,"start":"06:30","end":"07:15","edge":"before"}"#));
}
