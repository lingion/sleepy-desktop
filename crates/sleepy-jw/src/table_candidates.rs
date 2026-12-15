//! JwCourseTableCandidates.kt(21 行, b356e2349)直译: 完整表保持整体,
//! 歧义结构回退绝不合并不同布局。首选选择器命中表按文档序取第一个非空;
//! 回退候选 = 文档全部 table 去首选, 各表独立解析, 全部候选的课程多重集
//! (groupingBy eachCount)一致才保留第一份, 否则整体拒绝。
//! runCatching parse: 本 crate 解析器不抛异常, 直调即对位。

use scraper::ElementRef;

use crate::course::Course;

use sleepy_core::wakeup::compat::html as ch;

/// Kotlin groupingBy { it }.eachCount(): 保持首见序的计数表。
fn course_counts(list: &[Course]) -> Vec<(Course, usize)> {
    let mut out: Vec<(Course, usize)> = Vec::new();
    for course in list {
        if let Some(entry) = out.iter_mut().find(|(seen, _)| seen == course) {
            entry.1 += 1;
        } else {
            out.push((course.clone(), 1));
        }
    }
    out
}

/// Map 相等与键序无关。
fn same_counts(a: &[(Course, usize)], b: &[(Course, usize)]) -> bool {
    a.len() == b.len()
        && a.iter()
            .all(|(course, n)| b.iter().any(|(other, m)| other == course && m == n))
}

pub fn course_table_candidates<'a, F>(
    document: ElementRef<'a>,
    preferred_selector: Option<&str>,
    mut parse: F,
) -> Vec<Course>
where
    F: FnMut(ElementRef<'a>) -> Vec<Course>,
{
    // 首选根: table 自身或其后代 table, distinct() 按元素身份。
    let mut preferred: Vec<ElementRef<'a>> = Vec::new();
    if let Some(selector) = preferred_selector {
        for root in ch::element_select(document, selector) {
            let tables = if root.value().name() == "table" {
                vec![root]
            } else {
                ch::element_select(root, "table")
            };
            for table in tables {
                if !preferred.iter().any(|seen| seen.id() == table.id()) {
                    preferred.push(table);
                }
            }
        }
    }
    for table in &preferred {
        let out = parse(*table);
        if !out.is_empty() {
            return out;
        }
    }
    let preferred_ids: Vec<ego_tree::NodeId> = preferred.iter().map(|t| t.id()).collect();
    let candidates: Vec<Vec<Course>> = ch::element_select(document, "table")
        .into_iter()
        .filter(|t| !preferred_ids.contains(&t.id()))
        .map(|t| parse(t))
        .filter(|out| !out.is_empty())
        .collect();
    let Some(first) = candidates.first() else {
        return Vec::new();
    };
    let contents = course_counts(first);
    if candidates
        .iter()
        .all(|out| same_counts(&course_counts(out), &contents))
    {
        first.clone()
    } else {
        Vec::new()
    }
}
