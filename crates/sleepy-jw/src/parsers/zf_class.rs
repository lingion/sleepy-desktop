//! JwZfClassParser.kt(zf_cls declared-only): generate = JwZfVariantHtml.parseClass;
//! confidence = Table6/table6 静态锚 100。

use crate::course::Course;

use super::zf_variant;

/// 基线 JwZfVariantHtml.parseClass 直调 parseClassTable, 老正方异常一路上抛
/// (fix2 F6 甲案)。Result 入口供 registry zf_cls 臂输出 exception 字段。
pub fn generate_result(source: &str) -> Result<Vec<Course>, String> {
    zf_variant::parse_class_result(source)
}

pub fn generate(source: &str) -> Vec<Course> {
    generate_result(source).unwrap_or_default()
}

pub fn confidence(source: &str) -> i32 {
    let doc = scraper::Html::parse_document(source);
    if crate::html::select_first(&doc, "table#Table6, table#table6").is_some() {
        100
    } else {
        0
    }
}

pub fn matched_features(source: &str) -> Vec<String> {
    if confidence(source) > 0 {
        vec!["zf-class-table6".to_string()]
    } else {
        Vec::new()
    }
}
