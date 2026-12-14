//! shell-4 FrameParsers 真实注入 — frames.rs 决策层的解析器接缝落地。
//!
//! 基线 b356e2349 JwWebViewFrameCapture.kt 三调用点:
//! - :163 JwOldQzSuperParser(html).generateCourseList().isNotEmpty()
//!   → sleepy_jw::parsers::old_qz_super::generate(html, None) (jw-3 已锁)。
//! - :357 runCatching { JwParserRegistry.parserFor(ty, html)...size }
//!   .getOrDefault(0) → registry::parser_for Err → 0 (吞错语义保留)。
//! - :373 JwParserRegistry.selectBest(it).first (probe 内 catch Throwable → 0)
//!   → registry::select_best(html, None).0.len()。
//!
//! 禁改 sleepy-jw 任何文件: 只消费现有公共 API; jw-3 族注册行落地后
//! run_factory 分支自动生效, 本接线零改动。

use super::frames::FrameParsers;

/// jw-1 registry 的真实 FrameParsers 实现 (无状态, 随处可构造)。
#[derive(Debug, Clone, Copy, Default)]
pub struct RegistryFrameParsers;

impl RegistryFrameParsers {
    pub fn new() -> Self {
        Self
    }
}

impl FrameParsers for RegistryFrameParsers {
    fn old_qz_super_has_courses(&self, html: &str) -> bool {
        !sleepy_jw::parsers::old_qz_super::generate(html, None).is_empty()
    }

    fn declared_course_count(&self, ty: &str, html: &str) -> usize {
        // parserFor 未注册键 Err → getOrDefault(0) (基线 runCatching)。
        sleepy_jw::registry::parser_for(ty, html)
            .map(|out| out.courses.len())
            .unwrap_or(0)
    }

    fn best_course_count(&self, html: &str) -> usize {
        sleepy_jw::registry::select_best(html, None).0.len()
    }
}

// ---------------------------------------------------------------------------
// host-followup 义务 3: JwImportViewModel.parseHtmlStatic (:241-307) 直译。
// ---------------------------------------------------------------------------

use sleepy_jw::course::Course;
use sleepy_jw::registry::{ParserAttempt, FACTORY_DIAG_NAMES};
use sleepy_jw::script::grammar::java_s;

/// JwParseException 宿主对位: message + attempts 同进同出。
#[derive(Debug, Clone, PartialEq)]
pub struct ParseStaticError {
    pub message: String,
    pub attempts: Vec<ParserAttempt>,
}

impl std::fmt::Display for ParseStaticError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ParseStaticError {}

/// 基线 JwParserRegistry.parser.nameForDiag(): cqu 工厂双路由 + 工厂名表。
fn name_for_diag(ty: &str, html: &str) -> String {
    if ty == "cqu" {
        if sleepy_jw::script::grammar::kotlin_trim_start(html).starts_with('<')
            && html.contains("print-schedule-table")
        {
            return "JwUndergradCParser".to_string();
        }
        return "JwCquParser".to_string();
    }
    FACTORY_DIAG_NAMES
        .iter()
        .find(|(k, _)| *k == ty)
        .map(|(_, n)| n.to_string())
        .unwrap_or_else(|| "JwParser".to_string())
}

fn ecupl_course_table_re() -> &'static fancy_regex::Regex {
    static RE: std::sync::OnceLock<fancy_regex::Regex> = std::sync::OnceLock::new();
    RE.get_or_init(|| {
        fancy_regex::Regex::new(&java_s(sleepy_jw::ecupl::RE_COURSE_TABLE)).expect("ecupl R5")
    })
}

fn ecupl_new_activity_8_re() -> &'static fancy_regex::Regex {
    static RE: std::sync::OnceLock<fancy_regex::Regex> = std::sync::OnceLock::new();
    RE.get_or_init(|| {
        fancy_regex::Regex::new(&java_s(sleepy_jw::ecupl::RE_NEW_ACTIVITY_8)).expect("ecupl R7")
    })
}

/// qz 系缺 #kbtable: JwParseException 原样冒泡 (基线 :290-291), attempts
/// 已带 NO_TABLE_CONTAINER_MARKER; 从 qz::generate 的 NoTable 取逐字消息。
fn qz_no_table_error(
    ty: &str,
    html: &str,
    out: &sleepy_jw::registry::ParserOutput,
) -> Option<ParseStaticError> {
    if out.exception.as_deref() != Some("NO_TABLE_CONTAINER_MARKER") {
        return None;
    }
    let variant = sleepy_jw::parsers::qz::variant_for_key(ty)?;
    let no_table = sleepy_jw::parsers::qz::generate(variant, html).err()?;
    Some(ParseStaticError {
        message: no_table.message.to_string(),
        attempts: vec![ParserAttempt {
            parser_name: no_table.parser_name.to_string(),
            ty: no_table.ty.map(str::to_string),
            course_count: no_table.course_count,
            confidence: no_table.confidence,
            matched_features: no_table.matched_features,
            exception: no_table.exception.map(str::to_string),
        }],
    })
}

/// 基线 parseHtmlStatic (:241-307): SCAU override → ECUPL script 改判 →
/// parserFor → attempts 组装 → JwParseException 包装 (message take(60))。
/// 返回 Err 即基线 throw JwParseException; Ok 即返回 (courses, attempts)。
pub fn parse_html_static(
    html: &str,
    protocol_type: &str,
) -> Result<(Vec<Course>, Vec<ParserAttempt>), ParseStaticError> {
    // Older SCAU directory entries declare QZ, and their legacy URL may detect ZF.
    // Only a fully parsed pinned Element UI course-table shape can override them.
    if matches!(protocol_type, "qz" | "zf" | "zf_1")
        && html.contains("el-table__body-wrapper")
        && html.contains("el-table__body")
        && !sleepy_jw::parsers::scau::parse_element_ui_strategy(html).is_empty()
    {
        return parse_html_static(html, "scau");
    }
    // ECUPL: classic_eams + 完整脚本三谓词 → 改判 ecupl_script。
    if protocol_type == "classic_eams"
        && ecupl_course_table_re().is_match(html).unwrap_or(false)
        && ecupl_new_activity_8_re().is_match(html).unwrap_or(false)
        && html.contains("addActivityByTime(")
    {
        return parse_html_static(html, "ecupl_script");
    }

    let out = match sleepy_jw::registry::parser_for(protocol_type, html) {
        Ok(out) => out,
        Err(message) => {
            // 已知 type 不在 FACTORIES 表: 包装 JwParseException 给 T9 分类。
            return Err(ParseStaticError {
                message,
                attempts: vec![ParserAttempt {
                    parser_name: "<none>".to_string(),
                    ty: Some(protocol_type.to_string()),
                    course_count: 0,
                    confidence: 0,
                    matched_features: Vec::new(),
                    exception: Some("IllegalArgumentException".to_string()),
                }],
            });
        }
    };

    if let Some(err) = qz_no_table_error(protocol_type, html, &out) {
        return Err(err);
    }
    if let Some(exception) = out.exception.clone() {
        // 其余解析器异常: 基线 "parser 解析异常: ${simpleName}: ${message.take(60)}";
        // 宿主各工厂 exception 串已按 "{Class}: {brief≤60}" 组装。
        let attempt = ParserAttempt {
            parser_name: name_for_diag(protocol_type, html),
            ty: Some(protocol_type.to_string()),
            course_count: 0,
            confidence: out.confidence,
            matched_features: out.matched_features.clone(),
            exception: Some(exception.clone()),
        };
        return Err(ParseStaticError {
            message: format!("parser 解析异常: {exception}"),
            attempts: vec![attempt],
        });
    }

    let attempt = ParserAttempt {
        parser_name: name_for_diag(protocol_type, html),
        ty: Some(protocol_type.to_string()),
        course_count: out.courses.len(),
        confidence: out.confidence,
        matched_features: out.matched_features.clone(),
        exception: None,
    };
    Ok((out.courses, vec![attempt]))
}
