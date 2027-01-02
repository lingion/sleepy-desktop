//! JwCtguParser.kt(91 行, b356e2349)直译: GridScore 位置网格(非合并格),
//! 行号减一推节次, 无表头证据不猜; 包裹 div 透明, 课程容器各消费一次;
//! 平铺多记录按周字段切界, 边界含糊整格拒。
//! schoolWeekRanges/mergeCourseWeeks 单点消费。

use scraper::{ElementRef, Html};

use sleepy_core::wakeup::compat::html as ch;

use crate::course::Course;
use crate::week_ranges::school_week_ranges;
use crate::weeks::merge_course_weeks;

use super::common as c;

const WEEKDAY_LABELS: [&str; 14] = [
    "周一",
    "周二",
    "周三",
    "周四",
    "周五",
    "周六",
    "周日",
    "星期一",
    "星期二",
    "星期三",
    "星期四",
    "星期五",
    "星期六",
    "星期日",
];

/// parityOf(:83-88)。
fn parity_of(text: &str) -> Option<i32> {
    match text {
        "" | "每周" | "全周" => Some(0),
        "单" | "单周" => Some(1),
        "双" | "双周" => Some(2),
        _ => None,
    }
}

/// courseBlocks(:66-73): 无 div 后代 → 自身一块; 混合内容 → null;
/// 纯 div 包裹递归, 任一子层 null 整格 null。
fn course_blocks<'a>(element: ElementRef<'a>) -> Option<Vec<ElementRef<'a>>> {
    let children = ch::children(element);
    if ch::element_select(element, "div").is_empty() {
        return Some(vec![element]);
    }
    let own = ch::own_text(element);
    if !c::is_blank(&own) || children.iter().any(|child| child.value().name() != "div") {
        return None;
    }
    let mut out: Vec<ElementRef<'a>> = Vec::new();
    for child in children {
        out.extend(course_blocks(child)?);
    }
    Some(out)
}

/// splitRecords(:75-95): 周字段样式切记录界, 含糊整格拒。
fn split_records(fields: &[String]) -> Option<Vec<Vec<String>>> {
    if fields.len() < 5 {
        return None;
    }
    let mut starts: Vec<usize> = vec![0];
    // Kotlin 5..fields.size - 5 = 5..=size-5(含端, size>=5 已保证不减穿);
    // numericWeek.matches = 全串 matchEntire。
    for index in 5..=fields.len() - 5 {
        if c::is_blank(&fields[index]) {
            continue;
        }
        let week = &fields[index + 2];
        let week_like = (week.starts_with('第') && week.ends_with('周'))
            || !school_week_ranges(week, false).is_empty()
            || c::match_entire(r"-?\d[\d.,，、;；\-~～\s]*周?", week).is_some();
        if !week_like {
            if !c::is_blank(&fields[index + 3]) && parity_of(&fields[index + 3]).is_some() {
                return None;
            }
            continue;
        }
        if index - *starts.last().unwrap() < 5 || c::is_blank(&fields[index - 1]) {
            return None;
        }
        starts.push(index);
    }
    let mut bounds = starts;
    bounds.push(fields.len());
    Some(
        bounds
            .windows(2)
            .map(|pair| fields[pair[0]..pair[1]].to_vec())
            .collect(),
    )
}

/// generateCourseList(:10-49)。
pub fn generate(source: &str) -> Vec<Course> {
    let doc = Html::parse_document(source);
    let Some(grid) = c::by_id(doc.root_element(), "ctl00_MainContentPlaceHolder_GridScore") else {
        return Vec::new();
    };
    let rows: Vec<ElementRef<'_>> = ch::element_select(grid, "tr")
        .into_iter()
        .filter(|row| {
            ch::parents(*row)
                .into_iter()
                .find(|p| p.value().name() == "table")
                .map(|p| p.id())
                == Some(grid.id())
        })
        .collect();
    let Some(header) = rows.first() else {
        return Vec::new();
    };
    let header_children = ch::children(*header);
    // 无表头证据不支持行号减一的节次偏移。
    let has_th = header_children
        .iter()
        .any(|child| child.value().name() == "th");
    let has_weekday = header_children.iter().skip(1).any(|child| {
        let text = ch::text(*child);
        WEEKDAY_LABELS.contains(&c::trim(&text))
    });
    if !has_th && !has_weekday {
        return Vec::new();
    }
    // 位置格式非合并格: 未知布局整表拒。
    let merged = rows.iter().skip(1).any(|row| {
        ch::children(*row).into_iter().any(|cell| {
            cell.value().name() != "td"
                || ["rowspan", "colspan"].iter().any(|attr| {
                    ch::has_attr(cell, attr) && c::to_int(c::trim(&ch::attr(cell, attr))) != Some(1)
                })
        })
    });
    if merged {
        return Vec::new();
    }
    let separator = c::java_regex(r"(?i)<br\s*/?>|&nbsp;|\u{00a0}");
    let mut out: Vec<Course> = Vec::new();
    for (row_index, row) in rows.iter().enumerate() {
        if !(1..=15).contains(&row_index) {
            continue;
        }
        let start = row_index as i32 * 2 - 1;
        // Kotlin withIndex: 标签列占 index 0, 周一=index 1, day 即索引本身。
        for (day, cell) in ch::children_tagged(*row, &["td"]).iter().enumerate() {
            let day = day as i32;
            let cell_text = ch::text(*cell);
            if !(1..=7).contains(&day) || c::is_blank(&cell_text) {
                continue;
            }
            let Some(blocks) = course_blocks(*cell) else {
                continue;
            };
            for block in blocks {
                let html = ch::inner_html(block);
                let fields: Vec<String> = separator
                    .split(&html)
                    .filter_map(Result::ok)
                    .map(|part| c::trim(&ch::parse_text(part)).to_string())
                    .collect();
                let Some(records) = split_records(&fields) else {
                    continue;
                };
                for record in records {
                    let name = c::trim(record[0].split('(').next().unwrap_or("")).to_string();
                    if name.is_empty() {
                        continue;
                    }
                    let Some(parity) = parity_of(&record[3]) else {
                        continue;
                    };
                    let weeks = school_week_ranges(&record[2], false);
                    if weeks.iter().any(|(_, _, p)| *p != 0 && *p != parity) {
                        continue;
                    }
                    let room = &record[1];
                    let teacher = record.last().unwrap();
                    for (from, to, _) in &weeks {
                        let mut course =
                            Course::new(&name, room, teacher, day, start, start + 1, *from, *to);
                        course.course_type = parity;
                        out.push(course);
                    }
                }
            }
        }
    }
    merge_course_weeks(&out)
}

/// confidence(:51)。
pub fn confidence(source: &str) -> i32 {
    let doc = Html::parse_document(source);
    if c::by_id(doc.root_element(), "ctl00_MainContentPlaceHolder_GridScore").is_some() {
        100
    } else {
        0
    }
}

/// matchedFeatures(:52)。
pub fn matched_features(source: &str) -> Vec<String> {
    if confidence(source) > 0 {
        vec!["CTGU/GridScore".to_string()]
    } else {
        Vec::new()
    }
}
