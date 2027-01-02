//! JwSourceConfirmationOrderTest.kt(6 用例)折算移植:
//! 用例 2/3 → validate_confirmed_weeks(拒绝 < 末课周 / > 366);
//! 用例 4 → 草稿 Codec 检查点往返 + applyNewTableImport 落库字段逐项(P15 字面量);
//! 用例 5 → 无效周数检查点仍可读 + 恢复保留键入文本 + 纠正后落库;
//! 用例 1(Kotlin 源码顺序契约)与 UI 布局坐标断言不可搬, 见报告折算表。

use sleepy_core::format::native_parser::ParseResult;
use sleepy_core::model::{Course, PeriodTable, TimeTable};
use sleepy_core::time_table::parse_time_slot_rows;
use sleepy_jw::catalog::{School, STATUS_SUPPORTED};
use sleepy_jw::course::Course as JwCourse;
use sleepy_jw::draft::{
    restore_draft_config, to_course_entities, validate_confirmed_start_date,
    validate_confirmed_weeks, JwImportDraftCodec, JwImportDraftPeriod, JwImportDraftPhase,
    JwImportDraftSnapshot,
};
use sleepy_jw::pipeline::preview::{
    apply_new_table_import, create_import_preview, ImportPreview, NewTableImportRequest,
    ScheduleImportStore,
};

const METADATA: &str = r#"{"schemaVersion":1,"adapter":{"schoolId":"UJS","adapterId":"UJS_02","name":"研究生","category":"研究生","importUrl":"https://example.edu.cn/yjs"},"config":{"semesterStartDate":null,"semesterTotalWeeks":24,"defaultClassDuration":50,"defaultBreakDuration":0,"firstDayOfWeek":7}}"#;
const INITIAL_TABLE_NAME: &str = "P15 内存恢复课表";
const EDITED_TABLE_NAME: &str = "P15 周数确认后的课表";

fn p15_school() -> School {
    School {
        sort_key: "UJS".into(),
        name: "P15 内存回归学校".into(),
        url: "https://example.edu.cn/yjs".into(),
        ty: Some("sg_asset".into()),
        status: STATUS_SUPPORTED.into(),
        ..School::default()
    }
}

fn p15_course() -> JwCourse {
    JwCourse {
        start_time: "08:00".into(),
        end_time: "08:45".into(),
        ..JwCourse::new("离散数学", "A101", "甲", 1, 1, 1, 1, 16)
    }
}

fn p15_snapshot() -> JwImportDraftSnapshot {
    JwImportDraftSnapshot {
        school: p15_school(),
        courses: vec![p15_course()],
        periods: vec![JwImportDraftPeriod {
            node: 1,
            start: "08:00".into(),
            end: "08:45".into(),
        }],
        term_start_date: "2026-09-07".into(),
        table_name: INITIAL_TABLE_NAME.into(),
        phase: JwImportDraftPhase::ConfigureConfirm,
        term_week_count: 24,
        dated_course_origin: String::new(),
        import_source_json: METADATA.into(),
        selected_sg_adapter_id: "UJS_02".into(),
        ..JwImportDraftSnapshot::default()
    }
}

// ---- 内存 Store(P15 落库断言用) ----

#[derive(Default)]
struct MemStore {
    tables: Vec<TimeTable>,
    courses: Vec<Course>,
    periods: Vec<PeriodTable>,
    next_id: i64,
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
        let result = block(self);
        if result.is_err() {
            self.tables = snapshot.0;
            self.courses = snapshot.1;
            self.periods = snapshot.2;
            self.next_id = snapshot.3;
        }
        result
    }
    fn capture_undo(&mut self) {}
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
        self.tables.clone()
    }
    fn get_all_period_tables(&mut self) -> Vec<PeriodTable> {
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

fn p15_preview(courses: Vec<Course>) -> ImportPreview {
    let parse = ParseResult {
        table_name: INITIAL_TABLE_NAME.into(),
        start_date: "2026-09-07".into(),
        courses,
        time_json: String::new(),
        nodes_per_day: 1,
        dropped_lines: Vec::new(),
        warnings: Vec::new(),
        max_week: 24,
        group_ids_authoritative: false,
        period_table: None,
        import_source_json: METADATA.into(),
        combo_schedule_json: String::new(),
        jw_school_source_json: String::new(),
        undeclared: Default::default(),
    };
    create_import_preview(parse, 0, "", &[], Vec::new(), "")
}

const CONFIRMED_TIME: &str = r#"[{"node":1,"start":"08:00","end":"08:45"}]"#;

fn p15_request(name: &str) -> NewTableImportRequest {
    NewTableImportRequest {
        confirmed_start_date_raw: "2026-09-07".into(),
        confirmed_table_name: name.into(),
        confirmed_time_json: CONFIRMED_TIME.into(),
        bind_period_table_id: None,
        confirmed_smart_config_json: String::new(),
        confirmed_combo_schedule_json: String::new(),
        from_confirmed_jw_import: false,
    }
}

// ---- P15-UI-2 / P15-UI-3: 周数拒绝 ----

#[test]
fn rejects_semester_weeks_before_the_last_course_week() {
    let jw_courses = [p15_course()];
    let err = validate_confirmed_weeks(&jw_courses, "15").unwrap_err();
    assert_eq!(err, "总周数须在 16 至 366 之间");
}

#[test]
fn rejects_semester_weeks_past_366() {
    let jw_courses = [p15_course()];
    let err = validate_confirmed_weeks(&jw_courses, "367").unwrap_err();
    assert_eq!(err, "总周数须在 16 至 366 之间");
    // 边界: 16 与 366 合法。
    assert_eq!(validate_confirmed_weeks(&jw_courses, "16").unwrap(), 16);
    assert_eq!(validate_confirmed_weeks(&jw_courses, "366").unwrap(), 366);
    assert_eq!(validate_confirmed_start_date("2026-09-07"), Ok(()));
    assert_eq!(
        validate_confirmed_start_date("bad").unwrap_err(),
        "日期格式应为YYYY-MM-DD"
    );
}

// ---- P15-UI-4: 检查点编辑 + 落库不改来源钟表 ----

#[test]
fn edited_semester_weeks_checkpoint_and_persist_without_changing_source_clocks() {
    // 检查点: 24→26 编辑 + 改名后 Codec 往返, 来源元数据逐字节保留。
    let mut edited = p15_snapshot();
    edited.term_week_count = 26;
    edited.table_name = EDITED_TABLE_NAME.into();
    let checkpoint = JwImportDraftCodec::from_json(&JwImportDraftCodec::to_json(&edited)).unwrap();
    assert_eq!(checkpoint.import_source_json, METADATA);
    assert_eq!(checkpoint.selected_sg_adapter_id, "UJS_02");
    assert_eq!(checkpoint.phase, JwImportDraftPhase::ConfigureConfirm);
    assert_eq!(checkpoint.term_start_date, "2026-09-07");
    assert_eq!(checkpoint.dated_course_origin, "");
    assert_eq!(
        checkpoint.periods,
        vec![JwImportDraftPeriod {
            node: 1,
            start: "08:00".into(),
            end: "08:45".into()
        }]
    );
    assert_eq!(checkpoint.courses[0].start_time, "08:00");
    assert_eq!(checkpoint.courses[0].end_time, "08:45");

    // 确认后落库。
    let mut store = MemStore::new();
    let entities = to_course_entities(&checkpoint.courses, 0, "#FF6750A4").unwrap();
    let mut preview = p15_preview(entities);
    // 安卓侧确认周数写入 parseResult.maxWeek(ImportSheet.kt:2160 对位)。
    preview.parse_result.max_week = 26;
    let id = apply_new_table_import(&mut store, &preview, p15_request(EDITED_TABLE_NAME)).unwrap();
    let table = store.get_table(id).unwrap();
    assert_eq!(table.name, EDITED_TABLE_NAME);
    assert_eq!(table.start_date, "2026-09-07");
    assert_eq!(table.max_week, 26, "确认周数必须覆盖解析 maxWeek");
    assert_eq!(table.import_source_json, METADATA);
    assert_eq!(table.nodes_per_day, 1);

    let course = store.get_courses(id).pop().unwrap();
    assert_eq!(course.course_name, "离散数学");
    assert_eq!(course.teacher, "甲");
    assert_eq!(course.room, "A101");
    assert_eq!(course.day, 1);
    assert_eq!(course.start_node, 1);
    assert_eq!(course.step, 1);
    assert_eq!(course.start_week, 1);
    assert_eq!(course.end_week, 16);
    assert!(course.own_time);
    assert!(course.is_irregular_time());
    assert_eq!(course.start_time, "08:00");
    assert_eq!(course.end_time, "08:45");

    assert_eq!(store.periods.len(), 1);
    let period_id = table.period_table_id.expect("恢复的自动作息必须落库");
    let period = store.get_period(period_id).unwrap();
    let rows = parse_time_slot_rows(&period.time_json);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].node, 1);
    assert_eq!(rows[0].start, "08:00");
    assert_eq!(rows[0].end, "08:45");
}

// 确认周数覆盖: applyNewTableImport 的 maxWeek = max(确认值经 parse.maxWeek, 课程末周)。
// 安卓侧 confirmedWeeks 写入 parseResult.maxWeek(ImportSheet.kt:2160), 此处以
// parse.max_week=26 对位 — 上面的用例已锁 26; 这里锁课程末周兜底。
#[test]
fn confirmed_max_week_never_below_last_course_week() {
    let mut store = MemStore::new();
    let entities = to_course_entities(&[p15_course()], 0, "#FF6750A4").unwrap();
    let mut preview = p15_preview(entities);
    preview.parse_result.max_week = 10;
    let id = apply_new_table_import(&mut store, &preview, p15_request(INITIAL_TABLE_NAME)).unwrap();
    assert_eq!(store.get_table(id).unwrap().max_week, 16);
}

// ---- P15-UI-5: 无效周数检查点仍可读 + 恢复保留键入文本 ----

#[test]
fn invalid_semester_week_checkpoint_remains_readable_and_keeps_the_typed_value() {
    // 键入 367: termWeekCount 保持上次有效 26? 安卓行为 = 编辑文本入草稿,
    // termWeekCount 只在合法时更新 → 这里以 count=24 + text="367" 对位。
    let mut invalid = p15_snapshot();
    invalid.term_week_text = Some("367".into());
    let recovered = JwImportDraftCodec::from_json(&JwImportDraftCodec::to_json(&invalid))
        .expect("被拒绝的周数编辑必须保留可读检查点");
    assert_eq!(recovered.import_source_json, METADATA);
    assert_eq!(recovered.selected_sg_adapter_id, "UJS_02");
    assert_eq!(
        recovered.periods,
        vec![JwImportDraftPeriod {
            node: 1,
            start: "08:00".into(),
            end: "08:45".into()
        }]
    );
    assert_eq!(recovered.courses[0].start_time, "08:00");
    assert_eq!(recovered.courses[0].end_time, "08:45");

    // 重建恢复: 周数字段回显键入的 367, 表名保留。
    let restored = restore_draft_config(&recovered);
    assert_eq!(restored.term_week_text, "367");
    assert_eq!(restored.table_name, INITIAL_TABLE_NAME);
    // 提交仍被拒绝。
    assert_eq!(
        validate_confirmed_weeks(&recovered.courses, &restored.term_week_text).unwrap_err(),
        "总周数须在 16 至 366 之间"
    );

    // 唯一显式纠正 26 → 落库。
    let mut corrected = recovered;
    corrected.term_week_count = 26;
    corrected.term_week_text = Some("26".into());
    assert_eq!(
        validate_confirmed_weeks(&corrected.courses, "26").unwrap(),
        26
    );
    let mut store = MemStore::new();
    let courses = to_course_entities(&corrected.courses, 0, "#FF6750A4").unwrap();
    let mut preview = p15_preview(courses);
    preview.parse_result.max_week = 26;
    let id = apply_new_table_import(&mut store, &preview, p15_request(INITIAL_TABLE_NAME)).unwrap();
    let table = store.get_table(id).unwrap();
    assert_eq!(table.max_week, 26);
    assert_eq!(table.import_source_json, METADATA);
    let course = store.get_courses(id).pop().unwrap();
    assert_eq!(course.start_time, "08:00");
    assert_eq!(course.end_time, "08:45");
    assert!(course.own_time);
    assert!(course.is_irregular_time());
    let period = store.get_period(table.period_table_id.unwrap()).unwrap();
    let rows = parse_time_slot_rows(&period.time_json);
    assert_eq!(rows.len(), 1);
    assert_eq!(
        (rows[0].node, rows[0].start.as_str(), rows[0].end.as_str()),
        (1, "08:00", "08:45")
    );
}

// ---- 恢复回退链(JwImportActivity.kt:656-705) ----

#[test]
fn restore_fallback_chain_text_then_count_then_course_end_week() {
    let mut snap = p15_snapshot();
    snap.term_week_text = Some("00024".into());
    assert_eq!(restore_draft_config(&snap).term_week_text, "00024");
    assert_eq!(restore_draft_config(&snap).term_week_count, 24);
    snap.term_week_text = None;
    assert_eq!(restore_draft_config(&snap).term_week_text, "24");
    snap.term_week_count = 0;
    assert_eq!(restore_draft_config(&snap).term_week_text, "16");
    snap.courses.clear();
    assert_eq!(restore_draft_config(&snap).term_week_text, "");
    assert_eq!(restore_draft_config(&snap).term_week_count, 0);
    // 空白表名 → 教务导入 - {school.name}; 绑定重置 -1。
    snap.table_name = "  ".into();
    let restored = restore_draft_config(&snap);
    assert_eq!(restored.table_name, "教务导入 - P15 内存回归学校");
    assert_eq!(restored.bind_period_table_id, -1);
    assert!(restored.active_import);
}
