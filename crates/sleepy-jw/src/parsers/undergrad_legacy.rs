//! JwUndergradLegacyParser.kt(106 行, b356e2349)直译: jnu 第二文档捕获 +
//! 相邻同课合并 / swust 末七列物理行号。bjtu 路由在 JwBjtuParser(现代优先
//! 回退本族 parseBjtuLegacy), 本模块只接 jnu/swust 两个注册键。
//! 366 显式资源边界(EXPLICIT_SCHEDULE_RESOURCE_BOUND)过滤在 generate 出口。
//! confidence/matchedFeatures 继承 JwParser 基类默认 0/空。

use scraper::Html;

use crate::bounds::EXPLICIT_SCHEDULE_RESOURCE_BOUND;
use crate::course::Course;

use super::common as c;

/// Kotlin substringAfter(delim, this): 首个分隔符之后, 未命中返回原串。
fn after_first<'a>(s: &'a str, delim: &str) -> &'a str {
    match s.find(delim) {
        Some(i) => &s[i + delim.len()..],
        None => s,
    }
}

/// Kotlin substringAfterLast(delim, this): 末个分隔符之后, 未命中返回原串。
fn after_last<'a>(s: &'a str, delim: &str) -> &'a str {
    match s.rfind(delim) {
        Some(i) => &s[i + delim.len()..],
        None => s,
    }
}

/// Kotlin substringBeforeLast(delim, this): 末个分隔符之前, 未命中返回原串。
fn before_last<'a>(s: &'a str, delim: &str) -> &'a str {
    match s.rfind(delim) {
        Some(i) => &s[..i],
        None => s,
    }
}

/// JwUndergradLegacyParser.generateCourseList 的协议路由与出口过滤。
pub fn generate(source: &str, protocol: &str) -> Vec<Course> {
    let courses = match protocol {
        "jnu" => parse_jnu(source),
        "swust" => parse_swust(source),
        _ => Vec::new(),
    };
    courses
        .into_iter()
        .filter(|course| {
            !c::is_blank(&course.name)
                && (1..=7).contains(&course.day)
                && (1..=EXPLICIT_SCHEDULE_RESOURCE_BOUND).contains(&course.start_node)
                && (course.start_node..=EXPLICIT_SCHEDULE_RESOURCE_BOUND).contains(&course.end_node)
                && (1..=366).contains(&course.start_week)
                && (course.start_week..=366).contains(&course.end_week)
                && (0..=2).contains(&course.course_type)
        })
        .collect()
}

/// parseJnu(:17-53): 首个 </html> 后的第二文档; 第二文档后仍有非空白内容
/// (三文档歧义)整体拒绝; 无课表不回退旧文档。
fn parse_jnu(source: &str) -> Vec<Course> {
    let boundary_re = c::java_regex(r"(?i)</html\s*>");
    let boundary = boundary_re.find(source).ok().flatten();
    let remainder = boundary.map(|m| &source[m.end()..]).unwrap_or("");
    let document = if c::is_blank(remainder) {
        source
    } else {
        remainder
    };
    if let Some(end) = boundary_re.find(document).ok().flatten() {
        if !c::is_blank(&document[end.end()..]) {
            return Vec::new();
        }
    }
    let doc = Html::parse_document(document);
    let Some(report) = c::by_id(doc.root_element(), "oReportCell") else {
        return Vec::new();
    };
    let Some(table) = c::element_select_first(report, ".a8") else {
        return Vec::new();
    };
    let rows = c::element_select(table, "tr");
    if rows.len() < 10 {
        return Vec::new();
    }
    let mut output: Vec<Course> = Vec::new();
    for (day_index, row) in rows[3..10].iter().enumerate() {
        for (node, cell) in c::element_select(*row, "td").iter().enumerate() {
            let node = node as i32;
            if !(1..=EXPLICIT_SCHEDULE_RESOURCE_BOUND).contains(&node) {
                continue;
            }
            let text = c::trim(&c::elements_text(&c::element_select(*cell, "div"))).to_string();
            if text.is_empty() || !text.contains("课程：") || !text.contains('(') {
                continue;
            }
            let weeks = c::regex_find(r"从第(\d+)至(\d+)", &text);
            if text.contains("从第") && weeks.is_none() {
                continue;
            }
            let (start_week, end_week) = match &weeks {
                None => (1, 18),
                Some((_, groups, _, _)) => {
                    let Some(start) = c::to_int(&groups[1]) else {
                        continue;
                    };
                    let Some(end) = c::to_int(&groups[2]) else {
                        continue;
                    };
                    (start, end)
                }
            };
            let parity = if text.contains("单周") {
                1
            } else if text.contains("双周") {
                2
            } else {
                0
            };
            let room = if parity != 0 {
                c::trim(after_last(after_last(&text, "单周"), "双周"))
                    .split(' ')
                    .next()
                    .unwrap_or("")
                    .to_string()
            } else {
                after_last(before_last(&text, " "), " ").to_string()
            };
            let name = before_last(after_first(&text, "课程："), "(").to_string();
            let course = Course::new(
                &name,
                &room,
                "",
                day_index as i32 + 1,
                node,
                node,
                start_week,
                end_week,
            );
            let mut course = course;
            course.course_type = parity;
            // 相邻同课合并: 除 endNode == startNode-1 外全字段相等才扩展。
            if let Some(previous) = output.last_mut() {
                if previous.name == course.name
                    && previous.day == course.day
                    && previous.room == course.room
                    && previous.teacher == course.teacher
                    && previous.start_week == course.start_week
                    && previous.end_week == course.end_week
                    && previous.course_type == course.course_type
                    && previous.end_node == course.start_node - 1
                {
                    previous.end_node = node;
                    continue;
                }
            }
            output.push(course);
        }
    }
    output
}

/// parseSwust(:55-76): UICourseTable tbody 物理行号 + 末七列; 无独立教师字段。
fn parse_swust(source: &str) -> Vec<Course> {
    let doc = Html::parse_document(source);
    let Some(body) = crate::html::select_first(&doc, ".UICourseTable tbody") else {
        return Vec::new();
    };
    let mut output = Vec::new();
    for (index, row) in c::element_select(body, "tr").iter().enumerate() {
        let cells = c::element_select(*row, "td");
        if cells.len() < 7 {
            continue;
        }
        let last_seven = &cells[cells.len() - 7..];
        for (column, cell) in last_seven.iter().enumerate() {
            for lecture in c::element_select(*cell, ".lecture") {
                let name =
                    c::trim(&c::elements_text(&c::element_select(lecture, ".course"))).to_string();
                let room =
                    c::trim(&c::elements_text(&c::element_select(lecture, ".place"))).to_string();
                let week_raw =
                    c::trim(&c::elements_text(&c::element_select(lecture, ".week"))).to_string();
                let weeks_text = c::trim(week_raw.split('(').next().unwrap_or("")).to_string();
                if c::match_entire(r"\d+(?:-\d+)?", &weeks_text).is_none() {
                    continue;
                }
                let weeks: Vec<&str> = weeks_text.split('-').collect();
                let Some(start) = weeks.first().and_then(|s| c::to_int(c::trim(s))) else {
                    continue;
                };
                let Some(end) = weeks.last().and_then(|s| c::to_int(c::trim(s))) else {
                    continue;
                };
                output.push(Course::new(
                    &name,
                    &room,
                    "",
                    column as i32 + 1,
                    index as i32 + 1,
                    index as i32 + 1,
                    start,
                    end,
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
