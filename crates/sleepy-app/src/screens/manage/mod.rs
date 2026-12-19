//! 管理页家族纯逻辑层(screens-3 批): 全部课表 / 课程列表 / 课表编辑 / 作息表列表与编辑。
//! 真源: task-screens-3-brief.md; 行号证据一律冻结基线 b356e2349 blob。
//!
//! 上游单点(禁改禁复制):
//! - 复制清 jwSchoolSourceJson/verified 与撞名顺延走 sleepy_jw::pipeline(import_policy / preview::duplicate_table);
//! - Kotlin trim/isBlank/toIntOrNull/正则全串匹配走 sleepy_core::format 与 wakeup::compat::grammar;
//! - 节次行/校验/预览/手动编辑器生命周期/删除事务走 sleepy_core::time_table / period_deletion;
//! - 智慧节次推导走 sleepy_jw::pipeline::smart_config。
//!
//! 移植边界:
//! - Compose 渲染、对话框几何、协程/Flow 容器不移植; 协程状态机折算为同步状态机并锁调用序。
//! - core-6 UndoManager 未落地: 撤回只保留参数/接缝, 本层不实现撤回栈。

pub mod courses;
pub mod edit_table;
pub mod periods;
pub mod tables;
