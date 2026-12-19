//! 迁移链 3→19 契约测试(core-1 交付 2)。
//! v3-v9 无导出 schema, 旧库 schema 按 Migrations.kt SQL 反推(注释标证据行号);
//! v10..19 每级末态对 schemas JSON 逐表断言。
//! 契约锚: PeriodTableMigrationTest / ImportDraftMigrationTest / CourseAliasMigrationTest /
//! CalendarImportMigrationTest / CourseColorMigrationTest / TableReminderMigrationTest /
//! CourseOccurrenceMigrationTest / CourseEntityFlagsTest.migrationPreservesCustomTimeOnly...

mod common;

use common::{assert_schema_matches, fixture, table_info};
use rusqlite::Connection;
use sleepy_core::db::migrations;

/// 反推 v3 schema: 以 10.json 全量为底, 逆序剥掉 Migrations.kt 各步新增:
/// v9 preBindSnapshotJson(:181), v8 periodTableId(:281), v6 alias(:251),
/// v5 isIrregularNode/isIrregularTime(:49-50), v4 colorMode(:41-42)。
/// courses 其余列与 time_tables 基础列在 v3 已存在(由 v10 fixture 减新增列反推)。
const V3_SCHEMA: &str = "
CREATE TABLE time_tables (
    id INTEGER PRIMARY KEY AUTOINCREMENT NOT NULL,
    name TEXT NOT NULL,
    startDate TEXT NOT NULL,
    maxWeek INTEGER NOT NULL,
    nodesPerDay INTEGER NOT NULL,
    timeJson TEXT NOT NULL,
    color TEXT NOT NULL,
    isDefault INTEGER NOT NULL,
    smartConfigJson TEXT NOT NULL,
    createdAt INTEGER NOT NULL
);
CREATE TABLE courses (
    id INTEGER PRIMARY KEY AUTOINCREMENT NOT NULL,
    groupId TEXT NOT NULL,
    tableId INTEGER NOT NULL,
    courseName TEXT NOT NULL,
    teacher TEXT NOT NULL,
    room TEXT NOT NULL,
    note TEXT NOT NULL,
    day INTEGER NOT NULL,
    startNode INTEGER NOT NULL,
    step INTEGER NOT NULL,
    startWeek INTEGER NOT NULL,
    endWeek INTEGER NOT NULL,
    type INTEGER NOT NULL,
    color TEXT NOT NULL,
    ownTime INTEGER NOT NULL,
    startTime TEXT NOT NULL,
    endTime TEXT NOT NULL,
    credit REAL NOT NULL,
    level INTEGER NOT NULL,
    FOREIGN KEY(tableId) REFERENCES time_tables(id) ON UPDATE NO ACTION ON DELETE CASCADE
);
CREATE INDEX index_courses_tableId ON courses (tableId);
CREATE INDEX index_courses_day ON courses (day);
CREATE INDEX index_courses_startWeek_endWeek ON courses (startWeek, endWeek);
";

fn seed_v3(conn: &Connection) {
    conn.execute_batch(V3_SCHEMA).unwrap();
    conn.execute_batch("PRAGMA user_version = 3").unwrap();
    conn.execute(
        "INSERT INTO time_tables (id, name, startDate, maxWeek, nodesPerDay, timeJson, color, isDefault, smartConfigJson, createdAt)
         VALUES
         (7, '春季课表', '2026-02-23', 20, 12, '{\"1\":[\"08:00\",\"08:45\"]}', '#111111', 1, '{\"mode\":\"smart\"}', 1000),
         (12, '考试周课表', '2026-02-23', 4, 8, '{\"1\":[\"09:00\",\"09:40\"]}', '#222222', 0, '', 2000)",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO courses (id, groupId, tableId, courseName, teacher, room, note, day, startNode, step, startWeek, endWeek, type, color, ownTime, startTime, endTime, credit, level)
         VALUES
         (1, 'g1', 7, '高等数学', '王老师', '教3-101', '', 1, 1, 2, 1, 16, 0, '#FF6750A4', 0, '', '', 4.0, 0),
         (2, 'g2', 7, '晚课', '', '', '', 2, 9, 2, 1, 16, 0, '#FF6750A4', 1, '19:00', '20:40', 0, 0),
         (3, 'g3', 12, '考试', '', '', '', 3, 1, 2, 1, 4, 0, '#FF000000', 0, '', '', 0, 0)",
        [],
    )
    .unwrap();
}

#[test]
fn chain_runs_3_to_19_and_each_step_matches_fixture_10_onward() {
    let conn = Connection::open_in_memory().unwrap();
    seed_v3(&conn);
    for target in 4..=19u32 {
        migrations::migrate_to(&conn, target).unwrap();
        let version: i64 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(version, target as i64, "user_version after step {target}");
        if target >= 10 {
            assert_schema_matches(&conn, &fixture(target));
        }
    }
    assert_schema_matches(&conn, &fixture(19));
}

#[test]
fn old_rows_survive_full_chain_with_expected_defaults() {
    let conn = Connection::open_in_memory().unwrap();
    seed_v3(&conn);
    migrations::migrate_to(&conn, 19).unwrap();

    // 旧课程数据无损 + 新列默认值
    let row: (String, String, String, i64, i64, i64, Option<String>, String, i64) = conn
        .query_row(
            "SELECT courseName, teacher, room, colorMode, isIrregularNode, isIrregularTime, fixedDate, selectedWeeks, ownTime FROM courses WHERE id = 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?, r.get(8)?)),
        )
        .unwrap();
    assert_eq!(row.0, "高等数学");
    assert_eq!(row.1, "王老师");
    assert_eq!(row.2, "教3-101");
    assert_eq!(row.3, 0); // colorMode GROUP
    assert_eq!(row.4, 0); // isIrregularNode
    assert_eq!(row.5, 0); // ownTime=0 → isIrregularTime=0
    assert_eq!(row.6, None); // fixedDate NULL
    assert_eq!(row.7, ""); // selectedWeeks 未设置
    assert_eq!(row.8, 0);

    // v4→5 回填: ownTime=1 旧行 isIrregularTime=1(CourseEntityFlagsTest.kt:42-61)
    let flags: (i64, i64) = conn
        .query_row(
            "SELECT isIrregularNode, isIrregularTime FROM courses WHERE id = 2",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(flags, (0, 1));
}

#[test]
fn migration_7_8_creates_one_period_table_per_timetable_with_same_id() {
    // PeriodTableMigrationTest.kt:56-115 + Migrations.kt:67-102
    let conn = Connection::open_in_memory().unwrap();
    seed_v3(&conn);
    migrations::migrate_to(&conn, 8).unwrap();

    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM period_tables", [], |r| r.get(0))
        .unwrap();
    assert_eq!(count, 2, "每旧课表一张作息表, 不意外共享");

    let bindings: Vec<(i64, Option<i64>)> = {
        let mut stmt = conn
            .prepare("SELECT id, periodTableId FROM time_tables ORDER BY id")
            .unwrap();
        let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
        rows.map(|r| r.unwrap()).collect()
    };
    assert_eq!(bindings, vec![(7, Some(7)), (12, Some(12))]);

    let p: (String, i64, String, String, i64, i64) = conn
        .query_row(
            "SELECT name, nodesPerDay, timeJson, smartConfigJson, createdAt, updatedAt FROM period_tables WHERE id = 7",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
        )
        .unwrap();
    assert_eq!(p.0, "春季课表");
    assert_eq!(p.1, 12);
    assert_eq!(p.2, "{\"1\":[\"08:00\",\"08:45\"]}");
    assert_eq!(p.3, "{\"mode\":\"smart\"}");
    assert_eq!(p.4, 1000);
    assert_eq!(p.5, 1000, "updatedAt = createdAt");

    // 兼容列保留原值(异常回退)
    let compat: (String, i64, String) = conn
        .query_row(
            "SELECT timeJson, nodesPerDay, smartConfigJson FROM time_tables WHERE id = 7",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    assert_eq!(compat.0, "{\"1\":[\"08:00\",\"08:45\"]}");
    assert_eq!(compat.1, 12);
    assert_eq!(compat.2, "{\"mode\":\"smart\"}");
}

#[test]
fn migration_7_8_with_zero_timetables_creates_no_period_rows() {
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch(V3_SCHEMA).unwrap();
    conn.execute_batch("PRAGMA user_version = 3").unwrap();
    migrations::migrate_to(&conn, 8).unwrap();
    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM period_tables", [], |r| r.get(0))
        .unwrap();
    assert_eq!(count, 0);
}

#[test]
fn migration_8_9_snapshot_defaults_empty_and_10_11_reminder_defaults_on() {
    let conn = Connection::open_in_memory().unwrap();
    seed_v3(&conn);
    migrations::migrate_to(&conn, 9).unwrap();
    let snaps: Vec<String> = {
        let mut stmt = conn
            .prepare("SELECT preBindSnapshotJson FROM time_tables ORDER BY id")
            .unwrap();
        let rows = stmt.query_map([], |r| r.get(0)).unwrap();
        rows.map(|r| r.unwrap()).collect()
    };
    assert_eq!(snaps, vec!["".to_string(), "".to_string()]);

    migrations::migrate_to(&conn, 11).unwrap();
    let enabled: Vec<i64> = {
        let mut stmt = conn
            .prepare("SELECT reminderEnabled FROM time_tables ORDER BY id")
            .unwrap();
        let rows = stmt.query_map([], |r| r.get(0)).unwrap();
        rows.map(|r| r.unwrap()).collect()
    };
    assert_eq!(
        enabled,
        vec![1, 1],
        "旧行默认全开(TableReminderMigrationTest)"
    );
}

#[test]
fn course_colors_composite_pk_upsert_and_distinct_table_key() {
    // CourseColorMigrationTest.kt:39-77
    let conn = Connection::open_in_memory().unwrap();
    seed_v3(&conn);
    migrations::migrate_to(&conn, 12).unwrap();
    conn.execute(
        "INSERT INTO course_colors VALUES ('__global__', 'g1', 123.5)",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT OR REPLACE INTO course_colors VALUES ('__global__', 'g1', 200.0)",
        [],
    )
    .unwrap();
    let (count, hue): (i64, f64) = conn
        .query_row("SELECT COUNT(*), MAX(hue) FROM course_colors", [], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .unwrap();
    assert_eq!(count, 1, "upsert 幂等: 同键只余一行");
    assert!((hue - 200.0).abs() < 0.001);
    conn.execute("INSERT INTO course_colors VALUES ('t2', 'g1', 5.0)", [])
        .unwrap();
    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM course_colors", [], |r| r.get(0))
        .unwrap();
    assert_eq!(count, 2, "不同 tableKey 同 groupId 是不同行");
    let rejected = conn.execute(
        "INSERT INTO course_colors VALUES ('__global__', 'g1', 9.0)",
        [],
    );
    assert!(rejected.is_err(), "复合主键必须拒绝同键重复");
}

#[test]
fn calendar_records_unique_index_rejects_duplicate_mapping() {
    // CalendarImportMigrationTest.kt:11-46
    let conn = Connection::open_in_memory().unwrap();
    seed_v3(&conn);
    migrations::migrate_to(&conn, 10).unwrap();
    conn.execute(
        "INSERT INTO calendar_import_records (tableId, courseId, eventDate, calendarId, eventId, batchId, fingerprint, alarmRequested, createdAt)
         VALUES (1, 2, '2026-09-23', 3, 4, 'b', 'f', 0, 1)",
        [],
    )
    .unwrap();
    let dup = conn.execute(
        "INSERT INTO calendar_import_records (tableId, courseId, eventDate, calendarId, eventId, batchId, fingerprint, alarmRequested, createdAt)
         VALUES (1, 2, '2026-09-23', 3, 5, 'b2', 'f2', 0, 2)",
        [],
    );
    assert!(
        dup.is_err(),
        "same table/course/date/calendar must be unique"
    );
}

#[test]
fn fixed_date_defaults_null_and_accepts_iso_date() {
    // CourseOccurrenceMigrationTest.kt:8-27
    let conn = Connection::open_in_memory().unwrap();
    seed_v3(&conn);
    migrations::migrate_to(&conn, 13).unwrap();
    let fixed: Option<String> = conn
        .query_row("SELECT fixedDate FROM courses WHERE id = 1", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(fixed, None);
    conn.execute(
        "UPDATE courses SET fixedDate = '2026-10-11' WHERE id = 1",
        [],
    )
    .unwrap();
    let fixed: String = conn
        .query_row("SELECT fixedDate FROM courses WHERE id = 1", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(fixed, "2026-10-11");
}

#[test]
fn reminder_override_defaults_null_not_zero() {
    // Migrations.kt:244 — INTEGER DEFAULT NULL, 三态: null=无手动选择
    let conn = Connection::open_in_memory().unwrap();
    seed_v3(&conn);
    migrations::migrate_to(&conn, 14).unwrap();
    let vals: Vec<Option<i64>> = {
        let mut stmt = conn
            .prepare("SELECT reminderOverride FROM time_tables ORDER BY id")
            .unwrap();
        let rows = stmt.query_map([], |r| r.get(0)).unwrap();
        rows.map(|r| r.unwrap()).collect()
    };
    assert_eq!(vals, vec![None, None]);
}

#[test]
fn selected_weeks_defaults_empty_for_legacy_rows() {
    // Migrations.kt:240 — v18→19
    let conn = Connection::open_in_memory().unwrap();
    seed_v3(&conn);
    migrations::migrate_to(&conn, 19).unwrap();
    let vals: Vec<String> = {
        let mut stmt = conn
            .prepare("SELECT selectedWeeks FROM courses ORDER BY id")
            .unwrap();
        let rows = stmt.query_map([], |r| r.get(0)).unwrap();
        rows.map(|r| r.unwrap()).collect()
    };
    assert_eq!(vals, vec!["".to_string(); 3]);
}

#[test]
fn open_migrates_legacy_db_end_to_end_and_repairs_invalid_week_counts() {
    // TimetableWeekRecoveryTest.kt:55-75 语义 + db::open 全链路
    let dir = std::env::temp_dir().join(format!("sleepy-core-mig-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("sleepy.db");
    let _ = std::fs::remove_file(&path);
    {
        let conn = Connection::open(&path).unwrap();
        seed_v3(&conn);
        conn.execute("UPDATE time_tables SET maxWeek = 0 WHERE id = 7", [])
            .unwrap();
        conn.execute("UPDATE time_tables SET maxWeek = -3 WHERE id = 12", [])
            .unwrap();
    }
    {
        let conn = sleepy_core::db::open(&path).unwrap();
        let version: i64 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(version, 19);
        assert_schema_matches(&conn, &fixture(19));
        // onOpen 修复: maxWeek<1 → max(1, 该表课程 endWeek 最大值)(AppDatabase.kt:45-55)
        let weeks: Vec<(i64, i64)> = {
            let mut stmt = conn
                .prepare("SELECT id, maxWeek FROM time_tables ORDER BY id")
                .unwrap();
            let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
            rows.map(|r| r.unwrap()).collect()
        };
        assert_eq!(weeks, vec![(7, 16), (12, 4)]);
        // 课程行无损
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM courses", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 3);
    }
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn unknown_legacy_version_below_3_is_rejected_without_destruction() {
    // 禁破坏性兜底: 低于迁移链起点的库必须报错而非清库
    let conn = Connection::open_in_memory().unwrap();
    seed_v3(&conn);
    conn.execute_batch("PRAGMA user_version = 2").unwrap();
    let result = migrations::migrate_to(&conn, 19);
    assert!(
        result.is_err(),
        "version 2 has no registered migration path"
    );
    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM courses", [], |r| r.get(0))
        .unwrap();
    assert_eq!(count, 3, "rejection must not destroy data");
}

#[test]
fn newer_version_is_rejected_without_destruction() {
    let conn = Connection::open_in_memory().unwrap();
    seed_v3(&conn);
    migrations::migrate_to(&conn, 19).unwrap();
    conn.execute_batch("PRAGMA user_version = 20").unwrap();
    let result = sleepy_core::db::open_connection(conn);
    assert!(
        result.is_err(),
        "future version must be rejected, not wiped"
    );
}

#[test]
fn version_zero_with_user_tables_is_rejected_without_destruction() {
    // G2 契约锁: version==0 但已有用户表 → 拒绝迁移, 数据不动。
    // 基线锚 AppDatabase.kt:66-67 "严禁 fallbackToDestructiveMigration —
    // 任意版本升会清空用户课表"(migrations.rs:22-25 第三道闸)。
    let conn = Connection::open_in_memory().unwrap();
    seed_v3(&conn);
    conn.execute_batch("PRAGMA user_version = 0").unwrap();
    let result = migrations::migrate_to(&conn, 19);
    assert!(
        result.is_err(),
        "version 0 with existing user tables must be rejected, not rebuilt"
    );
    let version: i64 = conn
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    assert_eq!(version, 0, "rejection must leave user_version untouched");
    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM courses", [], |r| r.get(0))
        .unwrap();
    assert_eq!(count, 3, "rejection must not destroy data");
}

#[test]
fn migrate_is_noop_when_already_current() {
    let conn = Connection::open_in_memory().unwrap();
    seed_v3(&conn);
    migrations::migrate_to(&conn, 19).unwrap();
    let cols_before = table_info(&conn, "courses").len();
    migrations::migrate_to(&conn, 19).unwrap();
    assert_eq!(table_info(&conn, "courses").len(), cols_before);
}
