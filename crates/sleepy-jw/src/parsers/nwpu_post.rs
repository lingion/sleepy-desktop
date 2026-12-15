//! JwNwpuPostParser.kt(228 行, b356e2349)直译: 西工大研究生一维清单课表。
//! #sample-table-1 锚; thead th 列头 contains 匹配八列; td 内 br 置换行后
//! wholeText(文本原样, 无块级补行); 上课时间逐行: 教室 + (周次 星期 节次);
//! 周次 第a-b周/第a周(1..60); 星期 lookahead 分段; 上0/中4/下6/晚10 节次偏移
//! (base+end<=13); distinct sorted 连续聚类合并出多条。

use std::collections::BTreeSet;

use scraper::Html;

use sleepy_core::wakeup::compat::html as ch;

use crate::course::Course;

use super::common as c;

/// Jsoup wholeText(): br 已 replaceWith TextNode("\n"), 其余文本节点原样,
/// 无块级尾换行(core whole_text_with_breaks 是 kbDiv 变体含 hr/div/p/li, 此处不用)。
fn whole_text_br(el: scraper::ElementRef<'_>) -> String {
    let mut out = String::new();
    for edge in el.traverse() {
        if let ego_tree::iter::Edge::Open(node) = edge {
            match node.value() {
                scraper::node::Node::Text(t) => out.push_str(&t.text),
                scraper::node::Node::Element(e) if e.name() == "br" => out.push('\n'),
                _ => {}
            }
        }
    }
    out
}

/// substringBefore(char): 找不到返回原串。
fn substring_before(s: &str, delim: char) -> &str {
    match s.find(delim) {
        Some(i) => &s[..i],
        None => s,
    }
}

/// substringAfter(char): 找不到返回原串。
fn substring_after(s: &str, delim: char) -> &str {
    match s.find(delim) {
        Some(i) => &s[i + delim.len_utf8()..],
        None => s,
    }
}

/// sectionBaseMap(:22-27)。
fn section_base(ch_: &str) -> i32 {
    match ch_ {
        "上" => 0,
        "中" => 4,
        "下" => 6,
        "晚" => 10,
        _ => 0,
    }
}

const DAY_NAMES: [&str; 7] = [
    "星期一",
    "星期二",
    "星期三",
    "星期四",
    "星期五",
    "星期六",
    "星期日",
];

/// confidence(:31-37)。
pub fn confidence(source: &str) -> i32 {
    let mut score = 0;
    if source.contains("id=\"sample-table-1\"") || source.contains("id='sample-table-1'") {
        score += 70;
    }
    if source.contains("上课时间") && source.contains("课程编号") {
        score += 20;
    }
    if source.contains("主讲教师") || source.contains("班级名称") {
        score += 10;
    }
    score.min(100)
}

/// matchedFeatures(:39-43)。
pub fn matched_features(source: &str) -> Vec<String> {
    let mut hits = Vec::new();
    if source.contains("sample-table-1") {
        hits.push("id:sample-table-1".to_string());
    }
    if source.contains("上课时间") {
        hits.push("col:上课时间".to_string());
    }
    if source.contains("主讲教师") {
        hits.push("col:主讲教师".to_string());
    }
    hits
}

/// generateCourseList → parse(:47-227)。
pub fn generate(source: &str) -> Vec<Course> {
    let doc = Html::parse_document(source);
    let Some(table) = ch::select_first(&doc, "#sample-table-1") else {
        return Vec::new();
    };
    let th_headers: Vec<String> = ch::element_select(table, "thead tr th")
        .into_iter()
        .map(|th| c::trim(&ch::text(th)).to_string())
        .collect();
    let tr_rows = ch::element_select(table, "tbody tr");
    if tr_rows.is_empty() {
        return Vec::new();
    }
    let week_range_re = c::java_regex(r"第(\d+)-(\d+)周");
    let single_week_re = c::java_regex(r"第(\d+)周");
    let day_re = c::java_regex(r"星期.+?(?=<|星期|$)");
    let node_re = c::java_regex(r"([上中下晚])?(\d+)(?:-(\d+))?节?");
    let mut courses: Vec<Course> = Vec::new();
    for tr in tr_rows {
        let tds = ch::element_select(tr, "td");
        if tds.is_empty() {
            continue;
        }
        let mut department = String::new();
        let mut course_code = String::new();
        let mut course_name = String::new();
        let mut class_name = String::new();
        let mut teacher = String::new();
        let mut credit = 0.0f32;
        let mut class_note = String::new();
        let mut time_room_raw = String::new();
        for (col_idx, td) in tds.iter().enumerate() {
            let td_text = c::trim(&whole_text_br(*td)).to_string();
            let th_text = th_headers.get(col_idx).map(String::as_str).unwrap_or("");
            if th_text.contains("院系") {
                department = td_text;
            } else if th_text.contains("课程编号") {
                course_code = td_text;
            } else if th_text.contains("课程名称") {
                course_name = td_text;
            } else if th_text.contains("班级名称") {
                class_name = td_text;
            } else if th_text.contains("主讲教师") {
                teacher = td_text;
            } else if th_text.contains("学分") {
                credit = c::to_float(&td_text)
                    .filter(|v| v.is_finite() && *v >= 0.0)
                    .unwrap_or(0.0);
            } else if th_text.contains("班级说明") {
                class_note = td_text;
            } else if th_text.contains("上课时间") {
                time_room_raw = td_text;
            }
        }
        if c::is_blank(&course_name) || c::is_blank(&time_room_raw) {
            continue;
        }
        let combined_name = if !c::is_blank(&class_name) {
            format!("{course_name}({class_name})")
        } else {
            course_name.clone()
        };
        let note = [
            department.as_str(),
            course_code.as_str(),
            class_note.as_str(),
        ]
        .into_iter()
        .filter(|it| !c::is_blank(it))
        .collect::<Vec<_>>()
        .join(" ");
        let lines: Vec<&str> = time_room_raw
            .split('\n')
            .map(|it| c::trim(it))
            .filter(|it| !it.is_empty())
            .collect();
        for line in lines {
            let room = if !line.starts_with('(') && line.contains('(') {
                c::trim(&substring_before(line, '(').replace('-', " ")).to_string()
            } else if !line.contains('(') {
                c::trim(&line.replace('-', " ")).to_string()
            } else {
                "无地点".to_string()
            };
            let time_content = if line.contains('(') && line.contains(')') {
                substring_before(substring_after(line, '('), ')')
            } else {
                line
            };
            let (start_week, end_week) =
                if let Some(m) = week_range_re.captures(time_content).ok().flatten() {
                    let (Some(a), Some(b)) = (c::to_int(&m[1]), c::to_int(&m[2])) else {
                        continue;
                    };
                    (a, b)
                } else if let Some(m) = single_week_re.captures(time_content).ok().flatten() {
                    let Some(a) = c::to_int(&m[1]) else { continue };
                    (a, a)
                } else {
                    continue;
                };
            if !(1..=60).contains(&start_week) || !(start_week..=60).contains(&end_week) {
                continue;
            }
            let week_type = if start_week == end_week {
                0
            } else if time_content.contains("单周") {
                1
            } else if time_content.contains("双周") {
                2
            } else {
                0
            };
            let mut day_segments: Vec<String> = day_re
                .find_iter(time_content)
                .filter_map(|m| m.ok())
                .map(|m| m.as_str().to_string())
                .collect();
            if day_segments.is_empty() && time_content.contains("星期") {
                day_segments.push(time_content.to_string());
            }
            for day_seg in &day_segments {
                let day_str: String = day_seg.chars().take(3).collect();
                let Some(day_idx) = DAY_NAMES.iter().position(|&d| d == day_str) else {
                    continue;
                };
                let day = day_idx as i32 + 1;
                let mut nodes: Vec<i32> = Vec::new();
                for m in node_re
                    .captures_iter(substring_before(day_seg, '第'))
                    .filter_map(|m| m.ok())
                {
                    let Some(start_num) = m.get(2).and_then(|g| c::to_int(g.as_str())) else {
                        continue;
                    };
                    let end_num = match m.get(3) {
                        Some(g) => match c::to_int(g.as_str()) {
                            Some(v) => v,
                            None => continue,
                        },
                        None => start_num,
                    };
                    let base = m.get(1).map(|g| section_base(g.as_str())).unwrap_or(0);
                    if !(1..=13).contains(&start_num)
                        || !(start_num..=13).contains(&end_num)
                        || base + end_num > 13
                    {
                        continue;
                    }
                    for n in start_num..=end_num {
                        nodes.push(base + n);
                    }
                }
                if nodes.is_empty() {
                    continue;
                }
                let ordered: Vec<i32> = nodes
                    .into_iter()
                    .collect::<BTreeSet<_>>()
                    .into_iter()
                    .collect();
                let emit = |sn: i32, en: i32, courses: &mut Vec<Course>| {
                    let mut course = Course::new(
                        &combined_name,
                        &room,
                        &teacher,
                        day,
                        sn,
                        en,
                        start_week,
                        end_week,
                    );
                    course.course_type = week_type;
                    course.credit = credit;
                    course.note = note.clone();
                    courses.push(course);
                };
                let mut cur_start = ordered[0];
                let mut cur_end = ordered[0];
                for &n in &ordered[1..] {
                    if n == cur_end + 1 {
                        cur_end = n;
                    } else {
                        emit(cur_start, cur_end, &mut courses);
                        cur_start = n;
                        cur_end = n;
                    }
                }
                emit(cur_start, cur_end, &mut courses);
            }
        }
    }
    courses
}
