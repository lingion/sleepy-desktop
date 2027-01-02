//! WakeUpCompat.parseXju(:860-1053)+ JwXjuParser(:1399-1405)对位。
//! XJU dgData 双表头形态: A「｛名(周次)[教师:…,地点:…]｝」,
//! B「名｛周次[教师:…,地点:…]｝」(Gwork 学期课表, rowspan 连堂)。
//! (col,row) 网格还原 + rowspan 残留占列; cs/rs 校验失败整表返回空(基线 return emptyList)。
//! generate: source 含 contentParent_dgData 时直接返回不回退。

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::OnceLock;

use fancy_regex::Regex;

use super::course::JwCourse;
use super::grammar::{self, java_parse_int, kotlin_trim};
use super::helpers::{kotlin_is_blank, parse_week_tokens};
use super::html;
use super::week_ranges::school_week_ranges;

pub const MARKERS: [&str; 4] = ["xjtu", "xju", "courseTable", "课程表"];

pub fn generate(source: &str) -> Vec<JwCourse> {
    let courses = parse_xju(source);
    if source.contains("contentParent_dgData") {
        return courses;
    }
    if courses.is_empty() {
        super::parse(source, &MARKERS, false)
    } else {
        courses
    }
}

fn node_label_to_int(raw: &str) -> Option<i32> {
    let trimmed = kotlin_trim(raw);
    if let Some(n) = java_parse_int(trimmed) {
        if (1..=20).contains(&n) {
            return Some(n);
        }
    }
    let cn: &[(&str, i32)] = &[
        ("一", 1),
        ("二", 2),
        ("三", 3),
        ("四", 4),
        ("五", 5),
        ("六", 6),
        ("七", 7),
        ("八", 8),
        ("九", 9),
        ("十", 10),
        ("十一", 11),
        ("十二", 12),
    ];
    if let Some((_, n)) = cn.iter().find(|(label, _)| *label == trimmed) {
        return Some(*n);
    }
    static RANGE: OnceLock<Regex> = OnceLock::new();
    let range = RANGE.get_or_init(|| grammar::regex(r"第(\d+)\s*[-–~]\s*\d+节"));
    if let Some(caps) = range.captures(trimmed).ok().flatten() {
        if let Some(n) = caps.get(1).and_then(|m| java_parse_int(m.as_str())) {
            if (1..=20).contains(&n) {
                return Some(n);
            }
        }
    }
    None
}

pub fn parse_xju(source: &str) -> Vec<JwCourse> {
    let doc = scraper::Html::parse_document(source);
    let by_id = |id: &str| {
        html::select(&doc, "[id]")
            .into_iter()
            .find(|el| html::id(*el) == id)
    };
    let Some(table) = by_id("ctl00_contentParent_dgData").or_else(|| by_id("contentParent_dgData"))
    else {
        return Vec::new();
    };
    let rows = html::element_select(table, "tr");
    if rows.is_empty() {
        return Vec::new();
    }
    let ths = html::element_select(rows[0], "th");
    if ths.is_empty() {
        return Vec::new();
    }
    static DAY_HEADER: OnceLock<Regex> = OnceLock::new();
    let day_header = DAY_HEADER.get_or_init(|| grammar::regex(r"星期[一二三四五六日天]"));
    let Some(first_day_idx) = ths
        .iter()
        .position(|th| day_header.is_match(&html::text(*th)).unwrap_or(false))
    else {
        return Vec::new();
    };
    let first_day_label = html::text(ths[first_day_idx]);
    let day_of_first_col = if first_day_label.contains("星期一") {
        1
    } else if first_day_label.contains("星期二") {
        2
    } else if first_day_label.contains("星期三") {
        3
    } else if first_day_label.contains("星期四") {
        4
    } else if first_day_label.contains("星期五") {
        5
    } else if first_day_label.contains("星期六") {
        6
    } else {
        7
    };
    let data_rows = &rows[1..];

    // 第一遍: rowIdx → 节次号。
    let mut row_to_node = vec![0i32; data_rows.len()];
    let mut last_node = 0;
    for (row_idx, row) in data_rows.iter().enumerate() {
        let mut this_node = 0;
        for td in html::element_select(*row, "td") {
            if html::attr(td, "align").to_lowercase() == "center" {
                if let Some(n) = node_label_to_int(&html::text(td)) {
                    this_node = n;
                    break;
                }
            }
        }
        if this_node == 0 {
            this_node = last_node;
        } else {
            last_node = this_node;
        }
        row_to_node[row_idx] = this_node;
    }

    // 第二遍: (col, rowIdx) → 数据格文本; 先跳过上方 rowspan 残留占据的列。
    let mut cell_text: BTreeMap<(usize, usize), String> = BTreeMap::new();
    let mut col_expire: HashMap<usize, usize> = HashMap::new();
    for (row_idx, row) in data_rows.iter().enumerate() {
        let occupied_now: HashSet<usize> = col_expire
            .iter()
            .filter(|(_, &expire)| expire >= row_idx)
            .map(|(&col, _)| col)
            .collect();
        let mut col = 0usize;
        for td in html::element_select(*row, "td") {
            let cs: Option<i32> = if html::has_attr(td, "colspan") {
                java_parse_int(&html::attr(td, "colspan"))
            } else {
                Some(1)
            };
            let rs: Option<i32> = if html::has_attr(td, "rowspan") {
                java_parse_int(&html::attr(td, "rowspan"))
            } else {
                Some(1)
            };
            let (Some(cs), Some(rs)) = (cs, rs) else {
                return Vec::new();
            };
            if !(1..=ths.len() as i32).contains(&cs)
                || !(1..=(data_rows.len() - row_idx) as i32).contains(&rs)
            {
                return Vec::new();
            }
            while occupied_now.contains(&col) {
                col += 1;
            }
            if col + cs as usize > ths.len() {
                if kotlin_is_blank(&html::text(td)) && cs == 1 && rs == 1 {
                    continue;
                }
                return Vec::new();
            }
            let is_center = html::attr(td, "align").to_lowercase() == "center";
            let raw = kotlin_trim(
                &html::text(td)
                    .replace('\u{00a0}', " ")
                    .replace('{', "｛")
                    .replace('}', "｝"),
            )
            .to_string();
            for i in 0..cs as usize {
                let c = col + i;
                if !is_center && !raw.is_empty() {
                    cell_text.insert((c, row_idx), raw.clone());
                    for k in 1..rs as usize {
                        cell_text.insert((c, row_idx + k), raw.clone());
                    }
                }
                if rs > 1 {
                    col_expire.insert(c, row_idx + rs as usize - 1);
                }
            }
            col += cs as usize;
        }
    }

    // (day, node) 网格; 后写覆盖(基线 HashMap 键唯一, BTreeMap 保确定序)。
    let first_day_col = first_day_idx;
    let mut grid: BTreeMap<(i32, i32), String> = BTreeMap::new();
    for ((col, row_idx), raw) in &cell_text {
        if raw.is_empty() {
            continue;
        }
        let node = row_to_node[*row_idx];
        if !(1..=20).contains(&node) {
            continue;
        }
        if *col < first_day_col {
            continue;
        }
        let day_col_idx = (*col - first_day_col) as i32;
        if !(0..=6).contains(&day_col_idx) {
            continue;
        }
        let day = ((day_of_first_col - 1 + day_col_idx) % 7) + 1;
        grid.insert((day, node), raw.clone());
    }
    if grid.is_empty() {
        return Vec::new();
    }

    let mut out = Vec::new();
    let mut emitted: HashSet<(i32, i32)> = HashSet::new();
    for node in 1..=20 {
        for day in 1..=7 {
            if emitted.contains(&(day, node)) {
                continue;
            }
            let Some(raw) = grid.get(&(day, node)) else {
                continue;
            };
            if raw.is_empty() {
                continue;
            }
            let mut end_node = node;
            while end_node < 20 && grid.get(&(day, end_node + 1)) == Some(raw) {
                end_node += 1;
            }
            for k in node..=end_node {
                emitted.insert((day, k));
            }
            out.extend(extract_xju_courses(raw, day, node, end_node));
        }
    }
    out
}

/// extractXjuCourses(:983-1036): 形态 A/B 优先, 全角括号闭合块回退。
fn extract_xju_courses(cell_text: &str, day: i32, start_node: i32, end_node: i32) -> Vec<JwCourse> {
    let mut out = Vec::new();
    if cell_text.is_empty() {
        return out;
    }
    static BRACE: OnceLock<Regex> = OnceLock::new();
    let brace = BRACE.get_or_init(|| grammar::regex(r"｛([^｝]+)｝"));
    static PAREN: OnceLock<Regex> = OnceLock::new();
    let paren = PAREN.get_or_init(|| grammar::regex(r"\(([^)]*)\)"));
    static BRACKET: OnceLock<Regex> = OnceLock::new();
    let bracket = BRACKET.get_or_init(|| grammar::regex(r"\[([^\]]*)\]"));
    static TEACHER: OnceLock<Regex> = OnceLock::new();
    let teacher_re = TEACHER.get_or_init(|| grammar::regex(r"教师[:：]([^,，\]]*)"));
    static ROOM: OnceLock<Regex> = OnceLock::new();
    let room_re = ROOM.get_or_init(|| grammar::regex(r"地点[:：]([^,，\]]*)"));
    let group1 = |re: &Regex, text: &str| -> String {
        re.captures(text)
            .ok()
            .flatten()
            .and_then(|c| c.get(1).map(|m| kotlin_trim(m.as_str()).to_string()))
            .unwrap_or_default()
    };
    let blocks: Vec<&str> = cell_text
        .split(['；', ';'])
        .map(kotlin_trim)
        .filter(|b| !b.is_empty())
        .collect();
    for block in blocks {
        if block.contains('｛') {
            let matches: Vec<(usize, String)> = brace
                .captures_iter(block)
                .filter_map(|c| c.ok())
                .map(|c| {
                    (
                        c.get(0).unwrap().start(),
                        c.get(1).map(|m| m.as_str().to_string()).unwrap_or_default(),
                    )
                })
                .collect();
            if !matches.is_empty() {
                let (first_start, first_inner) = &matches[0];
                let name_prefix = kotlin_trim(&block[..*first_start]).to_string();
                let is_legacy = name_prefix.is_empty()
                    && first_inner.contains('(')
                    && first_inner.contains('[');
                if is_legacy {
                    let name = kotlin_trim(first_inner.split('(').next().unwrap_or("")).to_string();
                    let weeks_section = group1(paren, first_inner);
                    let bracket_text = group1(bracket, first_inner);
                    let teacher = group1(teacher_re, &bracket_text);
                    let room = group1(room_re, &bracket_text);
                    for week_entry in weeks_section.split(['、', '，', ',']) {
                        for (from, to, course_type) in parse_week_tokens(week_entry) {
                            out.push(JwCourse {
                                course_type,
                                ..JwCourse::new(
                                    &name, &room, &teacher, day, start_node, end_node, from, to,
                                )
                            });
                        }
                    }
                    continue;
                }
                let name = name_prefix;
                for (_, inner) in &matches {
                    for (from, to, teacher, room, course_type) in
                        parse_xju_weeks_with_brackets(inner)
                    {
                        out.push(JwCourse {
                            course_type,
                            ..JwCourse::new(
                                &name, &room, &teacher, day, start_node, end_node, from, to,
                            )
                        });
                    }
                }
                continue;
            }
        }
        if block.starts_with('｛') && block.ends_with('｝') {
            let inner = block.trim_matches(|c| c == '｛' || c == '｝');
            let name = kotlin_trim(inner.split('(').next().unwrap_or("")).to_string();
            let Some(weeks_section) = paren
                .captures(inner)
                .ok()
                .flatten()
                .and_then(|c| c.get(1).map(|m| m.as_str().to_string()))
            else {
                continue;
            };
            let bracket_text = group1(bracket, inner);
            let teacher = group1(teacher_re, &bracket_text);
            let room = group1(room_re, &bracket_text);
            for week_entry in weeks_section.split(['、', '，', ',']) {
                for (from, to, course_type) in parse_week_tokens(week_entry) {
                    out.push(JwCourse {
                        course_type,
                        ..JwCourse::new(&name, &room, &teacher, day, start_node, end_node, from, to)
                    });
                }
            }
        }
    }
    out
}

type XjuWeekSlot = (i32, i32, String, String, i32);

/// parseXjuWeeksWithBrackets(:1039-1053): 尾残留非空白 → 整块作废。
fn parse_xju_weeks_with_brackets(inner: &str) -> Vec<XjuWeekSlot> {
    static SEGMENT: OnceLock<Regex> = OnceLock::new();
    let segment = SEGMENT.get_or_init(|| grammar::regex(r"([^\[\]]+)\[([^\[\]]*)\]"));
    static TEACHER: OnceLock<Regex> = OnceLock::new();
    let teacher_re = TEACHER.get_or_init(|| grammar::regex(r"教师[:：]([^,，\]]*)"));
    static ROOM: OnceLock<Regex> = OnceLock::new();
    let room_re = ROOM.get_or_init(|| grammar::regex(r"地点[:：]([^,，\]]*)"));
    let mut out = Vec::new();
    let segments: Vec<(usize, String, String)> = segment
        .captures_iter(inner)
        .filter_map(|c| c.ok())
        .map(|c| {
            (
                c.get(0).unwrap().end(),
                c.get(1).map(|m| m.as_str().to_string()).unwrap_or_default(),
                c.get(2).map(|m| m.as_str().to_string()).unwrap_or_default(),
            )
        })
        .collect();
    if segments.is_empty() {
        return out;
    }
    let last_end = segments[segments.len() - 1].0;
    if !kotlin_is_blank(&inner[last_end..]) {
        return Vec::new();
    }
    let group1 = |re: &Regex, text: &str| -> String {
        re.captures(text)
            .ok()
            .flatten()
            .and_then(|c| c.get(1).map(|m| kotlin_trim(m.as_str()).to_string()))
            .unwrap_or_default()
    };
    for (_, weeks_raw, bracket) in segments {
        let stripped = kotlin_trim(&weeks_raw);
        let stripped = stripped.trim_start_matches(['、', '，', ',']);
        let weeks = kotlin_trim(stripped);
        let teacher = group1(teacher_re, &bracket);
        let room = group1(room_re, &bracket);
        for (from, to, course_type) in school_week_ranges(weeks, true) {
            out.push((from, to, teacher.clone(), room.clone(), course_type));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// G18-013: extractXjuCourses 单块回退分支(block.startsWith("｛") &&
    /// endsWith("｝")但 braceRegex findAll 为空的罕见形态)安卓原文只做
    /// `block.trim('｛', '｝')` 字符集裁剪, 不再对结果做二次空白裁剪。
    /// 构造一个首个｛后紧跟｝(零长度内容, braceRegex 在该位置失配且全串仅此
    /// 一个｛)、随后文本首尾各带一个空格的单块, 验证裁剪后仍能正确解析出
    /// 课程名/周次/教师/地点(与安卓行为一致地只剥离花括号本身, 不剥离空白)。
    #[test]
    fn xju_single_block_fallback_trims_only_braces_not_whitespace() {
        let cell = "｛｝ 大学物理(1-16周单)[教师:李老师,地点:物理楼-1] ｝";
        let courses = extract_xju_courses(cell, 1, 1, 1);
        assert_eq!(1, courses.len());
        assert_eq!("大学物理", courses[0].name);
        assert_eq!("李老师", courses[0].teacher);
        assert_eq!("物理楼-1", courses[0].room);
        assert_eq!(1, courses[0].start_week);
        assert_eq!(16, courses[0].end_week);
        assert_eq!(1, courses[0].course_type);
    }
}
