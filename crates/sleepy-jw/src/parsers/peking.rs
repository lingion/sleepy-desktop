//! JwPekingParser.kt(54 行, b356e2349)直译: PKU datagrid 课表。
//! 每个 br 块自带周/日/节坐标(坏块只丢自身, 不继承前块);
//! cells[8] 含「未」整行拒; valid 过滤复用 undergrad_b companion(单点)。
//! 正周正节无人为上限(基线原样, 400~401 周 31~32 节合法)。

use scraper::Html;

use sleepy_core::wakeup::compat::html as ch;

use crate::course::Course;

use super::common as c;
use super::undergrad_b;

const TIMING_PATTERN: &str =
    r"周([一二三四五六日天])([0-9]+)(?:~([0-9]+))?节(?:[（(]([^）)]*)[）)])?";
const WEEK_PART_PATTERN: &str = r"([0-9]+)(?:~([0-9]+))?";

/// generateCourseList(:7-40)。
pub fn generate(source: &str) -> Vec<Course> {
    let mut result: Vec<Course> = Vec::new();
    let doc = Html::parse_document(source);
    let Some(table) = ch::select_first(&doc, "table[class=datagrid]") else {
        return result;
    };
    let rows: Vec<_> = match ch::element_select_first(table, "tbody") {
        Some(tbody) => ch::element_select(tbody, "tr"),
        None => Vec::new(),
    };
    let br = c::java_regex(r"(?i)<br\s*/?>");
    let ws = c::java_regex(r"\s+");
    for row in rows {
        let cells = ch::element_select(row, "td");
        if cells.len() < 11 || ch::text(cells[8]).contains('未') {
            continue;
        }
        let name = c::trim(&ch::text(cells[0])).to_string();
        let teacher = c::trim(&ch::text(cells[4])).to_string();
        for block in br.split(&ch::inner_html(cells[7])).filter_map(Result::ok) {
            let fragment = Html::parse_fragment(block);
            let block_text = c::trim(&ch::text(fragment.root_element())).to_string();
            let fields: Vec<&str> = ws.split(&block_text).filter_map(Result::ok).collect();
            if fields.len() < 2 {
                continue;
            }
            let raw_weeks = fields[0].strip_suffix('周').unwrap_or(fields[0]);
            let mut parsed_weeks: Vec<(i32, i32)> = Vec::new();
            let mut weeks_bad = false;
            for part in raw_weeks.split(',') {
                let Some(m) = c::match_entire(WEEK_PART_PATTERN, part) else {
                    weeks_bad = true;
                    break;
                };
                let Some(first) = c::to_int(&m[1]) else {
                    weeks_bad = true;
                    break;
                };
                let last_text = if c::is_blank(&m[2]) { &m[1] } else { &m[2] };
                let Some(last) = c::to_int(last_text) else {
                    weeks_bad = true;
                    break;
                };
                if !(first > 0 && last >= first) {
                    weeks_bad = true;
                    break;
                }
                parsed_weeks.push((first, last));
            }
            if weeks_bad {
                continue;
            }
            let Some(m) = c::match_entire(TIMING_PATTERN, fields[1]) else {
                continue;
            };
            // Kotlin String.indexOf(char)+1: 按字符位计, 非字节偏移。
            let day_char = m[1].replace('天', "日");
            let day = "一二三四五六日"
                .chars()
                .position(|ch| day_char.chars().next() == Some(ch))
                .map(|i| i as i32 + 1)
                .unwrap_or(0);
            let Some(first_node) = c::to_int(&m[2]) else {
                continue;
            };
            let last_text = if c::is_blank(&m[3]) { &m[2] } else { &m[3] };
            let Some(last_node) = c::to_int(last_text) else {
                continue;
            };
            let bracket = &m[4];
            let parity = if bracket.contains('单') {
                1
            } else if bracket.contains('双') {
                2
            } else {
                0
            };
            let room = match fields.get(2) {
                Some(r) => r.to_string(),
                None => {
                    if ["单", "双", "单周", "双周"].contains(&bracket.as_str()) {
                        String::new()
                    } else {
                        bracket.clone()
                    }
                }
            };
            for (first, last) in parsed_weeks {
                let mut course = Course::new(
                    &name, &room, &teacher, day, first_node, last_node, first, last,
                );
                course.course_type = parity;
                if undergrad_b::valid(&course) {
                    result.push(course);
                }
            }
        }
    }
    result
}

/// confidence(:42-48): datagrid 表 100 / elective.pku 90 / else 0。
pub fn confidence(source: &str) -> i32 {
    let doc = Html::parse_document(source);
    if ch::select_first(&doc, "table[class=datagrid]").is_some() {
        100
    } else if source.contains("elective.pku") {
        90
    } else {
        0
    }
}

/// matchedFeatures(:50-53)。
pub fn matched_features(source: &str) -> Vec<String> {
    let mut out = Vec::new();
    if source.contains("datagrid") {
        out.push("class=datagrid".to_string());
    }
    if source.contains("elective.pku") {
        out.push("URL=elective.pku".to_string());
    }
    out
}
