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
    let mut p = Parser { u: input.encode_utf16().collect(), i: 0 };
    p.value()
}

/// `JSONTokener(literal).nextValue() as? String` — a string or None.
pub fn next_string(input: &str) -> Option<String> {
    match next_value(input)? {
        Value::String(s) => Some(s),
        _ => None,
    }
}

/// `new JSONObject(source)` / `new JSONArray(source)`: the constructors demand
/// full consumption (JSONTokener.nextClean() == 0 afterwards), unlike a bare
/// nextValue(). Trailing chars <= U+0020 are whitespace for nextClean().
pub fn strict_value(input: &str) -> Option<Value> {
    let mut p = Parser { u: input.encode_utf16().collect(), i: 0 };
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