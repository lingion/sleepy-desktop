//! 单实例锁与二次启动唤起 (桌面新增能力, DESIGN.md:141)。
//! 语义: 首实例拿锁成为 Primary 常驻; 二次启动拿锁失败 → Secondary,
//! 经 IPC 通知 Primary 唤起主窗后自身退出。
//! TODO(平台壳/CI): InstanceBackend 真实实现 = Windows 命名互斥体/本地 socket,
//! Linux abstract unix socket + flock; 锁路径放 app 数据目录。归 shell-3 接线,
//! 本机测试用内存替身, 不建真实 socket。

/// 平台锁/IPC 接缝。
pub trait InstanceBackend {
    /// 尝试拿单实例锁; 已被持有 → Err。
    fn try_acquire(&self) -> Result<(), String>;
    /// 二次实例 → 首实例的唤起通知 (IPC send)。
    fn notify_primary(&self) -> Result<(), String>;
    /// Primary 退出时释放锁。
    fn release(&self);
}

/// Secondary 收到 Primary 确认后的固定动作。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecondaryAction {
    /// 通知已送达: 请求主窗显示并聚焦, 然后本进程退出。
    ShowMainWindowThenExit,
}

/// 启动判定结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstanceLaunch {
    Primary,
    Secondary,
}

impl InstanceLaunch {
    pub fn secondary_action(&self) -> Option<SecondaryAction> {
        match self {
            InstanceLaunch::Secondary => Some(SecondaryAction::ShowMainWindowThenExit),
            InstanceLaunch::Primary => None,
        }
    }

    /// Primary 正常退出时调用; Secondary 无锁可放, 空操作。
    pub fn release<B: InstanceBackend>(&self, backend: &B) {
        if matches!(self, InstanceLaunch::Primary) {
            backend.release();
        }
    }
}

/// 启动判定: 拿锁成功 → Primary; 失败 → 通知 Primary (失败上抛, 调用方决定重试/报错)。
pub fn launch_instance<B: InstanceBackend>(backend: &B) -> Result<InstanceLaunch, String> {
    match backend.try_acquire() {
        Ok(()) => Ok(InstanceLaunch::Primary),
        Err(_) => {
            backend.notify_primary()?;
            Ok(InstanceLaunch::Secondary)
        }
    }
}