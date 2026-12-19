//! 撤回双栈 (UndoManager.kt 直译, 基线 b356e2349)。
//!
//! 多步撤回的快照栈。repo 写方法执行前 `capture`, 用户点撤回时 `poll` 从栈顶取走一步。
//! 批内多次 capture 只保第一次且锚定本批开始前 (v7.10.16w 撤回锚定修复);
//! restoring 抑制恢复动作自身捕获; 新写清空 redo; 两栈独立有值;
//! 深度 -1 无限 / 0 禁用 / N 保留最近 N 步。
//!
//! 桌面映射: 安卓 Compose 单例 → 实例化 struct (壳层持有一份);
//! Compose 订阅由壳层读 `has_snapshot`/`has_redo_snapshot` 自行实现。

pub mod manager;

pub use manager::{UndoManager, UndoSnapshot, DEFAULT_MAX_DEPTH};
