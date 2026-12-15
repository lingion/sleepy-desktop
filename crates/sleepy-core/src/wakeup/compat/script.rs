//! JwScriptMask.kt:3-91 + JwScriptJson.kt:6-61(b356e2349)对位 —
//! 静态脚本读取层: 等长词法掩码隐藏注释/字符串/正则, 括号配平提取 JSON 字面量。
//! 对位 sleepy-jw/src/script/{mask,json}.rs(jw-0 已搬副本, 本批独立持有)。
//! 不执行任何 JS; 偏移以 UTF-16 单元计(Kotlin Char 域)。

use std::sync::OnceLock;

use fancy_regex::Regex;
use scraper::{Html, Selector};
use serde_json::Value;

use super::{grammar, orgjson};

/// JwScriptMask.read(raw): 返回 (plain, code), UTF-16 长度与 raw 相同。
/// plain 保留字符串/模板内容, code 连它们一起隐藏; 注释/正则两者都隐藏。
pub fn mask_read(raw: &str) -> (String, String) {
    let u: Vec<u16> = raw.encode_utf16().collect();
    let mut plain = u.clone();
    let mut code = u.clone();
    let mut controls: Vec<bool> = Vec::new();
    let mut objects: Vec<bool> = Vec::new();
    let mut operand = true;
    let mut token = String::new();
    let mut i = 0usize;

    fn hide(u: &[u16], code: &mut [u16], plain: &mut [u16], start: usize, end: usize, data: bool) {
        for n in start..end {
            if u[n] != u16::from(b'\n') && u[n] != u16::from(b'\r') {
                code[n] = u16::from(b' ');
                if data {
                    plain[n] = u16::from(b' ');
                }
            }
        }
    }
    // JwScriptMask.kt:26,48 — `raw[i] !in "\r\n"` 精确字符判定。
    let is_cr_or_lf = |c: u16| c == u16::from(b'\r') || c == u16::from(b'\n');

    while i < u.len() {
        let c = u[i];
        let next = u.get(i + 1).copied();
        if grammar::char_is_kotlin_whitespace(c) {
            i += 1;
        } else if c == u16::from(b'/') && next == Some(u16::from(b'/')) {
            let start = i;
            while i < u.len() && !is_cr_or_lf(u[i]) {
                i += 1;
            }
            hide(&u, &mut code, &mut plain, start, i, true);
        } else if c == u16::from(b'/') && next == Some(u16::from(b'*')) {
            let start = i;
            let close = (i + 2..u.len().saturating_sub(1))
                .find(|&n| u[n] == u16::from(b'*') && u[n + 1] == u16::from(b'/'));
            i = match close {
                None => u.len(),
                Some(n) => n + 2,
            };
            hide(&u, &mut code, &mut plain, start, i, true);
        } else if c == u16::from(b'\'') || c == u16::from(b'"') || c == u16::from(b'`') {
            let start = i;
            i += 1;
            while i < u.len() {
                if u[i] == u16::from(b'\\') {
                    i = (i + 2).min(u.len());
                    continue;
                }
                let ch = u[i];
                i += 1;
                if ch == c {
                    break;
                }
            }
            hide(&u, &mut code, &mut plain, start, i, false);
            operand = false;
            token = "literal".into();
        } else if c == u16::from(b'/') && operand && next != Some(u16::from(b'=')) {
            let start = i;
            i += 1;
            let mut character_class = false;
            while i < u.len() && !is_cr_or_lf(u[i]) {
                let ch = u[i];
                i += 1;
                if ch == u16::from(b'\\') {
                    if i < u.len() {
                        i += 1;
                    }
                    continue;
                }
                if ch == u16::from(b'[') {
                    character_class = true;
                }
                if ch == u16::from(b']') {
                    character_class = false;
                }
                if ch == u16::from(b'/') && !character_class {
                    break;
                }
            }
            while i < u.len() && grammar::id_part_u16(u[i]) {
                i += 1;
            }
            hide(&u, &mut code, &mut plain, start, i, true);
            operand = false;
            token = "literal".into();
        } else if grammar::id_start_u16(c) {
            let start = i;
            i += 1;
            while i < u.len() && grammar::id_part_u16(u[i]) {
                i += 1;
            }
            let member = token == ".";
            token = String::from_utf16_lossy(&u[start..i]);
            operand = !member
                && matches!(
                    token.as_str(),
                    "return"
                        | "throw"
                        | "case"
                        | "delete"
                        | "void"
                        | "typeof"
                        | "new"
                        | "in"
                        | "instanceof"
                        | "yield"
                        | "await"
                        | "else"
                        | "do"
                );
        } else if grammar::char_is_java_digit(c) {
            // JwScriptMask.kt:67-71 — 数字词, 尾随 letterOrDigit + "._"。
            i += 1;
            while i < u.len()
                && (grammar::char_is_java_letter_or_digit(u[i])
                    || u[i] == u16::from(b'.')
                    || u[i] == u16::from(b'_'))
            {
                i += 1;
            }
            token = "literal".into();
            operand = false;
        } else {
            match char::from_u32(c as u32) {
                Some('(') => {
                    controls.push(matches!(
                        token.as_str(),
                        "if" | "while" | "for" | "with" | "switch" | "catch"
                    ));
                    operand = true;
                }
                Some(')') => operand = controls.pop() == Some(true),
                Some('{') => {
                    objects.push(
                        operand
                            && !matches!(
                                token.as_str(),
                                "" | ";" | ")" | "=>" | "else" | "try" | "finally" | "do"
                            ),
                    );
                    operand = true;
                }
                Some('}') => operand = objects.pop() != Some(true),
                Some(']') => operand = false,
                Some('.') => operand = false,
                Some('+') | Some('-') => {
                    if next == Some(c) {
                        i += 1;
                        operand = false;
                    } else {
                        operand = true;
                    }
                }
                _ => operand = true,
            }
            if c == u16::from(b'=') && next == Some(u16::from(b'>')) {
                i += 1;
                operand = true;
                token = "=>".into();
            } else {
                token = String::from_utf16_lossy(&u[i..i + 1]);
            }
            i += 1;
        }
    }
    (
        String::from_utf16_lossy(&plain),
        String::from_utf16_lossy(&code),
    )
}

/// Jsoup Element.data(): script 元素原始数据(不做实体解码), scraper text() 等价。
pub fn script_elements(source: &str) -> Vec<String> {
    static SCRIPT: OnceLock<Selector> = OnceLock::new();
    let selector = SCRIPT.get_or_init(|| Selector::parse("script").expect("script selector"));
    Html::parse_document(source)
        .select(selector)
        .map(|el| el.text().collect::<String>())
        .collect()
}

/// JwScriptJson.Literal。
#[derive(Debug, Clone)]
pub struct Literal {
    #[allow(dead_code)]
    pub json: String,
    pub value: Value,
    #[allow(dead_code)]
    pub binding: Option<String>,
}

/// JwScriptJson.find: 按 schema 读取静态 JSON 字面量, 不执行脚本、不依赖变量名。
pub fn find(source_text: &str, accepts: impl Fn(&Literal) -> bool) -> Option<Literal> {
    let scripts = if grammar::kotlin_trim_start(source_text).starts_with('<') {
        script_elements(source_text)
    } else {
        vec![source_text.to_string()]
    };
    for script in scripts {
        let u: Vec<u16> = script.encode_utf16().collect();
        let mut parsed_chars: i64 = 0;
        let mut spans = ranges(&script);
        spans.sort_by_key(|&(start, _)| start);
        for (start, end) in spans {
            let length = (end - start + 1) as i64;
            if parsed_chars + length > u.len() as i64 * 3 {
                continue;
            }
            parsed_chars += length;
            let json = String::from_utf16_lossy(&u[start..=end]);
            let Some(value) = orgjson::next_value(&json) else {
                continue;
            };
            let prefix_start = start.saturating_sub(256);
            let prefix = String::from_utf16_lossy(&u[prefix_start..start]);
            let binding = binding_pattern()
                .and_then(|re| re.captures_from_pos(&prefix, 0).ok().flatten())
                .filter(|caps| {
                    caps.get(0).is_some_and(|m| {
                        m.end() == prefix.len()
                            || prefix[m.end()..].chars().all(|c| {
                                matches!(c, '\n' | '\r' | '\u{0085}' | '\u{2028}' | '\u{2029}')
                            })
                    })
                })
                .and_then(|caps| caps.get(1).map(|g| grammar::collapse_java_s(g.as_str())));
            let literal = Literal {
                json,
                value,
                binding,
            };
            if accepts(&literal) {
                return Some(literal);
            }
        }
    }
    None
}

fn binding_pattern() -> Option<&'static Regex> {
    static RE: OnceLock<Option<Regex>> = OnceLock::new();
    RE.get_or_init(|| {
        let pattern = format!(r"({})\s*=\s*$", grammar::js_identifier_path());
        Regex::new(&grammar::java_s(&pattern)).ok()
    })
    .as_ref()
}

/// 掩码 code 上的括号配平区段, 深度限 64。
fn ranges(script: &str) -> Vec<(usize, usize)> {
    let (_, code) = mask_read(script);
    let code: Vec<u16> = code.encode_utf16().collect();
    let mut result = Vec::new();
    let mut pending: Vec<(usize, usize)> = Vec::new();
    let mut stack: Vec<(usize, u16)> = Vec::new();
    let mut too_deep = false;
    for (index, &ch) in code.iter().enumerate() {
        if ch == u16::from(b'[') || ch == u16::from(b'{') {
            stack.push((index, ch));
            if stack.len() > 64 {
                too_deep = true;
            }
        } else if (ch == u16::from(b']') || ch == u16::from(b'}')) && !stack.is_empty() {
            let (start, open) = stack.pop().expect("non-empty stack");
            if (open == u16::from(b'[')) != (ch == u16::from(b']')) {
                too_deep = true;
            }
            if !too_deep {
                pending.push((start, index));
            }
            if stack.is_empty() {
                if !too_deep {
                    result.extend(pending.iter().copied());
                }
                pending.clear();
                too_deep = false;
            }
        }
    }
    result
}
