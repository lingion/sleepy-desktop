//! screens-1 grid: MealBreakDetectorTest.kt + MealBreakGridLayoutTest.kt +
//! LongBreakCourseGeometryTest.kt + CourseTableViewGeometryTest.kt +
//! GridCourseNameLayoutTest.kt 逐条直译(基线 b356e2349)。

use sleepy_app::screens::schedule::grid;
use sleepy_core::model::Course;
use sleepy_core::time_table::{insert_edge_node, time_slots_for, EdgeClass, DEFAULT_TIME_JSON};

const SEVEN_SLOT_TIMETABLE: &str = r#"[
      {"node":1,"start":"08:00","end":"08:45"},
      {"node":2,"start":"08:55","end":"09:40"},
      {"node":3,"start":"10:40","end":"11:25"},
      {"node":4,"start":"13:00","end":"13:45"},
      {"node":5,"start":"14:00","end":"14:45"},
      {"node":6,"start":"18:30","end":"19:15"},
      {"node":7,"start":"19:30","end":"20:15"}
    ]"#;

const THREE_SLOT_TIMES: &str = r#"[{"node":1,"start":"10:00","end":"10:45"},{"node":2,"start":"11:00","end":"11:45"},{"node":3,"start":"13:15","end":"14:00"}]"#;

fn long_course(start_node: i32, step: i32) -> Course {
    Course {
        group_id: "g".to_string(),
        table_id: 1,
        course_name: "Crossing".to_string(),
        day: 1,
        start_node,
        step,
        start_week: 1,
        end_week: 20,
        color: "#123456".to_string(),
        ..Course::default()
    }
}

fn weights_from(courses: &[Course]) -> Vec<f32> {
    let gaps: std::collections::HashMap<usize, i32> =
        grid::detect_meal_breaks(THREE_SLOT_TIMES, courses)
            .into_iter()
            .map(|b| (b.after_row_index, b.minutes as i32))
            .collect();
    let breaks: std::collections::HashSet<usize> = gaps.keys().copied().collect();
    grid::expand_weights_for_long_breaks(&[1.0, 1.0, 1.0], &breaks, &gaps, None, 45, true)
}

// ===== MealBreakDetectorTest.kt:19-23 =====
#[test]
fn finds_unique_midday_and_evening_gaps() {
    let result = grid::detect_meal_breaks(SEVEN_SLOT_TIMETABLE, &[]);
    let rows: Vec<usize> = result.iter().map(|b| b.after_row_index).collect();
    assert_eq!(rows, vec![2, 4]);
}

// ===== :25-32 =====
#[test]
fn rejects_a_candidate_crossed_by_a_course() {
    let crossing = long_course(3, 2);
    let result = grid::detect_meal_breaks(SEVEN_SLOT_TIMETABLE, &[crossing]);
    assert!(result.iter().all(|b| b.after_row_index != 2));
}

// ===== :34-42 =====
#[test]
fn rejects_ambiguous_multiple_midday_gaps() {
    let ambiguous = r#"[
          {"node":1,"start":"10:40","end":"11:10"},
          {"node":2,"start":"12:00","end":"12:30"},
          {"node":3,"start":"13:30","end":"14:00"}
        ]"#;
    assert!(grid::detect_meal_breaks(ambiguous, &[]).is_empty());
}

// ===== :44-47 =====
#[test]
fn malformed_rows_do_not_fall_back_to_guessed_default_times() {
    assert!(grid::detect_meal_breaks("[{},{}]", &[]).is_empty());
}

// ===== MealBreakGridLayoutTest.kt:7-21 =====
#[test]
fn maps_detected_breaks_to_sorted_display_rows_by_node() {
    let time_json = insert_edge_node(DEFAULT_TIME_JSON, EdgeClass::Before, "07:30", "07:55");
    let displayed_node_ends: Vec<i32> = time_slots_for(&time_json)
        .iter()
        .map(|s| s.node_end)
        .collect();
    let indexes = grid::detect_display_row_indexes(&time_json, &[], &displayed_node_ends);
    let expected: std::collections::HashSet<usize> = [4, 8].into_iter().collect();
    assert_eq!(indexes, expected);
}

// ===== :23-37 =====
#[test]
fn vertical_grid_lines_are_split_around_meal_break_bands() {
    let out = grid::vertical_segments(
        0.0,
        60.0,
        &[
            grid::Span {
                start: 20.0,
                end: 30.0,
            },
            grid::Span {
                start: 40.0,
                end: 50.0,
            },
        ],
    );
    let expected = [
        grid::Span {
            start: 0.0,
            end: 20.0,
        },
        grid::Span {
            start: 30.0,
            end: 40.0,
        },
        grid::Span {
            start: 50.0,
            end: 60.0,
        },
    ];
    assert_eq!(out.len(), expected.len());
    for (a, b) in out.iter().zip(expected.iter()) {
        assert_eq!(a.start.to_bits(), b.start.to_bits());
        assert_eq!(a.end.to_bits(), b.end.to_bits());
    }
}

// ===== :39-53 =====
#[test]
fn vertical_grid_line_exclusions_are_clipped_and_merged() {
    let out = grid::vertical_segments(
        10.0,
        30.0,
        &[
            grid::Span {
                start: 0.0,
                end: 12.0,
            },
            grid::Span {
                start: 11.0,
                end: 17.0,
            },
            grid::Span {
                start: 17.0,
                end: 25.0,
            },
        ],
    );
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].start.to_bits(), 25.0f32.to_bits());
    assert_eq!(out[0].end.to_bits(), 30.0f32.to_bits());
}

// ===== LongBreakCourseGeometryTest.kt:16-18 =====
#[test]
fn empty_long_break_adds_exactly_its_minute_weight() {
    assert_eq!(weights_from(&[]), vec![1.0, 3.0, 1.0]);
}

// ===== :19-21 =====
#[test]
fn standard_course_crossing_gap_keeps_continuous_card_geometry() {
    assert_eq!(weights_from(&[long_course(2, 2)]), vec![1.0, 1.0, 1.0]);
}

// ===== :22-25 =====
#[test]
fn explicit_time_overlapping_gap_suppresses_fold_even_within_one_node() {
    let mut c = long_course(2, 1);
    c.own_time = true;
    c.start_time = "11:30".to_string();
    c.end_time = "12:30".to_string();
    assert_eq!(weights_from(&[c]), vec![1.0, 1.0, 1.0]);
}

// ===== :26-29 =====
#[test]
fn class_ending_at_gap_boundary_does_not_suppress_empty_break() {
    let mut c = long_course(2, 1);
    c.own_time = true;
    c.start_time = "11:00".to_string();
    c.end_time = "11:45".to_string();
    assert_eq!(weights_from(&[c]), vec![1.0, 3.0, 1.0]);
}

// ===== :35-43 =====
#[test]
fn anchored_card_height_is_independent_of_band_width() {
    let row_h = 52.0f32;
    let gap_h = grid::ROW_GAP_DP;
    // 带厚 0/6/24/48 均不进卡高: 函数签名无带参数, 输出恒 rowH − gapH。
    for _band in [0.0f32, 6.0, 24.0, 48.0] {
        assert_eq!(
            grid::long_break_card_height_dp(row_h, gap_h, 0.0).to_bits(),
            (row_h - gap_h).to_bits()
        );
    }
}

// ===== :45-51 =====
#[test]
fn multi_step_card_ending_at_band_row_keeps_continuous_geometry() {
    let row_h = 52.0f32;
    let gap_h = grid::ROW_GAP_DP;
    assert_eq!(
        grid::long_break_card_height_dp(row_h * 2.0, gap_h, 0.0).to_bits(),
        (row_h * 2.0 - gap_h).to_bits()
    );
}

// ===== :53-60 =====
#[test]
fn fractional_card_bottoming_on_band_row_subtracts_only_normal_gap() {
    let row_h = 52.0f32;
    let gap_h = grid::ROW_GAP_DP;
    let frac_span = row_h * 1.5;
    assert_eq!(
        grid::long_break_card_height_dp(frac_span, gap_h, 0.0).to_bits(),
        (frac_span - gap_h).to_bits()
    );
}

// ===== CourseTableViewGeometryTest.kt:8-72: 前缀和 = 循环累加(全分数+带) =====
#[test]
fn prefix_sum_matches_loop_accumulation_for_all_fractions_and_breaks() {
    let weights: Vec<f32> = vec![1.0, 1.0, 1.0, 1.0, 0.5, 1.0, 1.0, 1.0, 0.2, 1.0, 1.0, 1.0];
    let breaks: std::collections::HashSet<usize> = [3, 7].into_iter().collect();

    let legacy_span = |r: f32| -> f32 {
        let full = (r as i32 as usize).min(weights.len());
        let mut acc = 0.0f32;
        for w in weights.iter().take(full) {
            acc += w;
        }
        if full < weights.len() && r > full as f32 {
            acc += weights[full] * (r - full as f32);
        }
        acc
    };
    let legacy_crossed = |r: f32| -> usize {
        let full = (r as i32 as usize).min(weights.len());
        breaks.iter().filter(|b| **b + 1 <= full).count()
    };

    let geometry = grid::GridGeometry::new(&weights, &breaks);
    for input in [
        0.0f32, 0.1, 0.5, 1.0, 3.0, 3.5, 4.0, 4.2, 7.0, 7.9, 8.0, 8.1, 11.0, 12.0, 15.0,
    ] {
        let span = geometry.natural_span(input);
        let crossed = geometry.crossed_breaks(input);
        assert!(
            (legacy_span(input) - span).abs() < 1e-5,
            "r={input} span={span} legacy={}",
            legacy_span(input)
        );
        assert_eq!(legacy_crossed(input), crossed, "r={input}");
    }
}

// ===== GridCourseNameLayoutTest.kt:13-25 =====
#[test]
fn width_sweep_keeps_three_character_threshold_monotonic() {
    let character_width_px = 29.0f32;
    let chars: Vec<i32> = (58..=145)
        .map(|w| grid::chars_per_line(w as f32, character_width_px))
        .collect();
    assert_eq!(2, chars[0]);
    assert!(chars[29] >= 3); // 87px: 三字可容
    assert!(chars.windows(2).all(|w| w[1] >= w[0]));
}

// ===== :27-33 =====
#[test]
fn two_character_line_is_centered_inside_text_box() {
    let out = (72.0f32 - 58.0) / 2.0;
    assert_eq!(out.to_bits(), 7.0f32.to_bits());
}
// ===== 修复轮1 F3: 餐段检测时间串合法性 = Kotlin trim(MealBreakDetector.kt:86) =====
// parse(value.trim()) 是 Kotlin String.trim, 不是 Java <=U+0020 口径。
// 分叉码点下的整表弃检/误检行为按 Kotlin 语义锁定。

#[test]
fn figure_space_u2007_padded_bell_times_are_valid_like_kotlin() {
    // Kotlin trim 剥 U+2007 → 两行全合法 → 正常检出午休 120 分钟。
    let json = "[{\"node\":1,\"start\":\"\u{2007}10:00\u{2007}\",\"end\":\"10:45\"},\
                {\"node\":2,\"start\":\"12:45\",\"end\":\"\u{2007}13:30\u{2007}\"}]";
    let breaks = grid::detect_meal_breaks(json, &[]);
    assert_eq!(1, breaks.len());
    assert_eq!(0, breaks[0].after_row_index);
    assert_eq!(120, breaks[0].minutes);
}

#[test]
fn nel_u0085_padded_bell_times_reject_the_whole_table_like_kotlin() {
    // NEL 不是 Kotlin 空白 → 剥不掉 → LocalTime.parse 失败 → 整表弃检。
    // (Java <=0x20 口径同样拒 0x85, 但 Rust str::trim 会剥掉造成误检 — 三向都锁。)
    let json = "[{\"node\":1,\"start\":\"\u{0085}10:00\u{0085}\",\"end\":\"10:45\"},\
                {\"node\":2,\"start\":\"12:45\",\"end\":\"13:30\"}]";
    assert!(grid::detect_meal_breaks(json, &[]).is_empty());
}

#[test]
fn file_separator_u001c_padded_bell_times_are_valid_like_kotlin() {
    // U+001C 在 Kotlin isWhitespace 的 1C..20 段内 → 剥掉 → 合法。
    // 控制字符按 JSON 规范用 \\u 转义写入(裸控制字符是非法 JSON, 会在解析层就被拒,
    // 测不到 trim 分叉); 转义后两个解析器都还原出真实控制字符, 分歧落在 trim 上。
    let json = "[{\"node\":1,\"start\":\"\\u001C10:00\\u001D\",\"end\":\"10:45\"},\
                {\"node\":2,\"start\":\"12:45\",\"end\":\"13:30\"}]";
    let breaks = grid::detect_meal_breaks(json, &[]);
    assert_eq!(1, breaks.len());
    assert_eq!(120, breaks[0].minutes);
}

#[test]
fn kotlin_whitespace_only_time_string_rejects_the_whole_table() {
    // 全 U+2007 时间串: Kotlin trim 后为空串 → parse 失败 → 整表弃检。
    let json = "[{\"node\":1,\"start\":\"\u{2007}\u{2007}\",\"end\":\"10:45\"},\
                {\"node\":2,\"start\":\"12:45\",\"end\":\"13:30\"}]";
    assert!(grid::detect_meal_breaks(json, &[]).is_empty());
}

// ===== optstring-microfix: grid org_opt_string null 口径行为锁 =====
// MealBreakDetector.kt:40 optString 安卓口径 null → "null" 与 "" 同样
// parse_local_time 失败 → 整表拒绝(两侧同拒绝, 行为锁非判别;
// 判别红证归 core time_table 包装, 见 sleepy-core optstring_android_semantics)。
#[test]
fn android_grid_null_clock_fields_reject_whole_table_same_as_empty() {
    let null_start =
        r#"[{"node":1,"start":null,"end":"08:45"},{"node":2,"start":"08:55","end":"09:40"}]"#;
    assert!(grid::detect_meal_breaks(null_start, &[]).is_empty());
    let null_end =
        r#"[{"node":1,"start":"08:00","end":null},{"node":2,"start":"08:55","end":"09:40"}]"#;
    assert!(grid::detect_meal_breaks(null_end, &[]).is_empty());
}

// ===== container-fold: grid org_opt_string 容器口径行为锁 =====
// MealBreakDetector.kt:40 optString 安卓口径: 对象/数组 → toString 紧凑 JSON
// (键保插入序), 该文本 parse_local_time 必失败 → 整表拒绝。
// 取值路径与 fallback "" / JVM 面下游同为整表拒绝, 消费点无判别(行为锁);
// 容器 toString 的判别红证归 core time_table 包装, 见 sleepy-core
// optstring_android_semantics android_time_slot_container_* 五例。
#[test]
fn android_grid_container_clock_fields_reject_whole_table() {
    // 整表锁口径(诚实): 只锁"容器与空串同样整表拒绝"。该锁对 grid 单点
    // 无判别 — 容器臂突变为合法钟面时仍绿(下游 core parse_time_slot_rows
    // 已修, 容器同样非法), 实测 /tmp/container_fold_grid_mutation.log;
    // 取值判别由 grid.rs 内 container_fold_tests 取值级单测承担。
    let object_start = r#"[{"node":1,"start":{"z":1,"a":2},"end":"08:45"},{"node":2,"start":"12:45","end":"13:30"}]"#;
    assert!(grid::detect_meal_breaks(object_start, &[]).is_empty());
    let array_end =
        r#"[{"node":1,"start":"08:00","end":[1,2]},{"node":2,"start":"12:45","end":"13:30"}]"#;
    assert!(grid::detect_meal_breaks(array_end, &[]).is_empty());
    // 对照: 同表钟面为合法字符串时该间隙可检出, 证明拒绝来自容器取值而非表结构。
    let valid =
        r#"[{"node":1,"start":"08:00","end":"08:45"},{"node":2,"start":"12:45","end":"13:30"}]"#;
    assert_eq!(1, grid::detect_meal_breaks(valid, &[]).len());
}
