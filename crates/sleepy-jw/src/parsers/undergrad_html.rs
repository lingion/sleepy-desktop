//! JwUndergradHtmlParser.kt(208 行, b356e2349)直译: jmucy/nuaajc/qmu/javtc/hitsz
//! 五个声明协议。候选表语义走 crate::table_candidates 单点;
//! jmucy/qmu 的 firstSemester 按 <head>/</head> 字面切学期, 本学期有课
//! (即使布局冲突被拒)绝不选后学期。confidence/matchedFeatures 继承基类 0/空。

use scraper::{ElementRef, Html};

use crate::bounds::{
    explicit_schedule_end, explicit_schedule_pair, EXPLICIT_SCHEDULE_RESOURCE_BOUND,
};
use crate::course::Course;
use crate::table_candidates::course_table_candidates;
use crate::week_ranges::{school_node_ranges, school_week_ranges};

use super::common as c;
use sleepy_core::wakeup::compat::html as ch;

/// companion(:199-207)。javtcSelector 基线 "table[border=1][width=98%]",
/// scraper CSS 属性值含 % 必须加引号(已知坑)。
const JAVTC_SELECTOR: &str = "table[border='1'][width='98%']";
const PAIR_LABELS: [&str; 4] = ["第一二节", "第三四节", "第五六节", "第七八节"];
const NUAAJC_COLUMNS: [&str; 7] = ["kcm", "week", "unit", "weekly", "lsjs", "roomid", "jsm"];
const QMU_PARITY: [&str; 5] = ["单周", "双周", "全周", "单", "双"];

/// generateCourseList(:7-14)。
pub fn generate(source: &str, protocol: &str) -> Vec<Course> {
    match protocol {
        "jmucy" => first_semester(
            source,
            "#ctl00_ContentPlaceHolder3_ScheduleTable",
            parse_jmucy,
        ),
        "nuaajc" => {
            let doc = Html::parse_document(source);
            course_table_candidates(
                doc.root_element(),
                Some("#GrwCourseTablePrint"),
                parse_nuaajc,
            )
        }
        "qmu" => first_semester(source, "table[frame=box]", parse_qmu),
        "javtc" => {
            let doc = Html::parse_document(source);
            course_table_candidates(doc.root_element(), Some(JAVTC_SELECTOR), parse_javtc)
        }
        "hitsz" => parse_hitsz(source),
        _ => Vec::new(),
    }
}

/// Kotlin split(char/string, limit=0): 剔除尾部空串, 保留前导/中间空串。
fn split_trim_end<'a>(parts: Vec<&'a str>) -> Vec<String> {
    let mut parts = parts;
    while parts.last() == Some(&"") {
        parts.pop();
    }
    parts.into_iter().map(str::to_string).collect()
}

fn split_char(s: &str, delim: char) -> Vec<String> {
    split_trim_end(s.split(delim).collect())
}

/// source.split("<head>", "</head>")(字面双分隔符, limit=0)。
fn split_head(source: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut rest = source;
    loop {
        let hit = ["<head>", "</head>"]
            .iter()
            .filter_map(|d| rest.find(d).map(|p| (p, d.len())))
            .min();
        let Some((pos, len)) = hit else { break };
        out.push(rest[..pos].to_string());
        rest = &rest[pos + len..];
    }
    out.push(rest.to_string());
    while out.last().map(|s| s.is_empty()).unwrap_or(false) {
        out.pop();
    }
    out
}

/// firstSemester(:18-28): 本学期 hasCourses 即返回(冲突空结果也返回)。
fn first_semester<F>(source: &str, selector: &str, parse: F) -> Vec<Course>
where
    F: Fn(ElementRef<'_>) -> Vec<Course> + Copy,
{
    for fragment in split_head(source) {
        let mut has_courses = false;
        let doc = Html::parse_document(&fragment);
        let result = course_table_candidates(doc.root_element(), Some(selector), |table| {
            let out = parse(table);
            if !out.is_empty() {
                has_courses = true;
            }
            out
        });
        if has_courses {
            return result;
        }
    }
    Vec::new()
}

/// rows(:30): "> tr, > thead > tr, > tbody > tr, > tfoot > tr"。
fn rows<'a>(table: ElementRef<'a>) -> Vec<ElementRef<'a>> {
    ch::element_select(
        table,
        ":scope > tr, :scope > thead > tr, :scope > tbody > tr, :scope > tfoot > tr",
    )
}

/// cells(:32): children 中 tagName == td。
fn cells<'a>(row: ElementRef<'a>) -> Vec<ElementRef<'a>> {
    ch::children_tagged(row, &["td"])
}

/// isMerged(:34-35): rowspan/colspan 存在且 toIntOrNull() != 1
/// (非数字 attr 也算 merged)。
fn is_merged(el: ElementRef<'_>) -> bool {
    (ch::has_attr(el, "rowspan") && c::to_int(&ch::attr(el, "rowspan")) != Some(1))
        || (ch::has_attr(el, "colspan") && c::to_int(&ch::attr(el, "colspan")) != Some(1))
}

fn has_class(el: ElementRef<'_>, name: &str) -> bool {
    el.value().classes().any(|cls| cls == name)
}

/// Kotlin substringAfterLast(delim): 未命中返回原串。
fn after_last(s: &str, delim: &str) -> String {
    match s.rfind(delim) {
        Some(pos) => s[pos + delim.len()..].to_string(),
        None => s.to_string(),
    }
}

/// Kotlin removeSurrounding(prefix, suffix): 两端都在且长度足够才剥。
fn remove_surrounding(s: &str, prefix: &str, suffix: &str) -> String {
    if s.len() >= prefix.len() + suffix.len() && s.starts_with(prefix) && s.ends_with(suffix) {
        s[prefix.len()..s.len() - suffix.len()].to_string()
    } else {
        s.to_string()
    }
}

/// parseJmucy(:37-61): 命名表免 merged/label/字段数/周字校验;
/// rowIndex 直接进 explicitSchedulePair(0 起, 表头行自然落空)。
fn parse_jmucy(table: ElementRef<'_>) -> Vec<Course> {
    let named = ch::id(table) == "ctl00_ContentPlaceHolder3_ScheduleTable";
    let table_rows = rows(table);
    if !named
        && table_rows
            .iter()
            .skip(1)
            .any(|row| cells(*row).iter().any(|td| is_merged(*td)))
    {
        return Vec::new();
    }
    let mut output = Vec::new();
    for (row_index, row) in table_rows.into_iter().enumerate() {
        let Some(nodes) = explicit_schedule_pair(row_index as i32) else {
            continue;
        };
        let row_cells = cells(row);
        let Some(&first) = row_cells.first() else {
            continue;
        };
        let label = ch::text(first);
        if !named
            && label != "节次"
            && Some(label.as_str()) != PAIR_LABELS.get(row_index.wrapping_sub(1)).copied()
        {
            continue;
        }
        for (day, cell) in row_cells.into_iter().enumerate() {
            let day = day as i32;
            if !(1..=7).contains(&day) || ch::element_select_first(cell, "table").is_some() {
                continue;
            }
            for block in split_char(&ch::text(cell), '★') {
                let fields = split_char(c::trim(&block), ' ');
                if fields.len() < 3 || (!named && fields.len() > 4) {
                    continue;
                }
                let room = if fields.len() > 3 {
                    fields[1].clone()
                } else {
                    String::new()
                };
                let teacher = fields[fields.len() - 2].clone();
                let weeks = fields[fields.len() - 1].clone();
                if !named && !weeks.contains('周') {
                    continue;
                }
                for (start, end, parity) in school_week_ranges(&weeks, false) {
                    let mut course = Course::new(
                        &fields[0], &room, &teacher, day, nodes.0, nodes.1, start, end,
                    );
                    course.course_type = parity;
                    output.push(course);
                }
            }
        }
    }
    output
}

/// parseNuaajc(:63-94): 唯一含已知列 th 的表头行, 列名重复/表头 merged
/// 整体拒绝; 数据行 merged 整体拒绝, 行内 th/嵌套表跳过该行。
fn parse_nuaajc(table: ElementRef<'_>) -> Vec<Course> {
    let table_rows = rows(table);
    let qualifying: Vec<usize> = table_rows
        .iter()
        .enumerate()
        .filter(|(_, row)| {
            ch::children(**row).iter().any(|child| {
                child.value().name() == "th" && NUAAJC_COLUMNS.contains(&ch::text(*child).as_str())
            })
        })
        .map(|(i, _)| i)
        .collect();
    let [header_index] = qualifying[..] else {
        return Vec::new();
    };
    let header = table_rows[header_index];
    let header_children = ch::children(header);
    if header_children.iter().any(|child| is_merged(*child)) {
        return Vec::new();
    }
    let mut columns: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for (index, cell) in header_children.into_iter().enumerate() {
        if cell.value().name() != "th" || ch::element_select_first(cell, "table").is_some() {
            continue;
        }
        let key = ch::text(cell);
        if NUAAJC_COLUMNS.contains(&key.as_str()) && columns.insert(key, index).is_some() {
            return Vec::new();
        }
    }
    if !["kcm", "week", "unit", "weekly"]
        .iter()
        .all(|k| columns.contains_key(*k))
    {
        return Vec::new();
    }
    let mut output = Vec::new();
    for row in table_rows.into_iter().skip(header_index + 1) {
        let row_cells = cells(row);
        if row_cells.iter().any(|td| is_merged(*td)) {
            return Vec::new();
        }
        if row_cells.len() != ch::children(row).len() {
            continue;
        }
        if row_cells
            .iter()
            .any(|td| ch::element_select_first(*td, "table").is_some())
        {
            continue;
        }
        let value = |key: &str| -> String {
            columns
                .get(key)
                .and_then(|&i| row_cells.get(i))
                .map(|td| c::trim(&ch::text(*td)).to_string())
                .unwrap_or_default()
        };
        let name = value("kcm");
        if name.is_empty() {
            continue;
        }
        let Some(day) = c::to_int(&value("week")).filter(|d| (1..=7).contains(d)) else {
            continue;
        };
        let Some(node) = c::to_int(&value("unit")) else {
            continue;
        };
        let length_text = value("lsjs");
        let length_text = if length_text.is_empty() {
            "1".to_string()
        } else {
            length_text
        };
        let Some(length) = c::to_int(&length_text) else {
            continue;
        };
        let Some(last) = explicit_schedule_end(node, length) else {
            continue;
        };
        for (start, end, parity) in school_week_ranges(&value("weekly"), false) {
            let mut course = Course::new(
                &name,
                &value("roomid"),
                &value("jsm"),
                day,
                node,
                last,
                start,
                end,
            );
            course.course_type = parity;
            output.push(course);
        }
    }
    output
}

/// parseQmu(:96-121): valign=top 格计行(空课行也计数), 命名 frame=box
/// 免 merged/奇偶词校验; 行内 <br> 字面切段, index-3 课名/index-1 地点/
/// index-2 教师, 节长 coerceAtMost(2), 周串 '.' 换 ','。
fn parse_qmu(table: ElementRef<'_>) -> Vec<Course> {
    let named = c::lowercase(&ch::attr(table, "frame")) == "box";
    let mut group = 0;
    let mut output = Vec::new();
    for row in rows(table) {
        let row_cells: Vec<ElementRef> = cells(row)
            .into_iter()
            .filter(|td| c::lowercase(&ch::attr(*td, "valign")) == "top")
            .collect();
        if row_cells.is_empty() {
            continue;
        }
        if !named && row_cells.iter().any(|td| is_merged(*td)) {
            return Vec::new();
        }
        group += 1;
        let Some(nodes) = explicit_schedule_pair(group) else {
            break;
        };
        for (day_index, cell) in row_cells.into_iter().take(7).enumerate() {
            if ch::element_select_first(cell, "table").is_some() {
                continue;
            }
            let lines: Vec<String> = split_trim_end(ch::inner_html(cell).split("<br>").collect())
                .iter()
                .map(|piece| ch::parse_text(piece))
                .collect();
            for index in 3..lines.len() {
                let Some(m) =
                    c::match_entire(r"([0-9.\-]+)周\s+([^ ]*)\s+([0-9]+)节", &lines[index])
                else {
                    continue;
                };
                if lines[index - 3].is_empty() {
                    continue;
                }
                if !named && !QMU_PARITY.contains(&m[2].as_str()) {
                    continue;
                }
                let Some(length) = c::to_int(&m[3]).map(|v| v.min(2)) else {
                    continue;
                };
                let Some(last) = explicit_schedule_end(nodes.0, length) else {
                    continue;
                };
                let parity = if m[2].contains('单') {
                    1
                } else if m[2].contains('双') {
                    2
                } else {
                    0
                };
                for (start, end, _) in school_week_ranges(&m[1].replace('.', ","), false) {
                    let mut course = Course::new(
                        &lines[index - 3],
                        &lines[index - 1],
                        &lines[index - 2],
                        day_index as i32 + 1,
                        nodes.0,
                        last,
                        start,
                        end,
                    );
                    course.course_type = parity;
                    output.push(course);
                }
            }
        }
    }
    output
}

/// parseJavtc(:123-149): 四对节次标签之一命中首格, a[title] 八字段,
/// 最近 table 祖先必须是本表; 命名表免字段前缀校验。
fn parse_javtc(table: ElementRef<'_>) -> Vec<Course> {
    let named = crate::html::cached(JAVTC_SELECTOR).matches(&table);
    let mut output = Vec::new();
    for row in rows(table).into_iter().skip(1) {
        let row_cells = cells(row);
        if !named && row_cells.iter().any(|td| is_merged(*td)) {
            return Vec::new();
        }
        if row_cells.len() < 8 {
            continue;
        }
        let first_text = ch::text(row_cells[0]);
        let Some(pair) = PAIR_LABELS
            .iter()
            .position(|label| first_text.contains(label))
        else {
            continue;
        };
        let pair = pair as i32;
        for day in 1..=7 {
            for link in ch::element_select(row_cells[day as usize], "a[title]") {
                let closest = ch::parents(link)
                    .into_iter()
                    .find(|p| p.value().name() == "table");
                if closest.map(|t| t.id()) != Some(table.id()) {
                    continue;
                }
                let fields: Vec<String> = split_char(&ch::attr(link, "title"), '\n')
                    .iter()
                    .map(|line| c::trim(line).to_string())
                    .collect();
                if fields.len() < 8 {
                    continue;
                }
                if !named
                    && !(fields[2].starts_with("课程名称：")
                        && fields[3].starts_with("授课教师：")
                        && fields[5].starts_with("上课周次：")
                        && fields[6].starts_with("开课地点："))
                {
                    continue;
                }
                let name = after_last(&fields[2], "课程名称：");
                if c::is_blank(&name) {
                    continue;
                }
                let teacher = after_last(&fields[3], "授课教师：");
                let room = after_last(&fields[6], "开课地点：");
                for (start, end, parity) in
                    school_week_ranges(&after_last(&fields[5], "上课周次："), false)
                {
                    let mut course = Course::new(
                        &name,
                        &room,
                        &teacher,
                        day,
                        pair * 2 + 1,
                        pair * 2 + 2,
                        start,
                        end,
                    );
                    course.course_type = parity;
                    output.push(course);
                }
            }
        }
    }
    output
}

/// parseHitsz(:151-160): 每个 tbody 独立成表供候选选择。Jsoup 逐个
/// appendChild 搬移(先搬的外层不再含后搬的内层), Rust 对位: 按文档序
/// 序列化当前 outerHtml 后立即 detach, 再整体重解析 layouts。
fn parse_hitsz(source: &str) -> Vec<Course> {
    let mut doc = Html::parse_document(source);
    let bodies: Vec<(ego_tree::NodeId, bool)> = ch::select(&doc, "tbody")
        .into_iter()
        .map(|body| {
            let named = has_class(body, "ivu-table-tbody")
                || ch::parents(body)
                    .iter()
                    .any(|p| has_class(*p, "ivu-table-tbody"));
            (body.id(), named)
        })
        .collect();
    let mut layouts = String::from("<div>");
    for (id, named) in bodies {
        let el = ElementRef::wrap(doc.tree.get(id).expect("tbody node")).expect("tbody element");
        layouts.push_str(if named {
            "<table class=\"ivu-table-tbody\">"
        } else {
            "<table>"
        });
        layouts.push_str(&el.html());
        layouts.push_str("</table>");
        doc.tree.get_mut(id).expect("tbody node").detach();
    }
    layouts.push_str("</div>");
    let layouts_doc = Html::parse_fragment(&layouts);
    course_table_candidates(
        layouts_doc.root_element(),
        Some("table.ivu-table-tbody"),
        hitsz_table,
    )
}

/// hitszTable(:162-197): 命名表/命名卡免严格形态校验; 理论课四字段
/// [教师] [周次][地点] 第N节, 实验课三字段 [节次][周次] [地点]。
fn hitsz_table(table: ElementRef<'_>) -> Vec<Course> {
    let mut output = Vec::new();
    let table_rows = rows(table);
    let named_body = has_class(table, "ivu-table-tbody");
    if !named_body
        && table_rows
            .iter()
            .any(|row| cells(*row).iter().any(|td| is_merged(*td)))
    {
        return Vec::new();
    }
    let bracket = c::java_regex(r"\[([^]]*)]");
    for row in table_rows {
        for (day, cell) in cells(row).into_iter().enumerate() {
            let day = day as i32;
            if !(1..=7).contains(&day) || ch::element_select_first(cell, "table").is_some() {
                continue;
            }
            for card in ch::element_select(cell, ".ivu-card-body, div") {
                let named_card = has_class(card, "ivu-card-body");
                if !named_card && !ch::children(card).is_empty() {
                    continue;
                }
                if ch::parents(card)
                    .iter()
                    .any(|p| has_class(*p, "ivu-card-body"))
                {
                    continue;
                }
                let fields = split_char(&ch::text(card), ' ');
                if fields.len() < 3 {
                    continue;
                }
                let lab = fields[0].starts_with("【实验】");
                let timing = &fields[fields.len() - 2];
                let bracket_values: Vec<String> = bracket
                    .captures_iter(timing)
                    .flatten()
                    .map(|caps| caps.get(1).map(|m| m.as_str()).unwrap_or("").to_string())
                    .collect();
                if bracket_values.len() < 2 {
                    continue;
                }
                let node_text = if lab {
                    bracket_values[0].clone()
                } else {
                    fields[fields.len() - 1].clone()
                };
                let week_text = if lab {
                    bracket_values[bracket_values.len() - 1].clone()
                } else {
                    bracket_values[0].clone()
                };
                if !named_body || !named_card {
                    if c::match_entire(r"\[[^\[\]]+]\[[^\[\]]*]", timing).is_none()
                        || !week_text.contains('周')
                        || !node_text.starts_with('第')
                        || !node_text.ends_with('节')
                    {
                        continue;
                    }
                    if lab
                        && (fields.len() != 3
                            || c::match_entire(r"\[([^]]*)]", &fields[fields.len() - 1]).is_none())
                    {
                        continue;
                    }
                    if !lab
                        && (fields.len() != 4
                            || c::match_entire(r"\[([^]]*)]", &fields[1]).is_none())
                    {
                        continue;
                    }
                }
                let node_raw = node_text.strip_prefix('第').unwrap_or(&node_text);
                let node_raw = node_raw.strip_suffix('节').unwrap_or(node_raw);
                let nodes: Vec<(i32, i32)> = school_node_ranges(node_raw)
                    .into_iter()
                    .filter(|(_, last)| *last <= EXPLICIT_SCHEDULE_RESOURCE_BOUND)
                    .collect();
                let room = if lab {
                    remove_surrounding(&fields[fields.len() - 1], "[", "]")
                } else {
                    bracket_values[bracket_values.len() - 1].clone()
                };
                let teacher = if lab {
                    String::new()
                } else {
                    fields
                        .get(fields.len() - 3)
                        .map(|f| remove_surrounding(f, "[", "]"))
                        .unwrap_or_default()
                };
                for (start, end, parity) in school_week_ranges(&week_text, false) {
                    for &(first, last) in &nodes {
                        let mut course =
                            Course::new(&fields[0], &room, &teacher, day, first, last, start, end);
                        course.course_type = parity;
                        output.push(course);
                    }
                }
            }
        }
    }
    output
}

/// 基类 confidence(:41)=0, matchedFeatures(:47)=空。
pub fn confidence(_source: &str) -> i32 {
    0
}

pub fn matched_features(_source: &str) -> Vec<String> {
    Vec::new()
}
