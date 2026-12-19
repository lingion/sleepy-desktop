//! JwDeclaredJinZhiParser(JwDeclaredJinZhiParser.kt, b356e2349)的 sleepy-jw 接缝。
//! 声明路由五键: jz_1→parseJzHtml / jz_x→parseJzX / wist→parseJzWist /
//! xmu→parseJzXmu / swjtu_post→parseJzNativeChain; 其余键恒空。
//! confidence/matchedFeatures 继承 JwParser 基类默认 0/空。
//! 异常语义: 四路 checked(NumberFormatException 文案)与 native 链聚合
//! (IllegalStateException, message = "路名: 消息" 逐行)经 registry 各自补
//! 类名前缀; wist/xmu 两路 total, 畸形 token 只丢弃不抛。

use crate::course::Course;
use sleepy_core::wakeup::compat::jz as core_jz;

use super::kingo::from_core;

/// JwDeclaredJinZhiParser.generateCourseList 的 sleepy-jw 接缝。
/// Err 载荷 = 基线异常 message 逐字(类名前缀由 registry 出口补)。
pub fn generate(ty: &str, source: &str) -> Result<Vec<Course>, String> {
    match ty {
        "jz_1" => core_jz::parse_jz_html_checked(source)
            .map(|items| items.iter().map(from_core).collect()),
        "jz_x" => {
            core_jz::parse_jz_x_checked(source).map(|items| items.iter().map(from_core).collect())
        }
        "wist" => Ok(core_jz::parse_jz_wist(source)
            .iter()
            .map(from_core)
            .collect()),
        "xmu" => Ok(core_jz::parse_jz_xmu(source)
            .iter()
            .map(from_core)
            .collect()),
        // parseJzNativeChain: 全空且有异常时基线抛 IllegalStateException
        // (message = errors.joinToString("\n"), suppressed = 各异常)。
        "swjtu_post" => {
            let (courses, errors) = core_jz::parse_jz_native_chain_with_errors(source);
            if !courses.is_empty() {
                Ok(courses.iter().map(from_core).collect())
            } else if !errors.is_empty() {
                Err(core_jz::failure_message(&errors))
            } else {
                Ok(Vec::new())
            }
        }
        _ => Ok(Vec::new()),
    }
}

/// JwParser 基类默认: confidence 恒 0(声明键不走 marker 探测)。
pub fn confidence(_ty: &str, _source: &str) -> i32 {
    0
}

/// JwParser 基类默认: matchedFeatures 恒空。
pub fn matched_features(_ty: &str, _source: &str) -> Vec<String> {
    Vec::new()
}
