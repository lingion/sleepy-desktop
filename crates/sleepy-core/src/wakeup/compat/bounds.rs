//! JwExplicitScheduleBounds.kt(b356e2349)对位 — 显式坐标的共享资源闸,
//! 不是学校作息上限。对位 sleepy-jw/src/bounds.rs(jw-0 已搬副本, 本批独立持有,
//! core 不依赖 jw)。

pub const EXPLICIT_SCHEDULE_RESOURCE_BOUND: i32 = 366;

pub fn explicit_schedule_end(first: i32, length: i32) -> Option<i32> {
    if !(1..=EXPLICIT_SCHEDULE_RESOURCE_BOUND).contains(&first)
        || !(1..=EXPLICIT_SCHEDULE_RESOURCE_BOUND).contains(&length)
    {
        return None;
    }
    if first > EXPLICIT_SCHEDULE_RESOURCE_BOUND - length + 1 {
        return None;
    }
    Some(first + length - 1)
}

#[allow(dead_code)]
pub fn explicit_schedule_pair(group: i32) -> Option<(i32, i32)> {
    if !(1..=EXPLICIT_SCHEDULE_RESOURCE_BOUND / 2).contains(&group) {
        return None;
    }
    Some((group * 2 - 1, group * 2))
}
