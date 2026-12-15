//! JwKingosoftParser.kt(39 行, b356e2349)直译: 数组位置 = 学期周,
//! week1..week7 = 星期。null/空串桶占位其周号(optJSONObject 为 null 仍推进下标)。
//! 同一 identity(startWeek/endWeek/type 置零)的周集合经
//! JwChengFangParser.weekIntList2WeekBeanList 合段; LinkedHashMap 首插序 = IndexMap。

use std::collections::BTreeSet;

use indexmap::IndexMap;
use serde_json::Value;

use crate::course::Course;

use super::common as c;

/// JwCourse data class 全字段键(credit 按位, f32 无 Hash)。
#[derive(PartialEq, Eq, Hash, Clone)]
struct Identity {
    name: String,
    room: String,
    teacher: String,
    day: i32,
    start_node: i32,
    end_node: i32,
    start_time: String,
    end_time: String,
    credit_bits: u32,
    note: String,
}

pub fn generate(source: &str) -> Vec<Course> {
    // JSONArray(source) 解析失败 → 空列表(基线 catch Exception)。
    let Some(buckets) = crate::orgjson::strict_array(source) else {
        return Vec::new();
    };
    let mut occurrences: IndexMap<Identity, BTreeSet<i32>> = IndexMap::new();
    for (index, bucket) in buckets.iter().enumerate() {
        let Some(map) = bucket.as_object() else {
            continue;
        };
        for day in 1..=7 {
            let Some(rows) = c::opt_array(map, &format!("week{day}")) else {
                continue;
            };
            for row in rows {
                let Some(row) = row.as_object() else { continue };
                let name = c::trim(&c::opt_string(row, "kcmc")).to_string();
                let Some(nodes) = c::match_entire(
                    r"([0-9]+)(?:\s*-\s*([0-9]+))?",
                    c::trim(&c::opt_string(row, "jcxx")),
                ) else {
                    continue;
                };
                let Some(first) = c::to_int(&nodes[1]) else {
                    continue;
                };
                let last_text = if nodes[2].is_empty() {
                    &nodes[1]
                } else {
                    &nodes[2]
                };
                let Some(last) = c::to_int(last_text) else {
                    continue;
                };
                if name.is_empty() || first <= 0 || last < first {
                    continue;
                }
                // optString 不 trim 即 toFloatOrNull(Kotlin toFloatOrNull 自带 trim)。
                let credit = c::to_float(&c::opt_string(row, "xf"))
                    .filter(|v| v.is_finite() && *v >= 0.0)
                    .unwrap_or(0.0);
                let identity = Identity {
                    name,
                    room: c::trim(&c::opt_string(row, "skdd")).to_string(),
                    teacher: c::trim(&c::opt_string(row, "rkjs")).to_string(),
                    day,
                    start_node: first,
                    end_node: last,
                    start_time: String::new(),
                    end_time: String::new(),
                    credit_bits: credit.to_bits(),
                    note: String::new(),
                };
                occurrences
                    .entry(identity)
                    .or_default()
                    .insert(index as i32 + 1);
            }
        }
    }
    let mut out = Vec::new();
    for (identity, weeks) in occurrences {
        let ordered: Vec<i32> = weeks.into_iter().collect();
        for (from, to, ty) in week_int_list_to_week_bean_list(&ordered) {
            let mut course = Course::new(
                &identity.name,
                &identity.room,
                &identity.teacher,
                identity.day,
                identity.start_node,
                identity.end_node,
                from,
                to,
            );
            course.course_type = ty;
            course.credit = f32::from_bits(identity.credit_bits);
            out.push(course);
        }
    }
    out
}

pub fn confidence(source: &str) -> i32 {
    if c::regex_find(r#""week[1-7]"\s*:"#, source).is_some() && source.contains("\"jcxx\"") {
        100
    } else {
        0
    }
}

pub fn matched_features(source: &str) -> Vec<String> {
    if confidence(source) > 0 {
        vec!["kingosoft-week-array".to_string(), "jcxx".to_string()]
    } else {
        Vec::new()
    }
}

/// JwChengFangParser.weekIntList2WeekBeanList(:91-124)逐行直译。
/// 状态机与通用步长合段(weeks.rs split_week_runs)在「同起点短每周段
/// 紧贴同起点单双段」形态下边界不同(例 [1,2,3,4,6] → 1-2 每周 + 3-4 每周
/// + 4-6 双, 而通用合段为 1-4 每周 + 4-6 双), 故独立保留, 报告记档。
pub fn week_int_list_to_week_bean_list(input: &[i32]) -> Vec<(i32, i32, i32)> {
    if input.is_empty() {
        return Vec::new();
    }
    let mut a: Vec<i32> = input.to_vec();
    a.sort_unstable();
    a.dedup();
    let mut list = Vec::new();
    let mut reset = 0;
    let mut start = 0;
    let mut end = 0;
    let mut ty = -1;
    for i in 0..a.len() {
        if reset == 1 {
            list.push((start, end, ty));
            ty = -1;
            reset = 0;
        }
        if i + 1 < a.len() {
            let gap = a[i + 1] - a[i];
            if ty == -1 {
                start = a[i];
                match gap {
                    1 => {
                        ty = 0;
                        end = a[i + 1];
                    }
                    2 => {
                        ty = if a[i] % 2 != 0 { 1 } else { 2 };
                        end = a[i + 1];
                    }
                    _ => {
                        end = a[i];
                        ty = 0;
                        reset = 1;
                    }
                }
            } else if ty == 0 && gap == 1 {
                end = a[i + 1];
            } else if (ty == 1 || ty == 2) && gap == 2 {
                end = a[i + 1];
            } else {
                reset = 1;
            }
        }
        if i == a.len() - 1 {
            if ty == -1 {
                start = a[i];
                end = a[i];
                ty = 0;
            }
            list.push((start, end, ty));
        }
    }
    list
}

// 保持 Value 导入仅供文档注释示例锚(避免未用告警时由编译器提示)。
#[allow(dead_code)]
fn _json_type_anchor(_: &Value) {}
