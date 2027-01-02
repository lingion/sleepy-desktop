//! PeriodTableDeletion.kt(34 行, b356e2349)直译 — 删除独立作息表前
//! 把当前共享作息冻结进每张绑定课表的事务流程。
//!
//! 平台缝: Kotlin suspend + Room withTransaction → 同步 trait + atomic 闭包;
//! atomic 提交/回滚由 store 实现承担(测试用 rusqlite 内存库锁回滚)。

use chrono::NaiveDate;

use crate::model::{PeriodTable, TimeTable};

/// PeriodTableDeletionStore(:6-13)。
pub trait PeriodTableDeletionStore {
    /// atomic(:7): 闭包成功提交, 错误回滚并向外传播。
    fn atomic(
        &mut self,
        block: &mut dyn FnMut(&mut dyn PeriodTableDeletionOps) -> Result<bool, String>,
    ) -> Result<bool, String>;
}

/// 事务内读写面(:8-12)。
pub trait PeriodTableDeletionOps {
    fn get_period(&mut self, id: i64) -> Result<Option<PeriodTable>, String>;
    fn get_bound_tables(&mut self, id: i64) -> Result<Vec<TimeTable>, String>;
    fn capture_undo(&mut self) -> Result<(), String>;
    fn update_table(&mut self, table: &TimeTable) -> Result<(), String>;
    fn delete_period(&mut self, id: i64) -> Result<(), String>;
}

/// deletePeriodTableAtomically(:16-34): 删源前把生效共享作息逐表冻结。
/// 查询日参数化(安卓默认 LocalDate.now(AppClock))。
pub fn delete_period_table_atomically(
    store: &mut dyn PeriodTableDeletionStore,
    id: i64,
    only_if_unbound: bool,
    date: NaiveDate,
) -> Result<bool, String> {
    store.atomic(&mut |ops| {
        let Some(period) = ops.get_period(id)? else {
            return Ok(false);
        };
        let tables = ops.get_bound_tables(id)?;
        // 放弃未保存编辑器时不得删除已被其他课表采用的作息。
        if only_if_unbound && !tables.is_empty() {
            return Ok(false);
        }
        ops.capture_undo()?;
        for table in tables {
            let mut frozen = table.hydrated_with(Some(&period), date);
            frozen.period_table_id = None;
            frozen.pre_bind_snapshot_json = String::new();
            ops.update_table(&frozen)?;
        }
        ops.delete_period(id)?;
        Ok(true)
    })
}
