//! 上课免打扰运行时 (对位 `ClassDndScheduler` 边界计算部分,
//! widget/notification/ClassDndScheduler.kt, 基线 b356e2349; 不含系统
//! `setInterruptionFilter` 调用 — 该部分按 `plan_REMINDER_RUNTIME.md` 三节
//! 平台差异结论, 桌面不做, 只抑制自身通知)。
//!
//! 纯边界函数 (`is_currently_in_class`/`next_boundaries`/`course_interval`/
//! `build_dnd_intervals`, 见 `desktop::dnd`) 与门控 (`suppress_notification`,
//! 见 `desktop::notify`) 均已逐字对位且单测覆盖; 本文件只补上"拿到生产
//! `Clock` + `CoursesSource` 后, 怎么把多张启用提醒的课表的区间合并、再问
//! 宿主当前是否应该抑制通知"这一层运行时胶水 (计划批次 4), 不重复实现
//! 任何纯逻辑, 不接 main.rs。

use chrono::NaiveDateTime;

use crate::desktop::dnd::build_dnd_intervals;
use crate::desktop::notify::suppress_notification;
use crate::desktop::reminder::{Clock, CoursesSource};

/// 合并 `source.reminder_tables()` 中每张表各自的上课区间 (对位
/// `ClassDndScheduler` 对多课表场景逐表 `buildIntervals` 再合并判定的用法;
/// 安卓源码本身按表分别排闹钟, 桌面在抑制判定这一层直接合并, 因为
/// `suppress_notification` 只关心"此刻是否在任一课表的任一课程区间内",
/// 结果与逐表判定取或等价, 且少一层重复遍历)。
pub fn current_dnd_intervals<C: Clock, S: CoursesSource>(
    clock: &C,
    source: &S,
) -> Vec<(NaiveDateTime, NaiveDateTime)> {
    source
        .reminder_tables()
        .iter()
        .flat_map(|table| build_dnd_intervals(clock, source, table))
        .collect()
}

/// tick 驱动器判断"此刻是否应该抑制桌面自身通知"的辅助函数 (对位
/// `desktop::notify::suppress_notification`, 本函数只负责先取当前区间
/// 再调用它, 省得每个调用点重复 `current_dnd_intervals` + `clock.now_local()`
/// 两步)。`class_dnd_enabled` 对位 `AppPrefs::is_class_dnd_enabled`, 由
/// 调用方传入 (本文件不持有 prefs, 避免与 `ProductionBeforeClassEnv`/
/// `ProductionCoursesSource` 产生第二条读取路径)。
pub fn should_suppress_now<C: Clock, S: CoursesSource>(
    clock: &C,
    source: &S,
    class_dnd_enabled: bool,
) -> bool {
    let intervals = current_dnd_intervals(clock, source);
    suppress_notification(class_dnd_enabled, &intervals, clock.now_local())
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{NaiveDate, NaiveTime, TimeZone, Utc};
    use sleepy_core::model::{Course, TimeTable};

    const FIXED_TODAY: (i32, u32, u32) = (2026, 10, 7); // 星期三

    fn today() -> NaiveDate {
        NaiveDate::from_ymd_opt(FIXED_TODAY.0, FIXED_TODAY.1, FIXED_TODAY.2).unwrap()
    }

    #[derive(Clone, Copy)]
    struct FixedClock {
        now: NaiveTime,
    }

    impl Clock for FixedClock {
        fn now_epoch_ms(&self) -> i64 {
            Utc.from_utc_datetime(&today().and_time(self.now))
                .timestamp_millis()
        }
        fn today(&self) -> NaiveDate {
            today()
        }
        fn now_local(&self) -> NaiveDateTime {
            today().and_time(self.now)
        }
    }

    fn table(id: i64) -> TimeTable {
        TimeTable {
            id,
            name: format!("t{id}"),
            start_date: "2026-09-01".to_string(),
            max_week: 20,
            reminder_enabled: true,
            time_json: "[]".to_string(),
            ..TimeTable::default()
        }
    }

    fn own_time_course(table_id: i64, day: i32, start: &str, end: &str) -> Course {
        Course {
            id: 1,
            group_id: "g".into(),
            table_id,
            course_name: "c".into(),
            day,
            start_node: 1,
            step: 1,
            start_week: 1,
            end_week: 20,
            own_time: true,
            start_time: start.into(),
            end_time: end.into(),
            ..Course::default()
        }
    }

    /// 两张表各自一门课, day 对位今天 (周三=3)。
    struct TwoTableSource {
        a: Vec<Course>,
        b: Vec<Course>,
    }

    impl CoursesSource for TwoTableSource {
        fn reminder_tables(&self) -> Vec<TimeTable> {
            vec![table(1), table(2)]
        }
        fn courses_for_day(&self, table_id: i64, day_of_week: i32) -> Vec<Course> {
            if day_of_week != 3 {
                return Vec::new();
            }
            match table_id {
                1 => self.a.clone(),
                2 => self.b.clone(),
                _ => Vec::new(),
            }
        }
        fn all_course_ids(&self) -> Vec<i64> {
            Vec::new()
        }
        fn course_date_for_date(&self, _table_id: i64, date: NaiveDate) -> Option<NaiveDate> {
            Some(date)
        }
        fn allows_reminder(&self, _table_id: i64, _date: NaiveDate) -> bool {
            true
        }
    }

    #[test]
    fn merges_intervals_from_every_reminder_table() {
        let source = TwoTableSource {
            a: vec![own_time_course(1, 3, "08:00", "09:40")],
            b: vec![own_time_course(2, 3, "10:00", "11:40")],
        };
        let clock = FixedClock {
            now: NaiveTime::from_hms_opt(7, 0, 0).unwrap(),
        };
        let intervals = current_dnd_intervals(&clock, &source);
        assert_eq!(intervals.len(), 2);
        assert!(intervals.contains(&(
            today().and_hms_opt(8, 0, 0).unwrap(),
            today().and_hms_opt(9, 40, 0).unwrap(),
        )));
        assert!(intervals.contains(&(
            today().and_hms_opt(10, 0, 0).unwrap(),
            today().and_hms_opt(11, 40, 0).unwrap(),
        )));
    }

    #[test]
    fn suppresses_only_when_enabled_and_in_class() {
        let source = TwoTableSource {
            a: vec![own_time_course(1, 3, "08:00", "09:40")],
            b: vec![],
        };
        let during = FixedClock {
            now: NaiveTime::from_hms_opt(8, 30, 0).unwrap(),
        };
        let before = FixedClock {
            now: NaiveTime::from_hms_opt(7, 0, 0).unwrap(),
        };

        assert!(should_suppress_now(&during, &source, true));
        assert!(!should_suppress_now(&during, &source, false));
        assert!(!should_suppress_now(&before, &source, true));
    }
}
