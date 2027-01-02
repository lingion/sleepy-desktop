//! JwCfNewParser.kt(249 行) + JwCfNewHtmlParser.kt(56 行) 直译, b356e2349。
//! lay-tips 上课任务 HTML 形态优先; 否则 sleepyCfNtss JSON 信封两遍扫描:
//! periods + 行内锚定建 时间→节点 映射, 空 ps/pe 仅接受唯一映射;
//! 行自身 zc 优先、缺失回退请求周; LinkedHashMap 聚合 = IndexMap 首插序;
//! requestedWeeks 完整性校验失败 → Err(基线 require IllegalArgumentException)。
//! optInt 消费 crate::calendar::opt_int 单点(fix1 F2: Number 截断/String 先
//! Integer.parseInt 再 Java double 截断, 含小数/指数/后缀/hex 浮点)。

use std::collections::HashMap;

use indexmap::IndexMap;
use scraper::Html;
use serde_json::{Map, Value};

use crate::course::Course;

use super::common as c;
use super::kingosoft::week_int_list_to_week_bean_list;

/// `JwCfNewFetchJs.kt` `CF_NEW_FETCH_JS`(Kotlin 三引号原文, 逐字节移植,
/// 夹具锁)。`TYPE_CF_NEW` 分支 `onCapturePage` 直接
/// `evaluateFetchWithTimeout(wv, CF_NEW_FETCH_JS)`, 不含会话态参数。
/// 周次来自页面课表 frame 的 `#zc` 下拉选项逐一并行请求 — 安卓侧注释明确
/// "不使用固定 22 周或空 zc 作为完整性依据", 本常量原样保留该动态取周行为,
/// 不得编造成固定 1..22 周。
pub const FETCH_JS: &str =
    include_str!("../../../../tests/fixtures/android/jw/fixtures/cf_new_fetch.js");

// ─── JwCfNewHtmlParser ──────────────────────────────────

fn html_tips(source: &str) -> Vec<String> {
    let doc = Html::parse_document(source);
    c::by_attr(doc.root_element(), "lay-tips")
        .into_iter()
        .map(|el| el.value().attr("lay-tips").unwrap_or("").to_string())
        .filter(|tip| tip.contains("上课任务["))
        .collect()
}

fn html_generate(source: &str) -> Vec<Course> {
    let mut result: Vec<Course> = Vec::new();
    for tip in html_tips(source) {
        let doc = Html::parse_fragment(&tip);
        let labels = c::by_tag(doc.root_element(), "th");
        let values = c::by_tag(doc.root_element(), "td");
        if labels.len() != values.len() {
            continue;
        }
        let mut fields: HashMap<String, String> = HashMap::new();
        for (label, value) in labels.iter().zip(values.iter()) {
            let mut key = c::trim(&c::text(*label)).to_string();
            if let Some(stripped) = key.strip_suffix('：') {
                key = stripped.to_string();
            }
            if let Some(stripped) = key.strip_suffix(':') {
                key = stripped.to_string();
            }
            fields.insert(key, c::trim(&c::text(*value)).to_string());
        }
        let field = |key: &str| fields.get(key).cloned().unwrap_or_default();
        let raw_name = field("课程");
        let after = match raw_name.find(']') {
            Some(pos) => raw_name[pos + 1..].to_string(),
            None => raw_name.clone(),
        };
        let name = if c::is_blank(&after) {
            raw_name.clone()
        } else {
            after
        };
        let Some(day) = c::to_int(&field("星期")) else {
            continue;
        };
        let Some(nodes) =
            c::match_entire(r"第?\s*([0-9]+)(?:\s*-\s*([0-9]+))?\s*节", &field("节次"))
        else {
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
        if c::is_blank(&name) || !(1..=7).contains(&day) || first <= 0 || last < first {
            continue;
        }
        let Some(week_runs) = html_parse_weeks(&field("上课周次")) else {
            continue;
        };
        let teacher = field("授课教师");
        let room = field("教学场地");
        for (from, to, ty) in week_runs {
            let mut course = Course::new(&name, &room, &teacher, day, first, last, from, to);
            course.course_type = ty;
            if !result.contains(&course) {
                result.push(course);
            }
        }
    }
    result
}

fn html_parse_weeks(text: &str) -> Option<Vec<(i32, i32, i32)>> {
    if c::is_blank(text) {
        return None;
    }
    let mut runs = Vec::new();
    for part in c::split_chars(text, &[',', '，']) {
        let token = c::trim(&part).replace('（', "(").replace('）', ")");
        let m = c::match_entire(
            r"第?\s*([0-9]+)(?:\s*-\s*([0-9]+))?\s*(单|双)?周?(?:\((单|双)周?\))?",
            &token,
        )?;
        let from = c::to_int(&m[1])?;
        let to_text = if m[2].is_empty() { &m[1] } else { &m[2] };
        let to = c::to_int(to_text)?;
        if from <= 0 || to < from {
            return None;
        }
        let parity = if m[3].is_empty() {
            m[4].as_str()
        } else {
            m[3].as_str()
        };
        let ty = match parity {
            "单" => 1,
            "双" => 2,
            _ => 0,
        };
        runs.push((from, to, ty));
    }
    Some(runs)
}

fn html_confidence(source: &str) -> i32 {
    if html_tips(source).is_empty() {
        0
    } else {
        100
    }
}

fn html_features(source: &str) -> Vec<String> {
    if html_tips(source).is_empty() {
        Vec::new()
    } else {
        vec!["lay-tips".to_string(), "上课任务[".to_string()]
    }
}

// ─── JwCfNewParser ──────────────────────────────────────

struct Acc {
    name: String,
    room: String,
    teacher: String,
    day: i32,
    start_node: i32,
    end_node: i32,
    start_time: String,
    end_time: String,
    weeks: Vec<i32>,
}

/// 基线 generateCourseList 的 total 化: require 失败映射 Err(消息原文)。
pub fn generate(source: &str) -> Result<Vec<Course>, String> {
    if html_confidence(source) > 0 {
        return Ok(html_generate(source));
    }
    let Some(root) = crate::orgjson::first_object(source) else {
        return Ok(Vec::new());
    };
    if root.contains_key("requestedWeeks") {
        validate_capture(&root)?;
    }
    let Some(weeks_arr) = root.get("weeks").and_then(Value::as_array) else {
        return Ok(Vec::new());
    };
    let periods = parse_periods(root.get("periods").and_then(Value::as_array));

    let mut flat_rows: Vec<(&Map<String, Value>, i32)> = Vec::new();
    let mut start_by_time: HashMap<String, Vec<i32>> = HashMap::new();
    let mut end_by_time: HashMap<String, Vec<i32>> = HashMap::new();
    fn remember(map: &mut HashMap<String, Vec<i32>>, time: &str, node: Option<i32>) {
        if let Some(node) = node {
            if node > 0 && !time.is_empty() {
                let entry = map.entry(time.to_string()).or_default();
                if !entry.contains(&node) {
                    entry.push(node);
                }
            }
        }
    }
    for (node, start, end) in &periods {
        remember(&mut start_by_time, start, Some(*node));
        remember(&mut end_by_time, end, Some(*node));
    }
    for bucket in weeks_arr {
        let Some(week) = bucket.as_object() else {
            continue;
        };
        let week_no = opt_int(week, "week", 0);
        let Some(rows) = week.get("rows").and_then(Value::as_array) else {
            continue;
        };
        for item in rows {
            let Some(o) = item.as_object() else { continue };
            flat_rows.push((o, week_no));
            let day = c::to_int(c::trim(&c::opt_string(o, "xq")));
            if !day.map(|d| (1..=7).contains(&d)).unwrap_or(false) {
                continue;
            }
            let ps = c::to_int(c::trim(&c::opt_string(o, "ps")));
            let qssj = norm_time(&c::opt_string(o, "qssj"));
            let pe = c::to_int(c::trim(&c::opt_string(o, "pe")));
            let jssj = norm_time(&c::opt_string(o, "jssj"));
            if let (Some(ps), Some(pe)) = (ps, pe) {
                if ps > 0 && pe >= ps && Course::is_valid_time_range(&qssj, &jssj) {
                    remember(&mut start_by_time, &qssj, Some(ps));
                    remember(&mut end_by_time, &jssj, Some(pe));
                }
            }
        }
    }

    let mut acc: IndexMap<String, Acc> = IndexMap::new();
    for (o, week_no) in flat_rows {
        let name = c::trim(&c::opt_string(o, "kcmc")).to_string();
        if c::is_blank(&name) {
            continue;
        }
        let teacher = c::trim(&c::opt_string(o, "teaxms")).to_string();
        let room_raw = c::trim(&c::opt_string(o, "jxcdmc")).to_string();
        let room = if c::is_blank(&room_raw) {
            if c::opt_string(o, "bapjxcd") == "1" {
                "不用场地".to_string()
            } else {
                String::new()
            }
        } else {
            room_raw
        };
        let Some(day) = c::to_int(c::trim(&c::opt_string(o, "xq"))) else {
            continue;
        };
        if !(1..=7).contains(&day) {
            continue;
        }
        let qssj_n = norm_time(&c::opt_string(o, "qssj"));
        let jssj_n = norm_time(&c::opt_string(o, "jssj"));
        if !c::is_blank(&c::opt_string(o, "qssj")) && qssj_n.is_empty() {
            continue;
        }
        if !c::is_blank(&c::opt_string(o, "jssj")) && jssj_n.is_empty() {
            continue;
        }
        if !qssj_n.is_empty()
            && !jssj_n.is_empty()
            && !Course::is_valid_time_range(&qssj_n, &jssj_n)
        {
            continue;
        }
        let ps = c::trim(&c::opt_string(o, "ps")).to_string();
        let pe = c::trim(&c::opt_string(o, "pe")).to_string();
        let single = |map: &HashMap<String, Vec<i32>>, key: &str| -> Option<i32> {
            map.get(key).filter(|v| v.len() == 1).map(|v| v[0])
        };
        let start_node = if !ps.is_empty() {
            c::to_int(&ps)
        } else {
            single(&start_by_time, &qssj_n)
        };
        let Some(start_node) = start_node else {
            continue;
        };
        let end_node = if !pe.is_empty() {
            c::to_int(&pe)
        } else {
            single(&end_by_time, &jssj_n)
        };
        let Some(end_node) = end_node else { continue };
        if start_node <= 0 || end_node < start_node {
            continue;
        }
        let has_time = Course::is_valid_time_range(&qssj_n, &jssj_n);
        let start_time = if has_time {
            qssj_n.clone()
        } else {
            String::new()
        };
        let end_time = if has_time {
            jssj_n.clone()
        } else {
            String::new()
        };
        let zc = c::trim(&c::opt_string(o, "zc")).to_string();
        let add_weeks: Vec<i32> = if !zc.is_empty() {
            strict_weeks(&zc)
        } else if (1..=366).contains(&week_no) {
            vec![week_no]
        } else {
            Vec::new()
        };
        if add_weeks.is_empty() {
            continue;
        }
        let key = [
            c::opt_string(o, "kcbh"),
            name.clone(),
            teacher.clone(),
            room.clone(),
            day.to_string(),
            start_node.to_string(),
            end_node.to_string(),
            c::opt_string(o, "jxbmc"),
            start_time.clone(),
            end_time.clone(),
        ]
        .join("|");
        let entry = acc.entry(key).or_insert_with(|| Acc {
            name: name.clone(),
            room: room.clone(),
            teacher: teacher.clone(),
            day,
            start_node,
            end_node,
            start_time: start_time.clone(),
            end_time: end_time.clone(),
            weeks: Vec::new(),
        });
        entry.weeks.extend(add_weeks);
    }

    let mut result = Vec::new();
    for a in acc.values() {
        let mut weeks = a.weeks.clone();
        weeks.sort_unstable();
        weeks.dedup();
        for (sw, ew, ty) in week_int_list_to_week_bean_list(&weeks) {
            let mut course = Course::new(
                &a.name,
                &a.room,
                &a.teacher,
                a.day,
                a.start_node,
                a.end_node,
                sw,
                ew,
            );
            course.course_type = ty;
            course.start_time = a.start_time.clone();
            course.end_time = a.end_time.clone();
            result.push(course);
        }
    }
    Ok(result)
}

fn parse_periods(arr: Option<&Vec<Value>>) -> Vec<(i32, String, String)> {
    let Some(arr) = arr else { return Vec::new() };
    let mut list = Vec::new();
    for item in arr {
        let Some(o) = item.as_object() else { continue };
        let node = opt_int(o, "node", 0);
        if node < 1 {
            continue;
        }
        let start = norm_time(&c::opt_string(o, "start"));
        let end = norm_time(&c::opt_string(o, "end"));
        if Course::is_valid_time_range(&start, &end) {
            list.push((node, start, end));
        }
    }
    list
}

/// "10:15:00"/"10:15" → "10:15"(补零); 非法 → ""。
fn norm_time(t: &str) -> String {
    let Some(m) = c::match_entire(r"([0-9]{1,2}):([0-9]{1,2})(?::([0-9]{2}))?", c::trim(t)) else {
        return String::new();
    };
    let Some(h) = c::to_int(&m[1]) else {
        return String::new();
    };
    let Some(min) = c::to_int(&m[2]) else {
        return String::new();
    };
    let s_text = if m[3].is_empty() { "0" } else { m[3].as_str() };
    let Some(s) = c::to_int(s_text) else {
        return String::new();
    };
    if !(0..=23).contains(&h) || !(0..=59).contains(&min) || !(0..=59).contains(&s) {
        return String::new();
    }
    format!("{h:02}:{min:02}")
}

fn strict_weeks(text: &str) -> Vec<i32> {
    let mut weeks: Vec<i32> = Vec::new();
    for token in text.split(',') {
        let Some(m) = c::match_entire(r"([0-9]+)(?:\s*[-~—]\s*([0-9]+))?", c::trim(token)) else {
            return Vec::new();
        };
        let Some(from) = c::to_int(&m[1]) else {
            return Vec::new();
        };
        let to_text = if m[2].is_empty() { &m[1] } else { &m[2] };
        let Some(to) = c::to_int(to_text) else {
            return Vec::new();
        };
        if from <= 0 || to < from || to > 366 {
            return Vec::new();
        }
        weeks.extend(from..=to);
    }
    weeks.sort_unstable();
    weeks.dedup();
    weeks
}

/// companion parseWeekList: 逗号 token, 区间段展开, 非法 token 跳过, 过滤 >=1。
pub fn parse_week_list(zcs: &str) -> Vec<i32> {
    let mut out = Vec::new();
    for token in zcs.split(',') {
        let t = c::trim(token);
        if let Some((_, groups, _, _)) = c::regex_find(r"^([0-9]+)\s*[-~—]\s*([0-9]+)$", t) {
            let (Some(a), Some(b)) = (c::to_int(&groups[1]), c::to_int(&groups[2])) else {
                continue;
            };
            if a <= b {
                out.extend(a..=b);
            }
        } else if let Some(v) = c::to_int(t) {
            out.push(v);
        }
    }
    out.retain(|v| *v >= 1);
    out
}

/// weekNumber: (value as? Number).toString() 全数字且 1..366。
fn week_number(value: Option<&Value>) -> Option<i32> {
    let value = value?;
    if !value.is_number() {
        return None;
    }
    let text = c::number_string(value);
    c::match_entire(r"[0-9]+", &text)?;
    c::to_int(&text).filter(|v| (1..=366).contains(v))
}

fn validate_capture(root: &Map<String, Value>) -> Result<(), String> {
    let requested = root
        .get("requestedWeeks")
        .and_then(Value::as_array)
        .filter(|a| !a.is_empty())
        .ok_or_else(|| "Missing requested weeks".to_string())?;
    let expected: Vec<Option<i32>> = requested.iter().map(|v| week_number(Some(v))).collect();
    let mut expected_values: Vec<i32> = Vec::new();
    for value in &expected {
        let Some(v) = value else {
            return Err("Invalid requested weeks".to_string());
        };
        if expected_values.contains(v) {
            return Err("Invalid requested weeks".to_string());
        }
        expected_values.push(*v);
    }
    let buckets = root
        .get("weeks")
        .and_then(Value::as_array)
        .filter(|a| a.len() == expected_values.len())
        .ok_or_else(|| "Incomplete week capture".to_string())?;
    let mut actual_values: Vec<i32> = Vec::new();
    for bucket in buckets {
        let bucket = bucket
            .as_object()
            .filter(|b| b.get("rows").map(Value::is_array).unwrap_or(false))
            .ok_or_else(|| "Invalid week bucket".to_string())?;
        let Some(v) = week_number(bucket.get("week")) else {
            return Err("Mismatched week capture".to_string());
        };
        if actual_values.contains(&v) {
            return Err("Mismatched week capture".to_string());
        }
        actual_values.push(v);
    }
    let mut a = actual_values.clone();
    let mut e = expected_values.clone();
    a.sort_unstable();
    e.sort_unstable();
    if a != e {
        return Err("Mismatched week capture".to_string());
    }
    Ok(())
}

/// org.json optInt(key, default): 消费 calendar 单点(fix1 F2, 局部副本删除)。
fn opt_int(map: &Map<String, Value>, key: &str, default: i32) -> i32 {
    crate::calendar::opt_int(map, key, default)
}

/// T8: HTML 形态或 sleepyCfNtss+kcmc/"zc" = 100; 仅标记 = 70。
pub fn confidence(source: &str) -> i32 {
    if html_confidence(source) > 0 {
        return 100;
    }
    if !source.contains("sleepyCfNtss") {
        return 0;
    }
    if source.contains("kcmc") && source.contains("\"zc\"") {
        100
    } else {
        70
    }
}

pub fn matched_features(source: &str) -> Vec<String> {
    let html = html_features(source);
    if !html.is_empty() {
        return html;
    }
    if !source.contains("sleepyCfNtss") {
        return Vec::new();
    }
    let mut out = vec!["sleepyCfNtss".to_string()];
    if source.contains("weeks") {
        out.push("weeks".to_string());
    }
    if source.contains("kcmc") {
        out.push("字段=kcmc".to_string());
    }
    if source.contains("teaxms") {
        out.push("字段=teaxms".to_string());
    }
    if source.contains("jxcdmc") {
        out.push("字段=jxcdmc".to_string());
    }
    if source.contains("\"ps\"") && source.contains("\"pe\"") {
        out.push("字段=ps/pe".to_string());
    }
    out
}
