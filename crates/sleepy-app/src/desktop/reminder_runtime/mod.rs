//! 提醒运行时生产接线子模块 (plan_REMINDER_RUNTIME.md 批次拆分)。
//! 本模块只收纳生产端口实现与其单元测试; 不驱动 tick、不接 main.rs
//! (对位计划批次 1-7 的"是否改 main.rs: 否")。

pub mod alarm_port;
pub mod courses_source;
pub mod dispatch;
pub mod dnd_runtime;
pub mod facade;
pub mod host;
pub mod persistence;
pub mod scheduler_loop;
