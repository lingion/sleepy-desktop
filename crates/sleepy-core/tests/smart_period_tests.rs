//! Ics28SmartPeriodBreakTest(b356e2349, 53 行)全量对位 + SmartPeriodConfig.kt 推导链。
//! 智慧节次自动模式: derive → buildTimeJsonFromRows → parseTimeSlotRows 无损闭环。

use sleepy_core::smart_period::{
    remap_duration_assignments_after_deletion, BreakOption, DurationOption, SmartPeriodConfig,
    SmartPeriodValidationError,
};
use sleepy_core::time_table::{build_time_json_from_rows, parse_time_slot_rows};

fn with_break() -> SmartPeriodConfig {
    SmartPeriodConfig {
        breaks: vec![BreakOption {
            minutes: 20,
            is_long: false,
            label: None,
        }],
        // 第2节后加大课间: transitionAssignments[1] = 0
        transition_assignments: (0..11)
            .map(|i| if i == 1 { Some(0) } else { None })
            .collect(),
        ..SmartPeriodConfig::default()
    }
}

#[test]
fn base_derive_is_continuous_forty_five_min_periods() {
    let rows = SmartPeriodConfig::default().derive();
    assert_eq!(12, rows.len());
    assert_eq!(
        ("08:00", "08:45"),
        (rows[0].start.as_str(), rows[0].end.as_str())
    );
    assert_eq!(
        ("08:45", "09:30"),
        (rows[1].start.as_str(), rows[1].end.as_str())
    );
    assert_eq!(
        ("09:30", "10:15"),
        (rows[2].start.as_str(), rows[2].end.as_str())
    );
    assert_eq!(
        ("16:15", "17:00"),
        (rows[11].start.as_str(), rows[11].end.as_str())
    );
}

#[test]
fn adding_break_shifts_only_rows_after_the_break() {
    let base = SmartPeriodConfig::default().derive();
    let rows = with_break().derive();
    assert_eq!(
        (base[0].start.as_str(), base[0].end.as_str()),
        (rows[0].start.as_str(), rows[0].end.as_str())
    );
    assert_eq!(
        (base[1].start.as_str(), base[1].end.as_str()),
        (rows[1].start.as_str(), rows[1].end.as_str())
    );
    assert_eq!(
        ("09:50", "10:35"),
        (rows[2].start.as_str(), rows[2].end.as_str())
    );
    assert_eq!("17:20", rows[11].end);
}

#[test]
fn derived_rows_round_trip_through_time_json_lossless() {
    let expected = with_break().derive();
    let json = build_time_json_from_rows(&expected);
    let rows = parse_time_slot_rows(&json);
    assert_eq!(
        expected
            .iter()
            .map(|r| (r.node, r.start.clone(), r.end.clone()))
            .collect::<Vec<_>>(),
        rows.iter()
            .map(|r| (r.node, r.start.clone(), r.end.clone()))
            .collect::<Vec<_>>()
    );
}

#[test]
fn validation_error_variants_in_order() {
    let mut c = SmartPeriodConfig {
        start_time: "8:00".into(),
        ..SmartPeriodConfig::default()
    };
    assert_eq!(
        Some(SmartPeriodValidationError::StartTime),
        c.validation_error()
    );
    c.start_time = "08:00".into();
    c.total_periods = 0;
    assert_eq!(
        Some(SmartPeriodValidationError::PeriodCount),
        c.validation_error()
    );
    c.total_periods = 12;
    c.period_minutes = 0;
    assert_eq!(
        Some(SmartPeriodValidationError::Duration),
        c.validation_error()
    );
    c.period_minutes = 45;
    c.start_time = "23:00".into();
    assert_eq!(
        Some(SmartPeriodValidationError::ExceedsDay),
        c.validation_error()
    );
    assert!(c.derive().is_empty(), "非法配置不生成作息");
}

#[test]
fn validation_rejects_negative_break_and_zero_duration_option() {
    let mut c = SmartPeriodConfig {
        breaks: vec![BreakOption {
            minutes: -1,
            is_long: false,
            label: None,
        }],
        ..Default::default()
    };
    assert_eq!(
        Some(SmartPeriodValidationError::Duration),
        c.validation_error()
    );
    c.breaks = Vec::new();
    c.durations = vec![DurationOption {
        minutes: 0,
        is_long: false,
        label: None,
    }];
    assert_eq!(
        Some(SmartPeriodValidationError::Duration),
        c.validation_error()
    );
}

#[test]
fn out_of_range_assignments_fall_back_to_defaults() {
    let mut c = with_break();
    c.transition_assignments = vec![Some(9), Some(0)]; // 9 越界 → null(0 分钟), 长度补到 11
    let assigns = c.effective_assignments();
    assert_eq!(11, assigns.len());
    assert_eq!(None, assigns[0]);
    assert_eq!(Some(0), assigns[1]);
    assert!(assigns[2..].iter().all(|a| a.is_none()));
    let rows = c.derive();
    assert_eq!(
        ("09:50", "10:35"),
        (rows[2].start.as_str(), rows[2].end.as_str())
    );
}

#[test]
fn duration_options_change_individual_period_lengths() {
    let c = SmartPeriodConfig {
        durations: vec![DurationOption {
            minutes: 90,
            is_long: true,
            label: None,
        }],
        period_assignments: vec![None, Some(0)],
        ..SmartPeriodConfig::default()
    };
    let rows = c.derive();
    assert_eq!(
        ("08:00", "08:45"),
        (rows[0].start.as_str(), rows[0].end.as_str())
    );
    assert_eq!(
        ("08:45", "10:15"),
        (rows[1].start.as_str(), rows[1].end.as_str())
    );
    assert_eq!(
        ("10:15", "11:00"),
        (rows[2].start.as_str(), rows[2].end.as_str())
    );
    assert_eq!(vec![45, 90, 45], c.effective_period_minutes()[..3].to_vec());
}

#[test]
fn display_labels_default_and_custom() {
    let small = BreakOption {
        minutes: 10,
        is_long: false,
        label: None,
    };
    assert_eq!("小课间 10 分钟", small.display_label(0));
    let long = BreakOption {
        minutes: 20,
        is_long: true,
        label: Some("午休".into()),
    };
    assert_eq!("午休", long.display_label(1));
    let blank = BreakOption {
        minutes: 20,
        is_long: true,
        label: Some("  ".into()),
    };
    assert_eq!("大课间 20 分钟", blank.display_label(0));
    let short = DurationOption {
        minutes: 40,
        is_long: false,
        label: None,
    };
    assert_eq!("短课时 40 分钟", short.display_label(0));
    let lengthy = DurationOption {
        minutes: 90,
        is_long: true,
        label: None,
    };
    assert_eq!("长课时 90 分钟", lengthy.display_label(0));
}

#[test]
fn remap_duration_assignments_after_deletion_shifts_and_nulls() {
    let assigns = vec![Some(0), Some(1), Some(2), None, Some(1)];
    assert_eq!(
        vec![Some(0), None, Some(1), None, None],
        remap_duration_assignments_after_deletion(&assigns, 1)
    );
}
