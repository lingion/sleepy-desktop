//! 五规则策略唯一真源锁: desktop/reminder_holiday 必须是 core 公共 API 的
//! 薄转发, 函数指针相等证明没有第二份实现(core-5 迁移契约)。

#[test]
fn desktop_policy_decide_is_core_function_not_a_second_implementation() {
    let app_fn: fn(
        &sleepy_app::desktop::reminder_holiday::HolidayPolicyInput,
    ) -> sleepy_app::desktop::reminder_holiday::HolidayPolicyResult =
        sleepy_app::desktop::reminder_holiday::decide;
    let core_fn: fn(
        &sleepy_core::holiday_reminder_policy::HolidayPolicyInput,
    ) -> sleepy_core::holiday_reminder_policy::HolidayPolicyResult =
        sleepy_core::holiday_reminder_policy::decide;
    assert!(std::ptr::eq(app_fn as *const (), core_fn as *const ()));
}
