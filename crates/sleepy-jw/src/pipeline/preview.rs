//! ImportSheet.kt 共享预览/落库策略(:1362-1416/1962-2174) +
//! ScheduleRepository.kt 导入路径(:107-330) + ImportedPeriodTableDraft 调用点 +
//! JwImportActivity 的 verified 生命周期。Room/Context/suspend 对位为
//! ScheduleImportStore trait 注入与纯决策函数。

use chrono::NaiveDate;
use indexmap::IndexMap;

use sleepy_core::format::kotlin_is_blank;
use sleepy_core::format::native_parser::{ParseResult, ParsedPeriodTable, TableField};
use sleepy_core::model::{course_color_mode, Course, PeriodTable, TimeTable};
use sleepy_core::time_table::{
    merge_most_complete, parse_time_slot_rows, validate_period_rows, PeriodValidationResult,
    TimeSlotRow,
};

use crate::pipeline::import_policy::{
    effective_time_json, first_missing_course_node, hydrated_with, select_incoming,
    suggest_unique_name, time_json_for_append,
};
use crate::pipeline::new_table::{
    import_new_table_atomically, known_name_to_group_id, normalized_import_groups,
    NewTableImportStore,
};
use crate::pipeline::periods::imported_period_table_draft;

/// 用户可见文案(strings.xml 精确值)。
pub const MSG_NO_TABLE: &str = "暂无课表";
pub const MSG_ALL_CONFLICT: &str = "没有可追加课程，全部与现有课表冲突";
pub const MSG_DEFAULT_TABLE_NAME: &str = "默认";
pub const MSG_CURRENT_TABLE: &str = "当前课表";
pub const MSG_BACKUP_SUFFIX: &str = "-备份";
pub const MSG_IMPORT_FAILED: &str = "import failed";
pub const MSG_TARGET_GONE: &str = "Target timetable no longer exists";

/// slot_time_required 文案格式(第 %1$d 节时间不能为空)。
pub fn slot_time_required(node: i64) -> String {
    format!("第 {node} 节时间不能为空")
}

/// import_multi_location_warning_detail 文案格式。
pub fn multi_location_warning(name: &str, count: usize) -> String {
    format!("「{name}」有 {count} 个不同上课地点,导入后会作为独立节次展示")
}

/// CourseConflict(ImportSheet.kt:1362-1365)。
#[derive(Debug, Clone, PartialEq)]
pub struct CourseConflict {
    pub incoming: Course,
    pub existing: Course,
}

/// ImportPreview(:1367-1380)。
#[derive(Debug, Clone)]
pub struct ImportPreview {
    pub target_table_id: i64,
    pub target_table_name: String,
    pub parse_result: ParseResult,
    pub existing_courses: Vec<Course>,
    pub conflicts: Vec<CourseConflict>,
    pub multi_location_warnings: Vec<String>,
    pub effective_time_json: String,
}

impl ImportPreview {
    pub fn incoming_count(&self) -> usize {
        self.parse_result.courses.len()
    }
    pub fn conflict_count(&self) -> usize {
        self.conflicts.len()
    }
    pub fn clean_count(&self) -> usize {
        self.incoming_count() - self.conflict_count()
    }
}

/// ImportDecision(:1382-1385)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImportDecision {
    pub backup_original: bool,
    pub append_conflicts: bool,
}

impl Default for ImportDecision {
    fn default() -> Self {
        Self {
            backup_original: true,
            append_conflicts: false,
        }
    }
}

/// ScheduleImportStore: DAO 层注入(对位 ScheduleRepository + 各 DAO)。
/// 所有方法同步; 桌面单线程事务由 atomic 提供。
pub trait ScheduleImportStore {
    fn atomic<T>(
        &mut self,
        block: impl FnOnce(&mut Self) -> Result<T, String>,
    ) -> Result<T, String>
    where
        Self: Sized;
    fn capture_undo(&mut self);
    fn begin_undo_batch(&mut self) {}
    fn end_undo_batch(&mut self) {}
    fn get_table(&mut self, id: i64) -> Option<TimeTable>;
    fn get_courses(&mut self, table_id: i64) -> Vec<Course>;
    fn get_all_courses(&mut self) -> Vec<Course>;
    fn get_all_tables(&mut self) -> Vec<TimeTable>;
    fn get_all_period_tables(&mut self) -> Vec<PeriodTable>;
    fn get_period(&mut self, id: i64) -> Option<PeriodTable>;
    fn insert_table(&mut self, table: TimeTable) -> Result<i64, String>;
    fn insert_courses(&mut self, courses: &[Course]) -> Result<(), String>;
    fn insert_period_table(&mut self, period: PeriodTable) -> Result<i64, String>;
    fn update_table(&mut self, table: TimeTable) -> Result<(), String>;
    fn update_period(&mut self, period: PeriodTable) -> Result<(), String>;
    fn delete_courses(&mut self, ids: &[i64]) -> Result<(), String>;
    fn update_courses(&mut self, courses: &[Course]) -> Result<(), String>;
    fn set_default(&mut self, id: i64) -> Result<(), String>;
    fn persist_new_group_hues(&mut self, _courses: &[Course]) {}
    fn now_millis(&mut self) -> i64 {
        0
    }
}

/// NewTableImportStore blanket 对位: importNewTableAtomically 直接复用。
impl<T: ScheduleImportStore> NewTableImportStore for T {
    fn atomic<U>(&mut self, block: impl FnOnce(&mut Self) -> Result<U, String>) -> Result<U, String>
    where
        Self: Sized,
    {
        ScheduleImportStore::atomic(self, block)
    }
    fn period_exists(&mut self, id: i64) -> bool {
        self.get_period(id).is_some()
    }
    fn capture_undo(&mut self) {
        ScheduleImportStore::capture_undo(self)
    }
    fn insert_period(&mut self, mut period: PeriodTable, table_name: &str) -> Result<i64, String> {
        // ScheduleRepository.kt:282-287: 事务内先给作息命名, 同时预留原始课表名。
        let mut table_names: Vec<String> =
            self.get_all_tables().into_iter().map(|t| t.name).collect();
        table_names.push(table_name.to_string());
        let period_names: Vec<String> = self
            .get_all_period_tables()
            .into_iter()
            .map(|p| p.name)
            .collect();
        period.name = suggest_unique_name(&period.name, &table_names, &period_names, "");
        ScheduleImportStore::insert_period_table(self, period)
    }
    fn insert_table(&mut self, mut table: TimeTable) -> Result<i64, String> {
        // :289-293: 作息已经写入, 重新读取两类名字, 不能复用事务前的快照。
        let table_names: Vec<String> = self.get_all_tables().into_iter().map(|t| t.name).collect();
        let period_names: Vec<String> = self
            .get_all_period_tables()
            .into_iter()
            .map(|p| p.name)
            .collect();
        table.name = suggest_unique_name(&table.name, &table_names, &period_names, "");
        ScheduleImportStore::insert_table(self, table)
    }
    fn insert_courses(&mut self, courses: Vec<Course>) -> Result<(), String> {
        ScheduleImportStore::insert_courses(self, &courses)
    }
    fn set_default(&mut self, id: i64) -> Result<(), String> {
        ScheduleImportStore::set_default(self, id)
    }
    fn table_count(&mut self) -> i32 {
        self.get_all_tables().len() as i32
    }
    fn known_name_roster(&mut self) -> IndexMap<String, String> {
        known_name_to_group_id(&self.get_all_courses())
    }
    fn persist_new_group_colors(&mut self, courses: &[Course]) {
        self.persist_new_group_hues(courses)
    }
}

/// ScheduleRepository.effectivePeriodTable: 绑定表的当前行。
pub fn effective_period_table<S: ScheduleImportStore + ?Sized>(
    store: &mut S,
    table_id: i64,
) -> Option<PeriodTable> {
    let bound = store.get_table(table_id)?.period_table_id;
    bound.and_then(|id| store.get_period(id))
}

/// importPeriodValidationError(ImportPeriodValidation.kt:8-23)。
pub fn import_period_validation_error(courses: &[Course], rows: &[TimeSlotRow]) -> Option<String> {
    if let Some(node) = first_missing_course_node(courses, rows) {
        return Some(slot_time_required(node));
    }
    if let Some(row) = rows
        .iter()
        .find(|r| r.start.trim().is_empty() || r.end.trim().is_empty())
    {
        return Some(slot_time_required(row.node as i64));
    }
    match validate_period_rows(rows) {
        PeriodValidationResult::Valid => None,
        other => Some(other.error_message()),
    }
}

/// createImportPreview(:2039-2058): 每 incoming 取 firstOrNull 首个冲突。
#[allow(clippy::too_many_arguments)]
pub fn create_import_preview(
    parse_result: ParseResult,
    target_table_id: i64,
    target_table_name: &str,
    existing_courses: &[Course],
    multi_location_warnings: Vec<String>,
    effective_time_json: &str,
) -> ImportPreview {
    let conflicts = parse_result
        .courses
        .iter()
        .filter_map(|incoming| {
            existing_courses
                .iter()
                .find(|existing| {
                    crate::pipeline::import_policy::conflicts(
                        incoming,
                        existing,
                        effective_time_json,
                    )
                })
                .map(|existing| CourseConflict {
                    incoming: incoming.clone(),
                    existing: existing.clone(),
                })
        })
        .collect();
    ImportPreview {
        target_table_id,
        target_table_name: target_table_name.to_string(),
        parse_result,
        existing_courses: existing_courses.to_vec(),
        conflicts,
        multi_location_warnings,
        effective_time_json: effective_time_json.to_string(),
    }
}

/// buildImportPreview(:1999-2037): 加载目标表/绑定/既有行并计算有效时间表。
pub fn build_import_preview<S: ScheduleImportStore>(
    store: &mut S,
    parse_result: ParseResult,
    table_id: i64,
    today: NaiveDate,
) -> Result<ImportPreview, String> {
    let existing_table = if table_id == 0 {
        None
    } else {
        store.get_table(table_id)
    };
    if table_id != 0 && existing_table.is_none() {
        return Err(MSG_NO_TABLE.to_string());
    }
    let bound = if table_id == 0 {
        None
    } else {
        effective_period_table(store, table_id)
    };
    let effective = existing_table
        .as_ref()
        .map(|t| hydrated_with(t, bound.as_ref(), today));
    let effective_time_json = time_json_for_append(
        effective
            .as_ref()
            .map(|t| t.time_json.as_str())
            .unwrap_or(""),
        &parse_result.time_json,
        crate::pipeline::import_policy::required_nodes_for_import(&parse_result),
        bound.is_some(),
    );
    let existing_courses = if table_id == 0 {
        Vec::new()
    } else {
        store.get_courses(table_id)
    };
    let mut multi_location_warnings = Vec::new();
    let mut by_group: IndexMap<String, Vec<&Course>> = IndexMap::new();
    for c in &parse_result.courses {
        by_group.entry(c.group_id.clone()).or_default().push(c);
    }
    for (gid, cs) in by_group {
        if gid.trim().is_empty() {
            continue;
        }
        let mut rooms: Vec<String> = cs
            .iter()
            .map(|c| c.room.trim().to_string())
            .filter(|r| !r.is_empty())
            .collect();
        let mut seen = std::collections::HashSet::new();
        rooms.retain(|r| seen.insert(r.clone()));
        if rooms.len() >= 2 {
            multi_location_warnings.push(multi_location_warning(&cs[0].course_name, rooms.len()));
        }
    }
    let target_table_name = existing_table
        .as_ref()
        .map(|t| t.name.clone())
        .unwrap_or_else(|| MSG_CURRENT_TABLE.to_string());
    Ok(create_import_preview(
        parse_result,
        table_id,
        &target_table_name,
        &existing_courses,
        multi_location_warnings,
        &effective_time_json,
    ))
}

/// insertImportBackup(ScheduleRepository.kt:134-150): 导入前复制一份原课表, 须在导入事务内调用。
/// 备份副本必须清零 jw 来源(verified 清零点一)。
fn insert_import_backup<S: ScheduleImportStore>(
    store: &mut S,
    effective: &TimeTable,
    existing: &[Course],
    backup_name: &str,
) -> Result<(), String> {
    let names: Vec<String> = store
        .get_all_tables()
        .iter()
        .map(|t| t.name.clone())
        .collect();
    let periods: Vec<String> = store
        .get_all_period_tables()
        .iter()
        .map(|p| p.name.clone())
        .collect();
    let name = suggest_unique_name(backup_name, &names, &periods, "");
    let mut backup = effective.clone();
    backup.id = 0;
    backup.name = name;
    backup.is_default = false;
    backup.period_table_id = None;
    backup.pre_bind_snapshot_json = String::new();
    backup.created_at = store.now_millis();
    backup.reminder_enabled = false;
    backup.reminder_override = None;
    backup.jw_school_source_json = String::new();
    backup.jw_school_source_verified = false;
    let backup_id = store.insert_table(backup)?;
    let backup_rows: Vec<Course> = existing
        .iter()
        .map(|c| {
            let mut c = c.clone();
            c.id = 0;
            c.table_id = backup_id;
            c
        })
        .collect();
    if !backup_rows.is_empty() {
        store.insert_courses(&backup_rows)?;
    }
    Ok(())
}

/// appendImportedCourses(ScheduleRepository.kt:134-196): 备份+追加单事务。
/// 备份副本必须清零 jw 来源(verified 清零点一)。
#[allow(clippy::too_many_arguments)]
pub fn append_imported_courses<S: ScheduleImportStore>(
    store: &mut S,
    table_id: i64,
    incoming: &[Course],
    incoming_time_json: &str,
    incoming_nodes: i32,
    backup_original: bool,
    append_conflicts: bool,
    authoritative_groups: bool,
    backup_name: &str,
    today: NaiveDate,
) -> Result<usize, String> {
    let incoming = incoming.to_vec();
    let incoming_time_json = incoming_time_json.to_string();
    store.atomic(move |s| {
        let table = s
            .get_table(table_id)
            .ok_or_else(|| MSG_TARGET_GONE.to_string())?;
        let bound = effective_period_table(s, table_id);
        let effective = hydrated_with(&table, bound.as_ref(), today);
        let existing = s.get_courses(table_id);
        let required = incoming_nodes.max(
            incoming
                .iter()
                .map(|c| c.start_node + c.step - 1)
                .max()
                .unwrap_or(0),
        );
        let extended = time_json_for_append(
            &effective.time_json,
            &incoming_time_json,
            required,
            bound.is_some(),
        );
        let accepted = select_incoming(&incoming, &existing, append_conflicts, &extended);
        if accepted.is_empty() {
            return Ok(0);
        }
        // requireImportPeriodCoverage: 事务内复核。
        if let Some(node) = first_missing_course_node(&accepted, &parse_time_slot_rows(&extended)) {
            return Err(slot_time_required(node));
        }
        s.capture_undo();
        if backup_original {
            insert_import_backup(s, &effective, &existing, backup_name)?;
        }
        // 导入的 groupId 不得与目标已有组合并。
        let mut groups: IndexMap<String, String> = IndexMap::new();
        let normalized = if authoritative_groups {
            accepted.clone()
        } else {
            normalized_import_groups(&accepted, &IndexMap::new())
        };
        let prepared: Vec<Course> = normalized
            .into_iter()
            .map(|mut c| {
                c.id = 0;
                c.table_id = table_id;
                if c.group_id.trim().is_empty() {
                    c.group_id = uuid::Uuid::new_v4().to_string();
                } else {
                    c.group_id = groups
                        .entry(c.group_id.clone())
                        .or_insert_with(|| uuid::Uuid::new_v4().to_string())
                        .clone();
                }
                c
            })
            .collect();
        s.insert_courses(&prepared)?;
        s.persist_new_group_hues(&prepared);
        let max_node = parse_time_slot_rows(&extended)
            .iter()
            .map(|r| r.node)
            .max()
            .unwrap_or(effective.nodes_per_day);
        let mut updated = table.clone();
        updated.max_week = table.max_week.max(
            accepted
                .iter()
                .map(|c| c.end_week)
                .max()
                .unwrap_or(table.max_week),
        );
        if bound.is_none() {
            updated.time_json = extended;
            updated.nodes_per_day = max_node;
        }
        s.update_table(updated)?;
        s.set_default(table_id)?;
        Ok(prepared.len())
    })
}

/// updateImportedCourses(ScheduleRepository.kt:198-262): 整体替换课程行。
pub fn update_imported_courses<S: ScheduleImportStore>(
    store: &mut S,
    table_id: i64,
    courses: &[Course],
    incoming_time_json: &str,
    today: NaiveDate,
) -> Result<(), String> {
    let courses = courses.to_vec();
    let incoming_time_json = incoming_time_json.to_string();
    store.atomic(move |s| {
        let table = s
            .get_table(table_id)
            .ok_or_else(|| MSG_TARGET_GONE.to_string())?;
        let existing = s.get_courses(table_id);
        let existing_ids: std::collections::HashSet<i64> = existing.iter().map(|c| c.id).collect();
        let retained: Vec<i64> = courses.iter().filter(|c| c.id > 0).map(|c| c.id).collect();
        if retained.len()
            != retained
                .iter()
                .collect::<std::collections::HashSet<_>>()
                .len()
            || !retained.iter().all(|id| existing_ids.contains(id))
        {
            return Err(
                "Updated course IDs must be unique and belong to the target timetable".to_string(),
            );
        }
        let bound = effective_period_table(s, table_id);
        let effective = hydrated_with(&table, bound.as_ref(), today);
        let required = effective.nodes_per_day.max(
            courses
                .iter()
                .map(|c| c.start_node + c.step - 1)
                .max()
                .unwrap_or(0),
        );
        let extended = crate::pipeline::import_policy::merge_time_json(
            &effective.time_json,
            &incoming_time_json,
            required,
        );
        s.capture_undo();
        let mut generated_groups: IndexMap<String, String> = IndexMap::new();
        let rows: Vec<Course> = courses
            .iter()
            .map(|course| {
                let mut c = course.clone();
                let group = if c.group_id.trim().is_empty() {
                    let key = c.course_name.trim().to_lowercase();
                    generated_groups
                        .entry(key)
                        .or_insert_with(|| uuid::Uuid::new_v4().to_string())
                        .clone()
                } else {
                    c.group_id.clone()
                };
                c.id = c.id.max(0);
                c.table_id = table_id;
                c.group_id = group;
                c
            })
            .collect();
        let retained_ids: std::collections::HashSet<i64> =
            courses.iter().filter(|c| c.id > 0).map(|c| c.id).collect();
        let deleted: Vec<i64> = existing
            .iter()
            .map(|c| c.id)
            .filter(|id| !retained_ids.contains(id))
            .collect();
        if !deleted.is_empty() {
            s.delete_courses(&deleted)?;
        }
        let updates: Vec<Course> = rows.iter().filter(|c| c.id > 0).cloned().collect();
        if !updates.is_empty() {
            s.update_courses(&updates)?;
        }
        let inserts: Vec<Course> = rows.iter().filter(|c| c.id == 0).cloned().collect();
        if !inserts.is_empty() {
            s.insert_courses(&inserts)?;
            s.persist_new_group_hues(&inserts);
        }
        let max_node = parse_time_slot_rows(&extended)
            .iter()
            .map(|r| r.node)
            .max()
            .unwrap_or(effective.nodes_per_day);
        if let Some(bound) = bound.as_ref() {
            if extended != bound.time_json || max_node != bound.nodes_per_day {
                let mut p = bound.clone();
                p.time_json = extended.clone();
                p.nodes_per_day = max_node;
                p.updated_at = s.now_millis();
                s.update_period(p)?;
            }
        }
        let mut updated = table.clone();
        updated.max_week = table.max_week.max(
            rows.iter()
                .map(|c| c.end_week)
                .max()
                .unwrap_or(table.max_week),
        );
        if bound.is_none() {
            updated.time_json = extended;
            updated.nodes_per_day = max_node;
        }
        s.update_table(updated)?;
        Ok(())
    })
}

/// importNewTable(ScheduleRepository.kt:264-328): 周数正数 + 覆盖率复核 +
/// ReplacePrefill(ImportSheet.kt:1397-1402): 覆盖确认框的初始值。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplacePrefill {
    pub table_name: String,
    pub start_date: String,
    pub time_json: String,
    pub bind_period_table_id: Option<i64>,
}

/// replacePrefill(ImportSheet.kt:1404-1424): 导入声明的值优先, 没声明的沿用原课表的值。
/// 导入作息与绑定作息一致(或与今日生效时间一致)时保留绑定, 否则解绑。
pub fn replace_prefill(
    parsed: &ParseResult,
    table: &TimeTable,
    bound: Option<&PeriodTable>,
    today: NaiveDate,
) -> ReplacePrefill {
    let declared = !kotlin_is_blank(&parsed.time_json);
    let keep_bound = bound.filter(|period| {
        let rows = parse_time_slot_rows(&parsed.time_json);
        !declared
            || rows == parse_time_slot_rows(&period.time_json)
            || rows == parse_time_slot_rows(&effective_time_json(period, today))
    });
    let course_reach = parsed
        .courses
        .iter()
        .map(|c| c.start_node + c.step - 1)
        .max()
        .unwrap_or(0);
    ReplacePrefill {
        table_name: if kotlin_is_blank(&parsed.table_name)
            || parsed.undeclared.contains(&TableField::Name)
        {
            table.name.clone()
        } else {
            parsed.table_name.clone()
        },
        start_date: if kotlin_is_blank(&parsed.start_date)
            || parsed.undeclared.contains(&TableField::StartDate)
        {
            table.start_date.clone()
        } else {
            parsed.start_date.clone()
        },
        time_json: match keep_bound {
            Some(period) => period.time_json.clone(),
            None => merge_most_complete(
                if declared {
                    ""
                } else {
                    table.time_json.as_str()
                },
                &parsed.time_json,
                parsed.nodes_per_day.max(course_reach),
            ),
        },
        bind_period_table_id: keep_bound.map(|period| period.id),
    }
}

/// replacedMaxWeek(ImportSheet.kt:1426-1430): 没写周数的导入只会加长课表, 不会缩短。
pub fn replaced_max_week(parsed: &ParseResult, current: i32) -> i32 {
    let declared = (parsed.max_week > 0 && !parsed.undeclared.contains(&TableField::MaxWeek))
        .then_some(parsed.max_week);
    let reach = parsed.courses.iter().map(|c| c.end_week).max().unwrap_or(0);
    declared.unwrap_or(current).max(reach)
}

/// replaceTableWithImport(ScheduleRepository.kt 覆盖分支): 用导入内容覆盖当前课表, 一次事务。
/// 行 id、颜色、提醒保留; 共享作息只换绑, 绝不改写; 备份在删课之前完成。
#[allow(clippy::too_many_arguments)]
pub fn replace_table_with_import<S: ScheduleImportStore>(
    store: &mut S,
    table_id: i64,
    imported: TimeTable,
    courses: Vec<Course>,
    period_table: Option<PeriodTable>,
    bind_period_table_id: Option<i64>,
    keep_groups: bool,
    backup_name: Option<&str>,
    today: NaiveDate,
) -> Result<(), String> {
    if courses.is_empty() {
        return Err("Replacing a timetable needs at least one course".to_string());
    }
    if imported.max_week <= 0 {
        return Err("Timetable duration must be a positive number of weeks".to_string());
    }
    let backup_name = backup_name.map(str::to_string);
    store.atomic(move |s| {
        let table = s
            .get_table(table_id)
            .ok_or_else(|| MSG_TARGET_GONE.to_string())?;
        let bound = bind_period_table_id
            .map(|id| {
                s.get_period(id)
                    .ok_or_else(|| "Selected period table no longer exists".to_string())
            })
            .transpose()?;
        let coverage_json = bound
            .as_ref()
            .map(|p| p.time_json.clone())
            .or_else(|| period_table.as_ref().map(|p| p.time_json.clone()))
            .unwrap_or_else(|| imported.time_json.clone());
        if let Some(node) =
            first_missing_course_node(&courses, &parse_time_slot_rows(&coverage_json))
        {
            return Err(slot_time_required(node));
        }
        s.capture_undo();
        if let Some(name) = backup_name.as_deref() {
            let current = table.period_table_id.and_then(|id| s.get_period(id));
            let effective = hydrated_with(&table, current.as_ref(), today);
            let existing = s.get_courses(table_id);
            insert_import_backup(s, &effective, &existing, name)?;
        }
        // 删课之前读旧名册: 重新导入的同名课程沿用原来的组和颜色。
        let roster = known_name_to_group_id(&s.get_all_courses());
        let other_names: Vec<String> = s
            .get_all_tables()
            .iter()
            .filter(|t| t.id != table_id)
            .map(|t| t.name.clone())
            .collect();
        let period_names: Vec<String> = s
            .get_all_period_tables()
            .iter()
            .map(|p| p.name.clone())
            .collect();
        let name = if imported.name == table.name {
            table.name.clone()
        } else {
            suggest_unique_name(&imported.name, &other_names, &period_names, "")
        };
        let period_id = match bound.as_ref() {
            Some(bound) => Some(bound.id),
            None => match period_table {
                Some(mut period) => {
                    period.id = 0;
                    let mut taken = other_names.clone();
                    taken.push(name.clone());
                    period.name = suggest_unique_name(&period.name, &taken, &period_names, "");
                    Some(s.insert_period_table(period)?)
                }
                None => None,
            },
        };
        let rows: Vec<Course> = courses
            .into_iter()
            .map(|mut c| {
                c.id = 0;
                c.table_id = table_id;
                c
            })
            .collect();
        let prepared = if keep_groups {
            rows
        } else {
            normalized_import_groups(&rows, &roster)
        };
        let old_ids: Vec<i64> = s.get_courses(table_id).iter().map(|c| c.id).collect();
        if !old_ids.is_empty() {
            s.delete_courses(&old_ids)?;
        }
        s.insert_courses(&prepared)?;
        s.persist_new_group_hues(&prepared);
        let mut updated = table.clone();
        updated.name = name;
        updated.start_date = imported.start_date.clone();
        updated.max_week = imported.max_week;
        updated.nodes_per_day = imported.nodes_per_day;
        updated.time_json = imported.time_json.clone();
        updated.smart_config_json = imported.smart_config_json.clone();
        updated.period_table_id = period_id;
        updated.pre_bind_snapshot_json = String::new();
        updated.import_source_json = imported.import_source_json.clone();
        updated.jw_school_source_json = imported.jw_school_source_json.clone();
        updated.jw_school_source_verified = imported.jw_school_source_verified;
        s.update_table(updated)?;
        s.set_default(table_id)?;
        Ok(())
    })
}

/// importNewTable(ScheduleRepository.kt:264-328): 周数正数 + 覆盖率复核 +
/// 全局唯一名顺延 + importNewTableAtomically。
#[allow(clippy::too_many_arguments)]
pub fn import_new_table<S: ScheduleImportStore>(
    store: &mut S,
    table: TimeTable,
    courses: Vec<Course>,
    period: Option<PeriodTable>,
    bind_period_table_id: Option<i64>,
    keep_groups: bool,
) -> Result<i64, String> {
    if table.max_week <= 0 {
        return Err("Timetable duration must be a positive number of weeks".to_string());
    }
    // requireImportPeriodCoverage: 同步桌面通路在事务前复核(无并发写入窗口)。
    let bound = bind_period_table_id.and_then(|id| store.get_period(id));
    if bind_period_table_id.is_none() || bound.is_some() {
        let coverage_json = bound
            .as_ref()
            .map(|p| p.time_json.clone())
            .or_else(|| period.as_ref().map(|p| p.time_json.clone()))
            .unwrap_or_else(|| table.time_json.clone());
        if let Some(node) =
            first_missing_course_node(&courses, &parse_time_slot_rows(&coverage_json))
        {
            return Err(slot_time_required(node));
        }
    }
    import_new_table_atomically(
        store,
        table,
        courses,
        period,
        bind_period_table_id,
        keep_groups,
    )
}

/// applyCourseImport(:2060-2101): hydrate→timeJsonForAppend→selectIncoming→
/// firstMissingCourseNode 闸→append; added==0 全冲突报错。
pub fn apply_course_import<S: ScheduleImportStore>(
    store: &mut S,
    preview: &ImportPreview,
    decision: ImportDecision,
    today: NaiveDate,
) -> Result<(), String> {
    let target = store
        .get_table(preview.target_table_id)
        .ok_or_else(|| MSG_NO_TABLE.to_string())?;
    let bound = effective_period_table(store, preview.target_table_id);
    let effective = hydrated_with(&target, bound.as_ref(), today);
    let time_json = time_json_for_append(
        &effective.time_json,
        &preview.parse_result.time_json,
        crate::pipeline::import_policy::required_nodes_for_import(&preview.parse_result),
        bound.is_some(),
    );
    let existing = store.get_courses(preview.target_table_id);
    let accepted = select_incoming(
        &preview.parse_result.courses,
        &existing,
        decision.append_conflicts,
        &time_json,
    );
    if let Some(node) = first_missing_course_node(&accepted, &parse_time_slot_rows(&time_json)) {
        return Err(slot_time_required(node));
    }
    let added = append_imported_courses(
        store,
        preview.target_table_id,
        &preview.parse_result.courses,
        &preview.parse_result.time_json,
        preview.parse_result.nodes_per_day,
        decision.backup_original,
        decision.append_conflicts,
        preview.parse_result.group_ids_authoritative,
        &format!("{}{}", target.name, MSG_BACKUP_SUFFIX),
        today,
    )?;
    if added == 0 {
        Err(MSG_ALL_CONFLICT.to_string())
    } else {
        Ok(())
    }
}

/// applyNewTableImport(:2132-2174) 参数集。
#[derive(Debug, Clone, Default)]
pub struct NewTableImportRequest {
    pub confirmed_start_date_raw: String,
    pub confirmed_table_name: String,
    pub confirmed_time_json: String,
    pub bind_period_table_id: Option<i64>,
    pub confirmed_smart_config_json: String,
    pub confirmed_combo_schedule_json: String,
    pub from_confirmed_jw_import: bool,
}

/// applyNewTableImport: confirmedStartDate→nodes→name→period→table→repo.importNewTable。
/// verified 置 true 的唯一路径 = fromConfirmedJwImport && snapshot 非空。
pub fn apply_new_table_import<S: ScheduleImportStore>(
    store: &mut S,
    preview: &ImportPreview,
    request: NewTableImportRequest,
) -> Result<i64, String> {
    let parse_result = &preview.parse_result;
    let confirmed_start_date =
        crate::pipeline::periods::normalize_start_date(&request.confirmed_start_date_raw);
    let nodes = parse_time_slot_rows(&request.confirmed_time_json)
        .iter()
        .map(|r| r.node)
        .max()
        .unwrap_or(parse_result.nodes_per_day.max(1));
    let trimmed_name = request.confirmed_table_name.trim();
    let table_name = if trimmed_name.is_empty() {
        MSG_DEFAULT_TABLE_NAME.to_string()
    } else {
        trimmed_name.to_string()
    };
    let period_name = parse_result
        .period_table
        .as_ref()
        .map(|p| p.name.clone())
        .filter(|n| !n.trim().is_empty())
        .unwrap_or_else(|| table_name.clone());
    let imported_period = imported_period_table_draft(
        request.bind_period_table_id,
        &period_name,
        &request.confirmed_time_json,
        &request.confirmed_combo_schedule_json,
    )?
    .map(|mut p| {
        p.nodes_per_day = nodes;
        p.smart_config_json = request.confirmed_smart_config_json.clone();
        p
    });
    let max_week = parse_result.max_week.max(
        parse_result
            .courses
            .iter()
            .map(|c| c.end_week)
            .max()
            .unwrap_or(20),
    );
    let table = TimeTable {
        name: table_name,
        start_date: confirmed_start_date,
        max_week,
        nodes_per_day: nodes,
        time_json: request.confirmed_time_json.clone(),
        smart_config_json: request.confirmed_smart_config_json.clone(),
        created_at: store.now_millis(),
        import_source_json: parse_result.import_source_json.clone(),
        jw_school_source_json: parse_result.jw_school_source_json.clone(),
        jw_school_source_verified: request.from_confirmed_jw_import
            && !parse_result.jw_school_source_json.trim().is_empty(),
        period_table_id: request.bind_period_table_id,
        ..TimeTable::default()
    };
    import_new_table(
        store,
        table,
        parse_result.courses.clone(),
        imported_period,
        request.bind_period_table_id,
        parse_result.group_ids_authoritative,
    )
}

/// ParsedPeriodTable → PeriodTableEntity 的最小映射(applyPurePeriodImport 用)。
pub fn parsed_period_table(parsed: &ParsedPeriodTable) -> PeriodTable {
    PeriodTable {
        name: parsed.name.clone(),
        nodes_per_day: parsed.nodes_per_day.max(1),
        time_json: parsed.time_json.clone(),
        ..PeriodTable::default()
    }
}

/// applyPurePeriodImport(:2104-2130): 纯作息导入不建空表, 名字去重。
pub fn apply_pure_period_import<S: ScheduleImportStore>(
    store: &mut S,
    name: &str,
    parsed: &ParsedPeriodTable,
) -> Result<i64, String> {
    store.begin_undo_batch();
    let result = {
        let table_names: Vec<String> = store
            .get_all_tables()
            .iter()
            .map(|t| t.name.clone())
            .collect();
        let period_names: Vec<String> = store
            .get_all_period_tables()
            .iter()
            .map(|p| p.name.clone())
            .collect();
        let unique = suggest_unique_name(name, &table_names, &period_names, "");
        let mut period = parsed_period_table(parsed);
        period.name = unique;
        store.insert_period_table(period)
    };
    store.end_undo_batch();
    result
}

/// duplicateTable(ScheduleViewModel:499-528): 表复制清零点二。
/// 返回 Ok(None) 表示名字冲突/源不存在(安卓 -1/-2)。
pub fn duplicate_table<S: ScheduleImportStore>(
    store: &mut S,
    id: i64,
    new_name: &str,
) -> Result<Option<i64>, String> {
    let name = new_name.trim();
    if name.is_empty() {
        return Ok(None);
    }
    let Some(source) = store.get_table(id) else {
        return Ok(None);
    };
    let table_names: Vec<String> = store
        .get_all_tables()
        .iter()
        .map(|t| t.name.clone())
        .collect();
    let period_names: Vec<String> = store
        .get_all_period_tables()
        .iter()
        .map(|p| p.name.clone())
        .collect();
    if crate::pipeline::import_policy::is_table_name_taken(name, &table_names, &period_names) {
        return Ok(None);
    }
    let courses = store.get_courses(id);
    store.begin_undo_batch();
    let result = (|| -> Result<i64, String> {
        let mut copied = source.clone();
        copied.id = 0;
        copied.name = name.to_string();
        copied.is_default = false;
        copied.created_at = store.now_millis();
        copied.reminder_override = None;
        copied.jw_school_source_json = String::new();
        copied.jw_school_source_verified = false;
        let new_id = store.insert_table(copied)?;
        if !courses.is_empty() {
            let mut group_map: IndexMap<String, String> = IndexMap::new();
            for c in &courses {
                group_map.insert(c.group_id.clone(), uuid::Uuid::new_v4().to_string());
            }
            let rows: Vec<Course> = courses
                .iter()
                .map(|c| {
                    let mut n = c.clone();
                    n.id = 0;
                    n.group_id = group_map
                        .get(&c.group_id)
                        .cloned()
                        .unwrap_or_else(|| c.group_id.clone());
                    n.table_id = new_id;
                    n
                })
                .collect();
            store.insert_courses(&rows)?;
        }
        Ok(new_id)
    })();
    store.end_undo_batch();
    result.map(Some)
}

/// 勾选后过滤(加课四路径先进逐组勾选)。
pub fn filter_parse_courses_by_keys(
    courses: &[Course],
    keys: &std::collections::HashSet<String>,
) -> Vec<Course> {
    crate::pipeline::selection::filter_courses_by_selected_keys(courses, keys)
}

/// CourseColorMode GROUP 常量导出(测试/落库用)。
pub const COLOR_MODE_GROUP: i32 = course_color_mode::GROUP;
