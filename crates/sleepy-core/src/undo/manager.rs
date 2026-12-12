//! UndoManager.kt:43-135 逐行对位。

use crate::model::{Course, PeriodTable, TimeTable};

/// 出厂默认撤回深度: 保留最近 5 步 (UndoManager.kt:45)。
/// 与 core-2 prefs UNDO_DEFAULT_MAX_DEPTH 同值, 消费方从 prefs undo_depth 键读取后经
/// `apply_max_depth` 注入; 本常量只作启动兜底。
pub const DEFAULT_MAX_DEPTH: i32 = 5;

/// 改动前的全库快照 — periodTables+tables+courses+默认表 id (UndoManager.kt:11-16)。
/// 快照范围照搬安卓, 不扩不缩 (台账已裁决)。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct UndoSnapshot {
    pub period_tables: Vec<PeriodTable>,
    pub tables: Vec<TimeTable>,
    pub courses: Vec<Course>,
    pub default_table_id: Option<i64>,
}

/// 多步撤回双栈。末元素 = 栈顶 = 最近一步。
#[derive(Debug, Default)]
pub struct UndoManager {
    undo_stack: Vec<UndoSnapshot>,
    redo_stack: Vec<UndoSnapshot>,
    batch_depth: i32,
    /// 本批首拍是否已落: 批内多次 capture 只保第一次 — 但锚定的是本批开始前(非旧快照)。
    batch_captured: bool,
    restoring: bool,
    /// 撤回深度上限: -1 无限、0 禁用捕获、正数 N 保留最近 N 步。
    max_depth: i32,
}

impl UndoManager {
    pub fn new() -> Self {
        Self {
            max_depth: DEFAULT_MAX_DEPTH,
            ..Default::default()
        }
    }

    pub fn max_depth(&self) -> i32 {
        self.max_depth
    }

    pub fn restoring(&self) -> bool {
        self.restoring
    }

    pub fn set_restoring(&mut self, value: bool) {
        self.restoring = value;
    }

    pub fn has_snapshot(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn has_redo_snapshot(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    /// 批边界 = 新用户动作开始 — 旧动作的快照对新动作是过期锚点, 立即作废。
    /// 嵌套批内层 begin 不清 batchCaptured (只在 0→1 清)。
    pub fn begin_batch(&mut self) {
        self.batch_depth += 1;
        if self.batch_depth == 1 {
            self.batch_captured = false;
        }
    }

    pub fn end_batch(&mut self) {
        self.batch_depth = (self.batch_depth - 1).max(0);
    }

    /// 全参数 capture (UndoManager.kt:70-86)。
    pub fn capture(
        &mut self,
        tables: Vec<TimeTable>,
        courses: Vec<Course>,
        default_table_id: Option<i64>,
        period_tables: Vec<PeriodTable>,
    ) {
        if self.restoring || self.max_depth == 0 {
            return;
        }
        // 新用户动作 = 历史从 redo 分叉 — redo 立即作废。
        self.redo_stack.clear();
        if self.batch_depth > 0 {
            if self.batch_captured {
                return; // 批内已有本动作快照 — 保动作链起点
            }
            self.batch_captured = true;
        }
        self.undo_stack.push(UndoSnapshot {
            period_tables,
            tables,
            courses,
            default_table_id,
        });
        self.trim_undo();
    }

    /// 三参数位置调用对位 (periodTables 默认 emptyList)。
    pub fn capture_tables(
        &mut self,
        tables: Vec<TimeTable>,
        courses: Vec<Course>,
        default_table_id: Option<i64>,
    ) {
        self.capture(tables, courses, default_table_id, Vec::new());
    }

    /// 取走栈顶(末元素=最近一步), 取走即弹; 空栈返回 None。
    pub fn poll(&mut self) -> Option<UndoSnapshot> {
        self.undo_stack.pop()
    }

    /// 撤回执行时: 当前库态(= 被撤回动作的结果)整体压入 redo 栈。
    pub fn record_redo(&mut self, snap: UndoSnapshot) {
        self.redo_stack.push(snap);
        self.trim_redo();
    }

    /// 取消撤回时取走 redo 栈顶。
    pub fn poll_redo(&mut self) -> Option<UndoSnapshot> {
        self.redo_stack.pop()
    }

    /// redo 成功后重填 undo 栈顶 (绕过批/抑制逻辑, 栈顶即此值)。
    pub fn reinsert_for_redo_symmetry(&mut self, snap: UndoSnapshot) {
        self.undo_stack.push(snap);
        self.trim_undo();
    }

    /// 设定深度并立即施加: 0 清空两条栈, 正数裁剪到最近 N 条, 负数视为无限不清不裁。
    pub fn apply_max_depth(&mut self, v: i32) {
        self.max_depth = v;
        if v == 0 {
            self.undo_stack.clear();
            self.redo_stack.clear();
        } else if v > 0 {
            self.trim_undo();
            self.trim_redo();
        }
    }

    pub fn clear(&mut self) {
        self.undo_stack.clear();
        self.redo_stack.clear();
    }

    /// 按 max_depth 裁剪: 保留最近 max_depth 条(末元素=栈顶), 未超限原样保留。
    fn trim_undo(&mut self) {
        if self.max_depth > 0 && self.undo_stack.len() > self.max_depth as usize {
            let excess = self.undo_stack.len() - self.max_depth as usize;
            self.undo_stack.drain(..excess);
        }
    }

    fn trim_redo(&mut self) {
        if self.max_depth > 0 && self.redo_stack.len() > self.max_depth as usize {
            let excess = self.redo_stack.len() - self.max_depth as usize;
            self.redo_stack.drain(..excess);
        }
    }
}
