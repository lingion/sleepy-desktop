//! screens-3 periods: 作息列表、保存预览、删除提示与复制导航。

use sleepy_app::screens::manage::periods::*;
use sleepy_core::model::{Course, PeriodTable, TimeTable};
use sleepy_core::time_table::{build_time_json_from_rows, TimeSlotRow, DEFAULT_TIME_JSON};

fn period(id: i64, name: &str) -> PeriodTable {
    PeriodTable {
        id,
        name: name.into(),
        ..PeriodTable::default()
    }
}

fn table(id: i64, bound: Option<i64>) -> TimeTable {
    TimeTable {
        id,
        period_table_id: bound,
        ..TimeTable::default()
    }
}

#[test]
fn bound_count_uses_all_loaded_course_tables() {
    let tables = vec![
        table(1, Some(9)),
        table(2, None),
        table(3, Some(9)),
        table(4, Some(8)),
    ];
    assert_eq!(2, period_bound_count(9, &tables));
    assert_eq!("已绑定 2 张课表", period_bound_subtitle(9, &tables));
}

#[test]
fn period_copy_name_is_global_unique_and_blank_confirmed_name_falls_back_to_source() {
    let source = period(9, "作息");
    let tables = vec![TimeTable {
        name: "作息2".into(),
        ..table(1, None)
    }];
    let periods = vec![source.clone(), period(10, "作息3")];
    assert_eq!(
        Some("作息4".into()),
        suggest_period_copy_name(&source, &tables, &periods)
    );
    assert_eq!("作息", confirmed_period_copy_name("  ", &source));
    assert_eq!("副本", confirmed_period_copy_name(" 副本 ", &source));
}

#[test]
fn copy_rechecks_exact_global_collision_and_reports_baseline_result_codes() {
    let tables = vec![TimeTable {
        name: "课表".into(),
        ..table(1, None)
    }];
    let periods = vec![period(9, "作息")];
    assert_eq!(
        PeriodCopyCheck::NameTaken,
        check_period_copy_name("课表", &tables, &periods, &periods[0])
    );
    assert_eq!(
        PeriodCopyCheck::Ready("副本".into()),
        check_period_copy_name(" 副本 ", &tables, &periods, &periods[0])
    );
    assert_eq!(
        PeriodCopyCheck::Ready("作息".into()),
        check_period_copy_name(" ", &tables, &periods, &periods[0])
    );
}

#[test]
fn preview_courses_cover_every_bound_table_not_selected_table_only() {
    let tables = vec![
        table(1, Some(9)),
        table(2, Some(9)),
        table(3, Some(8)),
        table(4, None),
    ];
    let courses = vec![
        Course {
            id: 1,
            table_id: 1,
            course_name: "一".into(),
            ..Course::default()
        },
        Course {
            id: 2,
            table_id: 2,
            course_name: "二".into(),
            ..Course::default()
        },
        Course {
            id: 3,
            table_id: 3,
            course_name: "别表".into(),
            ..Course::default()
        },
        Course {
            id: 4,
            table_id: 4,
            course_name: "未绑".into(),
            ..Course::default()
        },
    ];
    assert_eq!(vec![1, 2], preview_scope_course_ids(9, &tables, &courses));
}

#[test]
fn saving_builds_preview_before_any_write_and_formats_eight_rows_plus_remainder() {
    let old = build_time_json_from_rows(&[TimeSlotRow {
        node: 1,
        start: "08:00".into(),
        end: "08:45".into(),
        edge_class: None,
    }]);
    let new = build_time_json_from_rows(&[TimeSlotRow {
        node: 1,
        start: "07:00".into(),
        end: "07:45".into(),
        edge_class: None,
    }]);
    let courses = (1..=10)
        .map(|id| Course {
            id,
            table_id: 1,
            course_name: format!("课{id}"),
            start_node: 1,
            step: 1,
            ..Course::default()
        })
        .collect::<Vec<_>>();
    let preview = sleepy_core::time_table::preview_period_table_change(&old, &new, &courses);
    let display = period_preview_display(3, &preview);
    assert_eq!(
        "将影响 3 张课表：10 门课时间变化，0 门不变",
        display.summary
    );
    assert_eq!(8, display.rows.len());
    assert_eq!("课1(第1节): 08:00-08:45 → 07:00-07:45", display.rows[0]);
    assert_eq!(Some("…和其他 2 门课".into()), display.more);
}

#[test]
fn preview_cancel_clears_both_pending_values_and_confirm_clears_unsaved_marker() {
    let mut dialog = PeriodPreviewPending::<String> {
        table: Some(period(9, "新")),
        preview: Some("preview".into()),
    };
    dialog.cancel();
    assert!(dialog.table.is_none() && dialog.preview.is_none());
    let mut dialog = PeriodPreviewPending::<String> {
        table: Some(period(9, "新")),
        preview: Some("preview".into()),
    };
    let saved = dialog.confirm().unwrap();
    assert_eq!(9, saved.id);
    assert!(!period_is_unsaved_new_after_confirm());
}

#[test]
fn explicit_delete_allows_bound_period_and_only_hints_count() {
    let source = period(9, "共享");
    let tables = vec![table(1, Some(9)), table(2, Some(9))];
    let dialog = period_delete_dialog(&source, &tables, false).unwrap();
    assert!(dialog.visible);
    assert_eq!("确定要删除作息表「共享」吗？", dialog.body);
    assert_eq!(
        Some("该作息表仍被 2 张课表绑定，删除后课表将使用相同的内置作息表".into()),
        dialog.bound_hint
    );
    assert!(!dialog.only_if_unbound, "明确删除不是 onlyIfUnbound 清理");
    assert!(period_delete_dialog(&source, &tables, true).is_none());
}

#[test]
fn unsaved_discard_is_the_only_unbound_guarded_path() {
    assert_eq!(
        PeriodBackDecision {
            discard_unsaved: true,
            only_if_unbound: true,
            close_after_cleanup: false
        },
        period_back_decision(true, true)
    );
    assert!(
        PeriodBackDecision {
            discard_unsaved: false,
            only_if_unbound: false,
            close_after_cleanup: true
        } == period_back_decision(false, true)
    );
    assert_eq!(
        PeriodBackDecision {
            discard_unsaved: true,
            only_if_unbound: true,
            close_after_cleanup: true
        },
        period_back_decision(true, false)
    );
}

#[test]
fn copy_navigation_discards_unsaved_source_before_back_but_keeps_existing_source() {
    assert_eq!(
        vec![
            PeriodCopyStep::Copy,
            PeriodCopyStep::DiscardSourceUnboundOnly,
            PeriodCopyStep::Back
        ],
        period_copy_navigation(true)
    );
    assert_eq!(
        vec![PeriodCopyStep::Copy, PeriodCopyStep::Back],
        period_copy_navigation(false)
    );
}

#[test]
fn new_period_editor_draft_has_real_default_time_json() {
    let draft = new_period_editor_draft();
    assert_eq!("新建作息表", draft.name);
    assert_eq!(DEFAULT_TIME_JSON, draft.time_json);
    assert_eq!(12, draft.nodes_per_day);
}

#[test]
fn invalid_period_rows_never_create_pending_preview() {
    let bad = vec![TimeSlotRow {
        node: 1,
        start: "bad".into(),
        end: "08:45".into(),
        edge_class: None,
    }];
    assert!(prepare_period_save(&period(9, "作息"), "名", &bad, None).is_err());
    let good = vec![TimeSlotRow {
        node: 1,
        start: "08:00".into(),
        end: "08:45".into(),
        edge_class: None,
    }];
    let prepared = prepare_period_save(&period(9, "作息"), "", &good, None).unwrap();
    assert_eq!("作息", prepared.name, "空名沿用原名");
    assert_eq!(1, prepared.nodes_per_day);
}
