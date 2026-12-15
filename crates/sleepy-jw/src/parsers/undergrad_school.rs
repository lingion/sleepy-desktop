//! JwUndergradSchoolParser.kt(199 行, b356e2349)直译: hniu/sustech/uic/
//! cityu/stu/nfu 六个声明协议。统一尾过滤(:16-20): name 非 blank、
//! day 1..7、节次 1..366 闭区间、周次 1..366 闭区间、type 0..2。
//! range(:27-33) 是本族私有坐标闸(节/周同用 366), 非 schoolWeekRanges。
//! confidence/matchedFeatures 继承基类 0/空。

use std::collections::HashMap;

use scraper::{ElementRef, Html};

use crate::bounds::{explicit_schedule_end, EXPLICIT_SCHEDULE_RESOURCE_BOUND as BOUND};
use crate::course::Course;
use crate::orgjson;

use super::common as c;
use sleepy_core::wakeup::compat::html as ch;

/// generateCourseList(:8-20): 协议分发 + 统一尾过滤。
pub fn generate(source: &str, protocol: &str) -> Vec<Course> {
    let raw = match protocol {
        "hniu" => hniu(source),
        "sustech" => sustech(source),
        "uic" => uic(source),
        "cityu" => cityu(source),
        "stu" => stu(source),
        "nfu" => nfu(source),
        _ => Vec::new(),
    };
    raw.into_iter()
        .filter(|it| {
            !c::is_blank(&it.name)
                && (1..=7).contains(&it.day)
                && (1..=BOUND).contains(&it.start_node)
                && (it.start_node..=BOUND).contains(&it.end_node)
                && (1..=366).contains(&it.start_week)
                && (it.start_week..=366).contains(&it.end_week)
                && (0..=2).contains(&it.course_type)
        })
        .collect()
}

/// lines(:24-25): html() 按 <br\s*/?>(忽略大小写) 切段,
/// 每段 Jsoup.parseBodyFragment().text().trim(); limit=0 剔尾空。
fn lines(el: ElementRef<'_>) -> Vec<String> {
    let html = ch::inner_html(el);
    let mut pieces: Vec<&str> = c::java_regex(r"(?i)<br\s*/?>")
        .split(&html)
        .filter_map(Result::ok)
        .collect();
    while pieces.last() == Some(&"") {
        pieces.pop();
    }
    pieces.iter().map(|piece| ch::parse_text(piece)).collect()
}

/// range(:27-33): matchEntire [0-9]+(?:\s*-\s*[0-9]+)?, split('-')
/// 首尾 trim toInt, start 1..366 且 end start..366。
fn range(value: &str) -> Option<(i32, i32)> {
    let trimmed = c::trim(value);
    c::match_entire(r"[0-9]+(?:\s*-\s*[0-9]+)?", trimmed)?;
    let parts: Vec<&str> = trimmed.split('-').collect();
    let start = c::to_int(c::trim(parts.first().copied().unwrap_or("")))?;
    let end = c::to_int(c::trim(parts.last().copied().unwrap_or("")))?;
    if (1..=366).contains(&start) && (start..=366).contains(&end) {
        Some((start, end))
    } else {
        None
    }
}

/// parity(:35-39)。
fn parity(value: &str) -> i32 {
    if value.contains('单') {
        1
    } else if value.contains('双') {
        2
    } else {
        0
    }
}

/// Kotlin substringBefore(char): 未命中返回原串。
fn before(s: &str, delim: char) -> String {
    s.split(delim).next().unwrap_or(s).to_string()
}

/// Kotlin substringAfter(char): 未命中返回原串(missingDelimiterValue = this)。
fn after(s: &str, delim: char) -> String {
    match s.find(delim) {
        Some(pos) => s[pos + delim.len_utf8()..].to_string(),
        None => s.to_string(),
    }
}

/// Kotlin substringAfterLast(char): 未命中返回原串。
fn after_last(s: &str, delim: char) -> String {
    match s.rfind(delim) {
        Some(pos) => s[pos + delim.len_utf8()..].to_string(),
        None => s.to_string(),
    }
}

/// source.split("<head>", "</head>")(字面双分隔符, limit=0 剔尾空)。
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

/// parseHniu(:41-65): [bordercolordark=#FFFFFF] 表首个 tbody 的 tr,
/// align=center 或 valign!=top 的格跳过, 其余格列即日;
/// [周次周][节次节] 行内配对, 课名/教师取首词, 房间取下一行否则本行末词。
fn hniu(source: &str) -> Vec<Course> {
    let doc = Html::parse_document(source);
    // Jsoup 接受未引号 #FFFFFF; scraper CSS 需引号(已知坑)。
    let Some(table) = ch::select_first(&doc, "[bordercolordark='#FFFFFF']") else {
        return Vec::new();
    };
    let Some(body) = ch::element_select_first(table, "tbody") else {
        return Vec::new();
    };
    let mut output = Vec::new();
    for row in ch::element_select(body, "tr") {
        let mut day = 0;
        for cell in ch::element_select(row, "td") {
            if ch::attr(cell, "align") == "center" || ch::attr(cell, "valign") != "top" {
                continue;
            }
            day += 1;
            let parts = lines(cell);
            for index in 1..parts.len() {
                let Some((_, groups, _, _)) =
                    c::regex_find(r"\[([^]]+)周]\[([^]]+)节]", &parts[index])
                else {
                    continue;
                };
                let Some(nodes) = range(&groups[2]) else {
                    continue;
                };
                let name = before(&parts[index - 1], ' ');
                let teacher = before(&parts[index], ' ');
                let next_room = parts.get(index + 1).filter(|it| !c::is_blank(it));
                let room = match next_room {
                    Some(room) => room.clone(),
                    None => after_last(&parts[index], ' '),
                };
                for week in groups[1].split(',') {
                    let Some(weeks) = range(week) else { continue };
                    output.push(Course::new(
                        &name, &room, &teacher, day, nodes.0, nodes.1, weeks.0, weeks.1,
                    ));
                }
            }
        }
    }
    output
}

/// parseSustech(:67-89): JSONArray 严格解析, KEY=xqN_jcM 取 N,
/// SKSJ 五段 [教师][班-备注][周次][地点][节次], bz 行跳过。
fn sustech(source: &str) -> Vec<Course> {
    let Some(root) = orgjson::strict_array(source) else {
        return Vec::new();
    };
    let mut output = Vec::new();
    for item in &root {
        let Some(map) = item.as_object() else {
            continue;
        };
        let key = c::opt_string(map, "KEY");
        if key == "bz" {
            continue;
        }
        let Some((_, groups, _, _)) = c::regex_find(r"xq(\d+)_jc\d+", &key) else {
            continue;
        };
        let Some(day) = c::to_int(&groups[1]) else {
            continue;
        };
        let text = c::opt_string(map, "SKSJ");
        let fields: Vec<String> = c::java_regex(r"\[(.*?)]")
            .captures_iter(&text)
            .flatten()
            .map(|caps| caps.get(1).map(|m| m.as_str()).unwrap_or("").to_string())
            .collect();
        if fields.len() != 5 {
            continue;
        }
        // Regex("[第节]").replace: 单字符类, 逐字符过滤等价。
        let node_text: String = fields[4]
            .chars()
            .filter(|ch_| *ch_ != '第' && *ch_ != '节')
            .collect();
        let Some(nodes) = range(&node_text) else {
            continue;
        };
        let note = if fields[1].contains('-') {
            after(&fields[1], '-')
        } else {
            String::new()
        };
        let week_text = fields[2].replace('周', "");
        for week in week_text.split(',') {
            // Regex("[单双]").replace: 单字符类, 逐字符过滤等价。
            let bare: String = week
                .chars()
                .filter(|ch_| *ch_ != '单' && *ch_ != '双')
                .collect();
            let Some(weeks) = range(&bare) else { continue };
            let mut course = Course::new(
                c::trim(&before(&text, '[')),
                &fields[3],
                &fields[0],
                day,
                nodes.0,
                nodes.1,
                weeks.0,
                weeks.1,
            );
            course.course_type = parity(week);
            course.note = note.clone();
            output.push(course);
        }
    }
    output
}

/// parseUic(:91-105): .tablestyle-2 教师映射(后写覆盖), mytimetable
/// 物理行号即节次(0 行跳过), 列号即日, 全学期 1-20。
fn uic(source: &str) -> Vec<Course> {
    let doc = Html::parse_document(source);
    let mut teachers: HashMap<String, String> = HashMap::new();
    if let Some(style) = ch::select_first(&doc, ".tablestyle-2") {
        for row in ch::element_select(style, "tbody tr") {
            let row_cells = ch::element_select(row, "td");
            if row_cells.len() >= 4 {
                teachers.insert(
                    c::trim(&ch::text(row_cells[2])).to_string(),
                    c::trim(&ch::text(row_cells[3])).to_string(),
                );
            }
        }
    }
    let Some(grid) = c::by_id(doc.root_element(), "mytimetable") else {
        return Vec::new();
    };
    let mut output = Vec::new();
    for (node, row) in ch::element_select(grid, "tr").into_iter().enumerate() {
        let node = node as i32;
        if node == 0 {
            continue;
        }
        for (column, cell) in ch::element_select(row, "td").into_iter().enumerate() {
            let parts = lines(cell);
            if c::is_blank(&ch::text(cell)) || parts.len() < 2 {
                continue;
            }
            let teacher = teachers.get(&parts[0]).cloned().unwrap_or_default();
            output.push(Course::new(
                &parts[0],
                &parts[1],
                &teacher,
                column as i32 + 1,
                node,
                node,
                1,
                20,
            ));
        }
    }
    output
}

/// parseCityu(:107-134): .ctt-matrix 行号即节次, 7 列占位数组,
/// rowspan 占列(越界 span 占满 366), 三行卡 代码/课名/地点。
fn cityu(source: &str) -> Vec<Course> {
    let doc = Html::parse_document(source);
    let Some(matrix) = ch::select_first(&doc, ".ctt-matrix") else {
        return Vec::new();
    };
    let mut occupied = [0i32; 7];
    let mut output = Vec::new();
    for (node, row) in ch::element_select(matrix, "tr").into_iter().enumerate() {
        let node = node as i32;
        if !(1..=BOUND).contains(&node) {
            continue;
        }
        let mut column = 0usize;
        for cell in ch::element_select(row, "td") {
            if c::lowercase(&ch::attr(cell, "class")) == "ctt-matrix-td-time" {
                continue;
            }
            while column < occupied.len() && occupied[column] >= node {
                column += 1;
            }
            if column >= occupied.len() {
                break;
            }
            let span = c::to_int(&ch::attr(cell, "rowspan"))
                .map(|v| v.max(1))
                .unwrap_or(1);
            let last = explicit_schedule_end(node, span);
            // 越界 span 仍占满其列的全部支持行。
            occupied[column] = last.unwrap_or(BOUND);
            let Some(last) = last else {
                column += 1;
                continue;
            };
            let parts = lines(cell);
            if !c::is_blank(&ch::text(cell)) && parts.len() >= 3 {
                output.push(Course::new(
                    &parts[1],
                    &parts[2],
                    "",
                    column as i32 + 1,
                    node,
                    last,
                    1,
                    20,
                ));
                column += 1;
            }
        }
    }
    output
}

/// parseStu(:136-177): DataGrid1 学期分片, 表头/页脚行跳过,
/// 第 6 列周次闸, 第 7 列起周日字母码(A=11..Z=36, 列 6=周日),
/// 字母/数字节次去重排序后相邻合并, 学分 toFloat 有限非负否则 0。
fn stu(source: &str) -> Vec<Course> {
    for fragment in split_head(source) {
        let mut output = Vec::new();
        let doc = Html::parse_document(&fragment);
        let Some(grid) = c::by_id(doc.root_element(), "DataGrid1") else {
            continue;
        };
        for row in ch::element_select(grid, "tr") {
            let class_name = ch::attr(row, "class");
            if class_name == "DGHeaderStyle" || class_name == "DGFooterStyle" {
                continue;
            }
            let row_cells = ch::element_select(row, "td");
            if row_cells.len() < 7 {
                continue;
            }
            let Some(weeks) = range(&ch::text(row_cells[5])) else {
                continue;
            };
            for column in 6..row_cells.len() {
                let raw = c::trim(&ch::text(row_cells[column])).to_string();
                let nodes_text = raw.replace('单', "").replace('双', "");
                if nodes_text.is_empty() || (raw.contains('单') && raw.contains('双')) {
                    continue;
                }
                // node(:149): Char.isLetter → value-'6', 否则 value-'0'。
                let node = |value: char| -> i32 {
                    if value.is_alphabetic() {
                        value as i32 - '6' as i32
                    } else {
                        value as i32 - '0' as i32
                    }
                };
                let advertised: Vec<i32> = if nodes_text.contains('-') {
                    if c::match_entire(r"[0-9A-Z]-[0-9A-Z]", &nodes_text).is_none() {
                        continue;
                    }
                    let start = node(nodes_text.chars().next().unwrap());
                    let end = node(nodes_text.chars().last().unwrap());
                    if !(1..=BOUND).contains(&start) || !(start..=BOUND).contains(&end) {
                        continue;
                    }
                    (start..=end).collect()
                } else {
                    if c::match_entire(r"[0-9A-Z]+", &nodes_text).is_none() {
                        continue;
                    }
                    let values: Vec<i32> = nodes_text.chars().map(node).collect();
                    if !values.iter().all(|v| (1..=BOUND).contains(v)) {
                        continue;
                    }
                    values
                };
                let mut sorted = advertised;
                sorted.sort();
                sorted.dedup();
                let mut runs: Vec<(i32, i32)> = Vec::new();
                for section in sorted {
                    if let Some(&(first, last)) = runs.last() {
                        if section == last + 1 {
                            let idx = runs.len() - 1;
                            runs[idx] = (first, section);
                            continue;
                        }
                    }
                    runs.push((section, section));
                }
                let credit = c::to_float(c::trim(&ch::text(row_cells[2])))
                    .filter(|v| v.is_finite() && *v >= 0.0)
                    .unwrap_or(0.0);
                let day = if column == 6 { 7 } else { column as i32 - 6 };
                for (first, last) in runs {
                    let mut course = Course::new(
                        c::trim(&after(&ch::text(row_cells[1]), ']')),
                        c::trim(&ch::text(row_cells[4])),
                        c::trim(&ch::text(row_cells[3])),
                        day,
                        first,
                        last,
                        weeks.0,
                        weeks.1,
                    );
                    course.course_type = parity(&raw);
                    course.credit = credit;
                    output.push(course);
                }
            }
        }
        if !output.is_empty() {
            return output;
        }
    }
    Vec::new()
}

/// parseNfu(:179-198): tr.ui-widget-content ≥10 span, 列 3..9 即日 1..7,
/// '/' 多安排, 三/四空格字段 周次 节次 教师 [地点], 尾缀 单周/双周 剥除。
fn nfu(source: &str) -> Vec<Course> {
    let doc = Html::parse_document(source);
    let mut output = Vec::new();
    for row in ch::select(&doc, "tr.ui-widget-content") {
        let spans = ch::element_select(row, "span");
        if spans.len() < 10 {
            continue;
        }
        for column in 3..=9usize {
            for raw in ch::text(spans[column]).replace("/ ", "/").split('/') {
                // Kotlin split(' '): 剔除尾部空串, 保留中间空串。
                let cleaned = raw.replace(" 单周", "").replace(" 双周", "");
                let mut split: Vec<&str> = cleaned.split(' ').collect();
                while split.last() == Some(&"") {
                    split.pop();
                }
                let parts: Vec<String> = split.into_iter().map(str::to_string).collect();
                if !(3..=4).contains(&parts.len()) || (raw.contains('单') && raw.contains('双')) {
                    continue;
                }
                let week_text = parts[0].strip_prefix('第').unwrap_or(&parts[0]);
                let week_text = week_text.strip_suffix('周').unwrap_or(week_text);
                let Some(weeks) = range(week_text) else {
                    continue;
                };
                let node_text = parts[1].strip_prefix('第').unwrap_or(&parts[1]);
                let node_text = node_text.strip_suffix('节').unwrap_or(node_text);
                let Some(nodes) = range(node_text) else {
                    continue;
                };
                let room = parts.get(3).map(String::as_str).unwrap_or("");
                let mut course = Course::new(
                    &ch::text(spans[0]),
                    room,
                    &parts[2],
                    column as i32 - 2,
                    nodes.0,
                    nodes.1,
                    weeks.0,
                    weeks.1,
                );
                course.course_type = parity(raw);
                output.push(course);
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
