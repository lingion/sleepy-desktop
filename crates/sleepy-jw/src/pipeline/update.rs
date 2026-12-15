//! CourseUpdate.kt 直译: diffImportedCourses(全量精确匹配优先, 双向唯一
//! 名称/星期候选回退) + CourseUpdateDiff。表更新路径(JwImportActivity.applyTableUpdate)。

use indexmap::IndexMap;

use sleepy_core::model::Course;

/// CourseUpdateDiff(:6-11)。
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CourseUpdateDiff {
    pub added: Vec<Course>,
    pub changed: Vec<(Course, Course)>,
    pub removed: Vec<Course>,
    pub merged: Vec<Course>,
}

/// identityKey(:13-14): courseName.trim().lowercase()|day|startNode|step|startWeek|endWeek|type。
fn identity_key(c: &Course) -> String {
    format!(
        "{}|{}|{}|{}|{}|{}|{}",
        crate::script::grammar::kotlin_trim(&c.course_name).to_lowercase(),
        c.day,
        c.start_node,
        c.step,
        c.start_week,
        c.end_week,
        c.week_type
    )
}

fn name_key(c: &Course) -> String {
    crate::script::grammar::kotlin_trim(&c.course_name).to_lowercase()
}

/// diffImportedCourses(:17-72)。
pub fn diff_imported_courses(existing: &[Course], incoming: &[Course]) -> CourseUpdateDiff {
    let mut remaining: Vec<Course> = existing.to_vec();
    let mut matches: IndexMap<usize, Course> = IndexMap::new();
    for (index, fresh) in incoming.iter().enumerate() {
        let key = identity_key(fresh);
        if let Some(pos) = remaining.iter().position(|e| identity_key(e) == key) {
            matches.insert(index, remaining.remove(pos));
        }
    }
    // 未匹配 incoming 按 (name, day) 分组; 仅双向唯一允许回退。
    let mut unmatched: IndexMap<(String, i32), Vec<usize>> = IndexMap::new();
    for index in 0..incoming.len() {
        if !matches.contains_key(&index) {
            let key = (name_key(&incoming[index]), incoming[index].day);
            unmatched.entry(key).or_default().push(index);
        }
    }
    for ((name, day), indices) in unmatched {
        if indices.len() == 1 {
            let candidates: Vec<usize> = remaining
                .iter()
                .enumerate()
                .filter(|(_, e)| name_key(e) == name && e.day == day)
                .map(|(i, _)| i)
                .collect();
            if candidates.len() == 1 {
                let pos = candidates[0];
                let matched = remaining.remove(pos);
                matches.insert(indices[0], matched);
            }
        }
    }
    // groupsByName: 唯一非空 groupId 的组可继承组别名/组色(整组 rows 保留)。
    let mut groups_by_name: IndexMap<String, Vec<Course>> = IndexMap::new();
    for e in existing {
        groups_by_name
            .entry(name_key(e))
            .or_default()
            .push(e.clone());
    }
    let inheritable: IndexMap<String, Option<Vec<Course>>> = groups_by_name
        .into_iter()
        .map(|(k, rows)| {
            let distinct_groups: std::collections::HashSet<&str> =
                rows.iter().map(|r| r.group_id.as_str()).collect();
            let first_nonblank = !crate::script::grammar::kotlin_trim(&rows[0].group_id).is_empty();
            let v = if distinct_groups.len() == 1 && first_nonblank {
                Some(rows)
            } else {
                None
            };
            (k, v)
        })
        .collect();

    let mut added = Vec::new();
    let mut changed = Vec::new();
    let mut merged = Vec::new();
    for (index, fresh) in incoming.iter().enumerate() {
        match matches.get(&index) {
            None => {
                let group = inheritable.get(&name_key(fresh)).cloned().flatten();
                let mut new_row = fresh.clone();
                new_row.id = 0;
                if let Some(rows) = &group {
                    new_row.group_id = rows[0].group_id.clone();
                    new_row.alias = rows[0].alias.clone();
                    if let Some(g) = rows
                        .iter()
                        .find(|r| r.color_mode == sleepy_core::model::course_color_mode::GROUP)
                    {
                        new_row.color = g.color.clone();
                    }
                }
                added.push(new_row.clone());
                merged.push(new_row);
            }
            Some(candidate) => {
                let mut preserved = fresh.clone();
                preserved.id = candidate.id;
                preserved.group_id = candidate.group_id.clone();
                preserved.alias = candidate.alias.clone();
                preserved.note = candidate.note.clone();
                preserved.color = candidate.color.clone();
                preserved.color_mode = candidate.color_mode;
                preserved.own_time = candidate.own_time;
                preserved.is_irregular_node = candidate.is_irregular_node;
                preserved.start_time = candidate.start_time.clone();
                preserved.end_time = candidate.end_time.clone();
                preserved.credit = candidate.credit;
                preserved.level = candidate.level;
                preserved.fixed_date = candidate.fixed_date.clone();
                merged.push(preserved.clone());
                if candidate != &preserved {
                    changed.push((candidate.clone(), preserved));
                }
            }
        }
    }
    CourseUpdateDiff {
        added,
        changed,
        removed: remaining,
        merged,
    }
}
