//! 节假日提醒五规则纯函数 — core-5 已把真源迁入
//! sleepy_core::holiday_reminder_policy(以本文件首落版为迁移源原样搬移,
//! desktop-1 审查通过版逐字保留)。本模块只薄转发 core 公共 API, 禁第二份实现;
//! 契约锁 tests/holiday_policy_single_source.rs 以函数指针相等证明单点。

pub use sleepy_core::holiday_reminder_policy::{
    decide, Category, HolidayPolicyInput, HolidayPolicyResult,
};
