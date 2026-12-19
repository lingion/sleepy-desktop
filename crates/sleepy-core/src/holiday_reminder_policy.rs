//! 节假日提醒五规则纯函数 (util/HolidayReminderPolicy.kt:7-64 逐字移植, 基线 b356e2349)。
//!
//! 真源迁移注记: desktop-1 首落 sleepy-app desktop/reminder_holiday.rs 并审查通过,
//! core-5 以该文件为真源原样迁入本模块(禁凭基线重写第二份); desktop 侧改薄转发。
//! 分类优先级 (classify :58-63):
//! 补班日 > 有映射的法定假 > 无映射法定假 > 普通周末 (六/日) > 平日。
//! rules 总开关关 → 只分类不拦截 (:34-36); 数据不可用 → DataUnavailable 放行 (:37-39)。

use crate::prefs::holiday::HolidayTransferEntry;
use chrono::{Datelike, NaiveDate};
use std::collections::BTreeSet;

/// HolidayReminderPolicy.Category (:8-15)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Category {
    NormalWeekday,
    PublicHoliday,
    TransferHoliday,
    MakeupWorkday,
    OrdinaryWeekend,
    DataUnavailable,
}

/// HolidayReminderPolicy.Result (:17-20)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HolidayPolicyResult {
    pub category: Category,
    pub allow_reminder: bool,
}

/// decide 十入参 (:22-33) 的结构化形态。
#[derive(Debug, Clone)]
pub struct HolidayPolicyInput {
    pub date: NaiveDate,
    pub public_holidays: BTreeSet<NaiveDate>,
    pub transfer_workdays: BTreeSet<NaiveDate>,
    pub transfers: Vec<HolidayTransferEntry>,
    pub rules_enabled: bool,
    pub public_holiday_reminder: bool,
    pub transfer_holiday_reminder: bool,
    pub makeup_workday_reminder: bool,
    pub ordinary_weekend_reminder: bool,
    pub data_available: bool,
}

/// HolidayReminderPolicy.decide (:22-51) 逐分支。
pub fn decide(input: &HolidayPolicyInput) -> HolidayPolicyResult {
    if !input.rules_enabled {
        return HolidayPolicyResult {
            category: classify(
                input.date,
                &input.public_holidays,
                &input.transfer_workdays,
                &input.transfers,
            ),
            allow_reminder: true,
        };
    }
    if !input.data_available {
        return HolidayPolicyResult {
            category: Category::DataUnavailable,
            allow_reminder: true,
        };
    }
    let category = classify(
        input.date,
        &input.public_holidays,
        &input.transfer_workdays,
        &input.transfers,
    );
    let allow_reminder = match category {
        Category::NormalWeekday => true,
        Category::PublicHoliday => input.public_holiday_reminder,
        Category::TransferHoliday => input.transfer_holiday_reminder,
        Category::MakeupWorkday => input.makeup_workday_reminder,
        Category::OrdinaryWeekend => input.ordinary_weekend_reminder,
        Category::DataUnavailable => true,
    };
    HolidayPolicyResult {
        category,
        allow_reminder,
    }
}

/// classify (:53-64): when 分支顺序即优先级, 不可换序。
fn classify(
    date: NaiveDate,
    public_holidays: &BTreeSet<NaiveDate>,
    transfer_workdays: &BTreeSet<NaiveDate>,
    transfers: &[HolidayTransferEntry],
) -> Category {
    if transfer_workdays.contains(&date) {
        Category::MakeupWorkday
    } else if public_holidays.contains(&date) && transfers.iter().any(|t| t.source_date == date) {
        Category::TransferHoliday
    } else if public_holidays.contains(&date) {
        Category::PublicHoliday
    } else if date.weekday().number_from_monday() >= 6 {
        Category::OrdinaryWeekend
    } else {
        Category::NormalWeekday
    }
}
