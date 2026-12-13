//! EditTableScreen.kt(:394-507)保存分流 + ScheduleEditPolicyState.kt 状态机 +
//! EditTableDraftSavers.kt(v2/legacy)+ EditorCreation.kt 同步折算。
//! 冻结基线 b356e2349。算法全部消费上游单点:
//! - Kotlin toIntOrNull/正则全串匹配 = core::format / wakeup::compat::grammar;
//! - 节次校验/编码 = core::time_table; 日期归一 = core::date_utils;
//! - 智慧节次 derive/编码 = sleepy_jw::pipeline::smart_config。
//! core-6 UndoManager 未落地: 撤回快照归写入接缝实现方, 本层无撤回栈。

use sleepy_core::format::kotlin_is_blank;
use sleepy_core::format::kotlin_to_int;
use sleepy_core::model::{PeriodTable, TimeTable};
use sleepy_core::time_table::{
    build_time_json_from_rows, validate_period_rows, EdgeClass, ManualEditorRow,
    PeriodValidationResult, TimeSlotRow,
};
use sleepy_jw::pipeline::smart_config::{resolve_auto_period_config, SmartPeriodConfig};

// ==================== 三选项策略状态机 ====================

/// SchedulePolicy(ScheduleEditPolicyState.kt:24-29)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SchedulePolicy {
    None,
    DetachCopy,
    CreateNew,
    Sync,
}

/// ScheduleEditPolicyState(:49-95): 每张课表编辑会话一个。
/// 不变量: 选择只登记不动草稿; 选择后再改使旧策略失效; 取消恢复 baseline 并清零策略。
#[derive(Debug, Clone)]
pub struct ScheduleEditPolicyState {
    table_id: i64,
    original: Option<PeriodTable>,
    draft: Option<PeriodTable>,
    pending: SchedulePolicy,
}

impl ScheduleEditPolicyState {
    pub fn new(table_id: i64, original_effective_schedule: Option<PeriodTable>) -> Self {
        Self {
            table_id,
            draft: original_effective_schedule.clone(),
            original: original_effective_schedule,
            pending: SchedulePolicy::None,
        }
    }

    pub fn table_id(&self) -> i64 {
        self.table_id
    }

    pub fn draft(&self) -> Option<&PeriodTable> {
        self.draft.as_ref()
    }

    pub fn original(&self) -> Option<&PeriodTable> {
        self.original.as_ref()
    }

    pub fn pending_policy(&self) -> SchedulePolicy {
        self.pending
    }

    /// hasScheduleChanged(:65-66): data class equals 全字段对比。
    pub fn has_schedule_changed(&self) -> bool {
        self.draft != self.original
    }

    /// updateDraft(:75-79): 改了就让旧策略失效, 下一次保存重新弹三选项。
    pub fn update_draft(&mut self, draft: Option<PeriodTable>) {
        self.draft = draft;
        if self.draft != self.original && self.pending != SchedulePolicy::None {
            self.pending = SchedulePolicy::None;
        }
    }

    /// selectPolicy(:84-86): 只登记, 不动草稿。
    pub fn select_policy(&mut self, policy: SchedulePolicy) {
        self.pending = policy;
    }

    /// cancelPolicy(:91-94): 只回滚作息相关, 其他字段草稿由调用方自留。
    pub fn cancel_policy(&mut self) {
        self.draft = self.original.clone();
        self.pending = SchedulePolicy::None;
    }
}

// ==================== 保存分流 ====================

#[derive(Debug, Clone, PartialEq)]
pub enum EditTableError {
    /// edit_table_max_week_error。
    WeekCount,
    /// edit_table_validation_error(日期格式)。
    DateOrPeriod,
    /// validatePeriodRows 非 Valid, 携带 core 原始错误。
    Period(PeriodValidationResult),
    /// edit_table_period_loading: 绑定未变且有效共享表尚未加载。
    PeriodLoading,
}

/// 编辑页输入快照(:131-214)。baseline_* 用于进程内 policy 丢失后的输入对账(:453-457)。
#[derive(Debug, Clone, PartialEq)]
pub struct EditTableForm {
    pub name: String,
    pub start_date: String,
    pub max_week_text: String,
    pub rows: Vec<TimeSlotRow>,
    pub stored_config: Option<SmartPeriodConfig>,
    pub baseline_time_json: String,
    pub baseline_config_json: String,
}

/// 换绑待确认(:429-439)。
#[derive(Debug, Clone, PartialEq)]
pub struct PendingRebind {
    pub target_id: i64,
    pub table: TimeTable,
    pub period: Option<PeriodTable>,
}

/// executePolicyAndSave 的纯计划(ScheduleViewModel:249-329)。
/// previous_time_json 恒为换绑/解绑前真实生效共享作息, 非兼容列旧快照。
#[derive(Debug, Clone, PartialEq)]
pub struct PolicySavePlan {
    pub table_id: i64,
    pub policy: SchedulePolicy,
    pub edited_table: TimeTable,
    pub draft: PeriodTable,
    pub new_time_json: String,
    pub smart_config_json: String,
    pub nodes_per_day: i32,
    pub previous_time_json: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum EditTableWrite {
    AwaitPolicyExecuted(PolicySavePlan),
    ExecutePolicy(PolicySavePlan),
    /// 解绑: 元数据+时间域+periodTableId=null, 课程行零改动(:483-486)。
    UnbindAndRemap { updated: TimeTable },
    /// 绑定未变且共享表有效: 元数据+共享表单事务双写(:487-498)。
    MetadataAndPeriod { updated: TimeTable, period: PeriodTable },
    /// 未绑定: 更新元数据并按绝对时间重映射课程(:499-502)。
    UnboundRemap { updated: TimeTable },
}

#[derive(Debug, Clone, PartialEq)]
pub enum EditTableSave {
    Error(EditTableError),
    AwaitRebind(PendingRebind),
    /// 改了作息+无策略: 先弹三选项, 零写库。
    AwaitPolicy,
    /// executePolicyAndSave 返回 null(ScheduleViewModel:260, policy!=NONE 且 draft==null): 零写入。
    NoOp,
    Write(EditTableWrite),
}

/// TimeSlotEditor.encodeMatchingSmartPeriodConfig(:146-150):
/// 仅当配置能 derive 出当前校验过的行且 validationError 为空才持久化。
pub fn encode_matching_smart_period_config(
    rows: &[TimeSlotRow],
    stored: Option<&SmartPeriodConfig>,
) -> String {
    resolve_auto_period_config(rows, stored)
        .filter(|config| config.validation_error().is_none())
        .and_then(|config| serde_json::to_string(&config).ok())
        .unwrap_or_default()
}

/// 有效作息跟随 pendingBind(EditTableScreen:176-178)。
pub fn effective_period_for_pending_bind<'a>(
    loaded: Option<&'a PeriodTable>,
    all: &'a [PeriodTable],
    pending_bind: Option<i64>,
) -> Option<&'a PeriodTable> {
    loaded
        .filter(|p| pending_bind.is_some() && Some(p.id) == pending_bind)
        .or_else(|| all.iter().find(|p| Some(p.id) == pending_bind))
}

/// onSaveClick(:394-506)纯分流。
/// 校验严格按序: 周数 → 日期 → 节次 → 共享表加载闸 → 换绑确认 → 三选项 → 普通写。
/// beginSave/Job 归壳层; 返回 Write 即代表允许发起写入。
pub fn plan_edit_table_save(
    table: &TimeTable,
    form: &EditTableForm,
    pending_bind: Option<i64>,
    effective_period: Option<&PeriodTable>,
    policy_state: &mut ScheduleEditPolicyState,
) -> EditTableSave {
    // :395-399 — toIntOrNull 全串严格解析(可选符号+BMP Nd 数字+i32 范围, 不 trim)。
    let Some(max_week) = kotlin_to_int(&form.max_week_text) else {
        return EditTableSave::Error(EditTableError::WeekCount);
    };
    if max_week < 1 {
        return EditTableSave::Error(EditTableError::WeekCount);
    }
    // :400-403 — Regex.matches = 全串匹配。
    if !sleepy_core::wakeup::compat::grammar::match_entire(r"\d{4}-\d{2}-\d{2}")
        .is_match(&form.start_date)
        .unwrap_or(false)
    {
        return EditTableSave::Error(EditTableError::DateOrPeriod);
    }
    // :404-408 — core 校验器原样消费。
    let validation = validate_period_rows(&form.rows);
    if validation != PeriodValidationResult::Valid {
        return EditTableSave::Error(EditTableError::Period(validation));
    }
    // :412-416 — 绑定未变+原绑定存在+有效表未加载: 禁止把过期兼容列写回共享表。
    let bind_changed = pending_bind != table.period_table_id;
    if !bind_changed && table.period_table_id.is_some() && effective_period.is_none() {
        return EditTableSave::Error(EditTableError::PeriodLoading);
    }

    let smart_config_json = encode_matching_smart_period_config(&form.rows, form.stored_config.as_ref());
    let new_time_json = build_time_json_from_rows(&form.rows);
    let nodes_per_day = (form.rows.len() as i32).max(1);
    let updated = TimeTable {
        name: if kotlin_is_blank(&form.name) { table.name.clone() } else { form.name.clone() },
        start_date: sleepy_core::date_utils::normalize_start_date(&form.start_date),
        max_week,
        time_json: new_time_json.clone(),
        smart_config_json: smart_config_json.clone(),
        ..table.clone()
    };

    // :429-439 — 换绑先预览确认; 目标作息编辑一并暂存。
    if bind_changed && pending_bind.is_some() {
        return EditTableSave::AwaitRebind(PendingRebind {
            target_id: pending_bind.unwrap(),
            table: updated,
            period: effective_period.map(|p| PeriodTable {
                time_json: new_time_json,
                smart_config_json,
                nodes_per_day,
                ..p.clone()
            }),
        });
    }

    // :445-479 — 绑定未变且共享表有效: 输入对账后决定弹窗/执行策略/双写。
    if !bind_changed {
        if let Some(effective) = effective_period {
            let input_draft = PeriodTable {
                time_json: new_time_json.clone(),
                smart_config_json: smart_config_json.clone(),
                nodes_per_day,
                ..effective.clone()
            };
            let input_changed = new_time_json != form.baseline_time_json
                || smart_config_json != form.baseline_config_json;
            if input_changed && Some(&input_draft) != policy_state.draft() {
                policy_state.update_draft(Some(input_draft));
            }
            let policy = policy_state.pending_policy();
            if policy_state.has_schedule_changed() && policy == SchedulePolicy::None {
                return EditTableSave::AwaitPolicy;
            }
            if policy != SchedulePolicy::None {
                // ScheduleViewModel:260 — policy!=NONE 且 draft==null 时 executePolicyAndSave
                // 返回 null, 零写入; 禁落空到下面的双写分支。
                let Some(draft) = policy_state.draft().cloned() else {
                    return EditTableSave::NoOp;
                };
                return EditTableSave::Write(EditTableWrite::ExecutePolicy(PolicySavePlan {
                    table_id: table.id,
                    policy,
                    edited_table: updated,
                    draft,
                    new_time_json,
                    smart_config_json,
                    nodes_per_day,
                    // :267 — 解绑/换绑前真正生效的共享作息。
                    previous_time_json: effective.time_json.clone(),
                }));
            }
            return EditTableSave::Write(EditTableWrite::MetadataAndPeriod {
                updated,
                period: PeriodTable {
                    time_json: new_time_json,
                    smart_config_json,
                    nodes_per_day,
                    ..effective.clone()
                },
            });
        }
    }

    // :483-503 普通写。
    if bind_changed {
        EditTableSave::Write(EditTableWrite::UnbindAndRemap { updated })
    } else {
        EditTableSave::Write(EditTableWrite::UnboundRemap { updated })
    }
}

// ==================== 策略执行接缝 ====================

/// executePolicyAndSave(ScheduleViewModel:249-329)的宿主写入接缝。
/// 具体事务/重映射/唯一名插入归持久层实现(消费 core/jw 单点), 本层只编排调用序。
/// 撤回批 = UndoManager.beginBatch/endBatch 对位, 本层无撤回栈。
pub trait PolicySaveSink {
    fn begin_undo_batch(&mut self);
    fn end_undo_batch(&mut self);
    fn get_table(&mut self, id: i64) -> Option<TimeTable>;
    fn effective_period(&mut self, table_id: i64) -> Option<PeriodTable>;
    fn bind_period_table(&mut self, table_id: i64, period_id: Option<i64>);
    fn update_table_remapping_courses(&mut self, table: &TimeTable, previous_time_json: &str);
    fn insert_period_table_with_unique_name(
        &mut self,
        name: &str,
        default_name: &str,
        time_json: &str,
        nodes_per_day: i32,
        smart_config_json: &str,
    ) -> i64;
    fn update_period_table(&mut self, period: &PeriodTable);
    fn update_table(&mut self, table: &TimeTable);
    fn on_finish(&mut self);
}

/// executePolicyAndSave 纯编排(:261-327)。返回 false = NONE/无草稿/表已不存在, 零写入。
/// previousTimeJson 恒取解绑/换绑前真实生效共享作息(:264-267), 非兼容列旧快照。
pub fn execute_policy_save(
    sink: &mut dyn PolicySaveSink,
    plan: &PolicySavePlan,
    state: &mut ScheduleEditPolicyState,
    date: chrono::NaiveDate,
) -> bool {
    if plan.policy == SchedulePolicy::None || state.draft().is_none() {
        return false;
    }
    sink.begin_undo_batch();
    let Some(current) = sink.get_table(plan.table_id) else {
        sink.end_undo_batch();
        return false;
    };
    let effective = sink.effective_period(plan.table_id);
    let previous_time_json = current.hydrated_with(effective.as_ref(), date).time_json;
    match plan.policy {
        SchedulePolicy::DetachCopy => {
            // :269-284 — 先解绑(恢复快照)再写内置列(草稿), 写入在最后保赢, 顺序禁反。
            sink.bind_period_table(plan.table_id, None);
            let updated = TimeTable {
                period_table_id: None,
                pre_bind_snapshot_json: String::new(),
                time_json: plan.new_time_json.clone(),
                smart_config_json: plan.smart_config_json.clone(),
                nodes_per_day: plan.nodes_per_day,
                ..plan.edited_table.clone()
            };
            sink.update_table_remapping_courses(&updated, &previous_time_json);
        }
        SchedulePolicy::CreateNew => {
            // :286-305 — 按课表名全局唯一顺延新建 + 改绑 + 重映射; 共享表零改动。
            let new_id = sink.insert_period_table_with_unique_name(
                &current.name,
                &current.name,
                &plan.new_time_json,
                plan.nodes_per_day,
                &plan.smart_config_json,
            );
            sink.bind_period_table(plan.table_id, Some(new_id));
            let updated = TimeTable {
                period_table_id: Some(new_id),
                time_json: plan.new_time_json.clone(),
                smart_config_json: plan.smart_config_json.clone(),
                nodes_per_day: plan.nodes_per_day,
                ..plan.edited_table.clone()
            };
            sink.update_table_remapping_courses(&updated, &previous_time_json);
        }
        SchedulePolicy::Sync => {
            // :306-320 — 写回共享表(保持绑定)再写课表元数据。
            if let Some(bound_id) = current.period_table_id {
                let period = PeriodTable {
                    id: bound_id,
                    time_json: plan.new_time_json.clone(),
                    smart_config_json: plan.smart_config_json.clone(),
                    nodes_per_day: plan.nodes_per_day,
                    ..plan.draft.clone()
                };
                sink.update_period_table(&period);
                sink.update_table(&plan.edited_table);
            }
        }
        SchedulePolicy::None => {}
    }
    state.select_policy(SchedulePolicy::None);
    sink.on_finish();
    sink.end_undo_batch();
    true
}

// ==================== TimeSlotRowsSaver / SmartPeriodConfigSaver ====================

/// TIME_SLOT_ROWS_DRAFT_V2(EditTableDraftSavers.kt:13)。
pub const TIME_SLOT_ROWS_DRAFT_V2: &str = "time-slot-rows:v2";

/// save(:15-18): 版本头 + 每行五列(node/start/end/edgeClass/pendingManualInsertion)。
pub fn save_time_slot_rows(rows: &[ManualEditorRow]) -> Vec<String> {
    let mut out = vec![TIME_SLOT_ROWS_DRAFT_V2.to_string()];
    for row in rows {
        out.push(row.row.node.to_string());
        out.push(row.row.start.clone());
        out.push(row.row.end.clone());
        out.push(match row.row.edge_class {
            Some(EdgeClass::Before) => "Before".into(),
            Some(EdgeClass::After) => "After".into(),
            None => String::new(),
        });
        out.push(row.pending_manual_insertion.to_string());
    }
    out
}

/// restore(:20-38): legacy 四列无版本头; 列数不整除或任一字段解析失败 → None(整批丢弃)。
/// legacy 第五字段用数据类默认 = start.isBlank || end.isBlank。
pub fn restore_time_slot_rows(values: &[String]) -> Option<Vec<ManualEditorRow>> {
    let versioned = values.first().map(|s| s.as_str()) == Some(TIME_SLOT_ROWS_DRAFT_V2);
    let fields: &[String] = if versioned { &values[1..] } else { values };
    let columns = if versioned { 5 } else { 4 };
    if fields.len() % columns != 0 {
        return None;
    }
    let mut rows = Vec::with_capacity(fields.len() / columns);
    for chunk in fields.chunks(columns) {
        // Kotlin toInt() 严格 ASCII 数字+可选符号; core kotlin_to_int 同口径。
        let node = kotlin_to_int(&chunk[0])?;
        let edge_class = match chunk[3].as_str() {
            "" => None,
            "Before" => Some(EdgeClass::Before),
            "After" => Some(EdgeClass::After),
            _ => return None, // enumValueOf 抛 → runCatching null
        };
        let pending_manual_insertion = if versioned {
            match chunk[4].as_str() {
                "true" => true,
                "false" => false,
                _ => return None, // toBooleanStrict 抛
            }
        } else {
            kotlin_is_blank(&chunk[1]) || kotlin_is_blank(&chunk[2])
        };
        rows.push(ManualEditorRow {
            row: TimeSlotRow { node, start: chunk[1].clone(), end: chunk[2].clone(), edge_class },
            pending_manual_insertion,
        });
    }
    Some(rows)
}

/// SmartPeriodConfigSaver: kotlinx JSON 字符串往返。
pub fn save_smart_period_config(config: &SmartPeriodConfig) -> String {
    serde_json::to_string(config).unwrap_or_default()
}

pub fn restore_smart_period_config(json: &str) -> Result<SmartPeriodConfig, serde_json::Error> {
    serde_json::from_str(json)
}

// ==================== EditorCreation 同步折算 ====================

/// EditorCreationState(EditorCreation.kt:16-21)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditorCreationState {
    Initializing,
    Ready(i64),
    Saved(i64),
    Failed(String),
}

/// 创建/丢弃/列表发布的宿主接缝。同步折算 coroutine:
/// start 内完成 create→publish; discard_and_close 内 create 已完成才清理→发布移除。
/// 顺序即契约(早返回: create → discard → removed → closed)。
pub trait EditorCreationOps {
    fn create(&mut self) -> Result<i64, String>;
    fn discard(&mut self, id: i64) -> Result<(), String>;
    fn publish_list(&mut self, id: i64);
    fn publish_removed(&mut self, id: i64);
}

#[derive(Debug, Clone)]
pub struct EditorCreation {
    state: EditorCreationState,
    created_id: Option<i64>,
    started: bool,
    closing: bool,
    saving: bool,
    save_job_tracked: bool,
    save_job_cancelled: bool,
    save_job_completed: bool,
}

impl EditorCreation {
    pub fn new(restored_id: Option<i64>) -> Self {
        Self {
            state: restored_id.map(EditorCreationState::Ready).unwrap_or(EditorCreationState::Initializing),
            created_id: restored_id,
            started: false,
            closing: false,
            saving: false,
            save_job_tracked: false,
            save_job_cancelled: false,
            save_job_completed: false,
        }
    }

    pub fn state(&self) -> EditorCreationState {
        self.state.clone()
    }

    /// closing 标志(Kotlin: closing=true 后不再接受返回/保存; completeSave 不清 closing)。
    pub fn closed(&self) -> bool {
        self.closing
    }

    /// start(:40-54): 幂等; restoredId 直接 Ready 不重建; id<=0 视为失败。
    pub fn start(&mut self, ops: &mut dyn EditorCreationOps) -> Result<(), String> {
        if self.started || matches!(self.state, EditorCreationState::Ready(_)) || self.closing {
            return Ok(());
        }
        self.started = true;
        match ops.create() {
            Ok(id) if id > 0 => {
                self.created_id = Some(id);
                self.state = EditorCreationState::Ready(id);
                ops.publish_list(id);
                Ok(())
            }
            Ok(_) => {
                self.state = EditorCreationState::Failed("Creation returned no record".into());
                Err("Creation returned no record".into())
            }
            Err(failure) => {
                self.state = EditorCreationState::Failed(failure.clone());
                Err(failure)
            }
        }
    }

    /// tryBeginSave(:57-62): 仅 Ready 且未 closing; 同时置 closing/saving。
    pub fn try_begin_save(&mut self) -> bool {
        if self.closing || !matches!(self.state, EditorCreationState::Ready(_)) {
            return false;
        }
        self.closing = true;
        self.saving = true;
        true
    }

    /// trackSave(:65-83): 只跟踪第一个保存任务。
    pub fn track_save(&mut self, cancelled: bool, completed: bool) {
        if !self.saving || self.save_job_tracked {
            return;
        }
        self.save_job_tracked = true;
        self.save_job_cancelled = cancelled;
        self.save_job_completed = completed;
    }

    /// trackSave 的 invokeOnCompletion failure 分支(:66-72)同步折算:
    /// 保存失败解锁返回(saving=false、closing=false), 转 Failed 并保留 createdId 供丢弃。
    /// 陈旧 completeSave 因 saving=false 不得把失败改写成 Saved。
    pub fn fail_save(&mut self, failure: String) {
        if !self.saving || !self.save_job_tracked {
            return;
        }
        self.saving = false;
        self.closing = false;
        // 异常完成的 Job 在协程语义下 isCancelled=true、isCompleted=true。
        self.save_job_cancelled = true;
        self.save_job_completed = true;
        self.state = EditorCreationState::Failed(failure);
    }

    /// completeSave(:86-90): saving 且任务未取消且已完成才转 Saved。
    pub fn complete_save(&mut self) -> Result<(), String> {
        if !self.saving
            || (self.save_job_tracked && (self.save_job_cancelled || !self.save_job_completed))
        {
            return Ok(());
        }
        let Some(id) = self.created_id else { return Ok(()) };
        self.saving = false;
        self.state = EditorCreationState::Saved(id);
        Ok(())
    }

    /// discardAndClose(:93-112): closing 后直接忽略; 先清真实行再发布移除, 最后 closed。
    pub fn discard_and_close(&mut self, ops: &mut dyn EditorCreationOps) -> Result<(), String> {
        if self.closing {
            return Ok(());
        }
        self.closing = true;
        // 同步模型里 start 已 join 完成; 早返回也保证 create 先于 discard。
        match self.created_id.map(|id| ops.discard(id)).unwrap_or(Ok(())) {
            Ok(()) => {
                if let Some(id) = self.created_id {
                    ops.publish_removed(id);
                }
                Ok(())
            }
            Err(failure) => {
                self.closing = false;
                self.state = EditorCreationState::Failed(failure.clone());
                Err(failure)
            }
        }
    }
}
