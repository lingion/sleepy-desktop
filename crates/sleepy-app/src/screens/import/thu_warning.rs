//! host-runtime 义务 3: ParserWarning 宿主生产端。
//! 基线 JwImportActivity.kt:1161-1164: parseHtml 后取 lastAttempts 首个
//! type==thu 尝试的 matchedFeatures 中 "thu:skipped-unsupported=" 前缀项,
//! substringAfter('=') toIntOrNull ?: 0(非 THU 协议恒 0)。
//! :821-822 预览红条 = TYPE_THU && count>0 → jw_thu_skipped_courses(count),
//! 否则 null; :1179-1181 空课程分支同文案优先于诊断映射(消费同一函数)。
//! 消费端 preview_sections_with_warning 红条(errorContainer/onErrorContainer)
//! 已由 screens-5 锁定, 本层只产文案。
//! 注: thu 解析器实体归 sleepy-jw(DECLARED_ONLY stub), feature 发射面
//! 落地归 jw 批; 本消费函数对位基线判据, jw 批接入后即贯通。

use sleepy_jw::registry::ParserOutput;

use crate::render::strings::resolve_string_locale;

/// thuSkippedCount 对位(:1161-1164)。attempts = parseHtml 的尝试序
/// (type, ParserOutput), 取首个 thu 尝试的首个前缀命中 feature。
pub fn thu_skipped_count(effective_type: Option<&str>, attempts: &[(&str, ParserOutput)]) -> i32 {
    if effective_type != Some("thu") {
        return 0;
    }
    attempts
        .iter()
        .find(|(ty, _)| *ty == "thu")
        .and_then(|(_, output)| {
            output
                .matched_features
                .iter()
                .find(|f| f.starts_with("thu:skipped-unsupported="))
        })
        .and_then(|f| f.split_once('=').map(|(_, v)| v))
        .and_then(|v| sleepy_core::format::kotlin_to_int(v))
        .unwrap_or(0)
}

/// 预览红条文案(:821-822): TYPE_THU && count>0 → 格式文案, 否则 None。
/// 空课程错误分支(:1179-1181)消费同一判据, 文案优先于诊断映射。
/// 修复轮 1 F2: 文案经 strings.rs jw_thu_skipped_courses 单点 %1$d 槽
/// 格式化(仓内 replacen 惯例), zh/en 按 locale 决议, 禁硬编码常量。
pub fn thu_parser_warning(
    effective_type: Option<&str>,
    attempts: &[(&str, ParserOutput)],
    locale: &str,
) -> Option<String> {
    let count = thu_skipped_count(effective_type, attempts);
    if count > 0 {
        Some(
            resolve_string_locale("jw_thu_skipped_courses", locale).replacen(
                "%1$d",
                &count.to_string(),
                1,
            ),
        )
    } else {
        None
    }
}
