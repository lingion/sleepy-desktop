//! sleepy-v1 行式解析器, 对位安卓 SleepyNativeParser.kt(基线 b356e2349, 565 行)
//! 与 ScheduleParser.kt 的 native 分派段(:100-139)/marker 剥除(:182-197)/全角归一(:199-216)。
//!
//! 三态处置: 空=默认(不上报) · 形状合法但越界=钳制+上报 · 形状非法=整行丢弃+上报。
//! 上报双通道: dropped_lines(行级) + warnings(表级)。
//! groupId 分区: 非空 token 按分区; 空 token 按归一化课名; groupIdsAuthoritative=true(§3.4 契约一)。

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::LazyLock;

use chrono::{NaiveDate, NaiveTime};
use fancy_regex::Regex;

use super::native::{
    color_from_token, crc32, detect_version, fmt_time, parse_clock, parse_date, parse_day,
    parse_node_span, parse_week_spec, unescape, WeekSpec, AUTO_COLOR, ND_PRESET,
};
use super::{
    java_lines, kotlin_is_blank, kotlin_to_int, kotlin_to_long, kotlin_trim, today_monday, IntSet,
};
use crate::model::{encode_selected_weeks, Course};

/// P 区块解析产物(issue#40 §6): source_id = 导出时 period_tables.id(恢复共享关系的键)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedPeriodTable {
    pub source_id: i64,
    pub name: String,
    pub nodes_per_day: i32,
    pub time_json: String,
}

/// 解析结果里可能未声明的表级字段(对位 ScheduleParser.TableField)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TableField {
    Name,
    StartDate,
    MaxWeek,
}

/// 对位 ScheduleParser.ParseResult(ScheduleParser.kt:1451-1476)。
#[derive(Debug, Clone)]
pub struct ParseResult {
    pub table_name: String,
    pub start_date: String,
    pub courses: Vec<Course>,
    pub time_json: String,
    pub nodes_per_day: i32,
    pub dropped_lines: Vec<String>,
    pub warnings: Vec<String>,
    pub max_week: i32,
    pub group_ids_authoritative: bool,
    pub period_table: Option<ParsedPeriodTable>,
    pub import_source_json: String,
    pub combo_schedule_json: String,
    pub jw_school_source_json: String,
    /// 输入没写、由解析端填了占位值的字段; 新建课表照用占位值, 覆盖已有课表时沿用原值。
    pub undeclared: std::collections::BTreeSet<TableField>,
}

/// 解析失败态(安卓 IllegalArgumentException → Result.failure 的对位)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    /// 空内容(ScheduleParser.kt:102)
    Empty,
    /// v2+ 显式拒绝, 带升级话术(ScheduleParser.kt:122-123)
    FutureVersion(i32),
    /// 非 native 输入(core-3 只实现 native 命中路径; 其余分派归 core-4)
    NotNative,
    /// 内部错误(无 magic 调 native / 原文行索引越界)
    Internal(String),
    /// C 前缀行存在但全部被丢(§7.8 空表/全丢二分)
    AllCoursesDropped { count: usize, head: Vec<String> },
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Empty => write!(f, "空内容"),
            Self::FutureVersion(v) => {
                write!(f, "文件由新版 Sleepy 导出(v{v}),请升级 Sleepy 后导入")
            }
            Self::NotNative => write!(f, "非 sleepy-v1 原生格式"),
            Self::Internal(msg) => write!(f, "{msg}"),
            Self::AllCoursesDropped { count, head } => {
                write!(
                    f,
                    "未能解析任何课程（{count} 行没进去）：{}",
                    head.join(" / ")
                )
            }
        }
    }
}

impl std::error::Error for ParseError {}

/// 分派入口(native 命中路径, ScheduleParser.kt:100-125):
/// trim → 全角归一 + marker 剥除(trimmed) / 仅 marker 剥除(original) → detectVersion 分派。
/// v>1 显式拒绝; v==1 走 native 解析(sourceText=original 保真来源元数据与 crc 原文)。
pub fn parse(
    text: &str,
    default_table_id: i64,
    default_color: &str,
) -> Result<ParseResult, ParseError> {
    let raw = kotlin_trim(text);
    if raw.is_empty() {
        return Err(ParseError::Empty);
    }
    let trimmed = extract_marked_body(&normalize_full_width(raw));
    let original = extract_marked_body(raw);
    let version = detect_version(&trimmed);
    if version > 1 {
        return Err(ParseError::FutureVersion(version));
    }
    if version == 1 {
        return parse_native(&trimmed, default_table_id, default_color, &original);
    }
    Err(ParseError::NotNative)
}

/// 全角→半角归一(ScheduleParser.kt:199-216): 数字/字母/横线族/波浪线/全角空格。
pub(crate) fn normalize_full_width(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '０'..='９' => shift(c, '０', '0'),
            'ａ'..='ｚ' => shift(c, 'ａ', 'a'),
            'Ａ'..='Ｚ' => shift(c, 'Ａ', 'A'),
            '－' | '—' | '―' | '﹣' => '-',
            '～' => '~',
            '　' => ' ',
            other => other,
        })
        .collect()
}

fn shift(c: char, from_base: char, to_base: char) -> char {
    char::from_u32(to_base as u32 + (c as u32 - from_base as u32)).unwrap()
}

/// marker 剥除(ScheduleParser.kt:182-197): 2-4 个任意括号 + SLEEPY[-_ ]?(BEGIN|END), 大小写不敏感。
/// 双标识取中间; 单 BEGIN 取其后; 单 END 取其前; 都无原样。结果 trim。
/// Java \s 是 ASCII 口径, 用显式字符类而非 Unicode \s。
pub(crate) fn extract_marked_body(text: &str) -> String {
    const SP: &str = "[ \\t\\n\\x0B\\f\\r]";
    static BEGIN: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(&format!(
            "(?i)[<{{(]{{2,4}}{SP}*SLEEPY{SP}*[-_ ]?{SP}*begin{SP}*[>}})]{{2,4}}"
        ))
        .unwrap()
    });
    static END: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(&format!(
            "(?i)[<{{(]{{2,4}}{SP}*SLEEPY{SP}*[-_ ]?{SP}*end{SP}*[>}})]{{2,4}}"
        ))
        .unwrap()
    });
    let begin = BEGIN.find(text).ok().flatten();
    let end = END.find(text).ok().flatten();
    let body = match (begin, end) {
        (Some(b), Some(e)) if e.start() >= b.end() => &text[b.end()..e.start()],
        (Some(b), _) => &text[b.end()..],
        (None, Some(e)) => &text[..e.start()],
        _ => text,
    };
    kotlin_trim(body).to_string()
}

/// 反斜杠感知的竖线切分(SleepyNativeParser.kt:294-308): \| 不是分隔符。
/// 按 UTF-16 code unit 走, 转义对消费两单元(与 Kotlin char 索引一致)。
pub(crate) fn split_respecting_escape(body: &str) -> Vec<String> {
    let units: Vec<u16> = body.encode_utf16().collect();
    let mut cols: Vec<String> = Vec::new();
    let mut sb: Vec<u16> = Vec::new();
    let mut i = 0usize;
    while i < units.len() {
        let c = units[i];
        if c == '\\' as u16 && i + 1 < units.len() {
            sb.push(c);
            sb.push(units[i + 1]);
            i += 2;
        } else if c == '|' as u16 {
            cols.push(String::from_utf16_lossy(&sb));
            sb.clear();
            i += 1;
        } else {
            sb.push(c);
            i += 1;
        }
    }
    cols.push(String::from_utf16_lossy(&sb));
    cols
}

/// java.util.UUID.nameUUIDFromBytes: MD5 + version=3 + RFC4122 variant, 小写连字符串。
pub(crate) fn name_uuid_from_bytes(bytes: &[u8]) -> String {
    use md5::{Digest, Md5};
    let digest: [u8; 16] = Md5::digest(bytes).into();
    uuid::Builder::from_md5_bytes(digest)
        .into_uuid()
        .to_string()
}

fn is_magic_line(line: &str) -> bool {
    detect_version(line) >= 1
}

static CODE_FENCE_REGEX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^`{3,}\s*[^\s`|]*$").unwrap());

fn is_code_fence(line: &str) -> bool {
    CODE_FENCE_REGEX.is_match(line).unwrap_or(false)
}

/// Kotlin String.take(40) = UTF-16 code unit 截断(基线 :541)。增补字符跨界时
/// Kotlin 会留下孤立高位代理; Rust String 无法承载, 用 U+FFFD 替换该半个字符
/// (全仓唯一表达力分歧, 仅影响 droppedLines 展示文本, 不影响解析判定)。
/// 对照: unescape/split_respecting_escape 的「\+增补字符」畸形输入两半相邻无损重组,
/// 与 Kotlin 一致无分歧(修复轮1 FINDING 3 实测, 契约锁在 native_format_tests)。
fn shorten(line: &str) -> String {
    let units: Vec<u16> = line.encode_utf16().take(40).collect();
    String::from_utf16_lossy(&units)
}

fn drop_first_char(s: &str) -> &str {
    let mut it = s.chars();
    it.next();
    it.as_str()
}

fn first_char_upper(s: &str) -> String {
    s.chars()
        .next()
        .map(|c| c.to_uppercase().collect())
        .unwrap_or_default()
}

/// substringAfter('='): 首个 '=' 之后; 无 '=' 返回原串。
fn substring_after_eq(s: &str) -> &str {
    s.split_once('=').map(|(_, after)| after).unwrap_or(s)
}

fn unescape_col(col: Option<&String>) -> String {
    col.map(|c| unescape(kotlin_trim(c))).unwrap_or_default()
}

fn clamp_field(
    raw: Option<i32>,
    default: Option<i32>,
    lo: i32,
    hi: i32,
    label: &str,
    warnings: &mut Vec<String>,
) -> Option<i32> {
    let Some(raw) = raw else { return default };
    if raw < lo {
        warnings.push(format!("{label} {raw} 低于下限，已调整为 {lo}"));
        return Some(lo);
    }
    if raw > hi {
        warnings.push(format!("{label} {raw} 超过上限，已调整为 {hi}"));
        return Some(hi);
    }
    Some(raw)
}

/// 稀疏作息 JSON 序列化(只写声明过的节, 按节号升序; SleepyNativeParser.kt:249-254)。
fn nodes_to_json(map: &BTreeMap<i32, (NaiveTime, NaiveTime)>) -> String {
    if map.is_empty() {
        return String::new();
    }
    let items: Vec<String> = map
        .iter()
        .map(|(node, (s, e))| {
            format!(
                "{{\"node\":{node},\"start\":\"{}\",\"end\":\"{}\"}}",
                fmt_time(*s),
                fmt_time(*e)
            )
        })
        .collect();
    format!("[{}]", items.join(","))
}

/// Java LocalDate.parse(ISO_LOCAL_DATE) 严格语义: 4 位年(或带符号扩展年) + 两位月日。
/// chrono %Y-%m-%d 会收单位月日, 不能直接用; 先形状校验再 from_ymd_opt。
fn strict_iso_date(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let (year_part, rest) = if b.first() == Some(&b'+') || b.first() == Some(&b'-') {
        (&s[..1], &s[1..])
    } else {
        ("", s)
    };
    let rb = rest.as_bytes();
    // 无符号年恰 4 位; 带符号年 ≥4 位(ISO 扩展年)。月日各恰 2 位。
    let year_len = rb.len().checked_sub(6)?;
    if year_len < 4 || (year_part.is_empty() && year_len != 4) {
        return None;
    }
    if rb[year_len] != b'-' || rb[year_len + 3] != b'-' {
        return None;
    }
    let year_str = &rest[..year_len];
    let month_str = &rest[year_len + 1..year_len + 3];
    let day_str = &rest[year_len + 4..year_len + 6];
    if !year_str.bytes().all(|c| c.is_ascii_digit())
        || !month_str.bytes().all(|c| c.is_ascii_digit())
        || !day_str.bytes().all(|c| c.is_ascii_digit())
    {
        return None;
    }
    let mut year: i32 = year_str.parse().ok()?;
    if year_part == "-" {
        year = -year;
    }
    let month: u32 = month_str.parse().ok()?;
    let day: u32 = day_str.parse().ok()?;
    NaiveDate::from_ymd_opt(year, month, day).map(|d| d.format("%Y-%m-%d").to_string())
}

static CHK_REGEX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"chk=([a-z0-9]+):([0-9a-fA-F]{8})").unwrap());

/// 两遍解析: 先扫 T 行(表级), 再解析其余行(SleepyNativeParser.kt:21-281)。
fn parse_native(
    trimmed: &str,
    default_table_id: i64,
    default_color: &str,
    source_text: &str,
) -> Result<ParseResult, ParseError> {
    let lines: Vec<&str> = java_lines(trimmed)
        .into_iter()
        .map(|l| l.trim_end_matches('\r'))
        .collect();
    let original_lines: Vec<&str> = java_lines(source_text)
        .into_iter()
        .map(|l| l.trim_end_matches('\r'))
        .collect();
    let mut dropped: Vec<String> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();

    // ---- pass 1: T 行 ----
    let mut t_seen = false;
    let mut table_name = String::new();
    let mut start_date_str = String::new();
    let mut max_week_raw: Option<i32> = None;
    let mut nodes_per_day_raw: Option<i32> = None;
    let mut declared_count: Option<i32> = None;
    let mut import_source_json = String::new();
    let mut jw_school_source_json = String::new();
    let mut body_start = 0usize;
    let mut found_magic = false;

    for (idx, rawline) in lines.iter().enumerate() {
        let line = kotlin_trim(rawline);
        if line.is_empty() {
            continue;
        }
        if !found_magic {
            if is_magic_line(line) {
                found_magic = true;
                body_start = idx + 1;
            }
            continue;
        }
        let upper = line.to_uppercase();
        if !t_seen && upper.starts_with('T') && !upper.starts_with("ND") {
            t_seen = true;
            let cols = split_respecting_escape(drop_first_char(line));
            table_name = unescape_col(cols.first());
            start_date_str = cols
                .get(1)
                .map(|c| kotlin_trim(c).to_string())
                .unwrap_or_default();
            max_week_raw = cols.get(2).and_then(|c| kotlin_to_int(kotlin_trim(c)));
            nodes_per_day_raw = cols.get(3).and_then(|c| kotlin_to_int(kotlin_trim(c)));
            // 扩展键区: source/jw 用原文列(不做宽容课程文本归一, 基线 :59-78)
            let original_cols: Option<Vec<String>> = original_lines
                .get(idx)
                .map(|l| split_respecting_escape(drop_first_char(kotlin_trim(l))));
            for (column, kv) in cols.iter().enumerate().skip(4) {
                if let Some(eq) = kv.find('=') {
                    if eq > 0 {
                        let k = kotlin_trim(&kv[..eq]);
                        let v = kotlin_trim(&kv[eq + 1..]);
                        if k == "n" {
                            declared_count = kotlin_to_int(v);
                        }
                        if k == "source" {
                            let original_kv = original_cols
                                .as_ref()
                                .and_then(|c| c.get(column))
                                .map(String::as_str)
                                .unwrap_or(kv);
                            import_source_json =
                                unescape(kotlin_trim(substring_after_eq(original_kv)));
                        }
                        if k == "jw" {
                            let original_kv = original_cols
                                .as_ref()
                                .and_then(|c| c.get(column))
                                .map(String::as_str)
                                .unwrap_or(kv);
                            jw_school_source_json =
                                unescape(kotlin_trim(substring_after_eq(original_kv)));
                        }
                        // 未知键静默忽略(v2 契约)
                    }
                }
            }
        }
    }
    if !found_magic {
        return Err(ParseError::Internal(
            "内部错误: sleepy-v1 解析器被无 magic 文本调用".to_string(),
        ));
    }

    // ---- 表级默认与钳制(§3.5) ----
    let start_date: String = if start_date_str.is_empty() {
        today_monday().format("%Y-%m-%d").to_string()
    } else {
        match parse_date(&start_date_str) {
            Some(d) => d,
            None => {
                warnings.push(format!("开始日期「{start_date_str}」无法解析，已使用今天"));
                today_monday().format("%Y-%m-%d").to_string()
            }
        }
    };
    let max_week_clamped = clamp_field(max_week_raw, Some(20), 1, 60, "总周数", &mut warnings);
    let declared_nodes = clamp_field(nodes_per_day_raw, None, 1, 30, "每天节数", &mut warnings);

    // ---- pass 2: 正文行 ----
    let mut courses: Vec<Course> = Vec::new();
    let mut token_by_index: Vec<String> = Vec::new();
    let mut node_times: BTreeMap<i32, (NaiveTime, NaiveTime)> = BTreeMap::new();
    let mut nd_seen = false;
    let mut pd_seen = false;
    let mut period_headers: Vec<PeriodHeaderInfo> = Vec::new();
    let mut period_node_times: BTreeMap<i32, (NaiveTime, NaiveTime)> = BTreeMap::new();
    let mut seen_exact_lines: HashSet<String> = HashSet::new();
    let mut seen_course_lines = false;
    let mut second_table_header = false;
    let mut chk_line: Option<String> = None;

    for rawline in &lines[body_start..] {
        let line = kotlin_trim(rawline);
        if line.is_empty() {
            continue;
        }
        if is_code_fence(line) {
            continue;
        }
        if line.starts_with('#') {
            if is_magic_line(line) {
                dropped.push(shorten(line));
                second_table_header = true;
            }
            continue;
        }
        if is_magic_line(line) {
            dropped.push(shorten(line));
            second_table_header = true;
            continue;
        }
        if seen_exact_lines.contains(line) {
            dropped.push(shorten(line));
            continue;
        }
        match first_char_upper(line).as_str() {
            "T" => {
                if t_seen {
                    continue;
                }
                dropped.push(shorten(line));
            }
            "Z" => {
                chk_line = Some(line.to_string());
            }
            "N" => {
                let second = line.chars().nth(1);
                if matches!(second, Some('d') | Some('D')) {
                    nd_seen = true;
                } else {
                    seen_exact_lines.insert(line.to_string());
                    parse_node_line(line, &mut node_times, &mut dropped);
                }
            }
            "P" => {
                let chars: Vec<char> = line.chars().collect();
                if chars.len() >= 2 && (chars[1] == 'd' || chars[1] == 'D') {
                    pd_seen = true;
                } else if chars.len() >= 3
                    && (chars[1] == 'n' || chars[1] == 'N')
                    && chars[2] != '|'
                    && chars[2] != '\\'
                {
                    let body: String = chars[2..].iter().collect();
                    parse_period_node_line(&body, &mut period_node_times, &mut dropped);
                } else if line.contains('|') {
                    parse_period_header(line, &mut period_headers, &mut dropped, &mut warnings);
                } else {
                    dropped.push(shorten(line));
                }
            }
            "C" => {
                seen_course_lines = true;
                seen_exact_lines.insert(line.to_string());
                parse_course_line(
                    line,
                    default_table_id,
                    default_color,
                    &mut courses,
                    &mut token_by_index,
                    &mut dropped,
                    &mut warnings,
                );
            }
            _ => {
                dropped.push(shorten(line));
            }
        }
    }

    // Nd 展开(§5: 冻结 12 节常量; 已有节号优先, 基线 :177-185)
    if nd_seen {
        for (i, preset) in ND_PRESET.iter().enumerate() {
            let node = i as i32 + 1;
            node_times.entry(node).or_insert(*preset);
        }
    }

    // Pd 展开(同 ND_PRESET) + periodTable 组装(issue#40, 基线 :187-205)
    if pd_seen && !period_headers.is_empty() {
        for (i, preset) in ND_PRESET.iter().enumerate() {
            let node = i as i32 + 1;
            period_node_times.entry(node).or_insert(*preset);
        }
    }
    let period_table = period_headers.first().and_then(|h| {
        if period_node_times.is_empty() {
            None
        } else {
            Some(ParsedPeriodTable {
                source_id: h.source_id,
                name: h.name.clone(),
                nodes_per_day: h.nodes_per_day,
                time_json: nodes_to_json(&period_node_times),
            })
        }
    });

    // chk 校验(§6.3-Q: 警告不硬拒, 基线 :207-228)
    if let Some(chk) = &chk_line {
        if let Ok(Some(caps)) = CHK_REGEX.captures(chk) {
            let algo = caps.get(1).unwrap().as_str();
            if algo == "crc32" {
                if let Some(z_idx) = lines.iter().position(|l| kotlin_trim(l) == chk.as_str()) {
                    if z_idx > body_start - 1 {
                        let Some(original_prefix) = original_lines.get(..z_idx) else {
                            return Err(ParseError::Internal(
                                "内部错误: 原文行数少于归一文本(chk 定位越界)".to_string(),
                            ));
                        };
                        let body_to_chk = original_prefix.join("\n");
                        let actual = crc32(body_to_chk.as_bytes());
                        if !actual.eq_ignore_ascii_case(caps.get(2).unwrap().as_str()) {
                            warnings.push("完整性校验不符，文件可能被截断或修改".to_string());
                        }
                    }
                }
            } else {
                warnings.push(format!("未知校验算法 {algo}，已跳过校验"));
            }
        }
    }

    // n= 计数核对(§8.3: 警告不硬拒)
    if let Some(declared) = declared_count {
        if declared != courses.len() as i32 {
            warnings.push(format!(
                "课程行计数 n={declared} 与实际 {} 不符，文件可能被截断",
                courses.len()
            ));
        }
    }
    if second_table_header {
        warnings.push("检测到第 2 张表头，其课程已并入当前表".to_string());
    }

    // nodesPerDay = max(声明, 课程到达)(§5 优先级, 基线 :238-247)
    let course_reach = courses
        .iter()
        .map(|c| c.start_node + c.step - 1)
        .max()
        .unwrap_or(0);
    let mut nodes_per_day =
        declared_nodes.unwrap_or_else(|| 12.max(node_times.keys().max().copied().unwrap_or(0)));
    if declared_nodes.is_none() && node_times.is_empty() && !courses.is_empty() {
        nodes_per_day = 12.max(course_reach);
    }
    if course_reach > nodes_per_day {
        nodes_per_day = course_reach;
        warnings.push(format!(
            "课程到达第 {course_reach} 节，超过声明的每天节数，已自动扩展"
        ));
    }

    let time_json = nodes_to_json(&node_times);

    // ---- groupId 分区(§3.4, 基线 :543-564) ----
    assign_final_group_ids(&mut courses, &token_by_index, &table_name);

    // ---- 空表/全丢二分(§7.8) ----
    if seen_course_lines && courses.is_empty() {
        return Err(ParseError::AllCoursesDropped {
            count: dropped.len(),
            head: dropped.iter().take(3).cloned().collect(),
        });
    }

    let mut undeclared = std::collections::BTreeSet::new();
    if kotlin_is_blank(&table_name) {
        undeclared.insert(TableField::Name);
    }
    if parse_date(&start_date_str).is_none() {
        undeclared.insert(TableField::StartDate);
    }
    if max_week_raw.is_none() {
        undeclared.insert(TableField::MaxWeek);
    }

    Ok(ParseResult {
        table_name: if kotlin_is_blank(&table_name) {
            String::new()
        } else {
            table_name
        },
        start_date,
        courses,
        time_json,
        nodes_per_day,
        dropped_lines: dropped,
        warnings,
        max_week: max_week_clamped.unwrap_or(20),
        group_ids_authoritative: true,
        period_table,
        import_source_json,
        combo_schedule_json: String::new(),
        jw_school_source_json,
        undeclared,
    })
}

// ---- N 行 (§5, 基线 :324-344) ----

fn parse_node_line(
    line: &str,
    node_times: &mut BTreeMap<i32, (NaiveTime, NaiveTime)>,
    dropped: &mut Vec<String>,
) {
    let cols = split_respecting_escape(drop_first_char(line));
    let node_no = cols.first().and_then(|c| kotlin_to_int(kotlin_trim(c)));
    let start = cols.get(1).and_then(|c| parse_clock(c));
    let end = cols.get(2).and_then(|c| parse_clock(c));
    let ok = matches!((node_no, start, end), (Some(n), Some(s), Some(e)) if n > 0 && s < e);
    if !ok {
        dropped.push(shorten(line));
        return;
    }
    let node_no = node_no.unwrap();
    if node_times.contains_key(&node_no) {
        dropped.push(shorten(line)); // 重复节号: 首行生效
        return;
    }
    node_times.insert(node_no, (start.unwrap(), end.unwrap()));
}

// ---- P 区块 (issue#40 §6, 基线 :346-397) ----

struct PeriodHeaderInfo {
    name: String,
    source_id: i64,
    nodes_per_day: i32,
}

fn parse_period_header(
    line: &str,
    into: &mut Vec<PeriodHeaderInfo>,
    dropped: &mut Vec<String>,
    warnings: &mut Vec<String>,
) {
    if !into.is_empty() {
        dropped.push(shorten(line));
        return;
    }
    let cols = split_respecting_escape(drop_first_char(line));
    let name = unescape(kotlin_trim(cols.first().map(String::as_str).unwrap_or("")));
    let id = cols.get(1).and_then(|c| kotlin_to_long(kotlin_trim(c)));
    let npd = cols.get(2).and_then(|c| kotlin_to_int(kotlin_trim(c)));
    if name.is_empty() || id.is_none() || id.unwrap() < 1 {
        dropped.push(shorten(line));
        warnings.push("时间节次表区块无法解析，已退回课程表内作息".to_string());
        return;
    }
    into.push(PeriodHeaderInfo {
        name,
        source_id: id.unwrap(),
        nodes_per_day: npd.unwrap_or(12),
    });
}

fn parse_period_node_line(
    body: &str,
    node_times: &mut BTreeMap<i32, (NaiveTime, NaiveTime)>,
    dropped: &mut Vec<String>,
) {
    let cols = split_respecting_escape(body);
    let node_no = cols.first().and_then(|c| kotlin_to_int(kotlin_trim(c)));
    let start = cols.get(1).and_then(|c| parse_clock(c));
    let end = cols.get(2).and_then(|c| parse_clock(c));
    let ok = matches!((node_no, start, end), (Some(n), Some(s), Some(e)) if n > 0 && s < e);
    if !ok {
        dropped.push(shorten(&format!("Pn{body}")));
        return;
    }
    let node_no = node_no.unwrap();
    if node_times.contains_key(&node_no) {
        dropped.push(shorten(&format!("Pn{body}")));
        return;
    }
    node_times.insert(node_no, (start.unwrap(), end.unwrap()));
}

// ---- C 行 (§3.1, 恒 10 列 + issue#26 可选第 11 列别名 + 第 12 列 fixedDate, 基线 :401-531) ----

fn parse_course_line(
    line: &str,
    default_table_id: i64,
    default_color: &str,
    courses: &mut Vec<Course>,
    token_by_index: &mut Vec<String>,
    dropped: &mut Vec<String>,
    warnings: &mut Vec<String>,
) {
    let body = drop_first_char(line);
    let mut cols = split_respecting_escape(body);
    // 全角｜次级分隔符: 半角列数 < 10 且重切恰补齐到 10/11 时采纳(§7.6, 基线 :410-415)
    if cols.len() < 10 && cols.iter().all(|c| !c.contains('|')) {
        let alt = split_respecting_escape(&body.replace('｜', "|"));
        if alt.len() == 10 || alt.len() == 11 {
            cols = alt;
        }
    }

    let col = |i: usize| -> String {
        cols.get(i)
            .map(|c| kotlin_trim(c).to_string())
            .unwrap_or_default()
    };
    let text = |i: usize| -> String { unescape(&col(i)) };
    let mark_clamped = |dropped: &mut Vec<String>| dropped.push(shorten(line));

    let name = text(0);
    if name.is_empty() {
        dropped.push(shorten(line));
        return;
    }
    if name.contains('\u{FFFD}') {
        dropped.push(shorten(line)); // GBK 乱码 → 响亮丢弃(§7.7)
        return;
    }

    // day(2列)
    let day_raw = col(1);
    let day_parsed = parse_day(&day_raw);
    let day = if day_raw.is_empty() {
        1
    } else {
        match day_parsed {
            None => {
                dropped.push(shorten(line));
                return;
            }
            Some(d) if !(1..=7).contains(&d) => {
                mark_clamped(dropped);
                d.clamp(1, 7)
            }
            Some(d) => d,
        }
    };

    // nodeSpan(3列)
    let span_raw = col(2);
    let (mut node_start, mut node_end) = if span_raw.is_empty() {
        (1, 1)
    } else {
        match parse_node_span(&span_raw) {
            Some(span) => span,
            None => {
                dropped.push(shorten(line));
                return;
            }
        }
    };
    if node_end < node_start {
        std::mem::swap(&mut node_start, &mut node_end);
        mark_clamped(dropped);
    }
    if node_start < 1 {
        node_start = 1;
        mark_clamped(dropped);
    }
    let step = node_end - node_start + 1;

    // weekSpec(4列)
    let week_raw = col(3);
    let week_parsed: WeekSpec = if week_raw.is_empty() {
        WeekSpec {
            start: 1,
            end: 16,
            week_type: 3,
            selected: None,
        }
    } else {
        match parse_week_spec(&week_raw) {
            Some(w) => w,
            None => {
                dropped.push(shorten(line));
                return;
            }
        }
    };
    let (mut w_start, mut w_end) = (week_parsed.start, week_parsed.end);
    if w_end < w_start {
        std::mem::swap(&mut w_start, &mut w_end);
        mark_clamped(dropped);
    }
    if w_start < 1 {
        w_start = 1;
        mark_clamped(dropped);
    }
    if w_end > 300 {
        w_end = 300;
        mark_clamped(dropped);
    }

    // teacher(5) room(6) — 自由文本无非法态
    let teacher = text(4);
    let room = text(5);

    // color(7)
    let color_raw = col(6);
    let color = if color_raw.is_empty() || color_raw == "0" {
        if kotlin_is_blank(default_color) {
            AUTO_COLOR.to_string()
        } else {
            default_color.to_string()
        }
    } else {
        let c = color_from_token(&color_raw);
        if kotlin_to_int(&color_raw).is_some_and(|v| v > 9) {
            mark_clamped(dropped);
        }
        c
    };

    // note(8)
    let note = text(7);

    // timeSpan(9)
    let time_raw = col(8);
    let mut own_time = false;
    let mut start_time = String::new();
    let mut end_time = String::new();
    if !time_raw.is_empty() {
        let parts: Vec<&str> = time_raw.split(['-', '～', '~']).collect();
        if parts.len() == 2 {
            let st = parse_clock(parts[0]);
            let et = parse_clock(parts[1]);
            if let (Some(st), Some(et)) = (st, et) {
                if st < et {
                    own_time = true;
                    start_time = fmt_time(st);
                    end_time = fmt_time(et);
                } else {
                    mark_clamped(dropped);
                }
            } else {
                mark_clamped(dropped);
            }
        } else {
            mark_clamped(dropped);
        }
    }

    // group(10)
    let token = text(9);

    // issue#26: 可选第 11 列别名; 第 12 列 fixedDate 严格 ISO(基线 :498-503)
    let alias = if cols.len() >= 11 {
        text(10)
    } else {
        String::new()
    };
    let fixed_date = if cols.len() >= 12 && !kotlin_is_blank(&text(11)) {
        let parsed = strict_iso_date(&text(11));
        if parsed.is_none() {
            mark_clamped(dropped);
        }
        parsed
    } else {
        None
    };

    if day_raw.is_empty() && span_raw.is_empty() {
        warnings.push(format!(
            "课程「{name}」没有写星期和节次，已放到周一第 1 节，请核对"
        ));
    } else if day_raw.is_empty() {
        warnings.push(format!("课程「{name}」没有写星期，已放到周一，请核对"));
    } else if span_raw.is_empty() {
        warnings.push(format!("课程「{name}」没有写节次，已放到第 1 节，请核对"));
    }

    let selected_vec: Vec<i32> = week_parsed
        .selected
        .map(|s: IntSet| s.into_iter().collect())
        .unwrap_or_default();
    courses.push(Course {
        id: 0,
        group_id: String::new(),
        table_id: default_table_id,
        course_name: name,
        alias,
        fixed_date,
        teacher,
        room,
        note,
        day,
        start_node: node_start,
        step,
        start_week: w_start,
        end_week: w_end,
        week_type: week_parsed.week_type,
        selected_weeks: encode_selected_weeks(&selected_vec),
        color,
        own_time,
        start_time,
        end_time,
        ..Course::default()
    });
    token_by_index.push(token);
}

/// §3.4: 非空 token 按分区; 空 token 按归一化课名(trim + ASCII 空白折叠 + lowercase); 确定性 UUID。
fn assign_final_group_ids(courses: &mut [Course], token_by_index: &[String], table_name: &str) {
    let mut token_groups: HashMap<String, String> = HashMap::new();
    let mut name_groups: HashMap<String, String> = HashMap::new();
    for (idx, c) in courses.iter_mut().enumerate() {
        let token = token_by_index.get(idx).map(String::as_str).unwrap_or("");
        let gid = if !token.is_empty() {
            token_groups
                .entry(token.to_string())
                .or_insert_with(|| name_uuid_from_bytes(format!("{table_name}|{token}").as_bytes()))
                .clone()
        } else {
            let key = normalize_name_key(&c.course_name);
            name_groups
                .entry(key.clone())
                .or_insert_with(|| name_uuid_from_bytes(format!("{table_name}|{key}").as_bytes()))
                .clone()
        };
        c.group_id = gid;
    }
}

/// Regex("\\s+").replace(" ") 的 Java ASCII \s 口径 + Kotlin trim/lowercase。
fn normalize_name_key(name: &str) -> String {
    let t = kotlin_trim(name);
    let mut out = String::with_capacity(t.len());
    let mut in_ws = false;
    for c in t.chars() {
        if matches!(c, ' ' | '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r') {
            if !in_ws {
                out.push(' ');
            }
            in_ws = true;
        } else {
            out.push(c);
            in_ws = false;
        }
    }
    out.to_lowercase()
}
