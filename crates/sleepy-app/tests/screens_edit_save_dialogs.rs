//! 课程编辑批义务 2: OccurrenceSaveDialogsTest(7 例)逐字搬入。
//! Kotlin 协程挂起点折算为同步状态机(answer 驱动), 断言逐字对基线:
//! 目的地反查/二次覆盖警告/取消中止/只拆受影响周/取消关对话框/跨周源日。

use chrono::{Datelike, NaiveDate};
use sleepy_app::screens::edit::save_dialogs::{OccurrenceSaveDialogs, TextSource};
use sleepy_core::model::{Course, TimeTable};
use sleepy_core::prefs::holiday::{courses_for_date, HolidayTransferEntry};

fn date(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
}

fn table() -> TimeTable {
    TimeTable {
        id: 1,
        name: "Table".into(),
        start_date: "2026-09-07".into(),
        max_week: 16,
        ..TimeTable::default()
    }
}

/// 基线 course: 周日 1-2 节 仅第 5 周。
fn course() -> Course {
    Course {
        table_id: 1,
        group_id: "math".into(),
        course_name: "Math".into(),
        day: 7,
        start_node: 1,
        step: 2,
        start_week: 5,
        end_week: 5,
        week_type: 0,
        color: "#FF6750A4".into(),
        ..Course::default()
    }
}

fn transfers() -> Vec<HolidayTransferEntry> {
    vec![HolidayTransferEntry {
        source_date: date("2026-10-05"),
        target_date: date("2026-10-11"),
        segment_id: "holiday".into(),
    }]
}

fn dialogs() -> OccurrenceSaveDialogs {
    OccurrenceSaveDialogs::new(TextSource::Keys)
}

#[test]
fn occurrence_save_dialogs_target_defaults_to_reverse_lookup() {
    let mut d = dialogs();
    d.start_destinations(&[course()], &table(), &transfers());
    assert!(d.destinations_result.is_none());
    assert_eq!(d.question.as_ref().unwrap().choices.len(), 2);
    assert_eq!(
        d.question.as_ref().unwrap().choices.first().unwrap(),
        "occurrence_follow_transfer"
    );
    d.answer(Some(0));
    let rows = d.destinations_result.clone().flatten().unwrap();
    let row = rows.single().unwrap();
    assert_eq!(row.fixed_date, None);
    assert_eq!(row.day, 1);
}

trait Single {
    fn single(&self) -> Option<&Course>;
}
impl Single for Vec<Course> {
    fn single(&self) -> Option<&Course> {
        if self.len() == 1 {
            self.first()
        } else {
            None
        }
    }
}

#[test]
fn occurrence_save_dialogs_direct_choice_needs_second_confirmation_and_is_actually_covered() {
    let mut d = dialogs();
    d.start_destinations(&[course()], &table(), &transfers());
    d.answer(Some(1));
    assert!(d.destinations_result.is_none());
    assert_eq!(
        d.question.as_ref().unwrap().title,
        "occurrence_overwritten_title"
    );
    assert!(d.question.as_ref().unwrap().destructive);
    assert_eq!(
        d.question.as_ref().unwrap().choices,
        vec!["occurrence_direct_anyway"]
    );
    d.answer(Some(0));
    let rows = d.destinations_result.clone().flatten().unwrap();
    let saved = rows.single().unwrap();
    assert_eq!(
        saved.day,
        date("2026-10-11").weekday().number_from_monday() as i32
    );
    assert_eq!(saved.fixed_date, None);
    // 直接安排落在目标原课表, 被调休覆盖 → 目标日查不到。
    assert!(courses_for_date(date("2026-10-11"), "2026-09-07", 16, &rows, &transfers()).is_empty());
    assert_eq!(
        courses_for_date(date("2026-10-11"), "2026-09-07", 16, &rows, &[]),
        rows
    );
}

#[test]
fn occurrence_save_dialogs_cancelling_second_warning_aborts_the_whole_save() {
    let mut d = dialogs();
    let c = course();
    d.start_destinations(
        &[
            Course {
                day: 2,
                ..c.clone()
            },
            c,
        ],
        &table(),
        &transfers(),
    );
    d.answer(Some(1));
    assert_eq!(
        d.question.as_ref().unwrap().title,
        "occurrence_overwritten_title"
    );
    d.answer(None);
    assert_eq!(d.destinations_result, Some(None));
}

#[test]
fn occurrence_save_dialogs_source_warning_can_be_cancelled_without_producing_a_save() {
    let mut d = dialogs();
    d.start_destinations(&[Course { day: 1, ..course() }], &table(), &transfers());
    assert!(d.question.is_some());
    d.answer(None);
    assert_eq!(d.destinations_result, Some(None));
}

#[test]
fn occurrence_save_dialogs_repeated_draft_only_splits_the_affected_week() {
    let mut d = dialogs();
    let c = Course {
        start_week: 1,
        end_week: 16,
        ..course()
    };
    d.start_destinations(&[c], &table(), &transfers());
    d.answer(Some(0));
    let rows = d.destinations_result.clone().flatten().unwrap();
    assert_eq!(rows.len(), 3);
    assert_eq!(
        (1..=16)
            .filter(|w| rows.iter().any(|r| r.day == 7 && r.in_week(*w)))
            .count(),
        15
    );
    assert_eq!(
        rows.iter()
            .filter(|r| r.day == 1 && r.start_week == 5 && r.end_week == 5)
            .count(),
        1
    );
}

#[test]
fn occurrence_save_dialogs_cancelling_save_coroutine_closes_pending_dialog() {
    let mut d = dialogs();
    d.start_destinations(&[course()], &table(), &transfers());
    d.cancel();
    assert!(d.question.is_none());
}

#[test]
fn occurrence_save_dialogs_default_lookup_uses_the_source_week_and_replaces_the_targets_regular_courses(
) {
    let cross_week_source = date("2026-09-28");
    let mapping = vec![HolidayTransferEntry {
        source_date: cross_week_source,
        target_date: date("2026-10-11"),
        segment_id: "holiday".into(),
    }];
    let mut d = dialogs();
    d.start_destinations(&[course()], &table(), &mapping);
    d.answer(Some(0));
    let rows = d.destinations_result.clone().flatten().unwrap();
    let saved = Course {
        id: 2,
        ..rows.single().unwrap().clone()
    };
    assert_eq!(saved.start_week, 4);
    assert_eq!(saved.end_week, 4);
    assert_eq!(saved.day, 1);
    assert_eq!(saved.fixed_date, None);
    let original_target = Course {
        id: 1,
        course_name: "Original Sunday class".into(),
        ..course()
    };
    assert_eq!(
        courses_for_date(
            date("2026-10-11"),
            "2026-09-07",
            16,
            &[original_target, saved.clone()],
            &mapping
        ),
        vec![saved]
    );
}
// ---- 修复轮 1 P1: 多调休逐日 gate 恒查原始草稿(基线 :54-57) ----

#[test]
fn occurrence_save_dialogs_two_transfers_ask_each_affected_date_in_turn() {
    // 评审探针场景: day=7 周 1-16, transfers 10-05→10-11 + 10-12→10-18。
    // 第一问确认后基线立即弹第二个目标日(10-18)的目的地询问, 不得提前完成。
    let mut d = dialogs();
    let c = Course {
        start_week: 1,
        end_week: 16,
        ..course()
    };
    let two = vec![
        HolidayTransferEntry {
            source_date: date("2026-10-05"),
            target_date: date("2026-10-11"),
            segment_id: "h1".into(),
        },
        HolidayTransferEntry {
            source_date: date("2026-10-12"),
            target_date: date("2026-10-18"),
            segment_id: "h2".into(),
        },
    ];
    d.start_destinations(&[c], &table(), &two);
    // 受影响日升序 {10-05, 10-11, 10-12, 10-18}: 源日 10-05/10-12 是周一,
    // day=7 草稿在 gate(draft.day != weekday) 被跳过(基线 :56 同口径);
    // 两个目标日 10-11/10-18 各弹一次目的地询问。
    assert_eq!(
        d.question.as_ref().unwrap().title,
        "occurrence_destination_title",
        "10-11 目的地"
    );
    d.answer(Some(0)); // 随调休 → 拆第 5 周
    assert!(
        d.destinations_result.is_none(),
        "第二个调休受影响日必须继续询问, 不得提前完成"
    );
    assert_eq!(
        d.question.as_ref().unwrap().title,
        "occurrence_destination_title",
        "10-18 目的地"
    );
    d.answer(Some(0));
    let rows = d.destinations_result.clone().flatten().unwrap();
    // 两个受影响周各拆出一行: day=1 周5 + 周6 两单次行, 其余周日行保持紧凑。
    assert_eq!(
        rows.iter()
            .filter(|r| r.day == 1 && r.start_week == 5 && r.end_week == 5)
            .count(),
        1
    );
    assert_eq!(
        rows.iter()
            .filter(|r| r.day == 1 && r.start_week == 6 && r.end_week == 6)
            .count(),
        1
    );
    assert_eq!(
        (1..=16)
            .filter(|w| rows.iter().any(|r| r.day == 7 && r.in_week(*w)))
            .count(),
        14,
        "两个教学周被抽走, 剩余周日行仍覆盖其余 14 周"
    );
}
