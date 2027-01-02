//! JwUcasParser.kt(458 行, b356e2349)直译: 国科大选课系统三路径课表。
//! JSON 路径 courseTimeList 位图(courseWeek 低位周次/courseTime 高位 dayBits
//! ldiex 字典+低 12bit 节次位图); HTML 详情路径 .mc-body 面板三行一组
//! (上课时间/地点/周次, 顿号枚举 1..366); HTML 网格路径 节次/星期 表头+
//! coursetime 链接, 详情段仅 enrich 周次教室(网格权威, 无详情不造课);
//! splitWeekRuns 步长切段; UcasDetailFetch 纯编排面 enrich_with/combine 对位
//! (HTTP fetchOne 宿主层记档)。

use std::collections::BTreeSet;

use indexmap::IndexMap;
use scraper::{ElementRef, Html};
use serde_json::Value;

use sleepy_core::wakeup::compat::html as ch;

use crate::bounds::EXPLICIT_SCHEDULE_RESOURCE_BOUND;
use crate::course::Course;
use crate::script::json as script_json;

use super::common as c;

/// 组合源详情页分段标记(:44-45)。
pub const DETAIL_MARKER_OPEN: &str = "<!--sleepy-ucas-detail:";
pub const DETAIL_MARKER_CLOSE: &str = "<!--/sleepy-ucas-detail-->";

/// UCAS 详情站 host(:48)。
pub const DETAIL_HOST: &str = "https://xkcts.ucas.ac.cn:8443";

/// 课程周次类型契约(:68-70)。
pub const TYPE_DEFAULT: i32 = 0;
pub const TYPE_ODD: i32 = 1;
pub const TYPE_EVEN: i32 = 2;

const DETAIL_URL_ABS: &str = r#"https?://[^\s"'<>]+/course/coursetime/\d+"#;
const DETAIL_URL_REL: &str = r#"["'\s](/course/coursetime/\d+)"#;
const DETAIL_SECTION_RE: &str =
    r"(?s)<!--sleepy-ucas-detail:(.*?)-->(.*?)<!--/sleepy-ucas-detail-->";
const DETAIL_TIME_RE: &str =
    r"^星期\s*([一二三四五六日天])\s*[：:]\s*第?\s*([\d、，,\s\-–—~至]+?)\s*节[。.]?$";
const HTML_COMMENT_RE: &str = r"(?s)<!--.*?-->";
const NUM_TOKEN: &str = r"(\d+)\s*(?:[-–—~至]\s*(\d+))?";
const ID_PATTERN: &str = r"/course/coursetime/(\d+)";
const NAME_PATTERN: &str = r"^课程名称\s*[：:]\s*(.+)$";

/// DAY_BITS(:56-65): ldiex 字典 hardcode。
fn day_bits_lookup(bits: &str) -> Option<i32> {
    match bits {
        "10" | "11" => Some(1),
        "100" => Some(2),
        "110" => Some(3),
        "1000" => Some(4),
        "1010" => Some(5),
        "1100" => Some(6),
        "1110" => Some(7),
        _ => None,
    }
}

/// DAY_NAMES(:110-112)。
fn day_name_lookup(suffix: &str) -> Option<i32> {
    match suffix {
        "一" => Some(1),
        "二" => Some(2),
        "三" => Some(3),
        "四" => Some(4),
        "五" => Some(5),
        "六" => Some(6),
        "日" | "天" => Some(7),
        _ => None,
    }
}

/// extractDetailUrls(:80-87): 绝对+相对去重保序。
pub fn extract_detail_urls(grid_html: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for m in c::java_regex(DETAIL_URL_ABS)
        .find_iter(grid_html)
        .filter_map(|m| m.ok())
    {
        let url = m.as_str().to_string();
        if !found.contains(&url) {
            found.push(url);
        }
    }
    for m in c::java_regex(DETAIL_URL_REL)
        .captures_iter(grid_html)
        .filter_map(|m| m.ok())
    {
        let url = format!("{}{}", DETAIL_HOST, &m[1]);
        if !found.contains(&url) {
            found.push(url);
        }
    }
    found
}

/// detailSections(:90-91): 每个详情页段的 HTML(标记内 URL 不参与解析)。
pub fn detail_sections(source: &str) -> Vec<String> {
    c::java_regex(DETAIL_SECTION_RE)
        .captures_iter(source)
        .filter_map(|m| m.ok())
        .map(|m| m[2].to_string())
        .collect()
}

/// parseNumberList(:124-135): 顿号/逗号分段, 纯数字或范围 token,
/// 任一 token 失败整体空; 1..366 界; distinct sorted。
pub fn parse_number_list(text: &str) -> Vec<i32> {
    let mut out: Vec<i32> = Vec::new();
    for token in text.split(['、', '，', ',']) {
        let Some(groups) = c::match_entire(NUM_TOKEN, c::trim(token)) else {
            return Vec::new();
        };
        let Some(a) = c::to_int(&groups[1]) else {
            return Vec::new();
        };
        let b_text = if groups[2].is_empty() {
            &groups[1]
        } else {
            &groups[2]
        };
        let Some(b) = c::to_int(b_text) else {
            return Vec::new();
        };
        if !(1..=366).contains(&a) || !(a..=366).contains(&b) {
            return Vec::new();
        }
        for w in a..=b {
            out.push(w);
        }
    }
    out.into_iter()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

/// nodeSegments(:137-146): 1..366 界, distinct sorted 相邻合并。
fn node_segments(nodes: &[i32]) -> Vec<(i32, i32)> {
    if nodes.is_empty()
        || nodes
            .iter()
            .any(|it| !(1..=EXPLICIT_SCHEDULE_RESOURCE_BOUND).contains(it))
    {
        return Vec::new();
    }
    let ordered: Vec<i32> = nodes
        .iter()
        .copied()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let mut result: Vec<(i32, i32)> = Vec::new();
    for node in ordered {
        match result.last_mut() {
            Some(last) if node == last.1 + 1 => last.1 = node,
            _ => result.push((node, node)),
        }
    }
    result
}

/// 单个时间块(:445-451 DetailBlock)。
#[derive(Debug, Clone, PartialEq)]
pub struct DetailBlock {
    pub day: i32,
    pub start_node: i32,
    pub end_node: i32,
    pub room: String,
    pub weeks: Vec<i32>,
}

/// 详情页模型(:442 DetailPage)。
#[derive(Debug, Clone, PartialEq)]
pub struct DetailPage {
    pub course_name: String,
    pub blocks: Vec<DetailBlock>,
}

/// parseDetailPages(:148-153): .mc-body 面板逐个; 无面板整页一次。
pub fn parse_detail_pages(html: &str) -> Vec<DetailPage> {
    let doc = Html::parse_document(html);
    let panels = ch::select(&doc, ".mc-body");
    if panels.is_empty() {
        parse_detail_page(html).into_iter().collect()
    } else {
        panels
            .into_iter()
            .filter_map(|panel| parse_detail_page(&panel.html()))
            .collect()
    }
}

/// splitWeekRuns(:164-186): 步长 1 每周/步长 2 单双/切换与缺口断段。
pub fn split_week_runs(weeks: &[i32]) -> Vec<(i32, i32, i32)> {
    let sorted: Vec<i32> = weeks
        .iter()
        .copied()
        .filter(|it| *it > 0)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    if sorted.is_empty() {
        return Vec::new();
    }
    let mut runs: Vec<(i32, i32, i32)> = Vec::new();
    let mut run_start = 0;
    let mut prev = 0;
    let mut step = 0;
    let flush = |run_start: i32, prev: i32, step: i32, runs: &mut Vec<(i32, i32, i32)>| {
        if run_start == 0 {
            return;
        }
        let ty = if step == 2 {
            if run_start % 2 == 1 {
                TYPE_ODD
            } else {
                TYPE_EVEN
            }
        } else {
            TYPE_DEFAULT
        };
        runs.push((run_start, prev, ty));
    };
    for w in sorted {
        if run_start == 0 {
            run_start = w;
            prev = w;
            step = 0;
        } else if w == prev + 1 && step != 2 {
            prev = w;
            step = 1;
        } else if w == prev + 2 && step != 1 {
            prev = w;
            step = 2;
        } else {
            flush(run_start, prev, step, &mut runs);
            run_start = w;
            prev = w;
            step = 0;
        }
    }
    flush(run_start, prev, step, &mut runs);
    runs
}

/// parseDetailPage(:193-243): 课程名称 p 形态/th-td 形态; 三行一组状态机。
pub fn parse_detail_page(html: &str) -> Option<DetailPage> {
    let doc = Html::parse_document(html);
    let name = ch::select(&doc, "p")
        .into_iter()
        .filter_map(|p| {
            let text = c::trim(&ch::text(p)).to_string();
            c::match_entire(NAME_PATTERN, &text).map(|groups| c::trim(&groups[1]).to_string())
        })
        .next()
        .or_else(|| {
            ch::select(&doc, "tr")
                .into_iter()
                .filter_map(|tr| {
                    let th = ch::element_select_first(tr, "th")
                        .map(|el| c::trim(&ch::text(el)).to_string());
                    if th.as_deref() == Some("课程名称") {
                        ch::element_select_first(tr, "td")
                            .map(|el| c::trim(&ch::text(el)).to_string())
                    } else {
                        None
                    }
                })
                .next()
        })?;
    if c::is_blank(&name) {
        return None;
    }
    let mut blocks: Vec<DetailBlock> = Vec::new();
    let mut pending_day = 0;
    let mut pending_nodes: Vec<i32> = Vec::new();
    let mut pending_room = String::new();
    let mut pending_valid = false;
    for tr in ch::select(&doc, "tr") {
        let th = ch::element_select_first(tr, "th").map(|el| c::trim(&ch::text(el)).to_string());
        let td = ch::element_select_first(tr, "td")
            .map(|el| c::trim(&ch::text(el)).to_string())
            .unwrap_or_default();
        match th.as_deref() {
            Some("上课时间") => {
                let m = c::regex_find_java_dollar(DETAIL_TIME_RE, &td);
                let nodes = m
                    .as_ref()
                    .map(|(_, groups, _, _)| parse_number_list(&groups[2]))
                    .unwrap_or_default();
                pending_day = m
                    .as_ref()
                    .and_then(|(_, groups, _, _)| day_name_lookup(&groups[1]))
                    .unwrap_or(0);
                pending_nodes = nodes.clone();
                pending_room = String::new();
                pending_valid = pending_day > 0 && !node_segments(&nodes).is_empty();
            }
            Some("上课地点") => {
                if pending_valid {
                    pending_room = td;
                }
            }
            Some("上课周次") => {
                if pending_valid {
                    let weeks: Vec<i32> = parse_number_list(&td)
                        .into_iter()
                        .filter(|it| *it > 0)
                        .collect();
                    if !weeks.is_empty() && !pending_nodes.is_empty() {
                        for (first, last) in node_segments(&pending_nodes) {
                            blocks.push(DetailBlock {
                                day: pending_day,
                                start_node: first,
                                end_node: last,
                                room: pending_room.clone(),
                                weeks: weeks.clone(),
                            });
                        }
                    }
                }
                pending_valid = false;
            }
            _ => {}
        }
    }
    if blocks.is_empty() {
        return None;
    }
    Some(DetailPage {
        course_name: name,
        blocks,
    })
}

/// generateCourseList(:245-247)。
pub fn generate(source: &str) -> Vec<Course> {
    match parse_json(source) {
        Some(courses) => courses,
        None => parse_html(source),
    }
}

/// confidence(:249-258)。
pub fn confidence(source: &str) -> i32 {
    if !parse_detail_pages(source).is_empty() {
        100
    } else if source.contains("\"courseTimeList\"") && source.contains("\"selectedCourse\"") {
        95
    } else if source.contains("个人课表") && source.contains("/course/coursetime/") {
        90
    } else {
        0
    }
}

/// matchedFeatures(:260-266)。
pub fn matched_features(source: &str) -> Vec<String> {
    let mut hits = Vec::new();
    if !parse_detail_pages(source).is_empty() {
        hits.push("ucas:explicit-detail".to_string());
    }
    if source.contains("\"courseTimeList\"") {
        hits.push("json:courseTimeList".to_string());
    }
    if source.contains("\"selectedCourse\"") {
        hits.push("json:selectedCourse".to_string());
    }
    if source.contains("个人课表") {
        hits.push("title:个人课表".to_string());
    }
    if source.contains("/course/coursetime/") {
        hits.push("href:/course/coursetime/".to_string());
    }
    hits
}

/// optIntOrNull(:456-457): has&&!isNull → optString trim toIntOrNull。
fn opt_int_or_null(map: &serde_json::Map<String, Value>, key: &str) -> Option<i32> {
    match map.get(key) {
        None | Some(Value::Null) => None,
        Some(_) => c::to_int(c::trim(&c::opt_string(map, key))),
    }
}

/// parseJson(:273-306)。
fn parse_json(source: &str) -> Option<Vec<Course>> {
    let list = extract_course_time_list(source)?;
    let mut result: Vec<Course> = Vec::new();
    for item in &list {
        let Some(obj) = item.as_object() else {
            continue;
        };
        let name = c::trim(&c::opt_string(obj, "courseName")).to_string();
        let place = c::trim(&c::opt_string(obj, "coursePlace")).to_string();
        let Some(week_int) = opt_int_or_null(obj, "courseWeek") else {
            continue;
        };
        let Some(time_int) = opt_int_or_null(obj, "courseTime") else {
            continue;
        };
        if c::is_blank(&name) {
            continue;
        }
        let weeks = decode_weeks(week_int);
        if weeks.is_empty() {
            continue;
        }
        let Some((day, nodes)) = decode_time(time_int) else {
            continue;
        };
        for (start_node, end_node) in node_segments(&nodes) {
            for &(sw, ew, ty) in &split_week_runs(&weeks) {
                let mut course = Course::new(&name, &place, "", day, start_node, end_node, sw, ew);
                course.course_type = ty;
                result.push(course);
            }
        }
    }
    Some(result)
}

/// extractCourseTimeList(:313-322): 剥注释; [ 开头 JSONArray;
/// 否则 JwScriptJson.find 挑 courseTimeList 数组字面量。
fn extract_course_time_list(raw: &str) -> Option<Vec<Value>> {
    let stripped = c::java_regex(HTML_COMMENT_RE).replace_all(raw, "");
    let trimmed = c::trim(&stripped);
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.starts_with('[') {
        return crate::orgjson::strict_array(trimmed);
    }
    let literal = script_json::find(trimmed, |lit| {
        lit.value
            .as_object()
            .and_then(|o| o.get("courseTimeList"))
            .map(Value::is_array)
            .unwrap_or(false)
    })?;
    literal
        .value
        .as_object()?
        .get("courseTimeList")?
        .as_array()
        .cloned()
}

/// decodeWeeks(:328-339): 位图 bit=1 → 1-indexed 周次。
fn decode_weeks(week_int: i32) -> Vec<i32> {
    if week_int <= 0 {
        return Vec::new();
    }
    let mut weeks = Vec::new();
    let mut bit = 0;
    let mut n = week_int;
    while n > 0 {
        if n & 1 == 1 {
            weeks.push(bit + 1);
        }
        bit += 1;
        n = (n as u32 >> 1) as i32;
    }
    weeks
}

/// decodeTime(:345-360): 高位 dayBits 查字典, 低 12bit 反转节次位图。
fn decode_time(time_int: i32) -> Option<(i32, Vec<i32>)> {
    if time_int <= 0 {
        return None;
    }
    let binary = format!("{:b}", time_int);
    if binary.len() <= 12 {
        return None;
    }
    let day_bits = &binary[..binary.len() - 12];
    let day = day_bits_lookup(day_bits)?;
    let node_bits: Vec<char> = binary[binary.len() - 12..].chars().rev().collect();
    let mut nodes = Vec::new();
    for (idx, ch_) in node_bits.iter().enumerate() {
        if *ch_ == '1' {
            nodes.push(idx as i32 + 1);
        }
    }
    if nodes.is_empty() {
        return None;
    }
    Some((day, nodes))
}

/// parseHtml(:369-437): 网格权威 + 详情段 enrich; 无网格独立详情导入。
fn parse_html(source: &str) -> Vec<Course> {
    let doc = Html::parse_document(source);
    let table = ch::select(&doc, "table").into_iter().find(|table| {
        ch::element_select(*table, "thead th")
            .iter()
            .any(|th| ch::text(*th).contains("节次/星期"))
            && !ch::element_select(*table, "a[href*=\"/course/coursetime/\"]").is_empty()
    });
    let Some(table) = table else {
        let mut out: Vec<Course> = Vec::new();
        for page in parse_detail_pages(source) {
            for block in &page.blocks {
                for &(sw, ew, ty) in &split_week_runs(&block.weeks) {
                    let mut course = Course::new(
                        &page.course_name,
                        &block.room,
                        "",
                        block.day,
                        block.start_node,
                        block.end_node,
                        sw,
                        ew,
                    );
                    course.course_type = ty;
                    if !out.contains(&course) {
                        out.push(course);
                    }
                }
            }
        }
        return out;
    };
    let id_re = c::java_regex(ID_PATTERN);
    // Entry(name, id, day, node) 保序 distinct。
    let mut entries: Vec<(String, String, i32, i32)> = Vec::new();
    for row in ch::element_select(table, "tbody tr") {
        let Some(node) = ch::element_select_first(row, "th")
            .map(|el| c::trim(&ch::text(el)).to_string())
            .and_then(|t| c::to_int(&t))
        else {
            continue;
        };
        if !(1..=EXPLICIT_SCHEDULE_RESOURCE_BOUND).contains(&node) {
            continue;
        }
        let cells: Vec<ElementRef<'_>> = ch::children(row)
            .into_iter()
            .filter(|it| it.value().name() == "td")
            .collect();
        for (index, cell) in cells.iter().enumerate() {
            let day = index as i32 + 1;
            if !(1..=7).contains(&day) {
                continue;
            }
            for link in ch::element_select(*cell, "a[href*=\"/course/coursetime/\"]") {
                let name = c::trim(&ch::text(link)).to_string();
                let href = ch::attr(link, "href");
                let id = id_re
                    .captures(&href)
                    .ok()
                    .flatten()
                    .map(|m| m[1].to_string());
                if let Some(id) = id {
                    if !name.is_empty() {
                        let entry = (name, id, day, node);
                        if !entries.contains(&entry) {
                            entries.push(entry);
                        }
                    }
                }
            }
        }
    }
    // NamedBlock(name, id, block) 平铺。
    let mut all_blocks: Vec<(String, String, DetailBlock)> = Vec::new();
    for m in c::java_regex(DETAIL_SECTION_RE)
        .captures_iter(source)
        .filter_map(|m| m.ok())
    {
        let id = id_re
            .captures(&m[1])
            .ok()
            .flatten()
            .map(|g| g[1].to_string())
            .unwrap_or_default();
        for page in parse_detail_pages(&m[2]) {
            for block in page.blocks {
                all_blocks.push((page.course_name.clone(), id.clone(), block));
            }
        }
    }
    // (name, day, blockIdx) → 节次列表, LinkedHashMap 保序。
    let mut grouped: IndexMap<(String, i32, usize), Vec<i32>> = IndexMap::new();
    for (name, id, day, node) in &entries {
        for (index, (b_name, b_id, block)) in all_blocks.iter().enumerate() {
            if b_id == id
                && b_name == name
                && block.day == *day
                && (block.start_node..=block.end_node).contains(node)
            {
                grouped
                    .entry((name.clone(), *day, index))
                    .or_default()
                    .push(*node);
            }
        }
    }
    let mut result: Vec<Course> = Vec::new();
    for ((name, day, block_idx), group) in &grouped {
        let block = &all_blocks[*block_idx].2;
        let runs = split_week_runs(&block.weeks);
        for (sn, en) in node_segments(group) {
            for &(sw, ew, ty) in &runs {
                let mut course = Course::new(name, &block.room, "", *day, sn, en, sw, ew);
                course.course_type = ty;
                if !result.contains(&course) {
                    result.push(course);
                }
            }
        }
    }
    result
}

/// UcasDetailFetch.combine(:57-69): 网格 + (url, html) → 分段组合源。
pub fn combine(grid_html: &str, details: &[(String, String)]) -> String {
    let mut out = String::from(grid_html);
    for (url, html) in details {
        out.push('\n');
        out.push_str(DETAIL_MARKER_OPEN);
        out.push_str(url);
        out.push_str("-->\n");
        out.push_str(html);
        out.push('\n');
        out.push_str(DETAIL_MARKER_CLOSE);
        out.push('\n');
    }
    out
}

/// UcasDetailFetch.enrichWith(:36-50)纯编排面: 上限 50/逐页完整性校验/
/// 任一失败整体 Err(HTTP fetchOne 宿主层记档, fetch 注入对位)。
pub fn enrich_with(
    grid_html: &str,
    fetch: impl Fn(&str) -> Result<String, String>,
) -> Result<String, String> {
    let urls = extract_detail_urls(grid_html);
    if urls.is_empty() {
        return Ok(grid_html.to_string());
    }
    if urls.len() > 50 {
        return Err("课程详情数量超过单次导入上限，无法完整导入".to_string());
    }
    let mut details: Vec<(String, String)> = Vec::new();
    for url in urls {
        let html = fetch(&url)?;
        if parse_detail_pages(&html).is_empty() {
            return Err("课程详情未提供完整上课安排，请重新进入课表页后重试".to_string());
        }
        details.push((url, html));
    }
    Ok(combine(grid_html, &details))
}
