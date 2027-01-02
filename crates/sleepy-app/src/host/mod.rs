//! shell-3 宿主接线层: AppPrefs 消费/时钟原点/窗口矩形判定/会话态作用域/
//! Dock 实测遮挡注入。纯逻辑决策可测; 真实平台行为归 CI (本机禁 GUI/GPU)。

pub mod back_input;
pub mod backup_chain;
pub mod boot_clock;
pub mod dock_inset;
pub mod external_open;
pub mod file_drop;
pub mod float_gestures;
pub mod float_runtime;
pub mod float_shell;
pub mod holiday_cache;
pub mod holiday_fetch_pipeline;
pub mod holiday_network;
pub mod holiday_reminder_adapter;
pub mod instance_wiring;
pub mod jw_capture_dispatch;
pub mod jw_fetch;
pub mod jw_fetch_runtime;
pub mod jw_fetch_session;
pub mod jw_frame_host;
pub mod jw_wisedu;
pub mod prefs_bridge;
pub mod repo;
pub mod schedule_pipeline;
pub mod session;
pub mod update_notice;
pub mod window;
pub mod wiring;
