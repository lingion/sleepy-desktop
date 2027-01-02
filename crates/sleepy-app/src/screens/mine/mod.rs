//! 我的页 + 设置全家族纯逻辑层 (screens-4 批)。
//! 真源: task-screens-4-brief.md; 行号证据一律冻结基线 b356e2349 blob。
//!
//! 上游单点(禁改禁复制):
//! - 93 键偏好走 sleepy_core::prefs (core-2), 节假日五键+谓词走 prefs::holiday / holiday_reminder_policy (core-5);
//! - Kotlin trim/isBlank/toIntOrNull/正则全串匹配走 sleepy_core::format 与 wakeup::compat::grammar;
//! - 提醒调度契约走本 crate desktop::reminder (desktop-1), 本层只消费其决策不重写;
//! - core-6 备份守卫在飞: backup_form 以显式参数注入守卫常量, 接缝归属见该文件模块注释。
//!
//! 移植边界: Compose 渲染、对话框几何、协程/Flow 容器不移植;
//! 协程状态机折算为同步状态机并锁调用序 (与 screens-3 同约定)。

pub mod about;
pub mod backup_form;
pub mod backup_host;
pub mod model;
pub mod settings;
pub mod update;
