//! JwUmoocParser(JwWakeUpCompatParsers.kt L1410, b356e2349)的 sleepy-jw 接缝。
//! 解析本体(core compat::umooc: timetable 容器 + infolist_hr_common 行 +
//! "day-node" 单元格 id + "<<" 多块 + 除周减集)禁重复翻译;
//! generate 基线 override 直接返回 parseUmooc, 无 markers 回退。
//! umooc 在 selectBest 声明守卫里特判(:305, 空结果不回退通用行)。

use crate::course::Course;
use sleepy_core::wakeup::compat::umooc as core_umooc;

use super::kingo::from_core;

/// JwUmoocParser.generateCourseList(): 直接 parseUmooc。
pub fn generate(source: &str) -> Vec<Course> {
    core_umooc::generate(source).iter().map(from_core).collect()
}

/// WakeUpMarkerParser.confidence → WakeUpCompat.confidence(source, markers)。
pub fn confidence(source: &str) -> i32 {
    sleepy_core::wakeup::compat::confidence(source, &core_umooc::MARKERS)
}

/// WakeUpMarkerParser.matchedFeatures → WakeUpCompat.features(source, markers)。
pub fn matched_features(source: &str) -> Vec<String> {
    sleepy_core::wakeup::compat::features(source, &core_umooc::MARKERS)
}
