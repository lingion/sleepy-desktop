//! JwSudaParser(JwWakeUpCompatParsers.kt L1393, b356e2349)的 sleepy-jw 接缝。
//! 解析本体(core compat::suda: DataGrid1/MainWork_DataGrid1 网格 +
//! rowspan 连堂折叠 + 课程/主讲教师标签切块)禁重复翻译;
//! generate 空则回退父类 markers 链。suda_post 单键消费此工厂。

use crate::course::Course;
use sleepy_core::wakeup::compat::suda as core_suda;

use super::kingo::from_core;

/// JwSudaParser.generateCourseList(): parseSuda 空则回退 markers 链。
pub fn generate(source: &str) -> Vec<Course> {
    core_suda::generate(source).iter().map(from_core).collect()
}

/// WakeUpMarkerParser.confidence → WakeUpCompat.confidence(source, markers)。
pub fn confidence(source: &str) -> i32 {
    sleepy_core::wakeup::compat::confidence(source, &core_suda::MARKERS)
}

/// WakeUpMarkerParser.matchedFeatures → WakeUpCompat.features(source, markers)。
pub fn matched_features(source: &str) -> Vec<String> {
    sleepy_core::wakeup::compat::features(source, &core_suda::MARKERS)
}
