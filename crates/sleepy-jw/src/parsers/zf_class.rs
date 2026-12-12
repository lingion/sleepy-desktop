//! JwZfClassParser.kt(zf_cls declared-only): generate = JwZfVariantHtml.parseClass;
//! confidence = Table6/table6 静态锚 100。

use crate::course::Course;

use super::zf_variant;

pub fn generate(source: &str) -> Vec<Course> {
    zf_variant::parse_class(source)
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
