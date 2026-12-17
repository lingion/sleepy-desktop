//! Classic EAMS decoder — Kotlin parity: JwClassicEamsParser.kt (b356e2349).
//! TaskActivity blocks carry teacher/name/room/week bitmap; index assignments
//! after each block place the activity at day*stride+node. Bitmap index 0 is a
//! placeholder: index i (>=1) is week i. Each assignment is one occurrence;
//! adjacent periods on the same weekday merge into one span.

use std::collections::{BTreeMap, BTreeSet};

use crate::course::Course;
use crate::ecupl::{regex, regex_escape, script as ecupl_script};
use crate::orgjson;
use crate::script::grammar::{self, js_identifier, js_identifier_path};
use crate::script::source::{Assignment, ScriptSource};

const TASK_PATTERN: &str = r"new\s+TaskActivity\s*\(";

struct Task {
    teacher: String,
    name: String,
    room: String,
    weeks: Vec<i32>,
    block_start: usize,
    name_expr: Option<String>,
}

pub fn generate(source: &str) -> Vec<Course> {
    generate_with_transform(source, &|bitmap: &str| bitmap.to_string())
}

pub fn generate_with_transform(source: &str, transform: &dyn Fn(&str) -> String) -> Vec<Course> {
    let script = ScriptSource::new(source);
    let tasks = script.matches(TASK_PATTERN);
    if tasks.is_empty()
        && !script.matches(r"newActivity\s*\(").is_empty()
        && !script.matches(r"addActivityByTime\s*\(").is_empty()
    {
        return ecupl_script::generate(source);
    }
    let mut out = Vec::new();
    for (name, teacher, room, weeks, indices) in decoded_activities(&script, None, transform) {
        for (day, start_node, end_node) in merge_consecutive_nodes(&indices) {
            for &week in &weeks {
                out.push(Course::new(
                    &name, &room, &teacher, day, start_node, end_node, week, week,
                ));
            }
        }
    }
    out
}

type Activity = (String, String, String, Vec<i32>, Vec<(i32, i32)>);

/// JwSimcParser 消费点: JwClassicEamsParser(source, ::weeks)
/// .decodedActivities(defaultUnitCount = 14) 的 crate 内接缝。
/// 返回 (name, teacher, room, weeks, raw indices(day, raw_slot))。
pub(crate) fn decoded_activities_for_simc(
    source: &str,
    default_unit_count: Option<i32>,
    transform: &dyn Fn(&str) -> String,
) -> Vec<Activity> {
    let script = ScriptSource::new(source);
    decoded_activities(&script, default_unit_count, transform)
}

fn decoded_activities(
    script: &ScriptSource,
    default_unit_count: Option<i32>,
    transform: &dyn Fn(&str) -> String,
) -> Vec<Activity> {
    let count = unit_count_from_page(script)
        .or(default_unit_count)
        .filter(|c| *c > 0);
    let Some(count) = count else {
        return Vec::new();
    };
    blocks(script, count, transform)
        .into_iter()
        .filter_map(|(task, indices)| {
            let name = resolve_course_name(script, &task);
            if task.teacher == "-1" || task.room == "停课" || grammar::kotlin_trim(&name).is_empty()
            {
                None
            } else {
                Some((name, task.teacher, task.room, task.weeks, indices))
            }
        })
        .collect()
}

fn unit_count_from_page(script: &ScriptSource) -> Option<i32> {
    let path = js_identifier_path();
    let referenced: BTreeSet<String> = script
        .matches(&format!(r"{path}\s*=\s*\d+\s*\*\s*({path})\s*\+"))
        .iter()
        .map(|m| grammar::collapse_java_s(m.group(1)))
        .collect();
    let assignments = script.assignments();
    let mut counts: Vec<i32> = Vec::new();
    for a in &assignments {
        if referenced.contains(&a.target) && a.operator == "=" {
            if let Some(n) = grammar::java_parse_int(&a.expression).filter(|n| *n > 0) {
                if !counts.contains(&n) {
                    counts.push(n);
                }
            }
        }
    }
    if counts.len() == 1 {
        return Some(counts[0]);
    }
    assignments
        .iter()
        .rev()
        .find(|a| a.target == "unitCount")
        .and_then(|a| grammar::java_parse_int(&a.expression))
}

fn blocks(
    script: &ScriptSource,
    unit_count: i32,
    transform: &dyn Fn(&str) -> String,
) -> Vec<(Task, Vec<(i32, i32)>)> {
    let mut result = Vec::new();
    let matches = script.matches(TASK_PATTERN);
    let assignments = script.assignments();
    let path = js_identifier_path();
    let marshal_pattern = format!(r"({path})\s*\.\s*marshalTable\s*\(");
    let activities_pattern = format!(r"({path})\s*\.\s*activities\s*\[");
    let referenced_pattern = regex(&format!(r"\.activities\s*\[\s*({path})\s*]"));
    let formula = regex(&format!(r"(\d+)\s*\*\s*({path}|\d+)\s*\+\s*(\d+)"));
    let join_marker = regex(r"\.join\s*\(");

    for (i, m) in matches.iter().enumerate() {
        let arg_start = m.range.end; // UTF-16 offset just past '('
        let Some((args, closing_paren)) = script.arguments(arg_start - 1) else {
            continue;
        };
        if args.len() < 7 {
            continue;
        }
        let name_arg_raw = grammar::kotlin_trim(&args[1]).to_string();
        let teacher = if name_arg_raw.starts_with('"') || name_arg_raw.starts_with('\'') {
            unquote(script, &name_arg_raw)
        } else if join_marker.is_match(&name_arg_raw).unwrap_or(false) {
            resolve_teachers(script, &assignments, &name_arg_raw, m.range.start)
        } else {
            unquote(script, &name_arg_raw)
        };
        let name_arg = &args[3];
        let room = unquote(script, &args[5]);
        let bitmap = transform(&unquote(script, &args[6]));
        let weeks = bitmap_to_weeks(&bitmap);
        if weeks.is_empty() {
            continue;
        }
        let quoted = is_quoted(name_arg);
        let task = Task {
            teacher: grammar::kotlin_trim(&teacher).to_string(),
            name: if quoted {
                unquote(script, name_arg)
            } else {
                String::new()
            },
            room: grammar::kotlin_trim(&room).to_string(),
            weeks,
            block_start: m.range.start,
            name_expr: if quoted {
                None
            } else {
                Some(grammar::kotlin_trim(name_arg).to_string())
            },
        };

        let next_task = matches
            .get(i + 1)
            .map(|n| n.range.start)
            .unwrap_or(script.text_len());
        let activity_receivers: BTreeSet<String> = script
            .matches(&activities_pattern)
            .into_iter()
            .filter(|a| (closing_paren + 1..next_task).contains(&a.range.start))
            .map(|a| grammar::collapse_java_s(a.group(1)))
            .collect();
        let marshal_end = script
            .matches(&marshal_pattern)
            .into_iter()
            .find(|mm| {
                (closing_paren + 1..next_task).contains(&mm.range.start)
                    && (activity_receivers.is_empty()
                        || activity_receivers.contains(&grammar::collapse_java_s(mm.group(1))))
            })
            .map(|mm| mm.range.start);
        let block_end = next_task.min(marshal_end.unwrap_or(next_task));
        let tail = script.code_slice(closing_paren + 1..block_end);
        let referenced_indices: BTreeSet<String> = referenced_pattern
            .captures_iter(&tail)
            .filter_map(|c| c.ok())
            .map(|c| c.get(1).map(|g| g.as_str().to_string()).unwrap_or_default())
            .collect();
        let mut index_pairs: Vec<(i32, i32)> = Vec::new();
        for assignment in assignments
            .iter()
            .filter(|a| (closing_paren + 1..block_end).contains(&a.start))
        {
            if !referenced_indices.is_empty() && !referenced_indices.contains(&assignment.target) {
                continue;
            }
            let expression = &assignment.expression;
            let coordinate = formula.captures(expression).ok().flatten().filter(|c| {
                c.get(0)
                    .is_some_and(|whole| whole.start() == 0 && whole.end() == expression.len())
            });
            let linear: Option<i64> = if let Some(coordinate) = coordinate {
                let g = |idx: usize| coordinate.get(idx).map(|x| x.as_str()).unwrap_or("");
                let Some(day) = grammar::java_parse_long(g(1)) else {
                    continue;
                };
                let multiplier = g(2);
                let Some(node) = grammar::java_parse_long(g(3)) else {
                    continue;
                };
                let declaration = assignments
                    .iter()
                    .rev()
                    .find(|a| a.target == multiplier && a.start < assignment.start);
                let multiplier_num = grammar::java_parse_long(multiplier);
                let stride = match multiplier_num {
                    Some(v) => v,
                    None => match declaration {
                        None => unit_count as i64,
                        Some(d) => match grammar::java_parse_long(&d.expression) {
                            Some(v) => v,
                            None => continue,
                        },
                    },
                };
                if stride <= 0 {
                    continue;
                }
                if multiplier_num.is_none()
                    && (!(0..=6).contains(&day) || !(0..stride).contains(&node))
                {
                    continue;
                }
                day.checked_mul(stride).and_then(|v| v.checked_add(node))
            } else {
                if referenced_indices.is_empty() && assignment.target != "index" {
                    continue;
                }
                grammar::java_parse_long(expression)
            };
            let Some(linear) = linear else { continue };
            let unit = unit_count as i64;
            if (0..7 * unit).contains(&linear) {
                index_pairs.push(((linear / unit) as i32, (linear % unit) as i32));
            }
        }
        if !index_pairs.is_empty() {
            result.push((task, index_pairs));
        }
    }
    result
}

fn resolve_teachers(
    script: &ScriptSource,
    assignments: &[Assignment],
    expression: &str,
    before: usize,
) -> String {
    let binding = js_identifier_path();
    let names = |raw: &str, objects: bool| -> Option<String> {
        // 基线 JwClassicEamsParser.kt:207 runCatching { JSONArray(raw) }.getOrNull()
        // ?: return null — 安卓构造词法拒对象尾逗号/NaN(G9 classic 追加单元:
        // 旧 strict_array 是 JVM 词法, 收这些输入错误解析出教师名)。
        let rows = orgjson::android_array(raw)?;
        if rows.is_empty() {
            return None;
        }
        let mut values: Vec<String> = Vec::new();
        for row in &rows {
            // 基线 :210 optJSONObject(index)?.opt("name") as? String /
            // opt(index) as? String — 仅真字符串接受, null 占位行/哨兵/非串 → null。
            let value = if objects {
                match row {
                    orgjson::AndroidValue::Object(_) => match row.object_get("name") {
                        Some(v @ orgjson::AndroidValue::Str(_)) => v.get_string(),
                        _ => None,
                    },
                    _ => None,
                }
            } else {
                match row {
                    orgjson::AndroidValue::Str(_) => row.get_string(),
                    _ => None,
                }
            };
            values.push(value?);
        }
        Some(
            values
                .iter()
                .map(|v| grammar::kotlin_trim(v).to_string())
                .filter(|v| !v.is_empty())
                .collect::<Vec<_>>()
                .join("/"),
        )
    };
    let value = |target: &str| -> Option<String> {
        assignments
            .iter()
            .rev()
            .find(|a| a.target == target && a.start < before)
            .map(|a| a.expression.clone())
    };
    let joined_re = regex(&format!(r"^({binding})\s*\.\s*join\s*\("));
    if let Some(caps) = joined_re.captures(expression).ok().flatten() {
        let joined = caps.get(1).map(|g| g.as_str()).unwrap_or("");
        if let Some(v) = value(joined) {
            if let Some(joined_names) = names(&v, false) {
                return joined_names;
            }
        }
        let push = regex(&format!(
            r"{}\s*\.\s*push\s*\(\s*({binding})\s*\[\s*{binding}\s*]\s*\.\s*name\s*\)",
            regex_escape(joined)
        ));
        let reset = assignments
            .iter()
            .rev()
            .find(|a| a.target == joined && a.start < before)
            .map(|a| a.start)
            .unwrap_or(0);
        let record_binding = script
            .matches_regex(&push)
            .into_iter()
            .rfind(|m| (reset..before).contains(&m.range.start))
            .map(|m| m.group(1).to_string());
        if let Some(record_binding) = record_binding {
            return value(&record_binding)
                .and_then(|v| names(&v, true))
                .unwrap_or_default();
        }
    }
    let mapped_re = regex(&format!(
        r"^({binding})\s*\.\s*map\s*\(\s*({})\s*=>\s*\2\s*\.\s*name\s*\)\s*\.\s*join\s*\(",
        js_identifier()
    ));
    if let Some(caps) = mapped_re.captures(expression).ok().flatten() {
        let mapped = caps.get(1).map(|g| g.as_str()).unwrap_or("");
        return value(mapped)
            .and_then(|v| names(&v, true))
            .unwrap_or_default();
    }
    // clippy 建议把 last() 换成 next_back()。last() 会对 filter 留下的每个元素都调用
    // filter_map 闭包, next_back() 只从尾部往前调用到第一个返回 Some 为止。这里的闭包
    // 调 names, names 里调 orgjson::android_array、AndroidValue 的 object_get/get_string
    // 和 grammar::kotlin_trim, 换写法前要先证明它对每个元素都没有副作用也不会 panic,
    // 这里没做这个证明, 所以保留 last()。
    // 基线 JwClassicEamsParser.kt 同处写法: script.assignments.asSequence().filter { it.start < before }
    // .mapNotNull { names(it.expression, true) }.lastOrNull().orEmpty()。Kotlin 的 Sequence
    // 对每个元素从头到尾都求值 mapNotNull 闭包, 这里的 last() 与它逐元素求值一致。
    #[allow(clippy::double_ended_iterator_last)]
    assignments
        .iter()
        .filter(|a| a.start < before)
        .filter_map(|a| names(&a.expression, true))
        .last()
        .unwrap_or_default()
}

fn resolve_course_name(script: &ScriptSource, task: &Task) -> String {
    if !grammar::kotlin_trim(&task.name).is_empty() {
        return task.name.clone();
    }
    let Some(expression) = &task.name_expr else {
        return String::new();
    };
    let next_task = script
        .matches(TASK_PATTERN)
        .into_iter()
        .find(|m| m.range.start > task.block_start)
        .map(|m| m.range.start)
        .unwrap_or(script.text_len());
    script
        .resolve_string(expression, task.block_start, next_task)
        .unwrap_or_default()
}

fn bitmap_to_weeks(bitmap: &str) -> Vec<i32> {
    if bitmap.is_empty() || bitmap.chars().any(|c| c != '0' && c != '1') {
        return Vec::new();
    }
    bitmap
        .chars()
        .enumerate()
        .filter(|(i, c)| *i >= 1 && *c == '1')
        .map(|(i, _)| i as i32)
        .collect()
}

fn merge_consecutive_nodes(pairs: &[(i32, i32)]) -> Vec<(i32, i32, i32)> {
    let mut by_day: BTreeMap<i32, BTreeSet<i32>> = BTreeMap::new();
    for &(day, slot) in pairs {
        by_day.entry(day).or_default().insert(slot + 1);
    }
    let mut out = Vec::new();
    for (day, nodes) in by_day {
        let nodes: Vec<i32> = nodes.into_iter().collect();
        let mut start = nodes[0];
        let mut end = start;
        for &node in &nodes[1..] {
            if node == end + 1 {
                end = node;
            } else {
                out.push((day + 1, start, end));
                start = node;
                end = node;
            }
        }
        out.push((day + 1, start, end));
    }
    out
}

/// JwClassicEamsParser.confidence: 三锚(table+TaskActivity+unitCount)95 /
/// table+TaskActivity 90 / TaskActivity+unitCount 70 / 仅TaskActivity 55 / 否则 0。
/// 静态锚判定不调生成(decoded_activities 私有出口保持关闭)。
pub fn confidence(source: &str) -> i32 {
    let script = ScriptSource::new(source);
    let table = source.contains("manualArrangeCourseTable");
    let task = !script.matches(TASK_PATTERN).is_empty();
    let unit = unit_count_from_page(&script).is_some();
    match (table, task, unit) {
        (true, true, true) => 95,
        (true, true, false) => 90,
        (false, true, true) => 70,
        (false, true, false) => 55,
        _ => 0,
    }
}

/// JwClassicEamsParser.matchedFeatures 五锚顺序: table / TaskActivity /
/// unitCount / marshalTable / courseTableForStd。
pub fn matched_features(source: &str) -> Vec<String> {
    let script = ScriptSource::new(source);
    let mut out = Vec::new();
    if source.contains("manualArrangeCourseTable") {
        out.push("table#manualArrangeCourseTable".to_string());
    }
    if !script.matches(TASK_PATTERN).is_empty() {
        out.push("new TaskActivity(...)".to_string());
    }
    if unit_count_from_page(&script).is_some() {
        out.push("var unitCount = N".to_string());
    }
    if source.contains("marshalTable") {
        out.push("table0.marshalTable".to_string());
    }
    if source.contains("courseTableForStd") {
        out.push("courseTableForStd".to_string());
    }
    out
}

fn is_quoted(value: &str) -> bool {
    let chars: Vec<char> = value.chars().collect();
    chars.len() >= 2 && (chars[0] == '"' || chars[0] == '\'') && chars[chars.len() - 1] == chars[0]
}

fn unquote(script: &ScriptSource, arg: &str) -> String {
    script
        .string(arg)
        .unwrap_or_else(|| grammar::kotlin_trim(arg).to_string())
}
