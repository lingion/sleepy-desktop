//! JZ(金智)兼容解析族 — JwWakeUpCompatParsers.kt:25-57,70-478 对位。
//! native 链九路有序, 首个非空即返(:25-51); JwJzParser.generateCourseList =
//! WakeUpCompat.parse(source, JZ_MARKERS)(nativeFeatures 只影响 confidence/features)。
//! 基线 native 链 catch(Exception) 聚合抛错; parseWeekTokens(:1278)的 .toInt()
//! 溢出 NumberFormatException 在四路(Html/X/XTable/Post)可达, checked 版本
//! 中止整路并把 (路名, message) 送入 errors 通道; 其余路解析器 total,
//! 畸形 token 丢弃等价该路为空(偏差在 helpers.rs 注释记录)。

use std::sync::OnceLock;

use fancy_regex::Regex;
use scraper::ElementRef;
use serde_json::Value;

use super::bounds::EXPLICIT_SCHEDULE_RESOURCE_BOUND;
use super::course::JwCourse;
use super::grammar::{self, java_parse_int, kotlin_trim};
use super::helpers::{
    distinct_courses, extract_day, first_int, kotlin_is_blank, parse_week_tokens_checked,
    strip_markup,
};
use super::html;
use super::orgjson;
use super::script;
use super::week_ranges::school_week_ranges;
use super::xbellsoft;

/// JwJzParser.MARKERS(:1349-1352)。
pub const MARKERS: [&str; 4] = [
    "courseTableForStd",
    "courseTableStudent",
    "wisedu",
    "JinZhi",
];

/// JwJzParser.generateCourseList → 父类 WakeUpMarkerParser.generateCourseList。
pub fn generate(source: &str) -> Vec<JwCourse> {
    super::parse(source, &MARKERS, false)
}

/// JwJzParser.nativeFeatures(:1369-1382): 8 选择器 + XMU schema, 命中即 confidence 95。
pub fn native_features(source: &str) -> Vec<String> {
    let doc = scraper::Html::parse_document(&source.replace("divclass=", "div class="));
    let selectors = [
        "table[id=1]",
        "table#CourseFormTable",
        "table.CourseFormTable",
        ".wut_table .mtt_arrange_item",
        ".wut_tablex td[data-role][data-week]",
        ".x-table",
        "table[id^=jsTbl_] td[xq][jc]",
        "td[data-role=item] .mtt_arrange_item",
    ];
    let mut out = Vec::new();
    for selector in selectors {
        if html::select_first(&doc, selector).is_some() {
            out.push(format!("jz={selector}"));
        }
    }
    if xmu_rows(source).is_some() {
        out.push("jz=schedule-schema".to_string());
    }
    out
}

pub fn confidence(source: &str) -> i32 {
    if !native_features(source).is_empty() {
        95
    } else {
        super::confidence(source, &MARKERS)
    }
}

pub fn features(source: &str) -> Vec<String> {
    let mut out = native_features(source);
    out.extend(super::features(source, &MARKERS));
    out
}

/// WakeUpCompat.parseJzNativeChain(:25-51) — 九路有序尝试, 首个非空即返。
pub fn parse_jz_native_chain(source: &str) -> Vec<JwCourse> {
    parse_jz_native_chain_with_errors(source).0
}

/// native 链九路的基线声明名(:29-39), 供诊断文案与出口对位。
pub const NATIVE_CHAIN_NAMES: [&str; 9] = [
    "JinZhiCourseFormTable",
    "JinZhiMtt",
    "WIST",
    "JinZhiHqu",
    "JinZhiXjtu",
    "JinZhiX",
    "JinZhiPost",
    "JinZhiXTable",
    "XMU",
];

/// 基线 :47-49 全空且有异常时 IllegalStateException 的 message:
/// errors.joinToString("\n") { "$name: ${error.message.orEmpty()}" }。
/// errors 由 parse_jz_native_chain_with_errors 产出, 含四路溢出文案。
pub fn failure_message(errors: &[(String, String)]) -> String {
    errors
        .iter()
        .map(|(name, message)| format!("{name}: {message}"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// parseJzNativeChain + (路名, 异常文案) 错误通道。
/// 基线 :42 首个非空即 return 并丢弃已聚合 errors; 四路(Html/X/XTable/Post)的
/// parseWeekTokens .toInt() 溢出中止整路(buildList 抛出, 已积累课程全弃),
/// (路名, "For input string: \"数字串\"") 进入 errors; 其余路 total 无异常产生点。
pub fn parse_jz_native_chain_with_errors(source: &str) -> (Vec<JwCourse>, Vec<(String, String)>) {
    let mut errors: Vec<(String, String)> = Vec::new();
    for (name, parser) in parsers() {
        match parser(source) {
            Ok(courses) if !courses.is_empty() => return (courses, Vec::new()),
            Ok(_) => {}
            Err(message) => errors.push((name.to_string(), message)),
        }
    }
    (Vec::new(), errors)
}

type RouteResult = Result<Vec<JwCourse>, String>;
type Route = fn(&str) -> RouteResult;

fn parsers() -> [(&'static str, Route); 9] {
    [
        (NATIVE_CHAIN_NAMES[0], parse_jz_html_checked),
        (NATIVE_CHAIN_NAMES[1], |s| Ok(parse_jz_mtt(s))),
        (NATIVE_CHAIN_NAMES[2], |s| Ok(parse_jz_wist(s))),
        (NATIVE_CHAIN_NAMES[3], |s| Ok(parse_jz_hqu(s))),
        (NATIVE_CHAIN_NAMES[4], |s| Ok(parse_jz_xjtu(s))),
        (NATIVE_CHAIN_NAMES[5], parse_jz_x_checked),
        (NATIVE_CHAIN_NAMES[6], parse_jz_post_checked),
        (NATIVE_CHAIN_NAMES[7], parse_jz_x_table_checked),
        (NATIVE_CHAIN_NAMES[8], |s| Ok(parse_jz_xmu(s))),
    ]
}

/// WakeUpCompat.parseJzJson(:54-57): root 是 JSONArray → JwXbellsoftParser。
pub fn parse_jz_json(root: &Value) -> Vec<JwCourse> {
    let Value::Array(_) = root else {
        return Vec::new();
    };
    // 基线传 root.toString()(org.json 序列化); xbellsoft 重解析同一数组语义等价。
    xbellsoft::generate(&orgjson::value_to_string(root))
}

// ---------------------------------------------------------------------------
// parseJzSuper(:70-163) — 新强智 Njw2017 SPA。
// ---------------------------------------------------------------------------

pub fn parse_jz_super(source: &str, errors: &mut Vec<String>) -> Vec<JwCourse> {
    let doc = scraper::Html::parse_document(source);
    let Some(wrapper) = html::select_first(&doc, ".el-table__body-wrapper")
        .or_else(|| html::select_first(&doc, "div.el-table__body-wrapper"))
    else {
        errors.push(
            "INV-MARKER-MISS 失败: 未找到 el-table__body-wrapper 容器 (新强智 Njw2017 SPA 主入口)"
                .to_string(),
        );
        return Vec::new();
    };
    let Some(tbody) = html::element_select_first(wrapper, "tbody") else {
        errors.push("INV-TBODY-MISS 失败: el-table__body-wrapper 缺 tbody".to_string());
        return Vec::new();
    };
    let rows = html::element_select(tbody, "tr");
    if rows.is_empty() {
        errors.push("INV-ROW-COUNT 失败: tbody 无 tr 行".to_string());
        return Vec::new();
    }
    if rows.len() < 6 {
        errors.push(format!(
            "INV-ROW-COUNT-WARN: tbody tr 数 {} (<6 行, 仅用于单元测试)",
            rows.len()
        ));
    }
    let default_start_by_row = [1, 3, 6, 8, 10, 13];
    let default_end_by_row = [2, 5, 7, 9, 12, 15];
    static SECTION: OnceLock<Regex> = OnceLock::new();
    let section_re =
        SECTION.get_or_init(|| grammar::match_entire(r"(\d+)(?:\s*[-~至]\s*(\d+))?节"));
    static POSITION: OnceLock<Regex> = OnceLock::new();
    let position_re =
        POSITION.get_or_init(|| grammar::regex(r"(?i)(?:^|;)\s*position\s*:\s*relative\s*(?:;|$)"));
    static PAREN: OnceLock<Regex> = OnceLock::new();
    let paren_re = PAREN.get_or_init(|| grammar::regex(r"[\(（]([^\)）]+)[\)）]"));
    static WEEK_TOKEN: OnceLock<Regex> = OnceLock::new();
    let week_re = WEEK_TOKEN.get_or_init(|| {
        grammar::match_entire(r"(\d{1,2})(?:\s*[-~至]\s*(\d{1,2}))?\s*周?\s*(单|双)?\s*周?")
    });
    let mut out = Vec::new();
    for (row_idx, row) in rows.iter().enumerate() {
        let tds = html::children_tagged(*row, &["td"]);
        if tds.len() < 8 {
            continue;
        }
        let row_label = kotlin_trim(&html::text(tds[0])).to_string();
        let row_sections: Option<(i32, i32)> = section_re
            .captures(&row_label)
            .ok()
            .flatten()
            .and_then(|caps| {
                let g = |i: usize| caps.get(i).map(|m| m.as_str()).unwrap_or("");
                let first = java_parse_int(g(1))?;
                let last = if kotlin_is_blank(g(2)) {
                    Some(first)
                } else {
                    java_parse_int(g(2))
                }?;
                if (1..=EXPLICIT_SCHEDULE_RESOURCE_BOUND).contains(&first)
                    && (first..=EXPLICIT_SCHEDULE_RESOURCE_BOUND).contains(&last)
                {
                    Some((first, last))
                } else {
                    None
                }
            })
            .or_else(|| {
                if kotlin_is_blank(&row_label)
                    && rows.len() == 6
                    && row_idx < default_start_by_row.len()
                {
                    Some((default_start_by_row[row_idx], default_end_by_row[row_idx]))
                } else {
                    None
                }
            });
        // 上方已保证 tds.len() >= 8, take(8).skip(1) 与原先 1..=7 的下标遍历的是同一组列。
        for (col, &td) in tds.iter().enumerate().take(8).skip(1) {
            let course_wrappers: Vec<ElementRef> = html::element_select(td, "div[style]")
                .into_iter()
                .filter(|el| {
                    position_re
                        .is_match(&html::attr(*el, "style"))
                        .unwrap_or(false)
                })
                .collect();
            if course_wrappers.is_empty() {
                continue;
            }
            for wrapper_el in course_wrappers {
                let info = html::children_tagged(wrapper_el, &["div"]);
                if info.len() < 8 {
                    continue;
                }
                let name_raw = kotlin_trim(&html::text(info[3])).to_string();
                if kotlin_is_blank(&name_raw) {
                    continue;
                }
                let name = kotlin_trim(name_raw.strip_prefix('*').unwrap_or(&name_raw)).to_string();
                if kotlin_is_blank(&name) {
                    continue;
                }
                let teacher = kotlin_trim(&html::text(info[4])).to_string();
                let weeks_text = kotlin_trim(&html::text(info[6])).to_string();
                let room = kotlin_trim(&html::text(info[7])).to_string();
                let (start_node, end_node) = if weeks_text.contains('节') {
                    let before = weeks_text.split('(').next().unwrap_or("");
                    let before = before.split('（').next().unwrap_or("");
                    let Some(caps) = section_re.captures(kotlin_trim(before)).ok().flatten() else {
                        continue;
                    };
                    let g = |i: usize| caps.get(i).map(|m| m.as_str()).unwrap_or("");
                    let Some(start) = java_parse_int(g(1)) else {
                        continue;
                    };
                    let end = if kotlin_is_blank(g(2)) {
                        start
                    } else {
                        match java_parse_int(g(2)) {
                            Some(v) => v,
                            None => continue,
                        }
                    };
                    if !(1..=EXPLICIT_SCHEDULE_RESOURCE_BOUND).contains(&start)
                        || !(start..=EXPLICIT_SCHEDULE_RESOURCE_BOUND).contains(&end)
                    {
                        continue;
                    }
                    (start, end)
                } else {
                    match row_sections {
                        Some(pair) => pair,
                        None => continue,
                    }
                };
                let weeks_raw = paren_re
                    .captures(&weeks_text)
                    .ok()
                    .flatten()
                    .and_then(|c| c.get(1).map(|m| m.as_str().to_string()))
                    .unwrap_or_default();
                let mut weeks: Vec<(i32, i32, i32)> = Vec::new();
                for token in weeks_raw.split([',', '，', ';', '；']) {
                    let Some(caps) = week_re.captures(kotlin_trim(token)).ok().flatten() else {
                        continue;
                    };
                    let g = |i: usize| caps.get(i).map(|m| m.as_str()).unwrap_or("");
                    let Some(from) = java_parse_int(g(1)) else {
                        continue;
                    };
                    let to = if kotlin_is_blank(g(2)) {
                        from
                    } else {
                        match java_parse_int(g(2)) {
                            Some(v) => v,
                            None => continue,
                        }
                    };
                    if !(1..=60).contains(&from) || !(from..=60).contains(&to) {
                        continue;
                    }
                    let course_type = match g(3) {
                        "单" => 1,
                        "双" => 2,
                        _ => 0,
                    };
                    weeks.push((from, to, course_type));
                }
                if weeks.is_empty() {
                    continue;
                }
                for (from, to, course_type) in weeks {
                    out.push(JwCourse {
                        course_type,
                        ..JwCourse::new(
                            &name, &room, &teacher, col as i32, start_node, end_node, from, to,
                        )
                    });
                }
            }
        }
    }
    out
}

// ---------------------------------------------------------------------------
// parseJzHtml(:166-208) — WakeUp 6.6.2 CourseFormTable。
// ---------------------------------------------------------------------------

pub fn parse_jz_html(source: &str) -> Vec<JwCourse> {
    // total 旧出口: 溢出视为整路为空(旧行为), native 链走 checked 版。
    parse_jz_html_checked(source).unwrap_or_default()
}

pub fn parse_jz_html_checked(source: &str) -> Result<Vec<JwCourse>, String> {
    let doc = scraper::Html::parse_document(source);
    let table = html::select(&doc, "[id]")
        .into_iter()
        .find(|el| html::id(*el) == "1")
        .or_else(|| html::select_first(&doc, ".CourseFormTable, #CourseFormTable"));
    let Some(table) = table else {
        return Ok(Vec::new());
    };
    let mut occupied_until = [0usize; 7];
    static NBSP_BR: OnceLock<Regex> = OnceLock::new();
    let nbsp_br =
        NBSP_BR.get_or_init(|| grammar::regex(r"(?i)&nbsp;\s*<br\s*/?>|<br\s*/?>\s*&nbsp;"));
    static HR: OnceLock<Regex> = OnceLock::new();
    let hr = HR.get_or_init(|| grammar::regex(r"(?i)<hr\b[^>]*>"));
    static BR: OnceLock<Regex> = OnceLock::new();
    let br = BR.get_or_init(|| grammar::regex(r"(?i)<br\s*/?>|&nbsp;|\u{00a0}"));
    static NODES: OnceLock<Regex> = OnceLock::new();
    let nodes_re = NODES.get_or_init(|| grammar::regex(r"第\s*(\d+)(?:\s*[-~至]\s*(\d+))?\s*节"));
    let mut out = Vec::new();
    for (row_index, row) in html::element_select(table, "tr").into_iter().enumerate() {
        let mut day_index = 0usize;
        for td in html::children_tagged(row, &["td"]) {
            if super::helpers::contains_ignore_case(&html::attr(td, "style"), "center")
                || html::has_class(td, "firstHiddenTd")
            {
                continue;
            }
            if html::has_class(td, "NotFixCourseTableTd") || html::has_class(td, "commentAlign") {
                return Ok(out);
            }
            while day_index < 7 && occupied_until[day_index] > row_index {
                day_index += 1;
            }
            if day_index >= 7 {
                break;
            }
            let day = day_index as i32 + 1;
            let rowspan = java_parse_int(&html::attr(td, "rowspan"))
                .unwrap_or(1)
                .max(1);
            occupied_until[day_index] = row_index + rowspan as usize;
            day_index += 1;
            if kotlin_is_blank(&html::text(td)) {
                continue;
            }
            let inner = html::inner_html(td);
            let normalized = nbsp_br.replace_all(&inner, "<br>");
            for chunk in hr.split(&normalized).filter_map(Result::ok) {
                let mut fields: Vec<String> = br
                    .split(chunk)
                    .filter_map(Result::ok)
                    .map(html::parse_text)
                    .collect();
                while fields.first().map(|s| kotlin_is_blank(s)).unwrap_or(false) {
                    fields.remove(0);
                }
                while fields.last().map(|s| kotlin_is_blank(s)).unwrap_or(false) {
                    fields.pop();
                }
                if fields.len() < 5 {
                    continue;
                }
                let name = kotlin_trim(fields[0].split('[').next().unwrap_or("")).to_string();
                if kotlin_is_blank(&name) {
                    continue;
                }
                let week_index = if unicode_decimal_first(&fields[1]) {
                    1
                } else {
                    2
                };
                let Some(node_index) = (2..=3usize).find(|&i| fields[i].contains('节')) else {
                    continue;
                };
                let Some(caps) = nodes_re.captures(&fields[node_index]).ok().flatten() else {
                    continue;
                };
                let g = |i: usize| caps.get(i).map(|m| m.as_str()).unwrap_or("");
                let Some(from_node) = java_parse_int(g(1)) else {
                    continue;
                };
                let to_node = java_parse_int(g(2)).unwrap_or(from_node);
                if from_node < 1 || to_node < from_node {
                    continue;
                }
                let Some(teacher_index) =
                    (1..=3usize).find(|&i| i != week_index && i != node_index)
                else {
                    continue;
                };
                let after_paren = match fields[node_index].split_once(')') {
                    Some((_, tail)) => tail,
                    None => "",
                };
                let unparen = after_paren
                    .strip_prefix('(')
                    .and_then(|s| s.strip_suffix(')'))
                    .unwrap_or(after_paren);
                let note = kotlin_trim(unparen).to_string();
                for (from, to, course_type) in parse_week_tokens_checked(&fields[week_index])? {
                    if from > 0 && to >= from {
                        out.push(JwCourse {
                            course_type,
                            note: note.clone(),
                            ..JwCourse::new(
                                &name,
                                &fields[4],
                                &fields[teacher_index],
                                day,
                                from_node,
                                to_node,
                                from,
                                to,
                            )
                        });
                    }
                }
            }
        }
    }
    Ok(out)
}

/// Character.isDigit(首字符): JDK17 digit 真值表(U+FFFF 以下), 补充平面数字对课表输入不可达。
fn unicode_decimal_first(s: &str) -> bool {
    let Some(c) = s.chars().next() else {
        return false;
    };
    let mut buf = [0u16; 2];
    let units = c.encode_utf16(&mut buf);
    units.len() == 1 && grammar::char_is_java_digit(units[0])
}

// ---------------------------------------------------------------------------
// parseJzX(:211-234) — data-week 是星期, 不是教学周。
// ---------------------------------------------------------------------------

pub fn parse_jz_x(source: &str) -> Vec<JwCourse> {
    // total 旧出口: 溢出视为整路为空(旧行为), native 链走 checked 版。
    parse_jz_x_checked(source).unwrap_or_default()
}

pub fn parse_jz_x_checked(source: &str) -> Result<Vec<JwCourse>, String> {
    let doc = scraper::Html::parse_document(source);
    let Some(table) = html::select_first(&doc, ".wut_tablex") else {
        return Ok(Vec::new());
    };
    static NBSP: OnceLock<Regex> = OnceLock::new();
    let nbsp = NBSP.get_or_init(|| grammar::regex(r"&nbsp;|\u{00a0}"));
    let mut out = Vec::new();
    for cell in html::element_select(table, "td[data-role][data-week]") {
        let Some(day) = java_parse_int(&html::attr(cell, "data-week")) else {
            continue;
        };
        if !(1..=7).contains(&day) {
            continue;
        }
        for block in html::children(cell) {
            let children = html::children(block);
            if children.len() < 3 {
                continue;
            }
            let raw = html::text(children[1]);
            let after = raw.split('《').nth(1).unwrap_or(&raw);
            let name = kotlin_trim(after.split('》').next().unwrap_or("")).to_string();
            let inner = html::inner_html(children[2]);
            let fields: Vec<&str> = nbsp.split(&inner).filter_map(Result::ok).collect();
            let shift = if fields.get(3).map(|s| s.contains('节')).unwrap_or(false) {
                0usize
            } else {
                1
            };
            if fields.len() < 5 - shift || kotlin_is_blank(&name) {
                continue;
            }
            let Some(nodes) = parse_jz_nodes(&strip_markup(fields[3 - shift])) else {
                continue;
            };
            let teacher = strip_markup(fields[1 - shift]);
            let room = strip_markup(&fields[4 - shift..].join(""));
            for (from, to, course_type) in
                parse_week_tokens_checked(&strip_markup(fields[2 - shift]))?
            {
                if from > 0 && to >= from {
                    out.push(JwCourse {
                        course_type,
                        ..JwCourse::new(&name, &room, &teacher, day, nodes.0, nodes.1, from, to)
                    });
                }
            }
        }
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// parseJzXTable(:237-258) — 重复课名/教师 + 显式安排行。
// ---------------------------------------------------------------------------

pub fn parse_jz_x_table(source: &str) -> Vec<JwCourse> {
    // total 旧出口: 溢出视为整路为空(旧行为), native 链走 checked 版。
    parse_jz_x_table_checked(source).unwrap_or_default()
}

pub fn parse_jz_x_table_checked(source: &str) -> Result<Vec<JwCourse>, String> {
    let doc = scraper::Html::parse_document(source);
    let Some(table) = html::select_first(&doc, ".x-table") else {
        return Ok(Vec::new());
    };
    static BR: OnceLock<Regex> = OnceLock::new();
    let br = BR.get_or_init(|| grammar::regex(r"(?i)<br\s*/?>"));
    let mut out = Vec::new();
    for block in html::element_select(table, "div") {
        if html::children(block)
            .iter()
            .any(|c| c.value().name() == "div")
        {
            continue;
        }
        let inner = html::inner_html(block);
        let fields: Vec<String> = br
            .split(&inner)
            .filter_map(Result::ok)
            .map(strip_markup)
            .collect();
        let count = (fields.len() as i32 - 2).max(0) as usize;
        for i in 0..count {
            if i != 0 && !fields[i].starts_with(',') {
                continue;
            }
            let after = fields[i].split(',').nth(1).unwrap_or(&fields[i]);
            let name = kotlin_trim(after.split('[').next().unwrap_or("")).to_string();
            let arrangement: Vec<String> = fields[i + 2]
                .split('，')
                .map(|s| kotlin_trim(s).to_string())
                .collect();
            if kotlin_is_blank(&name) || arrangement.len() < 4 {
                continue;
            }
            let Some(day) = extract_day(&arrangement[1]) else {
                continue;
            };
            let Some(nodes) = parse_jz_nodes(&arrangement[2]) else {
                continue;
            };
            for (from, to, course_type) in parse_week_tokens_checked(&arrangement[0])? {
                if from > 0 && to >= from {
                    out.push(JwCourse {
                        course_type,
                        ..JwCourse::new(
                            &name,
                            arrangement.last().unwrap(),
                            &fields[i + 1],
                            day,
                            nodes.0,
                            nodes.1,
                            from,
                            to,
                        )
                    });
                }
            }
        }
    }
    Ok(distinct_courses(out))
}

/// WakeUpCompat.parseJzNodes(:260-275) — 阿拉伯/中文节次。
fn parse_jz_nodes(text: &str) -> Option<(i32, i32)> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| {
        grammar::match_entire(
            r"第?\s*([0-9一二三四五六七八九十]+)\s*节?(?:\s*[-~至]\s*第?\s*([0-9一二三四五六七八九十]+)\s*节?)?",
        )
    });
    let caps = re.captures(kotlin_trim(text)).ok().flatten()?;
    let g = |i: usize| caps.get(i).map(|m| m.as_str()).unwrap_or("");
    fn number(value: &str) -> Option<i32> {
        if let Some(n) = java_parse_int(value) {
            return Some(n);
        }
        let digit = |c: char| -> Option<i32> {
            match c {
                '一' => Some(1),
                '二' => Some(2),
                '三' => Some(3),
                '四' => Some(4),
                '五' => Some(5),
                '六' => Some(6),
                '七' => Some(7),
                '八' => Some(8),
                '九' => Some(9),
                _ => None,
            }
        };
        if value == "十" {
            return Some(10);
        }
        if value == "二十" {
            return Some(20);
        }
        if let Some(rest) = value.strip_prefix('十') {
            // digit[value.drop(1)]: Map 按整串键查, 多字符 rest 一律 None。
            let mut chars = rest.chars();
            let first = chars.next()?;
            if chars.next().is_some() {
                return None;
            }
            return digit(first).map(|d| d + 10);
        }
        let mut chars = value.chars();
        let first = chars.next()?;
        if chars.next().is_some() {
            return None;
        }
        digit(first)
    }
    let first = number(g(1))?;
    let last = if g(2).is_empty() {
        first
    } else {
        number(g(2))?
    };
    if first > 0 && last >= first {
        Some((first, last))
    } else {
        None
    }
}

// ---------------------------------------------------------------------------
// parseJzMttLayout(:277-343) — COMMA/HQU/XJTU 三布局互斥。
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq)]
enum JzMttLayout {
    Comma,
    Hqu,
    Xjtu,
}

pub fn parse_jz_mtt(source: &str) -> Vec<JwCourse> {
    parse_jz_mtt_layout(source, JzMttLayout::Comma)
}

fn parse_jz_hqu(source: &str) -> Vec<JwCourse> {
    parse_jz_mtt_layout(source, JzMttLayout::Hqu)
}

fn parse_jz_xjtu(source: &str) -> Vec<JwCourse> {
    parse_jz_mtt_layout(source, JzMttLayout::Xjtu)
}

fn parse_jz_mtt_layout(source: &str, layout: JzMttLayout) -> Vec<JwCourse> {
    let doc = scraper::Html::parse_document(&source.replace("divclass=", "div class="));
    let Some(table) = html::select_first(&doc, ".wut_table") else {
        return Vec::new();
    };
    static NBSP: OnceLock<Regex> = OnceLock::new();
    let nbsp = NBSP.get_or_init(|| grammar::regex(r"&nbsp;|\u{00a0}"));
    static HEAD_WEEKS: OnceLock<Regex> = OnceLock::new();
    let head_weeks = HEAD_WEEKS.get_or_init(|| grammar::regex(r"\d周"));
    static SPACE: OnceLock<Regex> = OnceLock::new();
    let space = SPACE.get_or_init(|| grammar::regex(r"\s+"));
    static BRACKET_ID: OnceLock<Regex> = OnceLock::new();
    let bracket_id = BRACKET_ID.get_or_init(|| grammar::match_entire(r"\[\d+]"));
    static BRACKET_PREFIX: OnceLock<Regex> = OnceLock::new();
    let bracket_prefix = BRACKET_PREFIX.get_or_init(|| grammar::regex(r"^\[\d+]\s*"));
    static CREDIT: OnceLock<Regex> = OnceLock::new();
    let credit_re = CREDIT.get_or_init(|| grammar::regex(r"\(([0-9.]+)学分\)"));
    let mut out = Vec::new();
    for cell in html::element_select(table, "td") {
        for item in html::element_select(cell, ".mtt_arrange_item") {
            let Some(name_element) = html::element_select_first(item, ".mtt_item_kcmc") else {
                continue;
            };
            let inner = html::inner_html(name_element);
            let heading: Vec<String> = nbsp
                .split(&inner)
                .filter_map(Result::ok)
                .map(strip_markup)
                .collect();
            let heading_weeks = heading
                .iter()
                .find(|h| head_weeks.is_match(h).unwrap_or(false));
            let Some(room_el) = html::element_select_first(item, ".mtt_item_room") else {
                continue;
            };
            let room_text = kotlin_trim(&html::text(room_el)).to_string();
            let space_layout = !room_text.contains(',') && heading_weeks.is_none();
            let item_layout = if heading_weeks.is_some() {
                JzMttLayout::Xjtu
            } else if space_layout {
                JzMttLayout::Hqu
            } else {
                JzMttLayout::Comma
            };
            if item_layout != layout {
                continue;
            }
            let arrangement: Vec<String> = if space_layout {
                space
                    .split(&room_text)
                    .filter_map(Result::ok)
                    .map(|s| s.to_string())
                    .collect()
            } else {
                room_text.split(',').map(|s| s.to_string()).collect()
            };
            let fields: Vec<String> = arrangement
                .iter()
                .map(|s| kotlin_trim(s).to_string())
                .collect();
            let day_index = fields
                .iter()
                .position(|f| f.starts_with("星期"))
                .map(|p| p as i32)
                .unwrap_or(-1);
            let day = match java_parse_int(&html::attr(cell, "data-week")) {
                Some(d) => d,
                None => match if day_index >= 0 {
                    fields.get(day_index as usize)
                } else {
                    None
                }
                .and_then(|f| extract_day(f))
                {
                    Some(d) => d,
                    None => continue,
                },
            };
            let node_index = fields
                .iter()
                .position(|f| f.contains('节') && parse_jz_nodes(f).is_some())
                .map(|p| p as i32)
                .unwrap_or(-1);
            let nodes = if node_index >= 0 {
                parse_jz_nodes(&fields[node_index as usize])
            } else {
                let from = java_parse_int(&html::attr(cell, "data-begin-unit"));
                let to = java_parse_int(&html::attr(cell, "data-end-unit"));
                match (from, to) {
                    (Some(f), Some(t)) if f > 0 && t >= f => Some((f, t)),
                    _ => None,
                }
            };
            let Some(nodes) = nodes else { continue };
            if !(1..=7).contains(&day) {
                continue;
            }
            let own_name = kotlin_trim(&html::own_text(name_element)).to_string();
            let mut name = if heading_weeks.is_some() {
                let first = fields.first().map(String::as_str).unwrap_or("");
                kotlin_trim(first.split(' ').nth(1).unwrap_or(first)).to_string()
            } else if bracket_id.is_match(&own_name).unwrap_or(false) {
                html::children(name_element)
                    .first()
                    .map(|c| html::text(*c))
                    .unwrap_or_default()
            } else {
                bracket_prefix.replace(&own_name, "").to_string()
            };
            let credit_match = if space_layout {
                credit_re.captures(&name).ok().flatten()
            } else {
                None
            };
            let credit = credit_match
                .as_ref()
                .and_then(|c| c.get(1))
                .and_then(|m| super::ecupl_script::java_parse_float(m.as_str()))
                .filter(|v| v.is_finite())
                .unwrap_or(0.0);
            if let Some(c) = &credit_match {
                if let Some(whole) = c.get(0) {
                    name = kotlin_trim(&format!(
                        "{}{}",
                        &name[..whole.start()],
                        &name[whole.end()..]
                    ))
                    .to_string();
                }
            }
            if kotlin_is_blank(&name) {
                continue;
            }
            let teacher = if heading_weeks.is_some() {
                let last = heading.last().map(String::as_str).unwrap_or("");
                kotlin_trim(last.split('[').next().unwrap_or("")).to_string()
            } else {
                // item.select(".mtt_item_jxbmc").text() = Elements.text() 各元素 join " "。
                let texts: Vec<String> = html::element_select(item, ".mtt_item_jxbmc")
                    .into_iter()
                    .map(html::text)
                    .collect();
                kotlin_trim(&texts.join(" ")).to_string()
            };
            let week_end = if day_index >= 0 {
                day_index
            } else {
                node_index
            };
            let weeks: String = if let Some(hw) = heading_weeks {
                hw.clone()
            } else if space_layout {
                let dropped: &[String] = if fields.len() <= 1 {
                    &[]
                } else {
                    &fields[1..fields.len() - 1]
                };
                dropped.join(",")
            } else if week_end > 0 {
                fields[..week_end as usize].join(",")
            } else if day_index < 0 && node_index < 0 {
                fields[..fields.len().saturating_sub(1)].join(",")
            } else {
                continue;
            };
            let room = if space_layout {
                fields.first().cloned().unwrap_or_default()
            } else if day_index >= 0 && fields.len() as i32 - day_index > 3 {
                fields[fields.len() - 2].clone()
            } else {
                fields.last().cloned().unwrap_or_default()
            };
            for (from, to, course_type) in parse_mtt_weeks(&weeks) {
                if from > 0 && to >= from {
                    out.push(JwCourse {
                        course_type,
                        credit,
                        ..JwCourse::new(&name, &room, &teacher, day, nodes.0, nodes.1, from, to)
                    });
                }
            }
        }
    }
    out
}

/// WakeUpCompat.parseMttWeeks(:345-360) — 任一 token 失败整串作废。
fn parse_mtt_weeks(value: &str) -> Vec<(i32, i32, i32)> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| {
        grammar::match_entire(r"第?([0-9]+)(?:-([0-9]+))?([单双])?周?(?:\(([单双])周?\))?")
    });
    let mut result = Vec::new();
    for raw in value.split([',', '，']) {
        let token = kotlin_trim(raw).replace('（', "(").replace('）', ")");
        let Some(caps) = re.captures(&token).ok().flatten() else {
            return Vec::new();
        };
        let g = |i: usize| caps.get(i).map(|m| m.as_str()).unwrap_or("");
        let Some(first) = java_parse_int(g(1)) else {
            return Vec::new();
        };
        let last_text = if g(2).is_empty() { g(1) } else { g(2) };
        let Some(last) = java_parse_int(last_text) else {
            return Vec::new();
        };
        if first < 1 || last < first {
            return Vec::new();
        }
        let mut markers: Vec<&str> = Vec::new();
        for m in [g(3), g(4)] {
            if !m.is_empty() && !markers.contains(&m) {
                markers.push(m);
            }
        }
        if markers.len() > 1 {
            return Vec::new();
        }
        let parity = match markers.first().copied() {
            Some("单") => 1,
            Some("双") => 2,
            _ => 0,
        };
        result.push((first, last, parity));
    }
    result
}

// ---------------------------------------------------------------------------
// parseJzPost(:363-394) — jz.OooO0o 字段序按 DEX。
// ---------------------------------------------------------------------------

pub fn parse_jz_post(source: &str) -> Vec<JwCourse> {
    // total 旧出口: 溢出视为整路为空(旧行为), native 链走 checked 版。
    parse_jz_post_checked(source).unwrap_or_default()
}

pub fn parse_jz_post_checked(source: &str) -> Result<Vec<JwCourse>, String> {
    let doc = scraper::Html::parse_document(source);
    let Some(table) = html::select_first(&doc, "[id^=jsTbl_], table.MsoNormalTable.mtt_table")
    else {
        return Ok(Vec::new());
    };
    static HIDDEN: OnceLock<Regex> = OnceLock::new();
    let hidden = HIDDEN.get_or_init(|| grammar::regex(r"(?i)display\s*:\s*none"));
    let mut out = Vec::new();
    for cell in html::element_select(table, "td[xq][jc]") {
        if hidden.is_match(&html::attr(cell, "style")).unwrap_or(false) {
            continue;
        }
        let Some(day) = java_parse_int(kotlin_trim(&html::attr(cell, "xq"))) else {
            continue;
        };
        let Some(node) = java_parse_int(kotlin_trim(&html::attr(cell, "jc"))) else {
            continue;
        };
        let span = java_parse_int(kotlin_trim(&html::attr(cell, "rowspan"))).unwrap_or(1);
        if !(1..=7).contains(&day) || node < 1 || span < 1 {
            continue;
        }
        for item in html::element_select(cell, ".arrage") {
            let raw_fields: Vec<String> = html::children(item)
                .into_iter()
                .map(|c| kotlin_trim(&html::text(c)).to_string())
                .collect();
            let fields: Vec<String> = if raw_fields
                .first()
                .map(|f| ["", "本", "研", "本研"].contains(&f.as_str()))
                .unwrap_or(false)
            {
                raw_fields[1..].to_vec()
            } else {
                raw_fields
            };
            if fields.len() < 3 {
                continue;
            }
            let name = kotlin_trim(fields[1].split('(').next().unwrap_or("")).to_string();
            if kotlin_is_blank(&name) {
                continue;
            }
            let mode = fields.get(3).cloned().unwrap_or_default();
            let teacher = if mode == "面授讲课" {
                // substringAfterLast('(', ""): 无 '(' 返回缺省空串。
                fields[0]
                    .rsplit_once('(')
                    .map(|(_, tail)| tail.split(')').next().unwrap_or("").to_string())
                    .unwrap_or_default()
            } else {
                fields[2].clone()
            };
            let room = if mode == "面授讲课" {
                fields[2].clone()
            } else {
                mode.clone()
            };
            let weeks_text = fields[0]
                .split([',', '，', '、', '\\'])
                .map(|token| {
                    let parity = if token.contains('单') {
                        "单"
                    } else if token.contains('双') {
                        "双"
                    } else {
                        ""
                    };
                    format!(
                        "{}{}",
                        token.split('(').next().unwrap_or("").replace('研', ""),
                        parity
                    )
                })
                .collect::<Vec<_>>()
                .join(",");
            for (from, to, course_type) in parse_week_tokens_checked(&weeks_text)? {
                if from > 0 && to >= from {
                    out.push(JwCourse {
                        course_type,
                        ..JwCourse::new(
                            &name,
                            &room,
                            &teacher,
                            day,
                            node,
                            node + span - 1,
                            from,
                            to,
                        )
                    });
                }
            }
        }
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// parseJzWist(:397-432) + mergeAdjacentJzNodes(:434-449)。
// ---------------------------------------------------------------------------

pub fn parse_jz_wist(source: &str) -> Vec<JwCourse> {
    static NUMERIC: OnceLock<Regex> = OnceLock::new();
    let numeric = NUMERIC.get_or_init(|| grammar::match_entire(r"(中?[1-9]\d?)(-(中?[1-9]\d?))?"));
    static ROOM_RE: OnceLock<Regex> = OnceLock::new();
    let room_re = ROOM_RE.get_or_init(|| grammar::regex(r"实验室|教室|机房"));
    let node = |value: &str| -> Option<i32> {
        match value {
            "中1" => Some(5),
            "中2" => Some(6),
            _ => java_parse_int(value),
        }
    };
    let doc = scraper::Html::parse_document(source);
    let mut out = Vec::new();
    for cell in html::select(&doc, "td[data-role=item]") {
        let Some(day) = java_parse_int(&html::attr(cell, "data-week")) else {
            continue;
        };
        if !(1..=7).contains(&day) {
            continue;
        }
        for item in html::element_select(cell, "div.mtt_arrange_item") {
            let name = html::element_select_first(item, ".mtt_item_kcmc")
                .map(|el| kotlin_trim(&html::own_text(el)).to_string())
                .unwrap_or_default();
            if kotlin_is_blank(&name) {
                continue;
            }
            let teacher = html::element_select_first(item, ".mtt_item_jxbmc")
                .map(|el| kotlin_trim(&html::text(el)).to_string())
                .unwrap_or_default();
            let Some(room_el) = html::element_select_first(item, ".mtt_item_room") else {
                continue;
            };
            let fields: Vec<String> = html::text(room_el)
                .split([',', '，'])
                .map(|s| kotlin_trim(s).to_string())
                .collect();
            let explicit_start = java_parse_int(&html::attr(cell, "data-begin-unit"));
            let explicit_end = java_parse_int(&html::attr(cell, "data-end-unit"));
            let nodes = match (explicit_start, explicit_end) {
                (Some(s), Some(e)) => (s, e),
                _ => {
                    let Some(token) = fields.iter().find(|f| numeric.is_match(f).unwrap_or(false))
                    else {
                        continue;
                    };
                    let bounds: Vec<&str> = token.split('-').collect();
                    let Some(first) = node(bounds[0]) else {
                        continue;
                    };
                    let Some(last) = node(bounds[bounds.len() - 1]) else {
                        continue;
                    };
                    (first, last)
                }
            };
            if nodes.0 < 1 || nodes.1 < nodes.0 {
                continue;
            }
            let rooms: Vec<&String> = fields
                .iter()
                .filter(|f| !f.contains('周') && !numeric.is_match(f).unwrap_or(false))
                .collect();
            let room = rooms
                .iter()
                .find(|r| room_re.is_match(r).unwrap_or(false))
                .or_else(|| rooms.first())
                .map(|s| s.to_string())
                .unwrap_or_default();
            let weeks_text = fields
                .iter()
                .filter(|f| f.contains('周'))
                .cloned()
                .collect::<Vec<_>>()
                .join(",");
            let mut weeks: Vec<i32> = Vec::new();
            for (from, to, course_type) in school_week_ranges(&weeks_text, false) {
                if from < 1 || to < from {
                    continue;
                }
                for w in from..=to {
                    if (course_type == 0 || w % 2 == course_type % 2) && !weeks.contains(&w) {
                        weeks.push(w);
                    }
                }
            }
            weeks.sort_unstable();
            for week in weeks {
                out.push(JwCourse::new(
                    &name, &room, &teacher, day, nodes.0, nodes.1, week, week,
                ));
            }
        }
    }
    merge_adjacent_jz_nodes(distinct_courses(out))
}

/// mergeAdjacentJzNodes(:434-449): groupBy copy(startNode=0,endNode=0),
/// 组内按 startNode 稳定排序, startNode <= prev.endNode+1 合并。
fn merge_adjacent_jz_nodes(courses: Vec<JwCourse>) -> Vec<JwCourse> {
    use indexmap::IndexMap;
    let key_of = |c: &JwCourse| {
        (
            c.name.clone(),
            c.room.clone(),
            c.teacher.clone(),
            c.day,
            c.start_week,
            c.end_week,
            c.course_type,
            c.start_time.clone(),
            c.end_time.clone(),
            c.credit.to_bits(),
            c.note.clone(),
        )
    };
    let mut groups: IndexMap<_, Vec<JwCourse>> = IndexMap::new();
    for c in courses {
        groups.entry(key_of(&c)).or_default().push(c);
    }
    let mut out = Vec::new();
    for (_, mut group) in groups {
        group.sort_by_key(|c| c.start_node);
        let mut current: Option<JwCourse> = None;
        for course in group {
            match current.take() {
                Some(previous) if (course.start_node as i64) <= (previous.end_node as i64) + 1 => {
                    current = Some(JwCourse {
                        end_node: previous.end_node.max(course.end_node),
                        ..previous
                    });
                }
                Some(previous) => {
                    out.push(previous);
                    current = Some(course);
                }
                None => current = Some(course),
            }
        }
        if let Some(c) = current {
            out.push(c);
        }
    }
    out
}

// ---------------------------------------------------------------------------
// parseJzXmu(:452-470) + xmuRows(:472-478) — SKZC 无第零周占位。
// ---------------------------------------------------------------------------

pub fn parse_jz_xmu(source: &str) -> Vec<JwCourse> {
    let Some(rows) = xmu_rows(source) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (i, row) in rows.iter().enumerate() {
        let _ = i;
        let Some(map) = row.as_object() else { continue };
        let name = orgjson::opt_string(map, "KCM");
        let Some(day) = first_int(map, &["SKXQ"]) else {
            continue;
        };
        let Some(from_node) = first_int(map, &["KSJC"]) else {
            continue;
        };
        let Some(to_node) = first_int(map, &["JSJC"]) else {
            continue;
        };
        if kotlin_is_blank(&name) || !(1..=7).contains(&day) || from_node < 1 || to_node < from_node
        {
            continue;
        }
        let skdd = orgjson::opt_string(map, "SKDD");
        let room = if kotlin_is_blank(&skdd) {
            orgjson::opt_string(map, "YPSJDD")
        } else {
            skdd
        };
        let bitmap = orgjson::opt_string(map, "SKZC");
        if bitmap.chars().any(|c| c != '0' && c != '1') {
            continue;
        }
        for (index, bit) in bitmap.chars().enumerate() {
            if bit == '1' {
                let week = index as i32 + 1;
                out.push(JwCourse::new(
                    &name,
                    &room,
                    &orgjson::opt_string(map, "SKJS"),
                    day,
                    from_node,
                    to_node,
                    week,
                    week,
                ));
            }
        }
    }
    out
}

pub fn xmu_rows(source: &str) -> Option<Vec<Value>> {
    let literal = script::find(source, |literal| {
        let Value::Array(items) = &literal.value else {
            return false;
        };
        items.iter().any(|row| {
            row.as_object()
                .map(|map| {
                    ["KCM", "SKXQ", "KSJC", "JSJC", "SKZC"]
                        .iter()
                        .all(|k| map.contains_key(*k))
                })
                .unwrap_or(false)
        })
    })?;
    match literal.value {
        Value::Array(items) => Some(items),
        _ => None,
    }
}
