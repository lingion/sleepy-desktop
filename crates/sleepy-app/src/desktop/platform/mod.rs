//! desktop 平台壳 (shell-3 交付 7): desktop-1 报告§八 trait+TODO 接缝落点。
//! ①生产 Clock 覆写 now_local/today/epoch_ms_of 为本地时区 (trait 默认按
//! UTC 反推仅供假时钟; 漏覆写三路提醒偏时区且编译测试拦不住 — 契约锁见
//! tests/host_platform_clock.rs)。
//! ②AlarmPort 真实定时器 (线程 sleep-until, 同码原地覆盖语义同 Fake)。
//! ③NotificationSink 接 notify-rust、tray 接 tray-icon、AutostartBackend
//! 接 auto-launch、InstanceBackend 接真实锁。
//! 真实平台行为归 CI 冒烟; 本机只编译验证+决策纯函数测试, 禁真通知/真托盘。
//! 数据目录修复: data_dir 解析库、偏好与 WebDAV 文档的落盘根目录
//! (每用户本地数据目录下的应用子目录, 不依赖工作目录; 契约锁见
//! tests/host_platform_data_dir.rs)。

pub mod alarm;
pub mod autostart;
pub mod clock;
pub mod data_dir;
pub mod instance;
pub mod notify;
pub mod tray;
