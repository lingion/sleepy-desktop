//! CourseListScreen.kt:195-207(b356e2349)纯逻辑直译。
//! 基线本页只有分组与排序: 无筛选、无批量选择、无批量删除 — 不发明基线外行为。
//!
//! - 分组键: courseName.ifBlank { groupId }(Kotlin isBlank, 消费 core::format 单点);
//! - groupBy = LinkedHashMap 保首现序, 组内 rows 保输入序;
//! - sortedWith(compareBy(String.CASE_INSENSITIVE_ORDER)) 稳定排序, 键序 = 逐 char
//!   uppercase→lowercase→UTF-16 向量比较(对位 jw selection.rs 私有比较器, 该函数非 pub,
//!   此处按同规则小范围直译, 属 JDK 语义而非业务算法副本)。

use sleepy_core::format::{kotlin_is_blank, kotlin_trim};
use sleepy_core::model::Course;

/// CourseGroup(:195-201)。
#[derive(Debug, Clone, PartialEq)]
pub struct CourseGroup {
    pub name: String,
    pub rows: Vec<Course>,
}

impl CourseGroup {
    /// hasSharedTeacherAndRoom(:198-200): 每行 teacher/room trim 后与首行 trim 相等。
    pub fn has_shared_teacher_and_room(&self) -> bool {
        let Some(first) = self.rows.first() else {
            return true;
        };
        let teacher = kotlin_trim(&first.teacher);
        let room = kotlin_trim(&first.room);
        self.rows
            .iter()
            .all(|row| kotlin_trim(&row.teacher) == teacher && kotlin_trim(&row.room) == room)
    }
}

/// groupCoursesForList(:203-207)。
pub fn group_courses_for_list(courses: &[Course]) -> Vec<CourseGroup> {
    // Vec 保首现序 = LinkedHashMap 语义, 免给 sleepy-app 新增 indexmap 依赖。
    let mut groups: Vec<CourseGroup> = Vec::new();
    for course in courses {
        let key = if kotlin_is_blank(&course.course_name) {
            course.group_id.clone()
        } else {
            course.course_name.clone()
        };
        if let Some(group) = groups.iter_mut().find(|g| g.name == key) {
            group.rows.push(course.clone());
        } else {
            groups.push(CourseGroup {
                name: key,
                rows: vec![course.clone()],
            });
        }
    }
    // Kotlin sortedWith 稳定: 等键组保持首现序。
    groups.sort_by(|a, b| case_insensitive_cmp(&a.name, &b.name));
    groups
}

/// String.CASE_INSENSITIVE_ORDER: 逐 char 先 uppercase 再 lowercase, UTF-16 码元序。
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
