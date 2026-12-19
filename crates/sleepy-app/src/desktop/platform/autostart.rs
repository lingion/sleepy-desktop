//! 交付 7③: AutostartBackend 接 auto-launch 0.6.1。
//! 构造只存字段 (AutoLaunchBuilder 各平台默认模式: Windows CurrentUser
//! HKCU Run / Linux XDG autostart / macOS LaunchAgent); enable/disable/
//! is_enabled 才触平台, 真实注册表/桌面文件行为归 CI 冒烟, 本机禁真实写入。

use crate::desktop::autostart::AutostartBackend;

/// auto-launch 后端。new 构造零平台写入。
pub struct AutoLaunchBackend {
    launcher: auto_launch::AutoLaunch,
}

impl AutoLaunchBackend {
    pub fn new(app_name: &str, app_path: &str) -> Result<Self, String> {
        let mut builder = auto_launch::AutoLaunchBuilder::new();
        builder.set_app_name(app_name).set_app_path(app_path);
        #[cfg(target_os = "windows")]
        builder.set_windows_enable_mode(auto_launch::WindowsEnableMode::CurrentUser);
        #[cfg(target_os = "linux")]
        builder.set_linux_launch_mode(auto_launch::LinuxLaunchMode::XdgAutostart);
        #[cfg(target_os = "macos")]
        builder.set_macos_launch_mode(auto_launch::MacOSLaunchMode::LaunchAgent);
        let launcher = builder.build().map_err(|e| e.to_string())?;
        Ok(Self { launcher })
    }
}

impl AutostartBackend for AutoLaunchBackend {
    fn is_enabled(&self) -> Result<bool, String> {
        self.launcher.is_enabled().map_err(|e| e.to_string())
    }

    fn enable(&self) -> Result<(), String> {
        self.launcher.enable().map_err(|e| e.to_string())
    }

    fn disable(&self) -> Result<(), String> {
        self.launcher.disable().map_err(|e| e.to_string())
    }
}
