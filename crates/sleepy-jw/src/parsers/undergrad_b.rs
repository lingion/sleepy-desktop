//! JwUndergradBHtmlParser.kt(272 行, b356e2349)直译: 六个本科声明协议
//! huat/seu_2017/shu2024/tju/hqu/changzhou 的行映射。
//! companion range/weeks/endNode/mergeRanges/valid 供 BGrid 族共用(pub(crate))。
//! shuPeriods 已在 periods.rs 落地(SHU_PERIODS 单点), 此处不重复;
//! tableName() 对位 shu2024 来源表名。BGrid(sicnu/nuist/sit/sysu)在
//! undergrad_b_grid.rs 单独落地。confidence/matchedFeatures 继承基类 0/空。

use scraper::Html;

use crate::course::Course;

use super::common as c;
use sleepy_core::wakeup::compat::html as ch;

/// companion range(:232-237): 整串匹配数字区间, 首 > 0 且末 >= 首。
pub(crate) fn range(raw: &str) -> Option<(i32, i32)> {
    let m = c::match_entire(r"([0-9]+)(?:\s*[-~]\s*([0-9]+))?", c::trim(raw))?;
    let first = c::to_int(&m[1])?;
    let last_raw = if m[2].is_empty() {
        m[1].clone()
    } else {
        m[2].clone()
    };
    let last = c::to_int(&last_raw)?;
    if first > 0 && last >= first {
        Some((first, last))
    } else {
        None
    }
}

/// companion weeks(:239-248): 任一片段坏 → 整表拒绝(不保留合法前缀)。
pub(crate) fn weeks(raw: &str) -> Vec<(i32, i32, i32)> {
    let pieces = split_re(r"[,，、\\/ ]+", c::trim(raw));
    let mut output = Vec::new();
    for piece in pieces {
        let Some(m) = c::match_entire(
            r"(?:第)?([0-9]+(?:[-~][0-9]+)?)(?:周)?(?:[（(]?([单双])[)）]?(?:周)?)?",
            c::trim(&piece),
        ) else {
            return Vec::new();
        };
        let Some(r) = range(&m[1]) else {
            return Vec::new();
        };
        let parity = match m[2].as_str() {
            "单" => 1,
            "双" => 2,
            _ => 0,
        };
        output.push((r.0, r.1, parity));
    }
    output
}

/// companion endNode(:250-251): start/length 均 > 0 且不溢出 i32。
pub(crate) fn end_node(start: i32, length: i32) -> Option<i32> {
    let value = start as i64 + length as i64 - 1;
    if start > 0 && length > 0 && value <= i32::MAX as i64 {
        Some(value as i32)
    } else {
        None
    }
}

/// companion mergeRanges(:253-262): 排序后相邻/相接区间合并, 稀疏洞保留。
pub(crate) fn merge_ranges(values: &[(i32, i32)]) -> Vec<(i32, i32)> {
    let mut sorted: Vec<(i32, i32)> = values.to_vec();
    sorted.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
    let mut output: Vec<(i32, i32)> = Vec::new();
    for value in sorted {
        if let Some(previous) = output.last_mut() {
            if value.0 as i64 <= previous.1 as i64 + 1 {
                previous.1 = previous.1.max(value.1);
                continue;
            }
        }
        output.push(value);
    }
    output
}

/// companion valid(:264-266): 奇偶一致性 = type 0 或首周奇偶相符或跨周。
pub(crate) fn valid(course: &Course) -> bool {
    !c::is_blank(&course.name)
        && (1..=7).contains(&course.day)
        && course.start_node > 0
        && course.end_node >= course.start_node
        && course.start_week > 0
        && course.end_week >= course.start_week
        && (0..=2).contains(&course.course_type)
        && (course.course_type == 0
            || course.start_week % 2 == course.course_type % 2
            || course.end_week > course.start_week)
}

/// Kotlin Regex.split: 保留空段。
fn split_re(pattern: &str, input: &str) -> Vec<String> {
    let re = c::java_regex(pattern_leak(pattern));
    re.split(input)
        .filter_map(Result::ok)
        .map(str::to_string)
        .collect()
}

fn pattern_leak(pattern: &str) -> &'static str {
    // java_regex 缓存以 &'static str 为键; 本模块的分隔模式全部为字面量。
    match pattern {
        r"[,，、\\/ ]+" => r"[,，、\\/ ]+",
        r"\s+" => r"\s+",
        r"(?i)<br\s*/?>" => r"(?i)<br\s*/?>",
        r"\(.*?\)" => r"\(.*?\)",
        _ => Box::leak(pattern.to_string().into_boxed_str()),
    }
}

fn course_typed(
    name: &str,
    room: &str,
    teacher: &str,
    day: i32,
    start_node: i32,
    end_node: i32,
    start_week: i32,
    end_week: i32,
    parity: i32,
    credit: f32,
) -> Course {
    let mut course = Course::new(
        name, room, teacher, day, start_node, end_node, start_week, end_week,
    );
    course.course_type = parity;
    course.credit = credit;
    course
}

/// lines(cell)(:21): innerHTML 按 <br> 切分后逐段 parse_text。
fn lines(cell: scraper::ElementRef<'_>) -> Vec<String> {
    split_re(r"(?i)<br\s*/?>", &ch::inner_html(cell))
        .iter()
        .map(|html| ch::parse_text(html))
        .collect()
}

/// generateCourseList(:10-18): 协议路由 + valid 出口过滤。
pub fn generate(source: &str, protocol: &str) -> Vec<Course> {
    let doc = Html::parse_document(source);
    let courses = match protocol {
        "huat" => huat(&doc),
        "seu_2017" => seu2017(&doc),
        "shu2024" => shu2024(&doc),
        "tju" => tju(&doc),
        "hqu" => hqu(&doc),
        "changzhou" => changzhou(&doc),
        _ => Vec::new(),
    };
    courses.into_iter().filter(valid).collect()
}

/// huat(:23-57): valign=middle 行 × 无 align 子列, tbody 文本尾周次拆空格。
fn huat(doc: &Html) -> Vec<Course> {
    let Some(table) = c::by_id(doc.root_element(), "ctl00_ContentPlaceHolder1_CourseTable") else {
        return Vec::new();
    };
    let mut output = Vec::new();
    let tail = c::java_regex(r"([0-9]+)-([0-9]+周[（）全半]*)$");
    for (row_index, row) in c::element_select(table, "[valign=middle]")
        .iter()
        .enumerate()
    {
        let row_index = row_index as i64;
        let mut day = 0;
        for cell in ch::children(*row) {
            if ch::has_attr(cell, "align") {
                continue;
            }
            day += 1;
            for body in c::element_select(cell, "tbody") {
                let raw = c::text(body);
                // Kotlin replace(Regex("$1 - $2")): 仅末尾 "N-M周…" 段插空格。
                let value = match c::find_cached(tail, &raw) {
                    Some(caps) => format!(
                        "{}{} - {}",
                        &raw[..caps.get(0).unwrap().start()],
                        caps.get(1).unwrap().as_str(),
                        caps.get(2).unwrap().as_str()
                    ),
                    None => raw.clone(),
                };
                let fields: Vec<&str> = c::trim(&value).split(' ').collect();
                if fields.len() < 5 {
                    continue;
                }
                let Some(start_week) = c::to_int(fields[fields.len() - 3]) else {
                    continue;
                };
                let end_raw: String = fields[fields.len() - 1]
                    .chars()
                    .filter(|ch| !"周（）全半".contains(*ch))
                    .collect();
                let Some(end_week) = c::to_int(&end_raw) else {
                    continue;
                };
                let mut teacher = "未知教师".to_string();
                let mut room = "未知教室".to_string();
                match fields.len() {
                    6 => {
                        if fields[fields.len() - 4].contains('H') {
                            teacher = fields[1].to_string();
                        } else {
                            room = fields[2].to_string();
                        }
                    }
                    7 => {
                        teacher = fields[1].to_string();
                        room = fields[3].to_string();
                    }
                    n if n > 7 => {
                        let candidate = fields[fields.len() - 4];
                        let has_room = c::match_entire(r"[0-9]{4}", candidate).is_some();
                        if has_room {
                            room = candidate.to_string();
                        }
                        let stop = fields.len() - if has_room { 5 } else { 4 };
                        teacher = fields[1..stop].join(" ");
                    }
                    _ => {}
                }
                let start_long = row_index * 2 + 1;
                if start_long > i32::MAX as i64 {
                    continue;
                }
                let start = start_long as i32;
                let Some(end) = end_node(start, if row_index == 4 { 3 } else { 2 }) else {
                    continue;
                };
                output.push(Course::new(
                    fields[0], &room, &teacher, day, start, end, start_week, end_week,
                ));
            }
        }
    }
    output
}

/// seu2017(:59-90): 首表教师/学分关联, 末表 <br> 三行组, 表头列不计日序。
fn seu2017(doc: &Html) -> Vec<Course> {
    let tables = crate::html::select(doc, ".tableline");
    if tables.len() < 2 {
        return Vec::new();
    }
    let mut teachers: std::collections::HashMap<String, (String, f32)> =
        std::collections::HashMap::new();
    let first_rows = c::element_select(*tables.first().unwrap(), "tr");
    for row in first_rows.iter().skip(1) {
        let cells = c::element_select(*row, "td");
        if cells.len() >= 4 {
            teachers.insert(
                c::trim(&c::text(cells[1])).to_string(),
                (
                    c::trim(&c::text(cells[2])).to_string(),
                    c::to_float(c::trim(&c::text(cells[3]))).unwrap_or(0.0),
                ),
            );
        }
    }
    let headers = [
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
    let mut output = Vec::new();
    let last_rows = c::element_select(*tables.last().unwrap(), "tr");
    for row in last_rows.iter().skip(1) {
        let mut day = 0;
        for cell in c::element_select(*row, "td") {
            if headers.contains(&c::trim(&c::text(cell))) {
                continue;
            }
            let fields = lines(cell);
            for entry in fields.chunks(3) {
                if entry.len() != 3 {
                    continue;
                }
                let Some(timing) = c::match_entire(r"\[([^]]+)周]([^节]+)节", &entry[1]) else {
                    continue;
                };
                let Some(nodes) = range(&timing[2]) else {
                    continue;
                };
                let name = &entry[0];
                let (teacher, credit) = teachers.get(name).cloned().unwrap_or((String::new(), 0.0));
                let parity = if entry[2].contains("(单)") {
                    1
                } else if entry[2].contains("(双)") {
                    2
                } else {
                    0
                };
                let room = entry[2].replace("(单)", "").replace("(双)", "");
                for (first, last, _) in weeks(&timing[1]) {
                    output.push(course_typed(
                        name, &room, &teacher, day, nodes.0, nodes.1, first, last, parity, credit,
                    ));
                }
            }
            day += 1;
        }
    }
    output
}

/// shu2024(:92-110): 卡片优先, 无卡片输出回退桌面表格(11 列)。
fn shu2024(doc: &Html) -> Vec<Course> {
    let mut output = Vec::new();
    for card in crate::html::select(doc, "div.arranged-content div.el-card.arranged-course-card") {
        let mut fields: std::collections::HashMap<String, String> =
            std::collections::HashMap::new();
        for item in c::element_select(card, "div.card-item.cv-clearfix") {
            let label_text = c::elements_text(&c::element_select(item, "div.label.cv-pull-left"));
            let label = c::trim(&label_text);
            let label = label.strip_suffix(':').unwrap_or(label).to_string();
            let value = c::trim(&c::elements_text(&c::element_select(
                item,
                "div.value.cv-pull-left",
            )))
            .to_string();
            fields.insert(label, value);
        }
        let get = |key: &str| fields.get(key).cloned().unwrap_or_default();
        let credit = c::to_float(&get("学分")).unwrap_or(0.0);
        output.extend(shu_courses(
            &get("课程名"),
            &get("上课教师"),
            &get("上课地点"),
            &get("上课时间"),
            credit,
        ));
    }
    if !output.is_empty() {
        return output;
    }
    for row in crate::html::select(
        doc,
        "div.arranged-content table.el-table__body tbody tr.el-table__row",
    ) {
        let cells = c::element_select(row, "td");
        if cells.len() < 11 {
            continue;
        }
        let value = |index: usize| c::trim(&c::text(cells[index])).to_string();
        let credit = c::to_float(&value(3)).unwrap_or(0.0);
        output.extend(shu_courses(
            &value(1),
            &value(5),
            &value(7),
            &value(6),
            credit,
        ));
    }
    output
}

/// shuCourses(:112-135): 星期+节次+奇偶+周次列表整串匹配; 坏段整体拒绝该段。
fn shu_courses(name: &str, teacher: &str, room: &str, timing: &str, credit: f32) -> Vec<Course> {
    let mut output = Vec::new();
    for part in split_re(r"\s+", timing) {
        if c::is_blank(&part) {
            continue;
        }
        let Some(m) = c::match_entire(
            r"([一二三四五六日])([0-9]+)-([0-9]+)([单双]?)(?:\(([^()]*)\))?([单双]?)",
            &part,
        ) else {
            continue;
        };
        if !m[4].is_empty() && !m[6].is_empty() {
            continue;
        }
        let parity = match format!("{}{}", m[4], m[6]).as_str() {
            "单" => 1,
            "双" => 2,
            _ => 0,
        };
        let raw_weeks = &m[5];
        let parsed: Vec<(i32, i32)> = if c::is_blank(raw_weeks) {
            vec![(1, 10)]
        } else {
            let mut values = Vec::new();
            let mut bad = false;
            for segment in raw_weeks.split(',') {
                match c::match_entire(r"(?:第)?([0-9]+(?:[-~][0-9]+)?)(?:周)?", segment)
                    .and_then(|token| range(&token[1]))
                {
                    Some(r) => values.push(r),
                    None => {
                        bad = true;
                        break;
                    }
                }
            }
            if bad {
                continue;
            }
            values
        };
        let day = "一二三四五六日"
            .find(m[1].as_str())
            .map(|byte| "一二三四五六日"[..byte].chars().count() as i32 + 1)
            .unwrap_or(0);
        let Some(nodes) = range(&format!("{}-{}", m[2], m[3])) else {
            continue;
        };
        // Merge intervals without expanding individual weeks; sparse holes remain absent.
        for (first, last) in merge_ranges(&parsed) {
            output.push(course_typed(
                name, room, teacher, day, nodes.0, nodes.1, first, last, parity, credit,
            ));
        }
    }
    output
}

/// tableName(:137-142): 仅 shu2024; 学年标题 → "26-27秋" 形态。
pub fn table_name(source: &str, protocol: &str) -> Option<String> {
    if protocol != "shu2024" {
        return None;
    }
    let doc = Html::parse_document(source);
    let title = crate::html::select_first(&doc, "a.gologin-btn span.el-link--inner")
        .map(ch::own_text)
        .unwrap_or_default();
    let (_, groups, _, _) = c::regex_find(r"(\d{4})-(\d{4})学年(\S+)季学期", &title)?;
    let take_last2 = |s: &str| -> String {
        s.chars()
            .rev()
            .take(2)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect()
    };
    Some(format!(
        "{}-{}{}",
        take_last2(&groups[1]),
        take_last2(&groups[2]),
        groups[3]
    ))
}

/// tju(:144-167): 表头列名定位, ",星期" 分片整串匹配, 教师去括注逗号连接。
fn tju(doc: &Html) -> Vec<Course> {
    let Some(header) = crate::html::select_first(doc, ".el-table__header") else {
        return Vec::new();
    };
    let headers: Vec<String> = c::element_select(header, "th")
        .iter()
        .map(|th| c::trim(&c::text(*th)).to_string())
        .collect();
    let column = |label: &str| {
        headers
            .iter()
            .position(|h| h.contains(label))
            .map(|p| p as i32)
            .unwrap_or(-1)
    };
    let name_column = column("课程名称");
    let teacher_column = column("教师");
    if name_column < 0 || teacher_column < 0 {
        return Vec::new();
    }
    let mut output = Vec::new();
    let body_rows = crate::html::select_first(doc, ".el-table__body")
        .map(|body| c::element_select(body, "tr"))
        .unwrap_or_default();
    for row in body_rows {
        let cells = c::element_select(row, "td");
        let value = |index: i32| {
            if index < 0 {
                String::new()
            } else {
                cells
                    .get(index as usize)
                    .map(|cell| c::trim(&c::text(*cell)).to_string())
                    .unwrap_or_default()
            }
        };
        let mut timing = value(column("上课时间"));
        if c::is_blank(&timing) {
            timing = value(column("教学安排"));
        }
        for part in timing.split(",星期") {
            let Some(m) = c::match_entire(
                r"(?:星期)?([一二三四五六日天])\s+(\d+(?:-\d+)?)节\[([^]]+)](.*)",
                c::trim(part),
            ) else {
                continue;
            };
            let day_char = m[1].replace('天', "日");
            let day = "一二三四五六日"
                .find(day_char.as_str())
                .map(|byte| "一二三四五六日"[..byte].chars().count() as i32 + 1)
                .unwrap_or(0);
            let Some(nodes) = range(&m[2]) else { continue };
            let teacher = split_re(r"\(.*?\)", &value(teacher_column))
                .into_iter()
                .filter(|piece| !c::is_blank(piece))
                .collect::<Vec<_>>()
                .join(",");
            let room = if column("上课地点") < 0 {
                m[4].clone()
            } else {
                value(column("上课地点"))
            };
            let credit = c::to_float(&value(column("学分"))).unwrap_or(0.0);
            let note = value(column("备注"));
            for (first, last, parity) in weeks(&m[3]) {
                let mut course = course_typed(
                    &value(name_column),
                    &room,
                    &teacher,
                    day,
                    nodes.0,
                    nodes.1,
                    first,
                    last,
                    parity,
                    credit,
                );
                course.note = note.clone();
                output.push(course);
            }
        }
    }
    output
}

/// hqu(:169-200): 计划表最长唯一名匹配; 行=日 列=节对, (N节) 覆写节数。
fn hqu(doc: &Html) -> Vec<Course> {
    #[derive(Clone)]
    struct Plan {
        name: String,
        teacher: String,
        credit: f32,
    }
    let plans: Vec<Plan> = c::by_id(doc.root_element(), "CoursePlanTable")
        .map(|table| c::element_select(table, "tr"))
        .unwrap_or_default()
        .iter()
        .filter_map(|row| {
            let cells = c::element_select(*row, "td");
            if cells.len() < 3 || c::is_blank(&c::text(cells[0])) {
                None
            } else {
                Some(Plan {
                    name: c::trim(&c::text(cells[0])).to_string(),
                    teacher: c::trim(&c::text(cells[1])).to_string(),
                    credit: c::to_float(c::trim(&c::text(cells[2]))).unwrap_or(0.0),
                })
            }
        })
        .collect();
    let mut output = Vec::new();
    let rows = c::by_id(doc.root_element(), "ArrangeTable")
        .map(|table| c::element_select(table, "tr"))
        .unwrap_or_default();
    let week_re = c::java_regex(r"\d+周");
    let length_re = c::java_regex(r"\((\d+)节\)");
    for (day, row) in rows.iter().enumerate() {
        let day = day as i32;
        if day == 0 {
            continue;
        }
        for (column, cell) in c::element_select(*row, "td").iter().enumerate() {
            let column = column as i64;
            if column == 0 {
                continue;
            }
            let parts: Vec<String> = c::element_select(*cell, "div")
                .iter()
                .map(|div| c::trim(&c::text(*div)).to_string())
                .collect();
            if parts.is_empty() {
                continue;
            }
            let mut candidates: Vec<Plan> = Vec::new();
            for plan in plans.iter().filter(|plan| parts[0].ends_with(&plan.name)) {
                // Kotlin distinct(): 全表去重(数据类全字段相等), 保首现序。
                if !candidates.iter().any(|seen: &Plan| {
                    seen.name == plan.name
                        && seen.teacher == plan.teacher
                        && seen.credit.to_bits() == plan.credit.to_bits()
                }) {
                    candidates.push(plan.clone());
                }
            }
            let longest = candidates
                .iter()
                .map(|plan| plan.name.chars().count())
                .max();
            let longest_matches: Vec<&Plan> = candidates
                .iter()
                .filter(|plan| Some(plan.name.chars().count()) == longest)
                .collect();
            let plan = if longest_matches.len() == 1 {
                Some(longest_matches[0])
            } else {
                None
            };
            let name = plan
                .map(|p| p.name.clone())
                .unwrap_or_else(|| parts[0].clone());
            let Some(week_index) = parts
                .iter()
                .rposition(|part| week_re.is_match(part).unwrap_or(false))
            else {
                continue;
            };
            if week_index < 1 {
                continue;
            }
            let mut room = parts[week_index - 1].clone();
            let start_long = (column - 1) * 2 + 1;
            if !(1..=i32::MAX as i64).contains(&start_long) {
                continue;
            }
            let start = start_long as i32;
            let length_hit = c::find_cached(length_re, &room);
            let count = match &length_hit {
                Some(caps) => match c::to_int(caps.get(1).unwrap().as_str()) {
                    Some(count) => count,
                    None => continue,
                },
                None => {
                    if start < 11 {
                        2
                    } else {
                        3
                    }
                }
            };
            let Some(end) = end_node(start, count) else {
                continue;
            };
            if let Some(caps) = &length_hit {
                room = room.replacen(caps.get(0).unwrap().as_str(), "", 1);
            }
            let cell_html = ch::inner_html(*cell);
            let parity = if cell_html.contains("单周") {
                1
            } else if cell_html.contains("双周") {
                2
            } else {
                0
            };
            let week_text = parts[week_index]
                .split('周')
                .next()
                .unwrap_or("")
                .to_string();
            for (first, last, _) in weeks(&week_text) {
                output.push(course_typed(
                    &name,
                    &room,
                    plan.map(|p| p.teacher.clone()).unwrap_or_default().as_str(),
                    day,
                    start,
                    end,
                    first,
                    last,
                    parity,
                    plan.map(|p| p.credit).unwrap_or(0.0),
                ));
            }
        }
    }
    output
}

/// changzhou(:202-229): GVxkall 教师关联, GVxkkb 行=节 列=日, '/' 前缀拼名。
fn changzhou(doc: &Html) -> Vec<Course> {
    let mut teachers: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    let teacher_rows = c::by_id(doc.root_element(), "GVxkall")
        .map(|table| c::element_select(table, ".dg1-item"))
        .unwrap_or_default();
    for row in teacher_rows {
        let cells = c::element_select(row, "td");
        if cells.len() >= 6 {
            teachers.insert(c::text(cells[1]), c::text(cells[5]));
        }
    }
    let mut output = Vec::new();
    let rows = c::by_id(doc.root_element(), "GVxkkb")
        .map(|table| c::element_select(table, ".dg1-item"))
        .unwrap_or_default();
    for (node, row) in rows.iter().enumerate() {
        let node = node as i32;
        for (day, cell) in c::element_select(*row, "td").iter().enumerate() {
            let day = day as i32;
            if day == 0 {
                continue;
            }
            let mut prefix = String::new();
            for part in c::text(*cell).split('/') {
                if c::is_blank(part) {
                    continue;
                }
                let fields: Vec<&str> = c::trim(part).split(' ').collect();
                if fields.len() != 4 {
                    prefix = format!("{prefix}{}/", c::trim(part));
                    continue;
                }
                let ranges = weeks(fields[3]);
                if ranges.is_empty() {
                    prefix = format!("{prefix}{}/", c::trim(part));
                    continue;
                }
                let parity = match fields[2] {
                    "单" => 1,
                    "双" => 2,
                    _ => 0,
                };
                let teacher = teachers.get(fields[0]).cloned().unwrap_or_default();
                for (first, last, _) in ranges {
                    output.push(course_typed(
                        &format!("{prefix}{}", fields[0]),
                        fields[1],
                        &teacher,
                        day,
                        node + 1,
                        node + 1,
                        first,
                        last,
                        parity,
                        0.0,
                    ));
                }
                prefix = String::new();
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
