//! Static script text and a same-length lexical mask. No JavaScript is executed.
//! Kotlin parity: JwScriptSource.kt:15-167 (b356e2349). All ranges are UTF-16
//! code-unit offsets, exactly like Kotlin String/Regex match ranges.

use std::ops::Range;
use std::sync::OnceLock;

use fancy_regex::Regex;
use indexmap::IndexMap;
use scraper::{Html, Selector};

use crate::orgjson;
use crate::script::{grammar, mask};

const EXPANSION_BOUND: usize = 1_048_576;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Assignment {
    pub target: String,
    pub operator: String,
    pub expression: String,
    pub start: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScriptMatch {
    /// UTF-16 range of the whole match.
    pub range: Range<usize>,
    /// Group 0 followed by capture groups; unmatched groups are empty strings,
    /// matching Kotlin MatchResult.groupValues.
    pub groups: Vec<String>,
}

impl ScriptMatch {
    pub fn value(&self) -> &str {
        &self.groups[0]
    }

    pub fn group(&self, index: usize) -> &str {
        self.groups.get(index).map(String::as_str).unwrap_or("")
    }
}

#[derive(Debug, Clone)]
pub struct ScriptSource {
    pub text: String,
    pub code: String,
    text_u16: Vec<u16>,
    code_u16: Vec<u16>,
    byte_to_u16: Vec<usize>,
}

impl ScriptSource {
    pub fn new(source: &str) -> Self {
        let raw = if grammar::kotlin_trim_start(source).starts_with('<') {
            script_elements(source)
                .into_iter()
                .collect::<Vec<_>>()
                .join("\n")
        } else {
            source.to_string()
        };
        let (text, code) = mask::read(&raw);
        let text_u16: Vec<u16> = text.encode_utf16().collect();
        let code_u16: Vec<u16> = code.encode_utf16().collect();
        let mut byte_to_u16 = Vec::with_capacity(text.len() + 1);
        let mut units = 0usize;
        for (byte, ch) in text.char_indices() {
            while byte_to_u16.len() <= byte {
                byte_to_u16.push(units);
            }
            units += ch.len_utf16();
        }
        while byte_to_u16.len() <= text.len() {
            byte_to_u16.push(units);
        }
        Self {
            text,
            code,
            text_u16,
            code_u16,
            byte_to_u16,
        }
    }

    fn u16_at(&self, byte: usize) -> usize {
        self.byte_to_u16[byte]
    }

    fn slice(&self, range: Range<usize>) -> String {
        String::from_utf16_lossy(&self.text_u16[range])
    }

    /// Kotlin `text.length` — UTF-16 code units, matching match ranges.
    pub fn text_len(&self) -> usize {
        self.text_u16.len()
    }

    /// Kotlin `text.substring(start, end)` with UTF-16 offsets.
    pub fn text_slice(&self, range: Range<usize>) -> String {
        self.slice(range)
    }

    /// Kotlin `code.substring(start, end)` with UTF-16 offsets.
    pub fn code_slice(&self, range: Range<usize>) -> String {
        String::from_utf16_lossy(&self.code_u16[range])
    }

    /// Kotlin Regex.findAll(text), filtered to matches whose first code unit is
    /// still visible in `code` and is not Kotlin whitespace.
    pub fn matches_regex(&self, regex: &Regex) -> Vec<ScriptMatch> {
        let mut out = Vec::new();
        for caps in regex.captures_iter(&self.text) {
            let Ok(caps) = caps else { continue };
            let Some(whole) = caps.get(0) else { continue };
            let first = self.u16_at(whole.start());
            if first >= self.code_u16.len()
                || self.code_u16[first] != self.text_u16[first]
                || grammar::char_is_kotlin_whitespace(self.code_u16[first])
            {
                continue;
            }
            let range = first..self.u16_at(whole.end());
            let mut groups = Vec::with_capacity(caps.len());
            for index in 0..caps.len() {
                groups.push(
                    caps.get(index)
                        .map(|m| m.as_str().to_string())
                        .unwrap_or_default(),
                );
            }
            out.push(ScriptMatch { range, groups });
        }
        out
    }

    pub fn matches(&self, pattern: &str) -> Vec<ScriptMatch> {
        let regex = Regex::new(&grammar::java_s(pattern)).expect("valid script pattern");
        self.matches_regex(&regex)
    }

    /// Balanced argument/array contents, including nested arrays, objects and calls.
    /// `open` is the UTF-16 offset of the opening bracket.
    pub fn arguments(&self, open: usize) -> Option<(Vec<String>, usize)> {
        let mut stack: Vec<u16> = Vec::new();
        let mut values = Vec::new();
        let mut start = open + 1;
        for i in open..self.code_u16.len() {
            let c = self.code_u16[i];
            match char::from_u32(c as u32) {
                Some('(') | Some('[') | Some('{') => {
                    stack.push(c);
                    if stack.len() > 64 {
                        return None;
                    }
                }
                Some(')') | Some(']') | Some('}') => {
                    let expected = match char::from_u32(c as u32)? {
                        ')' => u16::from(b'('),
                        ']' => u16::from(b'['),
                        _ => u16::from(b'{'),
                    };
                    if stack.pop() != Some(expected) {
                        return None;
                    }
                    if stack.is_empty() {
                        if i > start || !values.is_empty() {
                            values.push(grammar::kotlin_trim(&self.slice(start..i)).to_string());
                        }
                        return Some((values, i));
                    }
                }
                Some(',') if stack.len() == 1 => {
                    values.push(grammar::kotlin_trim(&self.slice(start..i)).to_string());
                    start = i + 1;
                }
                _ => {}
            }
        }
        None
    }

    pub fn assignments(&self) -> Vec<Assignment> {
        static RE: OnceLock<Regex> = OnceLock::new();
        let pattern = format!(
            r"(?<!{}){}\s*(\+=|=(?!=|>))\s*",
            grammar::JS_IDENTIFIER_PART,
            grammar::js_identifier_path()
        );
        let regex =
            RE.get_or_init(|| Regex::new(&grammar::java_s(&pattern)).expect("assignment regex"));
        self.matches_regex(regex)
            .into_iter()
            .map(|m| {
                let operator = m.group(1).to_string();
                let target = grammar::collapse_java_s(
                    m.value()
                        .split_once(&operator)
                        .map_or(m.value(), |(head, _)| head),
                );
                let start = m.range.end;
                let mut end = start;
                let mut depth = 0i32;
                while end < self.code_u16.len() {
                    let c = self.code_u16[end];
                    if depth == 0 && (c == u16::from(b';') || c == u16::from(b',')) {
                        break;
                    }
                    if depth == 0 && (c == u16::from(b'\n') || c == u16::from(b'\r')) {
                        let mut left = end as isize - 1;
                        while left >= start as isize
                            && grammar::char_is_kotlin_whitespace(self.code_u16[left as usize])
                        {
                            left -= 1;
                        }
                        let mut right = end + 1;
                        while right < self.code_u16.len()
                            && grammar::char_is_kotlin_whitespace(self.code_u16[right])
                        {
                            right += 1;
                        }
                        let previous = if left >= start as isize {
                            self.code_u16.get(left as usize).copied()
                        } else {
                            None
                        };
                        let next = self.code_u16.get(right).copied();
                        let continued = previous.is_some_and(|c| {
                            matches!(
                                char::from_u32(c as u32),
                                Some(
                                    '+' | '-'
                                        | '*'
                                        | '/'
                                        | '%'
                                        | '='
                                        | '?'
                                        | ':'
                                        | '&'
                                        | '|'
                                        | '^'
                                        | '!'
                                        | '~'
                                        | '<'
                                        | '>'
                                )
                            )
                        }) || next.is_some_and(|c| {
                            matches!(
                                char::from_u32(c as u32),
                                Some(
                                    '.' | '('
                                        | '['
                                        | '+'
                                        | '-'
                                        | '*'
                                        | '/'
                                        | '%'
                                        | '?'
                                        | ':'
                                        | '&'
                                        | '|'
                                        | '^'
                                        | '<'
                                        | '>'
                                )
                            )
                        });
                        if !continued {
                            break;
                        }
                    }
                    if matches!(char::from_u32(c as u32), Some('(' | '[' | '{')) {
                        depth += 1;
                    } else if matches!(char::from_u32(c as u32), Some(')' | ']' | '}')) {
                        if depth == 0 {
                            break;
                        }
                        depth -= 1;
                    }
                    end += 1;
                }
                Assignment {
                    target,
                    operator,
                    expression: grammar::kotlin_trim(&self.slice(start..end)).to_string(),
                    start: m.range.start,
                }
            })
            .collect()
    }

    /// Bind marshal parameters to the table that actually receives activities.
    pub fn marshal_arguments(&self) -> Option<Vec<i32>> {
        let path = grammar::js_identifier_path();
        let receivers: std::collections::BTreeSet<String> = self
            .matches(&format!(r"({path})\s*\.\s*activities\s*\["))
            .iter()
            .map(|m| grammar::collapse_java_s(m.group(1)))
            .collect();
        let mut found: Vec<Vec<i32>> = Vec::new();
        for m in self.matches(&format!(r"({path})\s*\.\s*marshalTable\s*\(")) {
            let receiver = grammar::collapse_java_s(m.group(1));
            if !receivers.is_empty() && !receivers.contains(&receiver) {
                continue;
            }
            let Some((args, _)) = self.arguments(m.range.end - 1) else {
                continue;
            };
            if args.len() != 3 {
                continue;
            }
            let parsed: Option<Vec<i32>> =
                args.iter().map(|v| grammar::java_parse_int(v)).collect();
            if let Some(values) = parsed {
                if !found.contains(&values) {
                    found.push(values);
                }
            }
        }
        if found.len() == 1 {
            found.pop()
        } else {
            None
        }
    }

    pub fn string(&self, expression: &str) -> Option<String> {
        self.static_string(expression, &IndexMap::new())
    }

    fn static_string(
        &self,
        expression: &str,
        bindings: &IndexMap<String, String>,
    ) -> Option<String> {
        struct Reader<'a> {
            expression: &'a str,
            index: usize,
            bindings: &'a IndexMap<String, String>,
        }
        impl<'a> Reader<'a> {
            fn spaces(&mut self) {
                self.index += self.expression[self.index..]
                    .chars()
                    .take_while(|c| grammar::kotlin_whitespace_char(*c))
                    .map(char::len_utf8)
                    .sum::<usize>();
            }

            fn read(&mut self, depth: usize) -> Option<String> {
                if depth > 64 {
                    return None;
                }
                let mut result = String::new();
                loop {
                    self.spaces();
                    let ch = self.expression[self.index..].chars().next()?;
                    let value = match ch {
                        '\'' | '"' => {
                            let start = self.index;
                            self.index += 1;
                            while self.index < self.expression.len() {
                                let c = self.expression[self.index..].chars().next()?;
                                if c == '\\' {
                                    self.index += 1;
                                    if self.index < self.expression.len() {
                                        self.index += self.expression[self.index..]
                                            .chars()
                                            .next()?
                                            .len_utf8();
                                    }
                                    continue;
                                }
                                self.index += c.len_utf8();
                                if c == ch {
                                    break;
                                }
                            }
                            let literal = &self.expression[start..self.index];
                            if literal.encode_utf16().count() < 2 || !literal.ends_with(ch) {
                                return None;
                            }
                            orgjson::next_string(literal)?
                        }
                        '(' => {
                            self.index += 1;
                            let nested = self.read(depth + 1)?;
                            self.spaces();
                            if self.expression[self.index..].chars().next()? != ')' {
                                return None;
                            }
                            self.index += 1;
                            nested
                        }
                        _ => {
                            static PATH: OnceLock<Regex> = OnceLock::new();
                            let re = PATH.get_or_init(|| {
                                Regex::new(&grammar::java_s(&grammar::js_identifier_path()))
                                    .expect("path regex")
                            });
                            let m = re
                                .find_from_pos(self.expression, self.index)
                                .ok()
                                .flatten()?;
                            if m.start() != self.index {
                                return None;
                            }
                            self.index = m.end();
                            self.bindings.get(&key(m.as_str()))?.clone()
                        }
                    };
                    if result.encode_utf16().count() + value.encode_utf16().count()
                        > EXPANSION_BOUND
                    {
                        return None;
                    }
                    result.push_str(&value);
                    self.spaces();
                    if self.expression[self.index..].chars().next() != Some('+') {
                        return Some(result);
                    }
                    self.index += 1;
                }
            }
        }
        let mut reader = Reader {
            expression,
            index: 0,
            bindings,
        };
        let result = reader.read(0)?;
        reader.spaces();
        (reader.index == expression.len()).then_some(result)
    }

    pub fn resolve_string(&self, binding: &str, before: usize, until: usize) -> Option<String> {
        let name = key(binding);
        let trimmed = grammar::kotlin_trim(binding);
        static FULL_PATH: OnceLock<Regex> = OnceLock::new();
        let re = FULL_PATH.get_or_init(|| {
            Regex::new(&format!(
                r"\A(?:{})\z",
                grammar::java_s(&grammar::js_identifier_path())
            ))
            .expect("full path regex")
        });
        let is_path = re.is_match(trimmed).unwrap_or(false);
        let deferred = is_path
            && !self
                .assignments()
                .iter()
                .any(|a| key(&a.target) == name && a.start < before);
        let limit = if deferred { until } else { before };
        let mut values: IndexMap<String, String> = IndexMap::new();
        let mut expanded = 0usize;
        for item in self.assignments() {
            if item.start >= limit {
                break;
            }
            let target = key(&item.target);
            let value = self.static_string(&item.expression, &values);
            let result = if item.operator == "+=" {
                values.get(&target).and_then(|previous| {
                    value
                        .filter(|v| {
                            previous.encode_utf16().count() + v.encode_utf16().count()
                                <= EXPANSION_BOUND
                        })
                        .map(|v| format!("{previous}{v}"))
                })
            } else {
                value
            };
            match result {
                None => {
                    values.shift_remove(&target);
                }
                Some(result) => {
                    expanded += result.encode_utf16().count();
                    if expanded > EXPANSION_BOUND {
                        return None;
                    }
                    values.insert(target, result);
                }
            }
        }
        self.static_string(binding, &values)
    }
}

fn key(value: &str) -> String {
    let collapsed = grammar::collapse_java_s(value);
    collapsed
        .strip_prefix("this.")
        .unwrap_or(&collapsed)
        .to_string()
}

/// Jsoup `select("script").map { it.data() }`: raw script bodies in document order.
pub fn script_elements(source: &str) -> Vec<String> {
    static SCRIPT: OnceLock<Selector> = OnceLock::new();
    let selector = SCRIPT.get_or_init(|| Selector::parse("script").expect("script selector"));
    Html::parse_document(source)
        .select(selector)
        .map(|el| el.text().collect::<String>())
        .collect()
}
