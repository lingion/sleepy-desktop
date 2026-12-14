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
                KeyOrder::Object(entries) => {
                    &entries.iter().find(|(k, _)| k == seg)?.1
                }
                KeyOrder::Array(items) => items.get(seg.parse::<usize>().ok()?)?,
                KeyOrder::Leaf => return None,
            };
        }
        Some(node)
    }
}

/// JSONTokener.nextValue(): 单值解析, 尾随输入忽略。
pub fn next_value(input: &str) -> Option<Value> {
    let mut p = Parser { u: input.encode_utf16().collect(), i: 0, sidecar: false, root_order: None };
    p.value()
}

/// next_value + 键插入序树(sidecar 开启)。
pub fn next_value_ordered(input: &str) -> Option<(Value, KeyOrder)> {
    let mut p = Parser { u: input.encode_utf16().collect(), i: 0, sidecar: true, root_order: None };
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
    let mut p = Parser { u: input.encode_utf16().collect(), i: 0, sidecar: false, root_order: None };
    let value = p.value()?;
    p.skip_ws();
    (p.i == p.u.len()).then_some(value)
}

/// strict_value + 键插入序树(sidecar 开启)。
pub fn strict_value_ordered(input: &str) -> Option<(Value, KeyOrder)> {
    let mut p = Parser { u: input.encode_utf16().collect(), i: 0, sidecar: true, root_order: None };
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

/// org.json opt(key).toString(): 字符串原样, 数字走 numberToString, 其余紧凑 JSON。
pub fn value_to_string(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

/// JSONObject.optString(key) 安卓 API35 生产面: 缺失 → "";
/// 显式 JSON null → NULL.toString()="null"(JVM org.json 测试面才回 "");
/// 非字符串经 value_to_string。双 oracle 见 audit-optstring-null.md §1。
pub fn opt_string(map: &Map<String, Value>, key: &str) -> String {
    match map.get(key) {
        None => String::new(),
        Some(v) => value_to_string(v),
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
                            if self.bump()? != u16::from(b'\\')
                                || self.bump()? != u16::from(b'u')
                            {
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
            if c <= 0x20 || stops.contains(&c) || matches!(char::from_u32(c as u32), Some(',') | Some(']') | Some('}') | Some(':')) {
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
