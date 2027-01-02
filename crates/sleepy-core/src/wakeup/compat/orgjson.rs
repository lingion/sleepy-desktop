//! org.json 兼容读取层 — WakeUpCompat.parseJson 走 JSONObject(text)/JSONArray(text)
//! 构造器语义(全消费, 单引号/裸键/尾逗号宽容), optString/optInt/opt 语义按 org.json。
//! 对位 sleepy-jw/src/orgjson.rs(jw-0 已搬副本, 本批独立持有, core 不依赖 jw)。
//! serde_json 的严格解析不满足这些宽容, 因此自带词法器。

use serde_json::{Map, Number, Value};

/// 对象键插入序树 — HashMap.put 语义: 重复键覆盖值但保持首插位置。
/// serde_json Map 默认 BTreeMap(字母序), keys() 丢失 JSON 文本插入序;
/// Parser 在 map.insert 处同步记录首插键序, java_hash_order 按本树装桶。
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

    pub fn array_items(&self) -> &[KeyOrder] {
        match self {
            KeyOrder::Array(items) => items,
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

/// JSONTokener.nextValue(): 单值解析, 尾随输入忽略。
pub fn next_value(input: &str) -> Option<Value> {
    let mut p = Parser {
        u: input.encode_utf16().collect(),
        i: 0,
        sidecar: false,
        root_order: None,
    };
    p.value()
}

/// next_value + 键插入序树(sidecar 开启)。
pub fn next_value_ordered(input: &str) -> Option<(Value, KeyOrder)> {
    let mut p = Parser {
        u: input.encode_utf16().collect(),
        i: 0,
        sidecar: true,
        root_order: None,
    };
    let value = p.value()?;
    Some((value, p.root_order.take().unwrap_or(KeyOrder::Leaf)))
}

/// JSONTokener(literal).nextValue() as? String。
pub fn next_string(input: &str) -> Option<String> {
    match next_value(input)? {
        Value::String(s) => Some(s),
        _ => None,
    }
}

/// new JSONObject(source) / new JSONArray(source): 要求全消费
/// (JSONTokener.nextClean() == 0), 尾随 <= U+0020 视为空白。
pub fn strict_value(input: &str) -> Option<Value> {
    let mut p = Parser {
        u: input.encode_utf16().collect(),
        i: 0,
        sidecar: false,
        root_order: None,
    };
    let value = p.value()?;
    p.skip_ws();
    (p.i == p.u.len()).then_some(value)
}

/// strict_value + 键插入序树(sidecar 开启)。
pub fn strict_value_ordered(input: &str) -> Option<(Value, KeyOrder)> {
    let mut p = Parser {
        u: input.encode_utf16().collect(),
        i: 0,
        sidecar: true,
        root_order: None,
    };
    let value = p.value()?;
    p.skip_ws();
    if p.i != p.u.len() {
        return None;
    }
    Some((value, p.root_order.take().unwrap_or(KeyOrder::Leaf)))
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

/// org.json opt(key).toString() / optString 标量强转面(安卓 API35 生产口径,
/// vts-fold 批收口): String 原样; Null → "null"; Bool → "true"/"false";
/// Number 整数原样, Double 走 Double.toString(JDK17 legacy FloatingDecimal,
/// 保留 ".0"/"-0.0"/"1.0E21" — 与容器内 numberToString 区分, 标量面才保留);
/// 容器 → 紧凑 JSON(插入序由 KeyOrder 给出, 无 sidecar 退化 serde Map 遍历序,
/// 数字 numberToString, 字符串 android_quote)。与 ordered_value_to_string
/// 同一单点(本函数 = Leaf 序便捷入口)。
/// 标量 Double 面对位 sleepy-jw orgjson.rs AndroidValue::get_string(:289-298);
/// 容器面对位 java_to_string/write_to(:307-346) + number_to_string_double(:357)。
pub fn value_to_string(value: &Value) -> String {
    ordered_value_to_string(value, &KeyOrder::Leaf)
}

/// JSONObject.toString / JSONArray.toString / optString(安卓 API35 生产面):
/// 标量 String 原样、Number 走 Double.toString、Bool/Null 对位文本; 容器紧凑
/// 文本, 键序由 KeyOrder 给出(Parser sidecar 记录的插入序), 容器内数字
/// numberToString、字符串 android_quote。与 sleepy-jw orgjson.rs
/// AndroidValue::get_string(标量) + java_to_string/write_to(容器) 对位;
/// 键序经 sidecar 外置而非 AndroidValue 内嵌。
pub fn ordered_value_to_string(value: &Value, order: &KeyOrder) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Null => "null".into(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => scalar_number_to_string(n),
        other => value_to_string_ordered(other, order),
    }
}

/// optString 标量 Number 面: 整数原样; Double → Double.toString
/// (非 numberToString — 容器序列化才走 numberToString, 标量强转保留 ".0")。
/// 对位 sleepy-jw orgjson.rs AndroidValue::get_string 的 Double 分支。
fn scalar_number_to_string(n: &Number) -> String {
    if n.is_f64() {
        to_java_format_string(n.as_f64().unwrap())
    } else {
        n.to_string()
    }
}

/// 容器/数组元素序列化单点(JSONStringer.value 面): 对象按 order 的 Object
/// 条目序(Leaf/缺失段退化 serde 遍历序), 字符串 android_quote(带引号),
/// 数字 numberToString。与 optString 面(顶层 String 裸串)区分 — 数组元素/
/// 对象值序列化必须带引号, 对位 sleepy-jw write_to。
pub fn value_to_string_ordered(value: &Value, order: &KeyOrder) -> String {
    match value {
        Value::Null => "null".into(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => number_to_string(n),
        Value::String(s) => android_quote(s),
        Value::Array(items) => {
            let orders = order.array_items();
            let mut out = String::from("[");
            for (i, v) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(&value_to_string_ordered(
                    v,
                    orders.get(i).unwrap_or(&KeyOrder::Leaf),
                ));
            }
            out.push(']');
            out
        }
        Value::Object(map) => {
            let mut out = String::from("{");
            let entries = order.object_entries();
            if entries.is_empty() && !map.is_empty() {
                for (i, (k, v)) in map.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    out.push_str(&android_quote(k));
                    out.push(':');
                    out.push_str(&value_to_string_ordered(v, &KeyOrder::Leaf));
                }
            } else {
                let mut first = true;
                for (k, child) in entries {
                    let Some(v) = map.get(k) else { continue };
                    if !first {
                        out.push(',');
                    }
                    first = false;
                    out.push_str(&android_quote(k));
                    out.push(':');
                    out.push_str(&value_to_string_ordered(v, child));
                }
            }
            out.push('}');
            out
        }
    }
}

/// JSONObject.numberToString(Number) 的 Double 分支(checkDouble → -0 特判 →
/// longValue 精确回环), 逐字对位 sleepy-jw orgjson.rs:357。
fn number_to_string_double(d: f64) -> String {
    if !d.is_finite() {
        panic!("Forbidden numeric value: {d}");
    }
    if d == 0.0 && d.is_sign_negative() {
        return "-0".into();
    }
    let l = d as i64;
    if (l as f64) == d {
        return l.to_string();
    }
    java_dtoa_to_java_format_string(d)
}

/// serde Number → numberToString: 整数原样; 浮点走 Double 分支
/// (serde arbitrary_precision 未启用, 浮点恒有 f64 表示)。
fn number_to_string(n: &Number) -> String {
    if n.is_f64() {
        number_to_string_double(n.as_f64().unwrap())
    } else {
        n.to_string()
    }
}

/// JSONObject.quote(String)(安卓生产面): '/' 恒转义, U+2028/2029 不转义,
/// 控制字符 \u00xx 小写。逐字对位 sleepy-jw orgjson.rs android_quote 段。
pub fn android_quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    android_quote_into(s, &mut out);
    out
}

fn android_quote_into(s: &str, out: &mut String) {
    android_quote_u16_into(&s.encode_utf16().collect::<Vec<u16>>(), out)
}

/// JSONStringer.string(String)(安卓生产面)。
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
            c => out.push(char::from_u32(c as u32).unwrap_or(char::REPLACEMENT_CHARACTER)),
        }
    }
    out.push('"');
}

/// JSONObject.optString(key) 安卓 API35 生产面: 缺失 → "";
/// 显式 JSON null → NULL.toString()="null"(JVM org.json 测试面才回 "");
/// 非字符串经 value_to_string。双 oracle 见 audit-optstring-null.md §1。
/// 无 KeyOrder 入口(容器键序退化 serde Map 遍历序); 保序消费点用
/// opt_string_ordered。
pub fn opt_string(map: &Map<String, Value>, key: &str) -> String {
    match map.get(key) {
        None => String::new(),
        Some(v) => value_to_string(v),
    }
}

/// JSONObject.optString(key)(安卓 API35 生产面, 保序): 缺失 → "";
/// 其余经 ordered_value_to_string(该键 KeyOrder child) — 容器插入序紧凑文本,
/// 标量 Double.toString。vts-fold 批保序消费点单点。
pub fn opt_string_ordered(map: &Map<String, Value>, order: &KeyOrder, key: &str) -> String {
    match map.get(key) {
        None => String::new(),
        Some(v) => ordered_value_to_string(v, order.child(&[key]).unwrap_or(&KeyOrder::Leaf)),
    }
}

/// JSON.toLong(Value) (安卓 org.json): Number → longValue (Double 向零截断,
/// NaN→0, 越界饱和); String → (long) Double.parseDouble; 其余 (Bool/Null/容器) → None。
pub fn to_long(value: &Value) -> Option<i64> {
    match value {
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                Some(i)
            } else if let Some(u) = n.as_u64() {
                Some(u as i64)
            } else {
                n.as_f64().map(java_double_to_long)
            }
        }
        Value::String(s) => android_java_double_value_of(s).map(java_double_to_long),
        _ => None,
    }
}

/// JSONObject.optLong(key, fallback): 缺失/类型不可转 → fallback。
pub fn opt_long(map: &Map<String, Value>, key: &str, fallback: i64) -> i64 {
    map.get(key).and_then(to_long).unwrap_or(fallback)
}

/// Java (long)double 窄化: NaN→0, 越界饱和到 Long 边界, 向零截断。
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

/// JSONObject.isNull(key): 缺失或值为 NULL。
pub fn is_null(map: &Map<String, Value>, key: &str) -> bool {
    matches!(map.get(key), None | Some(Value::Null))
}

/// JSONArray.optJSONObject(i): 非对象 → None。
pub fn opt_object_at(items: &[Value], i: usize) -> Option<&Map<String, Value>> {
    items.get(i)?.as_object()
}

/// JSONArray.optJSONArray(i): 非数组 → None。
pub fn opt_array_at(items: &[Value], i: usize) -> Option<&Vec<Value>> {
    items.get(i)?.as_array()
}

/// JSONObject.optJSONObject(key)。
pub fn opt_object<'a>(map: &'a Map<String, Value>, key: &str) -> Option<&'a Map<String, Value>> {
    map.get(key)?.as_object()
}

/// JSONObject.optJSONArray(key)。
pub fn opt_array<'a>(map: &'a Map<String, Value>, key: &str) -> Option<&'a Vec<Value>> {
    map.get(key)?.as_array()
}

struct Parser {
    u: Vec<u16>,
    i: usize,
    sidecar: bool,
    root_order: Option<KeyOrder>,
}

impl Parser {
    fn finish(&mut self, order: KeyOrder) {
        if self.sidecar {
            self.root_order = Some(order);
        }
    }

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
        // 首插键序(HashMap.put 语义): 重复键覆盖值但保持首插位置。
        let mut entries: Vec<(String, KeyOrder)> = Vec::new();
        self.skip_ws();
        if self.peek() == Some(u16::from(b'}')) {
            self.i += 1;
            self.finish(KeyOrder::Object(entries));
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
            let child_order = self.root_order.take().unwrap_or(KeyOrder::Leaf);
            let key = key.trim().to_string();
            map.insert(key.clone(), value);
            if let Some(slot) = entries.iter_mut().find(|(k, _)| *k == key) {
                slot.1 = child_order;
            } else {
                entries.push((key, child_order));
            }
            self.skip_ws();
            match self.bump()? {
                c if c == u16::from(b',') => {
                    self.skip_ws();
                    // org.json tolerates a trailing comma before '}'.
                    if self.peek() == Some(u16::from(b'}')) {
                        self.i += 1;
                        self.finish(KeyOrder::Object(entries));
                        return Some(Value::Object(map));
                    }
                }
                c if c == u16::from(b'}') => {
                    self.finish(KeyOrder::Object(entries));
                    return Some(Value::Object(map));
                }
                _ => return None,
            }
        }
    }

    fn array(&mut self) -> Option<Value> {
        self.i += 1; // '['
        let mut out = Vec::new();
        let mut items: Vec<KeyOrder> = Vec::new();
        self.skip_ws();
        if self.peek() == Some(u16::from(b']')) {
            self.i += 1;
            self.finish(KeyOrder::Array(items));
            return Some(Value::Array(out));
        }
        loop {
            out.push(self.value()?);
            items.push(self.root_order.take().unwrap_or(KeyOrder::Leaf));
            self.skip_ws();
            match self.bump()? {
                c if c == u16::from(b',') => {
                    self.skip_ws();
                    if self.peek() == Some(u16::from(b']')) {
                        self.i += 1;
                        self.finish(KeyOrder::Array(items));
                        return Some(Value::Array(out));
                    }
                }
                c if c == u16::from(b']') => {
                    self.finish(KeyOrder::Array(items));
                    return Some(Value::Array(out));
                }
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

// ===== container-fold 批最小移植段(2026-12-14) =====
// java_dtoa: JDK17 Double.toString 忠实直译, 逐字节复制自
// sleepy-jw/src/parsers/sg_bridge/java_dtoa.rs(sg-bridge 批 833 值双源
// sweep 零分歧验收版), 该文件自包含零依赖可整份复制。
// core 禁依赖 sleepy-jw(依赖方向 jw→core), 按 controller container-fold
// brief 义务 3 在 core compat orgjson 内自持副本。
// 收敛账: 本段与 jw 副本收敛归属控制器已有条目(sg-bridge dtoa 直译),
// 统一时以 core 侧为单点、jw 改引(或控制器裁决), 见 task-container-fold-report。

/// Double.toString 入口(与 jw sg_bridge::java_dtoa::to_java_format_string
/// 同名同实现; core 侧独立命名以避让复制段内的私有函数)。
fn java_dtoa_to_java_format_string(d: f64) -> String {
    to_java_format_string(d)
}
// JDK 17 `Double.toString` 忠实直译(legacy FloatingDecimal, 非最短往返)。
//
// 真源: OpenJDK 17 `jdk.internal.math.FloatingDecimal` 与
// `jdk.internal.math.FDBigInteger`(Temurin 17.0.18 `lib/src.zip`,
// 证据路径 /tmp/sg_bridge_oracle/jdk17-src/)。
//
// 为什么不是最短往返: 基线运行时是 JDK 17 旧算法, `dtoa` 在某些量级会
// 打印比最短往返多一位的十进制数字(实测 833 值双源 sweep 中 27 个唯一
// bits 分叉, 例如 5e-324 打印 `4.9E-324`, -4.466300774521211e16 打印
// `-4.4663007745212112E16`)。1:1 契约下旧算法即真源, 最短往返属发明行为。
// 分叉清单: /tmp/sg_bridge_oracle/dtoa_divergence_rows.txt。
//
// 直译纪律: 每条方法的 Rust 函数名与 Java 原名一一对应, 注释标 Java 行号
// 区间; Java int/long 算术一律用 i32/i64 wrapping_*(Rust release 不回绕,
// debug 会 panic, 必须显式 wrapping), 位模式经 u32/u64 中转。

// ===== DoubleConsts / FloatingDecimal 常量(FloatingDecimal.java:36-52) =====
const EXP_SHIFT: i32 = 52;
const FRACT_HOB: u64 = 1u64 << EXP_SHIFT;
const EXP_ONE: u64 = 1023u64 << EXP_SHIFT;
const SIGNIF_BIT_MASK: u64 = (1u64 << 52) - 1;
const EXP_BIT_MASK: u64 = 0x7FFu64 << 52;
const SIGN_BIT_MASK: u64 = 1u64 << 63;
const EXP_BIAS: i32 = 1023;
const MAX_SMALL_BIN_EXP: i32 = 62;
const MIN_SMALL_BIN_EXP: i32 = -(63 / 3);

// FDBigInteger.java:90-118 long5pow(27 项, 5^0..5^26)
const LONG_5_POW: [i64; 27] = [
    1,
    5,
    25,
    125,
    625,
    3125,
    15625,
    78125,
    390625,
    1953125,
    9765625,
    48828125,
    244140625,
    1220703125,
    6103515625,
    30517578125,
    152587890625,
    762939453125,
    3814697265625,
    19073486328125,
    95367431640625,
    476837158203125,
    2384185791015625,
    11920928955078125,
    59604644775390625,
    298023223876953125,
    1490116119384765625,
];

// FDBigInteger.java:119-134 small5pow(14 项, 5^0..5^13)
const SMALL_5_POW: [i32; 14] = [
    1, 5, 25, 125, 625, 3125, 15625, 78125, 390625, 1953125, 9765625, 48828125, 244140625,
    1220703125,
];

// FloatingDecimal.java:865-872 insignificantDigitsNumber
const INSIGNIFICANT_DIGITS_NUMBER: [i32; 64] = [
    0, 0, 0, 0, 1, 1, 1, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 5, 5, 5, 6, 6, 6, 6, 7, 7, 7, 8, 8, 8, 9, 9,
    9, 9, 10, 10, 10, 11, 11, 11, 12, 12, 12, 12, 13, 13, 13, 14, 14, 14, 15, 15, 15, 15, 16, 16,
    16, 17, 17, 17, 18, 18, 18, 19,
];

// FloatingDecimal.java:875-903 N_5_BITS(约 ceil(log2(5^i)))
const N_5_BITS: [i32; 27] = [
    0, 3, 5, 7, 10, 12, 14, 17, 19, 21, 24, 26, 28, 31, 33, 35, 38, 40, 42, 45, 47, 49, 52, 54, 56,
    59, 61,
];

// FDBigInteger.java:74 MAX_FIVE_POW = 340
const MAX_FIVE_POW: i32 = 340;

/// `Double.toString(d)` 的有限值分支(FloatingDecimal.toJavaFormatString)。
/// NaN 与 ±Infinity 由 org.json 面 checkDouble 在到达本函数前拒绝, 这里仍
/// 给出与 Java 一致的字面量, 便于独立单测。
pub fn to_java_format_string(d: f64) -> String {
    let d_bits = d.to_bits();
    let is_negative = (d_bits & SIGN_BIT_MASK) != 0;
    let mut fract_bits = d_bits & SIGNIF_BIT_MASK;
    let mut bin_exp = ((d_bits & EXP_BIT_MASK) >> EXP_SHIFT) as i32;

    // FloatingDecimal.getBinaryToASCIIConverter:1749-1787
    if bin_exp == 0x7FF {
        if fract_bits == 0 {
            return if is_negative {
                "-Infinity".into()
            } else {
                "Infinity".into()
            };
        }
        return "NaN".into();
    }
    let n_significant_bits: i32;
    if bin_exp == 0 {
        if fract_bits == 0 {
            return if is_negative {
                "-0.0".into()
            } else {
                "0.0".into()
            };
        }
        let leading_zeros = fract_bits.leading_zeros() as i32;
        let shift = leading_zeros - (63 - EXP_SHIFT);
        fract_bits = fract_bits.wrapping_shl(shift as u32);
        bin_exp = 1 - shift;
        n_significant_bits = 64 - leading_zeros;
    } else {
        fract_bits |= FRACT_HOB;
        n_significant_bits = EXP_SHIFT + 1;
    }
    bin_exp -= EXP_BIAS;

    let mut buf = BinaryToAsciiBuffer {
        is_negative,
        ..BinaryToAsciiBuffer::new()
    };
    buf.dtoa(bin_exp, fract_bits, n_significant_bits, true);
    buf.to_java_format_string()
}

/// FloatingDecimal.BinaryToASCIIBuffer(259-975); digits 容量 20 与 Java 一致。
struct BinaryToAsciiBuffer {
    is_negative: bool,
    dec_exponent: i32,
    first_digit_index: usize,
    n_digits: usize,
    digits: [char; 20],
    rounded_up: bool,
    exact: bool,
}

impl BinaryToAsciiBuffer {
    fn new() -> Self {
        Self {
            is_negative: false,
            dec_exponent: 0,
            first_digit_index: 0,
            n_digits: 0,
            digits: ['0'; 20],
            rounded_up: false,
            exact: false,
        }
    }

    /// FloatingDecimal.java:367-422 developLongDigits。
    /// insignificantDigits != 0 时先按 pow10 截断并四舍五入(残留位),
    /// 然后逐位除 10 得到 digits, Java 用 decExponent 计数进位。
    fn develop_long_digits(&mut self, mut dec_exponent: i32, mut lvalue: u64, insignificant: i32) {
        if insignificant != 0 {
            // pow10 = 5^i << i; Java long 运算可能溢出, 与基线一致用 wrapping。
            let pow10 =
                (LONG_5_POW[insignificant as usize] as u64).wrapping_shl(insignificant as u32);
            let residue = lvalue % pow10;
            lvalue /= pow10;
            dec_exponent += insignificant;
            if residue >= (pow10 >> 1) {
                lvalue = lvalue.wrapping_add(1);
            }
        }
        let mut digitno = self.digits.len() - 1;
        // Java 用有符号 long 比较 lvalue <= Integer.MAX_VALUE, lvalue 恒 > 0。
        if lvalue <= i32::MAX as u64 {
            let mut ivalue = lvalue as i32;
            let mut c = ivalue % 10;
            ivalue /= 10;
            while c == 0 {
                dec_exponent += 1;
                c = ivalue % 10;
                ivalue /= 10;
            }
            while ivalue != 0 {
                self.digits[digitno] = (b'0' + c as u8) as char;
                digitno -= 1;
                dec_exponent += 1;
                c = ivalue % 10;
                ivalue /= 10;
            }
            self.digits[digitno] = (b'0' + c as u8) as char;
        } else {
            let mut c = (lvalue % 10) as i32;
            lvalue /= 10;
            while c == 0 {
                dec_exponent += 1;
                c = (lvalue % 10) as i32;
                lvalue /= 10;
            }
            while lvalue != 0 {
                self.digits[digitno] = (b'0' + c as u8) as char;
                digitno -= 1;
                dec_exponent += 1;
                c = (lvalue % 10) as i32;
                lvalue /= 10;
            }
            self.digits[digitno] = (b'0' + c as u8) as char;
        }
        self.dec_exponent = dec_exponent + 1;
        self.first_digit_index = digitno;
        self.n_digits = self.digits.len() - digitno;
    }

    /// FloatingDecimal.java:788-806 roundup。
    fn roundup(&mut self) {
        let mut i = self.first_digit_index + self.n_digits - 1;
        let mut q = self.digits[i];
        if q == '9' {
            while q == '9' && i > self.first_digit_index {
                self.digits[i] = '0';
                i -= 1;
                q = self.digits[i];
            }
            if q == '9' {
                self.dec_exponent += 1;
                self.digits[self.first_digit_index] = '1';
                return;
            }
        }
        self.digits[i] = char::from_u32(q as u32 + 1).unwrap();
        self.rounded_up = true;
    }

    /// FloatingDecimal.java:819-835 estimateDecExp。
    /// 用 double 位运算估计 decExp, 是旧算法的精确起点, 必须逐位复刻。
    // approx_constant: 基线 JDK17 jdk/internal/math/FloatingDecimal.java:821 原文写的就是截断字面量
    // 0.301029995663981(位模式 0x3fd34413509f79fb), 与 f64::consts::LOG10_2(0x3fd34413509f79ff)
    // 差 4 个 ulp; 换成常量会改变 decExp 估计, 所以保留原字面量。
    #[allow(clippy::approx_constant)]
    fn estimate_dec_exp(fract_bits: u64, bin_exp: i32) -> i32 {
        let d2 = f64::from_bits(EXP_ONE | (fract_bits & SIGNIF_BIT_MASK));
        let d = (d2 - 1.5) * 0.289529654 + 0.176091259 + (bin_exp as f64) * 0.301029995663981;
        let d_bits = d.to_bits();
        let exponent = (((d_bits & EXP_BIT_MASK) >> EXP_SHIFT) as i32) - EXP_BIAS;
        let is_negative = (d_bits & SIGN_BIT_MASK) != 0;
        if (0..52).contains(&exponent) {
            let mask = SIGNIF_BIT_MASK >> exponent;
            let r = (((d_bits & SIGNIF_BIT_MASK) | FRACT_HOB)
                >> (EXP_SHIFT as u32 - exponent as u32)) as i32;
            if is_negative {
                if (mask & d_bits) == 0 {
                    -r
                } else {
                    -r - 1
                }
            } else {
                r
            }
        } else if exponent < 0 {
            if (d_bits & !SIGN_BIT_MASK) == 0 {
                0
            } else if is_negative {
                -1
            } else {
                0
            }
        } else {
            // exponent >= 52: (int) d 截断
            d as i32
        }
    }

    /// FloatingDecimal.java:851-856 insignificantDigitsForPow2。
    fn insignificant_digits_for_pow2(p2: i32) -> i32 {
        if p2 > 1 && (p2 as usize) < INSIGNIFICANT_DIGITS_NUMBER.len() {
            INSIGNIFICANT_DIGITS_NUMBER[p2 as usize]
        } else {
            0
        }
    }

    /// FloatingDecimal.java:424-781 dtoa(兼容格式)。
    /// fract_bits 已归一化(高位 1 置位), 全程 u64/i32/i64 wrapping 复刻
    /// Java 的溢出回绕语义。
    fn dtoa(
        &mut self,
        bin_exp: i32,
        mut fract_bits: u64,
        n_significant_bits: i32,
        is_compatible_format: bool,
    ) {
        let tail_zeros = fract_bits.trailing_zeros() as i32;
        let n_fract_bits = EXP_SHIFT + 1 - tail_zeros;
        self.rounded_up = false;
        self.exact = false;

        let n_tiny_bits = (n_fract_bits - bin_exp - 1).max(0);
        if (MIN_SMALL_BIN_EXP..=MAX_SMALL_BIN_EXP).contains(&bin_exp)
            && (n_tiny_bits as usize) < LONG_5_POW.len()
            && (n_fract_bits + N_5_BITS[n_tiny_bits as usize]) < 64
            && n_tiny_bits == 0
        {
            let insignificant = if bin_exp > n_significant_bits {
                Self::insignificant_digits_for_pow2(bin_exp - n_significant_bits - 1)
            } else {
                0
            };
            if bin_exp >= EXP_SHIFT {
                fract_bits = fract_bits.wrapping_shl((bin_exp - EXP_SHIFT) as u32);
            } else {
                fract_bits >>= (EXP_SHIFT - bin_exp) as u32;
            }
            self.develop_long_digits(0, fract_bits, insignificant);
            return;
        }

        let mut dec_exp = Self::estimate_dec_exp(fract_bits, bin_exp);
        let b5 = (-dec_exp).max(0);
        let mut b2 = b5 + n_tiny_bits + bin_exp;
        let s5 = dec_exp.max(0);
        let mut s2 = s5 + n_tiny_bits;
        let m5 = b5;
        let mut m2 = b2 - n_significant_bits;

        fract_bits >>= tail_zeros as u32;
        b2 -= n_fract_bits - 1;
        let common2factor = b2.min(s2);
        b2 -= common2factor;
        s2 -= common2factor;
        m2 -= common2factor;
        if n_fract_bits == 1 {
            m2 -= 1;
        }
        if m2 < 0 {
            b2 -= m2;
            s2 -= m2;
            m2 = 0;
        }

        let bbits = n_fract_bits
            + b2
            + if (b5 as usize) < N_5_BITS.len() {
                N_5_BITS[b5 as usize]
            } else {
                b5 * 3
            };
        let ten_sbits = s2
            + 1
            + if ((s5 + 1) as usize) < N_5_BITS.len() {
                N_5_BITS[(s5 + 1) as usize]
            } else {
                (s5 + 1) * 3
            };

        let mut low;
        let mut high;
        let low_digit_difference: i64;
        let mut ndigit = 0usize;

        if bbits < 64 && ten_sbits < 64 {
            if bbits < 32 && ten_sbits < 32 {
                // Java int 算术(32 位回绕)。
                let mut b = ((fract_bits as i32).wrapping_mul(SMALL_5_POW[b5 as usize]))
                    .wrapping_shl(b2 as u32);
                let s = SMALL_5_POW[s5 as usize].wrapping_shl(s2 as u32);
                let mut m = SMALL_5_POW[m5 as usize].wrapping_shl(m2 as u32);
                let tens = s.wrapping_mul(10);
                let mut q = b / s;
                b = 10i32.wrapping_mul(b % s);
                m = m.wrapping_mul(10);
                low = b < m;
                high = b.wrapping_add(m) > tens;
                if q == 0 && !high {
                    dec_exp -= 1;
                } else {
                    self.digits[ndigit] = (b'0' + q as u8) as char;
                    ndigit += 1;
                }
                if !is_compatible_format || !(-3..8).contains(&dec_exp) {
                    high = false;
                    low = false;
                }
                while !low && !high {
                    q = b / s;
                    b = 10i32.wrapping_mul(b % s);
                    m = m.wrapping_mul(10);
                    if m > 0 {
                        low = b < m;
                        high = b.wrapping_add(m) > tens;
                    } else {
                        low = true;
                        high = true;
                    }
                    self.digits[ndigit] = (b'0' + q as u8) as char;
                    ndigit += 1;
                }
                low_digit_difference = (b.wrapping_shl(1).wrapping_sub(tens)) as i64;
                self.exact = b == 0;
            } else {
                let mut b = (fract_bits as i64)
                    .wrapping_mul(LONG_5_POW[b5 as usize])
                    .wrapping_shl(b2 as u32);
                let s = LONG_5_POW[s5 as usize].wrapping_shl(s2 as u32);
                let mut m = LONG_5_POW[m5 as usize].wrapping_shl(m2 as u32);
                let tens = s.wrapping_mul(10);
                let mut q = (b / s) as i32;
                b = 10i64.wrapping_mul(b % s);
                m = m.wrapping_mul(10);
                low = b < m;
                high = b.wrapping_add(m) > tens;
                if q == 0 && !high {
                    dec_exp -= 1;
                } else {
                    self.digits[ndigit] = (b'0' + q as u8) as char;
                    ndigit += 1;
                }
                if !is_compatible_format || !(-3..8).contains(&dec_exp) {
                    high = false;
                    low = false;
                }
                while !low && !high {
                    q = (b / s) as i32;
                    b = 10i64.wrapping_mul(b % s);
                    m = m.wrapping_mul(10);
                    if m > 0 {
                        low = b < m;
                        high = b.wrapping_add(m) > tens;
                    } else {
                        low = true;
                        high = true;
                    }
                    self.digits[ndigit] = (b'0' + q as u8) as char;
                    ndigit += 1;
                }
                low_digit_difference = b.wrapping_shl(1).wrapping_sub(tens);
                self.exact = b == 0;
            }
        } else {
            let mut sval = FdBigInteger::value_of_pow52(s5, s2);
            let shift_bias = sval.get_normalization_bias();
            sval = sval.left_shift(shift_bias);
            let mut bval = FdBigInteger::value_of_mul_pow52(fract_bits as i64, b5, b2 + shift_bias);
            let mut mval = FdBigInteger::value_of_pow52(m5 + 1, m2 + shift_bias + 1);
            let tens_val = FdBigInteger::value_of_pow52(s5 + 1, s2 + shift_bias + 1);

            let mut q = bval.quo_rem_iteration(&sval);
            low = bval.cmp(&mval) < 0;
            high = tens_val.add_and_cmp(&bval, &mval) <= 0;
            if q == 0 && !high {
                dec_exp -= 1;
            } else {
                self.digits[ndigit] = (b'0' + q as u8) as char;
                ndigit += 1;
            }
            if !is_compatible_format || !(-3..8).contains(&dec_exp) {
                high = false;
                low = false;
            }
            while !low && !high {
                q = bval.quo_rem_iteration(&sval);
                mval = mval.mult_by_10();
                low = bval.cmp(&mval) < 0;
                high = tens_val.add_and_cmp(&bval, &mval) <= 0;
                self.digits[ndigit] = (b'0' + q as u8) as char;
                ndigit += 1;
            }
            if high && low {
                bval = bval.left_shift(1);
                low_digit_difference = bval.cmp(&tens_val) as i64;
            } else {
                low_digit_difference = 0;
            }
            self.exact = bval.cmp(&FdBigInteger::ZERO) == 0;
        }

        self.dec_exponent = dec_exp + 1;
        self.first_digit_index = 0;
        self.n_digits = ndigit;
        if high {
            if low {
                if low_digit_difference == 0 {
                    if (self.digits[self.first_digit_index + self.n_digits - 1] as u32 & 1) != 0 {
                        self.roundup();
                    }
                } else if low_digit_difference > 0 {
                    self.roundup();
                }
            } else {
                self.roundup();
            }
        }
    }

    /// FloatingDecimal.java:905-973 getChars → toJavaFormatString。
    /// 1..7 用定点, -2..0 用 0.00x, 其余 d.dddEn(指数无 '+' 前缀)。
    fn to_java_format_string(&self) -> String {
        let mut out = String::with_capacity(26);
        if self.is_negative {
            out.push('-');
        }
        let digits = &self.digits[self.first_digit_index..self.first_digit_index + self.n_digits];
        let dec_exponent = self.dec_exponent;
        let n_digits = self.n_digits;
        if dec_exponent > 0 && dec_exponent < 8 {
            let char_length = n_digits.min(dec_exponent as usize);
            out.extend(&digits[..char_length]);
            if char_length < dec_exponent as usize {
                for _ in 0..(dec_exponent as usize - char_length) {
                    out.push('0');
                }
                out.push('.');
                out.push('0');
            } else {
                out.push('.');
                if char_length < n_digits {
                    out.extend(&digits[char_length..]);
                } else {
                    out.push('0');
                }
            }
        } else if dec_exponent <= 0 && dec_exponent > -3 {
            out.push('0');
            out.push('.');
            for _ in 0..(-dec_exponent) {
                out.push('0');
            }
            out.extend(digits);
        } else {
            out.push(digits[0]);
            out.push('.');
            if n_digits > 1 {
                out.extend(&digits[1..]);
            } else {
                out.push('0');
            }
            out.push('E');
            let e = if dec_exponent <= 0 {
                out.push('-');
                -dec_exponent + 1
            } else {
                dec_exponent - 1
            };
            out.push_str(&e.to_string());
        }
        out
    }
}

/// FDBigInteger(FDBigInteger.java): data 为 little-endian u32 字,
/// offset 表示低位省略的零字数。与 Java 一样保留 `n_words` 边界,
/// quoRemIteration 的修正循环依赖这些细节。
#[derive(Clone)]
struct FdBigInteger {
    data: Vec<u32>,
    offset: usize,
    n_words: usize,
}

impl FdBigInteger {
    const ZERO: Self = Self {
        data: Vec::new(),
        offset: 0,
        n_words: 0,
    };

    /// FDBigInteger(int[] data, int offset), :198-203。
    fn new(data: Vec<u32>, offset: usize) -> Self {
        let mut this = Self {
            n_words: data.len(),
            data,
            offset,
        };
        this.trim_leading_zeros();
        this
    }

    /// FDBigInteger.trimLeadingZeros, :382-394。
    fn trim_leading_zeros(&mut self) {
        while self.n_words > 0 && self.data[self.n_words - 1] == 0 {
            self.n_words -= 1;
        }
        if self.n_words == 0 {
            self.offset = 0;
        }
        self.data.truncate(self.n_words);
    }

    /// FDBigInteger.valueOfPow52, :263-285。
    fn value_of_pow52(p5: i32, p2: i32) -> Self {
        if p5 == 0 {
            return Self::value_of_pow2(p2);
        }
        if p2 == 0 {
            return Self::big5pow(p5);
        }
        if (p5 as usize) < SMALL_5_POW.len() {
            let pow5 = SMALL_5_POW[p5 as usize];
            let wordcount = (p2 >> 5) as usize;
            let bitcount = (p2 & 0x1f) as u32;
            if bitcount == 0 {
                Self::new(vec![pow5 as u32], wordcount)
            } else {
                Self::new(
                    vec![
                        (pow5 as u32).wrapping_shl(bitcount),
                        (pow5 as u32) >> (32 - bitcount),
                    ],
                    wordcount,
                )
            }
        } else {
            Self::big5pow(p5).left_shift(p2)
        }
    }

    /// FDBigInteger.valueOfMulPow52, :301-351。
    fn value_of_mul_pow52(value: i64, p5: i32, p2: i32) -> Self {
        let mut v0 = value as u32;
        let mut v1 = ((value as u64) >> 32) as u32;
        let wordcount = (p2 >> 5) as usize;
        let bitcount = (p2 & 0x1f) as u32;
        if p5 != 0 {
            if (p5 as usize) < SMALL_5_POW.len() {
                let pow5 = SMALL_5_POW[p5 as usize] as u32 as u64;
                let mut carry = (v0 as u64) * pow5;
                v0 = carry as u32;
                carry >>= 32;
                carry += (v1 as u64) * pow5;
                v1 = carry as u32;
                let v2 = (carry >> 32) as u32;
                if bitcount == 0 {
                    Self::new(vec![v0, v1, v2], wordcount)
                } else {
                    Self::new(
                        vec![
                            v0.wrapping_shl(bitcount),
                            v1.wrapping_shl(bitcount) | (v0 >> (32 - bitcount)),
                            v2.wrapping_shl(bitcount) | (v1 >> (32 - bitcount)),
                            v2 >> (32 - bitcount),
                        ],
                        wordcount,
                    )
                }
            } else {
                let pow5 = Self::big5pow(p5);
                let r = if v1 == 0 {
                    Self::mult_by_int(&pow5.data[..pow5.n_words], v0)
                } else {
                    Self::mult_by_two_ints(&pow5.data[..pow5.n_words], v0, v1)
                };
                Self::new(r, pow5.offset).left_shift(p2)
            }
        } else if p2 != 0 {
            if bitcount == 0 {
                Self::new(vec![v0, v1], wordcount)
            } else {
                Self::new(
                    vec![
                        v0.wrapping_shl(bitcount),
                        v1.wrapping_shl(bitcount) | (v0 >> (32 - bitcount)),
                        v1 >> (32 - bitcount),
                    ],
                    wordcount,
                )
            }
        } else {
            Self::new(vec![v0, v1], 0)
        }
    }

    /// FDBigInteger.valueOfPow2, :365-369。
    fn value_of_pow2(p2: i32) -> Self {
        Self::new(vec![1u32 << (p2 & 0x1f)], (p2 >> 5) as usize)
    }

    /// FDBigInteger.getNormalizationBias, :408-414。
    fn get_normalization_bias(&self) -> i32 {
        let zeros = self.data[self.n_words - 1].leading_zeros() as i32;
        if zeros < 4 {
            28 + zeros
        } else {
            zeros - 4
        }
    }

    fn size(&self) -> usize {
        self.n_words + self.offset
    }

    /// FDBigInteger.leftShift, :470-530。这里没有 Java 的 immutable 共享
    /// 语义(值对象按引用复制), 统一按数学结果返回新值; 数值语义与 Java
    /// 的两种分支完全相同。
    fn left_shift(&self, shift: i32) -> Self {
        if shift == 0 || self.n_words == 0 {
            return self.clone();
        }
        let wordcount = (shift >> 5) as usize;
        let bitcount = (shift & 0x1f) as u32;
        if bitcount == 0 {
            return Self::new(self.data[..self.n_words].to_vec(), self.offset + wordcount);
        }
        let anticount = 32 - bitcount;
        let idx = self.n_words - 1;
        let mut prev = self.data[idx];
        let hi = prev >> anticount;
        let mut result: Vec<u32> = Vec::with_capacity(self.n_words + 1);
        result.extend_from_slice(&self.data[..self.n_words]);
        // FDBigInteger.leftShift(int[],idx,result,bitcount,anticount,prev), :433-442
        let mut i = idx;
        while i > 0 {
            let v = prev.wrapping_shl(bitcount);
            prev = self.data[i - 1];
            result[i] = v | (prev >> anticount);
            i -= 1;
        }
        result[0] = prev.wrapping_shl(bitcount);
        if hi != 0 {
            result.push(hi);
        }
        Self::new(result, self.offset + wordcount)
    }

    /// FDBigInteger.cmp, :960-984。
    fn cmp(&self, other: &Self) -> i32 {
        let a_size = self.size();
        let b_size = other.size();
        if a_size > b_size {
            return 1;
        }
        if a_size < b_size {
            return -1;
        }
        let mut a_len = self.n_words;
        let mut b_len = other.n_words;
        while a_len > 0 && b_len > 0 {
            a_len -= 1;
            b_len -= 1;
            let a = self.data[a_len];
            let b = other.data[b_len];
            if a != b {
                return if a < b { -1 } else { 1 };
            }
        }
        if a_len > 0 {
            return Self::check_zero_tail(&self.data, a_len);
        }
        if b_len > 0 {
            return -Self::check_zero_tail(&other.data, b_len);
        }
        0
    }

    /// FDBigInteger.checkZeroTail, :935-942。
    fn check_zero_tail(a: &[u32], mut from: usize) -> i32 {
        while from > 0 {
            from -= 1;
            if a[from] != 0 {
                return 1;
            }
        }
        0
    }

    /// FDBigInteger.add, :1194-1226。加法结果不带 offset(从 0 起)。
    fn add(&self, other: &Self) -> Self {
        let (big, small, big_len, small_len) = if self.size() >= other.size() {
            (self, other, self.size(), other.size())
        } else {
            (other, self, other.size(), self.size())
        };
        let mut r = vec![0u32; big_len + 1];
        let mut carry: u64 = 0;
        for i in 0..small_len {
            let bv = if i < big.offset {
                0
            } else {
                big.data[i - big.offset] as u64
            };
            let sv = if i < small.offset {
                0
            } else {
                small.data[i - small.offset] as u64
            };
            carry += bv + sv;
            r[i] = carry as u32;
            carry >>= 32;
        }
        for i in small_len..big_len {
            let bv = if i < big.offset {
                0
            } else {
                big.data[i - big.offset] as u64
            };
            carry += bv;
            r[i] = carry as u32;
            carry >>= 32;
        }
        r[big_len] = carry as u32;
        Self::new(r, 0)
    }

    /// FDBigInteger.addAndCmp, :1039-1104。
    fn add_and_cmp(&self, x: &Self, y: &Self) -> i32 {
        let (big, small, b_size, s_size) = if x.size() >= y.size() {
            (x, y, x.size(), y.size())
        } else {
            (y, x, y.size(), x.size())
        };
        let th_size = self.size();
        if b_size == 0 {
            return if th_size == 0 { 0 } else { 1 };
        }
        if s_size == 0 {
            return self.cmp(big);
        }
        if b_size > th_size {
            return -1;
        }
        if b_size + 1 < th_size {
            return 1;
        }
        let mut top = big.data[big.n_words - 1] as u64;
        if s_size == b_size {
            top += small.data[small.n_words - 1] as u64;
        }
        if (top >> 32) == 0 {
            if ((top + 1) >> 32) == 0 {
                if b_size < th_size {
                    return 1;
                }
                let v = self.data[self.n_words - 1] as u64;
                if v < top {
                    return -1;
                }
                if v > top + 1 {
                    return 1;
                }
            }
        } else {
            if b_size + 1 > th_size {
                return -1;
            }
            top >>= 32;
            let v = self.data[self.n_words - 1] as u64;
            if v < top {
                return -1;
            }
            if v > top + 1 {
                return 1;
            }
        }
        self.cmp(&big.add(small))
    }

    /// FDBigInteger.quoRemIteration, :576-639。
    fn quo_rem_iteration(&mut self, s: &Self) -> i32 {
        let th_size = self.size();
        let s_size = s.size();
        if th_size < s_size {
            let p = Self::mult_and_carry_by_10(&mut self.data, self.n_words, None);
            if p != 0 {
                if self.n_words == self.data.len() {
                    self.data.push(p);
                } else {
                    self.data[self.n_words] = p;
                }
                self.n_words += 1;
            } else {
                self.trim_leading_zeros();
            }
            return 0;
        }
        debug_assert!(th_size == s_size, "disparate FDBigInteger values");
        let mut q = (self.data[self.n_words - 1] as u64) / (s.data[s.n_words - 1] as u64);
        let diff = self.mult_diff_me(q, s);
        if diff != 0 {
            let mut sum: u64 = 0;
            let t_start = s.offset - self.offset;
            while sum == 0 {
                for (s_index, t_index) in (0..s.n_words).zip(t_start..self.n_words) {
                    sum += (self.data[t_index] as u64) + (s.data[s_index] as u64);
                    self.data[t_index] = sum as u32;
                    sum >>= 32;
                }
                q -= 1;
            }
        }
        let p = Self::mult_and_carry_by_10(&mut self.data, self.n_words, None);
        debug_assert!(p == 0, "carry out of *10");
        self.trim_leading_zeros();
        q as i32
    }

    /// FDBigInteger.multDiffMe, :1302-1338。
    fn mult_diff_me(&mut self, q: u64, s: &Self) -> i64 {
        let mut diff: i64 = 0;
        if q != 0 {
            let delta_signed = s.offset as i64 - self.offset as i64;
            if delta_signed >= 0 {
                let delta = delta_signed as usize;
                for (s_index, &s_word) in s.data[..s.n_words].iter().enumerate() {
                    let t_index = delta + s_index;
                    diff += (self.data[t_index] as u64) as i64 - (q * s_word as u64) as i64;
                    self.data[t_index] = diff as u32;
                    diff >>= 32;
                }
            } else {
                let delta = (-delta_signed) as usize;
                let mut rd = vec![0u32; self.n_words + delta];
                let mut s_index = 0;
                let mut r_index = 0;
                while r_index < delta && s_index < s.n_words {
                    diff -= (q * s.data[s_index] as u64) as i64;
                    rd[r_index] = diff as u32;
                    diff >>= 32;
                    s_index += 1;
                    r_index += 1;
                }
                let mut t_index = 0;
                while s_index < s.n_words {
                    diff +=
                        (self.data[t_index] as u64) as i64 - (q * s.data[s_index] as u64) as i64;
                    rd[r_index] = diff as u32;
                    diff >>= 32;
                    s_index += 1;
                    t_index += 1;
                    r_index += 1;
                }
                self.n_words += delta;
                self.offset -= delta;
                self.data = rd;
            }
        }
        diff
    }

    /// FDBigInteger.multBy10, :666-691。
    fn mult_by_10(mut self) -> Self {
        if self.n_words == 0 {
            return self;
        }
        let p = Self::mult_and_carry_by_10(&mut self.data, self.n_words, None);
        if p != 0 {
            self.data.push(p);
            self.n_words += 1;
        } else {
            self.trim_leading_zeros();
        }
        self
    }

    /// FDBigInteger.multAndCarryBy10, :1356-1364。
    fn mult_and_carry_by_10(src: &mut [u32], src_len: usize, mut dst: Option<&mut [u32]>) -> u32 {
        let mut carry: u64 = 0;
        for i in 0..src_len {
            let product = (src[i] as u64) * 10 + carry;
            match dst {
                Some(ref mut d) => d[i] = product as u32,
                None => src[i] = product as u32,
            }
            carry = product >> 32;
        }
        carry as u32
    }

    /// FDBigInteger.mult(int[] src,int srcLen,int value,int[] dst), :1380-1389。
    fn mult_by_int(src: &[u32], value: u32) -> Vec<u32> {
        let mut dst = vec![0u32; src.len() + 1];
        let val = value as u64;
        let mut carry: u64 = 0;
        for i in 0..src.len() {
            let product = (src[i] as u64) * val + carry;
            dst[i] = product as u32;
            carry = product >> 32;
        }
        dst[src.len()] = carry as u32;
        dst
    }

    /// FDBigInteger.mult(int[] src,int srcLen,int v0,int v1,int[] dst), :1407-1424。
    fn mult_by_two_ints(src: &[u32], v0: u32, v1: u32) -> Vec<u32> {
        let mut dst = vec![0u32; src.len() + 2];
        let mut carry: u64 = 0;
        let v = v0 as u64;
        for j in 0..src.len() {
            let product = v * (src[j] as u64) + carry;
            dst[j] = product as u32;
            carry = product >> 32;
        }
        dst[src.len()] = carry as u32;
        carry = 0;
        let v = v1 as u64;
        for j in 0..src.len() {
            let product = (dst[j + 1] as u64) + v * (src[j] as u64) + carry;
            dst[j + 1] = product as u32;
            carry = product >> 32;
        }
        dst[src.len() + 1] = carry as u32;
        dst
    }

    /// FDBigInteger.mult(int i), :1134-1141。
    fn mult(&self, i: u32) -> Self {
        if self.n_words == 0 {
            return self.clone();
        }
        let r = Self::mult_by_int(&self.data[..self.n_words], i);
        Self::new(r, self.offset)
    }

    /// FDBigInteger.mult(FDBigInteger), :758-769(gradeschool 方法体)。
    fn mult_big(&self, other: &Self) -> Self {
        if self.n_words == 0 || other.n_words == 0 {
            return Self::ZERO.clone();
        }
        let mut dst = vec![0u32; self.n_words + other.n_words];
        for i in 0..self.n_words {
            let v = self.data[i] as u64;
            let mut p: u64 = 0;
            for j in 0..other.n_words {
                p += (dst[i + j] as u64) + v * (other.data[j] as u64);
                dst[i + j] = p as u32;
                p >>= 32;
            }
            dst[i + other.n_words] = p as u32;
        }
        Self::new(dst, self.offset + other.offset)
    }

    /// FDBigInteger.big5pow, :1433-1439。
    fn big5pow(p: i32) -> Self {
        debug_assert!(p >= 0, "negative power of 5");
        if p < MAX_FIVE_POW {
            return Self::pow5_cache()[p as usize].clone();
        }
        Self::big5pow_rec(p)
    }

    /// FDBigInteger.big5powRec, :1448-1467。
    fn big5pow_rec(p: i32) -> Self {
        if p < MAX_FIVE_POW {
            return Self::pow5_cache()[p as usize].clone();
        }
        let q = p >> 1;
        let r = p - q;
        let bigq = Self::big5pow_rec(q);
        if (r as usize) < SMALL_5_POW.len() {
            bigq.mult(SMALL_5_POW[r as usize] as u32)
        } else {
            bigq.mult_big(&Self::big5pow_rec(r))
        }
    }

    /// FDBigInteger 构造表: :119-148(big5powCache 由 small5pow 逐次 *5 生成)。
    fn pow5_cache() -> &'static Vec<Self> {
        static CACHE: std::sync::OnceLock<Vec<FdBigInteger>> = std::sync::OnceLock::new();
        CACHE.get_or_init(|| {
            let mut cache: Vec<Self> = (0..SMALL_5_POW.len())
                .map(|i| Self::new(vec![SMALL_5_POW[i] as u32], 0))
                .collect();
            while cache.len() < MAX_FIVE_POW as usize {
                let prev = cache.last().unwrap().mult(5);
                cache.push(prev);
            }
            cache
        })
    }
}

// ===== container-fold 修复轮 1: 安卓 API35 构造词法面(保序) =====
// 评审 P1: strict_value_ordered 是 JVM org.json 宽容面(对象尾逗号接受/
// NaN 大小写敏感落串/整数只走十进制), 安卓 API35 JSONArray 构造对脏数据
// 抛异常 → TimeTableUtils 整表回退 12 行智能默认。本段自 sleepy-jw
// orgjson.rs 安卓段(android_next_value/readObject/readArray/readLiteral/
// nextCleanInternal/readEscapeCharacter/nextToInternal 及字面量助手)
// 最小移植(收敛账第三副本, core 禁依赖 jw), 值面转 serde Value +
// KeyOrder sidecar(首插键序, 重复键覆盖值保首插位, LinkedHashMap 语义)。
// 与 jw AndroidValue 面的显式跨型记档: Int/Long 合流 serde 整数,
// Double 非有限在 checkDouble 拒(与 jw 同), 孤代理 Str 经 serde String
// lossy(jw 保真在 Vec<u16>, core 输入面本已 lossy, 序列化面一致)。
// 构造器与 nextValue 均不查全量消费(安卓 JSONArray(JSONTokener) 只取
// nextValue, 尾部垃圾容忍, 控制器裁决 progress.md:734)。

/// new JSONArray(text)(安卓 API35): JSONArray(JSONTokener) 构造只取
/// nextValue 且必须为数组, 不查全量消费(尾部垃圾容忍, 控制器裁决
/// progress.md:734 口径); 词法异常(对象尾逗号/NaN/Inf/裸数字键等) → None,
/// 调用方按基线 catch 回退 12 行智能默认。
pub fn android_array_construct(input: &str) -> Option<(Vec<Value>, KeyOrder)> {
    let mut p = AndroidParser {
        u: input.encode_utf16().collect(),
        i: 0,
        root_order: None,
    };
    let value = p.android_value()?;
    let order = p.root_order.take().unwrap_or(KeyOrder::Leaf);
    let items = match value {
        Value::Array(items) => items,
        _ => return None,
    };
    Some((items, order))
}

/// new JSONObject(text)(安卓 API35): JSONObject(JSONTokener) 构造只取
/// nextValue 且必须为对象, 不查全量消费(尾部垃圾容忍, 与 android_array_construct
/// 同口径, 控制器裁决 progress.md:734); 词法异常 → None, 调用方按基线
/// runCatching/catch 走对应回退。对位 sleepy-jw orgjson.rs android_object(:417)。
pub fn android_object_construct(input: &str) -> Option<(Map<String, Value>, KeyOrder)> {
    let mut p = AndroidParser {
        u: input.encode_utf16().collect(),
        i: 0,
        root_order: None,
    };
    let value = p.android_value()?;
    let order = p.root_order.take().unwrap_or(KeyOrder::Leaf);
    let map = match value {
        Value::Object(map) => map,
        _ => return None,
    };
    Some((map, order))
}

/// JSONTokener(text).nextValue()(安卓面): 尾部垃圾容忍。
pub fn android_next_value(input: &str) -> Option<(Value, KeyOrder)> {
    let mut p = AndroidParser {
        u: input.encode_utf16().collect(),
        i: 0,
        root_order: None,
    };
    let value = p.android_value()?;
    Some((value, p.root_order.take().unwrap_or(KeyOrder::Leaf)))
}

struct AndroidParser {
    u: Vec<u16>,
    i: usize,
    root_order: Option<KeyOrder>,
}

impl AndroidParser {
    fn finish(&mut self, order: KeyOrder) {
        self.root_order = Some(order);
    }

    /// JSONTokener.nextValue(字节码 :26-63)。
    fn android_value(&mut self) -> Option<Value> {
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
    fn android_next_string(&mut self, quote: u16) -> Option<Value> {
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
                return Some(Value::String(String::from_utf16_lossy(&u)));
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
    /// Integer.parseInt(radix 16)(接受前导 '+'); 其余未知转义原样透传。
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
                let n = android_parse_java_hex_int(&s)?;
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
    fn android_read_object(&mut self) -> Option<Value> {
        let mut map = Map::new();
        let mut entries: Vec<(String, KeyOrder)> = Vec::new();
        let c = self.android_next_clean_internal()?;
        if c == 0x7d {
            self.finish(KeyOrder::Object(entries));
            return Some(Value::Object(map));
        }
        if c != 0x7d {
            self.i -= 1;
        }
        loop {
            let key_val = self.android_value()?;
            let key = match key_val {
                Value::String(s) => s,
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
            let child_order = self.root_order.take().unwrap_or(KeyOrder::Leaf);
            // JSONObject.put(Object): Number 先过 checkDouble(拒 NaN/Inf)。
            if !android_value_check_double_ok(&value) {
                return None;
            }
            map.insert(key.clone(), value);
            match entries.iter_mut().find(|(k, _)| *k == key) {
                Some(slot) => slot.1 = child_order,
                None => entries.push((key, child_order)),
            }
            match self.android_next_clean_internal()? {
                0x7d => {
                    self.finish(KeyOrder::Object(entries));
                    return Some(Value::Object(map));
                }
                0x2c | 0x3b => continue,
                _ => return None,
            }
        }
    }

    /// JSONTokener.readArray(:646-709): '[' 后首字符 ','/';' 或值后
    /// 分隔符触发 hasTrailingComma → 遇 ']' 追加 Java null 占位;
    /// 值前可 ';'/',' 任意组合。Java null 占位在 serde 面与 NULL 合流
    /// (Value::Null, 序列化同为 "null"; jw AndroidValue 分立记档)。
    fn android_read_array(&mut self) -> Option<Value> {
        let mut out = Vec::new();
        let mut items: Vec<KeyOrder> = Vec::new();
        let mut has_trailing_comma = false;
        loop {
            let c = self.android_next_clean_internal()?;
            match c {
                0x5d => {
                    if has_trailing_comma {
                        out.push(Value::Null);
                        items.push(KeyOrder::Leaf);
                    }
                    self.finish(KeyOrder::Array(items));
                    return Some(Value::Array(out));
                }
                0x2c | 0x3b => {
                    out.push(Value::Null);
                    items.push(KeyOrder::Leaf);
                    has_trailing_comma = true;
                }
                _ => {
                    self.i -= 1;
                    let v = self.android_value()?;
                    let child_order = self.root_order.take().unwrap_or(KeyOrder::Leaf);
                    if !android_value_check_double_ok(&v) {
                        return None;
                    }
                    out.push(v);
                    items.push(child_order);
                    match self.android_next_clean_internal()? {
                        0x5d => {
                            self.finish(KeyOrder::Array(items));
                            return Some(Value::Array(out));
                        }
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
    /// →8 进制去前缀, 其余 10 进制), i32 内 Integer 否则 Long(serde 面
    /// 合流整数); 失败落 Double.valueOf; 再失败原样 String。非有限
    /// Double 由调用方 put 的 checkDouble 拒绝(NaN/Infinity 不落串)。
    fn android_read_literal(&mut self) -> Option<Value> {
        let literal = self.android_next_to_internal(&[
            0x7b, 0x7d, 0x5b, 0x5d, 0x2f, 0x5c, 0x3a, 0x2c, 0x3d, 0x3b, 0x23, 0x20, 0x09, 0x0c,
        ]);
        if literal.is_empty() {
            return None;
        }
        if literal.eq_ignore_ascii_case("null") {
            return Some(Value::Null);
        }
        if literal.eq_ignore_ascii_case("true") {
            return Some(Value::Bool(true));
        }
        if literal.eq_ignore_ascii_case("false") {
            return Some(Value::Bool(false));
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
            if let Some(l) = android_java_parse_long_radix(text, radix) {
                return Some(Value::Number(l.into()));
            }
        }
        if let Some(d) = android_java_double_value_of(&literal) {
            if let Some(n) = Number::from_f64(d) {
                return Some(Value::Number(n));
            }
            // 非有限 Double: 保留 f64 语义交由 checkDouble 拒绝,
            // serde Number 表达不了 NaN/Inf, 用哨兵字符串会掩盖拒绝路径,
            // 故直接 None(与 jw checkDouble 拒整表同终态)。
            return None;
        }
        Some(Value::String(literal))
    }
}

/// JSONObject.put(Object) 的 checkDouble: 非有限 Double 直接 JSONException。
/// serde 面非有限已在 readLiteral 拒, 此处对 Number 恒 true(防御位)。
fn android_value_check_double_ok(v: &Value) -> bool {
    match v {
        Value::Number(n) => n.as_f64().is_none_or(|d| d.is_finite()),
        _ => true,
    }
}

/// Long.parseLong(s, radix): 可选符号, Character.digit(c, radix), i64 溢出拒绝。
fn android_java_parse_long_radix(s: &str, radix: u32) -> Option<i64> {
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
        let d = android_java_digit(c, radix)? as i128;
        acc = acc * radix as i128 + d;
        if acc > bound {
            return None;
        }
    }
    Some(if negative { (-acc) as i64 } else { acc as i64 })
}

/// Character.digit(c, radix) 安卓/JDK 共用口径(jw 逐字, Nd 表走 core grammar)。
fn android_java_digit(c: u16, radix: u32) -> Option<u32> {
    let v = match c {
        c if (u16::from(b'0')..=u16::from(b'9')).contains(&c) => (c - u16::from(b'0')) as u32,
        c if (u16::from(b'a')..=u16::from(b'z')).contains(&c) => (c - u16::from(b'a')) as u32 + 10,
        c if (u16::from(b'A')..=u16::from(b'Z')).contains(&c) => (c - u16::from(b'A')) as u32 + 10,
        0xff21..=0xff3a => (c - 0xff21) as u32 + 10,
        0xff41..=0xff5a => (c - 0xff41) as u32 + 10,
        _ if super::grammar::char_is_java_digit(c) => {
            let mut value = 0u32;
            while value < 9
                && c.checked_sub(value as u16 + 1)
                    .is_some_and(super::grammar::char_is_java_digit)
            {
                value += 1;
            }
            value
        }
        _ => return None,
    };
    (v < radix).then_some(v)
}

/// Integer.parseInt(hex4, 16): 转义 \uXXXX 专用(允许前导符号, 截低 16 位)。
fn android_parse_java_hex_int(s: &str) -> Option<u16> {
    let l = android_java_parse_long_radix(s, 16)?;
    if l < i32::MIN as i64 || l > i32::MAX as i64 {
        return None;
    }
    Some(l as i32 as u16)
}

/// Double.valueOf(String) 的 readJavaFormatString 语法面(jw 逐字移植,
/// 十进制收编委托 Rust 正确舍入, 十六进制走 parseHexString 忠实直译)。
fn android_java_double_value_of(s: &str) -> Option<f64> {
    let t = super::grammar::java_trim(s);
    if t.is_empty() {
        return None;
    }
    let (negative, unsigned) = match t.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, t.strip_prefix('+').unwrap_or(t)),
    };
    if unsigned == "NaN" {
        return Some(f64::NAN);
    }
    let value = if unsigned == "Infinity" {
        f64::INFINITY
    } else if unsigned.starts_with("0x") || unsigned.starts_with("0X") {
        android_parse_java_hex_float(unsigned)?
    } else {
        let body = unsigned
            .strip_suffix(['f', 'F', 'd', 'D'])
            .unwrap_or(unsigned);
        if body.is_empty() {
            return None;
        }
        android_parse_java_decimal(body)?
    };
    Some(if negative { -value } else { value })
}

/// 十进制文法: [digits][.digits][(e|E)[+-]digits](jw 逐字)。
fn android_parse_java_decimal(body: &str) -> Option<f64> {
    let (mant, exp) = match body.find(['e', 'E']) {
        Some(i) => (&body[..i], Some(&body[i + 1..])),
        None => (body, None),
    };
    if !android_valid_java_decimal_mantissa(mant) {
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

fn android_valid_java_decimal_mantissa(mant: &str) -> bool {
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
fn android_parse_java_hex_float(s: &str) -> Option<f64> {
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
        // (jw 源此处有 `round = false;` 死赋值随即覆写, unused_assignments
        // 警告; core 副本删该行, 语义零差, 与 jw 副本唯一文本偏差记收敛账。)
        sticky |= round;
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
