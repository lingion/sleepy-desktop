//! 自启同步 (auto-launch 0.6.1 封装, DESIGN.md:141 桌面新增能力)。
//! 平台注册表 (Windows HKCU Run) / 桌面文件 (Linux ~/.config/autostart) 抽 trait;
//! TODO(平台壳/CI): AutoLaunchBackend 真实实现用 auto_launch::AutoLaunch::new(app_name, exe_path),
//! 归 shell-3 接线; 本机禁真实注册表写入, 测试全 Fake。

/// 平台后端接缝。Err 携带可诊断消息 (权限/路径), 不吞错。
pub trait AutostartBackend {
    fn is_enabled(&self) -> Result<bool, String>;
    fn enable(&self) -> Result<(), String>;
    fn disable(&self) -> Result<(), String>;
}

/// 同步结果: 幂等 — 已达目标态不再触碰平台。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutostartOutcome {
    Enabled,
    Disabled,
    AlreadyEnabled,
    AlreadyDisabled,
}

/// 期望态 → 平台态同步。读失败原样上抛 (不静默改写)。
pub fn sync_autostart<B: AutostartBackend>(
    backend: &B,
    want_enabled: bool,
) -> Result<AutostartOutcome, String> {
    let current = backend.is_enabled()?;
    match (want_enabled, current) {
        (true, true) => Ok(AutostartOutcome::AlreadyEnabled),
        (false, false) => Ok(AutostartOutcome::AlreadyDisabled),
        (true, false) => {
            backend.enable()?;
            Ok(AutostartOutcome::Enabled)
        }
        (false, true) => {
            backend.disable()?;
            Ok(AutostartOutcome::Disabled)
        }
    }
}
