//! MigrationWeekRecoveryRoomTest.kt 的 SQLite 版 (基线 b356e2349)。
//! 用 core-1 真实 schema 内存库, 连接全程打开 — onOpen 修复不能掩盖 apply 路径的修复缺失。
//! 另锁 SqliteDaos 的 Room autoGenerate 语义: id==0 自增, id!=0 保留 (REPLACE)。

use rusqlite::Connection;

use sleepy_core::db;
use sleepy_core::migration::database::{
    self, CourseDao, CourseRow, DatabaseSnapshot, ImportDraftDao, ImportDraftRow, PeriodTableDao,
    SqliteDaos, TimeTableDao,
};
use sleepy_core::model::{Course, ImportDraft, PeriodTable, TimeTable};

fn open() -> Connection {
    db::open_memory().unwrap()
}

fn course(id: i64, table_id: i64, end_week: i32) -> Course {
    Course {
        id,
        table_id,
        group_id: format!("group{id}"),
        course_name: format!("Course {id}"),
        day: 1,
        start_node: 1,
        step: 1,
        start_week: 1,
        end_week,
        color: "#6750A4".into(),
        ..Default::default()
    }
}

fn snapshot() -> DatabaseSnapshot {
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
    .map(|(id, table_id, end_week)| database::course_to_row(&course(*id, *table_id, *end_week)))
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

fn insert_local(conn: &Connection) {
    conn.execute(
        "INSERT INTO period_tables (id, name, nodesPerDay, timeJson, smartConfigJson, comboScheduleJson, createdAt, updatedAt)
         VALUES (9, 'Local periods', 12, '[]', '', '', 1, 1)",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO time_tables (id, name, startDate, maxWeek, nodesPerDay, timeJson, color, isDefault, smartConfigJson, createdAt, periodTableId, preBindSnapshotJson, reminderEnabled, reminderOverride, importSourceJson, jwSchoolSourceJson, jwSchoolSourceVerified)
         VALUES (2, 'Local table', '2026-09-07', 30, 12, '[]', '#FF6750A4', 1, '', 1, 9, '', 1, 1, '', '', 0)",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO courses (id, groupId, tableId, courseName, teacher, room, note, alias, day, startNode, step, startWeek, endWeek, type, color, colorMode, ownTime, isIrregularNode, isIrregularTime, startTime, endTime, credit, level, fixedDate, selectedWeeks)
         VALUES (10, 'group10', 2, 'Course 10', '', '', '', '', 1, 1, 1, 1, 30, 0, '#6750A4', 0, 0, 0, 0, '', '', 0, 0, NULL, '')",
        [],
    )
    .unwrap();
}

fn table_by_name<'a>(tables: &'a [TimeTable], name: &str) -> &'a TimeTable {
    tables.iter().find(|t| t.name == name).unwrap()
}

fn verify(merge: bool, local_tables: bool) {
    let conn = open();
    if local_tables {
        insert_local(&conn);
    }
    let backup = snapshot();
    {
        let mut course = SqliteDaos::new(&conn);
        let mut table = SqliteDaos::new(&conn);
        let mut period = SqliteDaos::new(&conn);
        let mut draft = SqliteDaos::new(&conn);
        if merge {
            database::apply_merge(&backup, &mut course, &mut table, &mut period, &mut draft);
        } else {
            database::apply_overwrite(&backup, &mut course, &mut table, &mut period, &mut draft);
        }
    }

    let daos = SqliteDaos::new(&conn);
    let tables = TimeTableDao::get_all(&daos);
    let imported_period = PeriodTableDao::get_all(&daos)
        .into_iter()
        .find(|p| p.name == "Imported periods")
        .unwrap();
    let expected_weeks = [1, 18, 20, 1, 3];
    for (index, row) in backup.time_tables.iter().enumerate() {
        let actual = table_by_name(&tables, &row.name);
        assert_eq!(
            actual.max_week, expected_weeks[index],
            "Imported {} must be usable immediately",
            row.name
        );
        assert_eq!(actual.start_date, row.start_date);
        assert_eq!(actual.period_table_id, Some(imported_period.id));
        assert_eq!(
            actual.is_default,
            if merge && local_tables {
                false
            } else {
                row.is_default
            }
        );
        assert_eq!(
            actual.reminder_enabled,
            if merge && local_tables {
                false
            } else {
                row.reminder_enabled
            }
        );
        assert_eq!(
            actual.reminder_override,
            if merge && local_tables {
                None
            } else {
                row.reminder_override
            }
        );
        if !merge {
            assert_eq!(actual.id, row.id);
        }
    }

    let courses = database::CourseDao::get_all(&daos);
    let imported_courses: Vec<&Course> = courses
        .iter()
        .filter(|c| !merge || !local_tables || c.id != 10)
        .collect();
    assert_eq!(imported_courses.len(), backup.courses.len());
    for row in &backup.courses {
        let actual = imported_courses
            .iter()
            .find(|c| c.course_name == row.course_name)
            .unwrap();
        let expected_table = table_by_name(&tables, &format!("Imported {}", row.table_id));
        assert_eq!(actual.table_id, expected_table.id);
        if !merge {
            assert_eq!(actual.id, row.id);
        }
    }
    assert_eq!(
        database::ImportDraftDao::get_all(&daos),
        vec![ImportDraft {
            id: "draft".into(),
            payload_json: "{}".into(),
            created_at: 1,
            updated_at: 1,
            source_type: String::new(),
            source_url: String::new(),
        }]
    );

    let default = daos.get_default().unwrap();
    if merge && local_tables {
        assert_eq!(default.id, 2);
        assert_eq!(TimeTableDao::get_all(&daos).len(), 6);
        assert_eq!(PeriodTableDao::get_all(&daos).len(), 2);
    } else {
        assert_eq!(default.name, "Imported 2");
        assert_eq!(TimeTableDao::get_all(&daos).len(), 5);
        assert_eq!(PeriodTableDao::get_all(&daos).len(), 1);
    }
    if merge && local_tables {
        // 本机数据原样保留
        assert_eq!(table_by_name(&tables, "Local table").max_week, 30);
        assert_eq!(
            courses.iter().find(|c| c.id == 10).unwrap().course_name,
            "Course 10"
        );
        assert_eq!(
            PeriodTableDao::get_all(&daos)
                .iter()
                .find(|p| p.id == 9)
                .unwrap()
                .name,
            "Local periods"
        );
    }
    // 源快照不被修改
    assert_eq!(
        backup
            .time_tables
            .iter()
            .map(|t| t.max_week)
            .collect::<Vec<_>>(),
        vec![0, -3, 20, 0, 0]
    );
}

#[test]
fn overwrite_recovers_invalid_durations_and_keeps_original_ids() {
    verify(false, true);
}

#[test]
fn overwrite_recovers_invalid_durations_into_empty_database() {
    verify(false, false);
}

#[test]
fn merge_recovers_imported_durations_and_keeps_local_selection() {
    verify(true, true);
}

#[test]
fn merge_into_empty_database_keeps_imported_default_and_reminders() {
    verify(true, false);
}

#[test]
fn overwrite_keeps_jw_school_source_but_drops_verified_gap() {
    // 缺口保留在真实 SQLite 列上的端到端证据。
    let conn = open();
    let source = r#"{"schemaVersion":1,"sourceType":"jw"}"#;
    let snapshot = DatabaseSnapshot {
        time_tables: vec![database::time_table_to_row(&TimeTable {
            id: 5,
            name: "T".into(),
            start_date: "2026-09-07".into(),
            jw_school_source_json: source.into(),
            jw_school_source_verified: true,
            ..Default::default()
        })],
        ..Default::default()
    };
    let mut course = SqliteDaos::new(&conn);
    let mut table = SqliteDaos::new(&conn);
    let mut period = SqliteDaos::new(&conn);
    let mut draft = SqliteDaos::new(&conn);
    database::apply_overwrite(&snapshot, &mut course, &mut table, &mut period, &mut draft);
    let daos = SqliteDaos::new(&conn);
    let table = TimeTableDao::get_all(&daos).remove(0);
    assert_eq!(table.jw_school_source_json, source);
    assert!(!table.jw_school_source_verified);
}

#[test]
fn collect_roundtrips_real_schema_rows() {
    let conn = open();
    let daos = SqliteDaos::new(&conn);
    let mut write = SqliteDaos::new(&conn);
    PeriodTableDao::insert(
        &mut write,
        PeriodTable {
            name: "作息".into(),
            time_json: "[{}]".into(),
            created_at: 1,
            updated_at: 2,
            ..Default::default()
        },
    );
    TimeTableDao::insert(
        &mut write,
        TimeTable {
            name: "表".into(),
            start_date: "2026-09-01".into(),
            time_json: "[]".into(),
            created_at: 3,
            ..Default::default()
        },
    );
    CourseDao::insert(
        &mut write,
        Course {
            id: 0,
            ..course(0, 1, 16)
        },
    );
    ImportDraftDao::upsert(
        &mut write,
        ImportDraft {
            id: "d".into(),
            payload_json: "{}".into(),
            created_at: 4,
            updated_at: 5,
            source_type: "s".into(),
            source_url: "u".into(),
        },
    );

    let snapshot = database::collect(&daos, &daos, &daos, &daos);
    assert_eq!(snapshot.period_tables.len(), 1);
    assert_eq!(snapshot.time_tables.len(), 1);
    assert_eq!(snapshot.courses.len(), 1);
    assert_eq!(snapshot.import_drafts.len(), 1);
    assert_eq!(snapshot.import_drafts[0].source_type, "s");
    assert_eq!(snapshot.time_tables[0].created_at, 3);
}

#[test]
fn collect_preserves_drifted_irregular_time_column_from_real_schema() {
    // 基线 MigrationDatabaseCodec.kt:116 CourseRow.isIrregularTime 读实体独立列
    // (CourseEntity.kt:110 独立 @ColumnInfo, 仅注释约定与 ownTime 同值)。
    // 两列漂移的异常库数据下, 备份 DTO 必须原样保留独立列, 不得从 ownTime 派生。
    let conn = open();
    conn.execute(
        "INSERT INTO time_tables (id, name, startDate, maxWeek, nodesPerDay, timeJson, color, isDefault, smartConfigJson, createdAt, periodTableId, preBindSnapshotJson, reminderEnabled, reminderOverride, importSourceJson, jwSchoolSourceJson, jwSchoolSourceVerified)
         VALUES (2, 'T', '2026-09-07', 20, 12, '[]', '#FF6750A4', 0, '', 1, NULL, '', 0, NULL, '', '', 0)",
        [],
    ).unwrap();
    // ownTime=0 而 isIrregularTime=1: 违反注释约定但库层合法的漂移数据。
    conn.execute(
        "INSERT INTO courses (id, groupId, tableId, courseName, teacher, room, note, alias, day, startNode, step, startWeek, endWeek, type, color, colorMode, ownTime, isIrregularNode, isIrregularTime, startTime, endTime, credit, level, fixedDate, selectedWeeks)
         VALUES (10, 'g', 2, 'Drift', '', '', '', '', 1, 1, 1, 1, 10, 0, '#6750A4', 0, 0, 0, 1, '', '', 0, 0, NULL, '')",
        [],
    ).unwrap();
    // 反向漂移: ownTime=1 而 isIrregularTime=0。
    conn.execute(
        "INSERT INTO courses (id, groupId, tableId, courseName, teacher, room, note, alias, day, startNode, step, startWeek, endWeek, type, color, colorMode, ownTime, isIrregularNode, isIrregularTime, startTime, endTime, credit, level, fixedDate, selectedWeeks)
         VALUES (11, 'g', 2, 'Drift2', '', '', '', '', 1, 1, 1, 1, 10, 0, '#6750A4', 0, 1, 0, 0, '', '', 0, 0, NULL, '')",
        [],
    ).unwrap();
    let daos = SqliteDaos::new(&conn);
    let snapshot = database::collect(&daos, &daos, &daos, &daos);
    let row10 = snapshot.courses.iter().find(|c| c.id == 10).unwrap();
    assert!(!row10.own_time);
    assert!(
        row10.is_irregular_time,
        "isIrregularTime 独立列 1 必须原样进 DTO"
    );
    let row11 = snapshot.courses.iter().find(|c| c.id == 11).unwrap();
    assert!(row11.own_time);
    assert!(
        !row11.is_irregular_time,
        "isIrregularTime 独立列 0 必须原样进 DTO"
    );
}

#[test]
fn apply_overwrite_round_trips_drifted_irregular_time_and_keeps_original_id() {
    // G14C-186/G14C-061: applyOverwrite(对位安卓 applySnapshot) 恢复两列漂移的异常旧课时,
    // isIrregularTime 独立列必须原样落库(不得被 ownTime 重新派生覆盖), 且保留包内原始主键。
    let conn = open();
    let backup = DatabaseSnapshot {
        period_tables: Vec::new(),
        time_tables: vec![database::time_table_to_row(&TimeTable {
            id: 2,
            name: "备份表".into(),
            start_date: "2026-09-07".into(),
            max_week: 20,
            nodes_per_day: 12,
            time_json: "[]".into(),
            ..Default::default()
        })],
        courses: vec![CourseRow {
            own_time: false,
            is_irregular_time: true, // 与 ownTime 漂移的异常旧课
            ..CourseRow {
                id: 77,
                table_id: 2,
                ..database::course_to_row(&course(77, 2, 10))
            }
        }],
        import_drafts: Vec::new(),
    };

    let mut course = SqliteDaos::new(&conn);
    let mut table = SqliteDaos::new(&conn);
    let mut period = SqliteDaos::new(&conn);
    let mut draft = SqliteDaos::new(&conn);
    database::apply_overwrite(&backup, &mut course, &mut table, &mut period, &mut draft);

    let rows = CourseDao::get_all_rows(&SqliteDaos::new(&conn));
    let restored = rows.iter().find(|c| c.id == 77).expect("保留原始主键 77");
    assert!(!restored.own_time);
    assert!(
        restored.is_irregular_time,
        "isIrregularTime 独立列的漂移值必须原样恢复, 不被 ownTime 重新派生"
    );
}

#[test]
fn merge_skips_orphan_course_on_real_schema() {
    let conn = open();
    let backup = DatabaseSnapshot {
        courses: vec![CourseRow {
            table_id: 404,
            ..database::course_to_row(&course(0, 404, 5))
        }],
        ..Default::default()
    };
    let mut course = SqliteDaos::new(&conn);
    let mut table = SqliteDaos::new(&conn);
    let mut period = SqliteDaos::new(&conn);
    let mut draft = SqliteDaos::new(&conn);
    database::apply_merge(&backup, &mut course, &mut table, &mut period, &mut draft);
    let daos = SqliteDaos::new(&conn);
    assert!(database::CourseDao::get_all(&daos).is_empty());
    assert!(daos.get_default().is_none());
}

#[test]
fn merge_keeps_import_draft_business_key_upsert() {
    let conn = open();
    conn.execute(
        "INSERT INTO import_drafts (id, sourceType, sourceUrl, payloadJson, createdAt, updatedAt) VALUES ('d', 'old', '', '{}', 1, 1)",
        [],
    ).unwrap();
    let backup = DatabaseSnapshot {
        import_drafts: vec![ImportDraftRow {
            id: "d".into(),
            source_type: "new".into(),
            source_url: String::new(),
            payload_json: "{\"x\":1}".into(),
            created_at: 2,
            updated_at: 3,
        }],
        ..Default::default()
    };
    let mut course = SqliteDaos::new(&conn);
    let mut table = SqliteDaos::new(&conn);
    let mut period = SqliteDaos::new(&conn);
    let mut draft = SqliteDaos::new(&conn);
    database::apply_merge(&backup, &mut course, &mut table, &mut period, &mut draft);
    let daos = SqliteDaos::new(&conn);
    let drafts = database::ImportDraftDao::get_all(&daos);
    assert_eq!(drafts.len(), 1);
    assert_eq!(drafts[0].source_type, "new");
    assert_eq!(drafts[0].created_at, 2);
}

#[test]
fn dto_fields_roundtrip_through_sqlite_columns() {
    let conn = open();
    let mut daos = SqliteDaos::new(&conn);
    let entity = TimeTable {
        id: 0,
        name: "T".into(),
        start_date: "2026-09-01".into(),
        max_week: 18,
        nodes_per_day: 10,
        time_json: "[{\"s\":\"08:00\"}]".into(),
        color: "#FF112233".into(),
        is_default: true,
        smart_config_json: "{\"k\":1}".into(),
        created_at: 7,
        period_table_id: None,
        pre_bind_snapshot_json: "{}".into(),
        reminder_enabled: false,
        reminder_override: Some(false),
        import_source_json: "{\"a\":1}".into(),
        jw_school_source_json: "{\"b\":2}".into(),
        jw_school_source_verified: true,
    };
    let id = TimeTableDao::insert(&mut daos, entity.clone());
    let daos = SqliteDaos::new(&conn);
    let loaded = TimeTableDao::get_all(&daos).remove(0);
    assert_eq!(loaded.id, id);
    let mut expected = entity.clone();
    expected.id = id;
    expected.jw_school_source_verified = true; // 直接 DB 路径保留列 (与 9.json 一致)
    assert_eq!(loaded, expected);
}
