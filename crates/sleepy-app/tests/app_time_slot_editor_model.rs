//! app-closeout 义务 2: TimeSlotEditor 组件层模型契约锁。
//! 基线 TimeSlotEditor.kt:114-137(mergeAutoRows)/:193-207(LaunchedEffect 自动派生
//! 同步 Bug 2 fix + switchToAuto) + SmartPeriodEditor.kt:87-96(updateConfig 闸)/
//! :589-594(NumberField.updateText)/:283-291(break 删除重映射) +
//! SmartPeriodConfig.kt:149-179(displayLabel/remapDurationAssignmentsAfterDeletion)。
//! 拖拽手势像素面记档归 CI(reorderEnabled 基线生产恒 false); 本文件锁模型+管线面。

use sleepy_app::screens::manage::edit_table::{
    assignment_cards_per_row, auto_derive_sync, break_display_label, duration_display_label,
    merge_auto_rows, number_field_input, remap_assignments_after_deletion, TimeSlotEditorMode,
    TimeSlotEditorSession,
};
use sleepy_core::time_table::{EdgeClass, TimeSlotRow};
use sleepy_jw::pipeline::smart_config::{BreakOption, DurationOption, SmartPeriodConfig};

fn row(node: i32, start: &str, end: &str) -> TimeSlotRow {
    TimeSlotRow {
        node,
        start: start.into(),
        end: end.into(),
        edge_class: None,
    }
}

fn edge(node: i32, start: &str, end: &str, class: EdgeClass) -> TimeSlotRow {
    TimeSlotRow {
        node,
        start: start.into(),
        end: end.into(),
        edge_class: Some(class),
    }
}

// ===== mergeAutoRows(TimeSlotEditor.kt:114-137) =====

#[test]
fn android_merge_auto_rows_keeps_before_and_shifts_colliding_after_group() {
    // After 组撞进新标准区间 → 整组顺延到 lastStandardNode+1 起, 组内相对序不变。
    let existing = vec![
        edge(0, "06:00", "06:30", EdgeClass::Before),
        row(1, "08:00", "08:45"),
        row(2, "08:55", "09:40"),
        edge(3, "12:00", "12:30", EdgeClass::After),
        edge(4, "22:00", "22:30", EdgeClass::After),
    ];
    let derived = vec![
        row(1, "09:00", "09:45"),
        row(2, "09:55", "10:40"),
        row(3, "10:50", "11:35"),
    ];
    let merged = merge_auto_rows(&existing, &derived);
    // 合并展示序 = 既有行的槽位序(mapNotNull 原位替换), 多出的派生行追加尾部:
    // [Before0, std1, std2, After3→4, After4→5, std3(追加)]。
    let nodes: Vec<i32> = merged.iter().map(|r| r.node).collect();
    assert_eq!(vec![0, 1, 2, 4, 5, 3], nodes);
    assert_eq!(Some(EdgeClass::Before), merged[0].edge_class);
    assert_eq!("06:00", merged[0].start);
    assert_eq!("09:00", merged[1].start);
    assert_eq!("09:55", merged[2].start);
    // 撞区 After 组: minNode=3 → shift = 3+1-3 = 1 → 4/5, 时间原样保留。
    assert_eq!(Some(EdgeClass::After), merged[3].edge_class);
    assert_eq!("12:00", merged[3].start);
    assert_eq!("22:00", merged[4].start);
    // 追加的第三条派生标准行落尾部。
    assert_eq!(None, merged[5].edge_class);
    assert_eq!("10:50", merged[5].start);
}

#[test]
fn android_merge_auto_rows_reducing_standard_count_does_not_pull_edges_forward() {
    // 标准行缩到 2, After 已在 3/4(不撞 1..2) → 零位移, 既有空隙原样。
    let existing = vec![
        row(1, "08:00", "08:45"),
        row(2, "08:55", "09:40"),
        row(3, "10:00", "10:45"),
        edge(4, "22:00", "22:30", EdgeClass::After),
    ];
    let derived = vec![row(1, "09:00", "09:45"), row(2, "09:55", "10:40")];
    let merged = merge_auto_rows(&existing, &derived);
    let nodes: Vec<i32> = merged.iter().map(|r| r.node).collect();
    assert_eq!(vec![1, 2, 4], nodes, "多余标准位被丢弃, After 不前拉");
    assert_eq!("22:00", merged[2].start);
}

#[test]
fn android_merge_auto_rows_appends_extra_derived_rows_at_tail() {
    let existing = vec![row(1, "08:00", "08:45")];
    let derived = vec![
        row(1, "09:00", "09:45"),
        row(2, "09:55", "10:40"),
        row(3, "10:50", "11:35"),
    ];
    let merged = merge_auto_rows(&existing, &derived);
    assert_eq!(3, merged.len());
    assert_eq!(
        vec![1, 2, 3],
        merged.iter().map(|r| r.node).collect::<Vec<_>>()
    );
    assert_eq!("10:50", merged[2].start);
}

// ===== switchToAuto(issue#23 Task 4, TimeSlotEditor.kt:201-207) =====

#[test]
fn android_switch_to_auto_keeps_matching_stored_config() {
    let config = SmartPeriodConfig {
        start_time: "08:00".into(),
        period_minutes: 45,
        total_periods: 2,
        durations: vec![DurationOption {
            minutes: 30,
            is_long: false,
            label: Some("自习".into()),
        }],
        period_assignments: vec![Some(0), None],
        ..Default::default()
    };
    // 第一节能 derive 出当前行(30 分钟 + 45 分钟) → 原样保留分组/标签。
    let rows = vec![row(1, "08:00", "08:30"), row(2, "08:30", "09:15")];
    let mut session = TimeSlotEditorSession::from_rows(&rows);
    let resolved = session.switch_to_auto(&rows, Some(&config));
    assert_eq!(config, resolved, "stored 仍能 derive 当前行 → 禁重置");
    assert_eq!(TimeSlotEditorMode::Auto, session.mode);
}

#[test]
fn android_switch_to_auto_reinfers_from_rows_when_stored_stale() {
    let stored = SmartPeriodConfig::default(); // 45 分钟, derive 不出下面的 30 分钟行
    let rows = vec![row(1, "08:00", "08:30"), row(2, "08:30", "09:00")];
    let mut session = TimeSlotEditorSession::from_rows(&rows);
    let resolved = session.switch_to_auto(&rows, Some(&stored));
    assert_eq!(30, resolved.period_minutes, "陈旧配置按当前行重推断");
    assert_eq!(2, resolved.total_periods);
    assert_eq!(TimeSlotEditorMode::Auto, session.mode);
}

#[test]
fn android_switch_to_auto_uninferable_rows_keep_valid_stored_then_default() {
    // 行不可推断(倒序钟面) → stored 有效则保 stored。
    let rows = vec![row(1, "10:00", "09:00")];
    let stored = SmartPeriodConfig {
        total_periods: 5,
        ..Default::default()
    };
    let mut session = TimeSlotEditorSession::from_rows(&rows);
    let kept = session.switch_to_auto(&rows, Some(&stored));
    assert_eq!(stored, kept);
    // stored 也非法 → 最简默认。
    let invalid = SmartPeriodConfig {
        period_minutes: 0,
        ..Default::default()
    };
    let fallback = session.switch_to_auto(&rows, Some(&invalid));
    assert_eq!(SmartPeriodConfig::default(), fallback);
    // 无 stored → 默认。
    let none = session.switch_to_auto(&rows, None);
    assert_eq!(SmartPeriodConfig::default(), none);
}

// ===== LaunchedEffect(mode, smartConfig) 自动派生同步(Bug 2 fix, :193-197) =====

#[test]
fn android_auto_derive_sync_only_in_auto_mode_with_valid_config() {
    let rows = vec![row(1, "08:00", "08:45")];
    let config = SmartPeriodConfig {
        total_periods: 2,
        ..Default::default()
    };
    // Manual 模式不同步。
    assert!(auto_derive_sync(TimeSlotEditorMode::Manual, &rows, Some(&config)).is_none());
    // Auto + 合法配置 → merge 派生行(保存的 timeJson 必须来自自动模式数据)。
    let merged = auto_derive_sync(TimeSlotEditorMode::Auto, &rows, Some(&config))
        .expect("Auto+valid 必须同步派生行");
    assert_eq!(2, merged.len());
    assert_eq!("08:00", merged[0].start);
    assert_eq!("08:45", merged[0].end);
    assert_eq!("08:45", merged[1].start);
    // Auto + 非法配置不同步。
    let invalid = SmartPeriodConfig {
        period_minutes: -1,
        ..Default::default()
    };
    assert!(auto_derive_sync(TimeSlotEditorMode::Auto, &rows, Some(&invalid)).is_none());
    // Auto + 无配置不同步。
    assert!(auto_derive_sync(TimeSlotEditorMode::Auto, &rows, None).is_none());
    // 同步幂等: 再跑一次结果不变(逐帧折算收敛)。
    let again = auto_derive_sync(TimeSlotEditorMode::Auto, &merged, Some(&config)).unwrap();
    assert_eq!(merged, again);
}

// ===== NumberField.updateText(SmartPeriodEditor.kt:589-594) =====

#[test]
fn android_number_field_rejects_non_digits_and_overlong_input() {
    // 非数字/超 4 位: 整个输入被忽略, 旧缓冲原样。
    assert_eq!("45", number_field_input("45", "4a5", 45, |_| true));
    assert_eq!("45", number_field_input("45", "12345", 45, |_| true));
    assert_eq!("45", number_field_input("45", "-5", 45, |_| true));
}

#[test]
fn android_number_field_reverts_when_update_rejected() {
    // 数字合法但 updateConfig 拒收(校验失败) → 缓冲回滚到当前值文本。
    assert_eq!("45", number_field_input("45", "0", 45, |_| false));
}

#[test]
fn android_number_field_accepts_valid_and_empty_buffers() {
    let mut seen = Vec::new();
    let text = number_field_input("45", "50", 45, |n| {
        seen.push(n);
        true
    });
    assert_eq!("50", text);
    assert_eq!(vec![50], seen);
    // 空串: all(isDigit) 空真, toIntOrNull=null → 缓冲留空且不回调。
    let mut called = false;
    let empty = number_field_input("45", "", 45, |_| {
        called = true;
        true
    });
    assert_eq!("", empty);
    assert!(!called);
}

// ===== 分组删除重映射(SmartPeriodEditor.kt:213/:283-291 + SmartPeriodConfig.kt:170-179) =====

#[test]
fn android_group_deletion_remaps_higher_indices_instead_of_dropping_them() {
    // 删组 1: ==1 清空, >1 全部减 1(否则后续组分配静默错位清空 — 基线注释根因)。
    let assigns = vec![Some(0), Some(1), Some(2), None, Some(3)];
    let remapped = remap_assignments_after_deletion(&assigns, 1);
    assert_eq!(vec![Some(0), None, Some(1), None, Some(2)], remapped);
}

#[test]
fn android_display_labels_default_prefix_and_custom_override() {
    let short = BreakOption {
        minutes: 10,
        is_long: false,
        label: None,
    };
    assert_eq!("小课间 10 分钟", break_display_label(&short));
    let long = BreakOption {
        minutes: 30,
        is_long: true,
        label: Some("午休".into()),
    };
    assert_eq!("午休", break_display_label(&long));
    let blank = BreakOption {
        minutes: 30,
        is_long: true,
        label: Some("  ".into()),
    };
    assert_eq!("大课间 30 分钟", break_display_label(&blank));
    let dur = DurationOption {
        minutes: 60,
        is_long: true,
        label: None,
    };
    assert_eq!("长课时 60 分钟", duration_display_label(&dur));
    let dur_short = DurationOption {
        minutes: 30,
        is_long: false,
        label: None,
    };
    assert_eq!("短课时 30 分钟", duration_display_label(&dur_short));
}

// ===== 位置网格每行卡数(AssignmentGroupSection:445-449, 像素面 1 的模型面) =====

#[test]
fn android_assignment_cards_per_row_narrow_grid_wraps_before_eighth_cell() {
    // SmartPeriodLayoutTest 像素面 1 的布局决策: 264dp/fontScale1.5 →
    // minimumCell=max(48,48)=48, (264+8)/56=4.85 → 4 卡/行, 第 8 卡必换行。
    assert_eq!(4, assignment_cards_per_row(264.0, 1.5));
    // 宽面板钳到 8; 极窄钳到 1。
    assert_eq!(8, assignment_cards_per_row(2000.0, 1.0));
    assert_eq!(1, assignment_cards_per_row(40.0, 1.0));
}
