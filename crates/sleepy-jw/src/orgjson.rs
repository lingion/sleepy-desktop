//! Minimal `org.json.JSONTokener` compatibility for the static script readers.
//!
//! Kotlin parity: JwScriptSource.kt:118 (`JSONTokener(literal).nextValue() as? String`)
//! and JwScriptJson.kt:22 (`JSONTokener(json).nextValue()`). org.json accepts
//! single-quoted strings, unquoted object keys, and unquoted simple values; the
//! readers rely on exactly that leniency, so serde_json alone is not enough.

use serde_json::{Map, Number, Value};

/// Parse one value the way `JSONTokener.nextValue()` does. Trailing input is
/// ignored by nextValue itself; callers that need full consumption check it.
pub fn next_value(input: &str) -> Option<Value> {
    let mut p = Parser {
        u: input.encode_utf16().collect(),
        i: 0,
    };
    p.value()
}

/// `JSONTokener(literal).nextValue() as? String` — a string or None.
pub fn next_string(input: &str) -> Option<String> {
    match next_value(input)? {
        Value::String(s) => Some(s),
        _ => None,
    }
}

/// Android JSONObject(source) 和 JSONArray(source) 只检查首值类型。
pub(crate) fn first_object(input: &str) -> Option<Map<String, Value>> {
    match next_value(input)? {
        Value::Object(map) => Some(map),
        _ => None,
    }
}

pub(crate) fn first_array(input: &str) -> Option<Vec<Value>> {
    match next_value(input)? {
        Value::Array(items) => Some(items),
        _ => None,
    }
}

/// 要求消费全文的调用方只允许根值后有空白。
pub fn strict_value(input: &str) -> Option<Value> {
    let mut p = Parser {
        u: input.encode_utf16().collect(),
        i: 0,
    };
    let value = p.value()?;
    p.skip_ws();
    (p.i == p.u.len()).then_some(value)
}

pub fn strict_object(input: &str) -> Option<Map<String, Value>> {
    match strict_value(input)? {
        Value::Object(map) => Some(map),
        _ => None,
    }
}

pub fn strict_array(input: &str) -> Option<Vec<Value>> {
    match strict_value(input)? {
        Value::Array(items) => Some(items),
        _ => None,
    }
}

/// org.json `opt(key).toString()`: strings stay unquoted, numbers print via
/// numberToString, everything else uses compact JSON text.
pub fn value_to_string(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

struct Parser {
    u: Vec<u16>,
    i: usize,
}

impl Parser {
    fn peek(&self) -> Option<u16> {
        self.u.get(self.i).copied()
    }

    fn bump(&mut self) -> Option<u16> {
        let c = self.peek()?;
        self.i += 1;
        Some(c)
    }

    fn skip_ws(&mut self) {
        while matches!(self.peek(), Some(c) if c <= 0x20) {
            self.i += 1;
        }
    }

    fn value(&mut self) -> Option<Value> {
        self.skip_ws();
        match self.peek()? {
            c if c == u16::from(b'{') => self.object(),
            c if c == u16::from(b'[') => self.array(),
            c if c == u16::from(b'"') || c == u16::from(b'\'') => self.quoted(c).map(Value::String),
            _ => self.simple(),
        }
    }

    fn object(&mut self) -> Option<Value> {
        self.i += 1; // '{'
        let mut map = Map::new();
        self.skip_ws();
        if self.peek() == Some(u16::from(b'}')) {
            self.i += 1;
            return Some(Value::Object(map));
        }
        loop {
            self.skip_ws();
            let key = match self.peek()? {
                c if c == u16::from(b'"') || c == u16::from(b'\'') => self.quoted(c)?,
                _ => self.unquoted(&[u16::from(b':'), u16::from(b'}')])?,
            };
            self.skip_ws();
            if self.bump()? != u16::from(b':') {
                return None;
            }
            let value = self.value()?;
            map.insert(key.trim().to_string(), value);
            self.skip_ws();
            match self.bump()? {
                c if c == u16::from(b',') => {
                    self.skip_ws();
                    // org.json tolerates a trailing comma before '}'.
                    if self.peek() == Some(u16::from(b'}')) {
                        self.i += 1;
                        return Some(Value::Object(map));
                    }
                }
                c if c == u16::from(b'}') => return Some(Value::Object(map)),
                _ => return None,
            }
        }
    }

    fn array(&mut self) -> Option<Value> {
        self.i += 1; // '['
        let mut out = Vec::new();
        self.skip_ws();
        if self.peek() == Some(u16::from(b']')) {
            self.i += 1;
            return Some(Value::Array(out));
        }
        loop {
            out.push(self.value()?);
            self.skip_ws();
            match self.bump()? {
                c if c == u16::from(b',') => {
                    self.skip_ws();
                    if self.peek() == Some(u16::from(b']')) {
                        self.i += 1;
                        return Some(Value::Array(out));
                    }
                }
                c if c == u16::from(b']') => return Some(Value::Array(out)),
                _ => return None,
            }
        }
    }

    fn quoted(&mut self, quote: u16) -> Option<String> {
        self.i += 1;
        let mut out = String::new();
        loop {
            let c = self.bump()?;
            if c == quote {
                return Some(out);
            }
            if c == u16::from(b'\\') {
                let esc = self.bump()?;
                match char::from_u32(esc as u32)? {
                    'b' => out.push('\u{0008}'),
                    'f' => out.push('\u{000C}'),
                    'n' => out.push('\n'),
                    'r' => out.push('\r'),
                    't' => out.push('\t'),
                    'u' => {
                        let mut v = 0u32;
                        for _ in 0..4 {
                            let h = char::from_u32(self.bump()? as u32)?;
                            v = v * 16 + h.to_digit(16)?;
                        }
                        // Surrogate pairs combine, lone halves are dropped like
                        // Rust strings require; JSON sources here are well formed.
                        if (0xD800..0xDC00).contains(&v) {
                            let high = v;
                            if self.bump()? != u16::from(b'\\') || self.bump()? != u16::from(b'u') {
                                return None;
                            }
                            let mut low = 0u32;
                            for _ in 0..4 {
                                let h = char::from_u32(self.bump()? as u32)?;
                                low = low * 16 + h.to_digit(16)?;
                            }
                            if !(0xDC00..0xE000).contains(&low) {
                                return None;
                            }
                            let cp = 0x10000 + ((high - 0xD800) << 10) + (low - 0xDC00);
                            out.push(char::from_u32(cp)?);
                        } else if (0xDC00..0xE000).contains(&v) {
                            return None;
                        } else {
                            out.push(char::from_u32(v)?);
                        }
                    }
                    other => out.push(other),
                }
            } else {
                // Reassemble UTF-16 units into scalar values.
                let mut buf = [0u16; 2];
                if (0xD800..0xDC00).contains(&c) {
                    let low = self.bump()?;
                    buf[0] = c;
                    buf[1] = low;
                    out.push_str(&String::from_utf16_lossy(&buf));
                } else {
                    buf[0] = c;
                    out.push_str(&String::from_utf16_lossy(&buf[..1]));
                }
            }
        }
    }

    fn unquoted(&mut self, stops: &[u16]) -> Option<String> {
        let start = self.i;
        while let Some(c) = self.peek() {
            if c <= 0x20
                || stops.contains(&c)
                || matches!(
                    char::from_u32(c as u32),
                    Some(',') | Some(']') | Some('}') | Some(':')
                )
            {
                break;
            }
            self.i += 1;
        }
        if self.i == start {
            return None;
        }
        Some(String::from_utf16_lossy(&self.u[start..self.i]))
    }

    fn simple(&mut self) -> Option<Value> {
        let token = self.unquoted(&[])?;
        let t = token.trim();
        match t {
            "true" => return Some(Value::Bool(true)),
            "false" => return Some(Value::Bool(false)),
            "null" => return Some(Value::Null),
            _ => {}
        }
        if let Ok(i) = t.parse::<i64>() {
            return Some(Value::Number(i.into()));
        }
        if let Ok(f) = t.parse::<f64>() {
            if let Some(n) = Number::from_f64(f) {
                return Some(Value::Number(n));
            }
        }
        Some(Value::String(t.to_string()))
    }
}

// ===== Android org.json(API 35)生产面追加 — sg-bridge 批 =====
// 语义真源: android-all-instrumented-15 的 org.json 字节码
// (/tmp/sg_bridge_oracle/json_tokener_bytecode.txt / jsonobject_bytecode.txt /
//  jsonstringer_bytecode.txt / jsonarray_bytecode.txt / json_bytecode.txt)
// 与双 oracle 实测(/tmp/sg_bridge_oracle/oracle2..5_android_sdk35.txt,
//  JVM 对照 oracle2..5_jvm_20260814.txt)。
// 与上方 JVM 口径并存互不影响; 既有函数与既有调用方零改动(裁决 2026-12-13)。
// 本段类型不复用 serde Value: 键插入序 / 孤代理项 / Int-Long-Double-NULL
// 分立三点 serde 表达不了(裁决: AndroidValue 自有类型, 跨型转换须显式)。

/// Android org.json 值的运行时面。Object 保插入序(LinkedHashMap),
/// Str 保留 UTF-16 单元(孤代理不丢), Int/Long/Double 分立,
/// Null = JSONObject.NULL 哨兵, JavaNull = Java null(数组占位, getString 抛)。
#[derive(Clone, Debug, PartialEq)]
pub enum AndroidValue {
    Null,
    JavaNull,
    Bool(bool),
    Int(i32),
    Long(i64),
    Double(f64),
    Str(Vec<u16>),
    Object(Vec<(String, AndroidValue)>),
    Array(Vec<AndroidValue>),
}

impl AndroidValue {
    /// 对象按插入序取键(重复键 last-wins 但保原位, LinkedHashMap 语义)。
    pub fn object_get<'a>(&'a self, key: &str) -> Option<&'a AndroidValue> {
        match self {
            Self::Object(entries) => entries.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    /// JSONObject.getString: JSON.toString(Object) — String 原样,
    /// 非 null 一律 String.valueOf(toString), Java null → JSONException。
    pub fn get_string(&self) -> Option<String> {
        match self {
            Self::Str(u) => Some(u16_to_string_lossy(u)),
            Self::JavaNull => None,
            // JSON.toString(Object) → String.valueOf(Double) → Double.toString:
            // 标量面保留 ".0" 与 "-0.0"; 容器序列化才走 numberToString。
            Self::Double(d) => Some(crate::parsers::sg_bridge::java_dtoa::to_java_format_string(
                *d,
            )),
            other => Some(other.java_to_string()),
        }
    }

    /// JSONObject.optString(key)(fallback ""): JSON.toString 为 null 时
    /// 回退 fallback。缺键(opt==null)与 JavaNull 都回退。
    pub fn opt_string(&self) -> String {
        self.get_string().unwrap_or_default()
    }

    /// String.valueOf(Object) / Object.toString(): 紧凑 JSON 文本或标量文本。
    pub fn java_to_string(&self) -> String {
        let mut out = String::new();
        self.write_to(&mut out);
        out
    }

    /// JSONStringer.value(Object) 的序列化面(无缩进)。
    fn write_to(&self, out: &mut String) {
        match self {
            Self::Null | Self::JavaNull => out.push_str("null"),
            Self::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
            Self::Int(i) => out.push_str(&i.to_string()),
            Self::Long(l) => out.push_str(&l.to_string()),
            Self::Double(d) => out.push_str(&number_to_string_double(*d)),
            Self::Str(u) => android_quote_u16_into(u, out),
            Self::Object(entries) => {
                out.push('{');
                for (i, (k, v)) in entries.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    android_quote_into(k, out);
                    out.push(':');
                    v.write_to(out);
                }
                out.push('}');
            }
            Self::Array(items) => {
                out.push('[');
                for (i, v) in items.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    v.write_to(out);
                }
                out.push(']');
            }
        }
    }
}

/// UTF-16 → String: 孤代理以 U+FFFD 落字(Rust String 容不下孤代理,
/// 保真形态在 AndroidValue::Str 的 Vec<u16>, 跨型转换显式记档)。
fn u16_to_string_lossy(u: &[u16]) -> String {
    String::from_utf16_lossy(u)
}

/// JSONObject.numberToString(Number) 的 Double 分支:
/// checkDouble → -0 特判 → longValue 精确回环用 Long.toString,
/// 否则 Double.toString(JDK17 legacy FloatingDecimal 直译)。
pub fn number_to_string_double(d: f64) -> String {
    if !d.is_finite() {
        // JSON.checkDouble 抛 JSONException; 调用方在解析期已拒,
        // 序列化面到此说明输入被外部构造, 按 Java 异常语义给 panic 位。
        panic!("Forbidden numeric value: {d}");
    }
    if d == 0.0 && d.is_sign_negative() {
        return "-0".into();
    }
    let l = d as i64; // Java (long) double 饱和截断, Rust as 同语义
    if (l as f64) == d {
        return l.to_string();
    }
    crate::parsers::sg_bridge::java_dtoa::to_java_format_string(d)
}

/// JSONObject.quote(String)(安卓生产面): '/' 恒转义,
/// U+2028/2029 不转义, 控制字符 \u00xx 小写。
pub fn android_quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    android_quote_into(s, &mut out);
    out
}

fn android_quote_into(s: &str, out: &mut String) {
    android_quote_u16_into(&s.encode_utf16().collect::<Vec<u16>>(), out)
}

/// JSONStringer.string(String), 字节码 jsonstringer_bytecode.txt:322-420。
fn android_quote_u16_into(u: &[u16], out: &mut String) {
    out.push('"');
    for &c in u {
        match c {
            0x22 | 0x5c | 0x2f => {
                out.push('\\');
                out.push(char::from_u32(c as u32).unwrap());
            }
            0x09 => out.push_str("\\t"),
            0x08 => out.push_str("\\b"),
            0x0a => out.push_str("\\n"),
            0x0d => out.push_str("\\r"),
            0x0c => out.push_str("\\f"),
            c if c <= 0x1f => {
                out.push_str(&format!("\\u{:04x}", c));
            }
            // Java 原样写入 UTF-16 单元(含孤代理); Rust String 表达不了
            // 孤代理, 显式跨型转换按 U+FFFD 落字(保真形态在 Str 的 Vec<u16>)。
            c => out.push(char::from_u32(c as u32).unwrap_or(char::REPLACEMENT_CHARACTER)),
        }
    }
    out.push('"');
}

/// `new JSONTokener(text).nextValue()`: 尾部垃圾容忍(构造器不查全量消费)。
pub fn android_next_value(input: &str) -> Option<AndroidValue> {
    let mut p = Parser {
        u: input.encode_utf16().collect(),
        i: 0,
    };
    p.android_value()
}

/// `new JSONObject(text)`: nextValue 必须是对象; 尾部垃圾容忍。
pub fn android_object(input: &str) -> Option<Vec<(String, AndroidValue)>> {
    match android_next_value(input)? {
        AndroidValue::Object(map) => Some(map),
        _ => None,
    }
}

/// `new JSONArray(text)`: nextValue 必须是数组; 尾部垃圾容忍。
pub fn android_array(input: &str) -> Option<Vec<AndroidValue>> {
    match android_next_value(input)? {
        AndroidValue::Array(items) => Some(items),
        _ => None,
    }
}

/// 追加 impl Parser: 安卓 readObject/readArray/readLiteral/nextToInternal/
/// nextCleanInternal/readEscapeCharacter 逐字节码对位, 复用既有 u/i 游标。
/// 既有 JVM 口径方法零改动。
impl Parser {
    /// JSONTokener.nextValue(字节码 :26-63)。
    fn android_value(&mut self) -> Option<AndroidValue> {
        let c = self.android_next_clean_internal()?;
        match c {
            0x7b => self.android_read_object(),
            0x5b => self.android_read_array(),
            0x22 | 0x27 => self.android_next_string(c),
            _ => {
                self.i -= 1;
                self.android_read_literal()
            }
        }
    }

    /// JSONTokener.nextCleanInternal(:65-158): 只跳 \t \n \r 空格
    /// (不跳 \f \u{000B}); '#' 行注释, '//' 行注释, '/*' 块注释。
    fn android_next_clean_internal(&mut self) -> Option<u16> {
        while self.i < self.u.len() {
            let c = self.u[self.i];
            self.i += 1;
            match c {
                0x09 | 0x0a | 0x0d | 0x20 => continue,
                0x23 => {
                    self.android_skip_to_end_of_line();
                }
                0x2f => {
                    if self.i == self.u.len() {
                        return Some(c);
                    }
                    match self.u[self.i] {
                        0x2a => {
                            self.i += 1;
                            let mut j = self.i;
                            let mut found = false;
                            while j + 1 < self.u.len() {
                                if self.u[j] == 0x2a && self.u[j + 1] == 0x2f {
                                    self.i = j + 2;
                                    found = true;
                                    break;
                                }
                                j += 1;
                            }
                            if !found {
                                return None;
                            }
                        }
                        0x2f => {
                            self.i += 1;
                            self.android_skip_to_end_of_line();
                        }
                        _ => return Some(c),
                    }
                }
                _ => return Some(c),
            }
        }
        None
    }

    /// JSONTokener.skipToEndOfLine(:160-196): 含终止 \r/\n 一并消费。
    fn android_skip_to_end_of_line(&mut self) {
        while self.i < self.u.len() {
            let c = self.u[self.i];
            self.i += 1;
            if c == 0x0d || c == 0x0a {
                break;
            }
        }
    }

    /// JSONTokener.nextString(:198-290): 非转义段直接切片,
    /// 转义走 readEscapeCharacter; 末尾未闭合报错。
    fn android_next_string(&mut self, quote: u16) -> Option<AndroidValue> {
        let mut builder: Option<Vec<u16>> = None;
        let mut start = self.i;
        while self.i < self.u.len() {
            let c = self.u[self.i];
            self.i += 1;
            if c == quote {
                let u = match builder {
                    None => self.u[start..self.i - 1].to_vec(),
                    Some(mut b) => {
                        b.extend_from_slice(&self.u[start..self.i - 1]);
                        b
                    }
                };
                return Some(AndroidValue::Str(u));
            }
            if c == 0x5c {
                if self.i == self.u.len() {
                    return None;
                }
                let b = builder.get_or_insert_with(Vec::new);
                b.extend_from_slice(&self.u[start..self.i - 1]);
                b.push(self.android_read_escape_character()?);
                start = self.i;
            }
        }
        None
    }

    /// JSONTokener.readEscapeCharacter(:292-377): 'u' + 4 位经
    /// Integer.parseInt(radix 16)(接受前导 '+'); 其余未知转义原样透传
    /// ('\q'→'q'), 孤代理单元保留(基线缺陷原样)。
    fn android_read_escape_character(&mut self) -> Option<u16> {
        let c = self.u[self.i];
        self.i += 1;
        match c {
            0x75 => {
                if self.i + 4 > self.u.len() {
                    return None;
                }
                let digits = &self.u[self.i..self.i + 4];
                self.i += 4;
                let s = String::from_utf16_lossy(digits);
                let n = parse_java_hex_int(&s)?;
                Some(n)
            }
            0x74 => Some(0x09),
            0x62 => Some(0x08),
            0x6e => Some(0x0a),
            0x72 => Some(0x0d),
            0x66 => Some(0x0c),
            other => Some(other),
        }
    }

    /// JSONTokener.readObject(:530-644): 键必须 String(裸键若解析成
    /// 数字/布尔即 JSONException), ':' 或 '=' 分隔, 可选 '>', 值后
    /// ','/';' 继续, 对象尾逗号被拒(nextValue 遇 '}' 报错)。
    fn android_read_object(&mut self) -> Option<AndroidValue> {
        let mut entries: Vec<(String, AndroidValue)> = Vec::new();
        let c = self.android_next_clean_internal()?;
        if c == 0x7d {
            return Some(AndroidValue::Object(entries));
        }
        if c != 0x7d {
            self.i -= 1;
        }
        loop {
            let key_val = self.android_value()?;
            let key = match key_val {
                AndroidValue::Str(u) => u16_to_string_lossy(&u),
                _ => return None,
            };
            let sep = self.android_next_clean_internal()?;
            if sep != 0x3a && sep != 0x3d {
                return None;
            }
            if self.i < self.u.len() && self.u[self.i] == 0x3e {
                self.i += 1;
            }
            let value = self.android_value()?;
            // JSONObject.put(Object): Number 先过 checkDouble(拒 NaN/Inf)。
            if !android_check_double_ok(&value) {
                return None;
            }
            match entries.iter_mut().find(|(k, _)| *k == key) {
                Some(slot) => slot.1 = value,
                None => entries.push((key, value)),
            }
            match self.android_next_clean_internal()? {
                0x7d => return Some(AndroidValue::Object(entries)),
                0x2c | 0x3b => continue,
                _ => return None,
            }
        }
    }

    /// JSONTokener.readArray(:646-709): '[' 后首字符 ','/';' 或值后
    /// 分隔符触发 hasTrailingComma → 遇 ']' 追加 Java null 占位;
    /// 值前可 ';'/',' 任意组合, Java null 与 JSONObject.NULL 区分。
    fn android_read_array(&mut self) -> Option<AndroidValue> {
        let mut items: Vec<AndroidValue> = Vec::new();
        let mut has_trailing_comma = false;
        loop {
            let c = self.android_next_clean_internal()?;
            match c {
                0x5d => {
                    if has_trailing_comma {
                        items.push(AndroidValue::JavaNull);
                    }
                    return Some(AndroidValue::Array(items));
                }
                0x2c | 0x3b => {
                    items.push(AndroidValue::JavaNull);
                    has_trailing_comma = true;
                }
                _ => {
                    self.i -= 1;
                    let v = self.android_value()?;
                    if !android_check_double_ok(&v) {
                        return None;
                    }
                    items.push(v);
                    match self.android_next_clean_internal()? {
                        0x5d => return Some(AndroidValue::Array(items)),
                        0x2c | 0x3b => has_trailing_comma = true,
                        _ => return None,
                    }
                }
            }
        }
    }

    /// JSONTokener.nextToInternal(:480-528): 收集到终止集或 \r \n 为止,
    /// 终止符不消费。readLiteral 的终止集 = "{}[]/\\:,=;# \t\f"。
    fn android_next_to_internal(&mut self, stop: &[u16]) -> String {
        let start = self.i;
        while self.i < self.u.len() {
            let c = self.u[self.i];
            if c == 0x0d || c == 0x0a || stop.contains(&c) {
                return String::from_utf16_lossy(&self.u[start..self.i]);
            }
            self.i += 1;
        }
        String::from_utf16_lossy(&self.u[start..])
    }

    /// JSONTokener.readLiteral(:379-478): null/true/false 忽略大小写;
    /// 无 '.' 先试 Long.parseLong(0x/0X→16 进制去前缀, 前导 0 且长度>1
    /// →8 进制去前缀, 其余 10 进制), i32 内 Integer 否则 Long;
    /// 失败落 Double.valueOf; 再失败原样 String。非有限 Double 由
    /// 调用方 put 的 checkDouble 拒绝。
    fn android_read_literal(&mut self) -> Option<AndroidValue> {
        let literal = self.android_next_to_internal(&[
            0x7b, 0x7d, 0x5b, 0x5d, 0x2f, 0x5c, 0x3a, 0x2c, 0x3d, 0x3b, 0x23, 0x20, 0x09, 0x0c,
        ]);
        if literal.is_empty() {
            return None;
        }
        if literal.eq_ignore_ascii_case("null") {
            return Some(AndroidValue::Null);
        }
        if literal.eq_ignore_ascii_case("true") {
            return Some(AndroidValue::Bool(true));
        }
        if literal.eq_ignore_ascii_case("false") {
            return Some(AndroidValue::Bool(false));
        }
        if !literal.contains('.') {
            let mut radix = 10u32;
            let mut text = literal.as_str();
            if text.starts_with("0x") || text.starts_with("0X") {
                text = &text[2..];
                radix = 16;
            } else if text.starts_with('0') && text.len() > 1 {
                text = &text[1..];
                radix = 8;
            }
            if let Some(l) = java_parse_long_radix(text, radix) {
                if l <= i32::MAX as i64 && l >= i32::MIN as i64 {
                    return Some(AndroidValue::Int(l as i32));
                }
                return Some(AndroidValue::Long(l));
            }
        }
        if let Some(d) = java_double_value_of(&literal) {
            return Some(AndroidValue::Double(d));
        }
        Some(AndroidValue::Str(literal.encode_utf16().collect()))
    }
}

/// JSONObject.put(Object) 的 checkDouble: 非有限 Double 直接 JSONException
/// (含 readLiteral 产出的 NaN/Infinity 字面量与 1e999 溢出)。
fn android_check_double_ok(v: &AndroidValue) -> bool {
    match v {
        AndroidValue::Double(d) => d.is_finite(),
        _ => true,
    }
}

/// Long.parseLong(s, radix): 可选符号, Character.digit(c, radix)
/// (ASCII/全角数字字母 + Unicode Nd), i64 溢出拒绝。
fn java_parse_long_radix(s: &str, radix: u32) -> Option<i64> {
    let u: Vec<u16> = s.encode_utf16().collect();
    if u.is_empty() {
        return None;
    }
    let (negative, digits) = match u[0] {
        c if c == u16::from(b'-') => (true, &u[1..]),
        c if c == u16::from(b'+') => (false, &u[1..]),
        _ => (false, &u[..]),
    };
    if digits.is_empty() {
        return None;
    }
    let bound: i128 = if negative {
        9_223_372_036_854_775_808
    } else {
        9_223_372_036_854_775_807
    };
    let mut acc: i128 = 0;
    for &c in digits {
        let d = java_digit(c, radix)? as i128;
        acc = acc * radix as i128 + d;
        if acc > bound {
            return None;
        }
    }
    Some(if negative { (-acc) as i64 } else { acc as i64 })
}

/// Character.digit(c, radix) 安卓/JDK 共用口径: ASCII '0'-'9'、'a'-'z'、
/// 'A'-'Z'、全角 Ａ-Ｚ/ａ-ｚ 直接给值; Unicode Nd(grammar 锁定的
/// isDigit 表成员)按同块连续前缀取 0-9; 代理/非数字返回 None。
fn java_digit(c: u16, radix: u32) -> Option<u32> {
    let v = match c {
        c if (u16::from(b'0')..=u16::from(b'9')).contains(&c) => (c - u16::from(b'0')) as u32,
        c if (u16::from(b'a')..=u16::from(b'z')).contains(&c) => (c - u16::from(b'a')) as u32 + 10,
        c if (u16::from(b'A')..=u16::from(b'Z')).contains(&c) => (c - u16::from(b'A')) as u32 + 10,
        0xff21..=0xff3a => (c - 0xff21) as u32 + 10,
        0xff41..=0xff5a => (c - 0xff41) as u32 + 10,
        _ if crate::script::grammar::char_is_java_digit(c) => {
            // Nd 块固定 10 个连续码点, 值 = 块内连续前缀长度。
            let mut value = 0u32;
            while value < 9
                && c.checked_sub(value as u16 + 1)
                    .is_some_and(crate::script::grammar::char_is_java_digit)
            {
                value += 1;
            }
            value
        }
        _ => return None,
    };
    (v < radix).then_some(v)
}

/// Integer.parseInt(hex4, 16): 转义 \uXXXX 专用(允许前导符号,
/// 结果按 (char) 截低 16 位, 与 readEscapeCharacter 的强转一致)。
fn parse_java_hex_int(s: &str) -> Option<u16> {
    let l = java_parse_long_radix(s, 16)?;
    if l < i32::MIN as i64 || l > i32::MAX as i64 {
        return None;
    }
    Some(l as i32 as u16)
}

/// Double.valueOf(String) 的 readJavaFormatString 语法面:
/// JDK17 jdk/internal/math/FloatingDecimal.java:1830-2052(trim/sign/
/// NaN/Infinity/十进制文法/尾部 f|F|d|D) 与 parseHexString:2076-(十六进制
/// 浮点文法)。十进制到二进制的收编委托 Rust 正确舍入解析(std 与 Java
/// A2B 同为 round-to-nearest-even, 随机样本双源核对见报告); 十六进制走
/// parseHexString 忠实直译(53 位精确拷贝 + round/sticky 一次正确舍入,
/// 指数 Integer.parseInt 溢出饱和)。
/// 本地实现原因: calendar.rs 的同名助手是 private, 且 calendar.rs 属禁区。
fn java_double_value_of(s: &str) -> Option<f64> {
    let t = crate::script::grammar::java_trim(s);
    if t.is_empty() {
        return None;
    }
    let (negative, unsigned) = match t.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, t.strip_prefix('+').unwrap_or(t)),
    };
    if unsigned == "NaN" {
        // JDK 返回规范正 NaN, 符号不参与。
        return Some(f64::NAN);
    }
    let value = if unsigned == "Infinity" {
        f64::INFINITY
    } else if unsigned.starts_with("0x") || unsigned.starts_with("0X") {
        // readJavaFormatString :1866-1872: 0x 检测先于十进制后缀剥除,
        // [fFdD]? 由 parseHexString 文法自身消费("0x1p0dd" 必须 NFE)。
        parse_java_hex_float(unsigned)?
    } else {
        let body = unsigned
            .strip_suffix(['f', 'F', 'd', 'D'])
            .unwrap_or(unsigned);
        if body.is_empty() {
            return None;
        }
        parse_java_decimal(body)?
    };
    Some(if negative { -value } else { value })
}

/// 十进制文法: [digits][.digits][(e|E)[+-]digits], 至少一位尾数数字,
/// 指数段至少一位数字; 收编走 Rust 正确舍入解析。
fn parse_java_decimal(body: &str) -> Option<f64> {
    let (mant, exp) = match body.find(['e', 'E']) {
        Some(i) => (&body[..i], Some(&body[i + 1..])),
        None => (body, None),
    };
    if !valid_java_decimal_mantissa(mant) {
        return None;
    }
    let mut norm = String::with_capacity(body.len() + 1);
    norm.push_str(mant);
    if mant.ends_with('.') {
        norm.push('0');
    }
    if let Some(exp) = exp {
        let digits = exp.strip_prefix(['+', '-']).unwrap_or(exp);
        if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        norm.push('e');
        norm.push_str(exp);
    }
    norm.parse::<f64>().ok()
}

fn valid_java_decimal_mantissa(mant: &str) -> bool {
    let mut dot = false;
    let mut digit = false;
    for b in mant.bytes() {
        match b {
            b'0'..=b'9' => digit = true,
            b'.' => {
                if dot {
                    return false;
                }
                dot = true;
            }
            _ => return false,
        }
    }
    digit
}

/// OpenJDK17 jdk/internal/math/FloatingDecimal.parseHexString(:2075-2521)
/// 忠实直译。入参 = 去符号后的 0x 串(readJavaFormatString :1866-1872
/// 检测到 '0' 后 x/X 即 parseHexString(in), 不走十进制后缀剥除;
/// 单字符 [fFdD] 后缀由 HexFloatPattern.VALUE 文法自身消费。
/// 符号由调用方施加: -(+0.0)=-0.0, -(+Inf)=-Inf, 与 JDK 带符号常量等价)。
/// 尾数任意长: 有效位精确拷贝进 53 位, 超出位只进 round/sticky 两个
/// 决策位(sticky 不改保留位); 正规与次正规用同一张 round-to-nearest-even
/// 表一次收编(无先舍后乘的双舍入); 指数按 Integer.parseInt 溢出饱和
/// (正指数→带符号 Infinity, 负指数→带符号零)。JDK 同段并行计算 float
/// 值, double 结果与其无关, 此处只移植 double 路径。
fn parse_java_hex_float(s: &str) -> Option<f64> {
    let b = s.as_bytes();
    if !s.starts_with("0x") && !s.starts_with("0X") {
        return None;
    }
    let mut i = 2usize;
    // 文法 (((XDigit+)\.?)|((XDigit*)\.(XDigit+))): 整数段可空仅当
    // 有点且小数段非空; 至多一个点。
    let int_start = i;
    while i < b.len() && b[i].is_ascii_hexdigit() {
        i += 1;
    }
    let int_digits = &s[int_start..i];
    let mut frac_digits = "";
    let mut has_dot = false;
    if i < b.len() && b[i] == b'.' {
        has_dot = true;
        i += 1;
        let frac_start = i;
        while i < b.len() && b[i].is_ascii_hexdigit() {
            i += 1;
        }
        frac_digits = &s[frac_start..i];
    }
    if int_digits.is_empty() && (!has_dot || frac_digits.is_empty()) {
        return None;
    }
    if i == b.len() || (b[i] != b'p' && b[i] != b'P') {
        return None;
    }
    i += 1;
    let positive_exponent = match b.get(i) {
        Some(b'-') => {
            i += 1;
            false
        }
        Some(b'+') => {
            i += 1;
            true
        }
        _ => true,
    };
    let exp_start = i;
    while i < b.len() && b[i].is_ascii_digit() {
        i += 1;
    }
    if i == exp_start {
        return None;
    }
    let exp_text = &s[exp_start..i];
    if i < b.len() && (i + 1 != b.len() || !matches!(b[i], b'f' | b'F' | b'd' | b'D')) {
        return None;
    }
    // stripLeadingZeros 与十六进制正规化指数调整(:2137-2199)。
    let int_stripped = int_digits.trim_start_matches('0');
    let left_digits = int_stripped.len();
    let right_digits = frac_digits.len();
    let combined = format!("{int_stripped}{frac_digits}");
    let significant = combined.trim_start_matches('0');
    let signif_length = significant.len();
    if signif_length == 0 {
        // 全零尾数: 指数不必再看(:2192-2197), 符号由调用方施加。
        return Some(0.0);
    }
    let exponent_adjust: i64 = if left_digits >= 1 {
        4 * (left_digits as i64 - 1)
    } else {
        -4 * (right_digits as i64 - signif_length as i64 + 1)
    };
    // Integer.parseInt(group9) 溢出 → 符号饱和(:2201-2233)。
    let magnitude: i64 = match exp_text.parse::<i32>() {
        Ok(v) => v as i64,
        Err(_) => {
            return Some(if positive_exponent {
                f64::INFINITY
            } else {
                0.0
            });
        }
    };
    let mut exponent: i64 = (if positive_exponent {
        magnitude
    } else {
        -magnitude
    }) + exponent_adjust;
    // 首数字定位到 bit52 并按其位宽补正规化指数(:2240-2286)。
    let hex_digit =
        |k: usize| -> u64 { (significant.as_bytes()[k] as char).to_digit(16).unwrap() as u64 };
    let leading = hex_digit(0);
    let mut significand: u64;
    let mut next_shift: i32;
    if leading == 1 {
        significand = 1 << 52;
        next_shift = 48;
    } else if leading <= 3 {
        significand = leading << 51;
        next_shift = 47;
        exponent += 1;
    } else if leading <= 7 {
        significand = leading << 50;
        next_shift = 46;
        exponent += 2;
    } else {
        significand = leading << 49;
        next_shift = 45;
        exponent += 3;
    }
    // 整数字逐个拷贝到放不下为止(:2305-2312)。
    let mut round = false;
    let mut sticky = false;
    let mut k = 1usize;
    while k < signif_length && next_shift >= 0 {
        significand |= hex_digit(k) << next_shift;
        next_shift -= 4;
        k += 1;
    }
    // 末位不足 4 位: 按 nextShift 分拆保留位/round/sticky(:2318-2378)。
    if k < signif_length {
        let d = hex_digit(k);
        match next_shift {
            -1 => {
                significand |= (d & 0xE) >> 1;
                round = (d & 0x1) != 0;
            }
            -2 => {
                significand |= (d & 0xC) >> 2;
                round = (d & 0x2) != 0;
                sticky = (d & 0x1) != 0;
            }
            -3 => {
                significand |= (d & 0x8) >> 3;
                round = (d & 0x4) != 0;
                sticky = (d & 0x3) != 0;
            }
            -4 => {
                round = (d & 0x8) != 0;
                sticky = (d & 0x7) != 0;
            }
            _ => unreachable!("nextShift 余数必在 -1..-4"),
        }
        k += 1;
        while k < signif_length && !sticky {
            sticky = hex_digit(k) != 0;
            k += 1;
        }
    }
    // double 收编(:2416-2516): 溢出/正规/次正规一次正确舍入。
    if exponent > 1023 {
        return Some(f64::INFINITY);
    }
    if exponent >= -1022 {
        // 正规: 指数域拼进有效位, 舍入进位自然传播(含 MAX_VALUE→Inf)。
        significand = (((exponent + 1023) as u64) << 52) | (significand & 0xF_FFFF_FFFF_FFFF);
    } else {
        if exponent < -1075 {
            return Some(0.0);
        }
        // 次正规: 重算 round/sticky 后右移, 指数域 = (-1023+1023)<<52 = 0。
        sticky |= round;
        // 直译时保留的 round = false; 紧接着就被下面重新赋值, 是死存储, 按 unused_assignments 删去。
        let bits_discarded: u32 = (53 - (exponent + 1075)) as u32;
        round = (significand & (1u64 << (bits_discarded - 1))) != 0;
        if bits_discarded > 1 {
            let mask = (1u64 << (bits_discarded - 1)) - 1;
            sticky |= (significand & mask) != 0;
        }
        significand >>= bits_discarded;
    }
    // Koren 表 4.7 round-to-nearest-even(:2487-2503)。
    let least_zero = (significand & 1) == 0;
    if (least_zero && round && sticky) || (!least_zero && round) {
        significand += 1;
    }
    Some(f64::from_bits(significand))
}
