//! JwShuweiParser(JwWakeUpCompatParsers.kt L1390, b356e2349)的 sleepy-jw 接缝。
//! 解析本体(core compat::shuwei: activities 数组矩阵 + courseUnits/unitCount/
//! unitList 键定向 + 全键递归)禁重复翻译; confidence/matchedFeatures 继承
//! WakeUpMarkerParser 的 WakeUpCompat.confidence/features 语义(90 / 70 / 0)。
//! 八源别名 shuwei_m/xatu_shuwei/sias_shuwei/snut_shuwei/uestc_shuwei/
//! hunnu_shuwei/xsyu_shuwei/shuwei_json 与三键(shuwei/json)共用一个工厂。

use crate::course::Course;
use sleepy_core::wakeup::compat::shuwei as core_shuwei;

use super::kingo::from_core;

/// JwShuweiParser.generateCourseList(): parseShuwei 为空则回退父类 markers 链。
pub fn generate(source: &str) -> Vec<Course> {
    core_shuwei::generate(source)
        .iter()
        .map(from_core)
        .collect()
}

/// WakeUpMarkerParser.confidence → WakeUpCompat.confidence(source, markers)。
pub fn confidence(source: &str) -> i32 {
    sleepy_core::wakeup::compat::confidence(source, &core_shuwei::MARKERS)
}

/// WakeUpMarkerParser.matchedFeatures → WakeUpCompat.features(source, markers)。
pub fn matched_features(source: &str) -> Vec<String> {
    sleepy_core::wakeup::compat::features(source, &core_shuwei::MARKERS)
}
