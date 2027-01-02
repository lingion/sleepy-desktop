//! JwXbellsoftParser.kt(45 行, b356e2349)的 sleepy-jw 接缝。
//! 解析本体(core compat::xbellsoft: JZHandCourseInfoItem JSON, djj 单节,
//! dsz 1 单 2 全其余双, 周无重叠保留原段有重叠并集)core-4 已收口禁重复翻译;
//! confidence/matchedFeatures 走基类默认 0/空(基线无覆盖)。

use crate::course::Course;

use super::kingo::from_core;

/// generateCourseList(:8-44)。
pub fn generate(source: &str) -> Vec<Course> {
    sleepy_core::wakeup::compat::xbellsoft::generate(source)
        .iter()
        .map(from_core)
        .collect()
}

/// confidence: 基类默认。
pub fn confidence(_source: &str) -> i32 {
    0
}

/// matchedFeatures: 基类默认。
pub fn matched_features(_source: &str) -> Vec<String> {
    Vec::new()
}
