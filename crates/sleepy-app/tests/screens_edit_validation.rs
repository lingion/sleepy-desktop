//! 课程编辑批义务 2: 校验/边缘槽位段测试搬入。
//! 基线类: IrregularValidationTest(5 例, 保存串接 insertEdgeNode 契约) /
//! MeetingBlockCollapseTest(1 例)。另落 validateCourseDraft 直测锁
//! (基线私有函数经 UI 拦截, 此处按基线分支逐条锁文案与挂卡编号)。

use sleepy_app::screens::edit::meeting_block::MeetingBlockDraft;
use sleepy_app::screens::edit::validation::{
    effective_time_json, minutes_between, parse_hm, validate_course_draft, EdgeSlotEdit,
    PendingEdgeInsert, ValidationIssue,
};
use sleepy_core::time_table::{
    edge_nodes_of, insert_edge_node, parse_time_slot_rows, EdgeClass, DEFAULT_TIME_JSON,
};

// ---- IrregularValidationTest ----

#[test]
fn irregular_validation_save_path_persists_pending_edges_via_insert_edge_node() {
    let pending = vec![
        PendingEdgeInsert {
            edge_class: EdgeClass::Before,
            node: 0,
            start: "07:30".into(),
            end: "08:00".into(),
            owner_block_id: 0,
        },
        PendingEdgeInsert {
            edge_class: EdgeClass::After,
            node: 0,
            start: "21:30".into(),
            end: "22:15".into(),
            owner_block_id: 0,
        },
    ];
    let json = effective_time_json(DEFAULT_TIME_JSON, &pending, &[]);
    let rows = parse_time_slot_rows(&json);
    assert_eq!(rows.len(), 14, "标准 12 + 前 0 + 后 13 = 14");
    let zero = rows
        .iter()
        .find(|r| r.node == 0)
        .expect("前置 0 节必须存在");
    assert_eq!(zero.start, "07:30");
    let thirteen = rows
        .iter()
        .find(|r| r.node == 13)
        .expect("后置 13 节必须存在");
    assert_eq!(thirteen.start, "21:30");
}

#[test]
fn irregular_validation_save_path_chained_before_inserts_descending_node_numbers() {
    let pending: Vec<PendingEdgeInsert> = (0..3)
        .map(|i| PendingEdgeInsert {
            edge_class: EdgeClass::Before,
            node: 0,
            start: format!("0{i}:00"),
            end: format!("0{i}:30"),
            owner_block_id: 0,
        })
        .collect();
    let json = effective_time_json(DEFAULT_TIME_JSON, &pending, &[]);
    let mut before_nodes = edge_nodes_of(&json, EdgeClass::Before);
    before_nodes.sort_unstable_by(|a, b| b.cmp(a));
    assert_eq!(before_nodes, vec![0, -1, -2]);
}

#[test]
fn irregular_validation_save_path_chained_after_inserts_ascending_node_numbers() {
    let pending: Vec<PendingEdgeInsert> = (0..3)
        .map(|i| PendingEdgeInsert {
            edge_class: EdgeClass::After,
            node: 0,
            start: format!("20:0{i}"),
            end: format!("20:3{i}"),
            owner_block_id: 0,
        })
        .collect();
    let json = effective_time_json(DEFAULT_TIME_JSON, &pending, &[]);
    let mut after_nodes = edge_nodes_of(&json, EdgeClass::After);
    after_nodes.sort_unstable();
    assert_eq!(after_nodes, vec![13, 14, 15]);
}

#[test]
fn irregular_validation_irregular_enabled_false_leaves_time_json_untouched() {
    assert!(edge_nodes_of(DEFAULT_TIME_JSON, EdgeClass::Before).is_empty());
    assert!(edge_nodes_of(DEFAULT_TIME_JSON, EdgeClass::After).is_empty());
    // 无暂存 → fold 恒等。
    assert_eq!(
        effective_time_json(DEFAULT_TIME_JSON, &[], &[]),
        DEFAULT_TIME_JSON
    );
}

#[test]
fn irregular_validation_irregular_enabled_true_edge_path_extends_time_json() {
    let after_edge = insert_edge_node(DEFAULT_TIME_JSON, EdgeClass::After, "21:00", "21:45");
    assert_eq!(parse_time_slot_rows(&after_edge).len(), 13);
}

// ---- MeetingBlockCollapseTest ----

#[test]
fn meeting_block_collapse_block_collapsed_by_default() {
    let b = MeetingBlockDraft::new(1, vec![1], 1, 2, "08:00", "09:40");
    assert!(!b.expanded, "时段卡必须默认折叠 — 进编辑页先全收起");
}

// ---- validateCourseDraft 分支锁(基线 :1242-1300 逐分支) ----

fn block() -> MeetingBlockDraft {
    MeetingBlockDraft::new(1, vec![1], 1, 2, "08:00", "09:40")
}

#[test]
fn validate_course_draft_clean_draft_passes() {
    assert!(validate_course_draft("Math", &[block()], 1, 16, DEFAULT_TIME_JSON).is_empty());
}

#[test]
fn validate_course_draft_blank_name_and_nonpositive_weeks_are_global_issues() {
    let issues = validate_course_draft("  ", &[block()], 0, 16, DEFAULT_TIME_JSON);
    assert_eq!(
        issues[0],
        ValidationIssue {
            block_id: None,
            message: "课程名不能为空".into()
        }
    );
    assert_eq!(
        issues[1],
        ValidationIssue {
            block_id: None,
            message: "周次必须大于 0".into()
        }
    );
}

#[test]
fn validate_course_draft_empty_days_issue_carries_one_based_slot_number() {
    let b = MeetingBlockDraft::builder(7, vec![], 1, 2, "08:00", "09:40").build();
    let issues = validate_course_draft("Math", &[block(), b], 1, 16, DEFAULT_TIME_JSON);
    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0].block_id, Some(7));
    assert_eq!(issues[0].message, "时段 2 至少选择一天");
}

#[test]
fn validate_course_draft_week_order_and_custom_weeks_required() {
    let b = MeetingBlockDraft::builder(1, vec![1], 1, 2, "08:00", "09:40")
        .start_week(9)
        .end_week(3)
        .build();
    let issues = validate_course_draft("Math", &[b], 1, 16, DEFAULT_TIME_JSON);
    assert_eq!(issues[0].message, "时段 1 的起始周不能晚于结束周");

    // weekType=3 且起止倒挂 → 种子为空 → 追加至少选择一周。
    let b = MeetingBlockDraft::builder(1, vec![1], 1, 2, "08:00", "09:40")
        .start_week(9)
        .end_week(3)
        .week_type(3)
        .build();
    let issues = validate_course_draft("Math", &[b], 1, 16, DEFAULT_TIME_JSON);
    assert!(issues
        .iter()
        .any(|i| i.message == "第 1 个时段至少选择一周"));
}

#[test]
fn validate_course_draft_standard_node_bounds_follow_max_standard_node() {
    let b = MeetingBlockDraft::builder(1, vec![1], 0, 2, "08:00", "09:40").build();
    let issues = validate_course_draft("Math", &[b], 1, 16, DEFAULT_TIME_JSON);
    assert!(issues
        .iter()
        .any(|i| i.message == "时段 1 的开始节必须大于 0"));

    let b = MeetingBlockDraft::builder(1, vec![1], 1, 0, "08:00", "09:40").build();
    let issues = validate_course_draft("Math", &[b], 1, 16, DEFAULT_TIME_JSON);
    assert!(issues
        .iter()
        .any(|i| i.message == "时段 1 的连上节数必须大于 0"));

    let b = MeetingBlockDraft::builder(1, vec![1], 11, 4, "08:00", "09:40").build();
    let issues = validate_course_draft("Math", &[b], 1, 16, DEFAULT_TIME_JSON);
    assert!(issues
        .iter()
        .any(|i| i.message == "时段 1 第 11-14 节已超出课表最大节次（12 节）"));
}

#[test]
fn validate_course_draft_irregular_node_must_exist_in_effective_time_json() {
    let b = MeetingBlockDraft::builder(1, vec![1], 1, 2, "08:00", "09:40")
        .is_irregular_node(true)
        .selected_edge_node(0)
        .build();
    let issues = validate_course_draft("Math", std::slice::from_ref(&b), 1, 16, DEFAULT_TIME_JSON);
    assert!(issues
        .iter()
        .any(|i| i.message == "时段 1 绑定的非常规节次无效，请重新选择"));
    // 暂存槽位串接后同卡通过 — 生效时间表唯一依据。
    let pending = vec![PendingEdgeInsert {
        edge_class: EdgeClass::Before,
        node: 0,
        start: "07:30".into(),
        end: "08:00".into(),
        owner_block_id: 1,
    }];
    let json = effective_time_json(DEFAULT_TIME_JSON, &pending, &[]);
    assert!(validate_course_draft("Math", &[b], 1, 16, &json).is_empty());
}

#[test]
fn validate_course_draft_irregular_time_format_and_order() {
    let b = MeetingBlockDraft::builder(1, vec![1], 1, 2, "25:00", "09:40")
        .is_irregular_time(true)
        .build();
    let issues = validate_course_draft("Math", &[b], 1, 16, DEFAULT_TIME_JSON);
    assert!(issues
        .iter()
        .any(|i| i.message == "非常规开始/结束时间格式应为 HH:mm"));

    let b = MeetingBlockDraft::builder(1, vec![1], 1, 2, "09:40", "08:00")
        .is_irregular_time(true)
        .build();
    let issues = validate_course_draft("Math", &[b], 1, 16, DEFAULT_TIME_JSON);
    assert!(issues
        .iter()
        .any(|i| i.message == "非常规开始时间必须早于结束时间"));

    // 相等也拒(!isBefore)。
    let b = MeetingBlockDraft::builder(1, vec![1], 1, 2, "08:00", "08:00")
        .is_irregular_time(true)
        .build();
    let issues = validate_course_draft("Math", &[b], 1, 16, DEFAULT_TIME_JSON);
    assert!(issues
        .iter()
        .any(|i| i.message == "非常规开始时间必须早于结束时间"));
}

#[test]
fn validation_parse_hm_and_minutes_between_follow_local_time_semantics() {
    assert!(parse_hm(" 08:00 ").is_some());
    assert!(parse_hm("08:00:30").is_some());
    assert!(parse_hm("8:00").is_none(), "LocalTime.parse 严格补零");
    assert!(parse_hm("25:00").is_none());
    assert_eq!(minutes_between("08:00", "09:40"), Some(100));
    assert_eq!(minutes_between("09:40", "08:00"), Some(-100));
    assert_eq!(minutes_between("bad", "09:40"), None);
}

#[test]
fn validation_edge_slot_edit_updates_only_the_target_slot_times() {
    let pending = vec![PendingEdgeInsert {
        edge_class: EdgeClass::Before,
        node: 0,
        start: "07:30".into(),
        end: "08:00".into(),
        owner_block_id: 1,
    }];
    let edits = vec![EdgeSlotEdit {
        node: 0,
        start: "07:00".into(),
        end: "07:45".into(),
    }];
    let json = effective_time_json(DEFAULT_TIME_JSON, &pending, &edits);
    let rows = parse_time_slot_rows(&json);
    let zero = rows.iter().find(|r| r.node == 0).unwrap();
    assert_eq!((zero.start.as_str(), zero.end.as_str()), ("07:00", "07:45"));
    assert_eq!(rows.len(), 13);
}
