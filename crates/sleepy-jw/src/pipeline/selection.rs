//! CourseSelectionSheet.kt 纯函数层(:68-89): importCourseGroupKey /
//! ImportCourseGroup / groupCoursesForImportSelection。
//! Compose 勾选界面的行为契约折算为决策函数(全选/取消全选开关、确认集合)。

use indexmap::IndexMap;

use sleepy_core::model::Course;

/// importCourseGroupKey(:68-69): groupId 权威非空按 groupId;
/// 空 groupId 按 "name:" + trim(课程名) + "|" + trim(教师)。
pub fn import_course_group_key(course: &Course) -> String {
    if !crate::script::grammar::kotlin_trim(&course.group_id).is_empty() {
        course.group_id.clone()
    } else {
        format!(
            "name:{}|{}",
            crate::script::grammar::kotlin_trim(&course.course_name),
            crate::script::grammar::kotlin_trim(&course.teacher)
        )
    }
}

/// ImportCourseGroup(:71-77)。
#[derive(Debug, Clone, PartialEq)]
pub struct ImportCourseGroup {
    pub id: String,
    pub course_name: String,
    pub teacher: String,
    pub rooms: Vec<String>,
    pub rows: Vec<Course>,
}

/// groupCoursesForImportSelection(:79-89): groupBy 保首现序聚合,
/// rooms trim/非空/distinct/sorted, 组按课程名 CASE_INSENSITIVE_ORDER 排序。
pub fn group_courses_for_import_selection(courses: &[Course]) -> Vec<ImportCourseGroup> {
    let mut grouped: IndexMap<String, Vec<Course>> = IndexMap::new();
    for c in courses {
        grouped
            .entry(import_course_group_key(c))
            .or_default()
            .push(c.clone());
    }
    let mut groups: Vec<ImportCourseGroup> = grouped
        .into_iter()
        .map(|(id, rows)| {
            let mut rooms: Vec<String> = rows
                .iter()
                .map(|r| crate::script::grammar::kotlin_trim(&r.room).to_string())
                .filter(|r| !r.is_empty())
                .collect();
            let mut seen = std::collections::HashSet::new();
            rooms.retain(|r| seen.insert(r.clone()));
            // CourseSelectionSheet.kt:85 用 String 自然序, 与组名的忽略大小写排序不同。
            crate::parsers::common::sort_utf16(&mut rooms);
            ImportCourseGroup {
                id,
                course_name: rows[0].course_name.clone(),
                teacher: rows[0].teacher.clone(),
                rooms,
                rows,
            }
        })
        .collect();
    // String.CASE_INSENSITIVE_ORDER: 逐 UTF-16 码元先 uppercase 再 lowercase 比较。
    groups.sort_by(|a, b| case_insensitive_cmp(&a.course_name, &b.course_name));
    groups
}

fn case_insensitive_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    let key = |s: &str| -> Vec<u16> {
        s.chars()
            .flat_map(|c| {
                let up: String = c.to_uppercase().collect();
                let low: String = up.to_lowercase();
                low.encode_utf16().collect::<Vec<u16>>()
            })
            .collect()
    };
    key(a).cmp(&key(b))
}

/// 过滤: 选中键整组保留(CourseSelectionContractTest「filter by selected keys」)。
pub fn filter_courses_by_selected_keys(
    courses: &[Course],
    selected: &std::collections::HashSet<String>,
) -> Vec<Course> {
    courses
        .iter()
        .filter(|c| selected.contains(&import_course_group_key(c)))
        .cloned()
        .collect()
}

/// 全选/取消全选开关(CourseSelectionSheet: 全部选中时点击 → 全不选, 否则全选)。
pub fn toggle_select_all(groups: &[ImportCourseGroup], selected: &[String]) -> Vec<String> {
    let all_ids: Vec<String> = groups.iter().map(|g| g.id.clone()).collect();
    if selected.len() == all_ids.len() && all_ids.iter().all(|id| selected.contains(id)) {
        Vec::new()
    } else {
        all_ids
    }
}
