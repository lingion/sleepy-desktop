//! JwZptcParser.kt(48 行, b356e2349)直译: #kb 表头列选星期(非列号即星期),
//! .pbtd 块 id 坐标 xN_M 选表头 th; 相邻双节显式声明, 矛盾显式末节不忽略;
//! 方括号第二字段=周列表, 全角括号两字段=师/室。
//! schoolWeekRanges/mergeCourseWeeks 单点消费。

use scraper::{ElementRef, Html};

use sleepy_core::wakeup::compat::html as ch;

use crate::course::Course;
use crate::week_ranges::school_week_ranges;
use crate::weeks::merge_course_weeks;

use super::common as c;

fn closest_kb(el: ElementRef<'_>) -> Option<ego_tree::NodeId> {
    ch::parents(el)
        .into_iter()
        .find(|p| ch::id(*p) == "kb")
        .map(|p| p.id())
}

/// generateCourseList(:9-42)。
pub fn generate(source: &str) -> Vec<Course> {
    let doc = Html::parse_document(source);
    let mut out: Vec<Course> = Vec::new();
    for table in ch::select(&doc, "#kb") {
        let Some(header) = ch::element_select(table, "tr")
            .into_iter()
            .find(|row| closest_kb(*row) == Some(table.id()))
        else {
            continue;
        };
        let headings = ch::children(header);
        for block in ch::element_select(table, ".pbtd") {
            // closest("#kb") != table 或含嵌套 .pbtd(select 含根自身, 排除自身后非空)跳过。
            if closest_kb(block) != Some(table.id())
                || !ch::element_select(block, ".pbtd").is_empty()
            {
                continue;
            }
            let id = ch::id(block);
            let Some(coordinate) = c::match_entire(r"[^x]*x([0-9]+)_[^\s]+", &id) else {
                continue;
            };
            let Some(column) = c::to_int(&coordinate[1]) else {
                continue;
            };
            if column < 0 {
                continue;
            }
            let Some(heading) = headings
                .get(column as usize)
                .filter(|h| h.value().name() == "th")
            else {
                continue;
            };
            let heading_text = ch::text(*heading);
            let labels = ["", "周一", "周二", "周三", "周四", "周五", "周六", "周日"];
            let day = labels
                .iter()
                .position(|l| *l == c::trim(&heading_text))
                .unwrap_or(0) as i32;
            if !(1..=7).contains(&day) {
                continue;
            }
            let block_text = ch::text(block);
            let trimmed = c::trim(&block_text);
            let fields: Vec<String> = trimmed
                .splitn(3, '/')
                .map(|part| c::trim(part).to_string())
                .collect();
            if fields.len() != 3 || fields[0].is_empty() {
                continue;
            }
            let parity = match fields[1].as_str() {
                "每周" => 0,
                "单周" => 1,
                "双周" => 2,
                _ => continue,
            };
            let details = &fields[2];
            let head: String = details
                .chars()
                .take_while(|ch| *ch != '[' && *ch != '【')
                .collect();
            let Some(node) = c::match_entire(r"第\s*([0-9]+)\s*-\s*([0-9]+)\s*节?", c::trim(&head))
            else {
                continue;
            };
            let Some(start) = c::to_int(&node[1]) else {
                continue;
            };
            let Some(end) = c::to_int(&node[2]) else {
                continue;
            };
            // 源声明相邻双节: 矛盾的显式末节不得被忽略。
            if !(1..=29).contains(&start) || end != start + 1 {
                continue;
            }
            let bracket = c::java_regex(r"\[([^\[\]]*)]");
            let bracket_fields: Vec<String> = bracket
                .captures_iter(details)
                .flatten()
                .map(|caps| {
                    caps.get(1)
                        .map(|m| m.as_str().to_string())
                        .unwrap_or_default()
                })
                .collect();
            let Some(week_text) = bracket_fields.get(1) else {
                continue;
            };
            let meta = c::java_regex(r"【([^【】]*)】");
            let metadata: Vec<String> = meta
                .captures_iter(details)
                .flatten()
                .map(|caps| {
                    caps.get(1)
                        .map(|m| m.as_str().to_string())
                        .unwrap_or_default()
                })
                .collect();
            if metadata.len() != 2 {
                continue;
            }
            let teacher = c::trim(&metadata[0]).to_string();
            let room = c::trim(&metadata[1]).to_string();
            let weeks = school_week_ranges(week_text, false);
            if weeks.iter().any(|(_, _, p)| *p != 0 && *p != parity) {
                continue;
            }
            for (from, to, _) in &weeks {
                let mut course =
                    Course::new(&fields[0], &room, &teacher, day, start, end, *from, *to);
                course.course_type = parity;
                out.push(course);
            }
        }
    }
    merge_course_weeks(&out)
}

/// confidence(:44)。
pub fn confidence(source: &str) -> i32 {
    let doc = Html::parse_document(source);
    if ch::select(&doc, "#kb")
        .iter()
        .any(|table| !ch::element_select(*table, ".pbtd").is_empty())
    {
        100
    } else {
        0
    }
}

/// matchedFeatures(:45)。
pub fn matched_features(source: &str) -> Vec<String> {
    if confidence(source) > 0 {
        vec!["ZPTC/kb-pbtd-header".to_string()]
    } else {
        Vec::new()
    }
}
