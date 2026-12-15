//! 课程编辑批: data/diff/RowKey.kt + DiffResult.kt + RowKeyDiffer.kt
//! (b356e2349 全 142 行)直译。编辑器保存路径核心:
//! 按 groupId 分桶 → 桶内 RowKey 比对 → insert/update/delete 三类操作;
//! 空 groupId 兜底整组 insert + server 全 delete(契约一保护)。
//! 本期新落模型, 后续全 app 共享时提升 core(报告记档)。

use indexmap::IndexMap;
use sleepy_core::format::kotlin_is_blank;
use sleepy_core::model::Course;

/// RowKey(:10-20): 行身份最小集合。room/teacher 进 key;
/// colorMode/color/note 不进 key(改字段原地 update, 不删+插)。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RowKey {
    pub day: i32,
    pub start_node: i32,
    pub step: i32,
    pub start_week: i32,
    pub end_week: i32,
    pub week_type: i32,
    pub room: String,
    pub teacher: String,
    pub fixed_date: Option<String>,
}

impl RowKey {
    pub fn of(c: &Course) -> Self {
        Self {
            day: c.day,
            start_node: c.start_node,
            step: c.step,
            start_week: c.start_week,
            end_week: c.end_week,
            week_type: c.week_type,
            room: c.room.clone(),
            teacher: c.teacher.clone(),
            fixed_date: c.fixed_date.clone(),
        }
    }
}

/// DiffResult(:13-17)。
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DiffResult {
    pub to_insert: Vec<Course>,
    pub to_update: Vec<Course>,
    pub to_delete: Vec<i64>,
}

fn group_by(rows: &[Course]) -> IndexMap<String, Vec<Course>> {
    let mut out: IndexMap<String, Vec<Course>> = IndexMap::new();
    for r in rows {
        out.entry(r.group_id.clone()).or_default().push(r.clone());
    }
    out
}

/// associateBy 语义: 同 key 后写覆盖, 迭代序 = 首现序。
fn associate_by_key(rows: &[Course]) -> IndexMap<RowKey, Course> {
    let mut out: IndexMap<RowKey, Course> = IndexMap::new();
    for r in rows {
        out.insert(RowKey::of(r), r.clone());
    }
    out
}

/// RowKeyDiffer.diff(:21-67)。
/// allGroups = serverByGroup.keys + draftByGroup.keys(Kotlin Set 并集保序:
/// server 键先、draft 新键后); 重复 gid 桶会被处理两次 — 基线缺陷原样保留。
pub fn diff(drafts: &[Course], server: &[Course]) -> DiffResult {
    let mut out = DiffResult::default();
    let server_by_group = group_by(server);
    let draft_by_group = group_by(drafts);

    let mut all_groups: Vec<String> = server_by_group.keys().cloned().collect();
    for k in draft_by_group.keys() {
        if !all_groups.contains(k) {
            all_groups.push(k.clone());
        }
    }

    for gid in all_groups {
        let s = server_by_group.get(&gid).cloned().unwrap_or_default();
        let d = draft_by_group.get(&gid).cloned().unwrap_or_default();
        if kotlin_is_blank(&gid) {
            out.to_insert
                .extend(d.iter().map(|c| Course { id: 0, ..c.clone() }));
            out.to_delete.extend(s.iter().map(|c| c.id));
            continue;
        }
        let s_key = associate_by_key(&s);
        let d_key = associate_by_key(&d);
        for (key, draft_course) in &d_key {
            match s_key.get(key) {
                None => out.to_insert.push(Course {
                    id: 0,
                    ..draft_course.clone()
                }),
                Some(server_course) => {
                    if fields_differ(server_course, draft_course) {
                        out.to_update.push(Course {
                            id: server_course.id,
                            ..draft_course.clone()
                        });
                    }
                }
            }
        }
        for (key, server_course) in &s_key {
            if !d_key.contains_key(key) {
                out.to_delete.push(server_course.id);
            }
        }
    }
    out
}

/// fieldsDiffer(:70-86): 除 id/groupId/RowKey 字段外的比较面。
fn fields_differ(a: &Course, b: &Course) -> bool {
    a.course_name != b.course_name
        || a.alias != b.alias
        || a.note != b.note
        || a.color != b.color
        || a.color_mode != b.color_mode
        || a.own_time != b.own_time
        || a.start_time != b.start_time
        || a.end_time != b.end_time
        || a.credit != b.credit
        || a.level != b.level
        || a.table_id != b.table_id
}
