//! JwUrpParser.kt(204 行, b356e2349)1:1 直译:
//! 先 td[id=<day>_<node>] 网格变体(div.class_div p>=5), 否则
//! displayTag / table-striped / #tb 三选择器表格链; tbody>tr 按最近 table 过滤,
//! rowspan 进位、continuation 元数据继承、逗号周次走
//! weekIntList2WeekBeanList 共享状态机(kingosoft.rs 单点)。

use scraper::{ElementRef, Html};

use crate::bounds::{explicit_schedule_pair, EXPLICIT_SCHEDULE_RESOURCE_BOUND as BOUND};
use crate::course::Course;
use crate::week_ranges::{school_node_ranges, school_week_ranges};

use super::common as c;
use super::kingosoft::week_int_list_to_week_bean_list;

pub fn generate(source: &str) -> Vec<Course> {
    let doc = Html::parse_document(source);
    let root = doc.root_element();
    let grid = parse_urp_grid(root);
    if !grid.is_empty() {
        return grid;
    }
    select_tables(root)
        .into_iter()
        .flat_map(parse_table)
        .collect()
}

/// Jsoup select("table.displayTag, table.table.table-striped.table-bordered, table#tb"),
/// 合并结果按文档序。
fn select_tables<'a>(root: ElementRef<'a>) -> Vec<ElementRef<'a>> {
    c::by_tag(root, "table")
        .into_iter()
        .filter(|t| {
            let classes: Vec<&str> = t.value().classes().collect();
            classes.contains(&"displayTag")
                || (classes.contains(&"table")
                    && classes.contains(&"table-striped")
                    && classes.contains(&"table-bordered"))
                || t.value().attr("id") == Some("tb")
        })
        .collect()
}

fn parse_table(table: ElementRef<'_>) -> Vec<Course> {
    let headers: Vec<String> = c::by_tag(table, "thead")
        .into_iter()
        .flat_map(|h| c::by_tag(h, "th"))
        .map(|th| c::trim(&c::text(th)).to_string())
        .collect();
    let column = |label: &str| {
        headers
            .iter()
            .position(|h| h.contains(label))
            .map(|p| p as i32)
            .unwrap_or(-1)
    };
    let name_index = column("课程名");
    let teacher_index = column("教师");
    let week_index = column("周次");
    let day_index = column("星期");
    let node_index = column("节次");
    let step_index = column("节数");
    let building_index = column("教学楼");
    let room_index = column("教室");
    let credit_index = column("学分");
    if [name_index, week_index, day_index, node_index]
        .iter()
        .any(|&i| i < 0)
    {
        return Vec::new();
    }
    // 基线:38 rows = table.select("tbody > tr").filter { it.closest("table") == table }
    // 候选行含全部后代 tbody 的 tr, 逐行校验最近 table 祖先等于当前表,
    // 内嵌布局小表的行不得被外层列位消费。
    let rows: Vec<ElementRef<'_>> = c::by_tag(table, "tbody")
        .into_iter()
        .flat_map(|b| b.children().filter_map(ElementRef::wrap))
        .filter(|tr| tr.value().name() == "tr")
        .filter(|tr| {
            tr.ancestors()
                .filter_map(ElementRef::wrap)
                .find(|el| el.value().name() == "table")
                .map(|nearest| nearest.id() == table.id())
                .unwrap_or(false)
        })
        .collect();
    let mut carried: Vec<Option<(ElementRef<'_>, usize)>> = vec![None; headers.len()];
    let mut previous_metadata: Option<Vec<String>> = None;
    let mut courses = Vec::new();
    for (row_index, row) in rows.iter().enumerate() {
        let mut cells: Vec<Option<ElementRef<'_>>> = vec![None; headers.len()];
        for (index, entry) in carried.iter().enumerate() {
            if let Some((cell, through)) = entry {
                if *through >= row_index {
                    cells[index] = Some(*cell);
                }
            }
        }
        let direct_cells: Vec<ElementRef<'_>> = row
            .children()
            .filter_map(ElementRef::wrap)
            .filter(|td| td.value().name() == "td")
            .collect();
        let continuation = previous_metadata.is_some()
            && week_index > 0
            && [name_index, teacher_index, credit_index]
                .iter()
                .filter(|&&i| i >= 0)
                .all(|&i| i < week_index)
            && cells.iter().all(Option::is_none)
            && direct_cells.len() as i32 == headers.len() as i32 - week_index
            && direct_cells.iter().all(|td| {
                (!td.value().attr("rowspan").is_some() || td.value().attr("rowspan") == Some("1"))
                    && (!td.value().attr("colspan").is_some()
                        || td.value().attr("colspan") == Some("1"))
            });
        let mut cursor: usize = if continuation { week_index as usize } else { 0 };
        for cell in row.children().filter_map(ElementRef::wrap) {
            if cell.value().name() != "td" {
                return Vec::new();
            }
            let span = match cell.value().attr("rowspan") {
                Some(v) => c::to_int(v),
                None => Some(1),
            };
            let width = match cell.value().attr("colspan") {
                Some(v) => c::to_int(v),
                None => Some(1),
            };
            let Some(span) = span else { return Vec::new() };
            if span < 1 || span > (rows.len() - row_index) as i32 || width != Some(1) {
                return Vec::new();
            }
            while cursor < cells.len() && cells[cursor].is_some() {
                cursor += 1;
            }
            if cursor >= cells.len() {
                return Vec::new();
            }
            cells[cursor] = Some(cell);
            if span > 1 {
                carried[cursor] = Some((cell, row_index + span as usize - 1));
            }
            cursor += 1;
        }
        let skip = (0..cells.len())
            .any(|i| cells[i].is_none() && (!continuation || i as i32 >= week_index));
        if skip {
            continue;
        }
        fn text_at(
            index: i32,
            cells: &[Option<ElementRef<'_>>],
            previous: Option<&Vec<String>>,
            continuation: bool,
            week_index: i32,
        ) -> String {
            if continuation && index >= 0 && index < week_index {
                previous
                    .map(|p| p[index as usize].clone())
                    .unwrap_or_default()
            } else if index < 0 {
                String::new()
            } else {
                cells
                    .get(index as usize)
                    .and_then(|v| *v)
                    .map(|el| c::trim(&c::text(el)).to_string())
                    .unwrap_or_default()
            }
        }
        let prev_snapshot = previous_metadata.clone();
        let text = |index: i32| {
            text_at(
                index,
                &cells,
                prev_snapshot.as_ref(),
                continuation,
                week_index,
            )
        };
        let name = text(name_index);
        if name.is_empty() {
            continue;
        }
        if !continuation {
            previous_metadata = Some((0..week_index).map(text).collect());
        }
        let credit = c::to_float(&text(credit_index))
            .filter(|v| v.is_finite() && *v >= 0.0)
            .unwrap_or(0.0);
        let Some(day) = day_number(&text(day_index)) else {
            continue;
        };
        let ranges = node_ranges(&text(node_index));
        if ranges.is_empty() {
            continue;
        }
        let step = if step_index < 0 {
            None
        } else {
            match small_number(&text(step_index)) {
                Some(v) => Some(v),
                None => continue,
            }
        };
        if let Some(step) = step {
            if !(1..=BOUND).contains(&step) {
                continue;
            }
        }
        let week_text = text(week_index);
        let parsed_weeks = school_week_ranges(&week_text, true);
        let weeks = if week_text.contains(',') || week_text.contains('，') {
            let mut flat: Vec<i32> = parsed_weeks
                .iter()
                .flat_map(|&(first, last, parity)| {
                    (first..=last).filter(move |w| parity == 0 || w % 2 == parity % 2)
                })
                .collect();
            flat.sort_unstable();
            flat.dedup();
            week_int_list_to_week_bean_list(&flat)
        } else {
            parsed_weeks
        };
        for (start, end) in ranges {
            let last = match step {
                None => end,
                Some(step) => match crate::bounds::explicit_schedule_end(start, step) {
                    Some(v) => v,
                    None => continue,
                },
            };
            if !(1..=BOUND).contains(&start) || last < start || last > BOUND {
                continue;
            }
            for &(first_week, last_week, parity) in &weeks {
                let mut course = Course::new(
                    &name,
                    &(text(building_index) + &text(room_index)),
                    &text(teacher_index),
                    day,
                    start,
                    last,
                    first_week,
                    last_week,
                );
                course.course_type = parity;
                course.credit = credit;
                courses.push(course);
            }
        }
    }
    courses
}

fn day_number(raw: &str) -> Option<i32> {
    if let Some(v) = c::to_int(raw) {
        if (1..=7).contains(&v) {
            return Some(v);
        }
    }
    let stripped = raw.strip_prefix("星期").unwrap_or(raw);
    let stripped = stripped.strip_prefix("周").unwrap_or(stripped);
    match stripped {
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

fn small_number(raw: &str) -> Option<i32> {
    if let Some(v) = c::to_int(raw) {
        return Some(v);
    }
    match raw {
        "一" => Some(1),
        "二" => Some(2),
        "三" => Some(3),
        "四" => Some(4),
        "五" => Some(5),
        "六" => Some(6),
        "七" => Some(7),
        "八" => Some(8),
        "九" => Some(9),
        "十" => Some(10),
        "十一" => Some(11),
        "十二" => Some(12),
        "十三" => Some(13),
        "十四" => Some(14),
        "十五" => Some(15),
        _ => None,
    }
}

fn node_ranges(raw: &str) -> Vec<(i32, i32)> {
    let cleaned = raw.strip_prefix("第").unwrap_or(raw);
    let cleaned = cleaned.strip_suffix("节").unwrap_or(cleaned);
    if let Some(body) = cleaned.strip_suffix("大") {
        let Some(number) = small_number(body) else {
            return Vec::new();
        };
        let Some((start, _)) = explicit_schedule_pair(number) else {
            return Vec::new();
        };
        return vec![(start, start)];
    }
    let number = small_number(cleaned.strip_suffix("小").unwrap_or(cleaned));
    match number {
        Some(n) if (1..=BOUND).contains(&n) => vec![(n, n)],
        _ => school_node_ranges(cleaned),
    }
}

/// T10 网格变体: td[id='<day>_<node>'], div.class_div 内 >=5 个 p:
/// p[0]=课名, p[2]=教师, p[3]=周次串, p[4]=节次串, p[5]=教室(可选)。
fn parse_urp_grid(root: ElementRef<'_>) -> Vec<Course> {
    let mut result = Vec::new();
    for td in c::by_attr(root, "id") {
        if td.value().name() != "td" {
            continue;
        }
        let id = td.value().attr("id").unwrap_or("");
        let parts: Vec<&str> = id.split('_').collect();
        if parts.len() != 2 {
            continue;
        }
        let Some(day) = c::to_int(parts[0]) else {
            continue;
        };
        if !(1..=7).contains(&day) {
            continue;
        }
        let Some(node) = c::to_int(parts[1]) else {
            continue;
        };
        for div in c::by_class(td, "class_div") {
            let ps = c::by_tag(div, "p");
            if ps.len() < 5 {
                continue;
            }
            let name = c::trim(&c::text(ps[0])).to_string();
            if name.is_empty() {
                continue;
            }
            let teacher = c::trim(&c::text(ps[2])).to_string();
            let week_str = c::trim(&c::text(ps[3])).to_string();
            let node_str = c::trim(&c::text(ps[4])).to_string();
            let ranges = grid_week_ranges(&week_str);
            if ranges.is_empty() {
                continue;
            }
            let cleaned_nodes = node_str.replace("节", "");
            let n_parts: Vec<&str> = cleaned_nodes.split('-').collect();
            let start_node = n_parts
                .first()
                .and_then(|s| c::to_int(c::trim(s)))
                .unwrap_or(node);
            let end_node = n_parts
                .get(1)
                .and_then(|s| c::to_int(c::trim(s)))
                .unwrap_or(start_node);
            let room = if ps.len() >= 6 {
                c::trim(&c::text(ps[5])).to_string()
            } else {
                String::new()
            };
            for (first, last, ty) in ranges {
                let mut course = Course::new(
                    &name, &room, &teacher, day, start_node, end_node, first, last,
                );
                course.course_type = ty;
                result.push(course);
            }
        }
    }
    result
}

/// 网格周次串: 去"周"后按 , ， ; ； 切段; 含单→1 含双→2; 数字过滤保留 '-';
/// "N-M" 单双段展开奇/偶周再走 weekIntList2WeekBeanList 归并。
fn grid_week_ranges(week_str: &str) -> Vec<(i32, i32, i32)> {
    if c::is_blank(week_str) {
        return Vec::new();
    }
    let mut result = Vec::new();
    let cleaned = week_str.replace('周', "");
    for seg0 in c::split_chars(&cleaned, &[',', '，', ';', '；']) {
        let seg = c::trim(&seg0).to_string();
        if seg.is_empty() {
            continue;
        }
        let ty = if seg.contains('单') {
            1
        } else if seg.contains('双') {
            2
        } else {
            0
        };
        let digits: String = seg
            .chars()
            .filter(|&ch| {
                (crate::script::grammar::char_is_java_digit(ch as u32 as u16)
                    && (ch as u32) <= 0xFFFF)
                    || ch == '-'
            })
            .collect();
        if digits.contains('-') {
            let parts: Vec<&str> = digits.split('-').collect();
            let Some(s) = parts.first().and_then(|p| c::to_int(p)) else {
                continue;
            };
            let e = parts.get(1).and_then(|p| c::to_int(p)).unwrap_or(s);
            if ty == 0 {
                result.push((s, e, 0));
            } else {
                let weeks: Vec<i32> = (s..=e)
                    .filter(|w| if ty == 1 { w % 2 != 0 } else { w % 2 == 0 })
                    .collect();
                result.extend(week_int_list_to_week_bean_list(&weeks));
            }
        } else {
            let Some(v) = c::to_int(&digits) else {
                continue;
            };
            result.push((v, v, ty));
        }
    }
    result
}

/// T8: 网格 td[id] + class_div = 100; displayTag = 100; table-striped = 90。
pub fn confidence(source: &str) -> i32 {
    if grid_regex().is_match(source).unwrap_or(false) && source.contains("class_div") {
        return 100;
    }
    if source.contains("displayTag") {
        return 100;
    }
    if source.contains("table-striped") {
        return 90;
    }
    0
}

fn grid_regex() -> &'static fancy_regex::Regex {
    static RE: std::sync::OnceLock<fancy_regex::Regex> = std::sync::OnceLock::new();
    RE.get_or_init(|| {
        fancy_regex::Regex::new(r#"td[^>]+id="[0-9]+_[0-9]+"#).expect("urp grid regex")
    })
}

pub fn matched_features(source: &str) -> Vec<String> {
    let mut out = Vec::new();
    if source.contains("displayTag") {
        out.push("class=displayTag".to_string());
    }
    if source.contains("table-striped") {
        out.push("class=table table-striped table-bordered".to_string());
    }
    out
}
