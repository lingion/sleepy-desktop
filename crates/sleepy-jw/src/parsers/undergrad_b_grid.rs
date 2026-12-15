//! JwUndergradBGridParser.kt(206 行, b356e2349)直译: sicnu/nuist/sit/sysu
//! 占位列 rowspan 网格族。共用 JwUndergradBHtmlParser companion
//! weeks/endNode/valid(undergrad_b pub(crate) 单点)。
//! sysu colspan 边界 + sundayFirst; sit 取末个 <body> 后文档。
//! confidence/matchedFeatures 继承 JwParser 基类 0/空。

use scraper::{ElementRef, Html};

use crate::course::Course;

use super::common as c;
use super::undergrad_b::{end_node, valid, weeks};
use sleepy_core::wakeup::compat::html as ch;

/// Kotlin substringAfter(delim, missingDelimiterValue): 未命中返回缺省。
fn after_or<'a>(s: &'a str, delim: char, missing: &'a str) -> &'a str {
    match s.find(delim) {
        Some(i) => &s[i + delim.len_utf8()..],
        None => missing,
    }
}

/// Kotlin substringBefore(delim): 未命中返回原串。
fn before<'a>(s: &'a str, delim: char) -> &'a str {
    match s.find(delim) {
        Some(i) => &s[..i],
        None => s,
    }
}

/// Kotlin substringAfter(delim): 未命中返回原串。
fn after<'a>(s: &'a str, delim: char) -> &'a str {
    after_or(s, delim, s)
}

fn split_re(pattern: &'static str, input: &str) -> Vec<String> {
    c::java_regex(pattern)
        .split(input)
        .filter_map(Result::ok)
        .map(str::to_string)
        .collect()
}

/// lines(raw)(:17): 字符串按 <br> 切分逐段 parse_text。
fn lines(raw: &str) -> Vec<String> {
    split_re(r"(?i)<br\s*/?>", raw)
        .iter()
        .map(|html| ch::parse_text(html))
        .collect()
}

fn td_children(row: ElementRef<'_>) -> Vec<ElementRef<'_>> {
    ch::children(row)
        .into_iter()
        .filter(|el| el.value().name() == "td")
        .collect()
}

fn rowspan(cell: ElementRef<'_>) -> Option<i32> {
    let raw = ch::attr(cell, "rowspan");
    let raw = if c::is_blank(&raw) {
        "1".to_string()
    } else {
        raw
    };
    c::to_int(&raw)
}

fn course_typed(
    name: &str,
    room: &str,
    teacher: &str,
    day: i32,
    node: i32,
    last_node: i32,
    first: i32,
    last: i32,
    parity: i32,
) -> Course {
    let mut course = Course::new(name, room, teacher, day, node, last_node, first, last);
    course.course_type = parity;
    course
}

/// generateCourseList(:8-14): 协议路由 + BHtml valid 出口过滤。
pub fn generate(source: &str, protocol: &str) -> Vec<Course> {
    let doc = Html::parse_document(source);
    let courses = match protocol {
        "sicnu" => sicnu(&doc),
        "nuist" => nuist(&doc),
        "sit" => sit(source),
        "sysu" => sysu(&doc),
        _ => Vec::new(),
    };
    courses.into_iter().filter(valid).collect()
}

/// sicnu(:19-78): colspan 分隔行不耗节次; width 列跳过; 分号分课,
/// 单行续课继承名与奇偶, ** 双周 * 单周。
fn sicnu(doc: &Html) -> Vec<Course> {
    let Some(table) = crate::html::select_first(doc, ".PintTableStyle") else {
        return Vec::new();
    };
    let mut occupied = [0i32; 7];
    let mut output = Vec::new();
    let mut node = 1i32;
    let bracket = c::java_regex(r"\[\d+]");
    for row in c::element_select(table, "tr") {
        let cells = td_children(row);
        // The school inserts period separators with colspan; they consume no node.
        if cells.iter().any(|cell| ch::has_attr(*cell, "colspan")) {
            continue;
        }
        let mut column = 0usize;
        for cell in cells {
            if ch::has_attr(cell, "width") {
                continue;
            }
            while column < 7 && occupied[column] >= node {
                column += 1;
            }
            if column >= 7 {
                break;
            }
            let Some(span) = rowspan(cell) else { break };
            let Some(last_node) = end_node(node, span) else {
                break;
            };
            let day = column as i32 + 1;
            occupied[column] = last_node;
            column += 1;
            let raw = c::element_select_first(cell, "span")
                .map(ch::inner_html)
                .unwrap_or_else(|| ch::inner_html(cell));
            let mut name = String::new();
            let mut parity = 0;
            for piece in raw.split(';') {
                let stripped = replace_all_regex(bracket, piece, "");
                let parts: Vec<String> = lines(&stripped)
                    .into_iter()
                    .skip_while(|line| c::is_blank(line))
                    .collect();
                if parts.is_empty() {
                    continue;
                }
                let teacher: String;
                let detail: String;
                match parts.len() {
                    1 => {
                        if c::is_blank(&name) || !parts[0].contains('[') {
                            continue;
                        }
                        teacher = before(&parts[0], '[').to_string();
                        detail = after(&parts[0], '[').to_string();
                    }
                    2 => {
                        name = parts[0].clone();
                        parity = star_parity_suffix(&name);
                        name = name.strip_suffix("**").map(str::to_string).unwrap_or(name);
                        name = name.strip_suffix('*').map(str::to_string).unwrap_or(name);
                        if !parts[1].contains('[') {
                            continue;
                        }
                        teacher = before(&parts[1], '[').to_string();
                        detail = after(&parts[1], '[').to_string();
                    }
                    _ => {
                        name = parts[0].clone();
                        parity = star_parity_suffix(&name);
                        name = name.strip_suffix("**").map(str::to_string).unwrap_or(name);
                        name = name.strip_suffix('*').map(str::to_string).unwrap_or(name);
                        teacher = parts[1].clone();
                        detail = parts[2].clone();
                    }
                }
                if !detail.contains('(') {
                    continue;
                }
                let room = before(&detail, '(').to_string();
                let week_text = before(before(after(&detail, '('), '周'), ')').to_string();
                for (first, last, _) in weeks(&week_text) {
                    output.push(course_typed(
                        &name, &room, &teacher, day, node, last_node, first, last, parity,
                    ));
                }
            }
        }
        node += 1;
    }
    output
}

fn star_parity_suffix(name: &str) -> i32 {
    if name.ends_with("**") {
        2
    } else if name.ends_with('*') {
        1
    } else {
        0
    }
}

fn replace_all_regex(re: &fancy_regex::Regex, input: &str, replacement: &str) -> String {
    let mut out = String::new();
    let mut last = 0usize;
    for m in re.find_iter(input).flatten() {
        out.push_str(&input[last..m.start()]);
        out.push_str(replacement);
        last = m.end();
    }
    out.push_str(&input[last..]);
    out
}

/// nuist(:80-123): 首行非星期前导列数; ～ 标签置 doubleRow; ◆/br 分课,
/// ◇ 分字段, {NNNN节} 打包节次, 元数据周次优先。
fn nuist(doc: &Html) -> Vec<Course> {
    let Some(table) = c::by_id(doc.root_element(), "TABLE1") else {
        return Vec::new();
    };
    let rows = c::element_select(table, "tr");
    let Some(first_row) = rows.first() else {
        return Vec::new();
    };
    let leading = c::element_select(*first_row, "td")
        .iter()
        .filter(|td| !c::trim(&c::text(**td)).starts_with("星期"))
        .count();
    let mut output = Vec::new();
    let mut double_row = false;
    let digit_span = c::java_regex(r"^\d.*\d$");
    let packed_re = c::java_regex(r"[0-9]{1,4}");
    let matches_entire = |re: &fancy_regex::Regex, s: &str| -> bool {
        re.captures(s).ok().flatten().is_some_and(|caps| {
            caps.get(0)
                .is_some_and(|m| m.start() == 0 && m.end() == s.len())
        })
    };
    let parenthesized = |value: &str| c::trim(before(after_or(value, '(', ""), ')')).to_string();
    for (row_index, row) in rows.iter().enumerate() {
        let row_index = row_index as i32;
        if row_index == 0 {
            continue;
        }
        for (column, cell) in c::element_select(*row, "td").iter().enumerate() {
            if column < leading {
                if c::text(*cell).chars().any(|ch| ch == '~' || ch == '～') {
                    double_row = true;
                }
                continue;
            }
            let day = column as i32 - leading as i32 + 1;
            for piece in split_re(r"(?i)◆|(?:<br\s*/?>)+", &ch::inner_html(*cell)) {
                let fields: Vec<String> = ch::parse_text(&piece)
                    .split('◇')
                    .map(|f| c::trim(f).to_string())
                    .collect();
                let name = fields.first().cloned().unwrap_or_default();
                if c::is_blank(&name) || fields.len() < 2 {
                    continue;
                }
                let field = |i: usize| fields.get(i).cloned().unwrap_or_default();
                let teacher = c::trim(before(&field(1), '(')).to_string();
                let first_weeks = parenthesized(&field(1));
                let metadata_weeks = if matches_entire(digit_span, &first_weeks) {
                    first_weeks
                } else {
                    parenthesized(&field(3))
                };
                let room = {
                    let primary = c::trim(after_or(&field(4), '}', "")).to_string();
                    if c::is_blank(&primary) {
                        c::trim(after_or(&field(2), '}', "")).to_string()
                    } else {
                        primary
                    }
                };
                for timing in fields.last().unwrap().split(',') {
                    if c::is_blank(timing) {
                        continue;
                    }
                    let encoded = before(after_or(timing, '{', ""), '}');
                    let encoded = encoded.strip_suffix('节').unwrap_or(encoded);
                    let packed = if matches_entire(packed_re, encoded) {
                        Some(encoded)
                    } else {
                        None
                    };
                    let digit = |ch: char| ch.to_digit(10).unwrap_or(0) as i32;
                    let nodes = match packed.map(str::len) {
                        Some(1) | Some(2) => {
                            let p = packed.unwrap();
                            (
                                digit(p.chars().next().unwrap()),
                                digit(p.chars().last().unwrap()),
                            )
                        }
                        Some(3) => {
                            let p = packed.unwrap();
                            let tail = c::to_int(&p[1..]).unwrap_or(0);
                            (digit(p.chars().next().unwrap()), tail)
                        }
                        Some(4) => {
                            let p = packed.unwrap();
                            (
                                c::to_int(&p[..2]).unwrap_or(0),
                                c::to_int(&p[2..]).unwrap_or(0),
                            )
                        }
                        _ => {
                            if double_row {
                                (row_index * 2 - 1, row_index * 2)
                            } else {
                                (row_index, row_index)
                            }
                        }
                    };
                    let raw_weeks = if matches_entire(digit_span, &metadata_weeks) {
                        metadata_weeks.clone()
                    } else {
                        before(timing, '{').to_string()
                    };
                    let parity = if timing.contains('单') {
                        1
                    } else if timing.contains('双') {
                        2
                    } else {
                        0
                    };
                    let week_ranges = weeks(&raw_weeks.replace('单', "").replace('双', ""));
                    for (first, last, _) in week_ranges {
                        output.push(course_typed(
                            &name, &room, &teacher, day, nodes.0, nodes.1, first, last, parity,
                        ));
                    }
                }
            }
        }
    }
    output
}

/// sit(:125-157): 末个 <body> 后文档 form 首表; 首列节次行号, rowspan 占位。
fn sit(source: &str) -> Vec<Course> {
    let tail = match source.rfind("<body>") {
        Some(i) => &source[i + "<body>".len()..],
        None => source,
    };
    let body = Html::parse_document(tail);
    let Some(form) = crate::html::select_first(&body, "form") else {
        return Vec::new();
    };
    let Some(table) = c::element_select_first(form, "table") else {
        return Vec::new();
    };
    let mut output = Vec::new();
    let mut occupied = [0i32; 7];
    for (row_index, row) in c::element_select(table, "tr").iter().enumerate() {
        if row_index < 2 {
            continue;
        }
        let cells = td_children(*row);
        let Some(node) = cells
            .first()
            .and_then(|cell| c::to_int(c::trim(&c::text(*cell))))
            .filter(|n| *n > 0)
        else {
            continue;
        };
        let mut column = 0usize;
        for cell in cells.iter().skip(1) {
            while column < 7 && occupied[column] >= node {
                column += 1;
            }
            if column >= 7 {
                break;
            }
            let day = column as i32 + 1;
            let Some(span) = rowspan(*cell) else { break };
            let Some(last_node) = end_node(node, span) else {
                break;
            };
            occupied[column] = last_node;
            column += 1;
            for entry in c::element_select(*cell, "[name=d1]") {
                let fields: Vec<String> = c::text(entry)
                    .split(' ')
                    .filter(|f| !c::is_blank(f))
                    .map(str::to_string)
                    .collect();
                if fields.len() < 5 {
                    continue;
                }
                let raw = &fields[1];
                let parity = if raw.contains("**") {
                    2
                } else if raw.contains('*') {
                    1
                } else {
                    0
                };
                let stripped = raw.replace('*', "");
                if !matches!(stripped.chars().next(), Some('第' | '(' | '（' | '[')) {
                    continue;
                }
                let dropped: String = stripped.chars().skip(1).collect();
                let week_text = dropped.strip_suffix('周').unwrap_or(&dropped);
                for (first, last, _) in weeks(week_text) {
                    output.push(course_typed(
                        &fields[0], &fields[2], &fields[4], day, node, last_node, first, last,
                        parity,
                    ));
                }
            }
        }
    }
    output
}

/// sysu(:159-205): 表头 colspan 宽度分组边界, 占位区间 Long 偏移,
/// sundayFirst 日序重排; 跨界/重叠/坏跨度中止本行。
fn sysu(doc: &Html) -> Vec<Course> {
    let tables = crate::html::select(doc, ".com-table.class-schedule-table2");
    if tables.len() < 2 {
        return Vec::new();
    }
    let Some(header_row) = c::element_select_first(tables[0], "tr") else {
        return Vec::new();
    };
    let headers = c::element_select(header_row, "th");
    if headers.is_empty() {
        return Vec::new();
    }
    let sunday = headers
        .iter()
        .position(|th| c::text(*th).contains("星期日"))
        .map(|p| p as i32)
        .unwrap_or(-1);
    let monday = headers
        .iter()
        .position(|th| c::text(*th).contains("星期一"))
        .map(|p| p as i32)
        .unwrap_or(-1);
    let sunday_first = sunday >= 0 && monday >= 0 && sunday < monday;
    let mut widths: Vec<i32> = Vec::new();
    for th in &headers {
        if c::trim(&ch::attr(*th, "class")) == "th2" {
            continue;
        }
        let raw = ch::attr(*th, "colspan");
        let raw = if c::is_blank(&raw) {
            "1".to_string()
        } else {
            raw
        };
        let Some(width) = c::to_int(&raw).filter(|n| *n > 0) else {
            return Vec::new();
        };
        widths.push(width);
    }
    if !(1..=7).contains(&widths.len()) {
        return Vec::new();
    }
    let mut boundaries: Vec<i64> = vec![0];
    for width in &widths {
        boundaries.push(boundaries.last().unwrap() + *width as i64);
    }
    struct Occupied {
        first: i64,
        last: i64,
        until_node: i32,
    }
    let mut occupied: Vec<Occupied> = Vec::new();
    let mut output = Vec::new();
    let Some(body) = c::element_select_first(tables[1], "tbody") else {
        return Vec::new();
    };
    let rows = c::element_select(body, "tr");
    if rows.is_empty() {
        return Vec::new();
    }
    for (row_index, row) in rows.iter().enumerate() {
        let node = row_index as i32 + 1;
        occupied.retain(|o| o.until_node >= node);
        let mut offset = 0i64;
        for cell in c::element_select(*row, "td") {
            let class = c::trim(&ch::attr(cell, "class")).to_string();
            if class == "td2-1" {
                continue;
            }
            loop {
                let Some(previous) = occupied
                    .iter()
                    .find(|o| offset >= o.first && offset < o.last)
                else {
                    break;
                };
                offset = previous.last;
            }
            let raw = ch::attr(cell, "colspan");
            let raw = if c::is_blank(&raw) {
                "1".to_string()
            } else {
                raw
            };
            let Some(colspan) = c::to_int(&raw).filter(|n| *n > 0) else {
                break;
            };
            let day_index =
                (0..widths.len()).find(|i| offset >= boundaries[*i] && offset < boundaries[*i + 1]);
            let last = offset + colspan as i64;
            let Some(day_index) = day_index else { break };
            if last > boundaries[day_index + 1]
                || occupied.iter().any(|o| offset < o.last && last > o.first)
            {
                break;
            }
            let Some(span) = rowspan(cell) else { break };
            let Some(last_node) = end_node(node, span) else {
                break;
            };
            occupied.push(Occupied {
                first: offset,
                last,
                until_node: last_node,
            });
            offset = last;
            if class == "11111" || c::is_blank(&c::text(cell)) {
                continue;
            }
            let parts: Vec<String> = c::element_select(cell, "span")
                .iter()
                .map(|span| c::trim(&c::text(*span)).replace('/', ""))
                .collect();
            if parts.len() < 4 {
                continue;
            }
            let name_pieces: Vec<&str> = parts[1].split(['(', ')']).collect();
            let Some(name) = name_pieces.get(2) else {
                continue;
            };
            let day = if sunday_first {
                if day_index == 0 {
                    7
                } else {
                    day_index as i32
                }
            } else {
                day_index as i32 + 1
            };
            let parity = if parts[0].contains("单周") {
                1
            } else if parts[0].contains("双周") {
                2
            } else {
                0
            };
            let raw_weeks = parts[0]
                .replace("每周", "")
                .replace("单周", "")
                .replace("双周", "");
            for (first, end, _) in weeks(&raw_weeks) {
                output.push(course_typed(
                    name, &parts[3], &parts[2], day, node, last_node, first, end, parity,
                ));
            }
        }
    }
    output
}

/// JwParser 基类默认: confidence 恒 0。
pub fn confidence(_source: &str) -> i32 {
    0
}

/// JwParser 基类默认: matchedFeatures 恒空。
pub fn matched_features(_source: &str) -> Vec<String> {
    Vec::new()
}
