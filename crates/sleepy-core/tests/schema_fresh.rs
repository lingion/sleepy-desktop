//! 新建库 schema 对安卓 Room 19.json 逐表断言(core-1 交付 1)。
//! 契约锚: RoomSchemaContractTest.kt:19-75 + 19.json 全量字段。

mod common;

use common::{assert_schema_matches, fixture, user_tables};
use sleepy_core::db;

#[test]
fn fresh_database_matches_v19_fixture_table_by_table() {
    let conn = db::open_memory().unwrap();
    let schema = fixture(19);
    assert_schema_matches(&conn, &schema);
}

#[test]
fn fresh_database_user_version_is_19() {
    let conn = db::open_memory().unwrap();
    let version: i64 = conn
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    assert_eq!(version, 19);
}

#[test]
fn fresh_database_has_room_master_table_with_v19_identity_hash() {
    // Room 兼容: 桌面建的库若被安卓打开, identity hash 必须匹配 19.json。
    let conn = db::open_memory().unwrap();
    let schema = fixture(19);
    let expected_hash = schema["identityHash"].as_str().unwrap();
    let hash: String = conn
        .query_row(
            "SELECT identity_hash FROM room_master_table WHERE id = 42",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(hash, expected_hash);
}

#[test]
fn open_path_creates_sleepy_db_at_v19_and_reopen_is_idempotent() {
    let dir = std::env::temp_dir().join(format!("sleepy-core-schema-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("sleepy.db");
    let _ = std::fs::remove_file(&path);
    {
        let conn = db::open(&path).unwrap();
        let schema = fixture(19);
        assert_schema_matches(&conn, &schema);
    }
    {
        // 二次打开 = Room onOpen 路径, 不重建不破坏
        let conn = db::open(&path).unwrap();
        let version: i64 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(version, 19);
        let mut tables = user_tables(&conn);
        tables.retain(|t| t != "room_master_table");
        assert_eq!(tables.len(), 6);
    }
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn foreign_keys_are_enforced_and_cascade_deletes_courses() {
    // courses.tableId FK → time_tables.id ON DELETE CASCADE(19.json)
    let conn = db::open_memory().unwrap();
    conn.execute(
        "INSERT INTO time_tables (id, name, startDate, maxWeek, nodesPerDay, timeJson, color, isDefault, smartConfigJson, createdAt)
         VALUES (1, 'T', '2026-09-07', 20, 12, '[]', '#FF6750A4', 0, '', 0)",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO courses (groupId, tableId, courseName, teacher, room, note, day, startNode, step, startWeek, endWeek, type, color, ownTime, startTime, endTime, credit, level)
         VALUES ('g1', 1, 'C', '', '', '', 1, 1, 2, 1, 16, 0, '#FF6750A4', 0, '', '', 0, 0)",
        [],
    )
    .unwrap();
    // 悬空 FK 必须被拒(证明 PRAGMA foreign_keys 生效)
    let orphan = conn.execute(
        "INSERT INTO courses (groupId, tableId, courseName, teacher, room, note, day, startNode, step, startWeek, endWeek, type, color, ownTime, startTime, endTime, credit, level)
         VALUES ('g2', 999, 'C', '', '', '', 1, 1, 2, 1, 16, 0, '#FF6750A4', 0, '', '', 0, 0)",
        [],
    );
    assert!(orphan.is_err(), "dangling tableId must be rejected");
    conn.execute("DELETE FROM time_tables WHERE id = 1", [])
        .unwrap();
    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM courses", [], |r| r.get(0))
        .unwrap();
    assert_eq!(count, 0, "CASCADE must remove courses of deleted table");
}

#[test]
fn column_defaults_round_trip_on_minimal_insert() {
    // 反例防线: 只给必填列, 默认值必须与 19.json 一致
    let conn = db::open_memory().unwrap();
    conn.execute(
        "INSERT INTO time_tables (name, startDate, maxWeek, nodesPerDay, timeJson, color, isDefault, smartConfigJson, createdAt)
         VALUES ('T', '2026-09-07', 20, 12, '[]', '#FF6750A4', 0, '', 0)",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO courses (groupId, tableId, courseName, teacher, room, note, day, startNode, step, startWeek, endWeek, type, color, ownTime, startTime, endTime, credit, level)
         VALUES ('g1', 1, 'C', '', '', '', 1, 3, 2, 1, 16, 3, '#FF6750A4', 0, '', '', 0, 0)",
        [],
    )
    .unwrap();
    let (alias, color_mode, irr_node, irr_time, fixed_date, selected): (String, i64, i64, i64, Option<String>, String) = conn
        .query_row(
            "SELECT alias, colorMode, isIrregularNode, isIrregularTime, fixedDate, selectedWeeks FROM courses",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?)),
        )
        .unwrap();
    assert_eq!(alias, "");
    assert_eq!(color_mode, 0);
    assert_eq!(irr_node, 0);
    assert_eq!(irr_time, 0);
    assert_eq!(fixed_date, None);
    assert_eq!(selected, "");
    let (pre_bind, reminder, override_, import_src, jw_src, verified, period_id): (String, i64, Option<i64>, String, String, i64, Option<i64>) = conn
        .query_row(
            "SELECT preBindSnapshotJson, reminderEnabled, reminderOverride, importSourceJson, jwSchoolSourceJson, jwSchoolSourceVerified, periodTableId FROM time_tables",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)),
        )
        .unwrap();
    assert_eq!(pre_bind, "");
    assert_eq!(reminder, 1);
    assert_eq!(override_, None);
    assert_eq!(import_src, "");
    assert_eq!(jw_src, "");
    assert_eq!(verified, 0);
    assert_eq!(period_id, None);
}
