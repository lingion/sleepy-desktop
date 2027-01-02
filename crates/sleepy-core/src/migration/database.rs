//! MigrationDatabaseCodec.kt 直译 (基线 b356e2349)。
//! database 模块 codec — 四表结构化快照。DTO 与实体字段一一对应, 列名稳定,
//! ignoreUnknownKeys 向前兼容; 导出冻结一次快照, 导入先完整解码再写库。
//!
//! 缺陷保留 (台账 android-backup-dto-gap): TimeTableRow 缺 jwSchoolSourceVerified 列,
//! 导入后恒 false; 伪造备份注入该列同样被忽略。对照锚 JwSchoolSourceBackupTest。

use serde::{Deserialize, Serialize};

use crate::model::{Course, ImportDraft, PeriodTable, TimeTable};
use crate::time_table::DEFAULT_TIME_JSON;

fn default_time_json() -> String {
    DEFAULT_TIME_JSON.to_string()
}

fn default_color() -> String {
    "#FF6750A4".to_string()
}

fn default_max_week() -> i32 {
    20
}

fn default_nodes_per_day() -> i32 {
    12
}

fn default_true() -> bool {
    true
}

/// 课程 DTO (MigrationDatabaseCodec.kt:22-49)。type 构造默认 0 (非实体默认 3)。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CourseRow {
    pub id: i64,
    pub group_id: String,
    pub table_id: i64,
    pub course_name: String,
    #[serde(default)]
    pub teacher: String,
    #[serde(default)]
    pub room: String,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub alias: String,
    pub day: i32,
    pub start_node: i32,
    pub step: i32,
    pub start_week: i32,
    pub end_week: i32,
    #[serde(rename = "type", default)]
    pub week_type: i32,
    pub color: String,
    #[serde(default)]
    pub color_mode: i32,
    #[serde(default)]
    pub own_time: bool,
    #[serde(default)]
    pub is_irregular_node: bool,
    #[serde(default)]
    pub is_irregular_time: bool,
    #[serde(default)]
    pub start_time: String,
    #[serde(default)]
    pub end_time: String,
    #[serde(default)]
    pub credit: f32,
    #[serde(default)]
    pub level: i32,
    #[serde(default)]
    pub fixed_date: Option<String>,
    #[serde(default)]
    pub selected_weeks: String,
}

impl CourseRow {
    /// Kotlin 构造默认值对位 (测试夹具用)。
    pub fn defaults() -> Self {
        Self {
            id: 0,
            group_id: String::new(),
            table_id: 0,
            course_name: String::new(),
            teacher: String::new(),
            room: String::new(),
            note: String::new(),
            alias: String::new(),
            day: 1,
            start_node: 1,
            step: 1,
            start_week: 1,
            end_week: 1,
            week_type: 0,
            color: String::new(),
            color_mode: 0,
            own_time: false,
            is_irregular_node: false,
            is_irregular_time: false,
            start_time: String::new(),
            end_time: String::new(),
            credit: 0.0,
            level: 0,
            fixed_date: None,
            selected_weeks: String::new(),
        }
    }
}

/// 课表 DTO (MigrationDatabaseCodec.kt:51-69)。
/// 已知安卓缺陷保留: 无 jwSchoolSourceVerified 列, 禁补 (JwSchoolSourceBackupTest 对照锚)。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TimeTableRow {
    pub id: i64,
    pub name: String,
    pub start_date: String,
    #[serde(default = "default_max_week")]
    pub max_week: i32,
    #[serde(default = "default_nodes_per_day")]
    pub nodes_per_day: i32,
    // 基线 :58/:76 timeJson 无默认值: 缺字段拒包 (kotlinx MissingFieldException 对位)。
    pub time_json: String,
    #[serde(default = "default_color")]
    pub color: String,
    #[serde(default)]
    pub is_default: bool,
    #[serde(default)]
    pub smart_config_json: String,
    pub created_at: i64,
    #[serde(default)]
    pub period_table_id: Option<i64>,
    #[serde(default)]
    pub pre_bind_snapshot_json: String,
    #[serde(default = "default_true")]
    pub reminder_enabled: bool,
    #[serde(default)]
    pub reminder_override: Option<bool>,
    #[serde(default)]
    pub import_source_json: String,
    #[serde(default)]
    pub jw_school_source_json: String,
}

impl TimeTableRow {
    pub fn defaults() -> Self {
        Self {
            id: 0,
            name: String::new(),
            start_date: String::new(),
            max_week: 20,
            nodes_per_day: 12,
            time_json: default_time_json(),
            color: default_color(),
            is_default: false,
            smart_config_json: String::new(),
            created_at: 0,
            period_table_id: None,
            pre_bind_snapshot_json: String::new(),
            reminder_enabled: true,
            reminder_override: None,
            import_source_json: String::new(),
            jw_school_source_json: String::new(),
        }
    }
}

/// 独立时间节次表 DTO (MigrationDatabaseCodec.kt:71-81)。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PeriodTableRow {
    pub id: i64,
    pub name: String,
    #[serde(default = "default_nodes_per_day")]
    pub nodes_per_day: i32,
    // 基线 :58/:76 timeJson 无默认值: 缺字段拒包 (kotlinx MissingFieldException 对位)。
    pub time_json: String,
    #[serde(default)]
    pub smart_config_json: String,
    #[serde(default)]
    pub combo_schedule_json: String,
    pub created_at: i64,
    pub updated_at: i64,
}

impl PeriodTableRow {
    pub fn defaults() -> Self {
        Self {
            id: 0,
            name: String::new(),
            nodes_per_day: 12,
            time_json: default_time_json(),
            smart_config_json: String::new(),
            combo_schedule_json: String::new(),
            created_at: 0,
            updated_at: 0,
        }
    }
}

/// 导入草稿 DTO (MigrationDatabaseCodec.kt:83-91)。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportDraftRow {
    pub id: String,
    #[serde(default)]
    pub source_type: String,
    #[serde(default)]
    pub source_url: String,
    pub payload_json: String,
    pub created_at: i64,
    pub updated_at: i64,
}

impl ImportDraftRow {
    pub fn defaults() -> Self {
        Self {
            id: String::new(),
            source_type: String::new(),
            source_url: String::new(),
            payload_json: String::new(),
            created_at: 0,
            updated_at: 0,
        }
    }
}

/// 四表快照 (MigrationDatabaseCodec.kt:93-99)。
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DatabaseSnapshot {
    #[serde(default)]
    pub period_tables: Vec<PeriodTableRow>,
    #[serde(default)]
    pub time_tables: Vec<TimeTableRow>,
    #[serde(default)]
    pub courses: Vec<CourseRow>,
    #[serde(default)]
    pub import_drafts: Vec<ImportDraftRow>,
}

/// 快照 → JSON 文本 (encodeDefaults=true)。
pub fn encode(snapshot: &DatabaseSnapshot) -> String {
    serde_json::to_string(snapshot).expect("DatabaseSnapshot serialization is infallible")
}

/// JSON 文本 → 快照 (ignoreUnknownKeys=true)。
pub fn decode(text: &str) -> Result<DatabaseSnapshot, serde_json::Error> {
    serde_json::from_str(text)
}

// ---- 实体 ↔ DTO ----

pub fn course_to_row(c: &Course) -> CourseRow {
    CourseRow {
        id: c.id,
        group_id: c.group_id.clone(),
        table_id: c.table_id,
        course_name: c.course_name.clone(),
        teacher: c.teacher.clone(),
        room: c.room.clone(),
        note: c.note.clone(),
        alias: c.alias.clone(),
        day: c.day,
        start_node: c.start_node,
        step: c.step,
        start_week: c.start_week,
        end_week: c.end_week,
        week_type: c.week_type,
        color: c.color.clone(),
        color_mode: c.color_mode,
        own_time: c.own_time,
        is_irregular_node: c.is_irregular_node,
        is_irregular_time: c.is_irregular_time(),
        start_time: c.start_time.clone(),
        end_time: c.end_time.clone(),
        credit: c.credit,
        level: c.level,
        fixed_date: c.fixed_date.clone(),
        selected_weeks: c.selected_weeks.clone(),
    }
}

pub fn time_table_to_row(t: &TimeTable) -> TimeTableRow {
    TimeTableRow {
        id: t.id,
        name: t.name.clone(),
        start_date: t.start_date.clone(),
        max_week: t.max_week,
        nodes_per_day: t.nodes_per_day,
        time_json: t.time_json.clone(),
        color: t.color.clone(),
        is_default: t.is_default,
        smart_config_json: t.smart_config_json.clone(),
        created_at: t.created_at,
        period_table_id: t.period_table_id,
        pre_bind_snapshot_json: t.pre_bind_snapshot_json.clone(),
        reminder_enabled: t.reminder_enabled,
        reminder_override: t.reminder_override,
        import_source_json: t.import_source_json.clone(),
        jw_school_source_json: t.jw_school_source_json.clone(),
        // 缺陷保留: jw_school_source_verified 不进 DTO
    }
}

pub fn period_table_to_row(p: &PeriodTable) -> PeriodTableRow {
    PeriodTableRow {
        id: p.id,
        name: p.name.clone(),
        nodes_per_day: p.nodes_per_day,
        time_json: p.time_json.clone(),
        smart_config_json: p.smart_config_json.clone(),
        combo_schedule_json: p.combo_schedule_json.clone(),
        created_at: p.created_at,
        updated_at: p.updated_at,
    }
}

pub fn draft_to_row(d: &ImportDraft) -> ImportDraftRow {
    ImportDraftRow {
        id: d.id.clone(),
        source_type: d.source_type.clone(),
        source_url: d.source_url.clone(),
        payload_json: d.payload_json.clone(),
        created_at: d.created_at,
        updated_at: d.updated_at,
    }
}

pub fn course_from_row(r: &CourseRow) -> Course {
    Course {
        id: r.id,
        group_id: r.group_id.clone(),
        table_id: r.table_id,
        course_name: r.course_name.clone(),
        teacher: r.teacher.clone(),
        room: r.room.clone(),
        note: r.note.clone(),
        alias: r.alias.clone(),
        day: r.day,
        start_node: r.start_node,
        step: r.step,
        start_week: r.start_week,
        end_week: r.end_week,
        week_type: r.week_type,
        color: r.color.clone(),
        color_mode: r.color_mode,
        own_time: r.own_time,
        is_irregular_node: r.is_irregular_node,
        start_time: r.start_time.clone(),
        end_time: r.end_time.clone(),
        credit: r.credit,
        level: r.level,
        fixed_date: r.fixed_date.clone(),
        selected_weeks: r.selected_weeks.clone(),
    }
}

pub fn time_table_from_row(r: &TimeTableRow) -> TimeTable {
    TimeTable {
        id: r.id,
        name: r.name.clone(),
        start_date: r.start_date.clone(),
        max_week: r.max_week,
        nodes_per_day: r.nodes_per_day,
        time_json: r.time_json.clone(),
        color: r.color.clone(),
        is_default: r.is_default,
        smart_config_json: r.smart_config_json.clone(),
        created_at: r.created_at,
        period_table_id: r.period_table_id,
        pre_bind_snapshot_json: r.pre_bind_snapshot_json.clone(),
        reminder_enabled: r.reminder_enabled,
        reminder_override: r.reminder_override,
        import_source_json: r.import_source_json.clone(),
        jw_school_source_json: r.jw_school_source_json.clone(),
        jw_school_source_verified: false, // 缺陷保留: DTO 无此列, 恒 false
    }
}

pub fn period_table_from_row(r: &PeriodTableRow) -> PeriodTable {
    PeriodTable {
        id: r.id,
        name: r.name.clone(),
        nodes_per_day: r.nodes_per_day,
        time_json: r.time_json.clone(),
        smart_config_json: r.smart_config_json.clone(),
        combo_schedule_json: r.combo_schedule_json.clone(),
        created_at: r.created_at,
        updated_at: r.updated_at,
    }
}

pub fn draft_from_row(r: &ImportDraftRow) -> ImportDraft {
    ImportDraft {
        id: r.id.clone(),
        source_type: r.source_type.clone(),
        source_url: r.source_url.clone(),
        payload_json: r.payload_json.clone(),
        created_at: r.created_at,
        updated_at: r.updated_at,
    }
}

// ---- DAO 面抽象 (Room DAO → trait; SQLite 实现归 app/repository 接线) ----
// 语义: id==0 自增并返回新 id; id!=0 保留显式 id (REPLACE); insert_all = REPLACE 整批重插。

pub trait CourseDao {
    fn insert(&mut self, course: Course) -> i64;
    fn insert_keep_id(&mut self, course: Course) -> i64;
    fn delete_all(&mut self);
    fn get_all(&self) -> Vec<Course>;

    /// 备份导出面 (MigrationDatabaseCodec.kt:116): CourseRow.isIrregularTime 取实体
    /// 独立列 (CourseEntity.kt:110 @ColumnInfo, 仅注释约定与 ownTime 同值)。
    /// 桌面 Course 模型无独立字段, 默认实现经 course_to_row 派生 (正常不变量下等价);
    /// SQLite 实现覆写为直读 isIrregularTime 列, 两列漂移的异常数据不被派生值抹掉。
    fn get_all_rows(&self) -> Vec<CourseRow> {
        self.get_all().iter().map(course_to_row).collect()
    }

    /// 备份恢复面 (applyOverwrite 路径, 对位安卓 applySnapshot): 按 CourseRow 原样写回,
    /// 保留包内原始主键 id, 且 isIrregularTime 取 row 自带的独立列值, 不从 ownTime 重新派生。
    /// 两列漂移的异常旧课撤销/恢复时, 独立列的原始取值必须原样落库, 不被 insert_keep_id
    /// 的同值双写契约覆盖。默认实现回退到旧路径 (经 Course 派生, 正常不变量下等价)。
    fn insert_keep_id_row(&mut self, row: &CourseRow) -> i64 {
        self.insert_keep_id(course_from_row(row))
    }
}

pub trait TimeTableDao {
    fn insert(&mut self, table: TimeTable) -> i64;
    fn insert_all(&mut self, tables: Vec<TimeTable>);
    fn delete_all(&mut self);
    fn get_all(&self) -> Vec<TimeTable>;
}

pub trait PeriodTableDao {
    fn insert(&mut self, table: PeriodTable) -> i64;
    fn insert_all(&mut self, tables: Vec<PeriodTable>);
    fn delete_all(&mut self);
    fn get_all(&self) -> Vec<PeriodTable>;
}

pub trait ImportDraftDao {
    fn upsert(&mut self, draft: ImportDraft);
    fn delete_all(&mut self);
    fn get_all(&self) -> Vec<ImportDraft>;
}

// ---- SQLite 实现 (Room DAO → rusqlite) ----
// 语义对位: @Insert(REPLACE) = id==0 自增 / id!=0 按显式 id 覆盖;
// getAll 排序照抄 @Query (time_tables/period_tables createdAt DESC,
// import_drafts updatedAt DESC, courses 无 ORDER BY)。
// DAO 失败在安卓侧是抛异常, 这里以 expect 中止 (导入路径不允许带伤继续)。

use rusqlite::Connection;

/// 四表 DAO 的 SQLite 实现。Connection 以共享引用持有 (&Connection 即可执行语句),
/// 同一实例可分别以 &mut dyn 借用四次传给 apply_overwrite/apply_merge。
pub struct SqliteDaos<'a> {
    conn: &'a Connection,
}

impl<'a> SqliteDaos<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    /// TimeTableDao.getDefault (TimeTableDao.kt:52): WHERE isDefault = 1 LIMIT 1。
    pub fn get_default(&self) -> Option<TimeTable> {
        self.conn
            .query_row(
                &format!(
                    "SELECT {TIME_TABLE_COLUMNS} FROM time_tables WHERE isDefault = 1 LIMIT 1"
                ),
                [],
                time_table_from_sql,
            )
            .optional()
            .expect("time_tables getDefault failed")
    }
}

use rusqlite::OptionalExtension;

const COURSE_COLUMNS: &str = "id, groupId, tableId, courseName, teacher, room, note, alias, day, \
startNode, step, startWeek, endWeek, type, color, colorMode, ownTime, isIrregularNode, \
startTime, endTime, credit, level, fixedDate, selectedWeeks";

const TIME_TABLE_COLUMNS: &str = "id, name, startDate, maxWeek, nodesPerDay, timeJson, color, \
isDefault, smartConfigJson, createdAt, periodTableId, preBindSnapshotJson, reminderEnabled, \
reminderOverride, importSourceJson, jwSchoolSourceJson, jwSchoolSourceVerified";

const PERIOD_TABLE_COLUMNS: &str = "id, name, nodesPerDay, timeJson, smartConfigJson, \
comboScheduleJson, createdAt, updatedAt";

const IMPORT_DRAFT_COLUMNS: &str = "id, sourceType, sourceUrl, payloadJson, createdAt, updatedAt";

/// 课程写入: id==0 省略主键走自增, 否则带 id REPLACE。
/// ownTime/isIrregularTime 双列同值 (与 db::insert_course 同一防漂移契约)。
fn write_course(conn: &Connection, c: &Course) -> rusqlite::Result<i64> {
    if c.id == 0 {
        conn.execute(
            "INSERT OR REPLACE INTO courses (
                groupId, tableId, courseName, teacher, room, note, alias, day, startNode, step,
                startWeek, endWeek, type, color, colorMode, ownTime, isIrregularNode,
                isIrregularTime, startTime, endTime, credit, level, fixedDate, selectedWeeks
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16,
                ?17, ?16, ?18, ?19, ?20, ?21, ?22, ?23)",
            rusqlite::params![
                c.group_id,
                c.table_id,
                c.course_name,
                c.teacher,
                c.room,
                c.note,
                c.alias,
                c.day,
                c.start_node,
                c.step,
                c.start_week,
                c.end_week,
                c.week_type,
                c.color,
                c.color_mode,
                c.own_time,
                c.is_irregular_node,
                c.start_time,
                c.end_time,
                c.credit,
                c.level,
                c.fixed_date,
                c.selected_weeks,
            ],
        )?;
        Ok(conn.last_insert_rowid())
    } else {
        conn.execute(
            "INSERT OR REPLACE INTO courses (
                id, groupId, tableId, courseName, teacher, room, note, alias, day, startNode,
                step, startWeek, endWeek, type, color, colorMode, ownTime, isIrregularNode,
                isIrregularTime, startTime, endTime, credit, level, fixedDate, selectedWeeks
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16,
                ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25)",
            rusqlite::params![
                c.id,
                c.group_id,
                c.table_id,
                c.course_name,
                c.teacher,
                c.room,
                c.note,
                c.alias,
                c.day,
                c.start_node,
                c.step,
                c.start_week,
                c.end_week,
                c.week_type,
                c.color,
                c.color_mode,
                c.own_time,
                c.is_irregular_node,
                c.own_time,
                c.start_time,
                c.end_time,
                c.credit,
                c.level,
                c.fixed_date,
                c.selected_weeks,
            ],
        )?;
        Ok(c.id)
    }
}

/// 恢复专用写入: 始终保留包内原始主键 id, isIrregularTime 取 `row` 自带独立列值,
/// 不从 ownTime 重新派生, 容许两列漂移的异常旧课原样往返 (G14C-186/G14C-061)。
fn write_course_row(conn: &Connection, row: &CourseRow) -> rusqlite::Result<i64> {
    conn.execute(
        "INSERT OR REPLACE INTO courses (
            id, groupId, tableId, courseName, teacher, room, note, alias, day, startNode,
            step, startWeek, endWeek, type, color, colorMode, ownTime, isIrregularNode,
            isIrregularTime, startTime, endTime, credit, level, fixedDate, selectedWeeks
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16,
            ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25)",
        rusqlite::params![
            row.id,
            row.group_id,
            row.table_id,
            row.course_name,
            row.teacher,
            row.room,
            row.note,
            row.alias,
            row.day,
            row.start_node,
            row.step,
            row.start_week,
            row.end_week,
            row.week_type,
            row.color,
            row.color_mode,
            row.own_time,
            row.is_irregular_node,
            row.is_irregular_time,
            row.start_time,
            row.end_time,
            row.credit,
            row.level,
            row.fixed_date,
            row.selected_weeks,
        ],
    )?;
    Ok(row.id)
}

fn write_time_table(conn: &Connection, t: &TimeTable) -> rusqlite::Result<i64> {
    if t.id == 0 {
        conn.execute(
            "INSERT OR REPLACE INTO time_tables (
                name, startDate, maxWeek, nodesPerDay, timeJson, color, isDefault, smartConfigJson,
                createdAt, periodTableId, preBindSnapshotJson, reminderEnabled, reminderOverride,
                importSourceJson, jwSchoolSourceJson, jwSchoolSourceVerified
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)",
            rusqlite::params![
                t.name,
                t.start_date,
                t.max_week,
                t.nodes_per_day,
                t.time_json,
                t.color,
                t.is_default,
                t.smart_config_json,
                t.created_at,
                t.period_table_id,
                t.pre_bind_snapshot_json,
                t.reminder_enabled,
                t.reminder_override,
                t.import_source_json,
                t.jw_school_source_json,
                t.jw_school_source_verified,
            ],
        )?;
        Ok(conn.last_insert_rowid())
    } else {
        conn.execute(
            "INSERT OR REPLACE INTO time_tables (
                id, name, startDate, maxWeek, nodesPerDay, timeJson, color, isDefault,
                smartConfigJson, createdAt, periodTableId, preBindSnapshotJson, reminderEnabled,
                reminderOverride, importSourceJson, jwSchoolSourceJson, jwSchoolSourceVerified
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)",
            rusqlite::params![
                t.id,
                t.name,
                t.start_date,
                t.max_week,
                t.nodes_per_day,
                t.time_json,
                t.color,
                t.is_default,
                t.smart_config_json,
                t.created_at,
                t.period_table_id,
                t.pre_bind_snapshot_json,
                t.reminder_enabled,
                t.reminder_override,
                t.import_source_json,
                t.jw_school_source_json,
                t.jw_school_source_verified,
            ],
        )?;
        Ok(t.id)
    }
}

fn write_period_table(conn: &Connection, p: &PeriodTable) -> rusqlite::Result<i64> {
    if p.id == 0 {
        conn.execute(
            "INSERT OR REPLACE INTO period_tables (
                name, nodesPerDay, timeJson, smartConfigJson, comboScheduleJson, createdAt, updatedAt
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            rusqlite::params![
                p.name, p.nodes_per_day, p.time_json, p.smart_config_json,
                p.combo_schedule_json, p.created_at, p.updated_at,
            ],
        )?;
        Ok(conn.last_insert_rowid())
    } else {
        conn.execute(
            "INSERT OR REPLACE INTO period_tables (
                id, name, nodesPerDay, timeJson, smartConfigJson, comboScheduleJson, createdAt, updatedAt
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            rusqlite::params![
                p.id, p.name, p.nodes_per_day, p.time_json, p.smart_config_json,
                p.combo_schedule_json, p.created_at, p.updated_at,
            ],
        )?;
        Ok(p.id)
    }
}

fn write_import_draft(conn: &Connection, d: &ImportDraft) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT OR REPLACE INTO import_drafts (
            id, sourceType, sourceUrl, payloadJson, createdAt, updatedAt
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        rusqlite::params![
            d.id,
            d.source_type,
            d.source_url,
            d.payload_json,
            d.created_at,
            d.updated_at,
        ],
    )?;
    Ok(())
}

fn course_from_sql(r: &rusqlite::Row) -> rusqlite::Result<Course> {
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
}

fn time_table_from_sql(r: &rusqlite::Row) -> rusqlite::Result<TimeTable> {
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
}

fn period_table_from_sql(r: &rusqlite::Row) -> rusqlite::Result<PeriodTable> {
    Ok(PeriodTable {
        id: r.get(0)?,
        name: r.get(1)?,
        nodes_per_day: r.get(2)?,
        time_json: r.get(3)?,
        smart_config_json: r.get(4)?,
        combo_schedule_json: r.get(5)?,
        created_at: r.get(6)?,
        updated_at: r.get(7)?,
    })
}

fn import_draft_from_sql(r: &rusqlite::Row) -> rusqlite::Result<ImportDraft> {
    Ok(ImportDraft {
        id: r.get(0)?,
        source_type: r.get(1)?,
        source_url: r.get(2)?,
        payload_json: r.get(3)?,
        created_at: r.get(4)?,
        updated_at: r.get(5)?,
    })
}

fn rows<T>(
    conn: &Connection,
    sql: &str,
    map: fn(&rusqlite::Row) -> rusqlite::Result<T>,
) -> rusqlite::Result<Vec<T>> {
    let mut stmt = conn.prepare(sql)?;
    let iter = stmt.query_map([], map)?;
    iter.collect()
}

impl CourseDao for SqliteDaos<'_> {
    fn insert(&mut self, course: Course) -> i64 {
        write_course(self.conn, &course).expect("courses insert failed")
    }

    fn insert_keep_id(&mut self, course: Course) -> i64 {
        write_course(self.conn, &course).expect("courses insertKeepId failed")
    }

    fn delete_all(&mut self) {
        self.conn
            .execute("DELETE FROM courses", [])
            .expect("courses deleteAll failed");
    }

    fn get_all(&self) -> Vec<Course> {
        rows(
            self.conn,
            &format!("SELECT {COURSE_COLUMNS} FROM courses"),
            course_from_sql,
        )
        .expect("courses getAll failed")
    }

    /// 覆写导出面: 尾列直读 isIrregularTime 独立列 (基线 :116),
    /// 两列漂移的异常库数据不被 ownTime 派生值抹掉。
    fn get_all_rows(&self) -> Vec<CourseRow> {
        rows(
            self.conn,
            &format!("SELECT {COURSE_COLUMNS}, isIrregularTime FROM courses"),
            |r| {
                let mut row = course_to_row(&course_from_sql(r)?);
                row.is_irregular_time = r.get(24)?;
                Ok(row)
            },
        )
        .expect("courses getAll rows failed")
    }

    /// 覆写恢复面: 原样写回 CourseRow, 保留原始主键且 isIrregularTime 取 row 独立列值。
    fn insert_keep_id_row(&mut self, row: &CourseRow) -> i64 {
        write_course_row(self.conn, row).expect("courses insertKeepIdRow failed")
    }
}

impl TimeTableDao for SqliteDaos<'_> {
    fn insert(&mut self, table: TimeTable) -> i64 {
        write_time_table(self.conn, &table).expect("time_tables insert failed")
    }

    fn insert_all(&mut self, tables: Vec<TimeTable>) {
        for table in tables {
            write_time_table(self.conn, &table).expect("time_tables insertAll failed");
        }
    }

    fn delete_all(&mut self) {
        self.conn
            .execute("DELETE FROM time_tables", [])
            .expect("time_tables deleteAll failed");
    }

    fn get_all(&self) -> Vec<TimeTable> {
        rows(
            self.conn,
            &format!("SELECT {TIME_TABLE_COLUMNS} FROM time_tables ORDER BY createdAt DESC"),
            time_table_from_sql,
        )
        .expect("time_tables getAll failed")
    }
}

impl PeriodTableDao for SqliteDaos<'_> {
    fn insert(&mut self, table: PeriodTable) -> i64 {
        write_period_table(self.conn, &table).expect("period_tables insert failed")
    }

    fn insert_all(&mut self, tables: Vec<PeriodTable>) {
        for table in tables {
            write_period_table(self.conn, &table).expect("period_tables insertAll failed");
        }
    }

    fn delete_all(&mut self) {
        self.conn
            .execute("DELETE FROM period_tables", [])
            .expect("period_tables deleteAll failed");
    }

    fn get_all(&self) -> Vec<PeriodTable> {
        rows(
            self.conn,
            &format!("SELECT {PERIOD_TABLE_COLUMNS} FROM period_tables ORDER BY createdAt DESC"),
            period_table_from_sql,
        )
        .expect("period_tables getAll failed")
    }
}

impl ImportDraftDao for SqliteDaos<'_> {
    fn upsert(&mut self, draft: ImportDraft) {
        write_import_draft(self.conn, &draft).expect("import_drafts upsert failed");
    }

    fn delete_all(&mut self) {
        self.conn
            .execute("DELETE FROM import_drafts", [])
            .expect("import_drafts deleteAll failed");
    }

    fn get_all(&self) -> Vec<ImportDraft> {
        rows(
            self.conn,
            &format!("SELECT {IMPORT_DRAFT_COLUMNS} FROM import_drafts ORDER BY updatedAt DESC"),
            import_draft_from_sql,
        )
        .expect("import_drafts getAll failed")
    }
}

/// 收集四表全量快照 (MigrationDatabaseCodec.kt:177-187)。
pub fn collect(
    course_dao: &dyn CourseDao,
    time_table_dao: &dyn TimeTableDao,
    period_table_dao: &dyn PeriodTableDao,
    import_draft_dao: &dyn ImportDraftDao,
) -> DatabaseSnapshot {
    DatabaseSnapshot {
        period_tables: period_table_dao
            .get_all()
            .iter()
            .map(period_table_to_row)
            .collect(),
        time_tables: time_table_dao
            .get_all()
            .iter()
            .map(time_table_to_row)
            .collect(),
        courses: course_dao.get_all_rows(),
        import_drafts: import_draft_dao
            .get_all()
            .iter()
            .map(draft_to_row)
            .collect(),
    }
}

impl DatabaseSnapshot {
    /// maxWeek<=0 的行按该表课程 endWeek 最大值修复, 下限 1, 无课表兜底 1
    /// (MigrationDatabaseCodec.kt:189-196)。源快照不被修改。
    fn recovered_time_tables(&self) -> Vec<TimeTableRow> {
        let mut last_course_weeks: std::collections::HashMap<i64, i32> =
            std::collections::HashMap::new();
        for course in &self.courses {
            let entry = last_course_weeks.entry(course.table_id).or_insert(1);
            *entry = (*entry).max(course.end_week);
        }
        self.time_tables
            .iter()
            .map(|row| {
                if row.max_week > 0 {
                    row.clone()
                } else {
                    TimeTableRow {
                        max_week: *last_course_weeks.get(&row.id).unwrap_or(&1),
                        ..row.clone()
                    }
                }
            })
            .collect()
    }
}

impl DatabaseSnapshot {
    /// 能落库的课程: 所属课表不在包内的孤儿课会违反外键, 跳过。
    pub fn restorable_courses(&self) -> Vec<&CourseRow> {
        let table_ids: std::collections::HashSet<i64> = self
            .recovered_time_tables()
            .iter()
            .map(|row| row.id)
            .collect();
        self.courses
            .iter()
            .filter(|course| table_ids.contains(&course.table_id))
            .collect()
    }
}

/// 覆盖导入: 四表全量替换, 保留包内原始 ID 与关系。
/// 写入顺序遵循 FK: period_tables → time_tables → courses; import_drafts 无 FK。
pub fn apply_overwrite(
    snapshot: &DatabaseSnapshot,
    course_dao: &mut dyn CourseDao,
    time_table_dao: &mut dyn TimeTableDao,
    period_table_dao: &mut dyn PeriodTableDao,
    import_draft_dao: &mut dyn ImportDraftDao,
) {
    import_draft_dao.delete_all();
    course_dao.delete_all();
    time_table_dao.delete_all();
    period_table_dao.delete_all();
    period_table_dao.insert_all(
        snapshot
            .period_tables
            .iter()
            .map(period_table_from_row)
            .collect(),
    );
    time_table_dao.insert_all(
        snapshot
            .recovered_time_tables()
            .iter()
            .map(time_table_from_row)
            .collect(),
    );
    for course in snapshot.restorable_courses() {
        course_dao.insert_keep_id_row(course);
    }
    for draft in &snapshot.import_drafts {
        import_draft_dao.upsert(draft_from_row(draft));
    }
}

/// 合并导入: 保留本机数据, 追加班内数据。
/// 表/课以新自增 ID 落库并重映射 FK; 草稿主键是业务字符串 ID, 同 ID upsert。
/// 本机已有表时: 导入行 isDefault=false, reminderEnabled=false, reminderOverride=null
/// (追加班内备份不改变本机提醒选择)。
pub fn apply_merge(
    snapshot: &DatabaseSnapshot,
    course_dao: &mut dyn CourseDao,
    time_table_dao: &mut dyn TimeTableDao,
    period_table_dao: &mut dyn PeriodTableDao,
    import_draft_dao: &mut dyn ImportDraftDao,
) -> std::collections::HashMap<i64, i64> {
    let has_local_tables = !time_table_dao.get_all().is_empty();
    let mut period_id_map: std::collections::HashMap<i64, i64> = std::collections::HashMap::new();
    for row in &snapshot.period_tables {
        let new_id = period_table_dao.insert(PeriodTable {
            id: 0,
            ..period_table_from_row(row)
        });
        period_id_map.insert(row.id, new_id);
    }
    let mut table_id_map: std::collections::HashMap<i64, i64> = std::collections::HashMap::new();
    for row in &snapshot.recovered_time_tables() {
        let mut entity = time_table_from_row(row);
        entity.id = 0;
        if has_local_tables {
            entity.is_default = false;
            entity.reminder_enabled = false;
            entity.reminder_override = None;
        }
        entity.period_table_id = row
            .period_table_id
            .and_then(|id| period_id_map.get(&id).copied());
        let new_id = time_table_dao.insert(entity);
        table_id_map.insert(row.id, new_id);
    }
    for row in &snapshot.courses {
        let Some(new_table_id) = table_id_map.get(&row.table_id) else {
            continue; // 孤儿课: 表不在包内, 跳过
        };
        let mut entity = course_from_row(row);
        entity.id = 0;
        entity.table_id = *new_table_id;
        course_dao.insert(entity);
    }
    for row in &snapshot.import_drafts {
        import_draft_dao.upsert(draft_from_row(row));
    }
    table_id_map
}
