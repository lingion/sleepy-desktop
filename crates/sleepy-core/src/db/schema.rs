//! v19 新建库 schema — 逐字对位安卓 Room 导出 19.json 的 createSql
//! (tests/fixtures/android/schemas/com.lingion.sleepy.data.AppDatabase/19.json)。
//! `${TABLE_NAME}` 替换为实体表名, 其余(列名/类型/默认值/索引/外键/复合主键)逐字保留。

use rusqlite::Connection;

/// AppDatabase.kt:21 — APP_DATABASE_VERSION = 19
pub const SCHEMA_VERSION: u32 = 19;

/// 19.json database.identityHash — Room 用它校验 schema 身份, 桌面建库写同值保互通。
pub const IDENTITY_HASH_V19: &str = "e6d0fc73dd9bb14d4d10395be1bcdba8";

/// 19.json 全部 createSql(六表 + 索引), 顺序: time_tables 先于 courses(FK 目标)。
/// Room 导出顺序为 courses 在前, SQLite 允许前向引用父表, 此处按依赖序执行, 语义等价。
pub const CREATE_V19: &str = "
CREATE TABLE IF NOT EXISTS `time_tables` (`id` INTEGER PRIMARY KEY AUTOINCREMENT NOT NULL, `name` TEXT NOT NULL, `startDate` TEXT NOT NULL, `maxWeek` INTEGER NOT NULL, `nodesPerDay` INTEGER NOT NULL, `timeJson` TEXT NOT NULL, `color` TEXT NOT NULL, `isDefault` INTEGER NOT NULL, `smartConfigJson` TEXT NOT NULL, `createdAt` INTEGER NOT NULL, `periodTableId` INTEGER, `preBindSnapshotJson` TEXT NOT NULL DEFAULT '', `reminderEnabled` INTEGER NOT NULL DEFAULT 1, `reminderOverride` INTEGER DEFAULT NULL, `importSourceJson` TEXT NOT NULL DEFAULT '', `jwSchoolSourceJson` TEXT NOT NULL DEFAULT '', `jwSchoolSourceVerified` INTEGER NOT NULL DEFAULT 0);
CREATE TABLE IF NOT EXISTS `courses` (`id` INTEGER PRIMARY KEY AUTOINCREMENT NOT NULL, `groupId` TEXT NOT NULL, `tableId` INTEGER NOT NULL, `courseName` TEXT NOT NULL, `teacher` TEXT NOT NULL, `room` TEXT NOT NULL, `note` TEXT NOT NULL, `alias` TEXT NOT NULL DEFAULT '', `day` INTEGER NOT NULL, `startNode` INTEGER NOT NULL, `step` INTEGER NOT NULL, `startWeek` INTEGER NOT NULL, `endWeek` INTEGER NOT NULL, `type` INTEGER NOT NULL, `color` TEXT NOT NULL, `colorMode` INTEGER NOT NULL DEFAULT 0, `ownTime` INTEGER NOT NULL, `isIrregularNode` INTEGER NOT NULL DEFAULT 0, `isIrregularTime` INTEGER NOT NULL DEFAULT 0, `startTime` TEXT NOT NULL, `endTime` TEXT NOT NULL, `credit` REAL NOT NULL, `level` INTEGER NOT NULL, `fixedDate` TEXT DEFAULT NULL, `selectedWeeks` TEXT NOT NULL DEFAULT '', FOREIGN KEY(`tableId`) REFERENCES `time_tables`(`id`) ON UPDATE NO ACTION ON DELETE CASCADE );
CREATE INDEX IF NOT EXISTS `index_courses_tableId` ON `courses` (`tableId`);
CREATE INDEX IF NOT EXISTS `index_courses_day` ON `courses` (`day`);
CREATE INDEX IF NOT EXISTS `index_courses_startWeek_endWeek` ON `courses` (`startWeek`, `endWeek`);
CREATE TABLE IF NOT EXISTS `period_tables` (`id` INTEGER PRIMARY KEY AUTOINCREMENT NOT NULL, `name` TEXT NOT NULL, `nodesPerDay` INTEGER NOT NULL, `timeJson` TEXT NOT NULL, `smartConfigJson` TEXT NOT NULL, `comboScheduleJson` TEXT NOT NULL DEFAULT '', `createdAt` INTEGER NOT NULL, `updatedAt` INTEGER NOT NULL);
CREATE INDEX IF NOT EXISTS `index_period_tables_createdAt` ON `period_tables` (`createdAt`);
CREATE TABLE IF NOT EXISTS `import_drafts` (`id` TEXT NOT NULL, `sourceType` TEXT NOT NULL DEFAULT '', `sourceUrl` TEXT NOT NULL DEFAULT '', `payloadJson` TEXT NOT NULL, `createdAt` INTEGER NOT NULL, `updatedAt` INTEGER NOT NULL, PRIMARY KEY(`id`));
CREATE TABLE IF NOT EXISTS `calendar_import_records` (`id` INTEGER PRIMARY KEY AUTOINCREMENT NOT NULL, `tableId` INTEGER NOT NULL, `courseId` INTEGER NOT NULL, `eventDate` TEXT NOT NULL, `calendarId` INTEGER NOT NULL, `eventId` INTEGER NOT NULL, `batchId` TEXT NOT NULL, `fingerprint` TEXT NOT NULL, `alarmRequested` INTEGER NOT NULL, `createdAt` INTEGER NOT NULL);
CREATE UNIQUE INDEX IF NOT EXISTS `index_calendar_import_records_tableId_courseId_eventDate_calendarId` ON `calendar_import_records` (`tableId`, `courseId`, `eventDate`, `calendarId`);
CREATE INDEX IF NOT EXISTS `index_calendar_import_records_tableId` ON `calendar_import_records` (`tableId`);
CREATE INDEX IF NOT EXISTS `index_calendar_import_records_batchId` ON `calendar_import_records` (`batchId`);
CREATE TABLE IF NOT EXISTS `course_colors` (`tableKey` TEXT NOT NULL, `groupId` TEXT NOT NULL, `hue` REAL NOT NULL, PRIMARY KEY(`tableKey`, `groupId`));
";

/// 19.json setupQueries — Room 身份表, 安卓 Room 打开桌面建的库时校验此 hash。
pub fn write_room_identity(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS room_master_table (id INTEGER PRIMARY KEY,identity_hash TEXT);",
    )?;
    conn.execute(
        "INSERT OR REPLACE INTO room_master_table (id,identity_hash) VALUES(42, ?1)",
        [IDENTITY_HASH_V19],
    )?;
    Ok(())
}
