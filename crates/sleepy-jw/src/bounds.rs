//! Shared allocation guard for explicit coordinates, not a school's timetable
//! limit. Kotlin parity: JwExplicitScheduleBounds.kt (b356e2349).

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

pub fn explicit_schedule_pair(group: i32) -> Option<(i32, i32)> {
    if !(1..=EXPLICIT_SCHEDULE_RESOURCE_BOUND / 2).contains(&group) {
        return None;
    }
    Some((group * 2 - 1, group * 2))
}
