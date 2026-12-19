//! sleepy-v1 导出器, 对位安卓 SleepyNativeExporter.kt(基线 b356e2349, 262 行)。
//! 写规范形(§4/§5/§8.1): 调色板走索引 / Nd 折叠 / 同名异组强制 token(契约二) /
//! 文件形带 z|chk=crc32 / 分享形 marker 包裹无 chk / raw body 不携带私有来源元数据。

use std::collections::HashMap;

use super::native::{
    color_to_token, crc32, escape, fmt_time, matches_nd_preset, week_spec_to_token,
};
use super::{kotlin_is_blank, kotlin_trim, IntSet};
use crate::model::{Course, PeriodTable};
use crate::time_table::parse_nodes;

/// issue#40 §6: 可选 periodTable 区块的数据载体(基线 :137-142)。
/// id = 导出时绑定的 period_tables.id(导入端恢复共享关系的键); 未绑定不传, 不写 P 区块。
#[derive(Debug, Clone)]
pub struct PeriodTableExport {
    pub id: i64,
    pub name: String,
    pub nodes_per_day: i32,
    pub time_json: String,
}

/// 文件形态: 末尾追加 z|chk=crc32:xxxxxxxx(基线 :14-28)。
#[allow(clippy::too_many_arguments)]
pub fn export_file(
    table_name: &str,
    start_date: &str,
    max_week: i32,
    nodes_per_day: i32,
    time_json: &str,
    courses: &[Course],
    period_table: Option<&PeriodTableExport>,
    import_source_json: &str,
    jw_school_source_json: &str,
) -> String {
    let body = build_body(
        table_name,
        start_date,
        max_week,
        nodes_per_day,
        time_json,
        courses,
        period_table,
        import_source_json,
        jw_school_source_json,
    );
    format!("{body}\nz|chk=crc32:{}", crc32(body.as_bytes()))
}

/// 分享文本形态: 【来自Sleepy】+ 包裹 marker + 无 chk(§1.1, 基线 :31-44)。
#[allow(clippy::too_many_arguments)]
pub fn export_share_text(
    table_name: &str,
    start_date: &str,
    max_week: i32,
    nodes_per_day: i32,
    time_json: &str,
    courses: &[Course],
    period_table: Option<&PeriodTableExport>,
    import_source_json: &str,
    jw_school_source_json: &str,
) -> String {
    let body = build_body(
        table_name,
        start_date,
        max_week,
        nodes_per_day,
        time_json,
        courses,
        period_table,
        import_source_json,
        jw_school_source_json,
    );
    format!("【来自Sleepy】\n课程分享：\n\n<<<SLEEPY-BEGIN>>>\n{body}\n<<<SLEEPY-END>>>")
}

/// 原始 sleepy-v1 正文(无 marker、无 chk、不携带私有来源元数据, 基线 :46-57)。
pub fn export_raw_body(
    table_name: &str,
    start_date: &str,
    max_week: i32,
    nodes_per_day: i32,
    time_json: &str,
    courses: &[Course],
    period_table: Option<&PeriodTableExport>,
) -> String {
    build_body(
        table_name,
        start_date,
        max_week,
        nodes_per_day,
        time_json,
        courses,
        period_table,
        "",
        "",
    )
}

#[allow(clippy::too_many_arguments)]
fn build_body(
    table_name: &str,
    start_date: &str,
    max_week: i32,
    nodes_per_day: i32,
    time_json: &str,
    courses: &[Course],
    period_table: Option<&PeriodTableExport>,
    import_source_json: &str,
    jw_school_source_json: &str,
) -> String {
    let mut sb = String::new();
    sb.push_str("#sleepy-v1\n");

    // ---- T 行(§3.5) ----
    let name = if kotlin_is_blank(table_name) {
        "导入的课表"
    } else {
        table_name
    };
    sb.push('T');
    sb.push_str(&escape(name));
    sb.push('|');
    sb.push_str(start_date);
    sb.push('|');
    sb.push_str(&max_week.to_string());
    sb.push('|');
    sb.push_str(&nodes_per_day.to_string());
    // §4 契约二: 同名异组须显式 token
    let has_same_name_multi_group = has_same_name_multiple_groups(courses);
    // n= 计数(§8.3): v1 简化不展开 partition, 等于课程数(基线 :258-261)
    let partitioned_count = courses.len();
    sb.push_str(&format!("|n={partitioned_count}"));
    if !import_source_json.is_empty() {
        sb.push_str(&format!("|source={}", escape(import_source_json)));
    }
    if !jw_school_source_json.is_empty() {
        sb.push_str(&format!("|jw={}", escape(jw_school_source_json)));
    }
    sb.push('\n');

    // ---- issue#40: P 行(独立时间节次表, §6 可选区块, 基线 :89-107) ----
    if let Some(pt) = period_table {
        sb.push('P');
        sb.push_str(&escape(&pt.name));
        sb.push('|');
        sb.push_str(&pt.id.to_string());
        sb.push('|');
        sb.push_str(&pt.nodes_per_day.to_string());
        sb.push('\n');
        if matches_nd_preset(&pt.time_json) {
            sb.push_str("Pd\n");
        } else if !kotlin_is_blank(&pt.time_json) {
            for n in parse_nodes(&pt.time_json) {
                sb.push_str(&format!(
                    "Pn{}|{}|{}\n",
                    n.node,
                    fmt_time(n.start),
                    fmt_time(n.end)
                ));
            }
        }
    }

    // ---- 作息 (Nd 或逐节 N 行)(§5, 兼容列永远保留) ----
    if matches_nd_preset(time_json) {
        sb.push_str("Nd\n");
    } else if !kotlin_is_blank(time_json) {
        for n in parse_nodes(time_json) {
            sb.push_str(&format!(
                "N{}|{}|{}\n",
                n.node,
                fmt_time(n.start),
                fmt_time(n.end)
            ));
        }
    }

    // ---- 课程行 ----
    for line in export_courses(courses, has_same_name_multi_group) {
        sb.push_str(&line);
        sb.push('\n');
    }

    // 去尾换行 — file 形 chk 前, share 形 marker 内
    sb.trim_end_matches('\n').to_string()
}

/// v1.0.56 T11: 作息表单独导出 — marker 包裹纯 P 区块文本(基线 :149-152)。
pub fn export_period_table_share_text(pt: &PeriodTable) -> String {
    let body = build_period_only_body(pt);
    format!("【来自Sleepy】\n作息分享：\n\n<<<SLEEPY-BEGIN>>>\n{body}\n<<<SLEEPY-END>>>")
}

/// v1.0.56 T11: 作息表单独导出 — JSON 形态(WakeUp 原生字段名 startTime/endTime, 基线 :160-167)。
pub fn export_period_table_json(pt: &PeriodTable) -> String {
    let nodes = parse_nodes(&pt.time_json);
    let time_arr: Vec<String> = nodes
        .iter()
        .map(|n| {
            format!(
                "{{\"node\":{},\"startTime\":\"{}\",\"endTime\":\"{}\"}}",
                n.node,
                fmt_time(n.start),
                fmt_time(n.end)
            )
        })
        .collect();
    format!(
        "{{\"name\":{},\"tableInfo\":{{\"nodesPerDay\":{},\"timeList\":[{}]}}}}",
        json_quote(&pt.name),
        pt.nodes_per_day.max(1),
        time_arr.join(",")
    )
}

/// 基线 :169-183 逐字移植: " \ \n \r \t 显式转义, 其余控制字符 \u%04x 小写。
fn json_quote(s: &str) -> String {
    let mut sb = String::from("\"");
    for ch in s.chars() {
        match ch {
            '"' => sb.push_str("\\\""),
            '\\' => sb.push_str("\\\\"),
            '\n' => sb.push_str("\\n"),
            '\r' => sb.push_str("\\r"),
            '\t' => sb.push_str("\\t"),
            c if c < ' ' => sb.push_str(&format!("\\u{:04x}", c as u32)),
            c => sb.push(c),
        }
    }
    sb.push('"');
    sb
}

/// T11: 纯作息 body — magic + P 头 + Pd/Pn 行, 无 T/N/C 行(基线 :186-205)。
fn build_period_only_body(pt: &PeriodTable) -> String {
    let mut sb = String::from("#sleepy-v1\nP");
    sb.push_str(&escape(&pt.name));
    sb.push('|');
    sb.push_str(&pt.id.to_string());
    sb.push('|');
    sb.push_str(&pt.nodes_per_day.max(1).to_string());
    sb.push('\n');
    if matches_nd_preset(&pt.time_json) {
        sb.push_str("Pd\n");
    } else {
        for n in parse_nodes(&pt.time_json) {
            sb.push_str(&format!(
                "Pn{}|{}|{}\n",
                n.node,
                fmt_time(n.start),
                fmt_time(n.end)
            ));
        }
    }
    sb.trim_end_matches('\n').to_string()
}

/// Kotlin String 自然序 = UTF-16 code unit 字典序(增补平面与 BMP 私用区次序和 UTF-8 字节序不同)。
fn kotlin_string_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

fn export_courses(courses: &[Course], force_token: bool) -> Vec<String> {
    // 按 (groupId, courseName) 排序输出(§8.1, Kotlin sortedWith 稳定排序)
    let mut sorted: Vec<&Course> = courses.iter().collect();
    sorted.sort_by(|a, b| {
        kotlin_string_cmp(&a.group_id, &b.group_id)
            .then_with(|| kotlin_string_cmp(&a.course_name, &b.course_name))
    });
    let mut token_map: HashMap<String, String> = HashMap::new();
    let mut out = Vec::new();
    for c in &sorted {
        let token = if kotlin_is_blank(&c.group_id) {
            String::new()
        } else if force_token {
            next_token(&mut token_map, &c.group_id)
        } else {
            // §3.4 契约二: 同名异组必写; 否则按同名多行判定(基线 :217-222)
            let same_group_count = sorted.iter().filter(|o| o.group_id == c.group_id).count();
            let same_name_count = sorted
                .iter()
                .filter(|o| kotlin_trim(&o.course_name) == kotlin_trim(&c.course_name))
                .count();
            if same_group_count > 0 && same_name_count > 1 {
                next_token(&mut token_map, &c.group_id)
            } else {
                String::new()
            }
        };
        out.push(build_course_line(c, &token));
    }
    out
}

fn next_token(token_map: &mut HashMap<String, String>, group_id: &str) -> String {
    let next = (token_map.len() + 1).to_string();
    token_map
        .entry(group_id.to_string())
        .or_insert(next)
        .clone()
}

fn build_course_line(c: &Course, token: &str) -> String {
    let mut sb = String::from("C");
    sb.push_str(&escape(&c.course_name));
    sb.push('|');
    sb.push_str(&c.day.to_string());
    sb.push('|');
    sb.push_str(&format!("{}-{}", c.start_node, c.start_node + c.step - 1));
    sb.push('|');
    let selected: Option<IntSet> = c.explicit_weeks().map(|v| v.into_iter().collect());
    sb.push_str(&week_spec_to_token(
        c.start_week,
        c.end_week,
        c.week_type,
        selected,
    ));
    sb.push('|');
    sb.push_str(&escape(&c.teacher));
    sb.push('|');
    sb.push_str(&escape(&c.room));
    sb.push('|');
    sb.push_str(&color_to_token(&c.color));
    sb.push('|');
    sb.push_str(&escape(&c.note));
    if c.own_time && !kotlin_is_blank(&c.start_time) && !kotlin_is_blank(&c.end_time) {
        sb.push('|');
        sb.push_str(&c.start_time);
        sb.push('-');
        sb.push_str(&c.end_time);
    } else {
        sb.push('|');
    }
    sb.push('|');
    sb.push_str(token);
    // issue#26: 可选第 11 列别名(escape 后写入); 空别名且无 fixedDate 不写列(基线 :245-249)
    if !kotlin_is_blank(&c.alias) || c.fixed_date.is_some() {
        sb.push('|');
        sb.push_str(&escape(kotlin_trim(&c.alias)));
    }
    if let Some(fd) = &c.fixed_date {
        sb.push('|');
        sb.push_str(fd);
    }
    sb
}

fn has_same_name_multiple_groups(courses: &[Course]) -> bool {
    let mut by_name: HashMap<&str, Vec<&str>> = HashMap::new();
    for c in courses {
        by_name
            .entry(kotlin_trim(&c.course_name))
            .or_default()
            .push(&c.group_id);
    }
    by_name.values().any(|gids| {
        let mut distinct: Vec<&&str> = gids.iter().collect();
        distinct.sort();
        distinct.dedup();
        distinct.len() > 1
    })
}
