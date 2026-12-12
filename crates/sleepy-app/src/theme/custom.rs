//! 自定义主题域 — 存储 Core + 派生引擎 + 编辑器纯逻辑直译 (task shell-2)。
//! 安卓源: 冻结参照树 b356e2349 data/CustomThemeStore.kt:27-181、
//! ui/theme/CustomSchemeDeriver.kt:32-196、
//! ui/theme/CustomThemeEditorScreen.kt:100-113/:283/:330-355/:566-596。
//!
//! 序列化语义对齐 Android org.json (libcore JSONObject/JSONArray/JSONTokener/
//! JSONStringer/JSON): 整值 double 无 ".0"、负零 "-0"、斜杠转义、\u%04x 小写控制符、
//! opt 系字符串/数值强制转换、readLiteral 十六/八进制、注释与裸字符串容错、
//! 尾部垃圾不检查(JSONArray(String) 只读首值)。
//!
//! 平台缝: SharedPreferences 门面 → core PrefsStore 注入(custom_themes 文件,
//! 键 custom_themes); UUID.randomUUID / Random.Default / AppClock.millis 以参数
//! 或 trait 注入, 纯逻辑零系统依赖。

use crate::theme::palette::{color_from_argb, dark_scheme, light_scheme, WakeUpColorScheme};
use egui::Color32;
use sleepy_core::prefs::store::PrefsStore;

// ============================ 数据形状与常量 (CustomThemeStore.kt:27-63) ============================

/// CustomTheme data class 对位 — 4 源角色种子 + 表面倾向, 不存最终颜色。
#[derive(Debug, Clone, PartialEq)]
pub struct CustomTheme {
    pub id: String,
    pub name: String,
    pub primary: String,
    pub secondary: String,
    pub tertiary: String,
    pub surface_hue: f64,
    pub surface_chroma: f64,
    pub created_at: i64,
}

pub const KEY_THEMES: &str = "custom_themes";
pub const PREFS_NAME: &str = "custom_themes";
pub const DEFAULT_SURFACE_HUE: f64 = 265.0;
pub const DEFAULT_SURFACE_CHROMA: f64 = 8.0;

// ============================ JVM 语义助手 (与 course_color 同源, 源文件各自独立实现) ============================

/// Kotlin Char.isWhitespace = Character.isWhitespace ∪ Character.isSpaceChar。
/// 并集 = {09..0D, 1C..20} ∪ 全部 Zs/Zl/Zp(含 A0/2007/202F); NEL U+0085 为 false。
/// 实现 = 显式 09..0D/1C..20/2007 + Rust White_Space(含 A0/202F, 不含 2007,
/// 含 0085)去 0085。判定式逐字对齐 core format/mod.rs kotlin_char_is_whitespace
/// (core 侧 pub(crate) 不可消费, 此处复刻; 三处副本同语义, 变更须同轮同步,
/// course_color.rs 同名副本同口径)。
fn kotlin_char_is_whitespace(c: char) -> bool {
    matches!(c, '\t'..='\r' | '\u{1C}'..='\u{20}' | '\u{2007}')
        || (c.is_whitespace() && c != '\u{0085}')
}

fn kotlin_is_blank(s: &str) -> bool {
    s.chars().all(kotlin_char_is_whitespace)
}

/// Kotlin String.trim(): 首尾 Char.isWhitespace。
fn kotlin_trim(s: &str) -> &str {
    s.trim_matches(kotlin_char_is_whitespace)
}

fn coerce_in_f32(x: f32, min: f32, max: f32) -> f32 {
    if x < min {
        min
    } else if x > max {
        max
    } else {
        x
    }
}

fn coerce_in_f64(x: f64, min: f64, max: f64) -> f64 {
    if x < min {
        min
    } else if x > max {
        max
    } else {
        x
    }
}

fn kotlin_max(a: f32, b: f32) -> f32 {
    if a.is_nan() || b.is_nan() {
        f32::NAN
    } else if a == b {
        if a.to_bits() == 0x8000_0000 { b } else { a }
    } else if a > b {
        a
    } else {
        b
    }
}

fn kotlin_min(a: f32, b: f32) -> f32 {
    if a.is_nan() || b.is_nan() {
        f32::NAN
    } else if a == b {
        if a.to_bits() == 0x8000_0000 { a } else { b }
    } else if a < b {
        a
    } else {
        b
    }
}

fn f32_to_int(x: f32) -> i32 {
    if x.is_nan() {
        0
    } else if x >= i32::MAX as f32 {
        i32::MAX
    } else if x <= i32::MIN as f32 {
        i32::MIN
    } else {
        x as i32
    }
}

fn f32_round_to_int(x: f32) -> i32 {
    if x.is_nan() {
        0
    } else {
        f32_to_int((x + 0.5).floor())
    }
}

/// Java Long.parseLong(s, radix): 可选 +/-, 逐位累加溢出即失败。
fn java_parse_long_radix(s: &str, radix: u32) -> Option<i64> {
    if s.is_empty() {
        return None;
    }
    let (neg, digits) = match s.as_bytes()[0] {
        b'-' => (true, &s[1..]),
        b'+' => (false, &s[1..]),
        _ => (false, s),
    };
    if digits.is_empty() {
        return None;
    }
    let mut acc: i64 = 0;
    for ch in digits.chars() {
        let d = ch.to_digit(radix)? as i64;
        acc = acc.checked_mul(radix as i64)?.checked_add(if neg { -d } else { d })?;
    }
    Some(acc)
}

/// Java Integer.parseInt(s, radix) (Kotlin toIntOrNull(radix) 同语义)。
fn java_parse_int_radix(s: &str, radix: u32) -> Option<i32> {
    let v = java_parse_long_radix(s, radix)?;
    i32::try_from(v).ok()
}

/// Java (long)double 窄化: NaN→0, 饱和到 Long 边界, 向零截断。
fn java_double_to_long(d: f64) -> i64 {
    if d.is_nan() {
        0
    } else if d >= 9_223_372_036_854_775_808.0 {
        i64::MAX
    } else if d <= -9_223_372_036_854_775_808.0 {
        i64::MIN
    } else {
        d as i64
    }
}

/// Java Double.parseDouble / Double.valueOf 语法 (FloatingDecimal.readJavaFormatString):
/// 首尾 <=0x20 空白修剪; 可选符号; NaN/Infinity 精确大小写; 十进制文法 + 可选 e 指数;
/// 可选 f/F/d/D 后缀; 0x 十六进制浮点(p 指数必需)。失败 → None。
fn java_parse_double(s: &str) -> Option<f64> {
    let t = s.trim_matches(|c: char| c <= '\u{0020}');
    if t.is_empty() {
        return None;
    }
    let (neg, body) = match t.as_bytes()[0] {
        b'-' => (true, &t[1..]),
        b'+' => (false, &t[1..]),
        _ => (false, t),
    };
    let sign = if neg { -1.0 } else { 1.0 };
    if body == "NaN" {
        return Some(f64::NAN);
    }
    if body == "Infinity" {
        return Some(sign * f64::INFINITY);
    }
    // 去掉单个浮点后缀
    let body = match body.chars().last() {
        Some('f' | 'F' | 'd' | 'D') => &body[..body.len() - 1],
        _ => body,
    };
    if body.is_empty() {
        return None;
    }
    if body.starts_with("0x") || body.starts_with("0X") {
        return java_parse_hex_float(body, sign);
    }
    // 十进制文法校验: digits[.digits] | .digits, 至少一位数字; 可选 e/E[+/-]digits
    let (mantissa, exp) = match body.find(['e', 'E']) {
        Some(i) => (&body[..i], Some(&body[i + 1..])),
        None => (body, None),
    };
    let mut parts = mantissa.split('.');
    let int_part = parts.next().unwrap_or("");
    let frac_part = parts.next();
    if parts.next().is_some() {
        return None; // 多个小数点
    }
    let digits_ok = |x: &str| !x.is_empty() && x.bytes().all(|b| b.is_ascii_digit());
    let mantissa_ok = match frac_part {
        None => digits_ok(int_part),
        Some(f) => {
            (int_part.is_empty() && digits_ok(f))
                || (digits_ok(int_part) && (f.is_empty() || digits_ok(f)))
        }
    };
    if !mantissa_ok {
        return None;
    }
    if let Some(e) = exp {
        let e = e.strip_prefix(['+', '-']).unwrap_or(e);
        if !digits_ok(e) {
            return None;
        }
    }
    let v: f64 = body.parse().ok()?;
    Some(sign * v)
}

/// Java 十六进制浮点: 0x hexdigits[.hexdigits]p[+/-]decdigits (p 指数必需)。
fn java_parse_hex_float(body: &str, sign: f64) -> Option<f64> {
    let hex = &body[2..];
    let p = hex.find(['p', 'P'])?;
    let (mantissa, exp) = (&hex[..p], &hex[p + 1..]);
    let exp = exp.strip_prefix(['+', '-']).unwrap_or(exp);
    if exp.is_empty() || !exp.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let exp_val: i32 = {
        let e = &hex[p + 1..];
        e.parse().ok()?
    };
    let mut parts = mantissa.split('.');
    let int_part = parts.next().unwrap_or("");
    let frac_part = parts.next().unwrap_or("");
    if parts.next().is_some() || (int_part.is_empty() && frac_part.is_empty()) {
        return None;
    }
    let hex_ok = |x: &str| x.bytes().all(|b| b.is_ascii_hexdigit());
    if !hex_ok(int_part) || !hex_ok(frac_part) {
        return None;
    }
    let mut value: f64 = 0.0;
    for b in int_part.bytes() {
        value = value * 16.0 + (b as char).to_digit(16)? as f64;
    }
    let mut scale = 1.0 / 16.0;
    for b in frac_part.bytes() {
        value += (b as char).to_digit(16)? as f64 * scale;
        scale /= 16.0;
    }
    Some(sign * value * (2.0f64).powi(exp_val))
}

/// Java Double.toString: 最短十进制; |d| ∈ [1e-3, 1e7) 平铺(至少一位小数),
/// 否则科学计数 "d.dddEn"(至少一位小数, 指数无 + 无前导零)。
fn java_double_to_string(d: f64) -> String {
    if d.is_nan() {
        return "NaN".into();
    }
    if d.is_infinite() {
        return if d > 0.0 { "Infinity".into() } else { "-Infinity".into() };
    }
    if d == 0.0 {
        return if d.is_sign_negative() { "-0.0".into() } else { "0.0".into() };
    }
    let neg = d < 0.0;
    let a = d.abs();
    // Rust LowerExp 与 Java 同为最短往返表示
    let sci = format!("{:e}", a);
    let (mantissa, exp) = sci.split_once('e').expect("LowerExp 必含 e");
    let exp: i32 = exp.parse().expect("指数必为整数");
    let digits: String = mantissa.chars().filter(|c| *c != '.').collect();
    let body = if (1e-3..1e7).contains(&a) {
        let point = exp + 1; // 小数点前位数
        let n = digits.len() as i32;
        if point <= 0 {
            format!("0.{}{}", "0".repeat((-point) as usize), digits)
        } else if point >= n {
            format!("{}{}.0", digits, "0".repeat((point - n) as usize))
        } else {
            format!("{}.{}", &digits[..point as usize], &digits[point as usize..])
        }
    } else {
        let frac = if digits.len() > 1 { &digits[1..] } else { "0" };
        format!("{}.{}E{}", &digits[..1], frac, exp)
    };
    if neg {
        format!("-{body}")
    } else {
        body
    }
}

/// JSONObject.numberToString (JSONObject.java:745-764): 负零 "-0";
/// 整值走 Long.toString 无 ".0"; 否则 Double.toString。
fn number_to_string(d: f64) -> String {
    assert!(!d.is_nan() && !d.is_infinite(), "Forbidden numeric value: {d}"); // JSON.checkDouble 抛对位
    if d == 0.0 && d.is_sign_negative() {
        return "-0".into();
    }
    let l = java_double_to_long(d);
    if (l as f64) == d {
        l.to_string()
    } else {
        java_double_to_string(d)
    }
}

/// JSONStringer.string (JSONStringer.java:313-360): " \ / 反斜杠转义;
/// \t\b\n\r\f 短式; 其余 <=0x1F → \u%04x 小写; 其余原样。
fn quote_json(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' | '\\' | '/' => {
                out.push('\\');
                out.push(c);
            }
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\u{c}' => out.push_str("\\f"),
            c if c <= '\u{1F}' => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
// ============================ org.json 解析器 (JSONTokener 直译) ============================

/// JSONTokener 值域对位: Int/Long/Double/String/Boolean/Null/Array/Object。
#[derive(Debug, Clone, PartialEq)]
enum JsonValue {
    Null,
    Bool(bool),
    Int(i32),
    Long(i64),
    Double(f64),
    Str(String),
    Array(Vec<JsonValue>),
    /// LinkedHashMap 保序; put(null) 删键, 重复键原位覆盖(LinkedHashMap put 语义)。
    Object(Vec<(String, JsonValue)>),
}

impl JsonValue {
    fn obj_get(&self, key: &str) -> Option<&JsonValue> {
        match self {
            JsonValue::Object(pairs) => pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    /// JSON.toString → String.valueOf: 数值走 Java toString; Null → "null";
    /// 容器值走 JSONObject/JSONArray.toString(JSON 文本)。
    fn opt_string(&self, key: &str, fallback: &str) -> String {
        match self.obj_get(key) {
            None => fallback.into(),
            Some(JsonValue::Null) => "null".into(), // JSONObject.NULL 非 Java null
            Some(JsonValue::Str(s)) => s.clone(),
            Some(JsonValue::Bool(b)) => b.to_string(),
            Some(JsonValue::Int(i)) => i.to_string(),
            Some(JsonValue::Long(l)) => l.to_string(),
            Some(JsonValue::Double(d)) => java_double_to_string(*d),
            Some(v) => v.to_json_text(),
        }
    }

    /// JSONObject/JSONArray.toString 对位(String.valueOf 落到容器时)。
    fn to_json_text(&self) -> String {
        match self {
            JsonValue::Null => "null".into(),
            JsonValue::Bool(b) => b.to_string(),
            JsonValue::Int(i) => i.to_string(),
            JsonValue::Long(l) => l.to_string(),
            JsonValue::Double(d) => number_to_string(*d),
            JsonValue::Str(s) => quote_json(s),
            JsonValue::Array(values) => {
                let items: Vec<String> = values.iter().map(|v| v.to_json_text()).collect();
                format!("[{}]", items.join(","))
            }
            JsonValue::Object(pairs) => {
                let items: Vec<String> = pairs
                    .iter()
                    .map(|(k, v)| format!("{}:{}", quote_json(k), v.to_json_text()))
                    .collect();
                format!("{{{}}}", items.join(","))
            }
        }
    }

    fn double_value(&self) -> Option<f64> {
        match self {
            JsonValue::Int(i) => Some(*i as f64),
            JsonValue::Long(l) => Some(*l as f64),
            JsonValue::Double(d) => Some(*d),
            _ => None,
        }
    }

    fn long_value(&self) -> Option<i64> {
        match self {
            JsonValue::Int(i) => Some(*i as i64),
            JsonValue::Long(l) => Some(*l),
            JsonValue::Double(d) => Some(java_double_to_long(*d)),
            _ => None,
        }
    }

    /// JSON.toDouble: Number→doubleValue; String→Double.valueOf。
    fn opt_double(&self, key: &str, fallback: f64) -> f64 {
        match self.obj_get(key) {
            Some(v) if v.double_value().is_some() => v.double_value().unwrap(),
            Some(JsonValue::Str(s)) => java_parse_double(s).unwrap_or(fallback),
            _ => fallback,
        }
    }

    /// JSON.toLong: Number→longValue; String→(long)Double.parseDouble。
    fn opt_long(&self, key: &str, fallback: i64) -> i64 {
        match self.obj_get(key) {
            Some(v) if v.long_value().is_some() => v.long_value().unwrap(),
            Some(JsonValue::Str(s)) => java_parse_double(s).map(java_double_to_long).unwrap_or(fallback),
            _ => fallback,
        }
    }
}

struct Tokener {
    chars: Vec<char>,
    pos: usize,
    poisoned: bool,
}

type ParseResult<T> = Result<T, ()>;

impl Tokener {
    fn new(input: &str) -> Self {
        // Java String 按 UTF-16 code unit; 主题域输入 BMP 内 char 等价,
        // 非 BMP 字符仅影响 readLiteral 边界(不影响合法 JSON), 以 char 序列对位。
        Self { chars: input.chars().collect(), pos: 0, poisoned: false }
    }

    /// nextCleanInternal: 跳空白与 //、/* */、# 注释。
    fn next_clean(&mut self) -> Option<char> {
        while self.pos < self.chars.len() {
            let c = self.chars[self.pos];
            self.pos += 1;
            match c {
                '\t' | ' ' | '\n' | '\r' => continue,
                '/' => {
                    if self.pos == self.chars.len() {
                        return Some(c);
                    }
                    match self.chars[self.pos] {
                        '*' => {
                            self.pos += 1;
                            // indexOf("*/", pos)
                            let mut found = None;
                            let mut i = self.pos;
                            while i + 1 < self.chars.len() {
                                if self.chars[i] == '*' && self.chars[i + 1] == '/' {
                                    found = Some(i);
                                    break;
                                }
                                i += 1;
                            }
                            match found {
                                None => {
                                    // Unterminated comment → JSONException;
                                    // 调用方全部包在 parse 的 try-catch 空列表语义里,
                                    // 以哨兵字符 '\u{0}' 上抛(read_literal 视其为非法)。
                                    self.poisoned = true;
                                    return Some('\u{0}');
                                }
                                Some(i) => {
                                    self.pos = i + 2;
                                    continue;
                                }
                            }
                        }
                        '/' => {
                            self.pos += 1;
                            self.skip_to_end_of_line();
                            continue;
                        }
                        _ => return Some(c),
                    }
                }
                '#' => {
                    self.skip_to_end_of_line();
                    continue;
                }
                _ => return Some(c),
            }
        }
        None
    }

    fn skip_to_end_of_line(&mut self) {
        while self.pos < self.chars.len() {
            let c = self.chars[self.pos];
            self.pos += 1;
            if c == '\r' || c == '\n' {
                break;
            }
        }
    }

    fn next_value(&mut self) -> ParseResult<JsonValue> {
        let c = self.next_clean().ok_or(())?;
        if self.poisoned {
            return Err(());
        }
        match c {
            '{' => self.read_object(),
            '[' => self.read_array(),
            '\'' | '"' => self.next_string(c).map(JsonValue::Str),
            _ => {
                self.pos -= 1;
                self.read_literal()
            }
        }
    }

    fn read_object(&mut self) -> ParseResult<JsonValue> {
        let mut pairs: Vec<(String, JsonValue)> = Vec::new();
        let first = self.next_clean();
        if first == Some('}') {
            return Ok(JsonValue::Object(pairs));
        } else if first.is_some() {
            self.pos -= 1;
        }
        loop {
            let name = self.next_value()?;
            let JsonValue::Str(name) = name else {
                return Err(()); // Names must be strings
            };
            let sep = self.next_clean().ok_or(())?;
            if sep != ':' && sep != '=' {
                return Err(());
            }
            if self.pos < self.chars.len() && self.chars[self.pos] == '>' {
                self.pos += 1;
            }
            let value = self.next_value()?;
            // put(name, value): LinkedHashMap 原位覆盖
            if let Some(slot) = pairs.iter_mut().find(|(k, _)| *k == name) {
                slot.1 = value;
            } else {
                pairs.push((name, value));
            }
            match self.next_clean() {
                Some('}') => return Ok(JsonValue::Object(pairs)),
                Some(';') | Some(',') => continue,
                _ => return Err(()),
            }
        }
    }

    fn read_array(&mut self) -> ParseResult<JsonValue> {
        let mut values: Vec<JsonValue> = Vec::new();
        let mut has_trailing_separator = false;
        loop {
            match self.next_clean() {
                None => return Err(()),
                Some(']') => {
                    if has_trailing_separator {
                        values.push(JsonValue::Null);
                    }
                    return Ok(JsonValue::Array(values));
                }
                Some(',') | Some(';') => {
                    values.push(JsonValue::Null);
                    has_trailing_separator = true;
                    continue;
                }
                Some(_) => self.pos -= 1,
            }
            values.push(self.next_value()?);
            match self.next_clean() {
                Some(']') => return Ok(JsonValue::Array(values)),
                Some(',') | Some(';') => {
                    has_trailing_separator = true;
                    continue;
                }
                _ => return Err(()),
            }
        }
    }

    fn next_string(&mut self, quote: char) -> ParseResult<String> {
        let mut out = String::new();
        while self.pos < self.chars.len() {
            let c = self.chars[self.pos];
            self.pos += 1;
            if c == quote {
                return Ok(out);
            }
            if c == '\\' {
                if self.pos == self.chars.len() {
                    return Err(());
                }
                out.push(self.read_escape_character()?);
            } else {
                out.push(c);
            }
        }
        Err(())
    }

    fn read_escape_character(&mut self) -> ParseResult<char> {
        let escaped = self.chars[self.pos];
        self.pos += 1;
        match escaped {
            'u' => {
                if self.pos + 4 > self.chars.len() {
                    return Err(());
                }
                let hex: String = self.chars[self.pos..self.pos + 4].iter().collect();
                self.pos += 4;
                // Integer.parseInt(hex,16) → (char) 截断
                let v = java_parse_int_radix(&hex, 16).ok_or(())?;
                Ok(char::from_u32((v as u16) as u32).unwrap_or('\u{FFFD}'))
            }
            't' => Ok('\t'),
            'b' => Ok('\u{8}'),
            'n' => Ok('\n'),
            'r' => Ok('\r'),
            'f' => Ok('\u{c}'),
            other => Ok(other),
        }
    }

    /// readLiteral: nextToInternal("{}[]/\\:,=;# \t\f") 截断 + null/true/false +
    /// 整数(0x 十六/前导 0 八进制) → Long → Int 收窄 → Double → 裸字符串。
    fn read_literal(&mut self) -> ParseResult<JsonValue> {
        let start = self.pos;
        const EXCLUDED: &str = "{}[]/\\:,=;# \t\u{c}";
        while self.pos < self.chars.len() {
            let c = self.chars[self.pos];
            if c == '\r' || c == '\n' || EXCLUDED.contains(c) {
                break;
            }
            self.pos += 1;
        }
        let literal: String = self.chars[start..self.pos].iter().collect();
        if literal.is_empty() {
            return Err(());
        }
        if literal.eq_ignore_ascii_case("null") {
            return Ok(JsonValue::Null);
        }
        if literal.eq_ignore_ascii_case("true") {
            return Ok(JsonValue::Bool(true));
        }
        if literal.eq_ignore_ascii_case("false") {
            return Ok(JsonValue::Bool(false));
        }
        if !literal.contains('.') {
            let (number, base) = if literal.starts_with("0x") || literal.starts_with("0X") {
                (&literal[2..], 16)
            } else if literal.starts_with('0') && literal.len() > 1 {
                (&literal[1..], 8)
            } else {
                (literal.as_str(), 10)
            };
            // Long.parseLong(number, base): 带符号/溢出失败落 Double 再落裸字符串
            if let Some(v) = java_parse_long_radix(number, base) {
                return Ok(if v <= i32::MAX as i64 && v >= i32::MIN as i64 {
                    JsonValue::Int(v as i32)
                } else {
                    JsonValue::Long(v)
                });
            }
        }
        if let Some(d) = java_parse_double(&literal) {
            return Ok(JsonValue::Double(d));
        }
        Ok(JsonValue::Str(literal))
    }
}

/// JSONArray(String): 只读首值, 尾部垃圾不检查; 非数组 → 异常。
fn parse_json_array(json: &str) -> ParseResult<Vec<JsonValue>> {
    let mut t = Tokener::new(json);
    match t.next_value()? {
        JsonValue::Array(v) => Ok(v),
        _ => Err(()),
    }
}

// ============================ CustomThemeCore (CustomThemeStore.kt:51-126) ============================

pub struct CustomThemeCore;

impl CustomThemeCore {
    /// toJson (:67-83): 8 字段固定 put 序, org.json 数值/转义语义。
    pub fn to_json(themes: &[CustomTheme]) -> String {
        let rows: Vec<String> = themes
            .iter()
            .map(|t| {
                format!(
                    "{{{}:{},{}:{},{}:{},{}:{},{}:{},{}:{},{}:{},{}:{}}}",
                    quote_json("id"),
                    quote_json(&t.id),
                    quote_json("name"),
                    quote_json(&t.name),
                    quote_json("primary"),
                    quote_json(&t.primary),
                    quote_json("secondary"),
                    quote_json(&t.secondary),
                    quote_json("tertiary"),
                    quote_json(&t.tertiary),
                    quote_json("surfaceHue"),
                    number_to_string(t.surface_hue),
                    quote_json("surfaceChroma"),
                    number_to_string(t.surface_chroma),
                    quote_json("createdAt"),
                    t.created_at,
                )
            })
            .collect();
        format!("[{}]", rows.join(","))
    }

    /// parse (:85-112): 整文档损坏 → 空列表; 非对象行跳过; id 空白跳过;
    /// 缺可选字段落默认值而非丢行。
    pub fn parse(json: &str) -> Vec<CustomTheme> {
        let Ok(values) = parse_json_array(json) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for row in &values {
            if !matches!(row, JsonValue::Object(_)) {
                continue;
            }
            let id = row.opt_string("id", "");
            if kotlin_is_blank(&id) {
                continue;
            }
            out.push(CustomTheme {
                id,
                name: row.opt_string("name", ""),
                primary: row.opt_string("primary", "#6750A4"),
                secondary: row.opt_string("secondary", "#625B71"),
                tertiary: row.opt_string("tertiary", "#7D5260"),
                surface_hue: row.opt_double("surfaceHue", DEFAULT_SURFACE_HUE),
                surface_chroma: row.opt_double("surfaceChroma", DEFAULT_SURFACE_CHROMA),
                created_at: row.opt_long("createdAt", 0),
            });
        }
        out
    }

    /// upsert (:115-118): 同 id 原位替换, 否则追加尾部。
    pub fn upsert(list: &mut Vec<CustomTheme>, theme: CustomTheme) {
        if let Some(slot) = list.iter_mut().find(|t| t.id == theme.id) {
            *slot = theme;
        } else {
            list.push(theme);
        }
    }

    /// delete (:121-122): removeAll 语义, 返回是否真的删了。
    pub fn delete(list: &mut Vec<CustomTheme>, id: &str) -> bool {
        let before = list.len();
        list.retain(|t| t.id != id);
        list.len() != before
    }

    /// getById (:124-125): firstOrNull。
    pub fn get_by_id(list: &[CustomTheme], id: &str) -> Option<CustomTheme> {
        list.iter().find(|t| t.id == id).cloned()
    }
}

/// CustomThemeStore Android 门面对位 (:132-181): SharedPreferences →
/// core PrefsStore 注入(custom_themes 文件实例, 键 custom_themes)。
/// changes Flow 监听归 wiring 批。
pub struct CustomThemeStore;

impl CustomThemeStore {
    fn load_all(prefs: &dyn PrefsStore) -> Vec<CustomTheme> {
        match prefs.get_string_opt(KEY_THEMES) {
            None => Vec::new(),
            Some(json) => CustomThemeCore::parse(&json),
        }
    }

    fn save_all(prefs: &mut dyn PrefsStore, themes: &[CustomTheme]) {
        prefs.put_string(KEY_THEMES, &CustomThemeCore::to_json(themes));
    }

    pub fn get_all(prefs: &dyn PrefsStore) -> Vec<CustomTheme> {
        Self::load_all(prefs)
    }

    pub fn get_by_id(prefs: &dyn PrefsStore, id: &str) -> Option<CustomTheme> {
        CustomThemeCore::get_by_id(&Self::load_all(prefs), id)
    }

    pub fn save(prefs: &mut dyn PrefsStore, theme: CustomTheme) {
        let mut list = Self::load_all(prefs);
        CustomThemeCore::upsert(&mut list, theme);
        Self::save_all(prefs, &list);
    }

    pub fn delete(prefs: &mut dyn PrefsStore, id: &str) -> bool {
        let mut list = Self::load_all(prefs);
        let removed = CustomThemeCore::delete(&mut list, id);
        if removed {
            Self::save_all(prefs, &list);
        }
        removed
    }
}

// ============================ CustomSchemeDeriver (CustomSchemeDeriver.kt:32-196) ============================

const SURFACE_CHROMA_MAX: f64 = 48.0;

/// 色相旋转模板法派生引擎 — 纯 Kotlin HSV 直译, 禁 android.graphics.Color。
pub struct CustomSchemeDeriver;

impl CustomSchemeDeriver {
    /// derive (:37-87)。
    pub fn derive(theme: &CustomTheme, is_dark: bool) -> WakeUpColorScheme {
        let template = if is_dark { dark_scheme() } else { light_scheme() };
        let primary_hue = hue_of_seed(&theme.primary, template.primary);
        let secondary_hue = hue_of_seed(&theme.secondary, template.secondary);
        let tertiary_hue = hue_of_seed(&theme.tertiary, template.tertiary);
        let surface_hue = Self::normalize_hue(theme.surface_hue);
        let surface_chroma =
            coerce_in_f64(theme.surface_chroma, 0.0, SURFACE_CHROMA_MAX) as f32 / 100.0;

        let derived_primary = derive_chromatic(template.primary, primary_hue);
        let derived_secondary = derive_chromatic(template.secondary, secondary_hue);
        let derived_tertiary = derive_chromatic(template.tertiary, tertiary_hue);

        let ch = |c: Color32, hue: f32| derive_chromatic(c, hue);
        let su = |c: Color32| derive_surface(c, surface_hue, surface_chroma);

        WakeUpColorScheme {
            primary: derived_primary,
            on_primary: adapt_on(derived_primary),
            primary_container: ch(template.primary_container, primary_hue),
            on_primary_container: ch(template.on_primary_container, primary_hue),
            secondary: derived_secondary,
            on_secondary: adapt_on(derived_secondary),
            secondary_container: ch(template.secondary_container, secondary_hue),
            on_secondary_container: ch(template.on_secondary_container, secondary_hue),
            tertiary: derived_tertiary,
            on_tertiary: adapt_on(derived_tertiary),
            tertiary_container: ch(template.tertiary_container, tertiary_hue),
            on_tertiary_container: ch(template.on_tertiary_container, tertiary_hue),
            background: su(template.background),
            on_background: su(template.on_background),
            surface: su(template.surface),
            on_surface: su(template.on_surface),
            surface_variant: su(template.surface_variant),
            on_surface_variant: su(template.on_surface_variant),
            surface_container_lowest: su(template.surface_container_lowest),
            surface_container_low: su(template.surface_container_low),
            surface_container: su(template.surface_container),
            surface_container_high: su(template.surface_container_high),
            surface_container_highest: su(template.surface_container_highest),
            outline: su(template.outline),
            outline_variant: su(template.outline_variant),
            scrim: template.scrim,
            error: template.error,
            on_error: template.on_error,
            error_container: template.error_container,
            on_error_container: template.on_error_container,
        }
    }

    /// rgbToHsv (:145-157): max/min 各自钳位后与原始通道比较; d<1e-6 → (0,s,max);
    /// 负 h 单次 +360(越界输入可产出 h>360, 源语义保留)。
    pub fn rgb_to_hsv(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
        let max = coerce_in_f32(kotlin_max(kotlin_max(r, g), b), 0.0, 1.0);
        let min = coerce_in_f32(kotlin_min(kotlin_min(r, g), b), 0.0, 1.0);
        let d = max - min;
        let s = if max <= 0.0 { 0.0 } else { d / max };
        if d < 1e-6 {
            return (0.0, s, max);
        }
        let h = if max == r {
            60.0 * (((g - b) / d) % 6.0)
        } else if max == g {
            60.0 * ((b - r) / d + 2.0)
        } else {
            60.0 * ((r - g) / d + 4.0)
        };
        (
            if h < 0.0 { h + 360.0 } else { h },
            coerce_in_f32(s, 0.0, 1.0),
            max,
        )
    }

    /// hsvToColor (:160-180): roundToInt 量化(floor(x+0.5))后 coerceIn(0,255)。
    pub fn hsv_to_color(h: f32, s: f32, v: f32) -> Color32 {
        let hh = Self::normalize_hue(h as f64);
        let ss = coerce_in_f32(s, 0.0, 1.0);
        let vv = coerce_in_f32(v, 0.0, 1.0);
        let c = vv * ss;
        let x = c * (1.0 - ((hh / 60.0) % 2.0 - 1.0).abs());
        let m = vv - c;
        let (r1, g1, b1) = if hh < 60.0 {
            (c, x, 0.0)
        } else if hh < 120.0 {
            (x, c, 0.0)
        } else if hh < 180.0 {
            (0.0, c, x)
        } else if hh < 240.0 {
            (0.0, x, c)
        } else if hh < 300.0 {
            (x, 0.0, c)
        } else {
            (c, 0.0, x)
        };
        let q = |t: f32| f32_round_to_int((t + m) * 255.0).clamp(0, 255) as u8;
        Color32::from_rgb(q(r1), q(g1), q(b1))
    }

    /// normalizeHue (:183-187): Double 域 fmod, NaN/Inf → 0; 负余数 +360(负零保留)。
    pub fn normalize_hue(h: f64) -> f32 {
        if h.is_nan() || h.is_infinite() {
            return 0.0;
        }
        let m = h % 360.0;
        (if m < 0.0 { m + 360.0 } else { m }) as f32
    }

    /// hueOf (:190-193): s<1e-4 → None。
    pub fn hue_of(c: Color32) -> Option<f32> {
        let (r, g, b) = compose_channels(c);
        let (h, s, _) = Self::rgb_to_hsv(r, g, b);
        if s < 1e-4 {
            None
        } else {
            Some(h)
        }
    }

    /// parseHex (:128-140) → Color32(不透明路径; 带 alpha 输入经预乘构造,
    /// 通道语义与 Compose Color(Int) 一致到 8bit)。
    pub fn parse_hex(hex: &str) -> Option<Color32> {
        Self::parse_hex_argb(hex).map(|argb| {
            let a = (argb >> 24) as u8;
            if a == 0xFF {
                color_from_argb(argb)
            } else {
                Color32::from_rgba_unmultiplied_const(
                    ((argb >> 16) & 0xFF) as u8,
                    ((argb >> 8) & 0xFF) as u8,
                    (argb & 0xFF) as u8,
                    a,
                )
            }
        })
    }

    /// parseHex 的 ARGB 位形态: trim → len 7/9 → '#' → Long.parseLong(body,16)
    /// → 6 位 or FF000000 → toInt 截断。
    pub fn parse_hex_argb(hex: &str) -> Option<u32> {
        let s = kotlin_trim(hex);
        if s.chars().count() != 7 && s.chars().count() != 9 {
            return None;
        }
        if !s.starts_with('#') {
            return None;
        }
        let body = &s[1..];
        let value = java_parse_long_radix(body, 16)?;
        let argb = if body.chars().count() == 6 {
            (0xFF00_0000i64 | value) as i32
        } else {
            value as i32
        };
        Some(argb as u32)
    }
}

/// Compose 8bit 通道 byte/255f。
fn compose_channels(c: Color32) -> (f32, f32, f32) {
    let [r, g, b, _] = c.to_array();
    (r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0)
}

/// deriveChromatic (:96-101): s<0.02 模板直通。
fn derive_chromatic(template_color: Color32, seed_hue: f32) -> Color32 {
    let (r, g, b) = compose_channels(template_color);
    let (_, s, v) = CustomSchemeDeriver::rgb_to_hsv(r, g, b);
    if s < 0.02 {
        return template_color;
    }
    CustomSchemeDeriver::hsv_to_color(seed_hue, s, v)
}

/// deriveSurface (:104-107)。
fn derive_surface(template_color: Color32, surface_hue: f32, surface_chroma: f32) -> Color32 {
    let (r, g, b) = compose_channels(template_color);
    let (_, _, v) = CustomSchemeDeriver::rgb_to_hsv(r, g, b);
    CustomSchemeDeriver::hsv_to_color(surface_hue, surface_chroma, v)
}

/// adaptOn (:110-111): luminance<0.5 → White else Black。
fn adapt_on(derived_base: Color32) -> Color32 {
    if deriver_luminance(derived_base) < 0.5 {
        Color32::WHITE
    } else {
        Color32::BLACK
    }
}

/// Color.luminance (:195): BT.601 f32 链。
fn deriver_luminance(c: Color32) -> f32 {
    let (r, g, b) = compose_channels(c);
    0.299 * r + 0.587 * g + 0.114 * b
}

/// hueOfSeed (:116-120)。
fn hue_of_seed(hex: &str, fallback: Color32) -> f32 {
    let Some(color) = CustomSchemeDeriver::parse_hex(hex) else {
        return hue_or_fallback(fallback);
    };
    match CustomSchemeDeriver::hue_of(color) {
        None => hue_or_fallback(fallback),
        Some(h) => h,
    }
}

/// hueOrFallback (:122-125): s<0.02 → 0。
fn hue_or_fallback(c: Color32) -> f32 {
    let (r, g, b) = compose_channels(c);
    let (h, s, _) = CustomSchemeDeriver::rgb_to_hsv(r, g, b);
    if s < 0.02 {
        0.0
    } else {
        h
    }
}

// ============================ 编辑器纯逻辑 (CustomThemeEditorScreen.kt) ============================

pub const ROLE_SEED_PRIMARY: &str = "seed_primary";
pub const ROLE_PRIMARY: &str = "primary";
pub const ROLE_SECONDARY: &str = "secondary";
pub const ROLE_TERTIARY: &str = "tertiary";
pub const ROLE_SURFACE: &str = "surface";

/// 草稿默认 (:100-113): id 空串(保存时生成), name = "主题 %d"
/// (strings.xml:987 theme_custom_default_name), createdAt = millis/1000。
/// AppClock.millis 以参数注入。
pub fn default_draft(next_theme_number: i32, now_millis: i64) -> CustomTheme {
    CustomTheme {
        id: String::new(),
        name: format!("主题 {next_theme_number}"),
        primary: "#7C4DFF".into(),
        secondary: "#546E7A".into(),
        tertiary: "#EF6C00".into(),
        surface_hue: 265.0,
        surface_chroma: 8.0,
        created_at: now_millis / 1000,
    }
}

/// 保存 (:283-284): id.ifBlank { UUID.randomUUID } — UUID 源注入。
pub fn save_draft(draft: &CustomTheme, uuid_source: &dyn Fn() -> String) -> CustomTheme {
    let mut out = draft.clone();
    if kotlin_is_blank(&out.id) {
        out.id = uuid_source();
    }
    out
}

/// parseHexChannel (:591-596): 第 i 通道原始 0-255 浮点(源缺陷保留 —
/// 未除 255 直接喂 rgbToHsv, 钳位后退化 HSV), 非法/长度不足回退 0。
pub fn parse_hex_channel(hex: &str, index: usize) -> f32 {
    let body = hex.strip_prefix('#').unwrap_or(hex);
    let chars: Vec<char> = body.chars().collect();
    if chars.len() >= index + 2 {
        let sub: String = chars[index..index + 2].iter().collect();
        java_parse_int_radix(&sub, 16).map(|v| v as f32).unwrap_or(0.0)
    } else {
        0.0
    }
}

/// hexAtHue (:585-588): hsvToColor 后 (channel*255).toInt() 截断 → "#%02X%02X%02X"。
pub fn hex_at_hue(hue: f64, saturation: f64, value: f64) -> String {
    let c = CustomSchemeDeriver::hsv_to_color(hue as f32, saturation as f32, value as f32);
    let (r, g, b) = compose_channels(c);
    let q = |x: f32| f32_to_int(x * 255.0) as u32 & 0xFF;
    format!("#{:02X}{:02X}{:02X}", q(r), q(g), q(b))
}

/// surfacePreviewHex (:581-582): chroma 钳 0-48 除 100, V=0.92。
pub fn surface_preview_hex(hue: f64, chroma: f64) -> String {
    hex_at_hue(hue, coerce_in_f64(chroma, 0.0, 48.0) / 100.0, 0.92)
}

/// 取色确认 (:330-355): 缺陷通道 → rgbToHsv → normalizeHue(Double 往返) →
/// 按角色落草稿。SURFACE 只取色相 + chroma 钳 4-12; SEED_PRIMARY 生成整套。
pub fn apply_picker_confirm(draft: &CustomTheme, role: &str, hex: &str) -> CustomTheme {
    let hr = parse_hex_channel(hex, 0);
    let gr = parse_hex_channel(hex, 2);
    let br = parse_hex_channel(hex, 4);
    let hsv = CustomSchemeDeriver::rgb_to_hsv(hr, gr, br);
    let seed_hue = CustomSchemeDeriver::normalize_hue(hsv.0 as f64) as f64;
    let mut out = draft.clone();
    match role {
        ROLE_PRIMARY => out.primary = hex.into(),
        ROLE_SECONDARY => out.secondary = hex.into(),
        ROLE_TERTIARY => out.tertiary = hex.into(),
        ROLE_SURFACE => {
            out.surface_hue = seed_hue;
            out.surface_chroma = coerce_in_f64(draft.surface_chroma, 4.0, 12.0);
        }
        ROLE_SEED_PRIMARY => {
            out.primary = hex.into();
            out.secondary = hex_at_hue(seed_hue + 40.0, 0.45, 0.45);
            out.tertiary = hex_at_hue(seed_hue - 40.0, 0.55, 0.50);
            out.surface_hue = seed_hue;
            out.surface_chroma = 8.0;
        }
        _ => {}
    }
    out
}

/// Random.Default 注入缝: randomDraft 依次取 3 个 nextFloat(p/s/t 色相)、
/// 1 个 nextFloat(surfaceHue)、1 个 nextDouble(chroma)。
pub trait EditorRng {
    fn next_float(&mut self) -> f32;
    fn next_double(&mut self) -> f64;
}

/// randomDraft (:566-578): copy 只动 5 字段。
pub fn random_draft(current: &CustomTheme, r: &mut dyn EditorRng) -> CustomTheme {
    let p_hue = r.next_float() * 360.0;
    let s_hue = r.next_float() * 360.0;
    let t_hue = r.next_float() * 360.0;
    let mut out = current.clone();
    out.primary = hex_at_hue(p_hue as f64, 0.70, 0.55);
    out.secondary = hex_at_hue(s_hue as f64, 0.40, 0.50);
    out.tertiary = hex_at_hue(t_hue as f64, 0.50, 0.55);
    out.surface_hue = (r.next_float() * 360.0) as f64;
    out.surface_chroma = 4.0 + r.next_double() * 8.0;
    out
}
