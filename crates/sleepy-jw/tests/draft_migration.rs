//! ImportDraftMigrationTest.kt(2 用例)逐条移植: v6 → v7 import_drafts
//! schema 约束与既有数据保全。rusqlite 内存库 + core migrate_to 真实迁移链。

use rusqlite::Connection;

fn create_v6_schema(conn: &Connection) {
    conn.execute_batch(
        "CREATE TABLE time_tables (
            id INTEGER PRIMARY KEY AUTOINCREMENT NOT NULL,
            name TEXT NOT NULL,
            startDate TEXT NOT NULL,
            maxWeek INTEGER NOT NULL DEFAULT 20,
            nodesPerDay INTEGER NOT NULL DEFAULT 12,
            timeJson TEXT NOT NULL,
            color TEXT NOT NULL DEFAULT '#FF6750A4',
            isDefault INTEGER NOT NULL DEFAULT 0,
            smartConfigJson TEXT NOT NULL DEFAULT '',
            createdAt INTEGER NOT NULL
        );
        CREATE TABLE courses (
            id INTEGER PRIMARY KEY AUTOINCREMENT NOT NULL,
            groupId TEXT NOT NULL,
            tableId INTEGER NOT NULL,
            courseName TEXT NOT NULL,
            teacher TEXT NOT NULL DEFAULT '',
            room TEXT NOT NULL DEFAULT '',
            note TEXT NOT NULL DEFAULT '',
            alias TEXT NOT NULL DEFAULT '',
            day INTEGER NOT NULL,
            startNode INTEGER NOT NULL,
            step INTEGER NOT NULL,
            startWeek INTEGER NOT NULL,
            endWeek INTEGER NOT NULL,
            type INTEGER NOT NULL DEFAULT 0,
            color TEXT NOT NULL,
            colorMode INTEGER NOT NULL DEFAULT 0,
            ownTime INTEGER NOT NULL DEFAULT 0,
            isIrregularNode INTEGER NOT NULL DEFAULT 0,
            isIrregularTime INTEGER NOT NULL DEFAULT 0,
            startTime TEXT NOT NULL DEFAULT '',
            endTime TEXT NOT NULL DEFAULT '',
            credit REAL NOT NULL DEFAULT 0,
            level INTEGER NOT NULL DEFAULT 0
        );
        INSERT INTO time_tables (name, startDate, timeJson, createdAt) VALUES ('旧课表', '2026-09-01', '{}', 11);
        INSERT INTO courses (groupId, tableId, courseName, day, startNode, step, startWeek, endWeek, color)
            VALUES ('g1', 1, '旧课程', 1, 1, 2, 1, 16, '#FF000000');
        PRAGMA user_version = 6;",
    ).unwrap();
}

#[test]
fn migration_creates_draft_table_with_required_constraints() {
    let conn = Connection::open_in_memory().unwrap();
    create_v6_schema(&conn);
    sleepy_core::db::migrations::migrate_to(&conn, 7).unwrap();

    let mut stmt = conn.prepare("PRAGMA table_info(import_drafts)").unwrap();
    let columns: Vec<(String, String, i64)> = stmt
        .query_map([], |r| {
            Ok((
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, i64>(3)?,
            ))
        })
        .unwrap()
        .map(Result::unwrap)
        .collect();
    let col = |name: &str| {
        columns
            .iter()
            .find(|(n, _, _)| n == name)
            .unwrap_or_else(|| panic!("draft table must exist, missing column {name}"))
    };
    assert_eq!(col("id").1, "TEXT");
    assert_eq!(col("id").2, 1);
    assert_eq!(col("payloadJson").1, "TEXT");
    assert_eq!(col("payloadJson").2, 1);
    assert_eq!(col("updatedAt").1, "INTEGER");
    assert_eq!(sleepy_core::db::migrations::user_version(&conn).unwrap(), 7);
}

#[test]
fn migration_preserves_existing_tables_and_rows() {
    let conn = Connection::open_in_memory().unwrap();
    create_v6_schema(&conn);
    sleepy_core::db::migrations::migrate_to(&conn, 7).unwrap();
    let table_name: String = conn
        .query_row("SELECT name FROM time_tables WHERE id = 1", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(table_name, "旧课表");
    let course_name: String = conn
        .query_row("SELECT courseName FROM courses WHERE id = 1", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(course_name, "旧课程");
}
