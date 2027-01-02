//! 返回契约 (DESIGN.md 不变量 7)。
//! 基线证据 (b356e2349, ui/nav/SleepyNavHost.kt:617-630):
//! - :618 var lastBackAt = 0L (elapsedRealtime 毫秒)。
//! - :619-621 BackHandler(currentTab != homeTab) → setCurrentTab(homeTab)。
//! - :622-630 BackHandler(currentTab == homeTab):
//!   now - lastBackAt < 2000L → finish(); 否则 lastBackAt = now + Toast。
//!   桌面对位: Esc/鼠标侧键 = 一次 back; 时间源注入 (假时钟可测)。
//!   时钟契约 (接线批必读): now_ms 必须是开机起点单调毫秒, 对位
//!   android.os.SystemClock.elapsedRealtime(); 不得用进程起点时钟 ——
//!   公式保留基线缺陷 (last_back_at_ms 初值 0), 若进程起点时钟在启动
//!   2 秒内注入首击会直接 Exit, 而安卓 elapsedRealtime 是开机起点、
//!   应用启动时早已超过 2000ms, 无此路径。

use crate::shell::tabs::{Tab, TabSessionState};

/// 双击退出窗口 (毫秒, :624 严格小于 2000)。
pub const EXIT_DOUBLE_BACK_WINDOW_MS: u64 = 2000;

/// 一次返回的结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackOutcome {
    /// 已切回默认主页 tab (:620)。
    ReturnedHome(Tab),
    /// 默认主页首击: 记时并提示再按一次 (:627-628 Toast)。
    PressAgainToExit,
    /// 2000ms 内第二击: 退出 (:625 finish)。
    Exit,
}

/// 返回契约状态机。last_back_at_ms 初值 0 对位 :618;
/// now_ms 由宿主每击注入, 必须是开机起点单调毫秒 (对位 elapsedRealtime),
/// 禁止进程起点时钟 (见模块文档时钟契约)。
#[derive(Debug, Clone, Default)]
pub struct BackContract {
    last_back_at_ms: u64,
}

impl BackContract {
    pub fn new() -> Self {
        Self { last_back_at_ms: 0 }
    }

    /// 处理一次返回 (Esc/鼠标侧键)。子页路由由宿主先 pop,
    /// 本状态机只管主页 tab 层 (对位 MainRoute 只在栈空时接管)。
    pub fn press(&mut self, state: &mut TabSessionState, now_ms: u64) -> BackOutcome {
        let home = state.home();
        if state.selected() != home {
            state.select(home);
            return BackOutcome::ReturnedHome(home);
        }
        if now_ms.saturating_sub(self.last_back_at_ms) < EXIT_DOUBLE_BACK_WINDOW_MS {
            BackOutcome::Exit
        } else {
            self.last_back_at_ms = now_ms;
            BackOutcome::PressAgainToExit
        }
    }
}
