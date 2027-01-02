//! ImportPreviewTest.kt(4 用例)逐条移植 + verified 位生命周期三清零点契约
//! (备份副本 ScheduleRepository.kt:167 / 表复制 ScheduleViewModel.kt:515 /
//! 导出回读不携带 verified) + applyCourseImport 全冲突报错 + applyNewTableImport
//! verified 唯一写入条件(ImportSheet.kt:2164-2165)。

use chrono::NaiveDate;

use sleepy_core::format::native_parser::ParseResult;
use sleepy_core::model::{Course, PeriodTable, TimeTable};
use sleepy_jw::pipeline::preview::{
    append_imported_courses, apply_course_import, apply_new_table_import, build_import_preview,
    create_import_preview, duplicate_table, import_new_table, ImportDecision,
    NewTableImportRequest, ScheduleImportStore,
};

fn course(name: &str, node: i32, week: i32) -> Course {
    Course {
        group_id: String::new(),
        table_id: 42,
        course_name: name.to_string(),
        day: 1,
        start_node: node,
        step: 2,
        start_week: week,
        end_week: week + 3,
        week_type: 0,
        color: "#FF6750A4".into(),
        ..Course::default()
    }
}

fn parsed(courses: Vec<Course>) -> ParseResult {
    ParseResult {
        table_name: "Imported".into(),
        start_date: "2026-09-07".into(),
        courses,
        time_json: String::new(),
        nodes_per_day: 14,
        dropped_lines: Vec::new(),
        warnings: Vec::new(),
        max_week: 22,
        group_ids_authoritative: false,
        period_table: None,
        import_source_json: String::new(),
        combo_schedule_json: String::new(),
        jw_school_source_json: String::new(),
        undeclared: Default::default(),
    }
}

// ---- ImportPreviewTest ----

#[test]
fn existing_table_remains_the_append_target_and_imported_metadata_is_preserved() {
    let incoming = parsed(vec![course("New", 13, 1)]);
    let existing = vec![course("Existing", 1, 1)];
    let preview = create_import_preview(
        incoming.clone(),
        42,
        "Current semester",
        &existing,
        Vec::new(),
        "",
    );
    assert_eq!(preview.target_table_id, 42);
    assert_eq!(preview.target_table_name, "Current semester");
    assert_eq!(preview.parse_result.courses, incoming.courses);
    assert_eq!(preview.parse_result.table_name, "Imported");
    assert_eq!(preview.existing_courses, existing);
    assert_eq!(preview.clean_count(), 1);
    assert_eq!(preview.conflict_count(), 0);
}

#[test]
fn one_incoming_course_overlapping_several_existing_courses_counts_only_once() {
    let overlap = course("Overlap", 2, 1);
    let free = course("Free", 5, 1);
    let preview = create_import_preview(
        parsed(vec![overlap.clone(), free.clone()]),
        42,
        "Current semester",
        &[course("Existing A", 1, 1), course("Existing B", 3, 1)],
        Vec::new(),
        "",
    );
    assert_eq!(preview.incoming_count(), 2);
    assert_eq!(preview.conflict_count(), 1);
    assert_eq!(preview.clean_count(), 1);
    assert_eq!(preview.conflicts.len(), 1);
    assert_eq!(preview.conflicts[0].incoming, overlap);
    // 保留冲突课程时仍必须能看到完整源。
    assert_eq!(preview.parse_result.courses, vec![overlap, free]);
}

#[test]
fn courses_in_different_weeks_days_or_nodes_stay_appendable() {
    let preview = create_import_preview(
        parsed(vec![
            course("Later weeks", 1, 5),
            Course {
                day: 2,
                ..course("Next day", 1, 1)
            },
            course("Later nodes", 3, 1),
        ]),
        42,
        "Current semester",
        &[course("Existing", 1, 1)],
        Vec::new(),
        "",
    );
    assert_eq!(preview.clean_count(), 3);
    assert!(preview.conflicts.is_empty());
}

#[test]
fn first_import_keeps_the_no_target_state_for_the_new_table_only_dialog() {
    let preview = create_import_preview(
        parsed(vec![course("New", 1, 1)]),
        0,
        "",
        &[],
        Vec::new(),
        "",
    );
    assert_eq!(preview.target_table_id, 0);
    assert_eq!(preview.incoming_count(), 1);
    assert!(preview.existing_courses.is_empty());
    assert!(preview.conflicts.is_empty());
}

// ---- 内存 Store(测试替身: 真实 Vec 状态 + 事务快照回滚) ----

#[derive(Default)]
struct MemStore {
    tables: Vec<TimeTable>,
    courses: Vec<Course>,
    periods: Vec<PeriodTable>,
    next_id: i64,
    undo_captured: usize,
    in_atomic: bool,
    require_atomic_name_reads: bool,
}

impl MemStore {
    fn new() -> Self {
        Self {
            next_id: 100,
            ..Self::default()
        }
    }
    fn alloc(&mut self) -> i64 {
        self.next_id += 1;
        self.next_id
    }
}

impl ScheduleImportStore for MemStore {
    fn atomic<T>(&mut self, block: impl FnOnce(&mut Self) -> Result<T, String>) -> Result<T, String>
    where
        Self: Sized,
    {
        let snapshot = (
            self.tables.clone(),
            self.courses.clone(),
            self.periods.clone(),
            self.next_id,
        );
        let was_in_atomic = self.in_atomic;
        self.in_atomic = true;
        let result = block(self);
        self.in_atomic = was_in_atomic;
        if result.is_err() {
            self.tables = snapshot.0;
            self.courses = snapshot.1;
            self.periods = snapshot.2;
            self.next_id = snapshot.3;
        }
        result
    }
    fn capture_undo(&mut self) {
        self.undo_captured += 1;
    }
    fn get_table(&mut self, id: i64) -> Option<TimeTable> {
        self.tables.iter().find(|t| t.id == id).cloned()
    }
    fn get_courses(&mut self, table_id: i64) -> Vec<Course> {
        self.courses
            .iter()
            .filter(|c| c.table_id == table_id)
            .cloned()
            .collect()
    }
    fn get_all_courses(&mut self) -> Vec<Course> {
        self.courses.clone()
    }
    fn get_all_tables(&mut self) -> Vec<TimeTable> {
        assert!(!self.require_atomic_name_reads || self.in_atomic);
        self.tables.clone()
    }
    fn get_all_period_tables(&mut self) -> Vec<PeriodTable> {
        assert!(!self.require_atomic_name_reads || self.in_atomic);
        self.periods.clone()
    }
    fn get_period(&mut self, id: i64) -> Option<PeriodTable> {
        self.periods.iter().find(|p| p.id == id).cloned()
    }
    fn insert_table(&mut self, mut table: TimeTable) -> Result<i64, String> {
        table.id = self.alloc();
        self.tables.push(table.clone());
        Ok(table.id)
    }
    fn insert_courses(&mut self, courses: &[Course]) -> Result<(), String> {
        for c in courses {
            let mut c = c.clone();
            c.id = self.alloc();
            self.courses.push(c);
        }
        Ok(())
    }
    fn insert_period_table(&mut self, mut period: PeriodTable) -> Result<i64, String> {
        period.id = self.alloc();
        self.periods.push(period.clone());
        Ok(period.id)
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
    fn update_courses(&mut self, courses: &[Course]) -> Result<(), String> {
        for c in courses {
            if let Some(row) = self.courses.iter_mut().find(|r| r.id == c.id) {
                *row = c.clone();
            }
        }
        Ok(())
    }
    fn set_default(&mut self, id: i64) -> Result<(), String> {
        for t in &mut self.tables {
            t.is_default = t.id == id;
        }
        Ok(())
    }
    fn now_millis(&mut self) -> i64 {
        1_700_000_000_000
    }
}

fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 9, 7).unwrap()
}

fn verified_table(id: i64) -> TimeTable {
    TimeTable {
        id,
        name: "当前学期".into(),
        start_date: "2026-09-07".into(),
        jw_school_source_json: "{\"schemaVersion\":1}".into(),
        jw_school_source_verified: true,
        ..TimeTable::default()
    }
}

#[test]
fn new_import_names_period_before_table_using_current_transaction_names() {
    // Android b356e2349 ScheduleRepository.kt:282-294 + NewTableImport.kt:27-32:
    // 作息先写并预留原始 A, 课表再看到新作息。TimeTableUtils.kt:1219-1231
    // 同时跳过 A2/A(2) 两种历史占用。期望值按该调用顺序推导。
    for (table_names, period_names, expected_period, expected_table) in [
        (vec![], vec![], "A2", "A"),
        (vec!["A"], vec![], "A2", "A3"),
        (vec![], vec!["A"], "A2", "A3"),
        (vec!["A"], vec!["A(2)"], "A3", "A4"),
    ] {
        let mut store = MemStore::new();
        store.require_atomic_name_reads = true;
        store.tables = table_names
            .into_iter()
            .enumerate()
            .map(|(i, name)| TimeTable {
                id: i as i64 + 1,
                name: name.into(),
                ..TimeTable::default()
            })
            .collect();
        store.periods = period_names
            .into_iter()
            .enumerate()
            .map(|(i, name)| PeriodTable {
                id: i as i64 + 1,
                name: name.into(),
                ..PeriodTable::default()
            })
            .collect();
        let old_tables = store.tables.clone();
        let old_periods = store.periods.clone();
        let id = import_new_table(
            &mut store,
            TimeTable {
                name: "A".into(),
                ..TimeTable::default()
            },
            vec![course("New", 1, 1)],
            Some(PeriodTable {
                name: "A".into(),
                ..PeriodTable::default()
            }),
            None,
            false,
        )
        .unwrap();
        let table = store.get_table(id).unwrap();
        assert_eq!(table.name, expected_table);
        let period = store.get_period(table.period_table_id.unwrap()).unwrap();
        assert_eq!(period.name, expected_period);
        for old in old_tables {
            assert_eq!(store.get_table(old.id), Some(old));
        }
        for old in old_periods {
            assert_eq!(store.get_period(old.id), Some(old));
        }
    }
}

#[test]
fn new_import_with_binding_names_only_the_inserted_table() {
    // Android NewTableImport.kt:31 在 bindingId 非空时不调用 insertPeriod。
    let mut store = MemStore::new();
    store.require_atomic_name_reads = true;
    store.tables.push(TimeTable {
        id: 1,
        name: "A".into(),
        ..TimeTable::default()
    });
    store.periods.push(PeriodTable {
        id: 7,
        name: "A2".into(),
        ..PeriodTable::default()
    });
    let original_period = store.periods[0].clone();
    let id = import_new_table(
        &mut store,
        TimeTable {
            name: "A".into(),
            ..TimeTable::default()
        },
        vec![course("New", 1, 1)],
        Some(PeriodTable {
            name: "A3".into(),
            ..PeriodTable::default()
        }),
        Some(7),
        false,
    )
    .unwrap();
    let table = store.get_table(id).unwrap();
    assert_eq!(table.name, "A3");
    assert_eq!(table.period_table_id, Some(7));
    assert_eq!(store.periods, vec![original_period]);
}

// ---- verified 清零点一: 备份副本(ScheduleRepository.kt:167) ----

#[test]
fn backup_copy_clears_jw_source_and_verified_bit() {
    let mut store = MemStore::new();
    store.tables.push(verified_table(42));
    store.courses.push(Course {
        id: 1,
        table_id: 42,
        ..course("Existing", 1, 1)
    });
    let incoming = vec![course("Incoming", 5, 1)];
    let added = append_imported_courses(
        &mut store,
        42,
        &incoming,
        "",
        12,
        true,
        false,
        false,
        "当前学期-备份",
        today(),
    )
    .unwrap();
    assert_eq!(added, 1);
    let backup = store
        .tables
        .iter()
        .find(|t| t.name == "当前学期-备份")
        .expect("备份表必须存在");
    assert_eq!(backup.jw_school_source_json, "");
    assert!(!backup.jw_school_source_verified);
    assert!(!backup.is_default);
    // 原表 verified 不受备份影响。
    assert!(store.get_table(42).unwrap().jw_school_source_verified);
}

#[test]
fn backup_disabled_creates_no_copy() {
    let mut store = MemStore::new();
    store.tables.push(verified_table(42));
    let added = append_imported_courses(
        &mut store,
        42,
        &[course("Incoming", 5, 1)],
        "",
        12,
        false,
        false,
        false,
        "x",
        today(),
    )
    .unwrap();
    assert_eq!(added, 1);
    assert_eq!(store.tables.len(), 1);
}

// ---- verified 清零点二: 表复制(ScheduleViewModel.kt:515) ----

#[test]
fn duplicate_table_clears_jw_source_and_verified_bit() {
    let mut store = MemStore::new();
    store.tables.push(verified_table(42));
    store.courses.push(Course {
        id: 1,
        group_id: "g1".into(),
        table_id: 42,
        ..course("Existing", 1, 1)
    });
    let new_id = duplicate_table(&mut store, 42, "副本")
        .unwrap()
        .expect("复制必须成功");
    let copied = store.get_table(new_id).unwrap();
    assert_eq!(copied.jw_school_source_json, "");
    assert!(!copied.jw_school_source_verified);
    assert!(!copied.is_default);
    assert_eq!(copied.reminder_override, None);
    // 复制行组 id 必须全部重新生成。
    let copied_rows = store.get_courses(new_id);
    assert_eq!(copied_rows.len(), 1);
    assert_ne!(copied_rows[0].group_id, "g1");
    assert!(store.get_table(42).unwrap().jw_school_source_verified);
}

#[test]
fn duplicate_table_rejects_taken_or_blank_name() {
    let mut store = MemStore::new();
    store.tables.push(verified_table(42));
    assert_eq!(duplicate_table(&mut store, 42, "  ").unwrap(), None);
    assert_eq!(duplicate_table(&mut store, 42, "当前学期").unwrap(), None);
    assert_eq!(duplicate_table(&mut store, 99, "新名").unwrap(), None);
}

// ---- verified 清零点三: 导出回读(文件导入永不 verified) ----

#[test]
fn export_round_trip_never_sets_verified_bit() {
    // 导出侧保留 jwSchoolSourceJson 供追溯, 但 ParseResult 不携带 verified 位;
    // 文件导入落库走 applyNewTableImport(fromConfirmedJwImport=false)。
    let mut store = MemStore::new();
    let mut parse = parsed(vec![course("New", 1, 1)]);
    parse.jw_school_source_json = "{\"schemaVersion\":1,\"sourceType\":\"jw\"}".into();
    let preview = create_import_preview(parse, 0, "", &[], Vec::new(), "");
    let id = apply_new_table_import(
        &mut store,
        &preview,
        NewTableImportRequest {
            confirmed_start_date_raw: "2026-09-07".into(),
            confirmed_table_name: "文件导入".into(),
            confirmed_time_json: String::new(),
            bind_period_table_id: None,
            confirmed_smart_config_json: String::new(),
            confirmed_combo_schedule_json: String::new(),
            from_confirmed_jw_import: false,
        },
    )
    .unwrap();
    let table = store.get_table(id).unwrap();
    assert_eq!(
        table.jw_school_source_json,
        "{\"schemaVersion\":1,\"sourceType\":\"jw\"}"
    );
    assert!(
        !table.jw_school_source_verified,
        "文件导入路径永不置 verified"
    );
}

// ---- verified 唯一写入条件(ImportSheet.kt:2164-2165) ----

#[test]
fn confirmed_jw_import_sets_verified_only_with_nonblank_source() {
    let mut store = MemStore::new();
    let mut parse = parsed(vec![course("New", 1, 1)]);
    parse.jw_school_source_json = "{\"schemaVersion\":1,\"sourceType\":\"jw\"}".into();
    let preview = create_import_preview(parse.clone(), 0, "", &[], Vec::new(), "");
    let id = apply_new_table_import(
        &mut store,
        &preview,
        NewTableImportRequest {
            confirmed_start_date_raw: "2026-09-09".into(),
            confirmed_table_name: "  ".into(),
            confirmed_time_json: String::new(),
            bind_period_table_id: None,
            confirmed_smart_config_json: String::new(),
            confirmed_combo_schedule_json: String::new(),
            from_confirmed_jw_import: true,
        },
    )
    .unwrap();
    let table = store.get_table(id).unwrap();
    assert!(table.jw_school_source_verified);
    assert_eq!(table.name, "默认");
    // 开学日归一到周一: 2026-09-09(周三) → 2026-09-07。
    assert_eq!(table.start_date, "2026-09-07");
    assert!(table.is_default, "首表必须默认");

    // 同源为空 → 即使 fromConfirmedJwImport=true 也不置位。
    let mut empty_parse = parse;
    empty_parse.jw_school_source_json = "  ".into();
    let preview2 = create_import_preview(empty_parse, 0, "", &[], Vec::new(), "");
    let id2 = apply_new_table_import(
        &mut store,
        &preview2,
        NewTableImportRequest {
            confirmed_start_date_raw: "2026-09-07".into(),
            confirmed_table_name: "第二表".into(),
            confirmed_time_json: String::new(),
            bind_period_table_id: None,
            confirmed_smart_config_json: String::new(),
            confirmed_combo_schedule_json: String::new(),
            from_confirmed_jw_import: true,
        },
    )
    .unwrap();
    assert!(!store.get_table(id2).unwrap().jw_school_source_verified);
    assert!(!store.get_table(id2).unwrap().is_default);
}

// ---- applyCourseImport 决策链 ----

#[test]
fn apply_course_import_all_conflicts_reports_error_and_changes_nothing() {
    let mut store = MemStore::new();
    store.tables.push(verified_table(42));
    store.courses.push(Course {
        id: 1,
        table_id: 42,
        ..course("Existing", 1, 1)
    });
    let parse = parsed(vec![course("Overlap", 1, 1)]);
    let preview = build_import_preview(&mut store, parse, 42, today()).unwrap();
    let err =
        apply_course_import(&mut store, &preview, ImportDecision::default(), today()).unwrap_err();
    assert_eq!(err, "没有可追加课程，全部与现有课表冲突");
    assert_eq!(store.courses.len(), 1);
    assert_eq!(store.tables.len(), 1);
}

#[test]
fn apply_course_import_appends_clean_courses_and_backs_up() {
    let mut store = MemStore::new();
    store.tables.push(verified_table(42));
    store.courses.push(Course {
        id: 1,
        table_id: 42,
        ..course("Existing", 1, 1)
    });
    let parse = parsed(vec![course("Overlap", 1, 1), course("Free", 5, 1)]);
    let preview = build_import_preview(&mut store, parse, 42, today()).unwrap();
    apply_course_import(&mut store, &preview, ImportDecision::default(), today()).unwrap();
    let rows = store.get_courses(42);
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().any(|c| c.course_name == "Free"));
    assert!(store.tables.iter().any(|t| t.name == "当前学期-备份"));
}

#[test]
fn build_import_preview_missing_table_reports_no_table() {
    let mut store = MemStore::new();
    let err = build_import_preview(&mut store, parsed(vec![]), 42, today()).unwrap_err();
    assert_eq!(err, "暂无课表");
}

#[test]
fn multi_location_warnings_group_by_group_id_with_two_distinct_rooms() {
    let mut store = MemStore::new();
    store.tables.push(verified_table(42));
    let mut a = course("英语", 1, 1);
    a.group_id = "g1".into();
    a.room = " A101 ".into();
    let mut b = Course {
        day: 2,
        ..a.clone()
    };
    b.room = "A102".into();
    let mut dup = Course {
        day: 3,
        ..a.clone()
    };
    dup.room = "A101".into();
    let preview = build_import_preview(&mut store, parsed(vec![a, b, dup]), 42, today()).unwrap();
    assert_eq!(
        preview.multi_location_warnings,
        vec!["「英语」有 2 个不同上课地点,导入后会作为独立节次展示".to_string()]
    );
}
