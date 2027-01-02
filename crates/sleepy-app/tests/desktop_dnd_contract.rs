//! desktop-1 上课免打扰边界契约 (ClassDndSchedulerTest.kt 逐条移植)。
//! 桌面对位差异: 安卓切系统勿扰 (需通知策略权限), 桌面只做「上课时段内抑制通知」
//! 纯逻辑, 平台 DND API 不接 (DESIGN 桌面集成节)。

use chrono::{NaiveDate, NaiveDateTime, NaiveTime};
use sleepy_app::desktop::dnd::{
    course_interval, is_currently_in_class, next_boundaries, DndBoundaries,
};
use sleepy_core::model::Course;
use sleepy_core::time_table::NodeTime;

fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 10, 7).unwrap()
}

fn dt(h: u32, m: u32) -> NaiveDateTime {
    today().and_hms_opt(h, m, 0).unwrap()
}

fn interval(start: &str, end: &str) -> (NaiveDateTime, NaiveDateTime) {
    let s = NaiveTime::parse_from_str(start, "%H:%M").unwrap();
    let e = NaiveTime::parse_from_str(end, "%H:%M").unwrap();
    (today().and_time(s), today().and_time(e))
}

fn nodes(spec: &[(i32, &str, &str)]) -> Vec<NodeTime> {
    spec.iter()
        .map(|(node, start, end)| NodeTime {
            node: *node,
            start: NaiveTime::parse_from_str(start, "%H:%M").unwrap(),
            end: NaiveTime::parse_from_str(end, "%H:%M").unwrap(),
        })
        .collect()
}

fn own_course(start: &str, end: &str) -> Course {
    Course {
        id: 1,
        group_id: "g".into(),
        table_id: 1,
        course_name: "c".into(),
        day: 3,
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

// ==================== isCurrentlyInClass ====================

#[test]
fn interval_includes_start_and_excludes_end() {
    let iv = vec![interval("08:00", "09:40")];
    assert!(is_currently_in_class(&iv, dt(8, 0)));
    assert!(is_currently_in_class(&iv, dt(9, 39)));
    assert!(!is_currently_in_class(&iv, dt(9, 40)));
    assert!(!is_currently_in_class(&iv, dt(7, 59)));
}

#[test]
fn empty_intervals_are_never_in_class() {
    assert!(!is_currently_in_class(&[], dt(12, 0)));
}

// ==================== nextBoundaries ====================

#[test]
fn only_strictly_future_boundaries_are_kept() {
    let iv = vec![
        interval("08:00", "09:40"),
        (
            today().and_hms_opt(14, 0, 0).unwrap() + chrono::Duration::days(1),
            today().and_hms_opt(15, 40, 0).unwrap() + chrono::Duration::days(1),
        ),
    ];
    let b = next_boundaries(&iv, dt(12, 0));
    assert_eq!(
        Some(today().and_hms_opt(14, 0, 0).unwrap() + chrono::Duration::days(1)),
        b.next_start
    );
    assert_eq!(
        Some(today().and_hms_opt(15, 40, 0).unwrap() + chrono::Duration::days(1)),
        b.next_end
    );
}

#[test]
fn no_future_boundaries_yields_double_none() {
    let b = next_boundaries(&[interval("08:00", "09:40")], dt(12, 0));
    assert_eq!(
        DndBoundaries {
            next_start: None,
            next_end: None
        },
        b
    );
}

#[test]
fn multiple_courses_take_the_earliest_future_each() {
    let iv = vec![
        interval("10:00", "11:40"),
        interval("09:00", "09:40"),
        interval("13:00", "14:40"),
    ];
    let b = next_boundaries(&iv, dt(8, 0));
    assert_eq!(Some(dt(9, 0)), b.next_start);
    assert_eq!(Some(dt(9, 40)), b.next_end);
}

// ==================== courseInterval ====================

#[test]
fn own_time_course_uses_custom_times_directly() {
    let iv = course_interval(
        today(),
        &own_course("09:30", "11:00"),
        &nodes(&[(1, "08:00", "08:45")]),
    );
    assert_eq!(Some((dt(9, 30), dt(11, 0))), iv);
}

#[test]
fn node_course_maps_to_start_node_and_end_node_by_step() {
    let nodes = nodes(&[(1, "08:00", "08:45"), (2, "08:55", "09:40")]);
    let mut c = own_course("", "");
    c.own_time = false;
    c.step = 2;
    let iv = course_interval(today(), &c, &nodes);
    assert_eq!(Some((dt(8, 0), dt(9, 40))), iv);
}

#[test]
fn broken_own_time_is_skipped() {
    assert_eq!(
        None,
        course_interval(today(), &own_course("25:00", "11:00"), &[])
    );
    assert_eq!(
        None,
        course_interval(today(), &own_course("09:00", "99:99"), &[])
    );
}

#[test]
fn missing_node_table_is_skipped() {
    let mut c = own_course("", "");
    c.own_time = false;
    c.start_node = 9;
    assert_eq!(
        None,
        course_interval(today(), &c, &nodes(&[(1, "08:00", "08:45")]))
    );
}

#[test]
fn end_not_after_start_is_skipped() {
    assert_eq!(
        None,
        course_interval(today(), &own_course("10:00", "10:00"), &[])
    );
    assert_eq!(
        None,
        course_interval(today(), &own_course("10:00", "09:00"), &[])
    );
}

// ==================== Fix round 1 F1: split+toIntOrNull 第三段忽略 (JDK oracle 实证) ====================

#[test]
fn own_time_with_seconds_third_segment_is_ignored() {
    // ClassDndScheduler.kt:101-105 split 后只取前两段, "09:30:15" 安卓正常成区间。
    let iv = course_interval(today(), &own_course("09:30:15", "11:00:59"), &[]);
    assert_eq!(Some((dt(9, 30), dt(11, 0))), iv);
}

// ==================== Fix round 1 M2: isNotBlank 是 Kotlin 口径, 不是 Rust trim ====================

#[test]
fn nel_only_own_start_is_non_blank_and_skips_course() {
    // JDK oracle: isBlank(U+0085)=false → 用自定义原串 → parse 失败 → None, 不回退节次。
    // Rust trim 误剥 NEL → 曾错误回退节次成区间。
    let c = own_course("\u{0085}", "11:00");
    assert_eq!(
        None,
        course_interval(today(), &c, &nodes(&[(1, "08:00", "08:45")]))
    );
}

#[test]
fn figure_space_only_own_start_is_blank_and_falls_back_to_nodes() {
    // JDK oracle: isBlank(U+2007)=true (isSpaceChar 系) → 回退节次。
    // Rust trim 不剥 U+2007 → 曾误判非空白走自定义 parse 失败跳课。
    let c = own_course("\u{2007}", "11:00");
    assert_eq!(
        Some((dt(8, 0), dt(11, 0))),
        course_interval(today(), &c, &nodes(&[(1, "08:00", "08:45")]))
    );
}

// ==================== build intervals (DND plan) ====================

#[test]
fn dnd_intervals_enumerate_seven_days_and_skip_holiday_days() {
    use sleepy_app::desktop::dnd::build_dnd_intervals;
    use sleepy_app::desktop::reminder::{Clock, CoursesSource};
    use sleepy_core::model::TimeTable;
    struct Fixed;
    impl Clock for Fixed {
        fn now_epoch_ms(&self) -> i64 {
            0
        }
        fn today(&self) -> NaiveDate {
            today()
        }
    }
    struct Src {
        holidays: Vec<NaiveDate>,
        courses: Vec<Course>,
    }
    impl CoursesSource for Src {
        fn reminder_tables(&self) -> Vec<TimeTable> {
            Vec::new()
        }
        fn courses_for_day(&self, _t: i64, d: i32) -> Vec<Course> {
            if d == 3 {
                self.courses.clone()
            } else {
                Vec::new()
            }
        }
        fn all_course_ids(&self) -> Vec<i64> {
            Vec::new()
        }
        fn course_date_for_date(&self, _t: i64, d: NaiveDate) -> Option<NaiveDate> {
            Some(d)
        }
        fn allows_reminder(&self, _t: i64, d: NaiveDate) -> bool {
            !self.holidays.contains(&d)
        }
    }
    // 今日 (周三) 09:00-10:00 一门 ownTime 课; 下周三也在窗口外 (窗口 7 天含今天)。
    let src = Src {
        holidays: vec![],
        courses: vec![own_course("09:00", "10:00")],
    };
    let tbl = TimeTable {
        id: 1,
        ..TimeTable::default()
    };
    let iv = build_dnd_intervals(&Fixed, &src, &tbl);
    assert_eq!(vec![(dt(9, 0), dt(10, 0))], iv);
    // 今日被节假日策略豁免 → 零区间。
    let src_off = Src {
        holidays: vec![today()],
        courses: vec![own_course("09:00", "10:00")],
    };
    assert!(build_dnd_intervals(&Fixed, &src_off, &tbl).is_empty());
}
