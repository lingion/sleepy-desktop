//! SQLite 数据层: sleepy.db 打开/创建, schema v19 与安卓 Room 19.json 逐列一致。
//! 证据: AppDatabase.kt:21-73, 19.json(tests/fixtures/android/schemas)。
//! 严禁破坏性兜底(AppDatabase.kt:66-67): 非 v19 旧库一律报错, 数据不动。

pub mod schema;

use std::path::Path;

use rusqlite::Connection;

use crate::model::{Course, TimeTable};

/// 打开/创建 sleepy.db: 新建 → v19; 每次打开跑 onOpen 修复。
pub fn open(path: &Path) -> rusqlite::Result<Connection> {
    let conn = Connection::open(path)?;
    open_connection(conn)
}

/// 对已打开连接执行完整开库流程(建库/版本校验 + Room identity + onOpen 修复)。
pub fn open_connection(conn: Connection) -> rusqlite::Result<Connection> {
    conn.execute_batch("PRAGMA foreign_keys = ON;")?;
    let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if version == 0 {
        let existing: i64 = conn.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name NOT LIKE 'sqlite_%' AND name != 'room_master_table'",
            [],
            |r| r.get(0),
        )?;
        if existing > 0 {
            return Err(unsupported_version(0));
        }
        conn.execute_batch(schema::CREATE_V19)?;
        conn.execute_batch(&format!("PRAGMA user_version = {}", schema::SCHEMA_VERSION))?;
    } else if version != schema::SCHEMA_VERSION as i64 {
        return Err(unsupported_version(version));
    }
    schema::write_room_identity(&conn)?;
    repair_invalid_week_counts(&conn)?;
    Ok(conn)
}

fn unsupported_version(version: i64) -> rusqlite::Error {
    rusqlite::Error::SqliteFailure(
        rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_ERROR),
        Some(format!(
            "sleepy.db user_version {version} is not {} and has no non-destructive upgrade path here",
            schema::SCHEMA_VERSION
        )),
    )
}

/// 新建内存库(v19), 测试与预览用。
pub fn open_memory() -> rusqlite::Result<Connection> {
    open_connection(Connection::open_in_memory()?)
}

/// onOpen 修复(AppDatabase.kt:45-55): 旧编辑器允许 0 周课表;
/// maxWeek<1 时按该表课程 endWeek 最大值修复, 下限 1, 课程与身份保留。
pub fn repair_invalid_week_counts(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "UPDATE time_tables
         SET maxWeek = MAX(1, COALESCE(
             (SELECT MAX(endWeek) FROM courses WHERE tableId = time_tables.id), 1
         ))
         WHERE maxWeek < 1",
    )
}

/// 插入课程, 返回自增 id。ownTime 与 isIrregularTime 双列写同一值(单字段派生防漂移)。
pub fn insert_course(conn: &Connection, c: &Course) -> rusqlite::Result<i64> {
    conn.execute(
        "INSERT INTO courses (
            groupId, tableId, courseName, teacher, room, note, alias, day, startNode, step,
            startWeek, endWeek, type, color, colorMode, ownTime, isIrregularNode, isIrregularTime,
            startTime, endTime, credit, level, fixedDate, selectedWeeks
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?16, ?18, ?19, ?20, ?21, ?22, ?23)",
        rusqlite::params![
            c.group_id, c.table_id, c.course_name, c.teacher, c.room, c.note, c.alias,
            c.day, c.start_node, c.step, c.start_week, c.end_week, c.week_type, c.color,
            c.color_mode, c.own_time, c.is_irregular_node,
            c.start_time, c.end_time, c.credit, c.level, c.fixed_date, c.selected_weeks,
        ],
    )?;
    Ok(conn.last_insert_rowid())
}

/// 按 id 读课程。
pub fn get_course(conn: &Connection, id: i64) -> rusqlite::Result<Course> {
    conn.query_row(
        "SELECT id, groupId, tableId, courseName, teacher, room, note, alias, day, startNode, step,
                startWeek, endWeek, type, color, colorMode, ownTime, isIrregularNode,
                startTime, endTime, credit, level, fixedDate, selectedWeeks
         FROM courses WHERE id = ?1",
        [id],
        |r| {
            Ok(Course {
                id: r.get(0)?,
                group_id: r.get(1)?,
                table_id: r.get(2)?,
                course_name: r.get(3)?,
                teacher: r.get(4)?,
                room: r.get(5)?,
                note: r.get(6)?,
                alias: r.get(7)?,
                day: r.get(8)?,
                start_node: r.get(9)?,
                step: r.get(10)?,
                start_week: r.get(11)?,
                end_week: r.get(12)?,
                week_type: r.get(13)?,
                color: r.get(14)?,
                color_mode: r.get(15)?,
                own_time: r.get(16)?,
                is_irregular_node: r.get(17)?,
                start_time: r.get(18)?,
                end_time: r.get(19)?,
                credit: r.get(20)?,
                level: r.get(21)?,
                fixed_date: r.get(22)?,
                selected_weeks: r.get(23)?,
            })
        },
    )
}

/// 插入课表, 返回自增 id。
pub fn insert_time_table(conn: &Connection, t: &TimeTable) -> rusqlite::Result<i64> {
    conn.execute(
        "INSERT INTO time_tables (
            name, startDate, maxWeek, nodesPerDay, timeJson, color, isDefault, smartConfigJson,
            createdAt, periodTableId, preBindSnapshotJson, reminderEnabled, reminderOverride,
            importSourceJson, jwSchoolSourceJson, jwSchoolSourceVerified
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)",
        rusqlite::params![
            t.name, t.start_date, t.max_week, t.nodes_per_day, t.time_json, t.color,
            t.is_default, t.smart_config_json, t.created_at, t.period_table_id,
            t.pre_bind_snapshot_json, t.reminder_enabled, t.reminder_override,
            t.import_source_json, t.jw_school_source_json, t.jw_school_source_verified,
        ],
    )?;
    Ok(conn.last_insert_rowid())
}

/// 按 id 读课表。
pub fn get_time_table(conn: &Connection, id: i64) -> rusqlite::Result<TimeTable> {
    conn.query_row(
        "SELECT id, name, startDate, maxWeek, nodesPerDay, timeJson, color, isDefault,
                smartConfigJson, createdAt, periodTableId, preBindSnapshotJson, reminderEnabled,
                reminderOverride, importSourceJson, jwSchoolSourceJson, jwSchoolSourceVerified
         FROM time_tables WHERE id = ?1",
        [id],
        |r| {
            Ok(TimeTable {
                id: r.get(0)?,
                name: r.get(1)?,
                start_date: r.get(2)?,
                max_week: r.get(3)?,
                nodes_per_day: r.get(4)?,
                time_json: r.get(5)?,
                color: r.get(6)?,
                is_default: r.get(7)?,
                smart_config_json: r.get(8)?,
                created_at: r.get(9)?,
                period_table_id: r.get(10)?,
                pre_bind_snapshot_json: r.get(11)?,
                reminder_enabled: r.get(12)?,
                reminder_override: r.get(13)?,
                import_source_json: r.get(14)?,
                jw_school_source_json: r.get(15)?,
                jw_school_source_verified: r.get(16)?,
            })
        },
    )
}