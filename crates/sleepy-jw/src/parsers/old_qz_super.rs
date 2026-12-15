//! JwOldQzSuperParser.kt(146 行, b356e2349)直译: 结构型老强智四形态
//! (JLICT 标题链接七字段 / CCUT 组-星期 id / CCSU 固定格 id / BASE 显式周节记录)。
//! JwOldQzParser(9 行)纯委托 = generate(source, None)。
//!
//! 基线违约保留: confidence() 调 generateCourseList()(静态锚约束的例外,
//! 按基线行为 1:1 保留, 报告记档)。distinct() 全字段保序去重。

use scraper::{ElementRef, Html};

use crate::bounds::{explicit_schedule_pair, EXPLICIT_SCHEDULE_RESOURCE_BOUND};
use crate::course::Course;

use super::common as c;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    Jlict,
    Ccut,
    Ccsu,
    Base,
}

const FORMS: [Form; 4] = [Form::Jlict, Form::Ccut, Form::Ccsu, Form::Base];

/// Kotlin String.trim(vararg chars): 两端反复剥指定字符集。
fn trim_chars(s: &str, chars: &[char]) -> String {
    s.trim_matches(|ch| chars.contains(&ch)).to_string()
}

fn parent_elements<'a>(el: ElementRef<'a>) -> Vec<ElementRef<'a>> {
    let mut out = Vec::new();
    let mut cur = el.parent().and_then(ElementRef::wrap);
    while let Some(p) = cur {
        out.push(p);
        cur = p.parent().and_then(ElementRef::wrap);
    }
    out
}

fn closest_table_id(el: ElementRef<'_>) -> Option<ego_tree::NodeId> {
    parent_elements(el)
        .into_iter()
        .find(|p| p.value().name() == "table")
        .map(|p| p.id())
}

fn children_elements(el: ElementRef<'_>) -> Vec<ElementRef<'_>> {
    el.children().filter_map(ElementRef::wrap).collect()
}

/// bounds(text, max): range 全串锚定 + 1..max 域校验。
fn bounds(text: &str, max: i32) -> Option<(i32, i32)> {
    let m = c::match_entire(r"([0-9]+)(?:[-~]([0-9]+))?", text)?;
    let start = c::to_int(&m[1])?;
    let end = if m[2].is_empty() {
        start
    } else {
        c::to_int(&m[2])?
    };
    if (1..=max).contains(&start) && (start..=max).contains(&end) {
        Some((start, end))
    } else {
        None
    }
}

/// weeks(text): 剥包装/周/空格 → 逗号分段 → 尾单双; 任一段非法整体空。
fn weeks(text: &str) -> Vec<(i32, i32, i32)> {
    let clean = trim_chars(c::trim(text), &['(', ')', '[', ']', '（', '）'])
        .replace('周', "")
        .replace(' ', "");
    let mut result = Vec::new();
    for token in clean.split([',', '，']) {
        let ty = if token.ends_with('单') {
            1
        } else if token.ends_with('双') {
            2
        } else {
            0
        };
        let stripped = token
            .strip_suffix('单')
            .or_else(|| token.strip_suffix('双'))
            .unwrap_or(token);
        let Some((start, end)) = bounds(stripped, EXPLICIT_SCHEDULE_RESOURCE_BOUND) else {
            return Vec::new();
        };
        result.push((start, end, ty));
    }
    result
}

/// fields(block): block.html() 按 (?i)<br> 拆段, 每段 Jsoup.parse(it).text().trim()。
fn fields(block: ElementRef<'_>) -> Vec<String> {
    let br = c::java_regex(r"(?i)<br\s*/?>");
    br.split(&block.inner_html())
        .flatten()
        .map(|part| c::trim(&c::text(Html::parse_document(part).root_element())).to_string())
        .collect()
}

/// hidden(block): 自身+祖先 style display:none(可 !important) 或 hidden 属性。
fn hidden(block: ElementRef<'_>) -> bool {
    let mut chain = vec![block];
    chain.extend(parent_elements(block));
    chain.into_iter().any(|el| {
        c::regex_find_java_dollar(
            r"(?i)(?:^|;)\s*display\s*:\s*none\s*(?:!important)?\s*(?:;|$)",
            el.value().attr("style").unwrap_or(""),
        )
        .is_some()
            || el.value().attr("hidden").is_some()
    })
}

/// blocks(cell): 无嵌套 div 的叶子 div; 一个都没有时整格兜底。
fn blocks(cell: ElementRef<'_>) -> Vec<ElementRef<'_>> {
    let leaves: Vec<ElementRef> = c::element_select(cell, "div")
        .into_iter()
        .filter(|d| c::element_select(*d, "div").is_empty())
        .collect();
    if leaves.is_empty() {
        vec![cell]
    } else {
        leaves
    }
}

fn add(
    result: &mut Vec<Course>,
    name: &str,
    teacher: &str,
    room: &str,
    day: i32,
    nodes: (i32, i32),
    week_text: &str,
) {
    if c::is_blank(name)
        || !(1..=7).contains(&day)
        || !(1..=EXPLICIT_SCHEDULE_RESOURCE_BOUND).contains(&nodes.0)
        || !(nodes.0..=EXPLICIT_SCHEDULE_RESOURCE_BOUND).contains(&nodes.1)
    {
        return;
    }
    let teacher = trim_chars(teacher, &['(', ')', '[', ']']);
    for (start, end, ty) in weeks(week_text) {
        let mut course = Course::new(name, room, &teacher, day, nodes.0, nodes.1, start, end);
        course.course_type = ty;
        result.push(course);
    }
}

/// jlictWeeks: 尾单双限定整个逗号列表; 不命中原样返回。
fn jlict_weeks(text: &str) -> String {
    let clean = text.replace('周', "").replace(' ', "");
    let Some(global) = c::match_entire(r"([0-9,，~\-]+)(单|双)", &clean) else {
        return text.to_string();
    };
    global[1]
        .split([',', '，'])
        .map(|part| format!("{part}{}", global[2]))
        .collect::<Vec<_>>()
        .join(",")
}

fn span_nontrivial(el: ElementRef<'_>, attr: &str) -> bool {
    let span = el.value().attr(attr).unwrap_or("");
    !span.is_empty() && span != "1"
}

fn weekday_value(text: &str) -> Option<i32> {
    let m = c::match_entire(r"(?:星期|周)([一二三四五六日天])", text)?;
    let idx = "一二三四五六日天"
        .find(m[1].as_str())
        .map(|byte| byte / 3)?;
    Some(if idx >= 6 { 7 } else { idx as i32 + 1 })
}

pub fn generate(source: &str, declared_form: Option<Form>) -> Vec<Course> {
    let doc = Html::parse_document(source);
    if let Some(form) = declared_form {
        return parse_form(&doc, form);
    }
    for form in FORMS {
        let courses = parse_form(&doc, form);
        if !courses.is_empty() {
            return courses;
        }
    }
    Vec::new()
}

fn parse_form(doc: &Html, form: Form) -> Vec<Course> {
    let root = doc.root_element();
    let mut result: Vec<Course> = Vec::new();
    // CCSU: 固定格 id 显式编码节次组与星期。
    if form == Form::Ccsu {
        for cell in c::element_select(root, "[id]") {
            let Some(id) =
                c::match_entire(r"([1-5])-([1-7])-2", cell.value().attr("id").unwrap_or(""))
            else {
                continue;
            };
            if hidden(cell) {
                continue;
            }
            let f = fields(cell);
            let Some(group) = c::to_int(&id[1]) else {
                continue;
            };
            let Some(day) = c::to_int(&id[2]) else {
                continue;
            };
            let mut i = 0;
            while i < f.len() {
                if i + 4 >= f.len() {
                    i += 5;
                    continue;
                }
                add(
                    &mut result,
                    &f[i],
                    &f[i + 2],
                    &f[i + 4],
                    day,
                    (group * 2 - 1, group * 2),
                    &f[i + 3],
                );
                i += 5;
            }
        }
    }
    // JLICT: #kb 首 table, 行序 = 两大节一组; a[title] 七字段。
    if form == Form::Jlict {
        if let Some(table) =
            c::by_id(root, "kb").and_then(|kb| c::element_select_first(kb, "table"))
        {
            let rows: Vec<ElementRef> = c::element_select(table, "tr")
                .into_iter()
                .filter(|row| closest_table_id(*row) == Some(table.id()))
                .collect();
            for (index, row) in rows.iter().skip(1).enumerate() {
                let cells: Vec<ElementRef> = children_elements(*row)
                    .into_iter()
                    .filter(|e| e.value().name() == "td" || e.value().name() == "th")
                    .collect();
                if cells.iter().any(|cell| {
                    span_nontrivial(*cell, "rowspan") || span_nontrivial(*cell, "colspan")
                }) {
                    continue;
                }
                let Some(nodes) = explicit_schedule_pair(index as i32 + 1) else {
                    continue;
                };
                for day in 1..=7 {
                    let Some(cell) = cells.get(day as usize) else {
                        continue;
                    };
                    for link in c::element_select(*cell, "a[title]") {
                        if hidden(link) {
                            continue;
                        }
                        let title = link.value().attr("title").unwrap_or("");
                        let newline = c::java_regex(r"\r?\n");
                        let f: Vec<String> = newline
                            .split(title)
                            .flatten()
                            .map(|line| {
                                let after = line.split_once('：').map(|(_, b)| b).unwrap_or(line);
                                c::trim(after).to_string()
                            })
                            .collect();
                        if f.len() >= 7 {
                            add(
                                &mut result,
                                &f[2],
                                &f[3],
                                &f[6],
                                day,
                                nodes,
                                &jlict_weeks(&f[5]),
                            );
                        }
                    }
                }
            }
        }
    }
    // CCUT / BASE: #kbtable 表头星期定位 + 块内记录状态机。
    if form == Form::Ccut || form == Form::Base {
        if let Some(table) = c::by_id(root, "kbtable") {
            let rows: Vec<ElementRef> = c::element_select(table, "tr")
                .into_iter()
                .filter(|row| closest_table_id(*row) == Some(table.id()))
                .collect();
            let header = rows.iter().find(|row| {
                children_elements(**row)
                    .iter()
                    .any(|child| weekday_value(&c::text(*child)).is_some())
            });
            let days: Option<Vec<Option<i32>>> = header.map(|h| {
                children_elements(*h)
                    .iter()
                    .map(|child| weekday_value(&c::text(*child)))
                    .collect()
            });
            for row in &rows {
                if header.map(|h| h.id()) == Some(row.id()) {
                    continue;
                }
                let cells: Vec<ElementRef> = children_elements(*row)
                    .into_iter()
                    .filter(|e| e.value().name() == "td" || e.value().name() == "th")
                    .collect();
                if cells.iter().any(|cell| {
                    span_nontrivial(*cell, "rowspan") || span_nontrivial(*cell, "colspan")
                }) {
                    continue;
                }
                if let Some(days) = &days {
                    if cells.len() > days.len() {
                        continue;
                    }
                }
                for (column, cell) in cells.iter().enumerate() {
                    let day = match &days {
                        Some(days) => match days[column] {
                            Some(day) => day,
                            None => continue,
                        },
                        None => column as i32,
                    };
                    if !(1..=7).contains(&day) {
                        continue;
                    }
                    for block in blocks(*cell) {
                        if hidden(block) {
                            continue;
                        }
                        let f = fields(block);
                        let mut record_start = 0usize;
                        let mut previous_name = String::new();
                        for i in 0..f.len() {
                            let m = c::match_entire(r"(.+?)周\[([0-9]+(?:[-~][0-9]+)?)节]", &f[i]);
                            if form == Form::Base && m.is_some() && i >= 2 && i + 1 < f.len() {
                                let m = m.expect("checked");
                                let raw = &m[2];
                                let nodes = if raw.chars().count() == 4
                                    && raw.chars().all(|ch| ch.is_ascii_digit())
                                {
                                    let head: String = raw.chars().take(2).collect();
                                    let tail: String =
                                        raw.chars().skip(raw.chars().count() - 2).collect();
                                    bounds(
                                        &format!("{head}-{tail}"),
                                        EXPLICIT_SCHEDULE_RESOURCE_BOUND,
                                    )
                                } else {
                                    bounds(raw, EXPLICIT_SCHEDULE_RESOURCE_BOUND)
                                };
                                let name = if i - record_start >= 2 {
                                    f[record_start].clone()
                                } else {
                                    previous_name.clone()
                                };
                                if let Some(nodes) = nodes {
                                    add(
                                        &mut result,
                                        &name,
                                        &f[i - 1],
                                        &f[i + 1],
                                        day,
                                        nodes,
                                        &m[1],
                                    );
                                }
                                previous_name = name;
                                record_start = i + 2;
                            } else if form == Form::Ccut
                                && m.is_none()
                                && f[i].ends_with('周')
                                && i >= 3
                                && i + 1 < f.len()
                            {
                                // CCUT: 组-星期 id 定节次, 禁从文本顺序猜。
                                let Some(id) = c::match_entire(
                                    r"([0-9]+)-([1-7])(?:-\d+)?",
                                    block.value().attr("id").unwrap_or(""),
                                ) else {
                                    continue;
                                };
                                if c::to_int(&id[2]) != Some(day) {
                                    continue;
                                }
                                let Some(group) = c::to_int(&id[1]) else {
                                    continue;
                                };
                                let Some(nodes) = explicit_schedule_pair(group) else {
                                    continue;
                                };
                                add(
                                    &mut result,
                                    &f[i - 3],
                                    &f[i - 1],
                                    &f[i + 1],
                                    day,
                                    nodes,
                                    &f[i],
                                );
                                record_start = i + 2;
                            }
                        }
                    }
                }
            }
        }
    }
    // distinct(): 全字段保序去重(本族 credit 恒 0.0, PartialEq 即全字段)。
    let mut distinct: Vec<Course> = Vec::new();
    for course in result {
        if !distinct.contains(&course) {
            distinct.push(course);
        }
    }
    distinct
}

/// 基线违约保留: confidence() 调 generateCourseList()(报告记档)。
pub fn confidence(source: &str, declared_form: Option<Form>) -> i32 {
    if !generate(source, declared_form).is_empty() {
        100
    } else {
        let doc = Html::parse_document(source);
        if c::by_id(doc.root_element(), "kbtable").is_some() {
            50
        } else {
            0
        }
    }
}

pub fn matched_features(source: &str) -> Vec<String> {
    let doc = Html::parse_document(source);
    let root = doc.root_element();
    let mut features = Vec::new();
    if c::by_id(root, "kbtable").is_some() {
        features.push("id=kbtable".to_string());
    }
    if c::by_id(root, "kb").is_some() {
        features.push("old-qz:title-table".to_string());
    }
    if c::element_select(root, "[id]").iter().any(|el| {
        c::match_entire(r"([1-5])-([1-7])-2", el.value().attr("id").unwrap_or("")).is_some()
    }) {
        features.push("old-qz:fixed-cell-id".to_string());
    }
    features
}

/// registry 工厂键 → declaredForm(qz_old = None 走四形态首选)。
pub fn form_for_key(ty: &str) -> Option<Option<Form>> {
    match ty {
        "qz_old" => Some(None),
        "jlict_qz_old" => Some(Some(Form::Jlict)),
        "ccut_qz_old" => Some(Some(Form::Ccut)),
        "ccsu_qz_old" => Some(Some(Form::Ccsu)),
        _ => None,
    }
}
