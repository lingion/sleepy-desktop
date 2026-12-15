//! JwScauParser.kt(395 行, b356e2349)直译: 华南农业大学五策略课表。
//! Element UI 定桩形态(greyovo 七星期格+行默认节次) → 显式节次策略
//! ((N节) 打包切分) → 主路径(WakeUp o00OOO00, line0 名/1 师/2 周/3 室,
//! courseRow×2 节次) → 降级配对(WakeUp SCAUParser, bordercolor 表
//! 标题行+数据行, 全角冒号名:师) → 老索引视图(两表头行后 room 先于
//! weeks, 名尾缀周次覆盖)。parseWeekRuns 稀疏周次保段+排序合并。

use fancy_regex::Regex;
use scraper::{ElementRef, Html};

use sleepy_core::wakeup::compat::html as ch;

use crate::bounds::{explicit_schedule_pair, EXPLICIT_SCHEDULE_RESOURCE_BOUND};
use crate::course::Course;
use crate::week_ranges::school_node_ranges;

use super::common as c;

/// INV-1: 节次 regex(:13)。
pub fn re_section() -> &'static Regex {
    c::java_regex(r"(\d+)节\)")
}

/// INV-2: 周次片段过滤(:16)。
const RE_WEEK_SEGMENT: &str = r"[\d,\-]+";

/// INV-9/10: 半角/全角单双周标注(:19)。
const RE_PARITY_HALF: &str = r"[(（](单|双)[)）]";

/// INV-3: 主路径容器(:22, 属性值加引号对位 Jsoup 无引号数字写法,
/// scraper 无引号数字值 BadValueInAttr)。
pub const SELECTOR_PRIMARY_TABLE: &str = "table[border='1']";

/// INV-4: 降级路径容器(:25, 同上引号化)。
pub const SELECTOR_FALLBACK_TABLE: &str = "table[border='1'][bordercolor='#000000']";

/// INV-5: 单元选择器(:28)。
pub const SELECTOR_TD_VALIGN_TOP: &str = "td[valign=top]";

const EXPLICIT_SECTION_RE: &str = r"\(([^()]+)节\)";
const ELEMENT_SECTION_RE: &str = r"^([0-9]+)(?: *[-－~至] *([0-9]+))?节$";
const ELEMENT_POSITION_RE: &str = r"(?i)(?:^|;) *position *: *relative *(?:;|$)";
const ELEMENT_WEEK_RE: &str = r"[（(]([^）)]+)[）)]";
const WEEK_TOKEN_RE: &str = r"^ *([0-9]+)(?: *[-－—~至] *([0-9]+))? *$";
const BR_VARIANT_RE: &str = r"(?i)<br\s*/?>";

/// generateCourseList(:32-41): 五策略首个非空。
pub fn generate(source: &str) -> Vec<Course> {
    let element_ui = parse_element_ui_strategy(source);
    if !element_ui.is_empty() {
        return element_ui;
    }
    let explicit = parse_explicit_section_strategy(source);
    if !explicit.is_empty() {
        return explicit;
    }
    let primary = parse_primary_strategy(source);
    if !primary.is_empty() {
        return primary;
    }
    let paired = parse_fallback_strategy(source);
    if !paired.is_empty() {
        return paired;
    }
    parse_indexed_fallback_strategy(source)
}

/// Jsoup.parseBodyFragment(it).text().trim() 对位。
fn fragment_text_trim(fragment: &str) -> String {
    c::trim(&c::text(Html::parse_fragment(fragment).root_element())).to_string()
}

/// Jsoup.parse(it).text() 对位(整文档 parse, 不 trim)。
fn document_text(fragment: &str) -> String {
    c::text(Html::parse_document(fragment).root_element())
}

/// Kotlin substringBefore(char): 找不到返回原串。
fn substring_before_char(s: &str, delim: char) -> &str {
    match s.split_once(delim) {
        Some((a, _)) => a,
        None => s,
    }
}

/// Kotlin substringAfter(char, missingDelimiterValue)。
fn substring_after_char<'a>(s: &'a str, delim: char, missing: &'a str) -> &'a str {
    match s.split_once(delim) {
        Some((_, b)) => b,
        None => missing,
    }
}

/// Kotlin substringAfterLast(char, missingDelimiterValue)(char 语义)。
fn substring_after_last_char<'a>(s: &'a str, delim: char, missing: &'a str) -> &'a str {
    match s.rfind(delim) {
        Some(idx) => &s[idx + delim.len_utf8()..],
        None => missing,
    }
}

/// Kotlin substringBeforeLast(char): 找不到返回原串。
fn substring_before_last_char(s: &str, delim: char) -> &str {
    match s.rfind(delim) {
        Some(idx) => &s[..idx],
        None => s,
    }
}

fn char_take(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

fn char_take_last(s: &str, n: usize) -> String {
    let len = s.chars().count();
    s.chars().skip(len.saturating_sub(n)).collect()
}

/// parseExplicitSectionStrategy(:43-84)。
fn parse_explicit_section_strategy(source: &str) -> Vec<Course> {
    let mut output: Vec<Course> = Vec::new();
    let doc = Html::parse_document(source);
    for table in ch::select(&doc, SELECTOR_PRIMARY_TABLE) {
        for row in ch::element_select(table, "tr") {
            for (day_index, cell) in ch::element_select(row, SELECTOR_TD_VALIGN_TOP)
                .into_iter()
                .enumerate()
            {
                let day = day_index as i32 + 1;
                if !(1..=7).contains(&day) {
                    continue;
                }
                let lines: Vec<String> = ch::inner_html(cell)
                    .split("<br>")
                    .map(fragment_text_trim)
                    .collect();
                for (index, line) in lines.iter().enumerate() {
                    let Some(hit) = c::regex_find(EXPLICIT_SECTION_RE, line) else {
                        continue;
                    };
                    let packed = c::trim(&hit.1[1]).to_string();
                    let sections = if packed.contains('-') {
                        school_node_ranges(&packed)
                    } else {
                        let len = packed.chars().count();
                        let (a, b) = match len {
                            1 => (packed.clone(), packed.clone()),
                            2 => (char_take(&packed, 1), char_take_last(&packed, 1)),
                            3 => (char_take(&packed, 1), char_take_last(&packed, 2)),
                            4 => (char_take(&packed, 2), char_take_last(&packed, 2)),
                            _ => continue,
                        };
                        school_node_ranges(&format!("{a}-{b}"))
                    };
                    let first_line_section = index == 0;
                    let name_idx = if first_line_section { index } else { index - 1 };
                    let Some(name) = lines.get(name_idx).filter(|it| !c::is_blank(it)) else {
                        continue;
                    };
                    let teacher = if first_line_section {
                        String::new()
                    } else {
                        match lines.get(index + 1) {
                            Some(t) => t.clone(),
                            None => continue,
                        }
                    };
                    let Some(room) = lines.get(index + if first_line_section { 1 } else { 2 })
                    else {
                        continue;
                    };
                    let Some(weeks) = lines.get(index + 3) else {
                        continue;
                    };
                    let parity = if line.contains("(单)") || line.contains("（单）") {
                        1
                    } else if line.contains("(双)") || line.contains("（双）") {
                        2
                    } else {
                        0
                    };
                    for &(start_week, end_week, ty) in &parse_week_runs(weeks, parity, true) {
                        for &(start_node, end_node) in &sections {
                            let mut course = Course::new(
                                name, room, &teacher, day, start_node, end_node, start_week,
                                end_week,
                            );
                            course.course_type = ty;
                            output.push(course);
                        }
                    }
                }
            }
        }
    }
    output
}

/// parseElementUiStrategy(:87-134, 基线 internal; pub 供宿主 SCAU override
/// 谓词与测试消费, JwImportViewModel.parseHtmlStatic:247-253)。
pub fn parse_element_ui_strategy(source: &str) -> Vec<Course> {
    let mut out: Vec<Course> = Vec::new();
    let doc = Html::parse_document(source);
    let section_nodes = |text: &str| -> Option<(i32, i32)> {
        let groups = c::match_entire(ELEMENT_SECTION_RE, text)?;
        let first = c::to_int(&groups[1])?;
        let last_text = if groups[2].is_empty() {
            &groups[1]
        } else {
            &groups[2]
        };
        let last = c::to_int(last_text)?;
        if !(1..=EXPLICIT_SCHEDULE_RESOURCE_BOUND).contains(&first)
            || !(first..=EXPLICIT_SCHEDULE_RESOURCE_BOUND).contains(&last)
        {
            return None;
        }
        Some((first, last))
    };
    for table in ch::select(&doc, ".el-table__body-wrapper table.el-table__body") {
        for (row_index, tr) in ch::element_select(table, "tbody > tr")
            .into_iter()
            .enumerate()
        {
            let cells: Vec<ElementRef<'_>> = ch::children(tr)
                .into_iter()
                .filter(|it| it.value().name() == "td")
                .collect();
            if cells.len() < 8 {
                continue;
            }
            let row_label = c::trim(&ch::text(cells[0])).to_string();
            let defaults = [(1, 2), (3, 5), (6, 7), (8, 9), (10, 12), (13, 15)];
            let row_nodes = if c::is_blank(&row_label) {
                defaults.get(row_index).copied()
            } else {
                section_nodes(&row_label)
            };
            for day in 1..=7i32 {
                let cell = cells[day as usize];
                let blocks = ch::element_select(cell, "div[style]")
                    .into_iter()
                    .filter(|it| {
                        c::java_regex(ELEMENT_POSITION_RE)
                            .is_match(&ch::attr(*it, "style"))
                            .unwrap_or(false)
                    });
                for block in blocks {
                    let fields: Vec<ElementRef<'_>> = ch::children(block)
                        .into_iter()
                        .filter(|it| it.value().name() == "div")
                        .collect();
                    if fields.len() < 8 {
                        continue;
                    }
                    let raw_name = c::trim(&ch::text(fields[3])).to_string();
                    let name = c::trim(raw_name.strip_prefix('*').unwrap_or(&raw_name)).to_string();
                    let teacher = c::trim(&ch::text(fields[4])).to_string();
                    let timing = c::trim(&ch::text(fields[6])).to_string();
                    let week_text = c::regex_find(ELEMENT_WEEK_RE, &timing)
                        .map(|hit| hit.1[1].clone())
                        .unwrap_or_default();
                    let room = c::trim(&ch::text(fields[7])).to_string();
                    if c::is_blank(&name) || c::is_blank(&week_text) {
                        continue;
                    }
                    let parity = if week_text.contains('单') {
                        1
                    } else if week_text.contains('双') {
                        2
                    } else {
                        0
                    };
                    let timing_head = c::trim(substring_before_char(
                        substring_before_char(&timing, '('),
                        '（',
                    ))
                    .to_string();
                    let nodes = match section_nodes(&timing_head) {
                        Some(pair) => pair,
                        None => {
                            if timing.contains('节') {
                                continue;
                            }
                            match row_nodes {
                                Some(pair) => pair,
                                None => continue,
                            }
                        }
                    };
                    for &(start, end, ty) in &parse_week_runs(&week_text, parity, false) {
                        let mut course =
                            Course::new(&name, &room, &teacher, day, nodes.0, nodes.1, start, end);
                        course.course_type = ty;
                        out.push(course);
                    }
                }
            }
        }
    }
    out
}

/// parsePrimaryStrategy(:145-202)。
fn parse_primary_strategy(source: &str) -> Vec<Course> {
    let doc = Html::parse_document(source);
    let mut out: Vec<Course> = Vec::new();
    for table in ch::select(&doc, SELECTOR_PRIMARY_TABLE)
        .into_iter()
        .filter(|it| it.value().attr("bordercolor").is_none())
    {
        let mut course_row = 0i32;
        for tr in ch::element_select(table, "tr") {
            let children = ch::children(tr);
            let cells: Vec<ElementRef<'_>> = children
                .iter()
                .copied()
                .filter(|it| it.value().name() == "td")
                .collect();
            if cells.is_empty() || children.iter().any(|it| it.value().name() == "th") {
                continue;
            }
            for (td_index, td) in cells.iter().enumerate() {
                if !ch::attr(*td, "valign").eq_ignore_ascii_case("top") {
                    continue;
                }
                let has_section_column = cells.len() > 7
                    || (cells.len() != 7
                        && c::is_blank(&ch::text(cells[0]))
                        && cells[0].value().attr("valign").is_none());
                let day = td_index as i32 + if has_section_column { 0 } else { 1 };
                if !(1..=7).contains(&day) {
                    continue;
                }
                let parsed: Vec<String> = ch::inner_html(*td)
                    .split("<br>")
                    .map(document_text)
                    .collect();
                // INV-1: 节次 regex 扫描仅做 valid-course 检测。
                let section_found = parsed
                    .iter()
                    .any(|line| re_section().is_match(line).unwrap_or(false));
                if !section_found {
                    continue;
                }
                // INV-9/10: 单双周仅取 line2。
                let joined_text = parsed.get(2).cloned().unwrap_or_default();
                let ty = if joined_text.contains("(单)") || joined_text.contains("（单）") {
                    1
                } else if joined_text.contains("(双)") || joined_text.contains("（双）") {
                    2
                } else {
                    0
                };
                let name = c::trim(parsed.first().map(String::as_str).unwrap_or("")).to_string();
                let teacher = c::trim(parsed.get(1).map(String::as_str).unwrap_or("")).to_string();
                let runs = parse_week_runs(&joined_text, ty, false);
                if c::is_blank(&name) || runs.is_empty() {
                    continue;
                }
                let room = c::trim(parsed.get(3).map(String::as_str).unwrap_or("")).to_string();
                for &(sw, ew, parity) in &runs {
                    let mut course = Course::new(
                        &name,
                        &room,
                        &teacher,
                        day,
                        course_row * 2 + 1,
                        course_row * 2 + 2,
                        sw,
                        ew,
                    );
                    course.course_type = parity;
                    out.push(course);
                }
            }
            course_row += 1;
        }
    }
    out
}

/// parseFallbackStrategy(:216-276)。
fn parse_fallback_strategy(source: &str) -> Vec<Course> {
    let mut out: Vec<Course> = Vec::new();
    let doc = Html::parse_document(source);
    for table in ch::select(&doc, SELECTOR_FALLBACK_TABLE) {
        let tr_list = ch::element_select(table, "tr");
        if tr_list.len() < 2 {
            continue;
        }
        for row_index in 0..tr_list.len() - 1 {
            let tr_section = tr_list[row_index];
            if ch::children(tr_section)
                .iter()
                .any(|it| it.value().name() == "th")
            {
                continue;
            }
            if !ch::element_select(tr_section, "td")
                .iter()
                .any(|it| re_section().is_match(&ch::text(*it)).unwrap_or(false))
            {
                continue;
            }
            let tr_data = tr_list[row_index + 1];
            let td_section_list: Vec<ElementRef<'_>> = ch::children(tr_section)
                .into_iter()
                .filter(|it| it.value().name() == "td")
                .collect();
            let td_data_list: Vec<ElementRef<'_>> = ch::children(tr_data)
                .into_iter()
                .filter(|it| it.value().name() == "td")
                .collect();
            for (td_idx, td_data) in td_data_list.iter().enumerate() {
                if !ch::attr(*td_data, "valign").eq_ignore_ascii_case("top") {
                    continue;
                }
                let day = td_idx as i32 + if td_data_list.len() > 7 { 0 } else { 1 };
                if !(1..=7).contains(&day) {
                    continue;
                }
                let parsed: Vec<String> = ch::inner_html(*td_data)
                    .split("<br>")
                    .map(document_text)
                    .collect();
                // INV-11: 单双 substring 仅取周次行。
                let check_text = parsed.get(1).cloned().unwrap_or_default();
                let ty = if check_text.contains('单') {
                    1
                } else if check_text.contains('双') {
                    2
                } else {
                    0
                };
                // INV-8/13: line0 = 课程名:教师(全角冒号 limit 2)。
                let first_line = parsed.first().cloned().unwrap_or_default();
                let (name, teacher) = if first_line.contains('：') {
                    let parts = c::split_limit2(&first_line, '：');
                    (
                        c::trim(parts.first().map(String::as_str).unwrap_or("")).to_string(),
                        c::trim(parts.get(1).map(String::as_str).unwrap_or("")).to_string(),
                    )
                } else {
                    (c::trim(&first_line).to_string(), String::new())
                };
                let runs = parse_week_runs(&check_text, ty, false);
                if c::is_blank(&name) || runs.is_empty() {
                    continue;
                }
                let room = c::trim(parsed.get(2).map(String::as_str).unwrap_or("")).to_string();
                let Some(td_section) = td_section_list.get(td_idx) else {
                    continue;
                };
                let section_num = c::regex_find(r"(\d+)节\)", &ch::text(*td_section))
                    .and_then(|hit| c::to_int(&hit.1[1]))
                    .unwrap_or(0);
                let Some(nodes) = explicit_schedule_pair(section_num) else {
                    continue;
                };
                for &(sw, ew, parity) in &runs {
                    let mut course =
                        Course::new(&name, &room, &teacher, day, nodes.0, nodes.1, sw, ew);
                    course.course_type = parity;
                    out.push(course);
                }
            }
        }
    }
    out
}

/// parseIndexedFallbackStrategy(:279-307)。
fn parse_indexed_fallback_strategy(source: &str) -> Vec<Course> {
    let mut out: Vec<Course> = Vec::new();
    let doc = Html::parse_document(source);
    for table in ch::select(&doc, SELECTOR_FALLBACK_TABLE) {
        let rows: Vec<ElementRef<'_>> = ch::element_select(table, "tr")
            .into_iter()
            .filter(|row| {
                ch::parents(*row)
                    .into_iter()
                    .find(|p| p.value().name() == "table")
                    .map(|p| p.id())
                    == Some(table.id())
            })
            .collect();
        // 配对节次标题行有独立字段顺序, 不得进入本策略。
        if rows.iter().any(|row| {
            ch::element_select(*row, "td")
                .iter()
                .any(|it| re_section().is_match(&ch::text(*it)).unwrap_or(false))
        }) {
            continue;
        }
        for (index, row) in rows.iter().skip(2).enumerate() {
            let Some(nodes) = explicit_schedule_pair(index as i32 + 1) else {
                continue;
            };
            for (day_index, cell) in ch::element_select(*row, SELECTOR_TD_VALIGN_TOP)
                .into_iter()
                .enumerate()
            {
                if day_index >= 7 {
                    break;
                }
                let fields: Vec<String> = c::java_regex(BR_VARIANT_RE)
                    .split(&ch::inner_html(cell))
                    .filter_map(|it| it.ok())
                    .map(|it| fragment_text_trim(it))
                    .collect();
                if fields.len() < 3 {
                    continue;
                }
                let mut name = c::trim(substring_before_char(&fields[0], '：')).to_string();
                let teacher = c::trim(substring_after_char(&fields[0], '：', "")).to_string();
                let suffix = substring_after_last_char(&name, ' ', "").to_string();
                let overrides = c::match_entire(RE_WEEK_SEGMENT, &suffix).is_some();
                let week_text = if overrides {
                    name = substring_before_last_char(&name, ' ').replace(' ', "");
                    suffix
                } else {
                    substring_before_char(&fields[2], '周').to_string()
                };
                if c::is_blank(&name) || (fields[2].contains('单') && fields[2].contains('双')) {
                    continue;
                }
                let parity = if fields[2].contains('单') {
                    1
                } else if fields[2].contains('双') {
                    2
                } else {
                    0
                };
                for &(first, last, ty) in &parse_week_runs(&week_text, parity, true) {
                    let mut course = Course::new(
                        &name,
                        &fields[1],
                        &teacher,
                        day_index as i32 + 1,
                        nodes.0,
                        nodes.1,
                        first,
                        last,
                    );
                    course.course_type = ty;
                    out.push(course);
                }
            }
        }
    }
    out
}

/// parseWeekRange(:315-318)。
pub fn parse_week_range(parsed: &[&str], weeks_line_index: usize) -> (i32, i32) {
    let runs = parse_week_runs(
        parsed.get(weeks_line_index).copied().unwrap_or(""),
        0,
        false,
    );
    if runs.is_empty() {
        (0, 0)
    } else {
        (runs.first().unwrap().0, runs.last().unwrap().1)
    }
}

/// parseWeekRuns(:321-360): 稀疏周次保段, 排序后同步长相邻合并。
pub fn parse_week_runs(text: &str, parity: i32, global_parity: bool) -> Vec<(i32, i32, i32)> {
    let mut runs: Vec<(i32, i32, i32)> = Vec::new();
    let tokens = c::split_chars(text, &[',', '，', '、', ';', '；']);
    for token in &tokens {
        let explicit = if token.contains('单') {
            1
        } else if token.contains('双') {
            2
        } else {
            0
        };
        if global_parity && parity != 0 && explicit != 0 && parity != explicit {
            return Vec::new();
        }
        let token_parity = if explicit != 0 {
            explicit
        } else if global_parity || tokens.len() == 1 {
            parity
        } else {
            0
        };
        let clean = token
            .replace("（单）", "")
            .replace("（双）", "")
            .replace("(单)", "")
            .replace("(双)", "")
            .replace("单周", "")
            .replace("双周", "")
            .replace('周', "");
        let Some(groups) = c::match_entire(WEEK_TOKEN_RE, &clean) else {
            return Vec::new();
        };
        let Some(start) = c::to_int(&groups[1]) else {
            return Vec::new();
        };
        let end = if !c::is_blank(&groups[2]) {
            match c::to_int(&groups[2]) {
                Some(v) => v,
                None => return Vec::new(),
            }
        } else {
            start
        };
        if !(1..=366).contains(&start) || !(start..=366).contains(&end) {
            return Vec::new();
        }
        let weeks: Vec<i32> = (start..=end)
            .filter(|it| token_parity == 0 || it % 2 == token_parity % 2)
            .collect();
        if weeks.is_empty() {
            continue;
        }
        let mut first = weeks[0];
        let mut last = first;
        for &week in weeks.iter().skip(1) {
            let gap = week - last;
            if gap != 1 && !(token_parity != 0 && gap == 2) {
                runs.push((first, last, token_parity));
                first = week;
            }
            last = week;
        }
        runs.push((first, last, token_parity));
    }
    runs.sort_by_key(|it| (it.0, it.1));
    let mut merged: Vec<(i32, i32, i32)> = Vec::new();
    for run in runs {
        let step = if run.2 == 0 { 1 } else { 2 };
        match merged.last_mut() {
            Some(last) if last.2 == run.2 && run.0 <= last.1 + step => {
                last.1 = last.1.max(run.1);
            }
            _ => merged.push(run),
        }
    }
    merged
}

/// confidence(:362-380)。
pub fn confidence(source: &str) -> i32 {
    let doc = Html::parse_document(source);
    let mut hits = 0;
    let has_primary = ch::select(&doc, SELECTOR_PRIMARY_TABLE)
        .iter()
        .any(|it| it.value().attr("bordercolor").is_none());
    let has_fallback = ch::select_first(&doc, SELECTOR_FALLBACK_TABLE).is_some();
    if has_fallback {
        hits += 3;
    }
    if has_primary {
        hits += 2;
    }
    if !ch::select(&doc, "table[border='1'] td[valign=top]").is_empty() {
        hits += 2;
    }
    if ch::select(&doc, "table[border='1'] td")
        .iter()
        .any(|it| re_section().is_match(&ch::text(*it)).unwrap_or(false))
    {
        hits += 2;
    }
    if source.contains("<head>") && source.contains("</head>") {
        hits += 1;
    }
    if ch::select(&doc, SELECTOR_FALLBACK_TABLE)
        .iter()
        .any(|it| ch::text(*it).contains('：'))
    {
        hits += 1;
    }
    if hits >= 8 {
        95
    } else if hits >= 6 {
        80
    } else if hits >= 4 {
        60
    } else if hits >= 2 {
        30
    } else {
        0
    }
}

/// matchedFeatures(:382-394)。
pub fn matched_features(source: &str) -> Vec<String> {
    let doc = Html::parse_document(source);
    let mut hits = Vec::new();
    if ch::select_first(&doc, SELECTOR_FALLBACK_TABLE).is_some() {
        hits.push("scau:bordercolor-fallback".to_string());
    }
    if ch::select(&doc, SELECTOR_PRIMARY_TABLE)
        .iter()
        .any(|it| it.value().attr("bordercolor").is_none())
    {
        hits.push("scau:border-primary".to_string());
    }
    if !ch::select(&doc, SELECTOR_TD_VALIGN_TOP).is_empty() {
        hits.push("scau:valign-top-td".to_string());
    }
    if re_section().is_match(source).unwrap_or(false) {
        hits.push("scau:section-regex".to_string());
    }
    if source.contains("<head>") && source.contains("</head>") {
        hits.push("scau:head-slice".to_string());
    }
    if source.contains('：') {
        hits.push("scau:fullwidth-colon".to_string());
    }
    if c::java_regex(RE_PARITY_HALF)
        .is_match(source)
        .unwrap_or(false)
    {
        hits.push("scau:parity-marker".to_string());
    }
    if c::java_regex(RE_WEEK_SEGMENT)
        .is_match(source)
        .unwrap_or(false)
    {
        hits.push("scau:week-segment".to_string());
    }
    hits
}
