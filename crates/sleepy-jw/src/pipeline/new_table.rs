//! NewTableImport.kt(79 行)直译: NewTableImportStore trait +
//! importNewTableAtomically + normalizedImportGroups + importNameKey +
//! knownNameToGroupId。suspend/Room 对位为同步 trait 注入(桌面单线程事务)。

use std::sync::LazyLock;

use fancy_regex::Regex;
use indexmap::IndexMap;

use sleepy_core::model::{Course, PeriodTable, TimeTable};

/// NewTableImportStore(NewTableImport.kt:7-22)。tableCount/knownNameRoster/
/// persistNewGroupColors 默认实现与安卓接口默认一致; Room 适配层后续覆盖。
pub trait NewTableImportStore {
    /// atomic(block): 事务包裹, block 失败必须整体回滚。
    fn atomic<T>(
        &mut self,
        block: impl FnOnce(&mut Self) -> Result<T, String>,
    ) -> Result<T, String>
    where
        Self: Sized;
    fn period_exists(&mut self, id: i64) -> bool;
    fn capture_undo(&mut self);
    /// 原始课表名对位 ScheduleRepository 匿名 Store 捕获的 table.name。
    fn insert_period(&mut self, period: PeriodTable, table_name: &str) -> Result<i64, String>;
    fn insert_table(&mut self, table: TimeTable) -> Result<i64, String>;
    fn insert_courses(&mut self, courses: Vec<Course>) -> Result<(), String>;
    fn set_default(&mut self, id: i64) -> Result<(), String>;
    fn table_count(&mut self) -> i32 {
        0
    }
    fn known_name_roster(&mut self) -> IndexMap<String, String> {
        IndexMap::new()
    }
    fn persist_new_group_colors(&mut self, _courses: &[Course]) {}
}

/// importNewTableAtomically(:24-41)。
pub fn import_new_table_atomically<S: NewTableImportStore>(
    store: &mut S,
    table: TimeTable,
    courses: Vec<Course>,
    period: Option<PeriodTable>,
    binding_id: Option<i64>,
    keep_groups: bool,
) -> Result<i64, String> {
    store.atomic(|s| {
        if let Some(binding) = binding_id {
            if !s.period_exists(binding) {
                return Err("Selected period table no longer exists".to_string());
            }
        }
        s.capture_undo();
        let is_first = s.table_count() == 0;
        let period_id = match binding_id {
            Some(b) => Some(b),
            None => match period {
                Some(mut p) => {
                    p.id = 0;
                    Some(s.insert_period(p, &table.name)?)
                }
                None => None,
            },
        };
        let mut t = table;
        t.id = 0;
        t.period_table_id = period_id;
        t.is_default = is_first;
        let table_id = s.insert_table(t)?;
        let rows: Vec<Course> = courses
            .into_iter()
            .map(|mut c| {
                c.id = 0;
                c.table_id = table_id;
                c
            })
            .collect();
        let grouped = if keep_groups {
            rows
        } else {
            normalized_import_groups(&rows, &s.known_name_roster())
        };
        s.insert_courses(grouped.clone())?;
        s.persist_new_group_colors(&grouped);
        if is_first {
            s.set_default(table_id)?;
        }
        Ok(table_id)
    })
}

/// importNameKey(:63-64): trim + 连续空白折叠单空格 + lowercase。
/// Kotlin \s+ 是 ASCII 口径; trim/lowercase 是 Kotlin Unicode 口径。
pub fn import_name_key(course_name: &str) -> String {
    static WS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[ \t\n\x0B\f\r]+").expect("ws"));
    let trimmed = crate::script::grammar::kotlin_trim(course_name);
    WS.replace_all(trimmed, " ").to_lowercase()
}

/// normalizedImportGroups(:43-61): 组 id 优先级
/// 全库 roster > 行自带非空 groupId > 新 UUID; 同名同组(本批内 getOrPut)。
pub fn normalized_import_groups(
    courses: &[Course],
    known_name_to_group: &IndexMap<String, String>,
) -> Vec<Course> {
    let mut name_to_group_id: IndexMap<String, String> = IndexMap::new();
    courses
        .iter()
        .map(|c| {
            let key = import_name_key(&c.course_name);
            let gid = name_to_group_id
                .entry(key.clone())
                .or_insert_with(|| {
                    known_name_to_group
                        .get(&key)
                        .cloned()
                        .or_else(|| {
                            if crate::script::grammar::kotlin_trim(&c.group_id).is_empty() {
                                None
                            } else {
                                Some(c.group_id.clone())
                            }
                        })
                        .unwrap_or_else(|| uuid::Uuid::new_v4().to_string())
                })
                .clone();
            let mut out = c.clone();
            out.group_id = gid;
            out
        })
        .collect()
}

/// knownNameToGroupId(:71-79): LinkedHashMap putIfAbsent, id 升序喂入 first-wins。
pub fn known_name_to_group_id(existing_rows: &[Course]) -> IndexMap<String, String> {
    let mut map: IndexMap<String, String> = IndexMap::new();
    for row in existing_rows {
        if crate::script::grammar::kotlin_trim(&row.group_id).is_empty() {
            continue;
        }
        let key = import_name_key(&row.course_name);
        if !key.is_empty() {
            map.entry(key).or_insert_with(|| row.group_id.clone());
        }
    }
    map
}
