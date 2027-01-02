//! WakeUpCompat 私有共享助手(JwWakeUpCompatParsers.kt:1246-1334)对位:
//! parseWeekTokens / parseJson / parseActivity / parseJsonCourses / parseMarkedTable /
//! first / firstInt / stripMarkup / extractDay / extractNode / timeToNode / durationToNodes。
//! org.json JSONObject 的键迭代是 HashMap 顺序: 本层用 java_hash_order 仿真
//! (32 位 hash 散布 + 桶序, 桶内插入序)。serde_json Map 默认 BTreeMap 字母序,
//! 插入序由 orgjson Parser 在 map.insert 处捕获(KeyOrder sidecar)传入。
//! 偏差记录: 非 jz 链解析器保持 total, 溢出数字 token 丢弃; jz native 链四路
//! (Html/X/XTable/Post)的 parseWeekTokens .toInt() 溢出经 parse_week_tokens_checked
//! 上抛中止整路, 进入 errors 通道(NumberFormatException 文案逐字)。

use std::sync::OnceLock;

use fancy_regex::Regex;
use serde_json::{Map, Value};

use super::course::JwCourse;
use super::grammar;
use super::html;
use super::orgjson;

pub(crate) fn kotlin_is_blank(s: &str) -> bool {
    s.chars().all(grammar::kotlin_whitespace_char)
}

/// Kotlin 数字序列 findAll: Java \d 仅 ASCII。
pub(crate) fn ascii_number_runs(text: &str) -> Vec<&str> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new("[0-9]+").expect("digit runs"));
    re.find_iter(text)
        .filter_map(|m| m.ok().map(|m| m.as_str()))
        .collect()
}

/// Kotlin list.distinct(): 保序去重(结构相等)。
pub(crate) fn distinct_courses(courses: Vec<JwCourse>) -> Vec<JwCourse> {
    let mut out: Vec<JwCourse> = Vec::with_capacity(courses.len());
    for c in courses {
        if !out.contains(&c) {
            out.push(c);
        }
    }
    out
}

/// Java String.hashCode(UTF-16 码元, 31 倍回绕)。
fn java_string_hash(s: &str) -> i32 {
    let mut h: i32 = 0;
    for u in s.encode_utf16() {
        h = h.wrapping_mul(31).wrapping_add(u as i32);
    }
    h
}

/// org.json JSONObject.keys() = Java HashMap 迭代序(桶序 + 桶内首插序)。
/// 默认容量 16, 阈值 3/4, 扩容保持桶内相对序(Java 8 split); 桶树化情形不仿真。
/// inserted 是 JSON 文本首插键序(orgjson::KeyOrder 捕获), 桶内按它装桶。
pub(crate) fn java_hash_order<'a>(
    map: &'a Map<String, Value>,
    inserted: &[String],
) -> Vec<&'a String> {
    let n = map.len();
    let mut cap = 16usize;
    while n > cap * 3 / 4 {
        cap *= 2;
    }
    let mut buckets: Vec<Vec<&String>> = vec![Vec::new(); cap];
    for key in inserted {
        if let Some((k, _)) = map.get_key_value(key) {
            let h = java_string_hash(k) as u32;
            let spread = h ^ (h >> 16);
            buckets[(spread as usize) & (cap - 1)].push(k);
        }
    }
    buckets.into_iter().flatten().collect()
}

/// WakeUpCompat.parseWeekTokens(:1268-1281)。
pub(crate) fn parse_week_tokens(value: &str) -> Vec<(i32, i32, i32)> {
    if kotlin_is_blank(value) {
        return Vec::new();
    }
    value
        .replace('周', "")
        .split([',', '，', ';', '；'])
        .filter_map(|raw| {
            let token = grammar::kotlin_trim(raw);
            if token.is_empty() {
                return None;
            }
            let course_type = if token.contains('单') {
                1
            } else if token.contains('双') {
                2
            } else {
                0
            };
            let numbers: Vec<i32> = ascii_number_runs(token)
                .into_iter()
                .filter_map(grammar::java_parse_int)
                .collect();
            if numbers.is_empty() {
                None
            } else {
                Some((
                    numbers[0],
                    numbers.get(1).copied().unwrap_or(numbers[0]),
                    course_type,
                ))
            }
        })
        .collect()
}

/// parseWeekTokens 的异常传播版(:1268-1281): Kotlin .toInt() 对 Int 范围外
/// 数字串抛 NumberFormatException, message = For input string: "数字串"。
/// 基线该异常从调用路 buildList 抛出中止整路, jz native 链四路
/// (parseJzHtml/X/XTable/Post)经本函数把异常送入 errors 通道。
pub(crate) fn parse_week_tokens_checked(value: &str) -> Result<Vec<(i32, i32, i32)>, String> {
    if kotlin_is_blank(value) {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for raw in value.replace('周', "").split([',', '，', ';', '；']) {
        let token = grammar::kotlin_trim(raw);
        if token.is_empty() {
            continue;
        }
        let course_type = if token.contains('单') {
            1
        } else if token.contains('双') {
            2
        } else {
            0
        };
        let mut numbers: Vec<i32> = Vec::new();
        for run in ascii_number_runs(token) {
            // run 是纯 ASCII 数字串, java_parse_int 返回 None 只可能是 Int 溢出。
            let n = grammar::java_parse_int(run)
                .ok_or_else(|| format!("For input string: \"{run}\""))?;
            numbers.push(n);
        }
        if numbers.is_empty() {
            continue;
        }
        out.push((
            numbers[0],
            numbers.get(1).copied().unwrap_or(numbers[0]),
            course_type,
        ));
    }
    Ok(out)
}

/// WakeUpCompat.parseJson(:1283-1291): trim 后 { → JSONObject, [ → JSONArray, 其余 null;
/// 构造器全消费, 任何异常 → null。
pub(crate) fn parse_json(source: &str) -> Option<Value> {
    let text = grammar::kotlin_trim(source);
    if text.starts_with('{') {
        orgjson::strict_object(text).map(Value::Object)
    } else if text.starts_with('[') {
        orgjson::strict_array(text).map(Value::Array)
    } else {
        None
    }
}

/// parse_json + 首插键序树(HashMap 桶内序仿真需要)。
pub(crate) fn parse_json_ordered(source: &str) -> Option<(Value, orgjson::KeyOrder)> {
    orgjson::strict_value_ordered(grammar::kotlin_trim(source))
}

pub(crate) fn first(o: &Map<String, Value>, keys: &[&str]) -> String {
    for key in keys {
        let s = orgjson::opt_string(o, key);
        if !kotlin_is_blank(&s) {
            return s;
        }
    }
    String::new()
}

pub(crate) fn first_int(o: &Map<String, Value>, keys: &[&str]) -> Option<i32> {
    for key in keys {
        if let Some(v) = grammar::java_parse_int(grammar::kotlin_trim(&orgjson::opt_string(o, key)))
        {
            return Some(v);
        }
    }
    None
}

/// WakeUpCompat.parseActivity(:1246-1266)。
pub(crate) fn parse_activity(row: &Map<String, Value>) -> Option<Vec<JwCourse>> {
    let name = first(row, &["courseName", "course", "name", "kcmc", "KCM"]);
    let day = first_int(
        row,
        &[
            "weekday",
            "weekDay",
            "dayOfWeek",
            "classDay",
            "xqj",
            "day",
            "xq",
        ],
    );
    let start = first_int(
        row,
        &[
            "startSection",
            "beginSection",
            "beginNumber",
            "startNode",
            "ksjc",
            "start",
        ],
    );
    let (day, start) = match (day, start) {
        (Some(d), Some(s)) => (d, s),
        _ => return None,
    };
    if kotlin_is_blank(&name) || !(1..=7).contains(&day) || start < 1 {
        return None;
    }
    let end =
        first_int(row, &["endSection", "endNumber", "endNode", "jsjc", "end"]).unwrap_or(start);
    if end < start {
        return None;
    }
    let weeks: Vec<(i32, i32, i32)> =
        if row.contains_key("startWeek") && row.contains_key("endWeek") {
            let from = first_int(row, &["startWeek"])?;
            let to = first_int(row, &["endWeek"])?;
            let course_type = if row.contains_key("type") {
                first_int(row, &["type"])?
            } else {
                0
            };
            if !(0..=3).contains(&course_type) {
                return None;
            }
            vec![(from, to, course_type)]
        } else {
            parse_week_tokens(&first(
                row,
                &["weeksStr", "weekDescription", "week", "weeks", "zc"],
            ))
        };
    if weeks.iter().any(|&(from, to, _)| from < 1 || to < from) || weeks.is_empty() {
        return None;
    }
    let room = first(
        row,
        &[
            "room",
            "classroom",
            "classroomName",
            "location",
            "JASMC",
            "cdmc",
        ],
    );
    let teacher = first(
        row,
        &[
            "teacher",
            "teacherName",
            "teachers",
            "attendClassTeacher",
            "SKJS",
            "xm",
        ],
    );
    Some(
        weeks
            .into_iter()
            .map(|(from, to, course_type)| JwCourse {
                course_type,
                ..JwCourse::new(&name, &room, &teacher, day, start, end, from, to)
            })
            .collect(),
    )
}

/// WakeUpCompat.parseJsonCourses(:1293-1307): 深度限 5; 数组内对象先试 parseActivity;
/// 对象按键迭代序递归(org.json HashMap 序)。order 是同一棵树的首插键序 sidecar。
pub(crate) fn parse_json_courses(root: &Value, order: &orgjson::KeyOrder) -> Vec<JwCourse> {
    let mut result = Vec::new();
    fn walk(value: &Value, order: &orgjson::KeyOrder, depth: i32, result: &mut Vec<JwCourse>) {
        if depth > 5 {
            return;
        }
        match value {
            Value::Array(items) => {
                let item_orders = order.array_items();
                for (i, item) in items.iter().enumerate() {
                    if let Value::Object(map) = item {
                        if let Some(courses) = parse_activity(map) {
                            result.extend(courses);
                        }
                    }
                    let child = item_orders.get(i).unwrap_or(&orgjson::KeyOrder::Leaf);
                    walk(item, child, depth + 1, result);
                }
            }
            Value::Object(map) => {
                let entries = order.object_entries();
                let inserted: Vec<String> = entries.iter().map(|(k, _)| k.clone()).collect();
                for key in java_hash_order(map, &inserted) {
                    if let Some(v) = map.get(key) {
                        let child = entries
                            .iter()
                            .find(|(k, _)| k == key)
                            .map(|(_, o)| o)
                            .unwrap_or(&orgjson::KeyOrder::Leaf);
                        walk(v, child, depth + 1, result);
                    }
                }
            }
            _ => {}
        }
    }
    walk(root, order, 0, &mut result);
    result
}

/// WakeUpCompat.parseMarkedTable(:1309-1326)。
pub(crate) fn parse_marked_table(source: &str, markers: &[&str]) -> Vec<JwCourse> {
    let doc = scraper::Html::parse_document(source);
    let mut out = Vec::new();
    for row in html::select(&doc, "tr") {
        let cells = html::element_select(row, "td,th");
        if cells.len() < 3 {
            continue;
        }
        let text = cells
            .iter()
            .map(|c| grammar::kotlin_trim(&html::text(*c)).to_string())
            .collect::<Vec<_>>()
            .join(" | ");
        let marker_hit = markers.iter().any(|m| contains_ignore_case(source, m));
        if !markers.is_empty() && !marker_hit && kotlin_is_blank(&html::attr(row, "data-day")) {
            continue;
        }
        let data_course = html::attr(row, "data-course");
        let name = if kotlin_is_blank(&data_course) {
            cells
                .first()
                .map(|c| grammar::kotlin_trim(&html::text(*c)).to_string())
                .unwrap_or_default()
        } else {
            data_course
        };
        let day = match grammar::java_parse_int(&html::attr(row, "data-day")) {
            Some(d) => d,
            None => match extract_day(&text) {
                Some(d) => d,
                None => continue,
            },
        };
        let node = match grammar::java_parse_int(&html::attr(row, "data-node")) {
            Some(n) => n,
            None => match extract_node(&text) {
                Some(n) => n,
                None => continue,
            },
        };
        let weeks = parse_week_tokens(&html::attr(row, "data-weeks"));
        let end = grammar::java_parse_int(&html::attr(row, "data-end-node")).unwrap_or(node);
        if kotlin_is_blank(&name) || !(1..=7).contains(&day) || node < 1 || end < node {
            continue;
        }
        let data_room = html::attr(row, "data-room");
        let room = if kotlin_is_blank(&data_room) {
            cells.get(3).map(|c| html::text(*c)).unwrap_or_default()
        } else {
            data_room
        };
        let data_teacher = html::attr(row, "data-teacher");
        let teacher = if kotlin_is_blank(&data_teacher) {
            cells.get(2).map(|c| html::text(*c)).unwrap_or_default()
        } else {
            data_teacher
        };
        for (from, to, course_type) in weeks {
            if from > 0 && to >= from {
                out.push(JwCourse {
                    course_type,
                    ..JwCourse::new(&name, &room, &teacher, day, node, end, from, to)
                });
            }
        }
    }
    out
}

/// Kotlin String.contains(other, ignoreCase = true) = regionMatches:
/// 逐 char 先 uppercase 再 lowercase 双路比较(JVM String.regionMatches 语义)。
pub(crate) fn contains_ignore_case(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    let h: Vec<char> = haystack.chars().collect();
    let n: Vec<char> = needle.chars().collect();
    if n.len() > h.len() {
        return false;
    }
    let eq_ignore = |a: char, b: char| -> bool {
        if a == b {
            return true;
        }
        let ua = a.to_uppercase().next().unwrap_or(a);
        let ub = b.to_uppercase().next().unwrap_or(b);
        if ua == ub {
            return true;
        }
        let la = ua.to_lowercase().next().unwrap_or(ua);
        let lb = ub.to_lowercase().next().unwrap_or(ub);
        la == lb
    };
    (0..=h.len() - n.len()).any(|start| (0..n.len()).all(|i| eq_ignore(h[start + i], n[i])))
}

/// Kotlin String.equals(other, ignoreCase = true): 等长逐 char 双路大小写折叠比较,
/// 与 contains_ignore_case 共用同一折叠规则, 但要求整串等长精确匹配(JwWakeUpCompatParsers.kt
/// :1065-1066/:1074 的 row.attr("align").equals("center", true) 对位, 不做任何 trim)。
pub(crate) fn equals_ignore_case(a: &str, b: &str) -> bool {
    let ca: Vec<char> = a.chars().collect();
    let cb: Vec<char> = b.chars().collect();
    if ca.len() != cb.len() {
        return false;
    }
    let eq_ignore = |x: char, y: char| -> bool {
        if x == y {
            return true;
        }
        let ux = x.to_uppercase().next().unwrap_or(x);
        let uy = y.to_uppercase().next().unwrap_or(y);
        if ux == uy {
            return true;
        }
        let lx = ux.to_lowercase().next().unwrap_or(ux);
        let ly = uy.to_lowercase().next().unwrap_or(uy);
        lx == ly
    };
    ca.iter().zip(cb.iter()).all(|(&x, &y)| eq_ignore(x, y))
}

/// WakeUpCompat.stripMarkup(:1330) = Jsoup.parse(value).text().trim()。
pub(crate) fn strip_markup(value: &str) -> String {
    html::parse_text(value)
}

/// WakeUpCompat.extractDay(:1331)。
pub(crate) fn extract_day(text: &str) -> Option<i32> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| grammar::regex(r"(?:星期|周)\s*([一二三四五六日天1-7])"));
    let caps = re.captures(text).ok().flatten()?;
    let g = caps.get(1)?.as_str();
    Some(match g {
        "一" => 1,
        "二" => 2,
        "三" => 3,
        "四" => 4,
        "五" => 5,
        "六" => 6,
        "日" | "天" => 7,
        other => grammar::java_parse_int(other)?,
    })
}

/// WakeUpCompat.extractNode(:1332)。
pub(crate) fn extract_node(text: &str) -> Option<i32> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re =
        RE.get_or_init(|| grammar::regex(r"(?:第\s*)?([0-9]{1,2})\s*(?:[-~至]([0-9]{1,2}))?\s*节"));
    let caps = re.captures(text).ok().flatten()?;
    grammar::java_parse_int(caps.get(1)?.as_str())
}

/// WakeUpCompat.timeToNode(:1333)。
pub(crate) fn time_to_node(time: i32) -> i32 {
    if time < 1230 {
        ((time - 800) / 100) + 1
    } else if time < 1800 {
        ((time - 1400) / 100) + 5
    } else {
        ((time - 1900) / 100) + 9
    }
}

/// WakeUpCompat.durationToNodes(:1334) — when 分支顺序即语义(50..99 先于 MIN..200)。
pub(crate) fn duration_to_nodes(start: i32, end: i32) -> i32 {
    match end - start {
        d if (50..=99).contains(&d) => 1,
        d if d <= 200 => 2,
        d if (210..=340).contains(&d) => 3,
        _ => 4,
    }
}

#[cfg(test)]
mod equals_ignore_case_tests {
    use super::equals_ignore_case;

    #[test]
    fn matches_center_regardless_of_case() {
        assert!(equals_ignore_case("center", "center"));
        assert!(equals_ignore_case("CENTER", "center"));
        assert!(equals_ignore_case("Center", "center"));
        assert!(equals_ignore_case("CeNtEr", "center"));
    }

    #[test]
    fn rejects_values_that_only_contain_center() {
        assert!(!equals_ignore_case("text-center", "center"));
        assert!(!equals_ignore_case("center-ish", "center"));
        assert!(!equals_ignore_case(" center", "center"));
        assert!(!equals_ignore_case("center ", "center"));
        assert!(!equals_ignore_case("", "center"));
    }
}
