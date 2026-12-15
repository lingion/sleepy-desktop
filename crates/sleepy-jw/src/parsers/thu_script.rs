//! JwThuScriptParser.kt(314 行, b356e2349)直译: THU 脚本课表记录。
//! 每个 script 元素独立 ScriptSource(Kotlin Jsoup.select("script").map 对位);
//! coordinate sink 切窗, detail 缓冲三级裁决(referenced 交集/knownWeeks/单键);
//! pending/active/inherited 每 sink 重置, found 按 courseId 跨 sink 继承;
//! C2 blue_red_none 特型课带真实钟点; semester JSON 校验与 calendar::thu
//! 单点共享; moves 非空时按 (week,day) 集合搬移 + 节假日目标抑制。
//! 上游协议参考 Starrah/THUCourseHelper(MIT), 仅字段映射。

use std::collections::{BTreeMap, HashSet};
use std::sync::OnceLock;

use fancy_regex::Regex;
use indexmap::IndexMap;
use scraper::Html;

use sleepy_core::wakeup::compat::html as ch;

use crate::course::Course;
use crate::orgjson;
use crate::script::grammar;
use crate::script::source::{script_elements, ScriptSource};
use crate::week_ranges::school_week_ranges;

use super::common as c;

const STARTS: [i32; 7] = [0, 1, 3, 6, 8, 10, 12];
const ENDS: [i32; 7] = [0, 2, 5, 7, 9, 11, 14];

/// courseKinds(:20-24): 教务统计课程类型词表, 教师段过滤用。
const COURSE_KINDS: [&str; 57] = [
    "任选",
    "专必",
    "通必",
    "公共基础必修课",
    "学科基础必修课",
    "公共基础选修课",
    "学科基础选修课",
    "限选",
    "实践",
    "实践选修",
    "必修课",
    "选修课",
    "必修",
    "选修",
    "专基",
    "专选",
    "公必",
    "公选",
    "义修",
    "选",
    "必",
    "主干",
    "专限",
    "公基",
    "值班",
    "通选",
    "思政必",
    "思政选",
    "自基必",
    "自基选",
    "语技必",
    "语技选",
    "体育必",
    "体育选",
    "专业基础课",
    "双创必",
    "双创选",
    "新生必",
    "新生选",
    "学科必修",
    "学科选修",
    "通识必修",
    "通识选修",
    "公共基础",
    "第二课堂",
    "学科实践",
    "专业实践",
    "专业必修",
    "辅修",
    "专业选修",
    "外语",
    "方向",
    "专业必修课",
    "全选",
    "专业",
    "学必",
    "学选",
];

/// coordinate(:26): JS_IDENTIFIER_PATH 插值展开, a[1-6]_[1-7]。
fn coordinate_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        let pattern = format!(
            r#"(?:document\s*\.\s*)?getElementById\s*\(\s*['"]a([1-6])_([1-7])['"]\s*\)\s*\.\s*innerHTML\s*\+=\s*({})"#,
            grammar::js_identifier_path()
        );
        Regex::new(&grammar::java_s(&pattern)).expect("coordinate regex")
    })
}

/// scripts(:27-30): HTML 则每 script 元素一个源, 否则整串单源。
fn scripts_of(source: &str) -> Vec<ScriptSource> {
    if grammar::kotlin_trim_start(source).starts_with('<') {
        script_elements(source)
            .into_iter()
            .map(|body| ScriptSource::new(&body))
            .collect()
    } else {
        vec![ScriptSource::new(source)]
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
struct Metadata {
    name: String,
    id: String,
    teacher: String,
    note: String,
}

#[derive(Debug, Clone, Default)]
struct Pending {
    id: String,
    name: String,
    params: Vec<String>,
    room: String,
    weeks: String,
    time: String,
    special: bool,
}

struct Semester {
    weeks: i32,
    moves: Vec<((i32, i32), (i32, i32))>,
}

/// semester(:208-234): null → 默认 16 周无 moves; JSONObject 严格对象 +
/// calendar::thu::semester_data 单点校验(整数性/界/冲突 moves)。
fn semester(json: Option<&str>) -> Option<Semester> {
    let Some(json) = json else {
        return Some(Semester {
            weeks: 16,
            moves: Vec::new(),
        });
    };
    let root = orgjson::strict_object(json)?;
    let (weeks, moves) = crate::calendar::thu::semester_data(&root)?;
    Some(Semester { weeks, moves })
}

/// companion validSemesterData(:9): JwThuScriptParser("", raw).semester() != null。
pub fn valid_semester_data(raw: &str) -> bool {
    semester(Some(raw)).is_some()
}

/// hasCoordinateSchema(:31)。
pub fn has_coordinate_schema(source: &str) -> bool {
    scripts_of(source)
        .iter()
        .any(|s| !s.matches_regex(coordinate_regex()).is_empty())
}

/// confidence(:32): schema 100 否则 0。
pub fn confidence(source: &str) -> i32 {
    if has_coordinate_schema(source) {
        100
    } else {
        0
    }
}

/// decode(:292-312): 首尾同引号字符串字面量, UTF-16 索引;
/// 转义 n/r/t/\\/"/'/\//u+4hex, 未知转义整体 None。
///  lone surrogate 结果 Rust String 无法承载, 返回 None(基线可产孤立代理, 测试面未触及)。
fn decode(value: &str) -> Option<String> {
    let u: Vec<u16> = value.encode_utf16().collect();
    if u.len() < 2 {
        return None;
    }
    let first = u[0];
    if first != u16::from(b'"') && first != u16::from(b'\'') {
        return None;
    }
    if u[u.len() - 1] != first {
        return None;
    }
    let last = u.len() - 1;
    let mut result: Vec<u16> = Vec::new();
    let mut index = 1usize;
    while index < last {
        let ch = u[index];
        index += 1;
        if ch != u16::from(b'\\') {
            result.push(ch);
            continue;
        }
        if index >= last {
            return None;
        }
        let next = u[index];
        index += 1;
        match char::from_u32(next as u32)? {
            'n' => result.push(u16::from(b'\n')),
            'r' => result.push(u16::from(b'\r')),
            't' => result.push(u16::from(b'\t')),
            '\\' | '"' | '\'' | '/' => result.push(next),
            'u' => {
                if index + 4 > last {
                    return None;
                }
                let hex = String::from_utf16(&u[index..index + 4]).ok()?;
                // Kotlin toIntOrNull(16) + Int.toChar(): 低 16 位截断。
                let code = i32::from_str_radix(&hex, 16).ok()?;
                result.push(code as u16);
                index += 4;
            }
            _ => return None,
        }
    }
    String::from_utf16(&result).ok()
}

/// text(:291): Jsoup.parseBodyFragment(value).text().trim()。
fn text(value: &str) -> String {
    ch::parse_text(value)
}

/// identifier(:244-245): (;|p_id=) 后 8 位 [0-9A-Z], 前瞻引号/&#?<> 或串尾。
/// Java $ 允许末尾终止符前命中, 失败时剥一个末尾终止符重试。
fn identifier(value: &str) -> String {
    let re = c::java_regex(r#"(?:;|[?&]p_id=)([0-9A-Z]{8})(?=['"&#?<>]|$)"#);
    if let Ok(Some(caps)) = re.captures(value) {
        return caps[1].to_string();
    }
    for suffix in ["\r\n", "\n", "\r", "\u{85}", "\u{2028}", "\u{2029}"] {
        if let Some(trimmed) = value.strip_suffix(suffix) {
            if let Ok(Some(caps)) = re.captures(trimmed) {
                return caps[1].to_string();
            }
            break;
        }
    }
    String::new()
}

/// split(:275-289): 引号/嵌套深度感知的顶层逗号切分。
fn split_fields(value: &str) -> Vec<String> {
    let mut result = Vec::new();
    let mut start = 0usize;
    let mut depth = 0i32;
    let mut quote: Option<char> = None;
    let mut escape = false;
    for (index, ch) in value.char_indices() {
        if let Some(q) = quote {
            if escape {
                escape = false;
            } else if ch == '\\' {
                escape = true;
            } else if ch == q {
                quote = None;
            }
        } else {
            match ch {
                '\'' | '"' => quote = Some(ch),
                '[' | '{' => depth += 1,
                ']' | '}' => depth -= 1,
                ',' if depth == 0 => {
                    result.push(value[start..index].to_string());
                    start = index + 1;
                }
                _ => {}
            }
        }
    }
    result.push(value[start..].to_string());
    result
}

/// metadata(:247-273): `= [` 数组首参列表; 课程名+任课教师/选课文字说明
/// 双锚 schema; 全部数组行按列数对齐提取; 无关数组不得废掉完整 schema。
fn metadata(scripts: &[ScriptSource]) -> Vec<Metadata> {
    let mut arrays: Vec<Vec<String>> = Vec::new();
    for script in scripts {
        for m in script.matches(r"=\s*\[") {
            if let Some((fields, _)) = script.arguments(m.range.end - 1) {
                arrays.push(fields);
            }
        }
    }
    let has_label =
        |field: &str, label: &str| decode(field).map(|d| d.contains(label)).unwrap_or(false);
    let schemas: Vec<&Vec<String>> = arrays
        .iter()
        .filter(|fields| {
            fields.iter().any(|f| has_label(f, "课程名"))
                && fields
                    .iter()
                    .any(|f| has_label(f, "任课教师") || has_label(f, "选课文字说明"))
        })
        .collect();
    let mut out: Vec<Metadata> = Vec::new();
    for columns in schemas {
        let name_idx = columns.iter().position(|f| has_label(f, "课程名"));
        let teacher_idx = columns.iter().position(|f| has_label(f, "任课教师"));
        let note_idx = columns.iter().position(|f| has_label(f, "选课文字说明"));
        for row in arrays.iter().flatten() {
            let trimmed = grammar::kotlin_trim(row);
            if !trimmed.starts_with('[') || !trimmed.ends_with(']') {
                continue;
            }
            let inner = &trimmed[1..trimmed.len() - 1];
            let fields: Vec<String> = split_fields(inner)
                .iter()
                .map(|it| {
                    let tr = grammar::kotlin_trim(it);
                    decode(tr).unwrap_or_else(|| tr.to_string())
                })
                .collect();
            if fields.len() != columns.len() {
                continue;
            }
            let Some(key) = name_idx
                .and_then(|i| fields.get(i))
                .filter(|k| !c::is_blank(k))
            else {
                continue;
            };
            let meta = Metadata {
                name: text(key),
                id: identifier(key),
                teacher: teacher_idx
                    .and_then(|i| fields.get(i))
                    .cloned()
                    .unwrap_or_default(),
                note: note_idx
                    .and_then(|i| fields.get(i))
                    .cloned()
                    .unwrap_or_default(),
            };
            if !out.contains(&meta) {
                out.push(meta);
            }
        }
    }
    out
}

/// knownWeeks(:182-197): 整学期标记词表; 否则 schoolWeekRanges(true) 展开,
/// 空段表 → None; 后八周 count<9 时返回空列表(非 None)。
fn known_weeks(raw: &str, count: i32) -> Option<Vec<i32>> {
    let text = grammar::kotlin_trim(raw);
    match text {
        "全周" => Some((1..=count).collect()),
        "前八周" => Some((1..=count.min(8)).collect()),
        "后八周" => Some((9..=count).collect()),
        "单周" => Some((1..=count).step_by(2).collect()),
        "双周" => Some((2..=count).step_by(2).collect()),
        _ => {
            let ranges = school_week_ranges(text, true);
            if ranges.is_empty() {
                return None;
            }
            let mut out = Vec::new();
            for (first, last, kind) in ranges {
                for w in first..=last {
                    if kind == 0 || w % 2 == kind % 2 {
                        out.push(w);
                    }
                }
            }
            out.sort();
            out.dedup();
            Some(out)
        }
    }
}

/// weekSlots(:167-180): 标记词表 + schoolWeekRanges; 单双起点奇偶抬升,
/// 倒挂段丢弃; 全空 → None。
fn week_slots(raw: &str, count: i32) -> Option<Vec<(i32, i32, i32)>> {
    let trimmed = grammar::kotlin_trim(raw);
    let slots = match trimmed {
        "全周" => vec![(1, count, 0)],
        "前八周" => vec![(1, count.min(8), 0)],
        "后八周" => {
            if count >= 9 {
                vec![(9, count, 0)]
            } else {
                vec![]
            }
        }
        "单周" => vec![(1, count, 1)],
        "双周" => {
            if count >= 2 {
                vec![(2, count, 2)]
            } else {
                vec![]
            }
        }
        _ => school_week_ranges(trimmed, true),
    };
    let out: Vec<(i32, i32, i32)> = slots
        .into_iter()
        .filter_map(|(first, last, kind)| {
            let adjusted = if kind != 0 && first % 2 != kind % 2 {
                first + 1
            } else {
                first
            };
            (adjusted <= last).then_some((adjusted, last, kind))
        })
        .collect();
    (!out.is_empty()).then_some(out)
}

/// contiguous(:199-206): distinct+sorted 后相邻合并。
fn contiguous(values: &[i32]) -> Vec<(i32, i32)> {
    let mut sorted = values.to_vec();
    sorted.sort();
    sorted.dedup();
    let mut result: Vec<(i32, i32)> = Vec::new();
    for value in sorted {
        match result.last_mut() {
            Some(last) if last.1 + 1 == value => last.1 = value,
            _ => result.push((value, value)),
        }
    }
    result
}

/// clock(:236-242): HH:MM 两段, Java Character.isDigit 数字位, 0..23/0..59, 补零。
fn clock(raw: &str) -> Option<String> {
    let trimmed = grammar::kotlin_trim(raw);
    let parts: Vec<&str> = trimmed.split(':').collect();
    if parts.len() != 2
        || parts
            .iter()
            .any(|p| p.is_empty() || p.encode_utf16().any(|u| !grammar::char_is_java_digit(u)))
    {
        return None;
    }
    let hour = grammar::java_parse_int(parts[0]).filter(|h| (0..=23).contains(h))?;
    let minute = grammar::java_parse_int(parts[1]).filter(|m| (0..=59).contains(m))?;
    Some(format!("{hour:02}:{minute:02}"))
}

/// emit(:122-165): metadata 按 id/唯一名裁决; 非特型课 params 末位可识别周段
/// 权威, 其后为教室, 其前滤课程类型词后为教师; moves 非空走集合搬移。
fn emit(
    p: &Pending,
    big: i32,
    day: i32,
    metadata: &[Metadata],
    semester: &Semester,
) -> Option<Vec<Course>> {
    if c::is_blank(&p.name) {
        return None;
    }
    let by_id: Vec<&Metadata> = metadata
        .iter()
        .filter(|m| !c::is_blank(&p.id) && m.id == p.id)
        .collect();
    let by_name: Vec<&Metadata> = metadata.iter().filter(|m| m.name == p.name).collect();
    let info = if by_id.len() == 1 {
        by_id[0].clone()
    } else if by_name.len() == 1 {
        by_name[0].clone()
    } else {
        Metadata::default()
    };
    let mut teacher = info.teacher.clone();
    let mut room = p.room.clone();
    let mut week_text = p.weeks.clone();
    if !p.special {
        let week_index = p
            .params
            .iter()
            .rposition(|it| known_weeks(it, semester.weeks).is_some())?;
        week_text = p.params[week_index].clone();
        room = p.params[week_index + 1..]
            .iter()
            .filter(|s| !c::is_blank(s))
            .cloned()
            .collect::<Vec<_>>()
            .join("；");
        let before: Vec<&String> = p.params[..week_index]
            .iter()
            .filter(|it| !COURSE_KINDS.contains(&it.as_str()) && !c::is_blank(it))
            .collect();
        if !before.is_empty() {
            teacher = before
                .iter()
                .map(|s| s.as_str())
                .collect::<Vec<_>>()
                .join("；");
        }
    }
    let weeks = known_weeks(&week_text, semester.weeks)?;
    let (start_time, end_time) = if !c::is_blank(&p.time) {
        let time = p
            .time
            .replace('：', ":")
            .replace('～', "-")
            .replace('~', "-");
        let time = grammar::kotlin_trim(&time);
        let parts: Vec<&str> = time.split('-').collect();
        if parts.len() != 2 {
            return None;
        }
        let first = clock(parts[0])?;
        let last = clock(parts[1])?;
        if !Course::is_valid_time_range(&first, &last) {
            return None;
        }
        (first, last)
    } else {
        (String::new(), String::new())
    };
    let make = |weekday: i32, first: i32, last: i32, kind: i32| {
        let mut course = Course::new(
            &p.name,
            &room,
            &teacher,
            weekday,
            STARTS[big as usize],
            ENDS[big as usize],
            first,
            last,
        );
        course.course_type = kind;
        course.start_time = start_time.clone();
        course.end_time = end_time.clone();
        course.note = info.note.clone();
        course
    };
    if semester.moves.is_empty() {
        let slots = week_slots(&week_text, semester.weeks)?;
        return Some(
            slots
                .iter()
                .map(|(first, last, kind)| make(day, *first, *last, *kind))
                .collect(),
        );
    }
    let original: HashSet<(i32, i32)> = weeks.iter().map(|w| (*w, day)).collect();
    let destinations: HashSet<(i32, i32)> = semester
        .moves
        .iter()
        .filter(|(_, target)| target.0 > 0)
        .map(|(_, target)| *target)
        .collect();
    let moves_map: IndexMap<(i32, i32), (i32, i32)> = semester
        .moves
        .iter()
        .map(|(coord, target)| (*coord, *target))
        .collect();
    let mut occurrences: HashSet<(i32, i32)> = original
        .iter()
        .filter(|coord| !destinations.contains(coord) && !moves_map.contains_key(*coord))
        .copied()
        .collect();
    for (coord, target) in &moves_map {
        if original.contains(coord) && target.0 > 0 {
            occurrences.insert(*target);
        }
    }
    let mut by_day: BTreeMap<i32, Vec<i32>> = BTreeMap::new();
    for (week, weekday) in occurrences {
        by_day.entry(weekday).or_default().push(week);
    }
    Some(
        by_day
            .into_iter()
            .flat_map(|(weekday, values)| {
                contiguous(&values)
                    .into_iter()
                    .map(move |(first, last)| make(weekday, first, last, 0))
            })
            .collect(),
    )
}

/// generateCourseList(:34-120)。
pub fn generate(source: &str, semester_json: Option<&str>) -> Vec<Course> {
    generate_counted(source, semester_json).0
}

/// generateCourseList + skippedCourseCount 快照(registry matchedFeatures 消费)。
pub fn generate_counted(source: &str, semester_json: Option<&str>) -> (Vec<Course>, i32) {
    let mut skipped = 0i32;
    let Some(semester) = semester(semester_json) else {
        return (Vec::new(), 0);
    };
    let scripts = scripts_of(source);
    let metadata = metadata(&scripts);
    let mut result: Vec<Course> = Vec::new();
    for script in &scripts {
        let assignments = script.assignments();
        let sinks = script.matches_regex(coordinate_regex());
        let mut found: IndexMap<String, Pending> = IndexMap::new();
        let mut from = 0usize;
        for sink in &sinks {
            let main = grammar::collapse_java_s(sink.group(3));
            let operations: Vec<&crate::script::source::Assignment> = assignments
                .iter()
                .filter(|a| a.start >= from && a.start < sink.range.start)
                .collect();
            from = sink.range.end;
            // detailGroups(:46-48): 非 main 且解码值以 ；/; 起头的缓冲, 按 target 分组保序。
            let mut detail_groups: IndexMap<String, Vec<&crate::script::source::Assignment>> =
                IndexMap::new();
            for item in &operations {
                if item.target == main {
                    continue;
                }
                let starts_semicolon = decode(&item.expression)
                    .map(|v| {
                        let t = grammar::kotlin_trim_start(&v);
                        t.starts_with('；') || t.starts_with(';')
                    })
                    .unwrap_or(false);
                if starts_semicolon {
                    detail_groups
                        .entry(item.target.clone())
                        .or_default()
                        .push(item);
                }
            }
            let referenced: HashSet<String> = operations
                .iter()
                .filter(|a| a.target == main)
                .map(|a| grammar::kotlin_trim(&a.expression).to_string())
                .collect();
            let with_weeks: Vec<&String> = detail_groups
                .iter()
                .filter(|(_, values)| {
                    values.iter().any(|item| {
                        decode(&item.expression)
                            .map(|v| {
                                let rendered = text(&v);
                                let param = grammar::kotlin_trim(
                                    grammar::kotlin_trim_start(&rendered)
                                        .trim_start_matches(['；', ';']),
                                );
                                known_weeks(param, semester.weeks).is_some()
                            })
                            .unwrap_or(false)
                    })
                })
                .map(|(key, _)| key)
                .collect();
            let intersect: Vec<&String> = detail_groups
                .keys()
                .filter(|k| referenced.contains(*k))
                .collect();
            let detail: Option<String> = if intersect.len() == 1 {
                Some(intersect[0].clone())
            } else if with_weeks.len() == 1 {
                Some(with_weeks[0].clone())
            } else if detail_groups.len() == 1 {
                detail_groups.keys().next().cloned()
            } else {
                None
            };
            let mut pending = Pending::default();
            let mut active = false;
            let mut inherited = false;
            for item in &operations {
                let Some(value) = decode(&item.expression) else {
                    continue;
                };
                if detail.as_deref() == Some(item.target.as_str()) {
                    if !c::is_blank(&pending.name) {
                        if inherited {
                            pending.params.clear();
                            inherited = false;
                        }
                        let rendered = text(&value);
                        let param = grammar::kotlin_trim(
                            grammar::kotlin_trim_start(&rendered).trim_start_matches(['；', ';']),
                        );
                        pending.params.push(param.to_string());
                    }
                    continue;
                }
                if item.target != main {
                    continue;
                }
                if value.contains("blue_red_none") {
                    if active {
                        skipped += 1;
                    }
                    pending = Pending {
                        id: identifier(&value),
                        special: true,
                        ..Default::default()
                    };
                    active = true;
                    inherited = false;
                    let doc = Html::parse_fragment(&value);
                    let fonts = ch::select(&doc, "font[color=blue]");
                    pending.name = fonts.first().map(|f| ch::text(*f)).unwrap_or_default();
                    let detail_text = fonts
                        .get(1)
                        .map(|f| ch::text(*f))
                        .unwrap_or_default()
                        .replace('（', "(")
                        .replace('）', ")");
                    if !detail_text.contains('(') || !detail_text.ends_with(')') {
                        continue;
                    }
                    let (prefix, after) = detail_text
                        .split_once('(')
                        .unwrap_or(("", detail_text.as_str()));
                    let prefix = grammar::kotlin_trim(prefix);
                    let inner = &after[..after.len() - 1];
                    let mut rooms: Vec<String> = Vec::new();
                    for piece in inner.split(['；', ';']).map(grammar::kotlin_trim) {
                        if piece.contains('周') {
                            pending.weeks = piece.to_string();
                        } else if piece.starts_with("时间：") || piece.starts_with("时间:") {
                            pending.time = piece.chars().skip(3).collect();
                        } else if !piece.is_empty() {
                            rooms.push(piece.to_string());
                        }
                    }
                    pending.room = format!(
                        "{}{}",
                        rooms.join("；"),
                        if !prefix.is_empty() {
                            format!("({prefix})")
                        } else {
                            String::new()
                        }
                    );
                } else if value.contains("<a ") {
                    if active {
                        skipped += 1;
                    }
                    let id = identifier(&value);
                    match found.get(&id) {
                        Some(prev) => {
                            pending = prev.clone();
                            inherited = true;
                        }
                        None => {
                            pending = Pending {
                                id,
                                ..Default::default()
                            };
                            inherited = false;
                        }
                    }
                    active = true;
                } else if value.contains("<b>") {
                    let doc = Html::parse_fragment(&value);
                    pending.name = ch::select_first(&doc, "b")
                        .map(|b| ch::text(b))
                        .unwrap_or_default();
                } else if item.operator == "=" && c::is_blank(&value) {
                    if active {
                        skipped += 1;
                    }
                    pending = Pending::default();
                    active = false;
                }
            }
            if active {
                let big: i32 = sink.group(1).parse().expect("coordinate big digit");
                let day: i32 = sink.group(2).parse().expect("coordinate day digit");
                match emit(&pending, big, day, &metadata, &semester) {
                    None => skipped += 1,
                    Some(emitted) => {
                        result.extend(emitted);
                        if !c::is_blank(&pending.id) {
                            found.insert(pending.id.clone(), pending.clone());
                        }
                    }
                }
            }
        }
        // 尾窗(:105-117): 最后 sink 之后 main 缓冲的截断候选计数。
        let mains: HashSet<String> = sinks
            .iter()
            .map(|m| grammar::collapse_java_s(m.group(3)))
            .collect();
        let mut truncated = false;
        for item in assignments
            .iter()
            .filter(|a| a.start >= from && mains.contains(&a.target))
        {
            let Some(value) = decode(&item.expression) else {
                continue;
            };
            if value.contains("<a ") {
                if truncated {
                    skipped += 1;
                }
                truncated = true;
            } else if item.operator == "=" && c::is_blank(&value) {
                if truncated {
                    skipped += 1;
                }
                truncated = false;
            }
        }
        if truncated {
            skipped += 1;
        }
    }
    let mut distinct: Vec<Course> = Vec::new();
    for course in result {
        if !distinct.contains(&course) {
            distinct.push(course);
        }
    }
    (distinct, skipped)
}
