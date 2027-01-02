//! screens-3 tables: AllTablesScreen.kt、ScheduleViewModel.createEmptyTable/discardNewTableAndAwait。
//! 复制本体消费 jw-1 duplicate_table; 本文件只锁页面输入、目标身份与选择回退。

use chrono::NaiveDate;
use sleepy_app::screens::manage::tables::*;
use sleepy_core::model::{PeriodTable, TimeTable};
use sleepy_jw::pipeline::import_policy::suggest_unique_name;

fn table(id: i64, name: &str, default: bool) -> TimeTable {
    TimeTable {
        id,
        name: name.into(),
        is_default: default,
        ..TimeTable::default()
    }
}

#[test]
fn tapping_current_row_is_noop_and_other_row_selects_without_leaving_page() {
    assert_eq!(TableTapDecision::Noop, table_tap_decision(7, 7));
    assert_eq!(
        TableTapDecision::Select {
            table_id: 8,
            stay_on_page: true
        },
        table_tap_decision(7, 8)
    );
}

#[test]
fn duplicate_dialog_prefills_global_unique_name() {
    let tables = vec![table(1, "课表", true), table(2, "课表2", false)];
    let periods = vec![PeriodTable {
        name: "课表3".into(),
        ..PeriodTable::default()
    }];
    let dialog = open_table_copy_dialog(&tables, &periods, 1).unwrap();
    assert_eq!(1, dialog.source_id);
    assert_eq!("课表4", dialog.name);
    assert_eq!(
        dialog.name,
        suggest_unique_name(
            "课表",
            &["课表".into(), "课表2".into()],
            &["课表3".into()],
            ""
        )
    );
}

#[test]
fn duplicate_candidate_is_trimmed_and_exact_case_sensitive_name_guard_matches_baseline() {
    assert_eq!("副本", table_copy_candidate(" 副本\n"));
    let tables = vec![table(1, "课表", true)];
    let periods = vec![PeriodTable {
        name: "作息".into(),
        ..PeriodTable::default()
    }];
    let latin = vec![table(1, "ABC", true)];
    assert!(table_copy_name_taken("课表", &tables, &periods));
    assert!(table_copy_name_taken("作息", &tables, &periods));
    assert!(
        !table_copy_name_taken("课表 ", &tables, &periods),
        "调用方先 trim"
    );
    assert!(
        !table_copy_name_taken("abc", &latin, &periods),
        "精确匹配区分大小写"
    );
    assert!(table_copy_name_taken("ABC", &latin, &periods));
    assert!(!table_copy_name_taken("   ", &tables, &periods));
}

#[test]
fn new_table_name_only_checks_course_names_and_start_is_previous_monday() {
    let existing = vec![table(1, "默认2", true), table(2, "其他", false)];
    let draft = new_table_draft(&existing, NaiveDate::from_ymd_opt(2026, 12, 13).unwrap());
    assert_eq!("默认3", draft.name, "从表数量+1开始, 不顺延跳过默认1");
    assert_eq!(
        "2026-11-30", draft.start_date,
        "2026-12-13 周日所在周周一 = 12-07, 再减一周 = 11-30"
    );
    assert!(!draft.is_default);
    assert!(new_table_draft(&[], NaiveDate::from_ymd_opt(2026, 12, 14).unwrap()).is_default);
}

#[test]
fn discard_selection_prefers_live_fallback_then_default_then_first() {
    let rows = vec![
        table(1, "一", false),
        table(2, "二", true),
        table(3, "三", false),
    ];
    assert_eq!(Some(3), fallback_table_after_discard(&rows, 9, Some(3)));
    assert_eq!(Some(2), fallback_table_after_discard(&rows, 9, Some(99)));
    let no_default = vec![table(1, "一", false), table(3, "三", false)];
    assert_eq!(Some(1), fallback_table_after_discard(&no_default, 9, None));
    let with_deleted = vec![table(9, "草稿", true), table(1, "一", false)];
    assert_eq!(
        Some(1),
        fallback_table_after_discard(&with_deleted, 9, Some(9))
    );
    assert_eq!(
        None,
        fallback_table_after_discard(&[table(9, "草稿", true)], 9, None)
    );
}

#[test]
fn editor_target_uses_explicit_id_not_selected_table() {
    let rows = vec![table(1, "选中", true), table(2, "编辑目标", false)];
    assert_eq!(2, explicit_table_target(&rows, Some(2), 1).unwrap().id);
    assert_eq!(1, explicit_table_target(&rows, None, 1).unwrap().id);
    assert!(explicit_table_target(&rows, Some(99), 1).is_none());
}

#[test]
fn deletion_message_counts_explicit_target_courses_and_last_table_can_be_deleted() {
    let target = table(2, "空目标", false);
    assert!(table_delete_entry_visible(false));
    assert!(!table_delete_entry_visible(true), "未保存新建行退出即丢弃");
    assert_eq!(
        "确定要删除课表「空目标」吗？此操作不可撤销。",
        table_delete_message(&target, 0)
    );
    assert_eq!(
        "确定要删除课表「空目标」吗？共 2 门课程将一并删除，此操作不可撤销。",
        table_delete_message(&target, 2)
    );
    assert!(table_delete_confirmed(1), "最后一张表同样允许删除");
}

#[test]
fn deleted_pending_editor_uses_last_snapshot_only_for_pending_new_row() {
    let last = table(9, "新建草稿", false);
    assert_eq!(
        Some(9),
        resolve_editor_row(None, Some(&last), Some(9)).map(|t| t.id)
    );
    assert_eq!(
        None,
        resolve_editor_row(None, Some(&last), None).map(|t| t.id)
    );
    let live = table(2, "实时", false);
    assert_eq!(
        Some(2),
        resolve_editor_row(Some(&live), Some(&last), Some(9)).map(|t| t.id)
    );
}

#[test]
fn update_from_jw_requires_verified_decodable_source() {
    let source = table(1, "教务", true);
    assert!(!jw_update_entry_visible(&source, &[]));
    let mut verified_empty = source.clone();
    verified_empty.jw_school_source_verified = true;
    assert!(
        !jw_update_entry_visible(&verified_empty, &[]),
        "空来源即使 verified 也无入口"
    );
    let mut unverified = source;
    unverified.jw_school_source_json = "{}".into();
    assert!(
        !jw_update_entry_visible(&unverified, &[]),
        "verified=false 恒无入口"
    );
}

// ===== 复制消费契约(jw-1 duplicate_table 单点, 本批零第二份实现) =====

#[derive(Default)]
struct CopyStore {
    tables: Vec<TimeTable>,
    courses: Vec<sleepy_core::model::Course>,
    periods: Vec<PeriodTable>,
    next_id: i64,
    batches: Vec<String>,
}

impl sleepy_jw::pipeline::preview::ScheduleImportStore for CopyStore {
    fn atomic<T>(&mut self, block: impl FnOnce(&mut Self) -> Result<T, String>) -> Result<T, String>
    where
        Self: Sized,
    {
        block(self)
    }
    fn capture_undo(&mut self) {}
    fn begin_undo_batch(&mut self) {
        self.batches.push("begin".into());
    }
    fn end_undo_batch(&mut self) {
        self.batches.push("end".into());
    }
    fn get_table(&mut self, id: i64) -> Option<TimeTable> {
        self.tables.iter().find(|t| t.id == id).cloned()
    }
    fn get_courses(&mut self, table_id: i64) -> Vec<sleepy_core::model::Course> {
        self.courses
            .iter()
            .filter(|c| c.table_id == table_id)
            .cloned()
            .collect()
    }
    fn get_all_courses(&mut self) -> Vec<sleepy_core::model::Course> {
        self.courses.clone()
    }
    fn get_all_tables(&mut self) -> Vec<TimeTable> {
        self.tables.clone()
    }
    fn get_all_period_tables(&mut self) -> Vec<PeriodTable> {
        self.periods.clone()
    }
    fn get_period(&mut self, id: i64) -> Option<PeriodTable> {
        self.periods.iter().find(|p| p.id == id).cloned()
    }
    fn insert_table(&mut self, mut table: TimeTable) -> Result<i64, String> {
        self.next_id += 1;
        table.id = self.next_id;
        self.tables.push(table.clone());
        Ok(table.id)
    }
    fn insert_courses(&mut self, courses: &[sleepy_core::model::Course]) -> Result<(), String> {
        for c in courses {
            self.next_id += 1;
            let mut c = c.clone();
            c.id = self.next_id;
            self.courses.push(c);
        }
        Ok(())
    }
    fn insert_period_table(&mut self, mut period: PeriodTable) -> Result<i64, String> {
        self.next_id += 1;
        period.id = self.next_id;
        self.periods.push(period);
        Ok(self.next_id)
    }
    fn update_table(&mut self, table: TimeTable) -> Result<(), String> {
        if let Some(t) = self.tables.iter_mut().find(|t| t.id == table.id) {
            *t = table;
        }
        Ok(())
    }
    fn update_period(&mut self, period: PeriodTable) -> Result<(), String> {
        if let Some(p) = self.periods.iter_mut().find(|p| p.id == period.id) {
            *p = period;
        }
        Ok(())
    }
    fn delete_courses(&mut self, ids: &[i64]) -> Result<(), String> {
        self.courses.retain(|c| !ids.contains(&c.id));
        Ok(())
    }
    fn update_courses(&mut self, courses: &[sleepy_core::model::Course]) -> Result<(), String> {
        for c in courses {
            if let Some(row) = self.courses.iter_mut().find(|r| r.id == c.id) {
                *row = c.clone();
            }
        }
        Ok(())
    }
    fn set_default(&mut self, _id: i64) -> Result<(), String> {
        Ok(())
    }
    fn now_millis(&mut self) -> i64 {
        1700000000000
    }
}

#[test]
fn confirmed_copy_consumes_jw_duplicate_contract_and_clears_jw_provenance() {
    use sleepy_core::model::Course;
    let mut store = CopyStore {
        next_id: 100,
        ..CopyStore::default()
    };
    store.tables.push(TimeTable {
        id: 1,
        name: "源".into(),
        is_default: true,
        reminder_override: Some(true),
        jw_school_source_json: "{\"schemaVersion\":1}".into(),
        jw_school_source_verified: true,
        ..TimeTable::default()
    });
    store.periods.push(PeriodTable {
        id: 5,
        name: "作息".into(),
        ..PeriodTable::default()
    });
    store.courses.push(Course {
        id: 11,
        table_id: 1,
        group_id: "g1".into(),
        ..Course::default()
    });
    store.courses.push(Course {
        id: 12,
        table_id: 1,
        group_id: "g1".into(),
        ..Course::default()
    });
    store.courses.push(Course {
        id: 13,
        table_id: 1,
        group_id: "g2".into(),
        ..Course::default()
    });

    let new_id = confirm_table_copy(&mut store, 1, "  副本\n")
        .unwrap()
        .expect("复制成功");
    assert!(new_id > 0);
    assert!(table_copy_dialog_closes(Some(new_id)));
    let copy = store.tables.iter().find(|t| t.id == new_id).unwrap();
    assert_eq!("副本", copy.name, "候选先 trim 再落库");
    assert_eq!("", copy.jw_school_source_json, "jw-1 契约: 复制清教务来源");
    assert!(
        !copy.jw_school_source_verified,
        "jw-1 契约: 复制清 verified"
    );
    assert!(!copy.is_default);
    assert_eq!(None, copy.reminder_override);
    assert_eq!(1700000000000, copy.created_at);
    let copied_courses: Vec<Course> = store
        .courses
        .iter()
        .filter(|c| c.table_id == new_id)
        .cloned()
        .collect();
    assert_eq!(3, copied_courses.len());
    let g1_new: Vec<&str> = copied_courses
        .iter()
        .filter(|c| {
            copied_courses
                .iter()
                .filter(|x| x.group_id == c.group_id)
                .count()
                == 2
        })
        .map(|c| c.group_id.as_str())
        .collect();
    assert_eq!(2, g1_new.len(), "同组课共享同一新 UUID");
    assert!(
        copied_courses
            .iter()
            .all(|c| c.group_id != "g1" && c.group_id != "g2"),
        "整组映射新 UUID"
    );
    assert_eq!(vec!["begin", "end"], store.batches, "建表+插课同一撤回批");
    // 源表零改动
    let source = store.tables.iter().find(|t| t.id == 1).unwrap();
    assert_eq!("{\"schemaVersion\":1}", source.jw_school_source_json);
    assert!(source.jw_school_source_verified);
}

#[test]
fn failed_copy_keeps_dialog_open_and_writes_nothing() {
    let mut store = CopyStore {
        next_id: 100,
        ..CopyStore::default()
    };
    store.tables.push(table(1, "课表", true));
    store.periods.push(PeriodTable {
        id: 5,
        name: "作息".into(),
        ..PeriodTable::default()
    });
    // 空白候选 → -2 语义
    assert_eq!(None, confirm_table_copy(&mut store, 1, "   ").unwrap());
    // 全局撞名(含作息表名) → -2 语义
    assert_eq!(None, confirm_table_copy(&mut store, 1, "作息").unwrap());
    // 源不存在 → -1 语义
    assert_eq!(None, confirm_table_copy(&mut store, 99, "新名").unwrap());
    assert_eq!(1, store.tables.len(), "失败零写入");
    assert!(store.batches.is_empty(), "失败不开撤回批");
    assert!(!table_copy_dialog_closes(None));
    assert!(!table_copy_dialog_closes(Some(-2)));
    assert!(!table_copy_dialog_closes(Some(0)));
}
