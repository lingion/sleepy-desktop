//! CourseImportPolicy 四函数直译(CourseImportPolicy.kt:8-46) +
//! TimeTableUtils 导入侧缺口(effectiveCourseTime/firstMissingCourseNode/
//! effectiveRowsForConfirm/suggestUniqueName/hydratedWith)。
//! 预览与落库必须消费同一实现,预览显示的冲突 = 开关过滤的冲突。

use chrono::NaiveTime;
use indexmap::IndexMap;

use sleepy_core::format::native_parser::ParseResult;
use sleepy_core::model::{Course, PeriodTable, TimeTable};
use sleepy_core::time_table::{
    build_time_json_from_rows, merge_most_complete, parse_nodes, parse_time_slot_rows, TimeSlotRow,
};

/// parseFlexibleLocalTime(TimeTableUtils.kt:1043-1053): trim 后 split(':'),
/// 至少两段, 段宽不限(可 8:5), 可带秒; 超界/非数返回 None。
fn flexible_local_time(raw: &str) -> Option<NaiveTime> {
    // Kotlin trim (JDK 空白集) — core-5 收敛: 不用 Rust trim(U+001C-001F/U+0085 分叉)。
    let trimmed = sleepy_core::format::kotlin_trim(raw);
    if trimmed.is_empty() {
        return None;
    }
    let parts: Vec<&str> = trimmed.split(':').collect();
    if parts.len() < 2 {
        return None;
    }
    // TimeTableUtils.kt:1035-1037 三段全走 Kotlin toIntOrNull(UTF-16 Char /
    // Character.digit 口径: BMP Nd 合法, 增补平面 None)。委托 draft.rs 单点。
    let kotlin_int = crate::draft::kotlin_to_int_or_null;
    let hour = kotlin_int(parts[0])?;
    let minute = kotlin_int(parts[1])?;
    let second = parts.get(2).and_then(|s| kotlin_int(s)).unwrap_or(0);
    if !(0..=23).contains(&hour) || !(0..=59).contains(&minute) || !(0..=59).contains(&second) {
        return None;
    }
    NaiveTime::from_hms_opt(hour as u32, minute as u32, second as u32)
}

/// Java LocalTime.toString(): HH:mm, 有秒时 HH:mm:ss。
fn local_time_string(t: NaiveTime) -> String {
    use chrono::Timelike;
    if t.second() == 0 {
        format!("{:02}:{:02}", t.hour(), t.minute())
    } else {
        format!("{:02}:{:02}:{:02}", t.hour(), t.minute(), t.second())
    }
}

/// TimeTableUtils.formatTime(:146): 恒两位 HH:mm。
fn format_time(t: NaiveTime) -> String {
    use chrono::Timelike;
    format!("{:02}:{:02}", t.hour(), t.minute())
}

/// TimeTableUtils.effectiveCourseTime(:1008-1043): 逐卡有效时间解析。
pub fn effective_course_time(
    is_irregular_time: bool,
    start_time: &str,
    end_time: &str,
    start_node: i32,
    step: i32,
    time_json: &str,
) -> Option<(String, String)> {
    if is_irregular_time {
        let s = flexible_local_time(start_time)?;
        let e = flexible_local_time(end_time)?;
        return Some((local_time_string(s), local_time_string(e)));
    }
    if step <= 0 {
        return None;
    }
    let end_node = start_node as i64 + step as i64 - 1;
    if end_node < i32::MIN as i64 || end_node > i32::MAX as i64 {
        return None;
    }
    let nodes = parse_nodes(time_json);
    let first = nodes.iter().find(|n| n.node == start_node)?;
    let last = nodes.iter().find(|n| n.node == end_node as i32)?;
    Some((format_time(first.start), format_time(last.end)))
}

/// TimeTableUtils.effectiveRowsForConfirm(:865-880): 绑既有表真源, 否则手动行。
pub fn effective_rows_for_confirm(
    manual_rows: &[TimeSlotRow],
    bind_id: Option<i64>,
    tables: &[(i64, String)],
) -> Vec<TimeSlotRow> {
    let Some(id) = bind_id else {
        return manual_rows.to_vec();
    };
    if id <= 0 {
        return manual_rows.to_vec();
    }
    let Some(json) = tables.iter().find(|(tid, _)| *tid == id).map(|(_, j)| j) else {
        return manual_rows.to_vec();
    };
    parse_time_slot_rows(json)
}

/// TimeTableUtils.firstMissingCourseNode(:882-899): 首个缺失节次; 返回 i64 防溢出。
pub fn first_missing_course_node(courses: &[Course], rows: &[TimeSlotRow]) -> Option<i64> {
    let mut nodes: Vec<i64> = rows.iter().map(|r| r.node as i64).collect();
    nodes.dedup_by(|a, b| a == b); // 先保序全局去重再排序
    let mut seen = std::collections::HashSet::new();
    nodes.retain(|n| seen.insert(*n));
    nodes.sort_unstable();
    for course in courses {
        if course.own_time || course.is_irregular_time() || course.step <= 0 {
            continue;
        }
        let mut expected = course.start_node as i64;
        let last = expected + course.step as i64 - 1;
        for node in &nodes {
            if *node < expected {
                continue;
            }
            if *node > expected {
                break;
            }
            expected += 1;
            if expected > last {
                break;
            }
        }
        if expected <= last {
            return Some(expected);
        }
    }
    None
}

/// TimeTableEntity.hydratedWith(:89-97): 绑定存在则覆盖兼容列。
pub fn hydrated_with(
    table: &TimeTable,
    period: Option<&PeriodTable>,
    date: chrono::NaiveDate,
) -> TimeTable {
    match period {
        None => table.clone(),
        Some(p) => {
            let mut t = table.clone();
            t.nodes_per_day = p.nodes_per_day;
            t.time_json = effective_time_json(p, date);
            t.smart_config_json = p.smart_config_json.clone();
            t
        }
    }
}

/// TimeTableUtils.suggestUniqueName(:1219-1237): 撞名顺延 原名2/原名3…,
/// 兼容历史 "名字(2)" 形态 = while 同时查 plain 与 paren 两种占用(非剥后缀)。
/// 空名(isBlank)回退 defaultName 参与顺延。
pub fn suggest_unique_name(
    base: &str,
    course_table_names: &[String],
    period_table_names: &[String],
    default_name: &str,
) -> String {
    let effective = if crate::script::grammar::kotlin_trim(base).is_empty() {
        default_name
    } else {
        base
    };
    if !is_table_name_taken(effective, course_table_names, period_table_names) {
        return effective.to_string();
    }
    let mut index = 2;
    while is_table_name_taken(
        &format!("{effective}{index}"),
        course_table_names,
        period_table_names,
    ) || is_table_name_taken(
        &format!("{effective}({index})"),
        course_table_names,
        period_table_names,
    ) {
        index += 1;
    }
    format!("{effective}{index}")
}

/// TimeTableUtils.isTableNameTaken(:1192-1212): 空白名恒 false, 否则精确 contains。
/// 基线无剥后缀逻辑 — "(N)" 兼容只存在于 suggestUniqueName 的 while 双查。
pub fn is_table_name_taken(
    name: &str,
    course_table_names: &[String],
    period_table_names: &[String],
) -> bool {
    if crate::script::grammar::kotlin_trim(name).is_empty() {
        return false;
    }
    course_table_names.iter().any(|s| s == name) || period_table_names.iter().any(|s| s == name)
}

/// CourseImportPolicy.timeJsonForAppend(:8-10): 绑表保 current 原样。
pub fn time_json_for_append(
    current: &str,
    incoming: &str,
    required_nodes: i32,
    bound: bool,
) -> String {
    if bound {
        current.to_string()
    } else {
        merge_time_json(current, incoming, required_nodes)
    }
}

/// CourseImportPolicy.mergeTimeJson(:12-19): 保既有槽含边缘槽, 只补缺节,
/// node 键去重(末次值优先)后按 node 排序, 无增量原样返回。
pub fn merge_time_json(current: &str, incoming: &str, required_nodes: i32) -> String {
    // Kotlin isBlank (JDK 空白集) — core-5 收敛, 不用 Rust White_Space。
    let blank = sleepy_core::format::kotlin_is_blank;
    let current_rows = if blank(current) {
        Vec::new()
    } else {
        parse_time_slot_rows(current)
    };
    let incoming_rows = if blank(incoming) {
        Vec::new()
    } else {
        parse_time_slot_rows(incoming)
    };
    // Kotlin: mergeMostComplete(incoming, current, ...) — 入参序不可颠倒。
    let extended = merge_most_complete(incoming, current, required_nodes);
    let mut by_node: IndexMap<i32, TimeSlotRow> = IndexMap::new();
    for row in parse_time_slot_rows(&extended)
        .into_iter()
        .chain(incoming_rows.iter().cloned())
        .chain(current_rows.iter().cloned())
    {
        by_node.insert(row.node, row);
    }
    let mut rows: Vec<TimeSlotRow> = by_node.into_values().collect();
    rows.sort_by_key(|r| r.node);
    let mut current_sorted = current_rows.clone();
    current_sorted.sort_by_key(|r| r.node);
    if rows == current_sorted {
        current.to_string()
    } else {
        build_time_json_from_rows(&rows)
    }
}

/// java.time.LocalTime.parse: HH:mm 或 HH:mm:ss, 段宽严格。
fn java_local_time(raw: &str) -> Option<NaiveTime> {
    let b = raw.as_bytes();
    if b.len() != 5 && b.len() != 8 {
        return None;
    }
    if b[2] != b':' {
        return None;
    }
    if b.len() == 8 && b[5] != b':' {
        return None;
    }
    if !b
        .iter()
        .enumerate()
        .all(|(i, c)| i == 2 || (b.len() == 8 && i == 5) || c.is_ascii_digit())
    {
        return None;
    }
    NaiveTime::parse_from_str(raw, "%H:%M:%S")
        .or_else(|_| NaiveTime::parse_from_str(raw, "%H:%M"))
        .ok()
}

fn interval(course: &Course, time_json: &str) -> Option<(NaiveTime, NaiveTime)> {
    let (start, end) = effective_course_time(
        course.own_time || course.is_irregular_time(),
        &course.start_time,
        &course.end_time,
        course.start_node,
        course.step,
        time_json,
    )?;
    let (s, e) = (java_local_time(&start)?, java_local_time(&end)?);
    (s < e).then_some((s, e))
}

/// CourseImportPolicy.conflicts(:21-36): 同日+共同周 inWeek+双端真实时间
/// 区间可解析时按 strict start<end 区间, 否则节次区间。
pub fn conflicts(a: &Course, b: &Course, time_json: &str) -> bool {
    if a.day != b.day {
        return false;
    }
    let lo = a.start_week.max(b.start_week);
    let hi = a.end_week.min(b.end_week);
    let common = if lo > hi {
        false
    } else {
        (lo..=hi).any(|w| a.in_week(w) && b.in_week(w))
    };
    if !common {
        return false;
    }
    match (interval(a, time_json), interval(b, time_json)) {
        (Some((as_, ae)), Some((bs, be))) => as_ < be && bs < ae,
        // 基线 CourseImportPolicy.kt:35 原样是这个式子。clippy 建议把 x <= y + s - 1
        // 改成 x < y + s, 两种写法只在 y + s 恰为 i32::MIN 时结果不同: 原式再减 1 会溢出,
        // dev 构建开着溢出检查, 会在这里 panic; release 构建不开溢出检查, 回绕成 i32::MAX,
        // 判断为真, 和 Kotlin 回绕的结果一致; 改后的式子判断为假。start_node、step 来自各家
        // 解析器和数据库, 证明不了碰不到这个边界, 所以保留原式。
        #[allow(clippy::int_plus_one)]
        _ => a.start_node <= b.start_node + b.step - 1 && b.start_node <= a.start_node + a.step - 1,
    }
}

/// CourseImportPolicy.selectIncoming(:38-45): appendConflicts 全过, 否则滤冲突。
pub fn select_incoming(
    incoming: &[Course],
    existing: &[Course],
    append_conflicts: bool,
    time_json: &str,
) -> Vec<Course> {
    if append_conflicts {
        incoming.to_vec()
    } else {
        incoming
            .iter()
            .filter(|candidate| !existing.iter().any(|e| conflicts(candidate, e, time_json)))
            .cloned()
            .collect()
    }
}

/// 导入所需节次上界(ImportSheet.kt:2009-2011/2073-2075)。
pub fn required_nodes_for_import(parse_result: &ParseResult) -> i32 {
    parse_result.nodes_per_day.max(
        parse_result
            .courses
            .iter()
            .map(|c| c.start_node + c.step - 1)
            .max()
            .unwrap_or(0),
    )
}

/// PeriodTableEntity.effectiveTimeJson(:78-88): 组合可用则按日解析, 损坏回退 base。
pub fn effective_time_json(period: &PeriodTable, date: chrono::NaiveDate) -> String {
    if sleepy_core::format::kotlin_is_blank(&period.combo_schedule_json) {
        return period.time_json.clone();
    }
    crate::pipeline::periods::resolve_combo(&period.time_json, &period.combo_schedule_json, date)
        .unwrap_or_else(|| period.time_json.clone())
}
