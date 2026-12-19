//! JwYlParser(JwWakeUpCompatParsers.kt L1417, b356e2349)的 sleepy-jw 接缝。
//! 解析本体(core compat::yl: 奕联嵌套课程盒 + 首列节次 gutter +
//! 逗号分隔节次端点)禁重复翻译; generate 空则回退父类 markers 链。

use crate::course::Course;
use sleepy_core::wakeup::compat::yl as core_yl;

use super::kingo::from_core;

/// JwYlParser.generateCourseList(): parseYl 空则回退 markers 链。
pub fn generate(source: &str) -> Vec<Course> {
    core_yl::generate(source).iter().map(from_core).collect()
}

/// WakeUpMarkerParser.confidence → WakeUpCompat.confidence(source, markers)。
pub fn confidence(source: &str) -> i32 {
    sleepy_core::wakeup::compat::confidence(source, &core_yl::MARKERS)
}

/// WakeUpMarkerParser.matchedFeatures → WakeUpCompat.features(source, markers)。
pub fn matched_features(source: &str) -> Vec<String> {
    sleepy_core::wakeup::compat::features(source, &core_yl::MARKERS)
}
