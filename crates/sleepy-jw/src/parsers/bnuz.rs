//! JwBnuzParser.kt(153 行, b356e2349)直译: 北师珠 T3。
//! 现代 #schedule tbody 行=星期(index+1), p[ng-repeat] 段自带完整坐标;
//! 旧版 table1 列=星期(countDay), 节次行头纯数字; td html
//! substringAfter("</span>").substringBeforeLast("<br>").split("<br>")
//! → infos[0]=课名, (教师{周次}, 教室(N节)) 成对。
//! 对上游偏离(B2/B3/B4): 无 </span> 跳过/无 (N节) 丢段不崩/blank 段过滤。
//! weekRuns 任一 token 非法整串空(现代旧版共用)。

use scraper::Html;

use sleepy_core::wakeup::compat::html as ch;

use crate::course::Course;

use super::common as c;

const OTHER_HEADER: [&str; 12] = [
    "时间",
    "星期一",
    "星期二",
    "星期三",
    "星期四",
    "星期五",
    "星期六",
    "星期日",
    "早晨",
    "上午",
    "下午",
    "晚上",
];

/// weekRuns(:111-123): 逗号/全角逗号切 token, 剥周 trim 后全串匹配;
/// 任一失败整体空; from<=0 或 to<from 整体空。
fn week_runs(text: &str) -> Vec<(i32, i32, i32)> {
    let mut result = Vec::new();
    for token in text.split([',', '，']) {
        let cleaned = token.replace('周', "");
        let cleaned = c::trim(&cleaned);
        let Some(m) = c::match_entire(r"第?\s*([0-9]+)(?:\s*-\s*([0-9]+))?\s*(单|双)?", cleaned)
        else {
            return Vec::new();
        };
        let Some(from) = c::to_int(&m[1]) else {
            return Vec::new();
        };
        let last_text = if m[2].is_empty() { &m[1] } else { &m[2] };
        let Some(to) = c::to_int(last_text) else {
            return Vec::new();
        };
        if from <= 0 || to < from {
            return Vec::new();
        }
        let ty = match m[3].as_str() {
            "单" => 1,
            "双" => 2,
            _ => 0,
        };
        result.push((from, to, ty));
    }
    result
}

/// parseModern(:85-109): tbody 直接子 tr 行号即星期; distinct 收尾。
fn parse_modern(body: scraper::ElementRef<'_>) -> Vec<Course> {
    let mut out: Vec<Course> = Vec::new();
    let schedule_re = c::java_regex(r"^第?(.+?)周第\s*([0-9]+)(?:\s*-\s*([0-9]+))?\s*节");
    let room_re = c::java_regex(r"\[([^\[\]]*)]");
    for (index, row) in ch::children_tagged(body, &["tr"]).into_iter().enumerate() {
        let day = index as i32 + 1;
        if !(1..=7).contains(&day) {
            continue;
        }
        for course in ch::element_select(row, "td div[ng-repeat=\"c in s.info\"]") {
            let name = ch::children(course)
                .first()
                .map(|el| c::trim(&ch::text(*el)).to_string())
                .unwrap_or_default();
            if name.is_empty() {
                continue;
            }
            let paragraphs = match ch::element_select_first(course, "li") {
                Some(li) => ch::element_select(li, "p[ng-repeat]"),
                None => Vec::new(),
            };
            for paragraph in paragraphs {
                let text = c::trim(&ch::text(paragraph)).to_string();
                let Some(caps) = schedule_re.captures(&text).ok().flatten() else {
                    continue;
                };
                let g = |i: usize| caps.get(i).map(|m| m.as_str()).unwrap_or("");
                let Some(first) = c::to_int(g(2)) else {
                    continue;
                };
                let last_text = if g(3).is_empty() { g(2) } else { g(3) };
                let Some(last) = c::to_int(last_text) else {
                    continue;
                };
                if first <= 0 || last < first {
                    continue;
                }
                let room = room_re
                    .captures(&text)
                    .ok()
                    .flatten()
                    .and_then(|m| m.get(1))
                    .map(|m| m.as_str().to_string())
                    .unwrap_or_default();
                let teacher = c::by_tag(paragraph, "span")
                    .last()
                    .map(|el| c::trim(&ch::text(*el)).to_string())
                    .unwrap_or_default();
                for (from, to, ty) in week_runs(g(1)) {
                    let mut course =
                        Course::new(&name, &room, &teacher, day, first, last, from, to);
                    course.course_type = ty;
                    out.push(course);
                }
            }
        }
    }
    let mut distinct: Vec<Course> = Vec::new();
    for course in out {
        if !distinct.contains(&course) {
            distinct.push(course);
        }
    }
    distinct
}

/// Kotlin substringAfter/substringBeforeLast 语义(找不到返回原串/空)。
fn substring_after<'a>(s: &'a str, delim: &str) -> &'a str {
    match s.find(delim) {
        Some(i) => &s[i + delim.len()..],
        None => s,
    }
}

fn substring_before_last<'a>(s: &'a str, delim: &str) -> &'a str {
    match s.rfind(delim) {
        Some(i) => &s[..i],
        None => s,
    }
}

fn substring_after_last<'a>(s: &'a str, delim: &str) -> &'a str {
    match s.rfind(delim) {
        Some(i) => &s[i + delim.len()..],
        None => s,
    }
}

fn substring_before<'a>(s: &'a str, delim: &str) -> &'a str {
    match s.find(delim) {
        Some(i) => &s[..i],
        None => s,
    }
}

/// generateCourseList(:23-83)。
pub fn generate(source: &str) -> Vec<Course> {
    let doc = Html::parse_document(source);
    if let Some(body) = ch::select_first(&doc, "#schedule tbody") {
        return parse_modern(body);
    }
    let mut result: Vec<Course> = Vec::new();
    let Some(table1) = ch::select_first(&doc, "#table1") else {
        return result;
    };
    for tr in c::by_tag(table1, "tr") {
        let mut node: i32 = 0;
        let mut count_flag = false;
        let mut count_day: i32 = 1;
        for td in c::by_tag(tr, "td") {
            let course_value = c::trim(&ch::text(td)).to_string();
            if OTHER_HEADER.contains(&course_value.as_str()) {
                continue;
            }
            if course_value.is_empty() {
                if count_flag {
                    count_day += 1;
                }
                continue;
            }
            if c::match_entire(r"\d+", &course_value).is_some() {
                node = c::to_int(&course_value).unwrap_or(0);
                count_flag = true;
                continue;
            }
            let td_html = ch::inner_html(td);
            if !td_html.contains("</span>") {
                count_day += 1;
                continue;
            }
            let tail = substring_before_last(substring_after(&td_html, "</span>"), "<br>");
            let infos: Vec<String> = tail
                .split("<br>")
                .map(|it| {
                    let fragment = Html::parse_fragment(it);
                    c::trim(&ch::text(fragment.root_element())).to_string()
                })
                .filter(|s| !c::is_blank(s))
                .collect();
            if infos.is_empty() {
                count_day += 1;
                continue;
            }
            let course_name = &infos[0];
            let mut i = 1;
            while i < infos.len() {
                if i + 1 >= infos.len() {
                    break;
                }
                let teacher_and_week = &infos[i];
                let room_str = &infos[i + 1];
                if !teacher_and_week.contains('{') || !teacher_and_week.contains('}') {
                    i += 2;
                    continue;
                }
                let teacher = c::trim(substring_before(teacher_and_week, "{")).to_string();
                let week_str = c::trim(substring_before(
                    substring_after(teacher_and_week, "{"),
                    "}",
                ))
                .to_string();
                // B3: 无 "(N节)" 后缀丢弃该 section(上游 NFE 整表崩)。
                let step_text = c::trim(substring_before_last(
                    substring_after_last(room_str, "("),
                    "节",
                ))
                .to_string();
                let step = c::to_int(&step_text);
                let overflow = step
                    .map(|s| node as i64 + s as i64 - 1 > i32::MAX as i64)
                    .unwrap_or(false);
                if step.is_none()
                    || step.unwrap() <= 0
                    || node <= 0
                    || !(1..=7).contains(&count_day)
                    || overflow
                {
                    i += 2;
                    continue;
                }
                let step = step.unwrap();
                let room = c::trim(substring_before_last(room_str, "(")).to_string();
                for (start_week, end_week, ty) in week_runs(&week_str) {
                    let mut course = Course::new(
                        course_name,
                        &room,
                        &teacher,
                        count_day,
                        node,
                        node + step - 1,
                        start_week,
                        end_week,
                    );
                    course.course_type = ty;
                    result.push(course);
                }
                i += 2;
            }
            count_day += 1;
        }
    }
    result
}

/// confidence(:134-144): 现代结构/table1+span 100, es.bnuz 90, table1 70。
pub fn confidence(source: &str) -> i32 {
    let doc = Html::parse_document(source);
    let table1 = ch::select_first(&doc, "#table1").is_some();
    if ch::select_first(&doc, "#schedule div[ng-repeat=\"c in s.info\"]").is_some() {
        100
    } else if table1 && source.contains("</span>") {
        100
    } else if source.contains("es.bnuz") {
        90
    } else if table1 {
        70
    } else {
        0
    }
}

/// matchedFeatures(:146-152)。
pub fn matched_features(source: &str) -> Vec<String> {
    let mut out = Vec::new();
    let doc = Html::parse_document(source);
    if ch::select_first(&doc, "#schedule div[ng-repeat=\"c in s.info\"]").is_some() {
        out.push("schedule-course-paragraphs".to_string());
    }
    if source.contains("table1") {
        out.push("id=table1".to_string());
    }
    if source.contains("</span>") {
        out.push("<span>课程名</span>".to_string());
    }
    if source.contains("es.bnuz") {
        out.push("URL=es.bnuz".to_string());
    }
    if source.contains('{') && source.contains('周') {
        out.push("{N-M周}".to_string());
    }
    out
}
