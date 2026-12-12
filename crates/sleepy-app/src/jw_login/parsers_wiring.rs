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
