//! ImportDraftWiringContractTest.kt(4 用例)逐条移植:
//! 导入边界共享推断契约(inferSmartPeriodConfig + derive 往返)。

use sleepy_core::time_table::{EdgeClass, TimeSlotRow};
use sleepy_jw::pipeline::smart_config::{infer_smart_period_config, DurationOption};

fn row(node: i32, start: &str, end: &str) -> TimeSlotRow {
    TimeSlotRow {
        node,
        start: start.into(),
        end: end.into(),
        edge_class: None,
    }
}

fn pairs(rows: &[TimeSlotRow]) -> Vec<(String, String)> {
    rows.iter()
        .map(|r| (r.start.clone(), r.end.clone()))
        .collect()
}

#[test]
fn imported_rows_with_45_min_majority_and_one_30_min_row_yield_correct_smart_config() {
    // 真实复刻从教务抓回的混合时长节次: 4 节, 第 3 节 30 分钟。
    let rows = vec![
        row(1, "08:00", "08:45"),
        row(2, "08:55", "09:40"),
        row(3, "09:50", "10:20"),
        row(4, "10:30", "11:15"),
    ];
    let inferred = infer_smart_period_config(&rows, None).expect("混合时长必须可推断");
    assert_eq!(inferred.period_minutes, 45);
    assert_eq!(inferred.total_periods, 4);
    assert_eq!(
        inferred.durations,
        vec![DurationOption {
            minutes: 30,
            is_long: false,
            label: None
        }]
    );
    assert_eq!(inferred.period_assignments, vec![None, None, Some(0), None]);
    assert_eq!(
        pairs(&inferred.derive()),
        vec![
            ("08:00".to_string(), "08:45".to_string()),
            ("08:55".to_string(), "09:40".to_string()),
            ("09:50".to_string(), "10:20".to_string()),
            ("10:30".to_string(), "11:15".to_string()),
        ]
    );
}

#[test]
fn incomplete_imported_rows_keep_manual_mode_and_do_not_write_guessed_defaults() {
    // 第 2 节 start 空白 — 推断必须返回 None, 调用方保持手动模式, 不写猜测值。
    let rows = vec![row(1, "08:00", "08:45"), row(2, "", "09:30")];
    assert_eq!(infer_smart_period_config(&rows, None), None);
}

#[test]
fn edge_rows_are_excluded_from_imported_inference() {
    let rows = vec![
        TimeSlotRow {
            node: 0,
            start: "07:00".into(),
            end: "07:59".into(),
            edge_class: Some(EdgeClass::Before),
        },
        row(1, "08:00", "08:45"),
        row(2, "08:55", "09:40"),
        row(3, "09:50", "10:35"),
        TimeSlotRow {
            node: 4,
            start: "22:00".into(),
            end: "23:00".into(),
            edge_class: Some(EdgeClass::After),
        },
    ];
    let inferred = infer_smart_period_config(&rows, None).expect("排除边缘行后必须可推断");
    assert_eq!(inferred.total_periods, 3);
    assert_eq!(
        pairs(&inferred.derive()),
        vec![
            ("08:00".to_string(), "08:45".to_string()),
            ("08:55".to_string(), "09:40".to_string()),
            ("09:50".to_string(), "10:35".to_string()),
        ]
    );
}

#[test]
fn import_inference_round_trip_preserves_every_valid_standard_pair() {
    let rows = vec![
        row(3, "10:00", "10:30"),
        row(1, "08:00", "08:45"),
        row(2, "08:55", "09:40"),
        row(4, "10:40", "11:25"),
    ];
    let inferred = infer_smart_period_config(&rows, None).unwrap();
    let derived = inferred.derive();
    assert_eq!(
        derived.iter().map(|r| r.node).collect::<Vec<_>>(),
        vec![1, 2, 3, 4]
    );
    assert_eq!(
        pairs(&derived),
        vec![
            ("08:00".to_string(), "08:45".to_string()),
            ("08:55".to_string(), "09:40".to_string()),
            ("10:00".to_string(), "10:30".to_string()),
            ("10:40".to_string(), "11:25".to_string()),
        ]
    );
}
