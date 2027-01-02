//! Read static JSON literals by schema, without executing scripts or depending
//! on variable names. Kotlin parity: JwScriptJson.kt:6-61 (b356e2349).

use std::sync::OnceLock;

use fancy_regex::Regex;
use serde_json::Value;

use crate::orgjson;
use crate::script::{grammar, mask, source};

#[derive(Debug, Clone)]
pub struct Literal {
    pub json: String,
    pub value: Value,
    pub binding: Option<String>,
}

pub fn find(source_text: &str, accepts: impl Fn(&Literal) -> bool) -> Option<Literal> {
    let scripts = if grammar::kotlin_trim_start(source_text).starts_with('<') {
        source::script_elements(source_text)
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

/// Balanced bracket spans on the masked code, depth-limited to 64.
fn ranges(script: &str) -> Vec<(usize, usize)> {
    let (_, code) = mask::read(script);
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
