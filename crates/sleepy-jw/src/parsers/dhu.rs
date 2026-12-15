//! JwDhuParser.kt(82 行, b356e2349)直译: 声明版东华旧 HTML,
//! 行标签(不是前行数)供给起始节次; 8 列占位图共享 legacyDhuEcjtuRows
//! (internal, ECJTU 同用)。mergeCourseWeeks 单点消费 weeks.rs。

use scraper::{ElementRef, Html};

use sleepy_core::wakeup::compat::html as ch;

use crate::course::Course;
use crate::table_candidates::course_table_candidates;
use crate::week_ranges::school_week_ranges;
use crate::weeks::merge_course_weeks;

use super::common as c;

/// DhuEcjtuCell(:56): 只登记起点单元格, 跨行课程只解析一次,
/// 其占用列保持预留。
pub(crate) struct DhuEcjtuCell<'a> {
    pub element: ElementRef<'a>,
    pub column: i32,
    pub row_span: i32,
    pub column_span: i32,
}

/// legacyDhuEcjtuRows(:58-82): 8 列 occupiedThrough 图; 非法 span/越界/
/// 重叠拒整表(None); 行尾 occupiedThrough 全 ≥ rowIndex 才收该行。
pub(crate) fn legacy_dhu_ecjtu_rows<'a>(
    table: ElementRef<'a>,
) -> Option<Vec<Vec<DhuEcjtuCell<'a>>>> {
    let mut occupied_through = [-1i32; 8];
    let mut result: Vec<Vec<DhuEcjtuCell<'a>>> = Vec::new();
    let rows: Vec<ElementRef<'a>> = ch::element_select(table, "tr")
        .into_iter()
        .filter(|row| {
            ch::parents(*row)
                .into_iter()
                .find(|p| p.value().name() == "table")
                .map(|p| p.id())
                == Some(table.id())
        })
        .collect();
    for (row_index, row) in rows.iter().enumerate() {
        let row_index = row_index as i32;
        let mut column: i32 = 0;
        let mut cells: Vec<DhuEcjtuCell<'a>> = Vec::new();
        for element in ch::children_tagged(*row, &["td", "th"]) {
            while column < 8 && occupied_through[column as usize] >= row_index {
                column += 1;
            }
            // span(:66-71): 无属性=1; 纯数字且在 1..limit 否则 None。
            let span = |name: &str, limit: i32| -> Option<i32> {
                if !ch::has_attr(element, name) {
                    return Some(1);
                }
                let attr = ch::attr(element, name);
                let text = c::trim(&attr);
                if c::match_entire(r"[0-9]+", text).is_none() {
                    return None;
                }
                c::to_int(text).filter(|v| (1..=limit).contains(v))
            };
            let width = span("colspan", 8)?;
            let height = span("rowspan", 366)?;
            if column + width > 8
                || (column..column + width).any(|p| occupied_through[p as usize] >= row_index)
            {
                return None;
            }
            cells.push(DhuEcjtuCell {
                element,
                column,
                row_span: height,
                column_span: width,
            });
            for position in column..column + width {
                occupied_through[position as usize] = row_index + height - 1;
            }
            column += width;
        }
        // 不完整行没有可靠的七日布局, 不得把课程搬进猜测的星期(:79)。
        if occupied_through.iter().all(|through| *through >= row_index) {
            result.push(cells);
        }
    }
    Some(result)
}

/// period(:36-45): 中文一..二十 → 1..20。
pub(crate) fn period(raw: &str) -> Option<i32> {
    let trimmed = c::trim(raw);
    let stripped = trimmed.strip_suffix('节').unwrap_or(trimmed);
    let text = c::trim(stripped);
    Some(match text {
        "一" => 1,
        "二" => 2,
        "三" => 3,
        "四" => 4,
        "五" => 5,
        "六" => 6,
        "七" => 7,
        "八" => 8,
        "九" => 9,
        "十" => 10,
        "十一" => 11,
        "十二" => 12,
        "十三" => 13,
        "十四" => 14,
        "十五" => 15,
        "十六" => 16,
        "十七" => 17,
        "十八" => 18,
        "十九" => 19,
        "二十" => 20,
        _ => return None,
    })
}

/// parseTable(:12-33)。
fn parse_table(source_table: ElementRef<'_>) -> Vec<Course> {
    let Some(rows) = legacy_dhu_ecjtu_rows(source_table) else {
        return Vec::new();
    };
    let mut out: Vec<Course> = Vec::new();
    for row in &rows {
        let Some(label) = row.iter().find(|cell| cell.column == 0) else {
            continue;
        };
        let Some(first) = period(&ch::text(label.element)) else {
            continue;
        };
        for cell in row {
            if !(1..=7).contains(&cell.column) || cell.column_span != 1 {
                continue;
            }
            let Some(last) = crate::bounds::explicit_schedule_end(first, cell.row_span) else {
                continue;
            };
            let text = ch::text(cell.element);
            let trimmed = c::trim(&text);
            let re = c::java_regex(r"\s+");
            let fields: Vec<&str> = re.split(trimmed).filter_map(Result::ok).collect();
            let mut start = 0usize;
            while start < fields.len() {
                let name = fields[start];
                if !c::is_blank(name) {
                    if let Some(weeks_raw) = fields.get(start + 1) {
                        let weeks = school_week_ranges(weeks_raw, false);
                        let room = fields.get(start + 3).copied().unwrap_or("");
                        let teacher = fields.get(start + 2).copied().unwrap_or("");
                        for (from, to, parity) in weeks {
                            let mut course = Course::new(
                                name,
                                room,
                                teacher,
                                cell.column,
                                first,
                                last,
                                from,
                                to,
                            );
                            course.course_type = parity;
                            out.push(course);
                        }
                    }
                }
                start += 4;
            }
        }
    }
    merge_course_weeks(&out)
}

/// generateCourseList(:9-10)。
pub fn generate(source: &str) -> Vec<Course> {
    let doc = Html::parse_document(source);
    course_table_candidates(doc.root_element(), None, parse_table)
}

/// confidence(:47-49): 任意表首 child 可解出中文节次。
pub fn confidence(source: &str) -> i32 {
    let doc = Html::parse_document(source);
    for table in ch::select(&doc, "table") {
        for row in ch::element_select(table, "tr") {
            let closest = ch::parents(row)
                .into_iter()
                .find(|p| p.value().name() == "table");
            if closest.map(|p| p.id()) != Some(table.id()) {
                continue;
            }
            if let Some(first) = ch::children(row).first() {
                if period(&ch::text(*first)).is_some() {
                    return 80;
                }
            }
        }
    }
    0
}

/// matchedFeatures(:51)。
pub fn matched_features(source: &str) -> Vec<String> {
    if confidence(source) > 0 {
        vec!["DHU/chinese-period-grid".to_string()]
    } else {
        Vec::new()
    }
}
