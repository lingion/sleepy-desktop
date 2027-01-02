//! 六族共享助手: Kotlin String/regex/org.json 语义单点。
//! 整数转换统一消费 crate::draft::kotlin_to_int_or_null(禁第三副本)。

use std::sync::OnceLock;

use fancy_regex::Regex;
use scraper::ElementRef;
use serde_json::{Map, Value};

use crate::draft::kotlin_to_int_or_null;
use crate::script::grammar;

pub use grammar::kotlin_trim as trim;

/// 复用核心层的 kotlinx 词法和全文消费规则。教务字段读取的是
/// JsonPrimitive.content，无法原样往返的数字（如 007、1.50）保留原文。
pub(super) fn lenient_json(source: &str) -> Result<Value, String> {
    use sleepy_core::format::kotlinx_json::{parse_to_json_element, KxValue};

    fn convert(value: KxValue) -> Value {
        match value {
            KxValue::Null => Value::Null,
            KxValue::Primitive(text, true) => Value::String(text),
            KxValue::Primitive(text, false) => match text.as_str() {
                "true" => Value::Bool(true),
                "false" => Value::Bool(false),
                _ => match text.parse::<serde_json::Number>() {
                    Ok(number) if number.to_string() == text => Value::Number(number),
                    _ => Value::String(text),
                },
            },
            KxValue::Array(items) => Value::Array(items.into_iter().map(convert).collect()),
            KxValue::Object(entries) => Value::Object(
                entries
                    .into_iter()
                    .map(|(key, item)| (key, convert(item)))
                    .collect(),
            ),
        }
    }

    parse_to_json_element(source).map(convert)
}

/// Kotlin String.lowercase()(无 Locale): Unicode 默认大小写映射。
pub fn lowercase(s: &str) -> String {
    s.to_lowercase()
}

/// Kotlin String.isBlank: 全部码点 Char.isWhitespace(JDK 28 码点集)。
pub fn is_blank(s: &str) -> bool {
    s.chars().all(grammar::kotlin_whitespace_char)
}

/// org.json optString(key, "") 安卓 API35 生产面: 缺失 → "";
/// 显式 JSON null → NULL.toString()="null"; 字符串原样, 其余 toString。
/// JVM org.json(测试面)对 null 回 ""/fallback, 系测试 classpath 假象,
/// 双 oracle 见 audit-optstring-null.md §1。
pub fn opt_string(map: &Map<String, Value>, key: &str) -> String {
    match map.get(key) {
        None => String::new(),
        Some(v) => crate::orgjson::value_to_string(v),
    }
}

/// firstStr(o, vararg keys): optString trim 后首个非 blank。
pub fn first_str(map: &Map<String, Value>, keys: &[&str]) -> String {
    for k in keys {
        let v = trim(&opt_string(map, k)).to_string();
        if !is_blank(&v) {
            return v;
        }
    }
    String::new()
}

pub fn opt_object<'a>(map: &'a Map<String, Value>, key: &str) -> Option<&'a Map<String, Value>> {
    map.get(key).and_then(Value::as_object)
}

pub fn opt_array<'a>(map: &'a Map<String, Value>, key: &str) -> Option<&'a Vec<Value>> {
    map.get(key).and_then(Value::as_array)
}

/// org.json JSONObject.has: 键存在即真(含显式 null)。
pub fn has_any(map: &Map<String, Value>, keys: &[&str]) -> bool {
    keys.iter().any(|k| map.contains_key(*k))
}

/// Kotlin Regex.matchEntire: 全串锚定。
pub fn match_entire(pattern: &str, input: &str) -> Option<Vec<String>> {
    let re = Regex::new(&format!(r"\A(?:{})\z", grammar::java_s(pattern))).ok()?;
    let caps = re.captures(input).ok().flatten()?;
    Some(
        (0..caps.len())
            .map(|i| {
                caps.get(i)
                    .map(|m| m.as_str().to_string())
                    .unwrap_or_default()
            })
            .collect(),
    )
}

/// Java Pattern.matcher.find: 返回 (整个匹配, 各分组, 匹配起止字节位)。
pub fn regex_find(pattern: &str, input: &str) -> Option<(String, Vec<String>, usize, usize)> {
    let re = Regex::new(&grammar::java_s(pattern)).ok()?;
    let caps = re.captures(input).ok().flatten()?;
    let whole = caps.get(0)?;
    let groups = (0..caps.len())
        .map(|i| {
            caps.get(i)
                .map(|m| m.as_str().to_string())
                .unwrap_or_default()
        })
        .collect();
    Some((
        whole.as_str().to_string(),
        groups,
        whole.start(),
        whole.end(),
    ))
}

/// 首个匹配(编译一次热路径用)。
pub fn find_cached<'t>(re: &Regex, input: &'t str) -> Option<fancy_regex::Captures<'t>> {
    re.captures(input).ok().flatten()
}

/// Java `$`(无 MULTILINE)在末尾终止符前也可命中: 先整串, 再剥一个末尾
/// 终止符重试(grammar::find_java_dollar 同口径, 带分组版)。
pub fn regex_find_java_dollar(
    pattern: &str,
    input: &str,
) -> Option<(String, Vec<String>, usize, usize)> {
    if let Some(hit) = regex_find(pattern, input) {
        return Some(hit);
    }
    for term in ["\r\n", "\n", "\r", "\u{0085}", "\u{2028}", "\u{2029}"] {
        if let Some(stripped) = input.strip_suffix(term) {
            if let Some(hit) = regex_find(pattern, stripped) {
                return Some(hit);
            }
        }
    }
    None
}

/// getElementById: 文档序首个 id 精确命中(含根自身)。
pub fn by_id<'a>(el: ElementRef<'a>, id: &str) -> Option<ElementRef<'a>> {
    self_and_descendants(el)
        .into_iter()
        .find(|d| d.value().attr("id") == Some(id))
}

pub use crate::html::element_select;
pub use crate::html::element_select_first;
pub use crate::html::select_first;

/// Kotlin split(vararg delimiters): 逐字符定界, 保留空段。
pub fn split_chars(s: &str, delims: &[char]) -> Vec<String> {
    s.split(|c| delims.contains(&c))
        .map(str::to_string)
        .collect()
}

/// Kotlin split("-", limit = 2)。
pub fn split_limit2(s: &str, delim: char) -> Vec<String> {
    match s.split_once(delim) {
        Some((a, b)) => vec![a.to_string(), b.to_string()],
        None => vec![s.to_string()],
    }
}

/// Kotlin String.filter { it.isDigit() }: JDK Character.isDigit = BMP Nd。
pub fn filter_java_digits(s: &str) -> String {
    s.chars()
        .filter(|&c| grammar::char_is_java_digit(c as u32 as u16) && (c as u32) <= 0xFFFF)
        .collect()
}

pub fn to_int(s: &str) -> Option<i32> {
    kotlin_to_int_or_null(s)
}

/// Jsoup Collector.collect 含根自身(head 先访问 root), 再后代文档序。
fn self_and_descendants<'a>(el: ElementRef<'a>) -> Vec<ElementRef<'a>> {
    let mut out = vec![el];
    out.extend(descendants(el));
    out
}

/// getElementsByClass: class 属性成员命中, 含根自身。
pub fn by_class<'a>(el: ElementRef<'a>, class: &str) -> Vec<ElementRef<'a>> {
    self_and_descendants(el)
        .into_iter()
        .filter(|d| d.value().classes().any(|c| c == class))
        .collect()
}

/// getElementsByTag(含嵌套与根自身), 文档序。
pub fn by_tag<'a>(el: ElementRef<'a>, tag: &str) -> Vec<ElementRef<'a>> {
    self_and_descendants(el)
        .into_iter()
        .filter(|d| d.value().name() == tag)
        .collect()
}

/// getElementsByAttributeValue(含根自身)。
pub fn by_attr_value<'a>(el: ElementRef<'a>, key: &str, value: &str) -> Vec<ElementRef<'a>> {
    self_and_descendants(el)
        .into_iter()
        .filter(|d| d.value().attr(key) == Some(value))
        .collect()
}

/// getElementsByAttribute(存在性, 含根自身)。
pub fn by_attr<'a>(el: ElementRef<'a>, key: &str) -> Vec<ElementRef<'a>> {
    self_and_descendants(el)
        .into_iter()
        .filter(|d| d.value().attr(key).is_some())
        .collect()
}

/// 后代元素文档序(不含根自身, 对位 Jsoup NodeTraversor)。
pub fn descendants<'a>(el: ElementRef<'a>) -> Vec<ElementRef<'a>> {
    let mut out = Vec::new();
    let mut stack: Vec<scraper::ElementRef<'a>> =
        el.children().filter_map(ElementRef::wrap).collect();
    stack.reverse();
    while let Some(node) = stack.pop() {
        out.push(node);
        let mut kids: Vec<ElementRef<'a>> = node.children().filter_map(ElementRef::wrap).collect();
        kids.reverse();
        stack.extend(kids);
    }
    out
}

/// Kotlin 默认排序对 String 使用 UTF-16 code unit 字典序(compareTo), 与
/// Rust String 的 UTF-8 字节序在增补平面字符上不同序。
pub fn sort_utf16(items: &mut [String]) {
    items.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
}

/// Kotlin Char.digitToIntOrNull(radix=10): 按 UTF-16 code unit 取值,
/// 同时接受 ASCII 与全角(U+FF10-FF19)十进制数字。index 为 UTF-16 单元位移,
/// 而非 Unicode 标量位移, 增补平面前缀字符不干扰后续单元定位。
pub fn utf16_digit_at(s: &str, index: usize) -> Option<i32> {
    let unit = s.encode_utf16().nth(index)?;
    match unit {
        0x30..=0x39 => Some((unit - 0x30) as i32),
        0xFF10..=0xFF19 => Some((unit - 0xFF10) as i32),
        _ => None,
    }
}

/// Elements.text(): 逐元素 Jsoup text 以单空格连接。
pub fn elements_text(els: &[ElementRef<'_>]) -> String {
    els.iter()
        .map(|e| sleepy_core::wakeup::compat::html::text(*e))
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn text(el: ElementRef<'_>) -> String {
    sleepy_core::wakeup::compat::html::text(el)
}

/// Kotlin String.toFloatOrNull 口径(parsers 单点): Java Float.parseFloat 接受面。
/// 自持实现原因: crate::ecupl::java_parse_float 与 core ecupl_script 同款存在
/// 「负号双乘」缺陷("-1" → 1.0), 报 concerns 归控制器; parsers 侧禁依赖错误值。
pub fn to_float(s: &str) -> Option<f32> {
    let t = trim(s);
    if t.is_empty() {
        return None;
    }
    let body = match t.chars().last() {
        Some('f' | 'F' | 'd' | 'D') => &t[..t.len() - 1],
        _ => t,
    };
    if body.is_empty() {
        return None;
    }
    let (sign, unsigned) = match body.as_bytes()[0] {
        b'+' => (1.0f32, &body[1..]),
        b'-' => (-1.0f32, &body[1..]),
        _ => (1.0f32, body),
    };
    match unsigned {
        "NaN" => return Some(f32::NAN * sign),
        "Infinity" => return Some(f32::INFINITY * sign),
        _ => {}
    }
    if unsigned.starts_with("0x") || unsigned.starts_with("0X") {
        return None; // 十六进制浮点不出现在这些表格
    }
    let valid = {
        let b = unsigned.as_bytes();
        let mut i = 0;
        let mut digits_before = 0;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
            digits_before += 1;
        }
        let mut digits_after = 0;
        if i < b.len() && b[i] == b'.' {
            i += 1;
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
                digits_after += 1;
            }
        }
        if digits_before + digits_after == 0 {
            false
        } else {
            if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
                i += 1;
                if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
                    i += 1;
                }
                let start = i;
                while i < b.len() && b[i].is_ascii_digit() {
                    i += 1;
                }
                if i == start {
                    return None;
                }
            }
            i == b.len()
        }
    };
    if !valid {
        return None;
    }
    // 只解析无号主体, 符号单次相乘(负号双乘缺陷的修正点)。
    unsigned.parse::<f32>().ok().map(|v| v * sign)
}

/// Java HashMap 键迭代序(org.json JSONObject.keys())。
/// core-4 helpers::java_hash_order 为 pub(crate) 不可消费, 此处同语义单点
/// (String.hashCode UTF-16 31 倍回绕 → h^(h>>>16) 散布 → 容量 16 起 3/4 阈值倍增,
/// 桶内按 JSON 文本首插序; 桶树化不仿真)。消费侧须传文本首插键序。
pub fn java_hash_order(map: &Map<String, Value>, inserted: &[String]) -> Vec<String> {
    fn hash(s: &str) -> i32 {
        let mut h: i32 = 0;
        for u in s.encode_utf16() {
            h = h.wrapping_mul(31).wrapping_add(u as i32);
        }
        h
    }
    let n = map.len();
    let mut cap = 16usize;
    while n > cap * 3 / 4 {
        cap *= 2;
    }
    let mut buckets: Vec<Vec<String>> = vec![Vec::new(); cap];
    for key in inserted {
        if map.contains_key(key) {
            let h = hash(key) as u32;
            let spread = h ^ (h >> 16);
            buckets[(spread as usize) & (cap - 1)].push(key.clone());
        }
    }
    buckets.into_iter().flatten().collect()
}

/// JSON 文本对象键首插序树(serde_json 默认 BTreeMap 丢插入序)。
#[derive(Debug, Clone)]
pub enum KeyOrder {
    Object(Vec<(String, KeyOrder)>),
    Array(Vec<KeyOrder>),
    Leaf,
}

impl KeyOrder {
    pub fn object_entries(&self) -> &[(String, KeyOrder)] {
        match self {
            KeyOrder::Object(entries) => entries,
            _ => &[],
        }
    }

    /// 按路径取子树: 字符串段 = 对象键, 数字段 = 数组下标。
    pub fn child(&self, path: &[&str]) -> Option<&KeyOrder> {
        let mut node = self;
        for seg in path {
            node = match node {
                KeyOrder::Object(entries) => &entries.iter().find(|(k, _)| k == seg)?.1,
                KeyOrder::Array(items) => items.get(seg.parse::<usize>().ok()?)?,
                KeyOrder::Leaf => return None,
            };
        }
        Some(node)
    }
}

/// core orgjson strict_value_ordered 的 KeyOrder 转本层类型。
pub fn key_order_from_core(k: &sleepy_core::wakeup::compat::orgjson::KeyOrder) -> KeyOrder {
    use sleepy_core::wakeup::compat::orgjson::KeyOrder as Core;
    match k {
        Core::Object(entries) => KeyOrder::Object(
            entries
                .iter()
                .map(|(key, sub)| (key.clone(), key_order_from_core(sub)))
                .collect(),
        ),
        Core::Array(items) => KeyOrder::Array(items.iter().map(key_order_from_core).collect()),
        Core::Leaf => KeyOrder::Leaf,
    }
}

/// strict_value + 文本首插序。
pub fn strict_value_ordered(input: &str) -> Option<(Value, KeyOrder)> {
    let (v, k) = sleepy_core::wakeup::compat::orgjson::strict_value_ordered(input)?;
    Some((v, key_order_from_core(&k)))
}

/// org.json numberToString 对位(value_to_string), 数字保持 JSON 打印。
pub fn number_string(v: &Value) -> String {
    crate::orgjson::value_to_string(v)
}

/// Kotlin Regex("\\d+").findAll(text).map { it.value.toInt() }: 任一 toInt
/// 溢出(抛 NumberFormatException)返回 None, 由消费侧决定 total 化口径。
pub fn regex_find_all_numbers(text: &str) -> Option<Vec<i32>> {
    let re = java_regex(r"\d+");
    let mut out = Vec::new();
    for m in re.find_iter(text).flatten() {
        out.push(to_int(m.as_str())?);
    }
    Some(out)
}

/// EXPLICIT_SCHEDULE_RESOURCE_BOUND = 366(bounds.rs 单点)。
pub const BOUND: i32 = 366;

/// 静态缓存的 Java 语义正则。
pub fn java_regex(pattern: &'static str) -> &'static Regex {
    static CACHE: OnceLock<
        std::sync::Mutex<std::collections::HashMap<&'static str, &'static Regex>>,
    > = OnceLock::new();
    let map = CACHE.get_or_init(Default::default);
    let mut guard = map.lock().expect("regex cache");
    guard.entry(pattern).or_insert_with(|| {
        Box::leak(Box::new(
            Regex::new(&grammar::java_s(pattern)).expect("valid java regex"),
        ))
    })
}

#[cfg(test)]
mod lenient_tests {
    use super::lenient_json;

    #[test]
    fn preserves_primitive_content_and_requires_one_complete_document() {
        let root =
            lenient_json(r#"{rows:[数学,007,1.50,true,null,"null"],name:甲,name:乙}"#).unwrap();
        assert_eq!(
            root,
            serde_json::json!({"rows":["数学","007","1.50",true,null,"null"],"name":"乙"})
        );
        for invalid in [
            "{rows:[]}x",
            "{rows:[],}",
            "[1,]",
            "{rows:/*x*/[]}",
            "{rows:[}",
        ] {
            assert!(lenient_json(invalid).is_err(), "{invalid}");
        }
    }
}
