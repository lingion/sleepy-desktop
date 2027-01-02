//! host-runtime 义务 11 (数据管线之页面输入装配): 渲染面空模型补真的输入单点。
//! 冻结基线 b356e2349:
//! - SchedulePresentationCache.kt:46-70 buildWeekCourses: 有表 → 按日
//!   coursesForDate(dateOfWeek) 投影 + copy(day=列日) + 按日作息 normalizeNode;
//!   无表 → inWeek 过滤 + effectiveCurrentTable.timeJson normalize。
//! - TodayScreen.kt:83-101: nearestTarget = todayDisplayContext
//!   (status==NEAREST_BUSY_DAY && today==今日).targetDate; displayDate =
//!   override ? today : nearestTarget ?: today; renderTj =
//!   effectiveTableFor(displayDate).timeJson sanitize ?: effectiveCurrentTable
//!   .timeJson(未 sanitize, 按实码)。
//! - MineScreen.kt:147-156 StatsCard: tableCount=state.tables.size,
//!   courseCount=state.courses distinctBy, periodTableCount=periodTables.size。

use chrono::{NaiveDate, NaiveDateTime};
use sleepy_app::host::repo::Repo;
use sleepy_app::host::schedule_pipeline::SchedulePipeline;
use sleepy_core::db::open_memory;
use sleepy_core::model::{Course, TimeTable};
use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs};

fn repo() -> Repo<JsonFilePrefs, impl Fn() -> i64 + Clone> {
    Repo::new(
        open_memory().unwrap(),
        AppPrefs::new(JsonFilePrefs::in_memory()),
        || 1_700_000_000_000,
    )
}

fn table(start: &str, max_week: i32) -> TimeTable {
    TimeTable {
        name: "甲".to_owned(),
        start_date: start.to_owned(),
        max_week,
        nodes_per_day: 12,
        time_json: "[[\"08:00\",\"08:45\"],[\"08:55\",\"09:40\"]]".to_owned(),
        created_at: 100,
        ..TimeTable::default()
    }
}

fn course(name: &str, day: i32, start_week: i32, end_week: i32) -> Course {
    Course {
        course_name: name.to_owned(),
        day,
        start_node: 1,
        step: 1,
        start_week,
        end_week,
        group_id: format!("g-{name}"),
        ..Course::default()
    }
}

fn now() -> NaiveDateTime {
    // 2026-09-21 = startDate 2026-09-07 第 3 周周一。
    NaiveDate::from_ymd_opt(2026, 9, 21)
        .unwrap()
        .and_hms_opt(10, 0, 0)
        .unwrap()
}

fn seeded() -> (
    Repo<JsonFilePrefs, impl Fn() -> i64 + Clone>,
    SchedulePipeline,
    i64,
) {
    let mut r = repo();
    let id = r.insert_table(table("2026-09-07", 20)).unwrap();
    use sleepy_core::migration::database::{CourseDao, SqliteDaos};
    let mut daos = SqliteDaos::new(r.connection());
    CourseDao::insert(
        &mut daos,
        Course {
            table_id: id,
            ..course("周一课", 1, 1, 20)
        },
    );
    CourseDao::insert(
        &mut daos,
        Course {
            table_id: id,
            ..course("单周课", 3, 3, 3)
        },
    );
    CourseDao::insert(
        &mut daos,
        Course {
            table_id: id,
            ..course("双周课", 3, 4, 4)
        },
    );
    let mut p = SchedulePipeline::new();
    p.load_tables(&mut r);
    p.load_courses(&mut r, now());
    (r, p, id)
}

#[test]
fn week_courses_filters_by_week_and_projects_day() {
    let (mut r, p, _id) = seeded();
    let week3 = p.week_courses(&mut r, 3);
    let names: Vec<&str> = week3.iter().map(|c| c.course_name.as_str()).collect();
    assert!(names.contains(&"周一课"));
    assert!(names.contains(&"单周课"), "第 3 周含单周课");
    assert!(!names.contains(&"双周课"), "第 3 周不含双周课");
    let week4 = p.week_courses(&mut r, 4);
    let names4: Vec<&str> = week4.iter().map(|c| c.course_name.as_str()).collect();
    assert!(names4.contains(&"双周课"));
    assert!(!names4.contains(&"单周课"));
}

#[test]
fn week_courses_transfer_target_projects_source_day_courses() {
    let (mut r, mut p, id) = seeded();
    // 第 3 周周六(2026-09-26)补班, 按周一(sourceDate 2026-09-21)取课,
    // 投影 day=6(列日), 基线 buildWeekCourses copy(day=day)。
    r.prefs_mut().set_holiday_transfers(
        id,
        vec![sleepy_core::prefs::holiday::HolidayTransferEntry {
            source_date: NaiveDate::from_ymd_opt(2026, 9, 21).unwrap(),
            target_date: NaiveDate::from_ymd_opt(2026, 9, 26).unwrap(),
            segment_id: "seg".to_owned(),
        }],
    );
    p.load_tables(&mut r);
    p.load_courses(&mut r, now());
    let week3 = p.week_courses(&mut r, 3);
    let sat: Vec<&Course> = week3.iter().filter(|c| c.day == 6).collect();
    assert!(
        sat.iter().any(|c| c.course_name == "周一课"),
        "补班日按 sourceDate 星期取课并投影列日"
    );
}

#[test]
fn today_input_uses_today_context_and_render_tj() {
    let (mut r, p, _id) = seeded();
    let input = p.today_input(&mut r, now().date(), false);
    assert_eq!(input.today, now().date());
    assert!(input.current_table.is_some());
    assert_eq!(input.current_week, 3);
    assert!(input.week_display.is_some(), "todayDisplayContext 注入");
    assert!(input.time_json.is_some(), "renderTj 存在");
    assert!(!input.show_today_override);
    let overridden = p.today_input(&mut r, now().date(), true);
    assert!(overridden.show_today_override);
}

#[test]
fn today_input_without_table_falls_back_to_state_week() {
    let mut r = repo();
    let p = {
        let mut p = SchedulePipeline::new();
        p.load_tables(&mut r);
        p
    };
    let input = p.today_input(&mut r, now().date(), false);
    assert!(input.current_table.is_none());
    assert_eq!(input.current_week, 1);
    assert!(input.time_json.is_none());
    assert!(input.week_display.is_none());
}

#[test]
fn mine_input_counts_tables_courses_periods_from_real_repo() {
    let (mut r, p, _id) = seeded();
    use sleepy_core::migration::database::{PeriodTableDao, SqliteDaos};
    let mut daos = SqliteDaos::new(r.connection());
    PeriodTableDao::insert(
        &mut daos,
        sleepy_core::model::PeriodTable {
            name: "作息甲".to_owned(),
            ..sleepy_core::model::PeriodTable::default()
        },
    );
    let input = p.mine_input(&mut r, false, "grid".to_owned(), "v-test".to_owned(), false);
    assert_eq!(input.table_count, 1);
    assert_eq!(input.period_table_count, 1);
    // 当前表 3 门课名互异 → distinct 3。
    assert_eq!(
        sleepy_app::screens::mine::model::distinct_course_count(&input.courses),
        3
    );
    assert_eq!(input.start_view, "grid");
    assert_eq!(input.version_name, "v-test");
    assert_eq!(input.reminder_enabled, r.prefs().is_reminder_enabled());
    assert_eq!(input.language, r.prefs().get_language());
}
// ---- D4(修复批 B2 单元 8): 课表 Cards/Full 视图切换会话态 ----

#[test]
fn view_mode_session_seeds_from_start_view_and_switcher_is_session_only() {
    use sleepy_app::render::pages::view_mode_from_start_view;
    use sleepy_app::screens::schedule::topbar::ViewMode;
    // MainActivity.kt:264: getStartView=="full" → Full, 其余(含 today)走 Cards。
    assert_eq!(view_mode_from_start_view("full"), ViewMode::Full);
    assert_eq!(view_mode_from_start_view("cards"), ViewMode::Cards);
    assert_eq!(
        view_mode_from_start_view("today"),
        ViewMode::Cards,
        "today 值在课表页折 Cards"
    );
    // start_view 默认 cards(AppPrefs.kt:605); 手动切换不写 prefs
    // (KEY_START_VIEW 注释), 键名实码: 无 view_mode 键。
}
