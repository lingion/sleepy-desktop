//! JwKingoParser(JwWakeUpCompatParsers.kt L1342, b356e2349)的 sleepy-jw 接缝。
//! 解析本体(core-4 compat::kingo: HTML 三链 + TaskActivity + 父类 markers 链)禁重复翻译;
//! 基线全链失败抛 IllegalStateException, 此处 Err(failure_message) 逐字,
//! registry 侧映射 "${simpleName}: ${message.take(60)}"。

use crate::course::Course;
use sleepy_core::wakeup::compat::kingo as core_kingo;
use sleepy_core::wakeup::compat::JwCourse;

/// core JwCourse → sleepy-jw Course: 同构 13 字段。
pub(crate) fn from_core(c: &JwCourse) -> Course {
    Course {
        name: c.name.clone(),
        room: c.room.clone(),
        teacher: c.teacher.clone(),
        day: c.day,
        start_node: c.start_node,
        end_node: c.end_node,
        start_week: c.start_week,
        end_week: c.end_week,
        course_type: c.course_type,
        start_time: c.start_time.clone(),
        end_time: c.end_time.clone(),
        credit: c.credit,
        note: c.note.clone(),
    }
}

/// JwKingoParser.generateCourseList(:1350-1366)。
pub fn generate(source: &str) -> Result<Vec<Course>, String> {
    let (courses, errors) = core_kingo::generate_with_errors(source);
    if !errors.is_empty() {
        // 全链为空: 基线 IllegalStateException(failure_message)。
        return Err(core_kingo::failure_message(&errors));
    }
    Ok(courses.iter().map(from_core).collect())
}

/// JwKingoParser.confidence(:1343-1349): 静态锚特判 95/93/91, 否则 super.confidence。
pub fn confidence(source: &str) -> i32 {
    core_kingo::confidence(source)
}

/// matchedFeatures = super(WakeUpCompat.features(source, markers))。
pub fn matched_features(source: &str) -> Vec<String> {
    sleepy_core::wakeup::compat::features(source, &core_kingo::MARKERS)
}
