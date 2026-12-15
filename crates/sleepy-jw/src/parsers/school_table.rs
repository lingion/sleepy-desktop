//! JwSchoolTableParser.kt(217 行, b356e2349)直译: hbut/hnjm/lz/nau/nju/cqupt
//! 六个声明协议。统一尾过滤(:14-16)在 SchoolGrid 之上多一条 type in 0..2。
//! confidence/matchedFeatures 继承基类 0/空。hnjmPeriods 为 companion 私有表。

use std::collections::HashMap;

use scraper::{ElementRef, Html};

use crate::bounds::EXPLICIT_SCHEDULE_RESOURCE_BOUND;
use crate::course::Course;
use crate::week_ranges::{school_node_ranges, school_week_ranges};

use super::common as c;
use sleepy_core::wakeup::compat::html as ch;

/// companion hnjmPeriods(:214-215)。
const HNJM_PERIODS: [(&str, &str); 10] = [
    ("08:10", "08:55"),
    ("09:05", "09:50"),
    ("10:15", "11:00"),
    ("11:10", "11:55"),
    ("14:40", "15:25"),
    ("15:35", "16:20"),
    ("16:40", "17:25"),
    ("17:35", "18:20"),
    ("19:00", "19:45"),
    ("19:55", "20:40"),
];

/// generateCourseList(:6-16): 协议分发 + 统一尾过滤。
pub fn generate(source: &str, protocol: &str) -> Vec<Course> {
    let raw = match protocol {
        "hbut" => hbut(source),
        "hnjm" => hnjm(source),
        "lz" => lz(source),
        "nau" => nau(source),
        "nju" => nju(source),
        "cqupt" => cqupt(source),
        _ => Vec::new(),
    };
    raw.into_iter()
        .filter(|it| {
            !c::is_blank(&it.name)
                && (1..=7).contains(&it.day)
                && it.start_node >= 1
                && it.end_node >= it.start_node
                && (1..=366).contains(&it.start_week)
                && (it.start_week..=366).contains(&it.end_week)
                && (0..=2).contains(&it.course_type)
                && (it.start_week..=it.end_week)
                    .any(|week| it.course_type == 0 || week % 2 == it.course_type % 2)
        })
        .collect()
}

/// Kotlin String.split(Regex)(limit=0): 尾部空串剔除。
fn split_re(pattern: &'static str, input: &str) -> Vec<String> {
    let mut out: Vec<String> = c::java_regex(pattern)
        .split(input)
        .filter_map(Result::ok)
        .map(str::to_string)
        .collect();
    while out.last().map(String::is_empty).unwrap_or(false) {
        out.pop();
    }
    out
}

/// lines(:206): html 按 <br> 切段, 每段 Jsoup.parse().text().trim()。
fn lines(html: &str) -> Vec<String> {
    split_re(r"(?i)<br\s*/?>", html)
        .iter()
        .map(|piece| ch::parse_text(piece))
        .collect()
}

/// day(:207-211): 星期/周 前缀取字, 否则整串单字; 天 归 日。
fn day(value: &str) -> i32 {
    let token = match c::regex_find(r"(?:星期|周)([一二三四五六日天])", value) {
        Some((_, groups, _, _)) => groups[1].clone(),
        None => {
            let trimmed = c::trim(value);
            let mut chars = trimmed.chars();
            let single = chars.next();
            if trimmed.encode_utf16().count() == 1 {
                match single {
                    Some(ch_) if "一二三四五六日天".contains(ch_) => ch_.to_string(),
                    _ => return 0,
                }
            } else {
                return 0;
            }
        }
    };
    let normalized = token.replace('天', "日");
    "一二三四五六日"
        .chars()
        .position(|ch_| normalized.starts_with(ch_))
        .map(|p| p as i32 + 1)
        .unwrap_or(0)
}

/// Kotlin substringAfter(delim, missing): 未命中返回 missing。
fn after<'a>(s: &'a str, delim: &str, missing: &'a str) -> &'a str {
    match s.find(delim) {
        Some(i) => &s[i + delim.len()..],
        None => missing,
    }
}

/// Kotlin substringBefore(delim): 未命中返回原串。
fn before<'a>(s: &'a str, delim: &str) -> &'a str {
    match s.find(delim) {
        Some(i) => &s[..i],
        None => s,
    }
}

/// Kotlin substringBeforeLast(delim): 未命中返回原串。
fn before_last<'a>(s: &'a str, delim: char) -> &'a str {
    match s.rfind(delim) {
        Some(i) => &s[..i],
        None => s,
    }
}

/// Kotlin substringAfterLast(delim): 未命中返回原串。
fn after_last<'a>(s: &'a str, delim: char) -> &'a str {
    match s.rfind(delim) {
        Some(i) => &s[i + delim.len_utf8()..],
        None => s,
    }
}

/// hbut(:18-51): 网格表双 br 分课 + weekSchedule 日区间/节次/周次表。
fn hbut(source: &str) -> Vec<Course> {
    let doc = Html::parse_document(source);
    let mut output = Vec::new();
    if let Some(table) = ch::select_first(&doc, ".table-Schedule table") {
        for (row_index, row) in ch::element_select(table, "tr").into_iter().enumerate() {
            if row_index == 0 {
                continue;
            }
            for (day_index, cell) in ch::element_select(row, "td").into_iter().enumerate() {
                for part in split_re(r"(?i)<br\s*/?>\s*<br\s*/?>", &ch::inner_html(cell)) {
                    let fields: Vec<String> =
                        lines(&part).into_iter().filter(|l| !l.is_empty()).collect();
                    if fields.len() < 2 {
                        continue;
                    }
                    let last = split_re(r"\s+", &fields[fields.len() - 1]);
                    let weeks: Vec<&String> = last
                        .iter()
                        .filter(|t| t.starts_with('第') && t.ends_with('周'))
                        .collect();
                    let room = last
                        .iter()
                        .find(|t| !t.starts_with('第') || !t.ends_with('周'))
                        .cloned()
                        .unwrap_or_default();
                    for week in weeks {
                        for (start, end, parity) in school_week_ranges(week, true) {
                            let mut course = Course::new(
                                &fields[0],
                                &room,
                                if fields.len() > 2 { &fields[1] } else { "" },
                                day_index as i32 + 1,
                                (row_index as i32 - 1) * 2 + 1,
                                (row_index as i32 - 1) * 2 + 2,
                                start,
                                end,
                            );
                            course.course_type = parity;
                            output.push(course);
                        }
                    }
                }
            }
        }
    }
    if let Some(week_schedule) = c::by_id(doc.root_element(), "weekSchedule") {
        for row in ch::element_select(week_schedule, "tr") {
            let cells = ch::element_select(row, "td");
            if cells.len() < 5 {
                continue;
            }
            let cell_text = |i: usize| c::trim(&ch::text(cells[i])).to_string();
            let day_range: Vec<String> = cell_text(2)
                .split(['~', '～'])
                .map(str::to_string)
                .collect();
            if !(1..=2).contains(&day_range.len())
                || day_range.iter().any(|d| {
                    c::match_entire(r"(?:星期|周)[一二三四五六日天]", c::trim(d)).is_none()
                })
            {
                continue;
            }
            let first_day = day(&day_range[0]);
            let last_day = day(&day_range[day_range.len() - 1]);
            if !(1..=7).contains(&first_day) || !(first_day..=7).contains(&last_day) {
                continue;
            }
            let nodes_text = cell_text(3);
            let nodes_text = nodes_text.strip_prefix('第').unwrap_or(&nodes_text);
            let nodes_text = nodes_text.strip_suffix('节').unwrap_or(nodes_text);
            let nodes_text = nodes_text.replace('~', "-").replace('～', "-");
            let nodes = school_node_ranges(&nodes_text);
            let weeks_text = cell_text(1).replace('~', "-").replace('～', "-");
            let weeks = school_week_ranges(&weeks_text, true);
            let name = c::trim(before_last(&ch::text(cells[0]), ',')).to_string();
            let room = c::trim(after(&ch::text(cells[4]), "地点:", "")).to_string();
            for weekday in first_day..=last_day {
                for &(first, last) in &nodes {
                    for &(start, end, parity) in &weeks {
                        let mut course =
                            Course::new(&name, &room, "", weekday, first, last, start, end);
                        course.course_type = parity;
                        output.push(course);
                    }
                }
            }
        }
    }
    output
}

/// hnjm(:53-84): .Sub-kcbt 日标题(nextElementSibling 为 br 跳过),
/// 表序消费, 完整校钟才带双端时刻。
fn hnjm(source: &str) -> Vec<Course> {
    let doc = Html::parse_document(source);
    let tables = ch::select(&doc, "table");
    let mut output = Vec::new();
    let mut table_index = 0usize;
    for header in ch::select(&doc, ".Sub-kcbt") {
        // Jsoup nextElementSibling: 跳过文本节点取下一元素兄弟。
        let next_element = header.next_siblings().filter_map(ElementRef::wrap).next();
        if next_element
            .map(|el| el.value().name() == "br")
            .unwrap_or(false)
        {
            continue;
        }
        let weekday = day(&ch::text(header));
        let Some(&table) = tables.get(table_index) else {
            continue;
        };
        table_index += 1;
        if !(1..=7).contains(&weekday) {
            continue;
        }
        for row in ch::element_select(table, "tr") {
            let cells = ch::element_select(row, "td");
            if cells.len() < 3 {
                continue;
            }
            let nodes_raw = ch::text(cells[0]);
            let nodes_text = c::trim(&nodes_raw);
            let nodes_text = nodes_text.strip_suffix('节').unwrap_or(nodes_text);
            let nodes = school_node_ranges(nodes_text);
            if nodes
                .iter()
                .any(|&(_, last)| last > EXPLICIT_SCHEDULE_RESOURCE_BOUND)
            {
                continue;
            }
            let raw = ch::text(cells[1]);
            let Some((_, week_groups, week_start, _)) =
                c::regex_find(r"([0-9]+(?:-[0-9]+)?)周", &raw)
            else {
                continue;
            };
            let name = c::trim(&raw[..week_start]).to_string();
            let room = c::regex_find(r"[（(]([图0-9][0-9]{1,3})[）)]", &raw)
                .map(|(_, g, _, _)| g[1].clone())
                .or_else(|| {
                    c::regex_find(r"；([^】]+)】", &raw)
                        .map(|(_, g, _, _)| c::trim(&g[1]).to_string())
                })
                .unwrap_or_default();
            for &(first, last) in &nodes {
                let clocks: Vec<Option<(&str, &str)>> = (first..=last)
                    .map(|n| HNJM_PERIODS.get((n - 1) as usize).copied())
                    .collect();
                let complete = clocks.iter().all(Option::is_some);
                for (start, end, parity) in school_week_ranges(&week_groups[1], false) {
                    let mut course = Course::new(
                        &name,
                        &room,
                        c::trim(&ch::text(cells[2])),
                        weekday,
                        first,
                        last,
                        start,
                        end,
                    );
                    course.course_type = parity;
                    if complete {
                        course.start_time = clocks
                            .first()
                            .copied()
                            .flatten()
                            .map(|p| p.0)
                            .unwrap_or("")
                            .to_string();
                        course.end_time = clocks
                            .last()
                            .copied()
                            .flatten()
                            .map(|p| p.1)
                            .unwrap_or("")
                            .to_string();
                    }
                    output.push(course);
                }
            }
        }
    }
    output
}

/// lz(:86-109): TableLCRoomOccupy .PuTongCell 双形态(jieci id 卡片 / 行内节次)。
fn lz(source: &str) -> Vec<Course> {
    let doc = Html::parse_document(source);
    let Some(table) = c::by_id(doc.root_element(), "TableLCRoomOccupy") else {
        return Vec::new();
    };
    let mut output = Vec::new();
    for row in ch::element_select(table, "tr") {
        for (day_index, cell) in ch::element_select(row, ".PuTongCell")
            .into_iter()
            .enumerate()
        {
            let day = day_index as i32 + 1;
            let node = c::match_entire(r"jieci([0-9]+)day.*", &ch::id(cell))
                .and_then(|g| c::to_int(&g[1]));
            if let Some(node) = node {
                for card in ch::element_select(cell, "div") {
                    if ch::children(card)
                        .iter()
                        .any(|child| child.value().name() == "div")
                    {
                        continue;
                    }
                    let fields = lines(&ch::inner_html(card));
                    if fields.len() < 5 {
                        continue;
                    }
                    let room =
                        c::trim(before(after(&fields[2], "教室:", ""), "(教室人数")).to_string();
                    let raw = c::java_regex(r"\[([单双])(?:周)?]")
                        .replace_all(after(&fields[4], "周次:", ""), "($1)")
                        .to_string();
                    for (start, end, parity) in school_week_ranges(&raw, false) {
                        let mut course =
                            Course::new(&fields[0], &room, &fields[1], day, node, node, start, end);
                        course.course_type = parity;
                        output.push(course);
                    }
                }
            } else {
                let fields = lines(&ch::inner_html(cell));
                if fields.len() < 4 {
                    continue;
                }
                let Some(timing) = c::match_entire(r"([^\[]+)\[([0-9,，\-]+)节]", &fields[3])
                else {
                    continue;
                };
                let raw_weeks = timing[1].replace(",单周", "(单)").replace(",双周", "(双)");
                for &(first, last) in &school_node_ranges(&timing[2]) {
                    for (start, end, parity) in school_week_ranges(&raw_weeks, false) {
                        let mut course = Course::new(
                            &fields[0], &fields[2], &fields[1], day, first, last, start, end,
                        );
                        course.course_type = parity;
                        output.push(course);
                    }
                }
            }
        }
    }
    output
}

/// nau(:111-137): #content 动态表头四列定位 + 多地点拆分。
fn nau(source: &str) -> Vec<Course> {
    let doc = Html::parse_document(source);
    let Some(content) = c::by_id(doc.root_element(), "content") else {
        return Vec::new();
    };
    let rows = ch::element_select(content, "tr");
    let Some(&first_row) = rows.first() else {
        return Vec::new();
    };
    let headers: Vec<String> = ch::element_select(first_row, "th")
        .iter()
        .map(|&th| c::trim(&ch::text(th)).to_string())
        .collect();
    let column = |text: &str| -> i32 {
        headers
            .iter()
            .position(|h| h.contains(text))
            .map(|i| i as i32)
            .unwrap_or(-1)
    };
    let name_column = column("课程名称");
    let timing_column = column("上课时间及地点");
    let credit_column = column("学分");
    let teacher_column = column("任课教师");
    if [name_column, timing_column, credit_column, teacher_column]
        .iter()
        .any(|&c_| c_ < 0)
    {
        return Vec::new();
    }
    let max_column = [name_column, timing_column, credit_column, teacher_column]
        .into_iter()
        .max()
        .unwrap() as usize;
    let mut output = Vec::new();
    for row in rows.iter().skip(1) {
        let cells = ch::element_select(*row, "td");
        if cells.len() < 8 || cells.len() <= max_column {
            continue;
        }
        let credit = c::to_float(&ch::text(cells[credit_column as usize]))
            .filter(|v| v.is_finite() && *v >= 0.0)
            .unwrap_or(0.0);
        for part in ch::text(cells[timing_column as usize])
            .split("上课地点：")
            .skip(1)
        {
            let fields: Vec<&str> = part.splitn(2, "上课时间：").collect();
            if fields.len() != 2 {
                continue;
            }
            let Some(m) = c::match_entire(
                r"(\S+)\s+\S+\s+([1-7])\s+\S+\s+([0-9,，\-]+)节",
                c::trim(fields[1]),
            ) else {
                continue;
            };
            let raw_weeks = c::java_regex(r"之([单双])周")
                .replace_all(&m[1], "($1)")
                .to_string();
            let day = c::to_int(&m[2]).unwrap_or(0);
            for &(first, last) in &school_node_ranges(&m[3]) {
                for (start, end, parity) in school_week_ranges(&raw_weeks, false) {
                    let mut course = Course::new(
                        c::trim(&ch::text(cells[name_column as usize])),
                        c::trim(fields[0]),
                        c::trim(&ch::text(cells[teacher_column as usize])),
                        day,
                        first,
                        last,
                        start,
                        end,
                    );
                    course.course_type = parity;
                    course.credit = credit;
                    output.push(course);
                }
            }
        }
    }
    output
}

/// nju(:139-175): #kcb_container 两遍(节次钟表 → 卡片), jxbmc 字段映射保留。
fn nju(source: &str) -> Vec<Course> {
    let doc = Html::parse_document(source);
    let rows: Vec<ElementRef<'_>> = ch::select(&doc, "#kcb_container .wut_table tbody tr")
        .into_iter()
        .skip(1)
        .collect();
    let mut periods: HashMap<i32, (String, String)> = HashMap::new();
    for &row in &rows {
        let Some(label) = ch::element_select_first(row, "td.mtt_bgcolor_grey[data-unit]") else {
            continue;
        };
        let Some(node) = c::to_int(&ch::attr(label, "data-unit")) else {
            continue;
        };
        let Some((_, m, _, _)) = c::regex_find(
            r"\(([0-9]{2}:[0-9]{2})~([0-9]{2}:[0-9]{2})\)",
            &ch::text(label),
        ) else {
            continue;
        };
        if Course::is_valid_time_range(&m[1], &m[2]) {
            periods.insert(node, (m[1].clone(), m[2].clone()));
        }
    }
    let mut output = Vec::new();
    for &row in &rows {
        let Some(label) = ch::element_select_first(row, "td.mtt_bgcolor_grey[data-unit]") else {
            continue;
        };
        let Some(node) = c::to_int(&ch::attr(label, "data-unit")) else {
            continue;
        };
        for card in ch::element_select(row, "td[data-role=item] .mtt_arrange_item") {
            let label_text = ch::element_select_first(card, ".mtt_item_kcmc")
                .map(|el| {
                    c::trim(&c::java_regex(r"^\S+\s+").replace_all(&ch::text(el), "")).to_string()
                })
                .unwrap_or_default();
            let name = c::match_entire(r"^(.+?)(?:\s+[0-9]+班|[（(][0-9]+班[）)])$", &label_text)
                .map(|g| c::trim(&g[1]).to_string())
                .unwrap_or_else(|| label_text.clone());
            let text = ch::element_select_first(card, ".mtt_item_sksj")
                .map(ch::text)
                .unwrap_or_default();
            let Some((day_token, _, _, _)) = c::regex_find(r"周[一二三四五六日天]", &text)
            else {
                continue;
            };
            let weekday = day(&day_token);
            let node_match = c::regex_find(r"(?:第)?([0-9,，\-]+)节", &text);
            let nodes: Vec<(i32, i32)> = match &node_match {
                None => vec![(node, node)],
                Some((_, g, _, _)) => school_node_ranges(&g[1]),
            };
            let mut weeks_text = c::java_regex(r"周[一二三四五六日天]")
                .replace_all(&text, "")
                .to_string();
            if let Some((whole, _, _, _)) = &node_match {
                weeks_text = weeks_text.replace(whole.as_str(), "");
            }
            let weeks_text = c::trim(&weeks_text).to_string();
            for &(first, last) in &nodes {
                for (start, end, parity) in school_week_ranges(&weeks_text, false) {
                    let start_time = periods.get(&first).map(|p| p.0.clone()).unwrap_or_default();
                    let end_time = periods.get(&last).map(|p| p.1.clone()).unwrap_or_default();
                    let valid_time = Course::is_valid_time_range(&start_time, &end_time);
                    let room = ch::element_select_first(card, ".mtt_item_room")
                        .map(|el| c::trim(&ch::text(el)).to_string())
                        .unwrap_or_default();
                    let teacher = ch::element_select_first(card, ".mtt_item_jxbmc")
                        .map(|el| c::trim(&ch::text(el)).to_string())
                        .unwrap_or_default();
                    let mut course =
                        Course::new(&name, &room, &teacher, weekday, first, last, start, end);
                    course.course_type = parity;
                    if valid_time {
                        course.start_time = start_time;
                        course.end_time = end_time;
                    }
                    output.push(course);
                }
            }
        }
    }
    output
}

/// cqupt(:177-204): stuPanel 居中行, zc 位图 1..366 只含 01,
/// 1+ 连续段为周区间, N节连上 缺省 2, 溢出拒绝。
fn cqupt(source: &str) -> Vec<Course> {
    let doc = Html::parse_document(source);
    let Some(panel) = c::by_id(doc.root_element(), "stuPanel") else {
        return Vec::new();
    };
    // Jsoup 接受未引号 text-align:center; scraper CSS 需引号(已知坑)。
    let rows = ch::element_select(panel, "tr[style='text-align:center']");
    let starts: HashMap<usize, i32> =
        HashMap::from([(0, 1), (1, 3), (3, 5), (4, 7), (6, 9), (7, 11)]);
    let mut output = Vec::new();
    for (index, row) in rows.into_iter().enumerate() {
        let Some(&node) = starts.get(&index) else {
            continue;
        };
        for (weekday, cell) in ch::element_select(row, "td").into_iter().enumerate() {
            let weekday = weekday as i32;
            if !(1..=7).contains(&weekday) {
                continue;
            }
            for card in ch::element_select(cell, "div[zc]") {
                let mask = ch::attr(card, "zc");
                if !(1..=366).contains(&mask.encode_utf16().count())
                    || mask.chars().any(|ch_| ch_ != '0' && ch_ != '1')
                {
                    continue;
                }
                let weeks: Vec<(i32, i32, i32)> = c::java_regex("1+")
                    .find_iter(&mask)
                    .filter_map(Result::ok)
                    .map(|m| (m.start() as i32 + 1, m.end() as i32, 0))
                    .collect();
                let fields: Vec<String> = split_re(r"(<[^>]+>)+", &ch::inner_html(card))
                    .iter()
                    .map(|piece| ch::parse_text(piece))
                    .filter(|f| !c::is_blank(f))
                    .collect();
                if fields.len() < 2 {
                    continue;
                }
                let name = c::trim(after(&fields[0], "-", &fields[0])).to_string();
                let room = c::trim(after(&fields[1], "地点：", "")).to_string();
                let credit_field = fields.iter().rev().find(|f| f.contains("学分"));
                let teacher = credit_field
                    .map(|f| c::trim(before(f, " ")).to_string())
                    .unwrap_or_default();
                let credit = credit_field
                    .and_then(|f| c::to_float(before(after_last(f, ' '), "学分")))
                    .filter(|v| v.is_finite() && *v >= 0.0)
                    .unwrap_or(0.0);
                let duration_text = fields
                    .iter()
                    .find_map(|f| c::match_entire(r"([0-9]+)节连上", f).map(|g| g[1].clone()));
                let duration = match duration_text {
                    None => 2,
                    Some(raw) => match c::to_int(&raw) {
                        Some(d) => d,
                        None => continue,
                    },
                };
                if duration < 1 || node as i64 + duration as i64 - 1 > i32::MAX as i64 {
                    continue;
                }
                for &(start, end, parity) in &weeks {
                    let mut course = Course::new(
                        &name,
                        &room,
                        &teacher,
                        weekday,
                        node,
                        node + duration - 1,
                        start,
                        end,
                    );
                    course.course_type = parity;
                    course.credit = credit;
                    output.push(course);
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
