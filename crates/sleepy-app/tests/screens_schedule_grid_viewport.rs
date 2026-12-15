//! screens-1 grid: TimetableViewportPolicyTest.kt + TimetableViewportPolicyPinchAnchorTest.kt
//! 逐条直译(冻结基线 b356e2349)。几何黄金值独立字面量 + f32 位相等。

use std::collections::HashSet;

use chrono::{NaiveTime, Timelike};
use sleepy_app::screens::schedule::grid;
use sleepy_core::model::Course;
use sleepy_core::time_table::{time_slots_for, TimeSlot, DEFAULT_TIME_JSON};

fn course(id: i64, day: i32, start_node: i32, step: i32) -> Course {
    Course {
        id,
        group_id: format!("group-{id}"),
        table_id: 1,
        course_name: format!("Course {id}"),
        day,
        start_node,
        step,
        start_week: 1,
        end_week: 16,
        color: "#FF6750A4".to_string(),
        ..Course::default()
    }
}

fn own_time_course(mut c: Course, start: &str, end: &str) -> Course {
    c.own_time = true;
    c.start_time = start.to_string();
    c.end_time = end.to_string();
    c
}

fn slots() -> Vec<TimeSlot> {
    time_slots_for(DEFAULT_TIME_JSON)
}

fn days_1_5() -> HashSet<i32> {
    (1..=5).collect()
}

fn t(h: u32, m: u32) -> NaiveTime {
    NaiveTime::from_hms_opt(h, m, 0).unwrap()
}

// ===== TimetableViewportPolicyTest.kt:38-51 =====
#[test]
fn no_term_evening_course_hides_trailing_evening_slots() {
    let result = grid::select_visible_slots(
        &[course(1, 1, 1, 1)],
        &slots(),
        &days_1_5(),
        Some(DEFAULT_TIME_JSON),
        true,
        grid::evening_start(),
    );
    assert_eq!(result.slots.len(), 8);
    assert_eq!(result.hidden_evening_count, 4);
    assert_eq!(result.slots.last().unwrap().end.hour(), 17);
}

// ===== :53-65 =====
#[test]
fn any_term_evening_course_keeps_all_evening_slots() {
    let result = grid::select_visible_slots(
        &[course(1, 1, 9, 1)],
        &slots(),
        &days_1_5(),
        Some(DEFAULT_TIME_JSON),
        true,
        grid::evening_start(),
    );
    assert_eq!(result.slots.len(), 12);
    assert_eq!(result.hidden_evening_count, 0);
}

// ===== :67-86 =====
#[test]
fn custom_course_crossing_18_00_keeps_evening_slots() {
    let result = grid::select_visible_slots(
        &[own_time_course(course(1, 1, 8, 1), "17:30", "18:20")],
        &slots(),
        &days_1_5(),
        Some(DEFAULT_TIME_JSON),
        true,
        grid::evening_start(),
    );
    assert_eq!(result.slots.len(), 12);
}

// ===== :88-99 =====
#[test]
fn evening_course_on_hidden_weekend_does_not_affect_weekday_view() {
    let result = grid::select_visible_slots(
        &[course(1, 6, 9, 1)],
        &slots(),
        &days_1_5(),
        Some(DEFAULT_TIME_JSON),
        true,
        grid::evening_start(),
    );
    assert_eq!(result.slots.len(), 8);
}

// ===== :101-112 =====
#[test]
fn unresolvable_course_keeps_full_table_as_safe_fallback() {
    let result = grid::select_visible_slots(
        &[course(1, 1, 99, 1)],
        &slots(),
        &days_1_5(),
        Some(DEFAULT_TIME_JSON),
        true,
        grid::evening_start(),
    );
    assert_eq!(result.slots.len(), 12);
}

// ===== :114-126 =====
#[test]
fn disabling_auto_hide_keeps_full_table() {
    let result = grid::select_visible_slots(
        &[],
        &slots(),
        &days_1_5(),
        Some(DEFAULT_TIME_JSON),
        false,
        grid::evening_start(),
    );
    assert_eq!(result.slots.len(), 12);
    assert_eq!(result.hidden_evening_count, 0);
}

// ===== :128-150 =====
#[test]
fn fit_height_respects_weighted_slots_and_readability_bounds() {
    assert_eq!(
        grid::fit_row_height_dp(50.0, Some(&[1.0, 1.0, 0.5]), 3, 1.0).to_bits(),
        36.0f32.to_bits()
    );
    assert_eq!(
        grid::fit_row_height_dp(300.0, Some(&[1.0, 1.0]), 2, 1.0).to_bits(),
        56.0f32.to_bits()
    );
}

// ===== :152-162 =====
#[test]
fn horizontal_span_does_not_lock_vertical_resize() {
    assert!(!grid::locks_vertical_resize(100.0, 102.0, 100.0, 140.0));
}

// ===== :164-196 =====
#[test]
fn vertical_span_locks_and_clamps_row_height() {
    assert!(grid::locks_vertical_resize(100.0, 140.0, 100.0, 102.0));
    assert_eq!(
        grid::row_height_from_vertical_span(56.0, 100.0, 300.0, 36.0, 96.0).to_bits(),
        96.0f32.to_bits()
    );
    assert_eq!(
        grid::row_height_from_vertical_span(56.0, 100.0, 10.0, 36.0, 96.0).to_bits(),
        36.0f32.to_bits()
    );
}

// ===== :198-212 =====
#[test]
fn parse_evening_start_falls_back_to_default_on_garbage() {
    assert_eq!(
        grid::parse_evening_start(Some("not-a-time")),
        grid::evening_start()
    );
    assert_eq!(grid::parse_evening_start(None), grid::evening_start());
    assert_eq!(grid::parse_evening_start(Some("19:30")), t(19, 30));
}

// ===== :214-227 =====
#[test]
fn custom_evening_start_beyond_last_slot_keeps_full_table() {
    let result = grid::select_visible_slots(
        &[course(1, 1, 9, 1)],
        &slots(),
        &days_1_5(),
        Some(DEFAULT_TIME_JSON),
        true,
        t(23, 0),
    );
    assert_eq!(result.slots.len(), 12);
    assert_eq!(result.hidden_evening_count, 0);
}

// ===== :229-248 =====
#[test]
fn custom_time_course_reaching_default_evening_keeps_evening_slots() {
    let result = grid::select_visible_slots(
        &[own_time_course(course(1, 1, 8, 1), "16:30", "18:10")],
        &slots(),
        &days_1_5(),
        Some(DEFAULT_TIME_JSON),
        true,
        grid::evening_start(),
    );
    assert_eq!(result.slots.len(), 12);
}

// ===== :250-262 =====
#[test]
fn base_row_height_is_fixed_when_adaptive_disabled() {
    assert_eq!(
        grid::base_row_height_dp(false, 40.0, 1.0).to_bits(),
        52.0f32.to_bits()
    );
    assert_eq!(
        grid::base_row_height_dp(true, 40.0, 1.0).to_bits(),
        40.0f32.to_bits()
    );
}

// ===== :264-287 =====
#[test]
fn manual_row_height_scales_both_ways_within_bounds() {
    assert_eq!(
        grid::manual_row_height_dp(52.0, 0.5, 36.0, 96.0).to_bits(),
        36.0f32.to_bits()
    );
    assert_eq!(
        grid::manual_row_height_dp(52.0, 3.0, 36.0, 96.0).to_bits(),
        96.0f32.to_bits()
    );
    assert_eq!(
        grid::manual_row_height_dp(52.0, 1.0, 36.0, 96.0).to_bits(),
        52.0f32.to_bits()
    );
}

// ===== :291-297 =====
#[test]
fn long_break_weight_expansion_is_identity_when_disabled() {
    let w = [1.0f32, 1.0, 1.0];
    let breaks: HashSet<usize> = [1].into_iter().collect();
    let minutes = [(1usize, 40i32)].into_iter().collect();
    let out = grid::expand_weights_for_long_breaks(&w, &breaks, &minutes, None, 45, false);
    assert_eq!(out, w.to_vec());
}

// ===== :299-305 =====
#[test]
fn long_break_folds_break_minutes_into_preceding_row_weight() {
    let breaks: HashSet<usize> = [1].into_iter().collect();
    let minutes = [(1usize, 45i32)].into_iter().collect();
    let out =
        grid::expand_weights_for_long_breaks(&[1.0, 1.0, 1.0], &breaks, &minutes, None, 45, true);
    assert_eq!(out, vec![1.0, 2.0, 1.0]);
}

// ===== :307-314 =====
#[test]
fn fractional_break_minutes_scale_fractionally_and_unknown_rows_are_ignored() {
    let breaks: HashSet<usize> = [1, 7].into_iter().collect();
    let minutes = [(1usize, 20i32), (7, 60)].into_iter().collect();
    let out = grid::expand_weights_for_long_breaks(&[1.0, 1.0], &breaks, &minutes, None, 40, true);
    assert_eq!(out[1].to_bits(), 1.5f32.to_bits());
    assert_eq!(out.len(), 2);
}

// ===== :316-320 =====
#[test]
fn non_positive_period_minutes_falls_back_to_45() {
    let breaks: HashSet<usize> = [0].into_iter().collect();
    let minutes = [(0usize, 45i32)].into_iter().collect();
    let out = grid::expand_weights_for_long_breaks(&[1.0], &breaks, &minutes, None, 0, true);
    assert_eq!(out[0].to_bits(), 2.0f32.to_bits());
}

// ===== :322-337 =====
#[test]
fn per_break_unit_minutes_override_the_period_default() {
    let breaks: HashSet<usize> = [1].into_iter().collect();
    let minutes = [(1usize, 20i32)].into_iter().collect();
    let units = [(1usize, 40i32)].into_iter().collect();
    let out = grid::expand_weights_for_long_breaks(
        &[1.0, 1.0],
        &breaks,
        &minutes,
        Some(&units),
        45,
        true,
    );
    assert_eq!(out[1].to_bits(), 1.5f32.to_bits());
    let out2 = grid::expand_weights_for_long_breaks(
        &[1.0, 1.0],
        &breaks,
        &[(1usize, 45i32)].into_iter().collect(),
        Some(&std::collections::HashMap::new()),
        45,
        true,
    );
    assert_eq!(out2[1].to_bits(), 2.0f32.to_bits());
}
