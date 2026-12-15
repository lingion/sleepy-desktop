//! JwQzIeasParser.kt(78 行, b356e2349)直译: 强智 iEAS 网络版 /ieas2.1 课表 HTML。
//! 优先 data-* 字段, 无字段回退五列文本; 周次区间/单周/单双语义逐字对位。
//! 记档偏差: Kotlin numbers[i].toInt() 溢出会抛异常(registry 捕获为空);
//! 本实现 total 化为跳过该周次段。

use scraper::Html;

use crate::course::Course;

use super::common as c;

pub fn generate(source: &str) -> Vec<Course> {
    let doc = Html::parse_document(source);
    let root = doc.root_element();
    let table = c::select_first(&doc, "table#queryGrkb").or_else(|| c::select_first(&doc, "table"));
    let Some(table) = table else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for row in c::element_select(table, "tr") {
        let cells: Vec<String> = c::element_select(row, "th,td")
            .iter()
            .map(|cell| c::trim(&c::text(*cell)).to_string())
            .collect();
        let attr = |name: &str| row.value().attr(name).unwrap_or("").to_string();
        let name = {
            let raw = attr("data-course-name");
            c::trim(if c::is_blank(&raw) {
                cells.first().map(String::as_str).unwrap_or("")
            } else {
                &raw
            })
            .to_string()
        };
        if c::is_blank(&name) {
            continue;
        }
        let teacher = clean_null(
            &c::trim(&{
                let raw = attr("data-teacher");
                if c::is_blank(&raw) {
                    cells.get(1).cloned().unwrap_or_default()
                } else {
                    raw
                }
            })
            .to_string(),
        );
        let room = clean_null(
            &c::trim(&{
                let raw = attr("data-room");
                if c::is_blank(&raw) {
                    cells.get(2).cloned().unwrap_or_default()
                } else {
                    raw
                }
            })
            .to_string(),
        );
        let weeks_raw = {
            let raw = attr("data-weeks");
            if c::is_blank(&raw) {
                cells.get(3).cloned().unwrap_or_default()
            } else {
                raw
            }
        };
        let day_text = cells.get(4).cloned().unwrap_or_default();
        let day = c::to_int(&attr("data-day")).unwrap_or_else(|| parse_day(&day_text));
        let (parsed_start, parsed_end) = parse_nodes(&day_text);
        let start = c::to_int(&attr("data-start-node")).unwrap_or(parsed_start);
        let end = c::to_int(&attr("data-end-node")).unwrap_or(parsed_end);
        if !(1..=7).contains(&day) || start < 1 || end < start {
            continue;
        }
        for (sw, ew, ty) in parse_weeks(&weeks_raw) {
            let mut course = Course::new(&name, &room, &teacher, day, start, end, sw, ew);
            course.course_type = ty;
            out.push(course);
        }
    }
    out
}

fn clean_null(value: &str) -> String {
    if value.eq_ignore_ascii_case("null") {
        String::new()
    } else {
        value.to_string()
    }
}

fn parse_day(text: &str) -> i32 {
    let Some((_, groups, _, _)) = c::regex_find(r"周([一二三四五六日天1-7])", text) else {
        return 0;
    };
    match groups[1].as_str() {
        "一" | "1" => 1,
        "二" | "2" => 2,
        "三" | "3" => 3,
        "四" | "4" => 4,
        "五" | "5" => 5,
        "六" | "6" => 6,
        _ => 7,
    }
}

fn parse_nodes(text: &str) -> (i32, i32) {
    let Some((_, groups, _, _)) = c::regex_find(r"第\s*(\d+)(?:\s*[-~,，、]\s*(\d+))?", text)
    else {
        return (0, 0);
    };
    let start = c::to_int(&groups[1]).unwrap_or(0);
    let end = c::to_int(&groups[2]).unwrap_or(start);
    (start, end)
}

/// parseWeeks: 去"周"/全角括号归一 → 逗号分段 → 单双/区间; 数字溢出段跳过(记档)。
pub fn parse_weeks(raw: &str) -> Vec<(i32, i32, i32)> {
    let normalized = raw.replace('周', "").replace('（', "(").replace('）', ")");
    let mut out = Vec::new();
    for segment0 in normalized.split([',', '，']) {
        let segment = c::trim(segment0);
        if segment.is_empty() {
            continue;
        }
        let ty = if segment.contains('单') {
            1
        } else if segment.contains('双') {
            2
        } else {
            0
        };
        let numbers: Option<Vec<i32>> = c::regex_find_all_numbers(segment);
        let Some(numbers) = numbers else { continue };
        if numbers.is_empty() {
            continue;
        }
        if segment.contains('-') && numbers.len() >= 2 {
            let start = match ty {
                1 => {
                    if numbers[0] % 2 == 0 {
                        numbers[0] + 1
                    } else {
                        numbers[0]
                    }
                }
                2 => {
                    if numbers[0] % 2 == 1 {
                        numbers[0] + 1
                    } else {
                        numbers[0]
                    }
                }
                _ => numbers[0],
            };
            out.push((start, start.max(numbers[1]), ty));
        } else {
            out.push((numbers[0], numbers[0], ty));
        }
    }
    out
}

pub fn confidence(source: &str) -> i32 {
    let doc = Html::parse_document(source);
    if c::select_first(&doc, "table#queryGrkb").is_some() {
        90
    } else {
        0
    }
}

pub fn matched_features(source: &str) -> Vec<String> {
    let doc = Html::parse_document(source);
    let mut features = Vec::new();
    if c::select_first(&doc, "table#queryGrkb").is_some() {
        features.push("table#queryGrkb".to_string());
    }
    if source.contains("/ieas2.1/") {
        features.push("path:/ieas2.1/".to_string());
    }
    features
}
