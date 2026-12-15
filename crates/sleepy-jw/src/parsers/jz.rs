//! JwJzParser(JwWakeUpCompatParsers.kt L1369, b356e2349)的 sleepy-jw 接缝。
//! 解析本体(core compat::jz: 九路 native 链有序 + JSON schema + CourseFormTable
//! br 切分 + el-table 8 div 偏移)禁重复翻译; generate = 父类 markers 链
//! (WakeUpCompat.parse), nativeFeatures 只影响 confidence(95 静态锚)与
//! matchedFeatures(前缀 jz=<selector> + markers 特征)。

use crate::course::Course;
use sleepy_core::wakeup::compat::jz as core_jz;

use super::kingo::from_core;

/// JwJzParser.generateCourseList(): 父类 WakeUpMarkerParser markers 链。
pub fn generate(source: &str) -> Vec<Course> {
    core_jz::generate(source).iter().map(from_core).collect()
}

/// registry exception 出口用: 基线 WakeUpCompat.parse 会传播 parseJzNativeChain
/// 的 IllegalStateException(core-4 收口的 total parse 不传播)。
/// Err 载荷 = 基线异常 message 逐字("路名: 消息" 逐行)。
pub fn generate_result(source: &str) -> Result<Vec<Course>, String> {
    sleepy_core::wakeup::compat::parse_checked(source, &core_jz::MARKERS, false)
        .map(|items| items.iter().map(from_core).collect())
        .map_err(|(message, _errors)| message)
}

/// JwJzParser.confidence(:1383): nativeFeatures 非空 95, 否则 super。
pub fn confidence(source: &str) -> i32 {
    core_jz::confidence(source)
}

/// JwJzParser.matchedFeatures(:1384): nativeFeatures + super。
pub fn matched_features(source: &str) -> Vec<String> {
    core_jz::features(source)
}
