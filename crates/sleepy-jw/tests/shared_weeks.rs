//! Contract tests for the shared week/parity/boundary layer.
//! Kotlin parity: JwParity.kt / JwExplicitScheduleBounds.kt / JwSchoolWeekRanges.kt /
//! JwCourseWeeks.kt + JwUcasParser.splitWeekRuns (b356e2349).
//! Cases ported verbatim from JwParityTest / JwSchoolNodeRangesTest /
//! JwUcasParserTest(`splitWeekRuns covers parity gaps and mixed steps`).

use sleepy_jw::bounds::{
    explicit_schedule_end, explicit_schedule_pair, EXPLICIT_SCHEDULE_RESOURCE_BOUND,
};
use sleepy_jw::course::Course;
use sleepy_jw::parity::adjusted_range;
use sleepy_jw::week_ranges::{school_node_ranges, school_week_ranges};
use sleepy_jw::weeks::{merge_course_weeks, split_week_runs, WeekRun};

// ---- JwParityTest, 5 cases verbatim ----

#[test]
fn weekly_parity_zero_returns_range_untouched() {
    assert_eq!(adjusted_range(3, 16, 0), (3, 16));
    assert_eq!(adjusted_range(6, 6, 0), (6, 6));
}

#[test]
fn odd_parity_bumps_even_start_to_odd() {
    assert_eq!(adjusted_range(2, 15, 1), (3, 15));
    assert_eq!(adjusted_range(3, 15, 1), (3, 15));
}

#[test]
fn even_parity_bumps_odd_start_to_even() {
    assert_eq!(adjusted_range(1, 16, 2), (2, 16));
    assert_eq!(adjusted_range(2, 16, 2), (2, 16));
}

#[test]
fn single_week_range_with_mismatched_parity_does_not_invert() {
    // 审计核心场景: "6-6周(单)" 起点 6 偶 → 抬 7, 原 (7,6) 倒挂
    assert_eq!(adjusted_range(6, 6, 1), (7, 7));
    assert_eq!(adjusted_range(5, 5, 2), (6, 6));
}

#[test]
fn discrete_week_series_with_parity_each_segment_stays_ordered() {
    let out: Vec<(i32, i32)> = [2, 4, 6, 8]
        .iter()
        .map(|w| adjusted_range(*w, *w, 2))
        .collect();
    assert_eq!(out, vec![(2, 2), (4, 4), (6, 6), (8, 8)]);
}

// ---- JwExplicitScheduleBounds: allocation guard, not a semester claim ----

#[test]
fn explicit_schedule_resource_bound_is_366() {
    assert_eq!(EXPLICIT_SCHEDULE_RESOURCE_BOUND, 366);
}

#[test]
fn explicit_schedule_end_validates_both_inputs_and_the_sum() {
    assert_eq!(explicit_schedule_end(1, 1), Some(1));
    assert_eq!(explicit_schedule_end(366, 1), Some(366));
    assert_eq!(explicit_schedule_end(1, 366), Some(366));
    assert_eq!(explicit_schedule_end(10, 3), Some(12));
    assert_eq!(explicit_schedule_end(0, 1), None);
    assert_eq!(explicit_schedule_end(367, 1), None);
    assert_eq!(explicit_schedule_end(1, 0), None);
    assert_eq!(explicit_schedule_end(1, 367), None);
    assert_eq!(explicit_schedule_end(366, 2), None);
}

#[test]
fn explicit_schedule_pair_maps_group_to_odd_even_nodes() {
    assert_eq!(explicit_schedule_pair(1), Some((1, 2)));
    assert_eq!(explicit_schedule_pair(183), Some((365, 366)));
    assert_eq!(explicit_schedule_pair(0), None);
    assert_eq!(explicit_schedule_pair(184), None);
}

// ---- JwSchoolNodeRangesTest, 3 cases verbatim ----

#[test]
fn explicit_higher_nodes_and_holes_remain_exact() {
    assert_eq!(school_node_ranges("31-32,60"), vec![(31, 32), (60, 60)]);
    assert_eq!(
        school_node_ranges("3-5,1-3,10-11,9,3"),
        vec![(1, 5), (9, 11)]
    );
}

#[test]
fn large_intervals_are_merged_without_expanding_every_node() {
    assert_eq!(school_node_ranges("1-2147483647,2-3"), vec![(1, i32::MAX)]);
    assert_eq!(school_node_ranges("2147483647"), vec![(i32::MAX, i32::MAX)]);
}

#[test]
fn invalid_coordinates_invalidate_whole_arrangement() {
    for raw in ["0", "3-2", "-1", "1,", "1,bad", "1.5", "2147483648"] {
        assert_eq!(school_node_ranges(raw), Vec::<(i32, i32)>::new(), "{raw}");
    }
}

// ---- schoolWeekRanges: declared explicit week lists ----

#[test]
fn school_week_ranges_parses_ranges_parity_and_parenthesized_suffix() {
    assert_eq!(school_week_ranges("1-16", false), vec![(1, 16, 0)]);
    assert_eq!(school_week_ranges("1-8单", false), vec![(1, 8, 1)]);
    assert_eq!(school_week_ranges("1-8(双)", false), vec![(1, 8, 2)]);
    assert_eq!(school_week_ranges("第1-8周", false), vec![(1, 8, 0)]);
    assert_eq!(
        school_week_ranges("2,4,6", false),
        vec![(2, 2, 0), (4, 4, 0), (6, 6, 0)]
    );
    assert_eq!(
        school_week_ranges("1-5，8-10", false),
        vec![(1, 5, 0), (8, 10, 0)]
    );
    // Kotlin 的括号组只接受 ([单双]周?), "(1-5)" matchEntire 失败 → 整组作废。
    assert_eq!(
        school_week_ranges("（1-5）", false),
        Vec::<(i32, i32, i32)>::new()
    );
    // 全角括号归一化后 parity 后缀仍可解析。
    assert_eq!(school_week_ranges("1-5（单）", false), vec![(1, 5, 1)]);
    assert_eq!(school_week_ranges(" 1 - 5 ", false), vec![(1, 5, 0)]);
}

#[test]
fn school_week_ranges_conflicting_parity_invalidates_everything() {
    assert_eq!(
        school_week_ranges("1-8单(双)", false),
        Vec::<(i32, i32, i32)>::new()
    );
    assert_eq!(
        school_week_ranges("1-8,bad", false),
        Vec::<(i32, i32, i32)>::new()
    );
    assert_eq!(
        school_week_ranges("0-8", false),
        Vec::<(i32, i32, i32)>::new()
    );
    assert_eq!(
        school_week_ranges("8-1", false),
        Vec::<(i32, i32, i32)>::new()
    );
    assert_eq!(
        school_week_ranges("1-367", false),
        Vec::<(i32, i32, i32)>::new()
    );
    assert_eq!(school_week_ranges("", false), Vec::<(i32, i32, i32)>::new());
}

#[test]
fn school_week_ranges_trailing_parity_applies_to_all_when_unique() {
    // JwRucParser / JwJxauParser use trailingParityAppliesToAll = true.
    assert_eq!(
        school_week_ranges("1-5,8-10(单)", true),
        vec![(1, 5, 1), (8, 10, 1)]
    );
    assert_eq!(
        school_week_ranges("1-5,8-10单", true),
        vec![(1, 5, 1), (8, 10, 1)]
    );
    // Two parity markers in the text: suffix rule does not fire.
    assert_eq!(
        school_week_ranges("1-5单,8-10双", true),
        vec![(1, 5, 1), (8, 10, 2)]
    );
    // Without the flag the trailing marker only applies to its own token.
    assert_eq!(
        school_week_ranges("1-5,8-10(单)", false),
        vec![(1, 5, 0), (8, 10, 1)]
    );
}

#[test]
fn school_week_ranges_deduplicates_identical_triples() {
    assert_eq!(
        school_week_ranges("1-5,1-5,8", false),
        vec![(1, 5, 0), (8, 8, 0)]
    );
}

#[test]
fn school_week_ranges_dedup_is_global_and_order_preserving() {
    // Kotlin result.distinct() is global order-preserving dedup, not adjacent
    // dedup: "1-5,8,1-5" yields two triples with 8 kept between them.
    assert_eq!(
        school_week_ranges("1-5,8,1-5", false),
        vec![(1, 5, 0), (8, 8, 0)]
    );
    // Same range with different parity is a distinct triple and survives.
    assert_eq!(
        school_week_ranges("1-5单,8,1-5", false),
        vec![(1, 5, 1), (8, 8, 0), (1, 5, 0)]
    );
    assert_eq!(
        school_week_ranges("1-5,8,1-5,8", false),
        vec![(1, 5, 0), (8, 8, 0)]
    );
}

// ---- JwUcasParserTest: splitWeekRuns covers parity gaps and mixed steps ----

#[test]
fn split_week_runs_covers_parity_gaps_and_mixed_steps() {
    fn triples(weeks: &[i32]) -> Vec<(i32, i32, i32)> {
        split_week_runs(weeks)
            .iter()
            .map(|r| (r.start_week, r.end_week, r.course_type))
            .collect()
    }
    // 缺口断开: {2,3,4,5,7..12} → [2-5] + [7-12]
    assert_eq!(
        triples(&[2, 3, 4, 5, 7, 8, 9, 10, 11, 12]),
        vec![(2, 5, 0), (7, 12, 0)]
    );
    // 步长 2 同奇偶 → 单条单/双周
    assert_eq!(triples(&[2, 4, 6, 8]), vec![(2, 8, 2)]);
    assert_eq!(triples(&[1, 3, 5]), vec![(1, 5, 1)]);
    // 单元素 → 每周
    assert_eq!(triples(&[3]), vec![(3, 3, 0)]);
    // 步长 2 段被缺口打断: {2,4} + {8} → [2-4 双周] + [8 每周]
    assert_eq!(triples(&[2, 4, 8]), vec![(2, 4, 2), (8, 8, 0)]);
    // 步长切换断开: {2,3} 每周 + {5,6} 每周
    assert_eq!(triples(&[2, 3, 5, 6]), vec![(2, 3, 0), (5, 6, 0)]);
    // 连续 1-16 → 单条每周
    let all: Vec<i32> = (1..=16).collect();
    assert_eq!(triples(&all), vec![(1, 16, 0)]);
    // 非正数与重复被过滤
    assert_eq!(triples(&[0, -1, 3, 3]), vec![(3, 3, 0)]);
    assert!(split_week_runs(&[]).is_empty());
}

// ---- mergeCourseWeeks: union only identical arrangements ----

#[test]
fn merge_course_weeks_unions_identical_arrangements_only() {
    let a = Course::new("课", "A", "王", 1, 1, 2, 1, 5);
    let b = Course::new("课", "A", "王", 1, 1, 2, 6, 10);
    let merged = merge_course_weeks(&[a.clone(), b]);
    assert_eq!(merged.len(), 1);
    assert_eq!(
        (
            merged[0].start_week,
            merged[0].end_week,
            merged[0].course_type
        ),
        (1, 10, 0)
    );
    // Different teacher stays distinct.
    let c = Course::new("课", "A", "李", 1, 1, 2, 1, 5);
    assert_eq!(merge_course_weeks(&[a, c]).len(), 2);
}

#[test]
fn merge_course_weeks_compresses_parity_and_splits_holes() {
    // 单周 1-5 与双周 2-6 合并 → 每周 1-6
    let odd = Course {
        course_type: 1,
        ..Course::new("课", "A", "王", 1, 1, 2, 1, 5)
    };
    let even = Course {
        course_type: 2,
        ..Course::new("课", "A", "王", 1, 1, 2, 2, 6)
    };
    let merged = merge_course_weeks(&[odd, even]);
    assert_eq!(merged.len(), 1);
    assert_eq!(
        (
            merged[0].start_week,
            merged[0].end_week,
            merged[0].course_type
        ),
        (1, 6, 0)
    );
    // 带洞的显式周集拆段而不是造洞周课
    let a = Course::new("课", "A", "王", 1, 1, 2, 2, 5);
    let b = Course::new("课", "A", "王", 1, 1, 2, 7, 12);
    let merged = merge_course_weeks(&[a, b]);
    let spans: Vec<(i32, i32, i32)> = merged
        .iter()
        .map(|c| (c.start_week, c.end_week, c.course_type))
        .collect();
    assert_eq!(spans, vec![(2, 5, 0), (7, 12, 0)]);
}

#[test]
fn merge_course_weeks_drops_out_of_bound_entries() {
    let bad_start = Course::new("课", "A", "王", 1, 1, 2, 0, 5);
    let bad_end = Course::new("课", "A", "王", 1, 1, 2, 5, 4);
    let bad_type = Course {
        course_type: 3,
        ..Course::new("课", "A", "王", 1, 1, 2, 1, 5)
    };
    let over = Course::new("课", "A", "王", 1, 1, 2, 1, 367);
    assert!(merge_course_weeks(&[bad_start, bad_end, bad_type, over]).is_empty());
}

#[test]
fn week_run_type_constants_match_ucas() {
    let runs = split_week_runs(&[1, 3, 5]);
    assert_eq!(
        runs,
        vec![WeekRun {
            start_week: 1,
            end_week: 5,
            course_type: 1
        }]
    );
}
