//! 迁移链 3→19, 逐条译自安卓 Migrations.kt(b356e2349), user_version 驱动。
//! 严禁破坏性兜底(AppDatabase.kt:66-67): 未知旧版本/更新版本一律报错, 数据不动。
//! v1-9 无导出 schema JSON, 旧库结构只能按各迁移 SQL 反推(见 tests/migrations.rs V3_SCHEMA)。
//! 每步一个事务, 失败回滚该步, user_version 只在步末推进 — 中断可续跑。

use rusqlite::Connection;

use super::schema;

/// 迁移链起点(Migrations.kt:185-186 ALL_MIGRATIONS 首条 3→4)。
pub const MIN_SUPPORTED_VERSION: u32 = 3;

/// 把库从当前 user_version 迁到 target。
/// - version 0 且无任何用户表 → 新建 v19(schema::CREATE_V19)
/// - version 0 但有表 / 0<version<3 / version>target → 报错拒绝, 不破坏
/// - 3<=version<=target → 逐步执行
pub fn migrate_to(conn: &Connection, target: u32) -> rusqlite::Result<()> {
    let version = user_version(conn)?;
    if version == target as i64 {
        return Ok(());
    }
    if version == 0 {
        if has_user_tables(conn)? {
            return Err(unsupported_version(0));
        }
        conn.execute_batch("BEGIN")?;
        let result = conn
            .execute_batch(schema::CREATE_V19)
            .and_then(|_| set_user_version(conn, target));
        finish(conn, result)?;
        return Ok(());
    }
    if version < MIN_SUPPORTED_VERSION as i64 || version > target as i64 {
        return Err(unsupported_version(version));
    }
    for from in version as u32..target {
        conn.execute_batch("BEGIN")?;
        let result = step(conn, from).and_then(|_| set_user_version(conn, from + 1));
        finish(conn, result)?;
    }
    Ok(())
}

fn finish(conn: &Connection, result: rusqlite::Result<()>) -> rusqlite::Result<()> {
    match result {
        Ok(()) => conn.execute_batch("COMMIT"),
        Err(e) => {
            let _ = conn.execute_batch("ROLLBACK");
            Err(e)
        }
    }
}

fn unsupported_version(version: i64) -> rusqlite::Error {
    rusqlite::Error::SqliteFailure(
        rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_ERROR),
        Some(format!(
            "sleepy.db user_version {version} has no non-destructive migration path (supported {MIN_SUPPORTED_VERSION}..{})",
            schema::SCHEMA_VERSION
        )),
    )
}

pub fn user_version(conn: &Connection) -> rusqlite::Result<i64> {
    conn.query_row("PRAGMA user_version", [], |r| r.get(0))
}

fn set_user_version(conn: &Connection, version: u32) -> rusqlite::Result<()> {
    conn.execute_batch(&format!("PRAGMA user_version = {version}"))
}

fn has_user_tables(conn: &Connection) -> rusqlite::Result<bool> {
    let count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%' AND name != 'room_master_table'",
        [],
        |r| r.get(0),
    )?;
    Ok(count > 0)
}

/// 单步迁移 from → from+1。SQL 逐字对位 Migrations.kt, 注释标证据行号。
fn step(conn: &Connection, from: u32) -> rusqlite::Result<()> {
    match from {
        // Migrations.kt:38-45 — v3→4 colorMode(issue#22)
        3 => conn.execute_batch(
            "ALTER TABLE courses ADD COLUMN colorMode INTEGER NOT NULL DEFAULT 0",
        ),
        // Migrations.kt:47-53 — v4→5 双标志列 + ownTime=1 回填(issue#23)
        4 => conn.execute_batch(
            "ALTER TABLE courses ADD COLUMN isIrregularNode INTEGER NOT NULL DEFAULT 0;
             ALTER TABLE courses ADD COLUMN isIrregularTime INTEGER NOT NULL DEFAULT 0;
             UPDATE courses SET isIrregularTime = 1 WHERE ownTime = 1;",
        ),
        // Migrations.kt:250-252 — v5→6 alias(issue#26)
        5 => conn.execute_batch(
            "ALTER TABLE courses ADD COLUMN alias TEXT NOT NULL DEFAULT ''",
        ),
        // Migrations.kt:255-266 — v6→7 import_drafts(issue#39)
        6 => conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS import_drafts (
                id TEXT NOT NULL PRIMARY KEY,
                sourceType TEXT NOT NULL DEFAULT '',
                sourceUrl TEXT NOT NULL DEFAULT '',
                payloadJson TEXT NOT NULL,
                createdAt INTEGER NOT NULL,
                updatedAt INTEGER NOT NULL
            )",
        ),
        // Migrations.kt:67-102,269-282 — v7→8 period_tables + 每旧课表同 id 作息表并绑定(issue#40)
        7 => migrate_7_8(conn),
        // Migrations.kt:180-182 — v8→9 preBindSnapshotJson(C2 换绑快照)
        8 => conn.execute_batch(
            "ALTER TABLE time_tables ADD COLUMN preBindSnapshotJson TEXT NOT NULL DEFAULT ''",
        ),
        // Migrations.kt:159-177 — v9→10 calendar_import_records
        9 => conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS calendar_import_records (
                id INTEGER PRIMARY KEY AUTOINCREMENT NOT NULL,
                tableId INTEGER NOT NULL,
                courseId INTEGER NOT NULL,
                eventDate TEXT NOT NULL,
                calendarId INTEGER NOT NULL,
                eventId INTEGER NOT NULL,
                batchId TEXT NOT NULL,
                fingerprint TEXT NOT NULL,
                alarmRequested INTEGER NOT NULL,
                createdAt INTEGER NOT NULL
            );
            CREATE UNIQUE INDEX IF NOT EXISTS index_calendar_import_records_tableId_courseId_eventDate_calendarId ON calendar_import_records (tableId, courseId, eventDate, calendarId);
            CREATE INDEX IF NOT EXISTS index_calendar_import_records_tableId ON calendar_import_records (tableId);
            CREATE INDEX IF NOT EXISTS index_calendar_import_records_batchId ON calendar_import_records (batchId);",
        ),
        // Migrations.kt:133-135 — v10→11 reminderEnabled 默认 1
        10 => conn.execute_batch(
            "ALTER TABLE time_tables ADD COLUMN reminderEnabled INTEGER NOT NULL DEFAULT 1",
        ),
        // Migrations.kt:148-157 — v11→12 course_colors(不回填)
        11 => conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS course_colors (
                tableKey TEXT NOT NULL,
                groupId TEXT NOT NULL,
                hue REAL NOT NULL,
                PRIMARY KEY (tableKey, groupId)
            )",
        ),
        // Migrations.kt:246 — v12→13 fixedDate
        12 => conn.execute_batch("ALTER TABLE courses ADD COLUMN fixedDate TEXT DEFAULT NULL"),
        // Migrations.kt:244 — v13→14 reminderOverride(三态, NULL=无手动选择)
        13 => conn.execute_batch(
            "ALTER TABLE time_tables ADD COLUMN reminderOverride INTEGER DEFAULT NULL",
        ),
        // Migrations.kt:242 — v14→15 importSourceJson
        14 => conn.execute_batch(
            "ALTER TABLE time_tables ADD COLUMN importSourceJson TEXT NOT NULL DEFAULT ''",
        ),
        // Migrations.kt:232 — v15→16 jwSchoolSourceJson
        15 => conn.execute_batch(
            "ALTER TABLE time_tables ADD COLUMN jwSchoolSourceJson TEXT NOT NULL DEFAULT ''",
        ),
        // Migrations.kt:234 — v16→17 jwSchoolSourceVerified
        16 => conn.execute_batch(
            "ALTER TABLE time_tables ADD COLUMN jwSchoolSourceVerified INTEGER NOT NULL DEFAULT 0",
        ),
        // Migrations.kt:237 — v17→18 comboScheduleJson(夏令冬令)
        17 => conn.execute_batch(
            "ALTER TABLE period_tables ADD COLUMN comboScheduleJson TEXT NOT NULL DEFAULT ''",
        ),
        // Migrations.kt:240 — v18→19 selectedWeeks
        18 => conn.execute_batch(
            "ALTER TABLE courses ADD COLUMN selectedWeeks TEXT NOT NULL DEFAULT ''",
        ),
        other => Err(rusqlite::Error::SqliteFailure(
            rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_ERROR),
            Some(format!("no migration registered for {other} → {}", other + 1)),
        )),
    }
}

/// v7→8(Migrations.kt:67-102): schema 三条 + 每旧课表生成同 id 作息表并绑定。
/// 保留旧课表 id 使回填确定性可逐行核对; 旧用户课表不意外共享同一份作息。
/// 兼容列(timeJson/nodesPerDay/smartConfigJson)保留原值作异常回退。
fn migrate_7_8(conn: &Connection) -> rusqlite::Result<()> {
    // Migrations.kt:269-282 MIGRATION_7_8_SCHEMA_STATEMENTS
    conn.execute_batch(
        "CREATE TABLE period_tables (
            id INTEGER PRIMARY KEY AUTOINCREMENT NOT NULL,
            name TEXT NOT NULL,
            nodesPerDay INTEGER NOT NULL,
            timeJson TEXT NOT NULL,
            smartConfigJson TEXT NOT NULL,
            createdAt INTEGER NOT NULL,
            updatedAt INTEGER NOT NULL );
        CREATE INDEX index_period_tables_createdAt ON period_tables(createdAt);
        ALTER TABLE time_tables ADD COLUMN periodTableId INTEGER;",
    )?;
    // Migrations.kt:73-99 — ORDER BY id 逐行: INSERT 同 id 作息表(updatedAt=createdAt), UPDATE 绑定
    let rows: Vec<(i64, String, i32, String, String, i64)> = {
        let mut stmt = conn.prepare(
            "SELECT id, name, nodesPerDay, timeJson, smartConfigJson, createdAt
             FROM time_tables ORDER BY id",
        )?;
        let mapped = stmt.query_map([], |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
            ))
        })?;
        mapped.collect::<rusqlite::Result<Vec<_>>>()?
    };
    for (id, name, nodes_per_day, time_json, smart_config_json, created_at) in rows {
        conn.execute(
            "INSERT INTO period_tables
               (id, name, nodesPerDay, timeJson, smartConfigJson, createdAt, updatedAt)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
            rusqlite::params![
                id,
                name,
                nodes_per_day,
                time_json,
                smart_config_json,
                created_at
            ],
        )?;
        conn.execute(
            "UPDATE time_tables SET periodTableId = ?1 WHERE id = ?1",
            [id],
        )?;
    }
    Ok(())
}
