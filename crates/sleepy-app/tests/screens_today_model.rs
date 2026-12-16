//! screens-2 model: TodayScreen.kt / SchedulePresentationCache.kt(buildToday :81-95) /
//! WeekDisplayResolver.kt 展示日期段 / CourseEntity.nodeString/shortNodeString /
//! DateUtils.localizedDay 纯逻辑直译(冻结基线 b356e2349)。
//!
//! 上游已合入公共单点(禁改): widgets::week_display::{resolve, find_nearest_busy_days,
//! courses_for_date} / screens::schedule::conflict::week_lane_rows /
//! core::time_table::{effective_course_time, course_time_string} /
//! core::wakeup::compat::grammar::kotlin_trim。
//! 时钟一律注入 desktop::reminder::Clock; 测试用假时钟, 纯内存。

use chrono::{NaiveDate, NaiveDateTime};
use sleepy_app::desktop::reminder::{Clock, SemesterStatus};
use sleepy_app::screens::today::model::*;
use sleepy_app::widgets::models::WeekDisplayStatus;
use sleepy_app::widgets::week_display::{find_nearest_busy_days, resolve, NearestBusyDayTrigger};
use sleepy_core::model::{Course, TimeTable};
use sleepy_core::prefs::holiday::HolidayTransferEntry;
use sleepy_core::time_table::DEFAULT_TIME_JSON;

const START: &str = "2026-11-02"; // 周一

fn monday() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 11, 2).unwrap()
}

fn at(hour: u32, minute: u32) -> NaiveDateTime {
    monday().and_hms_opt(hour, minute, 0).unwrap()
}

fn date(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap()
}

fn c(id: i64, day: i32, start_node: i32, step: i32) -> Course {
    Course {
        id,
        group_id: format!("g{id}"),
        table_id: 1,
        course_name: format!("课{id}"),
        day,
        start_node,
        step,
        start_week: 1,
        end_week: 20,
        color: "#FF6750A4".into(),
        ..Course::default()
    }
}

fn own(id: i64, day: i32, start: &str, end: &str) -> Course {
    Course {
        own_time: true,
        start_time: start.into(),
        end_time: end.into(),
        ..c(id, day, 1, 1)
    }
}

fn table() -> TimeTable {
    TimeTable {
        id: 1,
        name: "Term".into(),
        start_date: START.into(),
        ..TimeTable::default()
    }
}

struct FakeClock(NaiveDateTime);

impl Clock for FakeClock {
    fn now_epoch_ms(&self) -> i64 {
        0
    }
    fn today(&self) -> NaiveDate {
        self.0.date()
    }
    fn now_local(&self) -> NaiveDateTime {
        self.0
    }
}

fn input(courses: Vec<Course>) -> TodayInput {
    TodayInput {
        today: monday(),
        current_table: Some(table()),
        current_week: 1,
        courses,
        transfers: vec![],
        time_json: Some(DEFAULT_TIME_JSON.into()),
        week_display: None,
        show_today_override: false,
        trigger: NearestBusyDayTrigger::AfterClasses,
    }
}

fn vm(input: &TodayInput) -> TodayViewModel {
    build_today_view_model(input)
}

// ===== buildToday(SchedulePresentationCache.kt:81-95) 筛选/排序/分组 =====

#[test]
fn filters_courses_to_requested_date_and_sorts_by_start_node() {
    let model = vm(&input(vec![c(3, 1, 5, 1), c(1, 1, 1, 2), c(2, 2, 1, 1)]));
    assert_eq!(
        vec![1, 3],
        model.courses.iter().map(|c| c.id).collect::<Vec<_>>()
    );
    assert_eq!(monday(), model.display_date);
    assert_eq!(2, model.courses.len());
}

#[test]
fn groups_by_group_id_preserving_first_seen_key_order() {
    // Kotlin groupBy = LinkedHashMap: 键序 = 首见序(顺序类锁不变量本身)。
    let model = vm(&input(vec![c(1, 1, 1, 2), c(2, 1, 5, 1), {
        let mut same_group = c(3, 1, 7, 1);
        same_group.group_id = "g1".into();
        same_group
    }]));
    let keys = model.group_order.clone();
    assert_eq!(vec!["g1".to_string(), "g2".to_string()], keys);
    assert_eq!(
        vec![1, 3],
        model.groups["g1"].iter().map(|c| c.id).collect::<Vec<_>>()
    );
}

#[test]
fn no_current_table_yields_empty_even_with_courses() {
    let model = vm(&TodayInput {
        current_table: None,
        ..input(vec![c(1, 1, 1, 2)])
    });
    assert!(model.courses.is_empty());
    assert!(model.rows.is_empty());
    assert!(model.groups.is_empty());
}

#[test]
fn own_time_courses_normalized_before_lane_grouping_and_sorted_by_mapped_node() {
    // ownTime 08:55-09:40 映射到第 2 节, 应排在第 1 节课之后、第 5 节课之前。
    let model = vm(&input(vec![
        c(5, 1, 5, 1),
        own(9, 1, "08:55", "09:40"),
        c(1, 1, 1, 2),
    ]));
    assert_eq!(
        vec![1, 9, 5],
        model.courses.iter().map(|c| c.id).collect::<Vec<_>>()
    );
    assert_eq!(2, model.courses[1].start_node);
}

#[test]
fn unresolvable_time_json_still_sorts_and_groups_without_panic() {
    let model = vm(&TodayInput {
        time_json: Some("not json".into()),
        ..input(vec![own(1, 1, "08:00", "09:00")])
    });
    assert_eq!(1, model.courses.len());
    assert_eq!(1, model.rows.len());
}

// ===== 调休/单次课(transferAndFixedDateKeepTheirExistingSemantics 基线 :44-55) =====

#[test]
fn transfer_moves_monday_courses_to_saturday_and_fixed_date_appends() {
    let saturday = monday() + chrono::Duration::days(5);
    let fixed = Course {
        id: 2,
        group_id: "fixed".into(),
        fixed_date: Some(saturday.to_string()),
        ..c(2, 6, 1, 1)
    };
    let transfers = vec![HolidayTransferEntry {
        source_date: monday(),
        target_date: saturday,
        segment_id: "holiday".into(),
    }];
    let i = TodayInput {
        transfers,
        ..input(vec![c(1, 1, 1, 2), fixed])
    };
    assert!(vm(&TodayInput {
        today: monday(),
        ..i.clone()
    })
    .courses
    .is_empty());
    let sat = vm(&TodayInput {
        today: saturday,
        ..i
    });
    assert_eq!(
        vec![1, 2],
        sat.courses.iter().map(|c| c.id).collect::<Vec<_>>()
    );
    // 展示日 = 请求日(周六), 取课日 = sourceDate(周一) → 周次与星期按 sourceDate。
    assert_eq!(saturday, sat.display_date);
    assert_eq!(1, sat.actual_week);
    assert_eq!(1, sat.day_of_week);
}

// ===== 展示日解析(TodayScreen.kt:83-90 + WeekDisplayResolver) =====

#[test]
fn nearest_busy_day_target_used_when_status_matches_and_context_today_is_injected_today() {
    let future = monday() + chrono::Duration::days(3);
    let mut i = input(vec![c(1, 4, 1, 1)]); // 周四有课, 今天(周一)无课
    i.week_display = Some(resolve(
        START,
        20,
        at(9, 0),
        &i.courses,
        DEFAULT_TIME_JSON,
        true,
        &i.transfers,
        i.trigger,
    ));
    let model = vm(&i);
    assert_eq!(future, model.display_date);
    assert!(model.showing_nearest_busy_day);
    assert_eq!(1, model.courses.len());
}

#[test]
fn stale_context_today_is_ignored() {
    let mut i = input(vec![c(1, 4, 1, 1)]);
    let mut ctx = resolve(
        START,
        20,
        at(9, 0),
        &i.courses,
        DEFAULT_TIME_JSON,
        true,
        &[],
        i.trigger,
    );
    ctx.today = monday() - chrono::Duration::days(1); // 昨日上下文(跨日过期)
    i.week_display = Some(ctx);
    let model = vm(&i);
    assert_eq!(monday(), model.display_date);
    assert!(!model.showing_nearest_busy_day);
    assert!(model.courses.is_empty());
}

#[test]
fn disabled_nearest_switch_never_jumps() {
    let mut i = input(vec![c(1, 4, 1, 1)]);
    i.week_display = Some(resolve(
        START,
        20,
        at(9, 0),
        &i.courses,
        DEFAULT_TIME_JSON,
        false,
        &[],
        i.trigger,
    ));
    let model = vm(&i);
    assert_eq!(monday(), model.display_date);
    assert!(!model.showing_nearest_busy_day);
}

#[test]
fn show_today_override_returns_to_today_but_keeps_jump_back_available() {
    let future = monday() + chrono::Duration::days(3);
    let mut i = input(vec![c(1, 4, 1, 1)]);
    i.week_display = Some(resolve(
        START,
        20,
        at(9, 0),
        &i.courses,
        DEFAULT_TIME_JSON,
        true,
        &[],
        i.trigger,
    ));
    let model = vm(&TodayInput {
        show_today_override: true,
        ..i
    });
    assert_eq!(monday(), model.display_date);
    assert!(!model.showing_nearest_busy_day);
    assert!(model.can_jump_to_nearest_busy_day);
    assert_eq!(Some(future), model.nearest_target);
    assert!(model.courses.is_empty());
}

#[test]
fn ordinary_nearest_normal_context_has_no_jump_action() {
    let mut i = input(vec![c(1, 1, 1, 2)]);
    i.week_display = Some(resolve(
        START,
        20,
        at(8, 0),
        &i.courses,
        DEFAULT_TIME_JSON,
        true,
        &[],
        i.trigger,
    ));
    let model = vm(&i);
    assert_eq!(WeekDisplayStatus::Normal, i.week_display.unwrap().status);
    assert_eq!(None, model.nearest_target);
    assert!(!model.can_jump_to_nearest_busy_day);
}

// ===== 进行中/下一节(时刻比较: 恰好上课瞬间进行中, 恰好下课瞬间结束) =====

#[test]
fn exactly_at_start_is_ongoing_exactly_at_end_is_finished() {
    let i = input(vec![c(1, 1, 1, 2)]); // 08:00-09:40
    let model = vm(&i);
    let ongoing = ongoing_course_ids(&model, at(8, 0));
    assert_eq!(vec![1], ongoing);
    assert!(
        ongoing_course_ids(&model, at(9, 40)).is_empty(),
        "恰好下课瞬间不再进行中"
    );
    assert!(ongoing_course_ids(&model, at(7, 59)).is_empty());
}

#[test]
fn next_course_picks_earliest_upcoming_and_none_after_last() {
    let model = vm(&input(vec![c(2, 1, 5, 1), c(1, 1, 1, 2)]));
    assert_eq!(Some(1), next_course(&model, at(7, 0)).map(|c| c.id));
    assert_eq!(
        Some(2),
        next_course(&model, at(8, 30)).map(|c| c.id),
        "进行中课的下一节 = 之后最近未开始"
    );
    assert_eq!(
        None,
        next_course(&model, at(14, 0)).map(|c| c.id),
        "恰好开始瞬间 start > now 不成立, 不算下一节"
    );
    assert_eq!(None, next_course(&model, at(23, 59)).map(|c| c.id));
    assert_eq!(None, next_course(&model, at(14, 1)).map(|c| c.id));
}

#[test]
fn unresolvable_time_course_counts_remaining_but_not_ongoing_or_next() {
    // WeekDisplayResolver.courseEndMinutes null → true (剩余判定未知即未结束);
    // 进行中/下一节只认双边可解析且 start<=now<end 的课。
    let model = vm(&input(vec![c(1, 1, 99, 1)])); // 99 节不存在 → 时间不可解析
    assert!(ongoing_course_ids(&model, at(12, 0)).is_empty());
    assert_eq!(None, next_course(&model, at(12, 0)).map(|c| c.id));
}

#[test]
fn own_time_end_of_day_boundary_and_empty_courses() {
    let model = vm(&input(vec![]));
    assert!(ongoing_course_ids(&model, at(0, 0)).is_empty());
    assert_eq!(None, next_course(&model, at(0, 0)).map(|c| c.id));

    let model = vm(&input(vec![own(7, 1, "23:00", "23:59")]));
    assert_eq!(vec![7], ongoing_course_ids(&model, at(23, 30)));
    assert_eq!(
        None,
        next_course(&model, at(23, 59)).map(|c| c.id),
        "跨午夜前最后一分钟结束即无下一节"
    );
    assert!(
        ongoing_course_ids(&model, at(0, 0)).is_empty(),
        "跨午夜不延续到次日 00:00"
    );
}

#[test]
fn nearest_resolver_uses_strictly_greater_end_for_remaining() {
    // 基线 WeekDisplayResolver.kt:72: end > now 才算未结束 → 恰好下课瞬间跳转。
    let courses = vec![c(1, 1, 1, 2), c(2, 4, 1, 1)];
    let ctx = resolve(
        START,
        20,
        at(9, 40),
        &courses,
        DEFAULT_TIME_JSON,
        true,
        &[],
        NearestBusyDayTrigger::AfterClasses,
    );
    assert!(!ctx.today_has_remaining);
    assert_eq!(monday() + chrono::Duration::days(3), ctx.target_date);
    let ctx = resolve(
        START,
        20,
        at(9, 39),
        &courses,
        DEFAULT_TIME_JSON,
        true,
        &[],
        NearestBusyDayTrigger::AfterClasses,
    );
    assert!(ctx.today_has_remaining);
    assert_eq!(monday(), ctx.target_date);
}

#[test]
fn empty_day_trigger_stays_on_today_even_after_classes_end() {
    let courses = vec![c(1, 1, 1, 2), c(2, 4, 1, 1)];
    let ctx = resolve(
        START,
        20,
        at(23, 0),
        &courses,
        DEFAULT_TIME_JSON,
        true,
        &[],
        NearestBusyDayTrigger::EmptyDay,
    );
    assert!(ctx.today_has_remaining);
    assert_eq!(monday(), ctx.target_date);
}

// ===== 学期外感知(TodayScreen.kt:92-97 / 462-475 / 510-547) =====

#[test]
fn before_start_and_after_end_semester_status_propagate_to_header_and_empty_state() {
    let before = vm(&TodayInput {
        today: date(2026, 10, 26),
        ..input(vec![c(1, 1, 1, 1)])
    });
    assert_eq!(SemesterStatus::BeforeStart, before.semester_status);
    assert_eq!(EmptyState::SemesterNotStarted, empty_state(&before));
    assert_eq!("学期未开始", semester_status_label(before.semester_status));

    let after = vm(&TodayInput {
        today: date(2027, 4, 1),
        ..input(vec![c(1, 4, 1, 1)])
    });
    assert_eq!(SemesterStatus::AfterEnd, after.semester_status);
    assert_eq!(SemesterStatus::AfterEnd, after.semester_status);
    assert_eq!(EmptyState::SemesterEnded, empty_state(&after));
    assert_eq!("学期已结束", semester_status_label(after.semester_status));

    let in_range = vm(&input(vec![]));
    assert_eq!(EmptyState::NoCourseToday, empty_state(&in_range));
}

#[test]
fn semester_status_uses_course_date_when_transfer_hits() {
    // 补班日(周六) sourceDate 在学期内 → 学期内; 展示日学期外不影响判定。
    let saturday = monday() + chrono::Duration::days(5);
    let i = TodayInput {
        today: saturday,
        transfers: vec![HolidayTransferEntry {
            source_date: monday(),
            target_date: saturday,
            segment_id: "s".into(),
        }],
        ..input(vec![c(1, 1, 1, 1)])
    };
    assert_eq!(SemesterStatus::InRange, vm(&i).semester_status);
}

#[test]
fn invalid_start_date_falls_back_in_range_and_week_one() {
    let model = vm(&TodayInput {
        current_table: Some(TimeTable {
            start_date: "not-a-date".into(),
            ..table()
        }),
        ..input(vec![])
    });
    assert_eq!(SemesterStatus::InRange, model.semester_status);
    assert_eq!(1, model.actual_week);
}

// ===== 头卡文案(strings.xml 逐字) =====

#[test]
fn header_texts_match_strings_xml_byte_for_byte() {
    let model = vm(&input(vec![c(1, 1, 1, 2)]));
    let header = today_header(&model);
    assert_eq!("今天", header.title);
    assert_eq!("11月2日", header.date_text);
    assert_eq!("周一", header.day_name);
    assert_eq!("第 1 周", header.week_chip);
    assert_eq!("1 节课程", header.count_chip);
    assert_eq!("1 节课", section_action(model.courses.len()));
    // SectionHead 标题(TodayScreen.kt:150)按 zh-CN 取 values-zh-rCN/strings.xml:3(2b)。
    assert_eq!("今日课程", section_title(&model));
}

#[test]
fn nearest_busy_header_and_banner_texts() {
    let mut i = input(vec![c(1, 4, 1, 1)]);
    i.week_display = Some(resolve(
        START,
        20,
        at(9, 0),
        &i.courses,
        DEFAULT_TIME_JSON,
        true,
        &[],
        i.trigger,
    ));
    let model = vm(&i);
    let header = today_header(&model);
    assert_eq!("最近有课的一天 · 11月5日", header.title);
    assert_eq!("最近有课的一天", section_title(&model));
    assert!(header.show_back_to_today);
    assert_eq!("回到今天", BACK_TO_TODAY);

    let model = vm(&TodayInput {
        show_today_override: true,
        ..i
    });
    assert!(today_header(&model).show_jump_to_nearest);
    assert!(!today_header(&model).show_back_to_today);
}

#[test]
fn out_of_semester_week_chip_replaced_by_status() {
    let before = vm(&TodayInput {
        today: date(2026, 10, 26),
        ..input(vec![])
    });
    assert_eq!("学期未开始", today_header(&before).week_chip);
    let zero = vm(&input(vec![]));
    assert_eq!("无课", today_header(&zero).count_chip);
}

#[test]
fn localized_day_out_of_range_returns_empty() {
    assert_eq!("", localized_day(0, &DAY_NAMES));
    assert_eq!("", localized_day(8, &DAY_NAMES));
    assert_eq!("周日", localized_day(7, &DAY_NAMES));
}

#[test]
fn conflict_banner_template_byte_for_byte() {
    assert_eq!(
        "作息表需要检查：第 3 节缺失。请到作息表编辑页修正，原始时间未被自动更改。",
        period_conflict_banner("第 3 节缺失")
    );
}

// ===== 卡片字段组装(TodayCourseCard :577-635) =====

#[test]
fn card_own_time_uses_raw_start_end_and_meta_join() {
    let course = Course {
        teacher: "张三".into(),
        room: "21B4115中".into(),
        ..own(1, 1, "8:00", "9:35")
    };
    let card = course_card(&course, Some(DEFAULT_TIME_JSON));
    assert_eq!("8:00-9:35", card.node_text);
    assert_eq!(Some("8:00-9:35".to_string()), card.time_text);
    assert_eq!(Some("张三 · 21B4115中".to_string()), card.meta_text);
}

#[test]
fn card_node_range_and_node_time_when_not_own_time() {
    let card = course_card(&c(1, 1, 1, 2), Some(DEFAULT_TIME_JSON));
    assert_eq!("1-2节", card.node_text);
    assert_eq!(Some("08:00-09:40".to_string()), card.time_text);
    let detail = node_string(&c(1, 1, 1, 2));
    assert_eq!("第1-2节", detail);
}

#[test]
fn card_meta_absent_when_both_blank_and_single_field_not_joined() {
    let blank = Course {
        teacher: "\u{2007}".into(),
        room: String::new(),
        ..c(1, 1, 1, 2)
    };
    assert_eq!(
        None,
        course_card(&blank, Some(DEFAULT_TIME_JSON)).meta_text,
        "Kotlin isBlank 认 FIGURE SPACE"
    );
    let only_room = Course {
        room: "A203".into(),
        ..c(1, 1, 1, 2)
    };
    assert_eq!(
        Some("A203".to_string()),
        course_card(&only_room, Some(DEFAULT_TIME_JSON)).meta_text
    );
    let only_teacher = Course {
        teacher: "A".into(),
        ..c(1, 1, 1, 2)
    };
    assert_eq!(
        Some("A".to_string()),
        course_card(&only_teacher, Some(DEFAULT_TIME_JSON)).meta_text
    );
}

#[test]
fn card_time_absent_when_node_missing_and_no_time_json() {
    assert_eq!(
        None,
        course_card(&c(1, 1, 99, 1), Some(DEFAULT_TIME_JSON)).time_text
    );
    assert_eq!(None, course_card(&c(1, 1, 1, 2), None).time_text);
    let own_blank = Course {
        start_time: "  ".into(),
        ..own(1, 1, "  ", "9:35")
    };
    // ownTime 但 startTime 空白 → 基线 :577 条件不满足, 回落节次时间。
    assert_eq!(
        Some("08:00-08:45".to_string()),
        course_card(&own_blank, Some(DEFAULT_TIME_JSON)).time_text
    );
}

// ===== 时间解析严格性(Kotlin trim 口径, parseMinutesOfDay) =====

#[test]
fn time_end_minutes_uses_kotlin_trim_and_two_part_parse() {
    let i = input(vec![own(1, 1, "08:00", "\u{2007}09:40\u{2007}")]);
    let model = vm(&i);
    assert_eq!(
        vec![1],
        ongoing_course_ids(&model, at(9, 30)),
        "FIGURE SPACE 包裹按 Kotlin trim 剥"
    );
    let bad = vm(&input(vec![own(1, 1, "08:00", "09")]));
    assert!(ongoing_course_ids(&bad, at(8, 30)).is_empty());
    let overflow = vm(&input(vec![own(1, 1, "08:00", "24:00")]));
    assert!(ongoing_course_ids(&overflow, at(8, 30)).is_empty());
}

// ===== 空课表明日预览(findNearestBusyDays 上限与顺序) =====

#[test]
fn tomorrow_preview_empty_when_semester_over_and_ordered_when_found() {
    let courses = vec![c(1, 6, 1, 1), c(2, 4, 1, 1)];
    let days = find_nearest_busy_days(START, 1, 20, monday(), &courses, 3, &[]);
    assert_eq!(
        vec![
            monday() + chrono::Duration::days(3),
            monday() + chrono::Duration::days(5),
            monday() + chrono::Duration::days(10),
        ],
        days
    );
    // 全空 → [today] 降级由上游锁; 展示层只认 status 跳转, 这里锁上限语义。
    let end_of_semester = date(2027, 3, 22);
    let none = find_nearest_busy_days(START, 1, 20, end_of_semester, &courses, 1, &[]);
    assert_eq!(vec![end_of_semester], none);
}

#[test]
fn injected_clock_supplies_today_and_model_uses_it() {
    let clock = FakeClock(at(10, 0));
    let model = vm(&TodayInput::from_clock(
        &clock,
        TodayInput {
            today: date(2000, 1, 1),
            ..input(vec![c(1, 1, 1, 2)])
        },
    ));
    assert_eq!(monday(), model.display_date);
    assert_eq!(1, model.courses.len());
    // 10:00 已过 1-2 节(08:00-09:40), 无进行中; 时钟只供 today。
    assert!(ongoing_course_ids(&model, clock.now_local()).is_empty());
}

// ===== 修复轮 1: next_course 真实分钟最小口径 + 无效区间守卫(FixedWindowCore.kt) =====

#[test]
fn next_course_picks_earliest_start_minutes_not_display_order() {
    // FixedWindowCore.kt:103-104 minByOrNull { it.startMin!! }: 节次序与分钟序倒挂反例。
    // id2 ownTime 14:00-14:50 保留占位节次 1(展示序在前); id3 常规第 3 节 = 10:00 更早。
    // (DEFAULT_TIME_JSON 节3=10:00-10:45, 节5=14:00 — 用节3 才构成真倒挂, 节5 与 14:00 平局。)
    let mut irregular = own(2, 1, "14:00", "14:50");
    irregular.is_irregular_node = true;
    let model = vm(&input(vec![irregular, c(3, 1, 3, 1)]));
    assert_eq!(
        Some(3),
        next_course(&model, at(8, 0)).map(|c| c.id),
        "倒挂时必须选真实分钟最小的课(10:00 < 14:00), 而非展示序首个"
    );
    // 展示序未变(分栏仍按节次), 仅下一节口径改分钟最小。
    assert_eq!(
        vec![2, 3],
        model.courses.iter().map(|c| c.id).collect::<Vec<_>>()
    );
}

#[test]
fn cross_midnight_and_zero_length_courses_excluded_from_time_calcs() {
    // FixedWindowCore.kt:56 e<=s → null: 跨午夜/零长/负长整课排除出时刻计算。
    let cross = own(7, 1, "23:00", "01:00");
    let zero = own(8, 1, "23:00", "23:00");
    let negative = own(9, 1, "14:00", "08:00");
    let tj = DEFAULT_TIME_JSON;
    assert_eq!(None, course_window(&cross, tj), "e<s 跨零点 → None");
    assert_eq!(None, course_window(&zero, tj), "e==s 零长 → None");
    assert_eq!(None, course_window(&negative, tj), "e<s 负长 → None");

    let model = vm(&input(vec![cross, zero, negative]));
    assert!(
        ongoing_course_ids(&model, at(23, 30)).is_empty(),
        "跨午夜课不进入进行中"
    );
    assert!(
        ongoing_course_ids(&model, at(23, 0)).is_empty(),
        "零长课恰好起点也不算进行中"
    );
    assert_eq!(
        None,
        next_course(&model, at(8, 0)).map(|c| c.id),
        "无效区间课不参与下一节"
    );
}

#[test]
fn own_time_seconds_parse_failure_defaults_to_zero_locked() {
    // 基线 TimeTableUtils.kt:1037 parts.getOrNull(2)?.toIntOrNull() ?: 0:
    // 秒段解析失败(非数字)归 0 怪癖 — 修"错"即回归, 本测试钉死。
    // 注意: ?: 0 只接 toIntOrNull 的 null(解析失败), 越界秒(99)仍被 :1038 范围检查拒绝。
    let weird_end = own(1, 1, "08:00:xx", "09:40:yy");
    assert_eq!(
        Some((480, 580)),
        course_window(&weird_end, DEFAULT_TIME_JSON)
    );
    let model = vm(&input(vec![weird_end]));
    assert_eq!(
        vec![1],
        ongoing_course_ids(&model, at(8, 30)),
        "08:00:xx 按 08:00:00 解析, 08:30 进行中"
    );
    assert_eq!(
        vec![1],
        ongoing_course_ids(&model, at(9, 39)),
        "09:40:yy 按 09:40:00 解析"
    );
    assert!(ongoing_course_ids(&model, at(9, 40)).is_empty());
    // 对照一: 越界秒段不归 0, 整端 None(基线 :1038 second !in 0..59)。
    assert_eq!(
        None,
        course_window(&own(2, 1, "08:00", "09:40:99"), DEFAULT_TIME_JSON)
    );
    // 对照二: 小时段/分钟段解析失败仍 None(只有秒段有归 0 怪癖)。
    assert_eq!(
        None,
        course_window(&own(3, 1, "08:xx:00", "09:40"), DEFAULT_TIME_JSON)
    );
}
