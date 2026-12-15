//! 课表提醒开关纯逻辑: PendingWrite 协议状态机 + 卡片/内容行模型。
//! 基线证据 (冻结 b356e2349):
//! - TableReminderScreen.kt:70-109 TableReminderViewModel:
//!   数据库真源, 每表至多一笔在飞写; PendingWrite(target, returned=false);
//!   setEnabled: id in writes 早退; 成功且身份一致才 returned=true;
//!   取消: 身份一致移除并再抛 (无失败上报); 失败: 身份一致移除, onFailure 无条件调用;
//!   acknowledgeObservedTables: null 或 writes 空早退;
//!   保留条件 = 表仍在 && (!returned || 回声值 != target);
//!   删除释放 pending, 迟到完成经身份判定无法复活。
//! - :153-165 TableReminderCard: rememberSaveable 展开默认 false, 原槽位保留。
//! - :169-260 TableReminderContent:
//!   loading(null) 不等于 empty; enabled = id !in pending;
//!   glasmio showTopSeparator = embeddedInGroup || index > 0;
//!   失败 toast = table_reminder_save_failed;
//!   masterEnabled ? table_reminder_subtitle : table_reminder_master_off。
//!
//! 协程折算 (沿用 screens/manage mod.rs 先例): viewModelScope.launch + suspend
//! writeEnabled 折叠为 set_enabled 返回 WriteHandle; 完成/失败/取消由接线层
//! 按真实时序回放。请求身份 = 单调序号, 等价 Kotlin `writes[id] === request`。
//! Flow 第二订阅者不 ack: 本状态机只认 acknowledge_observed_tables 显式调用。

use std::collections::HashMap;

/// 一行课表快照 (TimeTableEntity 投影: id/name/reminderEnabled)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableRow {
    pub id: i64,
    pub name: String,
    pub reminder_enabled: bool,
}

/// PendingWrite (:76)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PendingWrite {
    target: bool,
    returned: bool,
    /// 请求身份序号, 等价引用相等。
    seq: u64,
}

/// 一笔在飞写的句柄; 只能由发起方回放结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WriteHandle {
    id: i64,
    seq: u64,
}

/// TableReminderViewModel 同步折算。
#[derive(Debug, Default)]
pub struct TableReminderState {
    writes: HashMap<i64, PendingWrite>,
    next_seq: u64,
    writes_log: Vec<(i64, bool)>,
    failure_count: u32,
}

impl TableReminderState {
    /// :79-96 setEnabled。在飞期间同 id 再写返回 None (一次一写)。
    pub fn set_enabled(&mut self, id: i64, enabled: bool) -> Option<WriteHandle> {
        if self.writes.contains_key(&id) {
            return None;
        }
        self.next_seq += 1;
        let seq = self.next_seq;
        self.writes.insert(
            id,
            PendingWrite {
                target: enabled,
                returned: false,
                seq,
            },
        );
        self.writes_log.push((id, enabled));
        Some(WriteHandle { id, seq })
    }

    /// 写成功返回 (:86): 身份一致才置 returned=true, 不直接清 pending。
    pub fn complete_success(&mut self, handle: WriteHandle) {
        if let Some(entry) = self.writes.get_mut(&handle.id) {
            if entry.seq == handle.seq {
                entry.returned = true;
            }
        }
    }

    /// 写失败 (:90-93): 身份一致移除; onFailure 在身份判定之外无条件调用 (缺陷保留)。
    pub fn fail(&mut self, handle: WriteHandle) {
        if let Some(entry) = self.writes.get(&handle.id) {
            if entry.seq == handle.seq {
                self.writes.remove(&handle.id);
            }
        }
        self.failure_count += 1;
    }

    /// 取消 (:87-89): 身份一致移除, 无失败上报; 再抛 CancellationException 归接线层。
    pub fn cancel(&mut self, handle: WriteHandle) {
        if let Some(entry) = self.writes.get(&handle.id) {
            if entry.seq == handle.seq {
                self.writes.remove(&handle.id);
            }
        }
    }

    /// :99-109 acknowledgeObservedTables。None = 加载中, 早退。
    pub fn acknowledge_observed_tables(&mut self, observed: Option<&[TableRow]>) {
        let Some(observed) = observed else { return };
        if self.writes.is_empty() {
            return;
        }
        let by_id: HashMap<i64, bool> = observed
            .iter()
            .map(|t| (t.id, t.reminder_enabled))
            .collect();
        self.writes.retain(|id, request| match by_id.get(id) {
            // 删除释放; 仍在则等 (未返回 || 回声不等于目标)。
            Some(echo) => !request.returned || *echo != request.target,
            None => false,
        });
    }

    pub fn is_pending(&self, id: i64) -> bool {
        self.writes.contains_key(&id)
    }

    pub fn pending_ids(&self) -> Vec<i64> {
        let mut ids: Vec<i64> = self.writes.keys().copied().collect();
        ids.sort_unstable();
        ids
    }

    pub fn writes_log(&self) -> Vec<(i64, bool)> {
        self.writes_log.clone()
    }

    pub fn failure_count(&self) -> u32 {
        self.failure_count
    }
}

/// TableReminderCard 折叠态 (:157 rememberSaveable false)。
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct TableReminderCardState {
    pub expanded: bool,
}

impl TableReminderCardState {
    pub fn toggle(&mut self) {
        self.expanded = !self.expanded;
    }
}

/// 内容区一行 (:192-244)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableReminderRowView {
    pub id: i64,
    pub name: String,
    pub reminder_enabled: bool,
    /// enabled = id !in pending (:196/:233)。
    pub enabled: bool,
    /// glasmio: embeddedInGroup || index > 0 (:243); classic 恒 false。
    pub show_top_separator: bool,
}

/// TableReminderContent 视图模型。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableReminderView {
    pub subtitle_key: &'static str,
    pub empty_visible: bool,
    pub rows: Vec<TableReminderRowView>,
}

/// 构建内容区 (:169-260)。tables=None 为加载中, 不显示空文案。
pub fn table_reminder_view(
    master_enabled: bool,
    tables: Option<&[TableRow]>,
    state: &TableReminderState,
    embedded_in_group: bool,
    glasmio: bool,
) -> TableReminderView {
    let subtitle_key = if master_enabled {
        "table_reminder_subtitle"
    } else {
        "table_reminder_master_off"
    };
    let empty_visible = tables.map(|t| t.is_empty()).unwrap_or(false);
    let rows = tables
        .unwrap_or(&[])
        .iter()
        .enumerate()
        .map(|(index, table)| TableReminderRowView {
            id: table.id,
            name: table.name.clone(),
            reminder_enabled: table.reminder_enabled,
            enabled: !state.is_pending(table.id),
            show_top_separator: glasmio && (embedded_in_group || index > 0),
        })
        .collect();
    TableReminderView {
        subtitle_key,
        empty_visible,
        rows,
    }
}
