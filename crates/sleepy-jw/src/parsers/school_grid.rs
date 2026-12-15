//! JwSchoolGridParser.kt(132 行, b356e2349)直译: gxic/gxnu/jxnu/nnutc
//! 四个声明协议。统一尾过滤(:13-15): name 非 blank、day 1..7、节次合法、
//! 周次 1..366 且区间内存在与 type 奇偶一致的周。
//! confidence/matchedFeatures 继承基类 0/空。gxicPeriods 为 companion 私有表。

use std::collections::HashMap;

use scraper::{ElementRef, Html};

use crate::course::Course;
use crate::week_ranges::{school_node_ranges, school_week_ranges};

use super::common as c;
use sleepy_core::wakeup::compat::html as ch;

/// companion gxicPeriods(:129-130)。
const GXIC_PERIODS: [(&str, &str); 10] = [
    ("08:40", "09:20"),
    ("09:30", "10:10"),
    ("10:30", "11:10"),
    ("11:20", "12:00"),
    ("14:30", "15:10"),
    ("15:20", "16:00"),
    ("16:10", "16:50"),
    ("17:00", "17:40"),
    ("19:40", "20:20"),
    ("20:30", "21:10"),
];

/// generateCourseList(:7-15): 协议分发 + 统一尾过滤。
pub fn generate(source: &str, protocol: &str) -> Vec<Course> {
    let raw = match protocol {
        "gxic" => gxic(source),
        "gxnu" => gxnu(source),
        "jxnu" => jxnu(source),
        "nnutc" => nnutc(source),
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
                && (it.start_week..=it.end_week)
                    .any(|week| it.course_type == 0 || week % 2 == it.course_type % 2)
        })
        .collect()
}

fn split_re(pattern: &'static str, input: &str) -> Vec<String> {
    c::java_regex(pattern)
        .split(input)
        .filter_map(Result::ok)
        .map(str::to_string)
        .collect()
}

/// lines(:125-126): html() 按 <br> 切段, 每段 Jsoup.parse().text().trim()。
fn lines(el: ElementRef<'_>) -> Vec<String> {
    split_re(r"(?i)<br\s*/?>", &ch::inner_html(el))
        .iter()
        .map(|piece| ch::parse_text(piece))
        .collect()
}

/// gxic link 名(:32-33): childNodes takeWhile(nodeName != "br") 的 toString
/// 拼接再 Jsoup.parse().text().trim()。TextNode.toString 转义 & < >,
/// 元素子节点 toString = outerHtml。
fn link_name(link: ElementRef<'_>) -> String {
    let mut frag = String::new();
    for child in link.children() {
        match child.value() {
            scraper::node::Node::Element(e) if e.name() == "br" => break,
            scraper::node::Node::Text(t) => {
                frag.push_str(
                    &t.text
                        .replace('&', "&amp;")
                        .replace('<', "&lt;")
                        .replace('>', "&gt;"),
                );
            }
            scraper::node::Node::Element(_) => {
                if let Some(er) = ElementRef::wrap(child) {
                    frag.push_str(&er.html());
                }
            }
            _ => {}
        }
    }
    ch::parse_text(&frag)
}

/// gxic(:17-45): table[width=98%], th 表头判周日起始, 节次映射表,
/// a[title] 行字段(上课周次/开课地点/授课教师), 校钟双端。
fn gxic(source: &str) -> Vec<Course> {
    let doc = Html::parse_document(source);
    // Jsoup 接受未引号 98%; scraper CSS 需引号(已知坑)。
    let Some(table) = ch::select_first(&doc, "table[width='98%']") else {
        return Vec::new();
    };
    let headers: Vec<String> = ch::element_select(table, "th")
        .iter()
        .map(|&th| ch::text(th))
        .collect();
    let sunday = headers
        .iter()
        .position(|h| h.contains("星期天") || h.contains("星期日"))
        .map(|i| i as i32)
        .unwrap_or(-1);
    let monday = headers
        .iter()
        .position(|h| h.contains("星期一"))
        .map(|i| i as i32)
        .unwrap_or(-1);
    let sunday_first = sunday >= 0 && monday >= 0 && sunday < monday;
    let sections: HashMap<&str, i32> = HashMap::from([
        ("第0102节", 1),
        ("第0304节", 3),
        ("第0506节", 5),
        ("第0708节", 7),
        ("第0910节", 9),
    ]);
    let mut output = Vec::new();
    for row in ch::element_select(table, "tr") {
        let cells = ch::element_select(row, "td");
        let Some(&first_cell) = cells.first() else {
            continue;
        };
        let Some(&first) = sections.get(c::trim(&ch::text(first_cell))) else {
            continue;
        };
        for (column, cell) in cells.iter().skip(1).enumerate() {
            let column = column as i32;
            if column > 6 {
                continue;
            }
            let day = if sunday_first {
                if column == 0 {
                    7
                } else {
                    column
                }
            } else {
                column + 1
            };
            for link in ch::element_select(*cell, "a[title]") {
                let name = link_name(link);
                let fields: Vec<String> = split_re(r"\r\n|\r|\n", &ch::attr(link, "title"))
                    .iter()
                    .map(|line| c::trim(line).to_string())
                    .collect();
                let field = |label: &str| -> Option<String> {
                    fields
                        .iter()
                        .find(|f| f.starts_with(label))
                        .map(|f| c::trim(&f[label.len()..]).to_string())
                };
                let Some(weeks) = field("上课周次：") else {
                    continue;
                };
                for (start, end, parity) in school_week_ranges(&weeks, false) {
                    let mut course = Course::new(
                        &name,
                        &field("开课地点：").unwrap_or_default(),
                        &field("授课教师：").unwrap_or_default(),
                        day,
                        first,
                        first + 1,
                        start,
                        end,
                    );
                    course.course_type = parity;
                    course.start_time = GXIC_PERIODS[(first - 1) as usize].0.to_string();
                    course.end_time = GXIC_PERIODS[first as usize].1.to_string();
                    output.push(course);
                }
            }
        }
    }
    output
}

/// gxnu(:47-65): jqGrid aria-describedby 字段, sksjdd 分号多安排,
/// 学分 toFloatOrNull 有限且 >=0 否则 0。
fn gxnu(source: &str) -> Vec<Course> {
    let doc = Html::parse_document(source);
    let Some(table) = c::by_id(doc.root_element(), "xkjbgzszGridIdGrid") else {
        return Vec::new();
    };
    let mut output = Vec::new();
    for row in ch::element_select(table, "tbody tr") {
        let field = |key: &str| -> String {
            let selector = format!("td[aria-describedby='xkjbgzszGridIdGrid_{key}']");
            ch::element_select_first(row, &selector)
                .map(|td| c::trim(&ch::text(td)).to_string())
                .unwrap_or_default()
        };
        let name = field("kcmc");
        let teacher = field("rkjs");
        let credit = c::to_float(&field("xf"))
            .filter(|v| v.is_finite() && *v >= 0.0)
            .unwrap_or(0.0);
        for arrangement in field("sksjdd").split([';', '；']) {
            let Some(m) = c::match_entire(
                r"(.+?)\s*星期([一二三四五六日天])\s+([0-9,，\-]+)节\s*【([^】]*)】",
                c::trim(arrangement),
            ) else {
                continue;
            };
            let day_char = m[2].replace('天', "日");
            let day = "一二三四五六日"
                .chars()
                .position(|ch_| day_char.starts_with(ch_))
                .map(|p| p as i32 + 1)
                .unwrap_or(0);
            let weeks_text = c::trim(&m[1]);
            let weeks_text = weeks_text.strip_suffix('周').unwrap_or(weeks_text);
            let weeks = school_week_ranges(weeks_text, false);
            let nodes = school_node_ranges(&m[3]);
            for &(first, last) in &nodes {
                for &(start, end, parity) in &weeks {
                    let mut course = Course::new(
                        &name,
                        c::trim(&m[4]),
                        &teacher,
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

/// jxnu(:67-95): 教师表 _ctl1_dgStudentLesson(第 4 列空回退第 5 列),
/// 课表 _ctl1_NewKcb 行号→节次块, 休息行/列 bgcolor 跳过, 全学期 1-20 周。
fn jxnu(source: &str) -> Vec<Course> {
    let doc = Html::parse_document(source);
    let mut teachers: HashMap<String, String> = HashMap::new();
    if let Some(lesson) = c::by_id(doc.root_element(), "_ctl1_dgStudentLesson") {
        for row in ch::element_select(lesson, "tr") {
            let cells = ch::element_select(row, "td");
            let cell_text = |i: usize| -> String {
                cells
                    .get(i)
                    .map(|&td| c::trim(&ch::text(td)).to_string())
                    .unwrap_or_default()
            };
            let name = cell_text(1);
            if !name.is_empty() {
                let mut teacher = cell_text(3);
                if teacher.is_empty() {
                    teacher = cell_text(4);
                }
                teachers.insert(name, teacher);
            }
        }
    }
    let Some(table) = c::by_id(doc.root_element(), "_ctl1_NewKcb") else {
        return Vec::new();
    };
    let blocks: HashMap<usize, (i32, i32)> = HashMap::from([
        (1, (1, 2)),
        (2, (3, 3)),
        (3, (4, 4)),
        (4, (5, 5)),
        (6, (6, 7)),
        (7, (8, 9)),
        (8, (10, 10)),
    ]);
    let mut output = Vec::new();
    for (index, row) in ch::element_select(table, "tr").into_iter().enumerate() {
        let Some(&(first, last)) = blocks.get(&index) else {
            continue;
        };
        if ch::attr(row, "bgcolor").eq_ignore_ascii_case("#00ccff") {
            continue;
        }
        let mut day = 0;
        for cell in ch::element_select(row, "td") {
            let bg = c::lowercase(&ch::attr(cell, "bgcolor"));
            if bg == "#00ccff" || bg == "#cccccc" {
                continue;
            }
            day += 1;
            for card in ch::element_select(cell, "div") {
                if ch::children(card)
                    .iter()
                    .any(|child| child.value().name() == "div")
                {
                    continue;
                }
                let card_lines = lines(card);
                let name = card_lines.first().cloned().unwrap_or_default();
                // substringAfter('(', "") 未命中给空串, 再 substringBefore(')') trim。
                let room = card_lines
                    .get(1)
                    .and_then(|line| line.find('(').map(|i| &line[i + 1..]))
                    .map(|after| c::trim(after.split(')').next().unwrap_or(after)).to_string())
                    .unwrap_or_default();
                let teacher = teachers.get(&name).cloned().unwrap_or_default();
                output.push(Course::new(&name, &room, &teacher, day, first, last, 1, 20));
            }
        }
    }
    output
}

/// nnutc(:97-123): tbody 行内 td 列号即日(1..7), div[class] 卡片
/// label/svg 图标配对, calculator 分段重置教师, environment 房间[周次]。
fn nnutc(source: &str) -> Vec<Course> {
    let doc = Html::parse_document(source);
    let Some(body) = ch::select_first(&doc, "tbody") else {
        return Vec::new();
    };
    let mut output = Vec::new();
    for row in ch::element_select(body, "tr") {
        for (day, cell) in ch::element_select(row, "td").into_iter().enumerate() {
            let day = day as i32;
            if !(1..=7).contains(&day) {
                continue;
            }
            for card in ch::element_select(cell, "div[class]") {
                if ch::children(card)
                    .iter()
                    .any(|child| child.value().name() == "div" && ch::has_attr(*child, "class"))
                {
                    continue;
                }
                let labels: Vec<String> = ch::element_select(card, "label")
                    .iter()
                    .map(|&l| c::trim(&ch::text(l)).to_string())
                    .collect();
                let icons: Vec<String> = ch::element_select(card, "svg")
                    .iter()
                    .map(|&s| ch::attr(s, "data-icon"))
                    .collect();
                if labels.is_empty() || labels.len() != icons.len() {
                    continue;
                }
                let Some(m) = c::match_entire(r"第([0-9,，\-]+)节", &labels[labels.len() - 1])
                else {
                    continue;
                };
                let nodes = school_node_ranges(&m[1]);
                let starts: Vec<usize> = icons
                    .iter()
                    .enumerate()
                    .filter(|(_, icon)| *icon == "calculator")
                    .map(|(i, _)| i)
                    .collect();
                for (segment, &begin) in starts.iter().enumerate() {
                    let until = starts.get(segment + 1).copied().unwrap_or(labels.len());
                    let teacher = (begin..until)
                        .find(|&i| icons[i] == "user")
                        .map(|i| labels[i].clone())
                        .unwrap_or_default();
                    for index in (begin..until).filter(|&i| icons[i] == "environment") {
                        let Some(room) = c::match_entire(r"([^\[]*)\[([^]]+)]", &labels[index])
                        else {
                            continue;
                        };
                        let weeks = school_week_ranges(&room[2], true);
                        for &(first, last) in &nodes {
                            for &(start, end, parity) in &weeks {
                                let mut course = Course::new(
                                    &labels[begin],
                                    c::trim(&room[1]),
                                    &teacher,
                                    day,
                                    first,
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
