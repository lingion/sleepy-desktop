//! 主壳四个 tab 的会话态与顺序 (DESIGN.md 不变量 3/5/6)。
//! 基线: SleepyNavHost.kt:611-616 与各 CombinedRailItem 分支。

/// 四个主页签。判别值稳定, 状态按 tab 而非按当前显示顺序存放。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tab {
    Schedule,
    Today,
    Manage,
    Mine,
}
