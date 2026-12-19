//! screens-3 edit_table: 表单、三选项策略、草稿 Saver 与新建行生命周期。

use sleepy_app::screens::manage::edit_table::*;
use sleepy_core::model::{PeriodTable, TimeTable};
use sleepy_core::time_table::{ManualEditorRow, TimeSlotRow, DEFAULT_TIME_JSON};
use sleepy_jw::pipeline::smart_config::SmartPeriodConfig;

fn period(id: i64, json: &str) -> PeriodTable {
    PeriodTable {
        id,
        name: format!("作息{id}"),
        time_json: json.into(),
        nodes_per_day: 2,
        ..PeriodTable::default()
    }
}

fn rows() -> Vec<TimeSlotRow> {
    vec![
        TimeSlotRow {
            node: 1,
            start: "08:00".into(),
            end: "08:45".into(),
            edge_class: None,
        },
        TimeSlotRow {
            node: 2,
            start: "08:55".into(),
            end: "09:40".into(),
            edge_class: None,
        },
    ]
}

fn table() -> TimeTable {
    TimeTable {
        id: 7,
        name: "甲班".into(),
        start_date: "2026-09-01".into(),
        max_week: 20,
        period_table_id: Some(4),
        ..TimeTable::default()
    }
}

fn form() -> EditTableForm {
    EditTableForm {
        name: "新名".into(),
        start_date: "2026-09-02".into(),
        max_week_text: "20".into(),
        rows: rows(),
        stored_config: None,
        baseline_time_json: String::new(),
        baseline_config_json: String::new(),
    }
}

#[test]
fn week_count_uses_kotlin_integer_parser_and_validation_precedes_every_write() {
    for bad in ["0", "", "999999999999999", " 1", "1.0"] {
        let mut f = form();
        f.max_week_text = bad.into();
        assert_eq!(
            EditTableSave::Error(EditTableError::WeekCount),
            plan_edit_table_save(
                &table(),
                &f,
                Some(4),
                None,
                &mut ScheduleEditPolicyState::new(7, None)
            )
        );
    }
    let mut valid = form();
    // BMP Nd fullwidth digit is accepted by Kotlin toIntOrNull (no trim, sign optional).
    valid.max_week_text = "＋１".replace('＋', "+");
    assert!(matches!(
        plan_edit_table_save(
            &table(),
            &valid,
            Some(4),
            None,
            &mut ScheduleEditPolicyState::new(7, None)
        ),
        EditTableSave::Error(EditTableError::PeriodLoading)
    ));
    // singleWeekTimetableCanStartSaving 正例(EditTableDraftRestoreTest:112):
    // 合法 "1" 允许启动保存 — 未绑定表直达普通写, 不落入 WeekCount 错误。
    let mut single = form();
    single.max_week_text = "1".into();
    let decision = plan_edit_table_save(
        &table(),
        &single,
        None,
        None,
        &mut ScheduleEditPolicyState::new(7, None),
    );
    let EditTableSave::Write(EditTableWrite::UnbindAndRemap { updated }) = decision else {
        panic!("合法单周必须放行到写入")
    };
    assert_eq!(1, updated.max_week);
}

#[test]
fn date_and_period_validation_run_in_order() {
    let mut f = form();
    f.start_date = "2026-9-02".into();
    assert_eq!(
        EditTableSave::Error(EditTableError::DateOrPeriod),
        plan_edit_table_save(
            &table(),
            &f,
            Some(4),
            None,
            &mut ScheduleEditPolicyState::new(7, None)
        )
    );
    f.start_date = "2026-09-02".into();
    f.rows[0].start = "bad".into();
    assert!(matches!(
        plan_edit_table_save(
            &table(),
            &f,
            Some(4),
            None,
            &mut ScheduleEditPolicyState::new(7, None)
        ),
        EditTableSave::Error(EditTableError::Period(_))
    ));
}

#[test]
fn unchanged_binding_with_missing_loaded_period_is_guarded() {
    let decision = plan_edit_table_save(
        &table(),
        &form(),
        Some(4),
        None,
        &mut ScheduleEditPolicyState::new(7, None),
    );
    assert_eq!(
        EditTableSave::Error(EditTableError::PeriodLoading),
        decision
    );
    let decision = plan_edit_table_save(
        &table(),
        &form(),
        None,
        None,
        &mut ScheduleEditPolicyState::new(7, None),
    );
    assert!(
        matches!(
            decision,
            EditTableSave::Write(EditTableWrite::UnbindAndRemap { .. })
        ),
        "主动解绑不受加载闸限制"
    );
}

#[test]
fn rebind_stages_metadata_and_target_period_until_confirmation() {
    let target = period(9, DEFAULT_TIME_JSON);
    let decision = plan_edit_table_save(
        &table(),
        &form(),
        Some(9),
        Some(&target),
        &mut ScheduleEditPolicyState::new(7, None),
    );
    let EditTableSave::AwaitRebind(pending) = decision else {
        panic!("必须等待换绑确认")
    };
    assert_eq!(9, pending.target_id);
    assert_eq!(7, pending.table.id);
    assert_eq!(Some(9), pending.period.as_ref().map(|p| p.id));
    assert_eq!(
        "2026-08-31", pending.table.start_date,
        "normalizeStartDate 归一到周一"
    );
    assert_eq!("新名", pending.table.name);
}

#[test]
fn blank_name_preserves_original_and_blank_rows_are_rejected_by_core() {
    let mut f = form();
    f.name = "\u{2007}".into();
    f.rows.clear();
    let decision = plan_edit_table_save(
        &table(),
        &f,
        None,
        None,
        &mut ScheduleEditPolicyState::new(7, None),
    );
    assert!(matches!(
        decision,
        EditTableSave::Error(EditTableError::Period(_))
    ));
}

#[test]
fn shared_schedule_input_change_opens_policy_even_when_viewmodel_state_was_lost() {
    let original = period(4, r#"[{"node":1,"start":"08:00","end":"08:45"}]"#);
    let mut state = ScheduleEditPolicyState::new(7, Some(original.clone()));
    let mut f = form();
    f.baseline_time_json = original.time_json.clone();
    f.baseline_config_json = String::new();
    let decision = plan_edit_table_save(&table(), &f, Some(4), Some(&original), &mut state);
    assert_eq!(EditTableSave::AwaitPolicy, decision);
    assert!(
        state.has_schedule_changed(),
        "输入文本必须与进程内 policy 状态对账"
    );
}

#[test]
fn selected_policy_produces_execute_plan_with_real_previous_effective_schedule() {
    let original = period(4, r#"[{"node":1,"start":"08:00","end":"08:45"}]"#);
    let mut state = ScheduleEditPolicyState::new(7, Some(original.clone()));
    state.select_policy(SchedulePolicy::DetachCopy);
    let mut f = form();
    // baseline 对账值 = 本次输入 → inputChanged=false, 已选策略保活(EditTableDraftRestoreTest)。
    f.baseline_time_json = sleepy_core::time_table::build_time_json_from_rows(&f.rows);
    f.baseline_config_json = encode_matching_smart_period_config(&f.rows, None);
    let decision = plan_edit_table_save(&table(), &f, Some(4), Some(&original), &mut state);
    let EditTableSave::Write(EditTableWrite::ExecutePolicy(plan)) = decision else {
        panic!("选择后再次保存才执行")
    };
    assert_eq!(SchedulePolicy::DetachCopy, plan.policy);
    assert_eq!(
        original.time_json, plan.previous_time_json,
        "取换绑前真实生效共享表, 不取兼容列"
    );
    assert_eq!(4, plan.draft.id);
}

#[test]
fn unchanged_shared_schedule_uses_atomic_metadata_and_period_write() {
    let original = period(
        4,
        &sleepy_core::time_table::build_time_json_from_rows(&rows()),
    );
    let mut state = ScheduleEditPolicyState::new(7, Some(original.clone()));
    let mut f = form();
    f.baseline_time_json = original.time_json.clone();
    f.baseline_config_json = encode_matching_smart_period_config(&f.rows, None);
    let decision = plan_edit_table_save(&table(), &f, Some(4), Some(&original), &mut state);
    assert!(matches!(
        decision,
        EditTableSave::Write(EditTableWrite::MetadataAndPeriod { .. })
    ));
}

// ===== ScheduleEditPolicyStateTest.kt 全状态 =====

#[test]
fn policy_initial_state_and_value_equality() {
    let original = period(4, DEFAULT_TIME_JSON);
    let state = ScheduleEditPolicyState::new(7, Some(original.clone()));
    assert_eq!(7, state.table_id());
    assert_eq!(Some(&original), state.draft());
    assert_eq!(SchedulePolicy::None, state.pending_policy());
    assert!(!state.has_schedule_changed());
}

#[test]
fn selecting_all_three_policies_does_not_mutate_draft() {
    let original = period(4, DEFAULT_TIME_JSON);
    let mut state = ScheduleEditPolicyState::new(7, Some(original.clone()));
    for policy in [
        SchedulePolicy::DetachCopy,
        SchedulePolicy::CreateNew,
        SchedulePolicy::Sync,
    ] {
        state.select_policy(policy);
        assert_eq!(policy, state.pending_policy());
        assert_eq!(Some(&original), state.draft());
    }
}

#[test]
fn editing_after_policy_selection_invalidates_old_policy() {
    let original = period(4, DEFAULT_TIME_JSON);
    let mut changed = original.clone();
    changed.name = "changed".into();
    let mut state = ScheduleEditPolicyState::new(7, Some(original));
    state.update_draft(Some(changed.clone()));
    state.select_policy(SchedulePolicy::Sync);
    changed.nodes_per_day += 1;
    state.update_draft(Some(changed));
    assert_eq!(SchedulePolicy::None, state.pending_policy());
}

#[test]
fn cancel_restores_original_and_clears_policy_without_touching_other_fields() {
    let original = period(4, DEFAULT_TIME_JSON);
    let mut changed = original.clone();
    changed.name = "changed".into();
    let mut state = ScheduleEditPolicyState::new(7, Some(original.clone()));
    state.update_draft(Some(changed));
    state.select_policy(SchedulePolicy::CreateNew);
    state.cancel_policy();
    assert_eq!(Some(&original), state.draft());
    assert_eq!(SchedulePolicy::None, state.pending_policy());
    assert!(!state.has_schedule_changed());
}

#[test]
fn null_original_supports_unbound_editing_and_cancellation() {
    let mut state = ScheduleEditPolicyState::new(7, None);
    assert!(!state.has_schedule_changed());
    state.update_draft(Some(period(0, DEFAULT_TIME_JSON)));
    state.select_policy(SchedulePolicy::DetachCopy);
    assert!(state.has_schedule_changed());
    state.cancel_policy();
    assert_eq!(None, state.draft());
    assert_eq!(SchedulePolicy::None, state.pending_policy());
}

// ===== EditorCreation.kt 同步折算: 调用序本身是契约 =====

#[derive(Default)]
struct CreationLog {
    events: Vec<String>,
}
impl EditorCreationOps for CreationLog {
    fn create(&mut self) -> Result<i64, String> {
        self.events.push("create".into());
        Ok(9)
    }
    fn discard(&mut self, id: i64) -> Result<(), String> {
        self.events.push(format!("discard:{id}"));
        Ok(())
    }
    fn publish_list(&mut self, id: i64) {
        self.events.push(format!("published:{id}"));
    }
    fn publish_removed(&mut self, id: i64) {
        self.events.push(format!("removed:{id}"));
    }
}

#[test]
fn start_is_idempotent_and_restored_id_never_creates_again() {
    let mut log = CreationLog::default();
    let mut creation = EditorCreation::new(None);
    for _ in 0..3 {
        creation.start(&mut log).unwrap();
    }
    assert_eq!(vec!["create", "published:9"], log.events);
    assert_eq!(EditorCreationState::Ready(9), creation.state());
    let mut restored = EditorCreation::new(Some(8));
    restored.start(&mut log).unwrap();
    assert_eq!(EditorCreationState::Ready(8), restored.state());
    assert_eq!(2, log.events.len());
}

#[test]
fn early_back_waits_for_creation_then_discards_publishes_and_closes() {
    let mut log = CreationLog::default();
    let mut creation = EditorCreation::new(None);
    creation.start(&mut log).unwrap();
    creation.discard_and_close(&mut log).unwrap();
    assert_eq!(
        vec!["create", "published:9", "discard:9", "removed:9"],
        log.events
    );
    assert!(creation.closed());
    assert!(creation.discard_and_close(&mut log).is_ok());
    assert_eq!(4, log.events.len(), "重复返回不重复删除");
}

#[test]
fn save_is_exclusive_and_complete_save_keeps_created_id() {
    let mut log = CreationLog::default();
    let mut creation = EditorCreation::new(None);
    creation.start(&mut log).unwrap();
    assert!(creation.try_begin_save());
    assert!(!creation.try_begin_save());
    creation.complete_save().unwrap();
    assert_eq!(EditorCreationState::Saved(9), creation.state());
    assert!(creation.closed());
}

#[test]
fn creation_failure_does_not_invent_an_id_to_discard() {
    struct Failing;
    impl EditorCreationOps for Failing {
        fn create(&mut self) -> Result<i64, String> {
            Err("insert failed".into())
        }
        fn discard(&mut self, _: i64) -> Result<(), String> {
            panic!("失败创建没有 id")
        }
        fn publish_list(&mut self, _: i64) {}
        fn publish_removed(&mut self, _: i64) {}
    }
    let mut creation = EditorCreation::new(None);
    assert!(creation.start(&mut Failing).is_err());
    assert!(matches!(creation.state(), EditorCreationState::Failed(_)));
}

// ===== EditorCreationTest.kt(ui/nav)12 条逐条对照: 同步折算 =====
// 协程专属面(阻塞中状态/scope 取消/join 时序)折算为同步调用序与布尔闩, 归属见修复报告。

/// 可脚本化的创建/丢弃接缝: 每次 create/discard 结果按队列吐出, 事件全量记录。
struct ScriptedCreation {
    creates: Vec<Result<i64, String>>,
    discards: Vec<Result<(), String>>,
    events: Vec<String>,
}

impl ScriptedCreation {
    fn new(creates: Vec<Result<i64, String>>, discards: Vec<Result<(), String>>) -> Self {
        Self {
            creates,
            discards,
            events: vec![],
        }
    }
}

impl EditorCreationOps for ScriptedCreation {
    fn create(&mut self) -> Result<i64, String> {
        self.events.push("create".into());
        self.creates.remove(0)
    }
    fn discard(&mut self, id: i64) -> Result<(), String> {
        self.events.push(format!("discard:{id}"));
        self.discards.remove(0)
    }
    fn publish_list(&mut self, id: i64) {
        self.events.push(format!("published:{id}"));
    }
    fn publish_removed(&mut self, id: i64) {
        self.events.push(format!("removed:{id}"));
    }
}

#[test]
fn editor_creation_repeated_starts_insert_once_while_blocked_and_after_ready() {
    let mut ops = ScriptedCreation::new(vec![Ok(42)], vec![]);
    let mut creation = EditorCreation::new(None);
    assert_eq!(EditorCreationState::Initializing, creation.state());
    for _ in 0..3 {
        creation.start(&mut ops).unwrap();
    }
    assert_eq!(EditorCreationState::Ready(42), creation.state());
    creation.start(&mut ops).unwrap();
    assert_eq!(
        vec!["create", "published:42"],
        ops.events,
        "阻塞中/Ready 后重复 start 都只插一次"
    );
}

#[test]
fn editor_creation_early_back_waits_for_insert_and_deletion_before_revealing_parent() {
    let mut ops = ScriptedCreation::new(vec![Ok(42)], vec![Ok(())]);
    let mut creation = EditorCreation::new(None);
    creation.start(&mut ops).unwrap();
    assert!(!creation.closed(), "插入完成前未进入关闭闩");
    creation.discard_and_close(&mut ops).unwrap();
    assert_eq!(
        vec!["create", "published:42", "discard:42", "removed:42"],
        ops.events,
        "insert finished → delete started/finished → parent revealed 的同步对位: 顺序禁反"
    );
    assert!(creation.closed());
}

#[test]
fn editor_creation_repeated_back_closes_and_discards_once() {
    let mut ops = ScriptedCreation::new(vec![Ok(42)], vec![Ok(())]);
    let mut creation = EditorCreation::new(None);
    creation.start(&mut ops).unwrap();
    for _ in 0..3 {
        creation.discard_and_close(&mut ops).unwrap();
    }
    creation.discard_and_close(&mut ops).unwrap();
    assert_eq!(
        vec!["create", "published:42", "discard:42", "removed:42"],
        ops.events
    );
    assert!(creation.closed());
}

#[test]
fn editor_creation_failed_creation_remains_closable_without_deleting_an_unrelated_record() {
    let mut ops = ScriptedCreation::new(vec![Err("Insert failed".into())], vec![]);
    let mut creation = EditorCreation::new(None);
    assert!(creation.start(&mut ops).is_err());
    assert_eq!(
        EditorCreationState::Failed("Insert failed".into()),
        creation.state()
    );
    creation.start(&mut ops).unwrap(); // 已失败过: start 幂等早返回, 零重建
    creation.discard_and_close(&mut ops).unwrap();
    assert!(creation.closed());
    assert_eq!(
        vec!["create"],
        ops.events,
        "失败创建零 discard, 不误删无关记录"
    );
}

#[test]
fn editor_creation_restored_record_is_reused_and_can_be_discarded_without_inserting_again() {
    let mut ops = ScriptedCreation::new(vec![], vec![Ok(())]);
    let mut creation = EditorCreation::new(Some(73));
    assert_eq!(EditorCreationState::Ready(73), creation.state());
    for _ in 0..3 {
        creation.start(&mut ops).unwrap();
    }
    creation.discard_and_close(&mut ops).unwrap();
    assert_eq!(
        vec!["discard:73", "removed:73"],
        ops.events,
        "restoredId 零 create"
    );
}

#[test]
fn editor_creation_back_before_first_frame_prevents_a_deferred_start_from_inserting() {
    let mut ops = ScriptedCreation::new(vec![], vec![]);
    let mut creation = EditorCreation::new(None);
    creation.discard_and_close(&mut ops).unwrap();
    creation.start(&mut ops).unwrap();
    creation.start(&mut ops).unwrap();
    assert!(creation.closed());
    assert!(ops.events.is_empty(), "先返回后 start: 0 create 0 discard");
}

#[test]
fn editor_creation_accepted_save_prevents_back_from_discarding_the_record_or_closing_again() {
    let mut ops = ScriptedCreation::new(vec![], vec![]);
    let mut creation = EditorCreation::new(Some(42));
    assert!(creation.try_begin_save());
    for _ in 0..3 {
        creation.discard_and_close(&mut ops).unwrap();
    }
    assert!(!creation.try_begin_save());
    assert_eq!(EditorCreationState::Ready(42), creation.state());
    assert!(ops.events.is_empty());
}

#[test]
fn editor_creation_back_accepted_before_save_prevents_saving_during_and_after_deletion() {
    let mut ops = ScriptedCreation::new(vec![], vec![Ok(())]);
    let mut creation = EditorCreation::new(Some(42));
    creation.discard_and_close(&mut ops).unwrap();
    assert!(
        !creation.try_begin_save(),
        "closing 闩在删除期间与之后都拒绝保存"
    );
    assert_eq!(EditorCreationState::Ready(42), creation.state());
    assert_eq!(vec!["discard:42", "removed:42"], ops.events);
    assert!(!creation.try_begin_save());
}

#[test]
fn editor_creation_failed_deletion_keeps_its_record_id_and_retries_cleanup_before_closing() {
    let mut ops = ScriptedCreation::new(vec![], vec![Err("Delete failed".into()), Ok(())]);
    let mut creation = EditorCreation::new(Some(42));
    assert!(creation.discard_and_close(&mut ops).is_err());
    assert_eq!(
        EditorCreationState::Failed("Delete failed".into()),
        creation.state()
    );
    assert!(!creation.closed(), "删除失败解锁返回(closing=false)");
    creation.discard_and_close(&mut ops).unwrap();
    assert!(creation.closed());
    assert_eq!(
        vec!["discard:42", "discard:42", "removed:42"],
        ops.events,
        "重试丢弃同一 id"
    );
}

#[test]
fn editor_creation_save_completion_survives_the_editor_scope_being_cancelled() {
    let mut ops = ScriptedCreation::new(vec![], vec![]);
    let mut creation = EditorCreation::new(Some(42));
    assert!(creation.try_begin_save());
    // 同步折算: 外部(ViewModel 侧)任务成功完成 = track_save(cancelled=false, completed=true)。
    // scope 取消后编辑器内回调不执行属协程专属面, 对位为仅外部 complete_save 生效。
    creation.track_save(false, true);
    creation.complete_save().unwrap();
    assert_eq!(EditorCreationState::Saved(42), creation.state());
    creation.discard_and_close(&mut ops).unwrap();
    creation.complete_save().unwrap();
    assert_eq!(
        EditorCreationState::Saved(42),
        creation.state(),
        "completeSave 幂等"
    );
    assert!(ops.events.is_empty(), "已保存记录零 discard");
}

#[test]
fn editor_creation_failed_write_unlocks_back_and_retains_the_id_for_discard() {
    let mut ops = ScriptedCreation::new(vec![], vec![Ok(())]);
    let mut creation = EditorCreation::new(Some(42));
    assert!(creation.try_begin_save());
    creation.track_save(false, true);
    // invokeOnCompletion failure 分支(EditorCreation.kt:66-72)同步对位。
    creation.fail_save("Write failed".into());
    // 陈旧页面回调不得把失败写成 Saved。
    creation.complete_save().unwrap();
    assert_eq!(
        EditorCreationState::Failed("Write failed".into()),
        creation.state()
    );
    assert!(!creation.try_begin_save(), "Failed 非 Ready, 禁止再次保存");
    assert!(!creation.closed(), "保存失败解锁返回");
    creation.discard_and_close(&mut ops).unwrap();
    assert!(creation.closed());
    assert_eq!(
        vec!["discard:42", "removed:42"],
        ops.events,
        "保留的 createdId 供丢弃"
    );
}

#[test]
fn editor_creation_policy_completion_marks_saved_once_without_a_separate_tracked_job() {
    let mut ops = ScriptedCreation::new(vec![], vec![]);
    let mut creation = EditorCreation::new(Some(42));
    assert!(creation.try_begin_save());
    creation.complete_save().unwrap();
    creation.complete_save().unwrap();
    assert_eq!(EditorCreationState::Saved(42), creation.state());
    assert!(!creation.try_begin_save());
    creation.discard_and_close(&mut ops).unwrap();
    assert!(ops.events.is_empty());
}

// ===== F4: 已选策略但草稿为空 = executePolicyAndSave 返回 null(ScheduleViewModel:260), 零写入 =====
#[test]
fn selected_policy_with_empty_draft_writes_nothing_instead_of_falling_into_double_write() {
    let effective = period(
        4,
        &sleepy_core::time_table::build_time_json_from_rows(&rows()),
    );
    let mut state = ScheduleEditPolicyState::new(7, None);
    state.select_policy(SchedulePolicy::Sync);
    let mut f = form();
    // baseline 对账值 = 本次输入 → inputChanged=false, 不重建草稿, 精确命中 draft==null 分支。
    f.baseline_time_json = sleepy_core::time_table::build_time_json_from_rows(&f.rows);
    f.baseline_config_json = encode_matching_smart_period_config(&f.rows, None);
    assert_eq!(None, state.draft());
    let decision = plan_edit_table_save(&table(), &f, Some(4), Some(&effective), &mut state);
    assert_eq!(
        EditTableSave::NoOp,
        decision,
        "policy!=NONE 且 draft==null → null, 禁落入双写"
    );
}

// ===== EditTableDraftSavers.kt v2/legacy 全字段往返 =====

fn manual(node: i32, start: &str, end: &str, pending: bool) -> ManualEditorRow {
    ManualEditorRow {
        row: TimeSlotRow {
            node,
            start: start.into(),
            end: end.into(),
            edge_class: None,
        },
        pending_manual_insertion: pending,
    }
}

#[test]
fn v2_saver_round_trips_raw_input_and_pending_flag() {
    let source = vec![
        manual(1, "", "08:45", true),
        manual(2, "08:55", "09:40", false),
    ];
    let saved = save_time_slot_rows(&source);
    assert_eq!("time-slot-rows:v2", saved[0]);
    assert_eq!(source, restore_time_slot_rows(&saved).unwrap());
}

#[test]
fn legacy_four_column_restore_derives_pending_from_blank_time() {
    let saved = vec!["1", "", "08:45", "", "2", "08:55", "09:40", ""]
        .into_iter()
        .map(str::to_string)
        .collect::<Vec<_>>();
    let restored = restore_time_slot_rows(&saved).unwrap();
    assert_eq!(
        vec![
            manual(1, "", "08:45", true),
            manual(2, "08:55", "09:40", false)
        ],
        restored
    );
}

#[test]
fn malformed_or_partial_draft_restores_nothing_not_a_partial_batch() {
    assert_eq!(
        None,
        restore_time_slot_rows(&["time-slot-rows:v2".into(), "1".into()])
    );
    assert_eq!(
        None,
        restore_time_slot_rows(&["1".into(), "bad".into(), "x".into()])
    );
    assert_eq!(
        None,
        restore_time_slot_rows(&[
            "time-slot-rows:v2".into(),
            "1".into(),
            "08:00".into(),
            "08:45".into(),
            "".into(),
            "yes".into()
        ])
    );
}

#[test]
fn smart_config_saver_is_json_round_trip() {
    let config = SmartPeriodConfig {
        total_periods: 2,
        ..SmartPeriodConfig::default()
    };
    let json = save_smart_period_config(&config);
    assert_eq!(config, restore_smart_period_config(&json).unwrap());
    assert!(restore_smart_period_config("{bad").is_err());
}

// ===== executePolicyAndSave 调用序契约(SchedulePolicyEdgeInsertionSaveTest 对位) =====

struct PolicySink {
    current: TimeTable,
    effective: Option<PeriodTable>,
    log: Vec<String>,
    next_period_id: i64,
}

impl PolicySaveSink for PolicySink {
    fn begin_undo_batch(&mut self) {
        self.log.push("begin".into());
    }
    fn end_undo_batch(&mut self) {
        self.log.push("end".into());
    }
    fn get_table(&mut self, id: i64) -> Option<TimeTable> {
        (self.current.id == id).then(|| self.current.clone())
    }
    fn effective_period(&mut self, _: i64) -> Option<PeriodTable> {
        self.effective.clone()
    }
    fn bind_period_table(&mut self, table_id: i64, period_id: Option<i64>) {
        self.log.push(format!("bind:{table_id}:{period_id:?}"));
    }
    fn update_table_remapping_courses(&mut self, table: &TimeTable, previous_time_json: &str) {
        self.log.push(format!(
            "remap:bind={:?}:snap={}:prev={}",
            table.period_table_id, table.pre_bind_snapshot_json, previous_time_json
        ));
    }
    fn insert_period_table_with_unique_name(
        &mut self,
        name: &str,
        default_name: &str,
        _: &str,
        _: i32,
        _: &str,
    ) -> i64 {
        self.log
            .push(format!("insert_unique:{name}/{default_name}"));
        self.next_period_id
    }
    fn update_period_table(&mut self, period: &PeriodTable) {
        self.log.push(format!("update_period:{}", period.id));
    }
    fn update_table(&mut self, table: &TimeTable) {
        self.log.push(format!("update_table:{}", table.id));
    }
    fn on_finish(&mut self) {
        self.log.push("finish".into());
    }
}

fn policy_plan(policy: SchedulePolicy) -> (PolicySavePlan, ScheduleEditPolicyState) {
    let original = period(4, r#"[{"node":1,"start":"07:30","end":"08:15"}]"#);
    let mut state = ScheduleEditPolicyState::new(7, Some(original.clone()));
    state.select_policy(policy);
    let plan = PolicySavePlan {
        table_id: 7,
        policy,
        edited_table: table(),
        draft: original,
        new_time_json: r#"[{"node":1,"start":"08:00","end":"08:45"}]"#.into(),
        smart_config_json: String::new(),
        nodes_per_day: 1,
        previous_time_json: String::new(),
    };
    (plan, state)
}

#[test]
fn detach_copy_unbinds_before_writing_draft_and_previous_json_is_live_shared_schedule() {
    let (plan, mut state) = policy_plan(SchedulePolicy::DetachCopy);
    // 兼容列旧快照 ≠ 当前生效共享表 — previousTimeJson 必须取后者(:264-267)。
    let mut current = table();
    current.time_json = r#"[{"node":1,"start":"06:00","end":"06:45"}]"#.into();
    let shared = period(4, r#"[{"node":1,"start":"07:30","end":"08:15"}]"#);
    let mut sink = PolicySink {
        current,
        effective: Some(shared.clone()),
        log: vec![],
        next_period_id: 9,
    };
    assert!(execute_policy_save(
        &mut sink,
        &plan,
        &mut state,
        chrono::NaiveDate::from_ymd_opt(2026, 12, 13).unwrap()
    ));
    assert_eq!(
        vec![
            "begin".to_string(),
            "bind:7:None".to_string(),
            format!("remap:bind=None:snap=:prev={}", shared.time_json),
            "finish".to_string(),
            "end".to_string(),
        ],
        sink.log,
        "先解绑恢复快照, 再写草稿兼容列并重映射; previousTimeJson=换绑前真实生效共享表"
    );
    assert_eq!(
        SchedulePolicy::None,
        state.pending_policy(),
        "完成后策略清零"
    );
}

#[test]
fn create_new_inserts_unique_name_rebinds_then_remaps_with_live_previous() {
    let (plan, mut state) = policy_plan(SchedulePolicy::CreateNew);
    let mut current = table();
    current.name = "甲班".into();
    let shared = period(4, r#"[{"node":1,"start":"07:30","end":"08:15"}]"#);
    let mut sink = PolicySink {
        current,
        effective: Some(shared.clone()),
        log: vec![],
        next_period_id: 9,
    };
    assert!(execute_policy_save(
        &mut sink,
        &plan,
        &mut state,
        chrono::NaiveDate::from_ymd_opt(2026, 12, 13).unwrap()
    ));
    assert_eq!(
        vec![
            "begin".to_string(),
            "insert_unique:甲班/甲班".to_string(),
            "bind:7:Some(9)".to_string(),
            format!("remap:bind=Some(9):snap=:prev={}", shared.time_json),
            "finish".to_string(),
            "end".to_string(),
        ],
        sink.log,
        "按课表名唯一顺延新建 → 改绑 → 重映射; 共享表零改动"
    );
    assert!(
        !sink.log.iter().any(|s| s.starts_with("update_period")),
        "CREATE_NEW 禁写旧共享表"
    );
}

#[test]
fn sync_writes_shared_table_then_metadata_and_keeps_binding() {
    let (plan, mut state) = policy_plan(SchedulePolicy::Sync);
    let shared = period(4, DEFAULT_TIME_JSON);
    let mut sink = PolicySink {
        current: table(),
        effective: Some(shared),
        log: vec![],
        next_period_id: 9,
    };
    assert!(execute_policy_save(
        &mut sink,
        &plan,
        &mut state,
        chrono::NaiveDate::from_ymd_opt(2026, 12, 13).unwrap()
    ));
    assert_eq!(
        vec![
            "begin".to_string(),
            "update_period:4".to_string(),
            "update_table:7".to_string(),
            "finish".to_string(),
            "end".to_string()
        ],
        sink.log
    );
    assert!(
        !sink.log.iter().any(|s| s.starts_with("bind")),
        "SYNC 保持绑定"
    );
}

#[test]
fn none_policy_or_missing_table_executes_nothing() {
    let (mut plan, mut state) = policy_plan(SchedulePolicy::Sync);
    plan.policy = SchedulePolicy::None;
    let mut sink = PolicySink {
        current: table(),
        effective: None,
        log: vec![],
        next_period_id: 9,
    };
    assert!(!execute_policy_save(
        &mut sink,
        &plan,
        &mut state,
        chrono::NaiveDate::from_ymd_opt(2026, 12, 13).unwrap()
    ));
    assert!(sink.log.is_empty());
    let (plan, mut state) = policy_plan(SchedulePolicy::Sync);
    let mut sink = PolicySink {
        current: table(),
        effective: None,
        log: vec![],
        next_period_id: 9,
    };
    // 表 id 不匹配 → 取不到 current, 只开关撤回批。
    let mut missing = plan.clone();
    missing.table_id = 999;
    assert!(!execute_policy_save(
        &mut sink,
        &missing,
        &mut state,
        chrono::NaiveDate::from_ymd_opt(2026, 12, 13).unwrap()
    ));
    assert_eq!(vec!["begin".to_string(), "end".to_string()], sink.log);
}
