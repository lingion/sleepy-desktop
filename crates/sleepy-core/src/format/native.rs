//! sleepy-v1 纯函数层, 对位安卓 SleepyNativeFormat.kt(基线 b356e2349, 313 行)。
//! magic 识别(:23-43) / 转义(:48-87) / 调色板(:91-137) / lenient 基元(:142-216) /
//! 周次导出(:221-243) / 星期(:249-265) / Nd 预设(:270-304) / crc32(:308-312)。

use std::collections::HashMap;
use std::sync::LazyLock;

use chrono::{NaiveDate, NaiveTime};
use fancy_regex::Regex;

use super::{kotlin_is_blank, kotlin_to_int, kotlin_trim, monday_of, IntSet};
use crate::time_table::parse_nodes;

// ---- magic 识别 (§6.1, 基线 :16-43) ----

/// magic 必须位于前 32 个非空行之一(微信长转发头, 基线 :29)。
const MAGIC_WINDOW: usize = 32;

/// 识别 sleepy-v* 家族。返回版本号(1=本格式), 未命中 -1。作用于归一后的 trimmed 文本。
/// 模式真源(基线 :24): `^[>\s]{0,4}[#＃]{1,2}\s*sleepy[\s\-_－]*v(\d+)`, IGNORE_CASE, find。
/// Java Regex `\s`/`\d` 是 ASCII 口径(无 UNICODE_CHARACTER_CLASS), 手写扫描逐字符对齐,
/// 不用 Unicode 口径的 regex 引擎替代。
pub fn detect_version(trimmed: &str) -> i32 {
    let mut seen = 0usize;
    for line in super::java_lines(trimmed) {
        if kotlin_is_blank(line) {
            continue;
        }
        seen += 1;
        if seen > MAGIC_WINDOW {
            return -1;
        }
        let t = kotlin_trim(line).trim_end_matches('\r');
        if let Some(v) = scan_magic(t) {
            return v;
        }
    }
    -1
}

/// MAGIC_REGEX.find + groupValues[1].toIntOrNull() ?: -1(基线 :39-40)。
/// 版本号溢出 Int 时安卓 toIntOrNull 失败 → 返回 -1(不回退继续扫行)。
fn scan_magic(t: &str) -> Option<i32> {
    let chars: Vec<char> = t.chars().collect();
    let n = chars.len();
    let mut i = 0usize;
    // ^[>\s]{0,4}: 贪婪至多 4 个 '>'/ASCII 空白
    let mut prefix = 0usize;
    while prefix < 4 && i < n && (chars[i] == '>' || is_ascii_regex_space(chars[i])) {
        i += 1;
        prefix += 1;
    }
    // [#＃]{1,2}: 贪婪
    let mut hashes = 0usize;
    while hashes < 2 && i < n && (chars[i] == '#' || chars[i] == '＃') {
        i += 1;
        hashes += 1;
    }
    if hashes == 0 {
        return None;
    }
    // \s*: 贪婪
    while i < n && is_ascii_regex_space(chars[i]) {
        i += 1;
    }
    // sleepy, IGNORE_CASE
    for expect in ['s', 'l', 'e', 'e', 'p', 'y'] {
        if i >= n || !chars[i].to_ascii_lowercase().eq(&expect) {
            return None;
        }
        i += 1;
    }
    // [\s\-_－]*: 贪婪
    while i < n
        && (is_ascii_regex_space(chars[i])
            || chars[i] == '-'
            || chars[i] == '_'
            || chars[i] == '－')
    {
        i += 1;
    }
    if i >= n || !chars[i].eq_ignore_ascii_case(&'v') {
        return None;
    }
    i += 1;
    // (\d+): ASCII 数字, 贪婪
    let digits_start = i;
    while i < n && chars[i].is_ascii_digit() {
        i += 1;
    }
    if i == digits_start {
        return None;
    }
    let digits: String = chars[digits_start..i].iter().collect();
    Some(kotlin_to_int(&digits).unwrap_or(-1))
}

fn is_ascii_regex_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r')
}

// ---- 转义 (§3.3, 基线 :48-87) ----

/// 导出端转义 8 字符: \ | " \n \t < { (
pub fn escape(s: &str) -> String {
    const RESERVED: [char; 8] = ['\\', '|', '"', '\n', '\t', '<', '{', '('];
    if !s.chars().any(|c| RESERVED.contains(&c)) {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len() + 8);
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '|' => out.push_str("\\|"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '<' | '{' | '(' => {
                out.push('\\');
                out.push(c);
            }
            other => out.push(other),
        }
    }
    out
}

/// 导入端: \n→换行 \t→制表; 其余 \x → 字面 x; 尾部孤立 \ → 字面 \。
/// 按 UTF-16 code unit 走(基线 Kotlin 按 char 索引): BMP 内两字符转义对语义一致。
/// 畸形输入「\ + 增补平面字符」(基线 :72-79): Kotlin 消费反斜杠+高位代理后,
/// 低位代理在下轮原样追加, 两半在 StringBuilder 里相邻重组回完整字符;
/// 本实现 out 里两半同样相邻, from_utf16_lossy 对合法代理对无损重组 → 与 Kotlin 逐字节一致,
/// 不产生 U+FFFD(契约测试锁定; 审查修复轮1 FINDING 3 的「两个 U+FFFD」假设经实测不成立)。
/// 孤立代理只有在输入本身含未配对代理时才可能出现, 而 Rust &str 与文件解码器都不产生该输入。
pub fn unescape(s: &str) -> String {
    if !s.contains('\\') {
        return s.to_string();
    }
    let units: Vec<u16> = s.encode_utf16().collect();
    let mut out: Vec<u16> = Vec::with_capacity(units.len());
    let mut i = 0usize;
    while i < units.len() {
        let c = units[i];
        if c == '\\' as u16 && i + 1 < units.len() {
            match units[i + 1] {
                x if x == 'n' as u16 => out.push('\n' as u16),
                x if x == 't' as u16 => out.push('\t' as u16),
                x => out.push(x),
            }
            i += 2;
        } else {
            out.push(c);
            i += 1;
        }
    }
    String::from_utf16_lossy(&out)
}

// ---- 调色板 (§3.2, 基线 :91-137) ----

pub const AUTO_COLOR: &str = "#FF6750A4";

/// 9 色冻结表, 8 位规范形(基线 :93-97)。
pub static PALETTE: LazyLock<HashMap<i32, &'static str>> = LazyLock::new(|| {
    HashMap::from([
        (1, "#FFEADDFF"),
        (2, "#FFFFD8E4"),
        (3, "#FFFFDCC4"),
        (4, "#FFFFF2B8"),
        (5, "#FFD4F7C5"),
        (6, "#FFC5F2E3"),
        (7, "#FFC9E8FF"),
        (8, "#FFCDD7FF"),
        (9, "#FFF2C4DE"),
    ])
});

static PALETTE_BY_VALUE: LazyLock<HashMap<String, i32>> = LazyLock::new(|| {
    PALETTE
        .iter()
        .map(|(k, v)| (v.to_ascii_uppercase(), *k))
        .collect()
});

/// 导出: 课程色 → token。自动色哨兵→空; 调色板命中→索引; FF alpha 其他→#RRGGBB;
/// 非 FF→#AARRGGBB; 垃圾→空(基线 :103-108)。
pub fn color_to_token(color: &str) -> String {
    let Some(norm) = normalize_color(color) else {
        return String::new();
    };
    if norm == AUTO_COLOR.to_ascii_uppercase() {
        return String::new();
    }
    if let Some(idx) = PALETTE_BY_VALUE.get(&norm) {
        return idx.to_string();
    }
    if let Some(rest) = norm.strip_prefix("#FF") {
        format!("#{rest}")
    } else {
        norm
    }
}

/// 导入: token → 课程色。索引→规范形; #6 位→补 FF; #9 位→原样; 空/非法→自动色(基线 :111-124)。
pub fn color_from_token(token: &str) -> String {
    let t = kotlin_trim(token);
    if t.is_empty() {
        return AUTO_COLOR.to_string();
    }
    if let Some(idx) = kotlin_to_int(t) {
        return PALETTE.get(&idx).unwrap_or(&AUTO_COLOR).to_string();
    }
    if let Some(hex) = t.strip_prefix('#') {
        let hex = hex.to_uppercase();
        // Kotlin uppercase() 是 Unicode 口径(全角字母也转大写), length 是 UTF-16 code unit 数
        return match hex.encode_utf16().count() {
            6 => format!("#FF{hex}"),
            8 if hex
                .chars()
                .all(|c| java_is_digit(c) || ('A'..='F').contains(&c)) =>
            {
                format!("#{hex}")
            }
            _ => AUTO_COLOR.to_string(),
        };
    }
    AUTO_COLOR.to_string()
}

/// Java Character.isDigit(int codePoint) = Unicode Nd 类别(十进制数字), 含全角/阿拉伯-印度数字等。
/// Rust char::to_digit(10) 只认 ASCII, 不能替代; 用 general_category=Nd 正则判定(表随 unicode 版本)。
fn java_is_digit(c: char) -> bool {
    static ND: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\p{Nd}$").unwrap());
    let mut buf = [0u8; 4];
    ND.is_match(c.encode_utf8(&mut buf)).unwrap_or(false)
}

/// 归一为 8 位 #AARRGGBB 大写; 非法 → None(基线 :127-137)。
/// hex 校验用 Java isDigit(Unicode Nd)口径: 全角数字色串在安卓可命中调色板/字面量,
/// 不能收紧成 ASCII(与 colorFromToken :119 同口径)。
fn normalize_color(color: &str) -> Option<String> {
    let t = kotlin_trim(color).to_uppercase();
    let hex = t.strip_prefix('#')?;
    if hex
        .chars()
        .any(|c| !(java_is_digit(c) || ('A'..='F').contains(&c)))
    {
        return None;
    }
    match hex.encode_utf16().count() {
        6 => Some(format!("#FF{hex}")),
        8 => Some(format!("#{hex}")),
        _ => None,
    }
}

// ---- lenient 基元解析 (§2 文法, §7 容错, 基线 :142-216) ----

/// `H:mm` / `HH:mm` / 全角冒号 → NaiveTime; 越界/非法 → None(LocalTime.of 语义, 基线 :142-148)。
pub fn parse_clock(s: &str) -> Option<NaiveTime> {
    let t = kotlin_trim(s).replace('：', ":");
    let (h, m) = t.split_once(':')?;
    if !(1..=2).contains(&h.len()) || m.len() != 2 {
        return None;
    }
    if !h.bytes().all(|b| b.is_ascii_digit()) || !m.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let h: u32 = kotlin_to_int(h)? as u32;
    let m: u32 = kotlin_to_int(m)? as u32;
    NaiveTime::from_hms_opt(h, m, 0)
}

/// `YYYY-MM-DD`(/ . 或紧凑) → 归一到所在周一的 `YYYY-MM-DD`; 非法 → None(基线 :151-158)。
/// 三个分隔符独立可选(正则 `[-/.]?` × 2), 混合分隔符也命中。
pub fn parse_date(s: &str) -> Option<String> {
    let t = kotlin_trim(s);
    let chars: Vec<char> = t.chars().collect();
    if chars.len() < 6 {
        return None;
    }
    let year: String = chars[..4].iter().collect();
    if !year.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let mut i = 4usize;
    if i < chars.len() && matches!(chars[i], '-' | '/' | '.') {
        i += 1;
    }
    let m_start = i;
    while i < chars.len() && i - m_start < 2 && chars[i].is_ascii_digit() {
        i += 1;
    }
    if i == m_start {
        return None;
    }
    let month: String = chars[m_start..i].iter().collect();
    if i < chars.len() && matches!(chars[i], '-' | '/' | '.') {
        i += 1;
    }
    let d_start = i;
    while i < chars.len() && i - d_start < 2 && chars[i].is_ascii_digit() {
        i += 1;
    }
    if i == d_start || i != chars.len() {
        return None;
    }
    let day: String = chars[d_start..i].iter().collect();
    let date = NaiveDate::from_ymd_opt(
        kotlin_to_int(&year)?,
        kotlin_to_int(&month)? as u32,
        kotlin_to_int(&day)? as u32,
    )?;
    Some(monday_of(date).format("%Y-%m-%d").to_string())
}

/// `S` / `S-E` → (startNode, endNode); 形状非法 → None; 反写区间原样返回(基线 :161-174)。
pub fn parse_node_span(s: &str) -> Option<(i32, i32)> {
    let t = kotlin_trim(s);
    if t.is_empty() {
        return None;
    }
    let parts: Vec<&str> = t.split(['-', '–']).collect();
    match parts.len() {
        1 => kotlin_to_int(parts[0]).map(|v| (v, v)),
        2 => Some((kotlin_to_int(parts[0])?, kotlin_to_int(parts[1])?)),
        _ => None,
    }
}

/// 周次五形态 + 容忍后缀; selected = type3 显式周集(基线 WeekSpec :177)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeekSpec {
    pub start: i32,
    pub end: i32,
    pub week_type: i32,
    pub selected: Option<IntSet>,
}

/// 逗号分隔的单周/区间 → 升序去重周号(钳 1..300, 反写区间取 min/max);
/// 任一部件形状非法 → None; 无有效周 → None(基线 :180-189)。
fn explicit_week_list(body: &str) -> Option<Vec<i32>> {
    let mut weeks = IntSet::new();
    for part in body.split([',', '，', '、']) {
        let ends: Vec<i32> = part
            .split('-')
            .map(kotlin_to_int)
            .collect::<Option<Vec<_>>>()?;
        let lo = (*ends.first().unwrap()).min(*ends.last().unwrap());
        let hi = (*ends.first().unwrap()).max(*ends.last().unwrap());
        for w in lo.max(1)..=hi.min(300) {
            weeks.insert(w);
        }
    }
    if weeks.is_empty() {
        None
    } else {
        Some(weeks.into_iter().collect())
    }
}

static EXPLICIT_WEEK_REGEX: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^([0-9]+(?:-[0-9]+)?(?:[,，、][0-9]+(?:-[0-9]+)?)+)定$").unwrap()
});

static WEEK_SHAPE_REGEX: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(\d+)(?:([-~–—〜至])(\d+))?(单|單|双|雙|定|散|奇|偶|o|odd|e|even)?$").unwrap()
});

/// 周次五形态 + 容忍后缀 → WeekSpec; 形状非法 → None。反写区间(E<S)交调用方钳制(基线 :191-216)。
pub fn parse_week_spec(s: &str) -> Option<WeekSpec> {
    let t = kotlin_trim(s);
    if t.is_empty() {
        return None;
    }
    // 显式周集合 (type 3): "3,5,7-9定" 逗号分隔单周/区间, 末尾必须「定」
    if let Ok(Some(caps)) = EXPLICIT_WEEK_REGEX.captures(t) {
        let weeks = explicit_week_list(caps.get(1)?.as_str())?;
        return Some(WeekSpec {
            start: *weeks.first().unwrap(),
            end: *weeks.last().unwrap(),
            week_type: 3,
            selected: Some(weeks.into_iter().collect()),
        });
    }
    let caps = WEEK_SHAPE_REGEX.captures(t).ok().flatten()?;
    let start = kotlin_to_int(caps.get(1)?.as_str())?;
    let end = match caps.get(3) {
        Some(g) => kotlin_to_int(g.as_str())?,
        None => start,
    };
    // 未参与组按 None 判(基线 :204-206 注释): 裸单数字=只上这周; 区间无后缀=每周
    let week_type = match caps.get(4) {
        None => {
            if caps.get(3).is_none() {
                3
            } else {
                0
            }
        }
        Some(g) => match g.as_str() {
            "单" | "單" | "奇" | "o" | "odd" => 1,
            "双" | "雙" | "偶" | "e" | "even" => 2,
            "定" | "散" => 3,
            _ => return None,
        },
    };
    Some(WeekSpec {
        start,
        end,
        week_type,
        selected: None,
    })
}

// ---- 周次导出 (§4 规范形, 基线 :221-243) ----

/// (S,E,type) → 规范形 token。type 0 恒带横线(8-8); type 3 恒带后缀(单值写 S定)。
/// 显式周集: 连续段压缩成区间+逗号+「定」; parts.size==1 时走原样逗号列举(基线 :235 分支逐字复刻)。
pub fn week_spec_to_token(
    start_week: i32,
    end_week: i32,
    week_type: i32,
    selected: Option<IntSet>,
) -> String {
    let range = format!("{start_week}-{end_week}");
    if week_type == 3 {
        if let Some(selected) = selected.filter(|s| !s.is_empty()) {
            let sorted: Vec<i32> = selected.into_iter().collect();
            if sorted.len() == 1 {
                return format!("{}定", sorted[0]);
            }
            let mut parts: Vec<String> = Vec::new();
            let mut i = 0usize;
            while i < sorted.len() {
                let mut j = i;
                while j + 1 < sorted.len() && sorted[j + 1] == sorted[j] + 1 {
                    j += 1;
                }
                parts.push(if i == j {
                    format!("{}", sorted[i])
                } else {
                    format!("{}-{}", sorted[i], sorted[j])
                });
                i = j + 1;
            }
            let body = if parts.len() == 1 {
                sorted
                    .iter()
                    .map(i32::to_string)
                    .collect::<Vec<_>>()
                    .join(",")
            } else {
                parts.join(",")
            };
            return format!("{body}定");
        }
    }
    match week_type {
        1 => format!("{range}单"),
        2 => format!("{range}双"),
        3 => {
            if start_week == end_week {
                format!("{start_week}定")
            } else {
                format!("{range}定")
            }
        }
        _ => range,
    }
}

// ---- 星期 (§3.1 day 列, 基线 :249-265) ----

/// `1..7` / `周X` / `星期X` / `礼拜X` / 裸`三`; 非法形状 → None。越界单数字(0/8/9)交调用方钳制。
/// 形状层只认单数字, 但 Kotlin Char.isDigit 是 Unicode Nd 口径: 全角'１'等也算单数字,
/// 返回值 = code unit - '0'(基线 :259 原样减法, 不是数字语义转换), 越界大数交调用方钳。
/// 多位(13/2026)属形状非法。
pub fn parse_day(s: &str) -> Option<i32> {
    let t = kotlin_trim(s);
    if t.is_empty() {
        return None;
    }
    // Kotlin t.length / t[0] 是 UTF-16 code unit 口径: 增补平面 Nd 长度 2 → 形状非法
    let units: Vec<u16> = t.encode_utf16().collect();
    if units.len() == 1 {
        if let Some(c) = char::from_u32(units[0] as u32) {
            if java_is_digit(c) {
                return Some(units[0] as i32 - '0' as i32);
            }
        }
    }
    // 链式剥离顺序: 礼拜 → 星期 → 周(基线 :260)
    let stripped = t.strip_prefix("礼拜").unwrap_or(t);
    let stripped = stripped.strip_prefix("星期").unwrap_or(stripped);
    let stripped = stripped.strip_prefix("周").unwrap_or(stripped);
    let day_names: [(&str, i32); 8] = [
        ("一", 1),
        ("二", 2),
        ("三", 3),
        ("四", 4),
        ("五", 5),
        ("六", 6),
        ("日", 7),
        ("天", 7),
    ];
    for (name, day) in day_names {
        if stripped == name {
            return Some(day);
        }
    }
    let s_units: Vec<u16> = stripped.encode_utf16().collect();
    if s_units.len() == 1 {
        if let Some(c) = char::from_u32(s_units[0] as u32) {
            if java_is_digit(c) {
                return Some(s_units[0] as i32 - '0' as i32);
            }
        }
    }
    None
}

// ---- Nd 冻结预设 (§5, 基线 :270-304) ----

/// (start, end) 对, 节号 = 下标 + 1。与 DEFAULT_TIME_JSON 逐值一致(测试锁定)。
pub const ND_PRESET: [(NaiveTime, NaiveTime); 12] = [
    (hms(8, 0), hms(8, 45)),
    (hms(8, 55), hms(9, 40)),
    (hms(10, 0), hms(10, 45)),
    (hms(10, 55), hms(11, 40)),
    (hms(14, 0), hms(14, 45)),
    (hms(14, 55), hms(15, 40)),
    (hms(16, 0), hms(16, 45)),
    (hms(16, 55), hms(17, 40)),
    (hms(19, 0), hms(19, 45)),
    (hms(19, 55), hms(20, 40)),
    (hms(20, 50), hms(21, 35)),
    (hms(21, 45), hms(22, 30)),
];

const fn hms(h: u32, m: u32) -> NaiveTime {
    match NaiveTime::from_hms_opt(h, m, 0) {
        Some(t) => t,
        None => panic!("invalid ND_PRESET clock"),
    }
}

/// 作息逐值等于冻结预设? (导出端决定写 Nd 还是逐节 N 行, 基线 :286-301)
pub fn matches_nd_preset(time_json: &str) -> bool {
    let nodes = parse_nodes(time_json);
    if nodes.len() != ND_PRESET.len() {
        return false;
    }
    for (i, n) in nodes.iter().enumerate() {
        if n.node != i as i32 + 1 {
            return false;
        }
        if n.start != ND_PRESET[i].0 || n.end != ND_PRESET[i].1 {
            return false;
        }
    }
    true
}

/// HH:mm(基线 :304)。
pub fn fmt_time(t: NaiveTime) -> String {
    t.format("%H:%M").to_string()
}

// ---- crc32 (§8.1-3, 基线 :308-312) ----

/// 对原始导出字节算, 8 位小写 hex(%08x)。
pub fn crc32(bytes: &[u8]) -> String {
    let mut hasher = crc32fast::Hasher::new();
    hasher.update(bytes);
    format!("{:08x}", hasher.finalize())
}
