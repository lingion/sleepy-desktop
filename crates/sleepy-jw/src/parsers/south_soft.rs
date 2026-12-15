//! JwSouthSoftParser(JwWakeUpCompatParsers.kt L1384, b356e2349)的 sleepy-jw 接缝。
//! 解析本体(core compat::south_soft: SKSJ 括号令牌 + KEY xq/jc 定向 +
//! native kb 表无节次行跳过)禁重复翻译; generate = parseSouthSoft 为空则
//! 回退父类 markers 链(core generate 已含)。

use crate::course::Course;
use sleepy_core::wakeup::compat::south_soft as core_south_soft;

use super::kingo::from_core;

/// JwSouthSoftParser.generateCourseList(): parseSouthSoft 空则回退 markers 链。
pub fn generate(source: &str) -> Vec<Course> {
    core_south_soft::generate(source)
        .iter()
        .map(from_core)
        .collect()
}

/// WakeUpMarkerParser.confidence → WakeUpCompat.confidence(source, markers)。
pub fn confidence(source: &str) -> i32 {
    sleepy_core::wakeup::compat::confidence(source, &core_south_soft::MARKERS)
}

/// WakeUpMarkerParser.matchedFeatures → WakeUpCompat.features(source, markers)。
pub fn matched_features(source: &str) -> Vec<String> {
    sleepy_core::wakeup::compat::features(source, &core_south_soft::MARKERS)
}
