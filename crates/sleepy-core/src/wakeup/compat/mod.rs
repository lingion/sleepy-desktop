//! WakeUp 兼容解析族 — JwWakeUpCompatParsers.kt(b356e2349, 1422 行)按类拆分移植。
//! 入口 WakeUpCompat.parse(:13-22): JSON 对象/数组 → 课程递归 → JZ JSON 数组;
//! 然后 JZ super SPA → JZ native 九路链 → markers 表格兜底, 全空返回空。
//! 共享基础层(grammar/orgjson/script/bounds/weeks/week_ranges/umooc_weeks/html)
//! 与 sleepy-jw 同源双副本: core 不能反向依赖 jw, 本批独立持有(jw-0 已搬副本改编)。
//! 偏差记录: org.json JSONObject 键序按 Java HashMap 桶序仿真(java_hash_order);
//! Kotlin toInt() 溢出抛错处, Rust 侧 total 丢弃该 token(等价 native 链 catch 后该路为空)。

pub mod bounds;
pub mod chaoxing;
pub mod classic;
pub mod cumtb;
pub mod ecupl_script;
pub mod grammar;
pub mod helpers;
pub mod html;
pub mod jz;
pub mod kingo;
pub mod orgjson;
pub mod script;
pub mod script_source;
pub mod shuwei;
pub mod south_soft;
pub mod suda;
pub mod umooc;
pub mod umooc_weeks;
pub mod week_ranges;
pub mod weeks;
pub mod xbellsoft;
pub mod xju;
pub mod yl;

pub use course::JwCourse;
mod course;

use helpers::{contains_ignore_case, parse_json_courses, parse_marked_table};

/// WakeUpCompat.parse(:13-22)。jsonHint 在基线体内未使用, 保留签名对位。
pub fn parse(source: &str, markers: &[&str], _json_hint: bool) -> Vec<JwCourse> {
    if let Some((root, order)) = helpers::parse_json_ordered(source) {
        let courses = parse_json_courses(&root, &order);
        if !courses.is_empty() {
            return courses;
        }
        let jz_json = jz::parse_jz_json(&root);
        if !jz_json.is_empty() {
            return jz_json;
        }
    }
    let super_courses = jz::parse_jz_super(source, &mut Vec::new());
    if !super_courses.is_empty() {
        return super_courses;
    }
    let native = jz::parse_jz_native_chain(source);
    if !native.is_empty() {
        return native;
    }
    let marked = parse_marked_table(source, markers);
    if !marked.is_empty() {
        return marked;
    }
    Vec::new()
}

/// parse_checked 的 Err 载荷: (IllegalStateException message, 各路 (名称, 消息) 列表)。
/// 只是别名, 与展开写法是同一类型。
type CheckedParseError = (String, Vec<(String, String)>);

/// 基线 WakeUpCompat.parse(:13-22)的异常传播版: native 链九路全空但聚合了
/// 异常时, 基线 parseJzNativeChain 抛 IllegalStateException(message =
/// errors.joinToString("\n"), suppressed = errors)。core-4 收口的 parse()
/// 保持 total 化偏差(返回空); 本函数供 JwJzParser/JwDeclaredJinZhiParser 的
/// registry exception 出口消费, 链序与 parse 逐路一致。
/// Err 载荷 = (IllegalStateException message, 各路 (名称, 消息) 列表)。
pub fn parse_checked(
    source: &str,
    markers: &[&str],
    _json_hint: bool,
) -> Result<Vec<JwCourse>, CheckedParseError> {
    if let Some((root, order)) = helpers::parse_json_ordered(source) {
        let courses = parse_json_courses(&root, &order);
        if !courses.is_empty() {
            return Ok(courses);
        }
        let jz_json = jz::parse_jz_json(&root);
        if !jz_json.is_empty() {
            return Ok(jz_json);
        }
    }
    let super_courses = jz::parse_jz_super(source, &mut Vec::new());
    if !super_courses.is_empty() {
        return Ok(super_courses);
    }
    let (native, errors) = jz::parse_jz_native_chain_with_errors(source);
    if !native.is_empty() {
        return Ok(native);
    }
    if !errors.is_empty() {
        let message = jz::failure_message(&errors);
        return Err((message, errors));
    }
    let marked = parse_marked_table(source, markers);
    if !marked.is_empty() {
        return Ok(marked);
    }
    Ok(Vec::new())
}

/// WakeUpCompat.confidence(:1116-1120)。markers 空集时 any 为 false。
pub fn confidence(source: &str, markers: &[&str]) -> i32 {
    if markers.iter().any(|m| contains_ignore_case(source, m)) {
        90
    } else {
        let trimmed = grammar::kotlin_trim_start(source);
        if trimmed.starts_with('{') || trimmed.starts_with('[') {
            70
        } else {
            0
        }
    }
}

/// WakeUpCompat.features(:1122)。
pub fn features(source: &str, markers: &[&str]) -> Vec<String> {
    markers
        .iter()
        .filter(|m| contains_ignore_case(source, m))
        .map(|m| format!("marker={m}"))
        .collect()
}
