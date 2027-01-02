//! desktop-1 桌面集成纯逻辑层 (docs/DESIGN.md:139-141 桌面集成节)。
//! 提醒调度对位安卓 AlarmManager 语义 (CourseNotificationScheduler.kt, 基线 b356e2349);
//! 托盘/自启/单实例/窗口记忆为桌面新增能力。平台壳 (notify-rust/tray-icon/
//! auto-launch 实际调用) 全部抽 trait, 测试注入替身; 真实平台行为归 CI 冒烟。
//! 本机 (Hackintosh GuC 固件缺陷) 禁跑 GUI/真托盘/真通知, 本模块零平台调用。

pub mod agenda;
pub mod autostart;
pub mod dnd;
pub mod file_assoc;
pub mod file_picker;
pub mod import_seam;
pub mod notify;
pub mod platform;
pub mod reminder;
pub mod reminder_holiday;
pub mod reminder_runtime;
pub mod single_instance;
pub mod tray;
pub mod tray_labels;
pub mod wakeup_client;
pub mod window_memory;
