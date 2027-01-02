//! 设置全家族行模型 (screens-4 批)。
//! layout: SettingsLayout/SettingsCards token 与决策纯函数;
//! 其余子模块按屏拆: general / display / reminder / holiday / widget / appearance。
//! 行序不变量由 tests/screens_mine_settings_* 锁顺序本身。

pub mod appearance;
pub mod display;
pub mod general;
pub mod holiday;
pub mod holiday_date_management;
pub mod holiday_edit_dialog;
pub mod holiday_maintenance;
pub mod holiday_transfer_card;
pub mod layout;
pub mod reminder;
pub mod table_reminder;
pub mod widget;
