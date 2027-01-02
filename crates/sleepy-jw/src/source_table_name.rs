//! JwSourceTableName.kt(17 行, b356e2349)直译: 新导入确认的来源表名种子。
//! nwpu_post → JwNwpuPostSourceMetadata.tableName("西工大研 $term");
//! shu2024 → JwUndergradBHtmlParser.tableName(undergrad_b 单点);
//! wist 且校名含武汉船舶职业技术学院 → "武船"+班级名 distinct sorted 逗号连接+"课表"。

use scraper::Html;

use sleepy_core::wakeup::compat::html as ch;

use crate::parsers::common as c;

/// JwNwpuPostSourceMetadata.tableName(:29-34)。
pub fn nwpu_post_table_name(source: &str) -> Option<String> {
    let doc = Html::parse_document(source);
    ch::select_first(&doc, "#sample-table-1")?;
    let term = ch::select_first(&doc, "#xq option[selected]")
        .map(|el| c::trim(&ch::text(el)).to_string())
        .filter(|it| !it.is_empty())?;
    Some(format!("西工大研 {term}"))
}

/// JwSourceTableName.resolve(:7-16)。
pub fn resolve(source: &str, ty: Option<&str>, school_name: &str) -> Option<String> {
    match ty {
        Some("nwpu_post") => nwpu_post_table_name(source),
        Some("shu2024") => crate::parsers::undergrad_b::table_name(source, "shu2024"),
        Some("wist") if school_name.contains("武汉船舶职业技术学院") => {
            let doc = Html::parse_document(source);
            let mut classes: Vec<String> =
                ch::select(&doc, "td[data-role=item] .mtt_arrange_item .mtt_item_bjmc")
                    .into_iter()
                    .map(|el| c::trim(&ch::text(el)).to_string())
                    .filter(|it| !it.is_empty())
                    .collect();
            classes.sort();
            classes.dedup();
            Some(format!("武船{}课表", classes.join(",")))
        }
        _ => None,
    }
}
