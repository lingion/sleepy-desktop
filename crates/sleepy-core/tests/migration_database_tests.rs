//! MigrationDatabaseCodecTest.kt + JwSchoolSourceBackupTest.kt 直译 (基线 b356e2349)。
//! DTO 缺 jwSchoolSourceVerified 列 = 安卓现状缺陷 1:1 保留 (台账 android-backup-dto-gap)。
//! Fake DAO 模拟 Room autoGenerate: id==0 自增, id!=0 保留显式 id (REPLACE)。

use indexmap::IndexMap;

use sleepy_core::migration::database::{
    self, CourseRow, DatabaseSnapshot, ImportDraftRow, PeriodTableRow, TimeTableRow,
};
use sleepy_core::migration::MigrationModule;
use sleepy_core::model::{Course, ImportDraft, PeriodTable, TimeTable};
use sleepy_core::time_table::DEFAULT_TIME_JSON;

// ── Fake DAO 面 (Room autoGenerate 语义) ──

#[derive(Default)]
pub struct FakeCourseDao {
    pub rows: IndexMap<i64, Course>,
    next_id: i64,
}

impl FakeCourseDao {
    fn new() -> Self {
        Self {
            rows: IndexMap::new(),
            next_id: 1,
        }
    }
}

impl database::CourseDao for FakeCourseDao {
    fn insert(&mut self, course: Course) -> i64 {
        let id = if course.id == 0 {
            let id = self.next_id;
            self.next_id += 1;
            id
        } else {
            course.id
        };
        self.rows.insert(id, Course { id, ..course });
        id
    }
    fn insert_keep_id(&mut self, course: Course) -> i64 {
        let id = course.id;
        self.rows.insert(id, course);
        id
    }
    fn delete_all(&mut self) {
        self.rows.clear();
    }
    fn get_all(&self) -> Vec<Course> {
        self.rows.values().cloned().collect()
    }
}

#[derive(Default)]
pub struct FakeTimeTableDao {
    pub rows: IndexMap<i64, TimeTable>,
    next_id: i64,
}

impl FakeTimeTableDao {
    fn new() -> Self {
        Self {
            rows: IndexMap::new(),
            next_id: 1,
        }
    }
    fn get_default(&self) -> Option<TimeTable> {
        // TimeTableDao.getDefault = WHERE isDefault=1 LIMIT 1 (无 ORDER BY, 首行序)
        self.rows.values().find(|t| t.is_default).cloned()
    }
}

impl database::TimeTableDao for FakeTimeTableDao {
    fn insert(&mut self, table: TimeTable) -> i64 {
        let id = if table.id == 0 {
            let id = self.next_id;
            self.next_id += 1;
            id
        } else {
            table.id
        };
        self.rows.insert(id, TimeTable { id, ..table });
        id
    }
    fn insert_all(&mut self, tables: Vec<TimeTable>) {
        for t in tables {
            self.insert(t);
        }
    }
    fn delete_all(&mut self) {
        self.rows.clear();
    }
    fn get_all(&self) -> Vec<TimeTable> {
        self.rows.values().cloned().collect()
    }
}

#[derive(Default)]
pub struct FakePeriodTableDao {
    pub rows: IndexMap<i64, PeriodTable>,
    next_id: i64,
}

impl FakePeriodTableDao {
    fn new() -> Self {
        Self {
            rows: IndexMap::new(),
            next_id: 1,
        }
    }
}

impl database::PeriodTableDao for FakePeriodTableDao {
    fn insert(&mut self, table: PeriodTable) -> i64 {
        let id = if table.id == 0 {
            let id = self.next_id;
            self.next_id += 1;
            id
        } else {
            table.id
        };
        self.rows.insert(id, PeriodTable { id, ..table });
        id
    }
    fn insert_all(&mut self, tables: Vec<PeriodTable>) {
        for t in tables {
            self.insert(t);
        }
    }
    fn delete_all(&mut self) {
        self.rows.clear();
    }
    fn get_all(&self) -> Vec<PeriodTable> {
        self.rows.values().cloned().collect()
    }
}

#[derive(Default)]
pub struct FakeImportDraftDao {
    pub rows: IndexMap<String, ImportDraft>,
}

impl FakeImportDraftDao {
    fn new() -> Self {
        Self::default()
    }
}

impl database::ImportDraftDao for FakeImportDraftDao {
    fn upsert(&mut self, draft: ImportDraft) {
        self.rows.insert(draft.id.clone(), draft);
    }
    fn delete_all(&mut self) {
        self.rows.clear();
    }
    fn get_all(&self) -> Vec<ImportDraft> {
        self.rows.values().cloned().collect()
    }
}

struct Daos {
    course: FakeCourseDao,
    time: FakeTimeTableDao,
    period: FakePeriodTableDao,
    draft: FakeImportDraftDao,
}

impl Daos {
    fn new() -> Self {
        Self {
            course: FakeCourseDao::new(),
            time: FakeTimeTableDao::new(),
            period: FakePeriodTableDao::new(),
            draft: FakeImportDraftDao::new(),
        }
    }
}

fn sample_course(table_id: i64, name: &str) -> Course {
    Course {
        id: 101,
        group_id: "g1".into(),
        table_id,
        course_name: name.into(),
        teacher: "张三".into(),
        room: "11#301".into(),
        note: String::new(),
        alias: "math".into(),
        day: 1,
        start_node: 1,
        step: 2,
        start_week: 1,
        end_week: 16,
        week_type: 1,
        color: "#FF6750A4".into(),
        color_mode: 2,
        own_time: false,
        is_irregular_node: true,
        start_time: "08:00".into(),
        end_time: "09:40".into(),
        credit: 3.5,
        level: 1,
        fixed_date: None,
        selected_weeks: String::new(),
    }
}

fn sample_snapshot() -> DatabaseSnapshot {
    DatabaseSnapshot {
        period_tables: vec![PeriodTableRow {
            id: 9,
            name: "默认作息".into(),
            time_json: "[{}]".into(),
            created_at: 1,
            updated_at: 2,
            ..PeriodTableRow::defaults()
        }],
        time_tables: vec![TimeTableRow {
            id: 5,
            name: "大三上".into(),
            start_date: "2026-09-01".into(),
            time_json: "[]".into(),
            color: "#FF6750A4".into(),
            created_at: 3,
            period_table_id: Some(9),
            ..TimeTableRow::defaults()
        }],
        courses: vec![CourseRow {
            id: 101,
            group_id: "g1".into(),
            table_id: 5,
            course_name: "高数".into(),
            day: 1,
            start_node: 1,
            step: 2,
            start_week: 1,
            end_week: 16,
            color: "#FF6750A4".into(),
            ..CourseRow::defaults()
        }],
        import_drafts: vec![ImportDraftRow {
            id: "draft-1".into(),
            payload_json: "{}".into(),
            created_at: 4,
            updated_at: 5,
            ..ImportDraftRow::defaults()
        }],
    }
}

#[test]
fn entity_to_row_and_back_preserves_every_course_field() {
    let entity = sample_course(5, "高数");
    let roundtrip = database::course_from_row(&database::course_to_row(&entity));
    assert_eq!(entity, roundtrip);
}

#[test]
fn entity_to_row_and_back_preserves_every_time_table_field_except_verified_gap() {
    let entity = TimeTable {
        id: 7,
        name: "T".into(),
        start_date: "2026-09-01".into(),
        jw_school_source_json: "{}".into(),
        jw_school_source_verified: true, // 缺陷: 备份后丢 true
        ..Default::default()
    };
    let roundtrip = database::time_table_from_row(&database::time_table_to_row(&entity));
    let mut expected = entity.clone();
    expected.jw_school_source_verified = false;
    assert_eq!(expected, roundtrip);
}

#[test]
fn json_roundtrip_preserves_snapshot() {
    let snapshot = sample_snapshot();
    let text = database::encode(&snapshot);
    let decoded = database::decode(&text).unwrap();
    assert_eq!(snapshot, decoded);
    assert_eq!(decoded.time_tables[0].period_table_id, Some(9));
    assert_eq!(decoded.courses[0].table_id, 5);
    assert_eq!(decoded.import_drafts[0].id, "draft-1");
}

#[test]
fn collect_reads_all_four_tables() {
    let mut daos = Daos::new();
    database::PeriodTableDao::insert(
        &mut daos.period,
        PeriodTable {
            name: "作息".into(),
            time_json: "[]".into(),
            created_at: 1,
            updated_at: 1,
            ..Default::default()
        },
    );
    database::TimeTableDao::insert(
        &mut daos.time,
        TimeTable {
            name: "表".into(),
            start_date: "2026-09-01".into(),
            time_json: "[]".into(),
            created_at: 1,
            ..Default::default()
        },
    );
    database::CourseDao::insert(
        &mut daos.course,
        Course {
            id: 0,
            ..sample_course(1, "高数")
        },
    );
    database::ImportDraftDao::upsert(
        &mut daos.draft,
        ImportDraft {
            id: "d".into(),
            payload_json: "{}".into(),
            created_at: 1,
            updated_at: 1,
            source_type: String::new(),
            source_url: String::new(),
        },
    );

    let snapshot = database::collect(&daos.course, &daos.time, &daos.period, &daos.draft);
    assert_eq!(snapshot.period_tables.len(), 1);
    assert_eq!(snapshot.time_tables.len(), 1);
    assert_eq!(snapshot.courses.len(), 1);
    assert_eq!(snapshot.import_drafts.len(), 1);
}

#[test]
fn overwrite_restores_original_ids_and_relations() {
    let snapshot = sample_snapshot();
    let mut daos = Daos::new();
    // 本机已有脏数据, 应被清空
    database::CourseDao::insert(
        &mut daos.course,
        Course {
            id: 500,
            ..sample_course(99, "高数")
        },
    );
    database::TimeTableDao::insert(
        &mut daos.time,
        TimeTable {
            id: 500,
            name: "旧表".into(),
            start_date: String::new(),
            time_json: "[]".into(),
            created_at: 1,
            ..Default::default()
        },
    );

    database::apply_overwrite(
        &snapshot,
        &mut daos.course,
        &mut daos.time,
        &mut daos.period,
        &mut daos.draft,
    );

    assert_eq!(
        daos.period.rows.keys().copied().collect::<Vec<_>>(),
        vec![9]
    );
    assert_eq!(daos.time.rows.keys().copied().collect::<Vec<_>>(), vec![5]);
    assert_eq!(daos.time.rows[&5].period_table_id, Some(9));
    assert_eq!(
        daos.course.rows.keys().copied().collect::<Vec<_>>(),
        vec![101]
    );
    assert_eq!(daos.course.rows[&101].table_id, 5);
    assert_eq!(
        daos.draft.rows.keys().cloned().collect::<Vec<_>>(),
        vec!["draft-1"]
    );
}

#[test]
fn merge_remaps_ids_so_package_rows_never_collide_with_local_rows() {
    let snapshot = sample_snapshot();
    let mut daos = Daos::new();
    // 本机与包内完全同 id
    database::PeriodTableDao::insert(
        &mut daos.period,
        PeriodTable {
            id: 9,
            name: "本地作息".into(),
            time_json: "[]".into(),
            created_at: 1,
            updated_at: 1,
            ..Default::default()
        },
    );
    database::TimeTableDao::insert(
        &mut daos.time,
        TimeTable {
            id: 5,
            name: "本地表".into(),
            start_date: String::new(),
            time_json: "[]".into(),
            created_at: 1,
            ..Default::default()
        },
    );
    database::CourseDao::insert(
        &mut daos.course,
        Course {
            id: 101,
            ..sample_course(5, "本地课")
        },
    );

    database::apply_merge(
        &snapshot,
        &mut daos.course,
        &mut daos.time,
        &mut daos.period,
        &mut daos.draft,
    );

    // 本机数据原样保留
    assert_eq!(daos.period.rows[&9].name, "本地作息");
    assert_eq!(daos.time.rows[&5].name, "本地表");
    assert_eq!(daos.course.rows[&101].course_name, "本地课");
    // 包内行全部落在新 id 上, FK 重映射
    let new_period_id = *daos.period.rows.keys().find(|k| **k != 9).unwrap();
    let new_table_id = *daos.time.rows.keys().find(|k| **k != 5).unwrap();
    let new_course_id = *daos.course.rows.keys().find(|k| **k != 101).unwrap();
    assert_eq!(
        daos.time.rows[&new_table_id].period_table_id,
        Some(new_period_id)
    );
    assert_eq!(daos.course.rows[&new_course_id].table_id, new_table_id);
    assert_eq!(daos.course.rows[&new_course_id].course_name, "高数");
}

#[test]
fn merge_skips_orphan_course_whose_table_is_not_in_package() {
    let mut snapshot = sample_snapshot();
    snapshot.courses = vec![CourseRow {
        table_id: 404,
        ..snapshot.courses[0].clone()
    }];
    snapshot.time_tables.clear();
    snapshot.period_tables.clear();
    let mut daos = Daos::new();

    database::apply_merge(
        &snapshot,
        &mut daos.course,
        &mut daos.time,
        &mut daos.period,
        &mut daos.draft,
    );

    assert_eq!(daos.course.rows.len(), 0);
    assert!(daos.time.get_default().is_none());
}

#[test]
fn merge_keeps_local_automatic_selection_and_does_not_import_enabled_overrides() {
    let mut daos = Daos::new();
    let local_id = database::TimeTableDao::insert(
        &mut daos.time,
        TimeTable {
            name: "Local".into(),
            start_date: String::new(),
            is_default: true,
            ..Default::default()
        },
    );
    let mut snapshot = sample_snapshot();
    for row in &mut snapshot.time_tables {
        row.reminder_enabled = true;
        row.reminder_override = Some(true);
        row.is_default = true;
    }
    database::apply_merge(
        &snapshot,
        &mut daos.course,
        &mut daos.time,
        &mut daos.period,
        &mut daos.draft,
    );
    let all = database::TimeTableDao::get_all(&daos.time);
    // resolveReminderTableScope (ReminderTableScope.kt:6-19) 直译消费断言
    let resolved = resolve_reminder_table_scope(&all, Some(local_id));
    assert_eq!(
        resolved
            .iter()
            .filter(|t| t.reminder_enabled)
            .map(|t| t.id)
            .collect::<Vec<_>>(),
        vec![local_id]
    );
    assert_eq!(
        all.iter()
            .filter(|t| t.is_default)
            .map(|t| t.id)
            .collect::<Vec<_>>(),
        vec![local_id]
    );
}

/// ReminderTableScope.kt 测试辅助直译 (仅作本测试断言消费, 生产接缝归 repository 批)。
fn resolve_reminder_table_scope(
    tables: &[TimeTable],
    selected_table_id: Option<i64>,
) -> Vec<TimeTable> {
    let customized = tables.iter().any(|t| t.reminder_override.is_some());
    let selected = tables
        .iter()
        .find(|t| Some(t.id) == selected_table_id)
        .or_else(|| tables.iter().find(|t| t.is_default))
        .or_else(|| tables.first());
    tables
        .iter()
        .map(|t| {
            let enabled = if customized {
                t.reminder_override == Some(true)
            } else {
                Some(t.id) == selected.map(|s| s.id) && t.reminder_enabled
            };
            TimeTable {
                reminder_enabled: enabled,
                ..t.clone()
            }
        })
        .collect()
}

// ── JwSchoolSourceBackupTest.kt 缺口保留对照锚 ──

#[test]
fn database_backup_codec_preserves_jw_school_source_but_drops_verified() {
    let source = r#"{"schemaVersion":1,"sourceType":"jw"}"#;
    let table = TimeTable {
        name: "备份课表".into(),
        start_date: "2026-09-07".into(),
        jw_school_source_json: source.into(),
        jw_school_source_verified: true,
        ..Default::default()
    };
    let row = database::time_table_to_row(&table);
    let encoded = database::encode(&DatabaseSnapshot {
        time_tables: vec![row],
        ..Default::default()
    });
    let restored_row = database::decode(&encoded).unwrap().time_tables.remove(0);

    assert_eq!(restored_row.jw_school_source_json, source);
    let restored_entity = database::time_table_from_row(&restored_row);
    assert_eq!(restored_entity.jw_school_source_json, source);
    assert!(!restored_entity.jw_school_source_verified);

    // 伪造备份注入 verified 列: 解码忽略未知键, 仍不生效
    let forged = encoded.replace(
        "\"reminderEnabled\":true",
        "\"jwSchoolSourceVerified\":true,\"reminderEnabled\":true",
    );
    assert_ne!(forged, encoded);
    let forged_entity =
        database::time_table_from_row(&database::decode(&forged).unwrap().time_tables[0]);
    assert!(!forged_entity.jw_school_source_verified);
    assert!(!encoded.contains("jwSchoolSourceVerified"));
}

// ── MigrationWeekRecoveryRoomTest 纯逻辑化: 周数恢复 ──

#[test]
fn overwrite_recovers_invalid_week_counts_and_keeps_original_ids() {
    let snapshot = week_recovery_snapshot();
    let mut daos = Daos::new();
    database::apply_overwrite(
        &snapshot,
        &mut daos.course,
        &mut daos.time,
        &mut daos.period,
        &mut daos.draft,
    );
    let expected_weeks = [1, 18, 20, 1, 3];
    for (i, w) in expected_weeks.iter().enumerate() {
        let id = (i + 1) as i64;
        assert_eq!(
            daos.time.rows[&id].max_week, *w,
            "Imported {id} must be usable immediately"
        );
        assert_eq!(daos.time.rows[&id].period_table_id, Some(9));
        assert_eq!(
            daos.time.rows[&id].is_default,
            snapshot.time_tables[i].is_default
        );
        assert_eq!(
            daos.time.rows[&id].reminder_override,
            snapshot.time_tables[i].reminder_override
        );
    }
    // 源快照 maxWeek 不被修改
    assert_eq!(
        snapshot
            .time_tables
            .iter()
            .map(|t| t.max_week)
            .collect::<Vec<_>>(),
        vec![0, -3, 20, 0, 0]
    );
    // 无课表兜底 1
    assert_eq!(daos.time.rows[&1].max_week, 1);
}

#[test]
fn merge_recovers_week_counts_and_keeps_local_selection_when_local_tables_exist() {
    let snapshot = week_recovery_snapshot();
    let mut daos = Daos::new();
    database::TimeTableDao::insert(
        &mut daos.time,
        TimeTable {
            id: 100,
            name: "Local table".into(),
            start_date: "2026-09-07".into(),
            max_week: 30,
            period_table_id: Some(9),
            is_default: true,
            reminder_override: Some(true),
            created_at: 1,
            ..Default::default()
        },
    );
    database::apply_merge(
        &snapshot,
        &mut daos.course,
        &mut daos.time,
        &mut daos.period,
        &mut daos.draft,
    );
    let expected_weeks = [1, 18, 20, 1, 3];
    let imported: Vec<&TimeTable> = daos
        .time
        .rows
        .values()
        .filter(|t| t.name.starts_with("Imported"))
        .collect();
    for (i, w) in expected_weeks.iter().enumerate() {
        let row = imported
            .iter()
            .find(|t| t.name == format!("Imported {}", i + 1))
            .unwrap();
        assert_eq!(row.max_week, *w);
        assert!(!row.is_default);
        assert!(!row.reminder_enabled);
        assert_eq!(row.reminder_override, None);
    }
    // 本机行 id=100 原样保留 (Room 测试 id=2 的碰撞在 SQLite 主键下由自增重映射天然规避)
    assert_eq!(daos.time.rows[&100].name, "Local table");
}

#[test]
fn merge_into_empty_database_keeps_imported_default_and_reminders() {
    let snapshot = week_recovery_snapshot();
    let mut daos = Daos::new();
    database::apply_merge(
        &snapshot,
        &mut daos.course,
        &mut daos.time,
        &mut daos.period,
        &mut daos.draft,
    );
    let expected_weeks = [1, 18, 20, 1, 3];
    for (i, w) in expected_weeks.iter().enumerate() {
        let row = daos
            .time
            .rows
            .values()
            .find(|t| t.name == format!("Imported {}", i + 1))
            .unwrap();
        assert_eq!(row.max_week, *w);
        assert_eq!(row.is_default, snapshot.time_tables[i].is_default);
        assert_eq!(
            row.reminder_enabled,
            snapshot.time_tables[i].reminder_enabled
        );
        assert_eq!(
            row.reminder_override,
            snapshot.time_tables[i].reminder_override
        );
    }
}

fn week_recovery_snapshot() -> DatabaseSnapshot {
    let mut time_tables = Vec::new();
    for (index, weeks) in [0, -3, 20, 0, 0].iter().enumerate() {
        let entity = TimeTable {
            id: (index + 1) as i64,
            name: format!("Imported {}", index + 1),
            start_date: "2026-09-07".into(),
            max_week: *weeks,
            period_table_id: Some(9),
            is_default: index == 1,
            reminder_override: Some(true),
            created_at: (index + 1) as i64,
            ..Default::default()
        };
        time_tables.push(database::time_table_to_row(&entity));
    }
    let courses = [
        (10, 2, 18),
        (11, 2, 7),
        (12, 3, 25),
        (13, 4, -1),
        (14, 5, 3),
    ]
    .iter()
    .map(|(id, table_id, end_week)| {
        database::course_to_row(&Course {
            id: *id,
            table_id: *table_id,
            group_id: format!("group{id}"),
            course_name: format!("Course {id}"),
            day: 1,
            start_node: 1,
            step: 1,
            start_week: 1,
            end_week: *end_week,
            color: "#6750A4".into(),
            ..Default::default()
        })
    })
    .collect();
    DatabaseSnapshot {
        period_tables: vec![database::period_table_to_row(&PeriodTable {
            id: 9,
            name: "Imported periods".into(),
            created_at: 1,
            updated_at: 1,
            ..Default::default()
        })],
        time_tables,
        courses,
        import_drafts: vec![database::draft_to_row(&ImportDraft {
            id: "draft".into(),
            payload_json: "{}".into(),
            created_at: 1,
            updated_at: 1,
            source_type: String::new(),
            source_url: String::new(),
        })],
    }
}

#[test]
fn dto_defaults_match_kotlin_constructor_defaults() {
    // CourseRow.type 默认 0 (非实体的 3); PeriodTable/TimeTable 时间 JSON 默认与实体同源。
    let course = CourseRow::defaults();
    assert_eq!(course.week_type, 0);
    let tt = TimeTableRow::defaults();
    assert_eq!(tt.max_week, 20);
    assert_eq!(tt.nodes_per_day, 12);
    assert_eq!(tt.color, "#FF6750A4");
    assert!(tt.reminder_enabled);
    assert_eq!(tt.period_table_id, None);
    let pt = PeriodTableRow::defaults();
    assert_eq!(pt.nodes_per_day, 12);
    assert_eq!(pt.time_json, DEFAULT_TIME_JSON);
    let _ = MigrationModule::Database; // 枚举面存在性
}

#[test]
fn decode_ignores_unknown_fields_and_missing_optional_fields_get_defaults() {
    let text = r##"{"courses":[{"id":1,"groupId":"g","tableId":2,"courseName":"c","day":1,"startNode":1,"step":1,"startWeek":1,"endWeek":2,"color":"#fff","future":9}],"futureTop":true}"##;
    let snapshot = database::decode(text).unwrap();
    assert_eq!(snapshot.courses[0].week_type, 0);
    assert_eq!(snapshot.courses[0].credit, 0.0);
    assert!(snapshot.time_tables.is_empty());
}

#[test]
fn decode_rejects_time_table_row_missing_time_json() {
    // 基线 MigrationDatabaseCodec.kt:58 timeJson 无默认值: 缺字段的畸形模块 JSON
    // 安卓 kotlinx 解码抛 MissingFieldException 拒包, 桌面必须同样拒绝, 不得填默认时间。
    let text = r##"{"timeTables":[{"id":1,"name":"t","startDate":"2026-09-01","createdAt":1}]}"##;
    let err = database::decode(text).unwrap_err();
    assert!(
        err.to_string().contains("timeJson"),
        "缺 timeJson 必须报错, 实际: {err}"
    );
}

#[test]
fn decode_rejects_period_table_row_missing_time_json() {
    // 基线 :76 PeriodTableRow.timeJson 同样无默认值, 缺字段拒包。
    let text = r##"{"periodTables":[{"id":1,"name":"p","createdAt":1,"updatedAt":1}]}"##;
    let err = database::decode(text).unwrap_err();
    assert!(
        err.to_string().contains("timeJson"),
        "缺 timeJson 必须报错, 实际: {err}"
    );
}
