//! JwXjuParser(JwWakeUpCompatParsers.kt L1399, b356e2349)的 sleepy-jw 接缝。
//! 解析本体(core compat::xju: dgData 双表头形态 A/B + (col,row) 网格还原 +
//! rowspan 残留占列 + cs/rs 校验失败整表返空)禁重复翻译;
//! generate: source 含 contentParent_dgData 时直接返回不回退, 否则空回退 markers 链。

use crate::course::Course;
use sleepy_core::wakeup::compat::xju as core_xju;

use super::kingo::from_core;

/// JwXjuParser.generateCourseList(:1400-1405)。
pub fn generate(source: &str) -> Vec<Course> {
    core_xju::generate(source).iter().map(from_core).collect()
}

/// WakeUpMarkerParser.confidence → WakeUpCompat.confidence(source, markers)。
pub fn confidence(source: &str) -> i32 {
    sleepy_core::wakeup::compat::confidence(source, &core_xju::MARKERS)
}

/// WakeUpMarkerParser.matchedFeatures → WakeUpCompat.features(source, markers)。
pub fn matched_features(source: &str) -> Vec<String> {
    sleepy_core::wakeup::compat::features(source, &core_xju::MARKERS)
}
