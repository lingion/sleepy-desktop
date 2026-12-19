//! JwCumtbParser(JwWakeUpCompatParsers.kt L1396, b356e2349)的 sleepy-jw 接缝。
//! 解析本体(core compat::cumtb: lessonList↔scheduleList 联接 + timeToNode/
//! durationToNodes 钟表换算 + 未知 lessonId 落"未知"不丢行)禁重复翻译;
//! generate = parseCumtb 为空则回退父类 markers 链(core generate 已含)。
//! 三键 cumtb/ahnu/hfu 同工厂(JwParserRegistry.kt:86-87,160),
//! ahnu/hfu 在 DECLARED_ONLY_TYPES(空结果不回退通用行)。

use crate::course::Course;
use sleepy_core::wakeup::compat::cumtb as core_cumtb;

use super::kingo::from_core;

/// JwCumtbParser.generateCourseList(): parseCumtb 为空则回退父类 markers 链。
pub fn generate(source: &str) -> Vec<Course> {
    core_cumtb::generate(source).iter().map(from_core).collect()
}

/// WakeUpMarkerParser.confidence → WakeUpCompat.confidence(source, markers)。
pub fn confidence(source: &str) -> i32 {
    sleepy_core::wakeup::compat::confidence(source, &core_cumtb::MARKERS)
}

/// WakeUpMarkerParser.matchedFeatures → WakeUpCompat.features(source, markers)。
pub fn matched_features(source: &str) -> Vec<String> {
    sleepy_core::wakeup::compat::features(source, &core_cumtb::MARKERS)
}
