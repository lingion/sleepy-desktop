//! screens-2 route/agenda: DailyAgendaRouteTest.kt 三条 + DailyAgendaActivity.kt(:63-147)
//! 屏幕状态机纯决策直译(冻结基线 b356e2349)。
//! 加载/失败/重试/空态/条目字段折算为决策函数断言, 不跑 GUI;
//! 抑制语义(enabled 非空而 active 全空)已由 desktop::notify::agenda_suppressed +
//! desktop_notify_contract.rs:203 覆盖, 本文件只锁屏幕侧消费面。

use chrono::NaiveDate;
use sleepy_app::desktop::agenda::{
    build_daily_agenda, build_daily_schedule_summary, DailyTableCourses,
};
use sleepy_app::screens::today::model::*;
use sleepy_core::model::{Course, TimeTable};
use sleepy_core::time_table::DEFAULT_TIME_JSON;

fn date(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap()
}

fn table(id: i64, name: &str) -> TimeTable {
    TimeTable {
        id,
        name: name.into(),
        start_date: "2026-11-02".into(),
        time_json: DEFAULT_TIME_JSON.into(),
        ..TimeTable::default()
    }
}

fn course(id: i64, table_id: i64, node: i32, name: &str, room: &str) -> Course {
    Course {
        id,
        group_id: format!("g{id}"),
        table_id,
        course_name: name.into(),
        room: room.into(),
        day: 1,
        start_node: node,
        step: 1,
        start_week: 1,
        end_week: 20,
        ..Course::default()
    }
}

fn wrap(table: TimeTable, courses: Vec<Course>) -> DailyTableCourses {
    DailyTableCourses { table, courses }
}

// ===== DailyAgendaRoute.kt:8-10 =====

#[test]
fn agenda_route_identity_is_absolute_date_uri() {
    assert_eq!(
        "sleepy://daily-agenda/2026-12-31",
        agenda_route_identity(date(2026, 12, 31))
    );
    assert_eq!("agenda_date", AGENDA_EXTRA_DATE);
}

#[test]
fn notification_landing_pins_the_carried_date_without_nearest_day_redirect() {
    use sleepy_app::desktop::platform::notify::AgendaNotificationAction;
    use sleepy_app::widgets::{models::WeekDisplayStatus, week_display::WeekDisplayContext};
    let target = date(2027, 1, 1);
    let action = AgendaNotificationAction {
        date: target,
        expires_at_epoch_ms: 1000,
    };
    let selected = action.date_for_action(Some(&action.key()), 999).unwrap();
    let input = TodayInput {
        today: date(2026, 12, 31),
        current_table: Some(table(1, "main")),
        week_display: Some(WeekDisplayContext {
            actual_week: 9,
            target_date: date(2027, 1, 4),
            target_week: 10,
            today_has_remaining: false,
            status: WeekDisplayStatus::NearestBusyDay,
            semester_status: sleepy_app::desktop::reminder::SemesterStatus::InRange,
            today: date(2026, 12, 31),
            enabled: true,
        }),
        ..Default::default()
    };
    let ordinary = build_today_view_model(&pin_notification_agenda(input.clone(), None));
    assert_eq!(ordinary.display_date, date(2027, 1, 4));
    let pinned = build_today_view_model(&pin_notification_agenda(input, Some(selected)));
    assert_eq!(pinned.display_date, target);
    assert!(!pinned.showing_nearest_busy_day);
    assert!(!pinned.can_jump_to_nearest_busy_day);
    assert_eq!(pinned.nearest_target, None);
}

#[test]
fn agenda_route_parse_roundtrips_across_month_and_year_boundaries() {
    for d in [
        date(2026, 12, 31),
        date(2026, 12, 1),
        date(2027, 1, 1),
        date(2026, 2, 28),
    ] {
        let uri = agenda_route_identity(d);
        assert_eq!(
            Some(d),
            agenda_route_parse(Some(uri.trim_start_matches("sleepy://daily-agenda/")))
        );
    }
    assert_eq!(
        Some(date(2026, 12, 31)),
        agenda_route_parse(Some("2026-12-31"))
    );
}

#[test]
fn agenda_route_rejects_missing_and_malformed_dates() {
    for bad in [
        None,
        Some(""),
        Some("tomorrow"),
        Some("2026-02-30"),
        Some("2026-13-01"),
        Some("2026-2-3"),
    ] {
        assert_eq!(
            None,
            agenda_route_parse(bad),
            "坏日期必须在入口关闭, 不静默回落今天: {bad:?}"
        );
    }
}

// ===== DailyAgendaActivity.kt:117-124 状态机 =====

#[test]
fn failed_beats_stale_agenda_like_the_when_chain() {
    // when { failed -> ...; agenda == null -> loading; ... }: failed 分支优先级最高。
    let d = date(2026, 12, 31);
    let agenda = build_daily_agenda(
        d,
        &build_daily_schedule_summary(&[wrap(
            table(1, "Term"),
            vec![course(1, 1, 1, "Math", "101")],
        )]),
        &[table(1, "Term")],
    );
    assert_eq!(
        AgendaScreenState::LoadError,
        agenda_screen_state(true, Some(&agenda))
    );
    assert_eq!(
        AgendaScreenState::LoadError,
        agenda_screen_state(true, None)
    );
}

#[test]
fn loading_shown_until_first_load_finishes() {
    assert_eq!(AgendaScreenState::Loading, agenda_screen_state(false, None));
}

#[test]
fn empty_and_items_branch_on_item_count() {
    let d = date(2026, 12, 31);
    let empty = build_daily_agenda(d, &build_daily_schedule_summary(&[]), &[table(1, "Term")]);
    assert_eq!(
        AgendaScreenState::Empty,
        agenda_screen_state(false, Some(&empty))
    );

    let agenda = build_daily_agenda(
        d,
        &build_daily_schedule_summary(&[wrap(
            table(1, "Term"),
            vec![course(1, 1, 1, "Math", "101")],
        )]),
        &[table(1, "Term")],
    );
    assert_eq!(
        AgendaScreenState::Items,
        agenda_screen_state(false, Some(&agenda))
    );
}

#[test]
fn retry_clears_failure_and_keeps_previous_items_visible() {
    // refresh() 先 failed=false; 重载完成前 agenda 保持旧值, 旧条目继续可见。
    let d = date(2026, 12, 31);
    let agenda = build_daily_agenda(
        d,
        &build_daily_schedule_summary(&[wrap(
            table(1, "Term"),
            vec![course(1, 1, 1, "Math", "101")],
        )]),
        &[table(1, "Term")],
    );
    let after_retry = agenda_screen_state(begin_agenda_refresh(true), Some(&agenda));
    assert_eq!(AgendaScreenState::Items, after_retry);
    assert!(!begin_agenda_refresh(true));
}

#[test]
fn count_and_error_texts_match_strings_xml() {
    assert_eq!("1 次课程 · 1 张课表", agenda_count_text(1, 1));
    assert_eq!("3 次课程 · 2 张课表", agenda_count_text(3, 2));
    assert_eq!(
        "每日议程",
        sleepy_app::render::strings::resolve_string(AGENDA_TITLE)
    );
    assert_eq!(
        "暂时无法加载议程，请重试",
        sleepy_app::render::strings::resolve_string(AGENDA_LOAD_ERROR)
    );
    assert_eq!(
        "重试",
        sleepy_app::render::strings::resolve_string(AGENDA_RETRY)
    );
    assert_eq!(
        "加载中…",
        sleepy_app::render::strings::resolve_string(AGENDA_LOADING)
    );
    assert_eq!(
        "当天没有需要提醒的课程",
        sleepy_app::render::strings::resolve_string(AGENDA_EMPTY)
    );
}

#[test]
fn item_row_fields_use_fallbacks_and_join_sources() {
    let d = date(2026, 12, 31);
    // 同身份跨两表合并: sources 两条; 第二张表名空白 → 未命名课表兜底。
    let agenda = build_daily_agenda(
        d,
        &build_daily_schedule_summary(&[
            wrap(table(1, "Term"), vec![course(1, 1, 1, "Math", "101")]),
            wrap(table(2, "  "), vec![course(2, 2, 1, "Math", "101")]),
        ]),
        &[table(1, "Term"), table(2, "  ")],
    );
    let item = &agenda.items[0];
    let row = agenda_item_row(item);
    assert_eq!("08:00–08:45", row.time_text);
    assert_eq!("Math", row.course_name);
    assert_eq!("101", row.room_text);
    assert_eq!(
        "Term · 未命名课表", row.source_text,
        "sourceNames joinToString(\" · \")"
    );

    let unknown = build_daily_agenda(
        d,
        &build_daily_schedule_summary(&[wrap(
            table(1, "Term"),
            vec![Course {
                start_node: 99,
                ..course(1, 1, 99, "Ghost", " ")
            }],
        )]),
        &[table(1, "Term")],
    );
    let row = agenda_item_row(&unknown.items[0]);
    assert_eq!(
        "时间待定", row.time_text,
        "startTime null → agenda_time_unknown"
    );
    assert_eq!(
        "未知教室", row.room_text,
        "room isBlank → notif_room_unknown"
    );
}
