//! ZIP 压缩前的统一文本边界，供诊断构建器消费，不能用于普通课表文件。
use std::sync::LazyLock;

use fancy_regex::{Regex, Replacer};
use serde_json::Value;

const REDACTED: &str = "<redacted>";

fn replace(regex: &Regex, text: &str, replacement: impl Replacer) -> String {
    regex
        .try_replacen(text, 0, replacement)
        .map(|text| text.into_owned())
        .unwrap_or_else(|_| REDACTED.into())
}

fn sensitive(key: &str) -> bool {
    let key: String = key
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .flat_map(char::to_lowercase)
        .collect();
    [
        "password",
        "passwd",
        "cookie",
        "token",
        "authorization",
        "credential",
        "secret",
        "ticket",
        "session",
        "jwt",
        "csrf",
        "xsrf",
        "apikey",
        "accesskey",
        "refreshkey",
        "viewstate",
        "eventvalidation",
    ]
    .iter()
    .any(|part| key.contains(part))
        || matches!(key.as_str(), "pwd" | "sid" | "code")
}

/// 在 ZipStream::put_entry 压缩和计算 CRC 之前调用，对所有条目生效。
/// 不能解析的 JSON、非 UTF-8 内容和过深的嵌套均不把原文带出。
pub fn diagnostic_entry_bytes(name: &str, bytes: &[u8]) -> Vec<u8> {
    if name.to_ascii_lowercase().contains("cookie") {
        return REDACTED.as_bytes().to_vec();
    }
    match std::str::from_utf8(bytes) {
        Ok(text) => scrub_text(text, 0).into_bytes(),
        Err(_) => REDACTED.as_bytes().to_vec(),
    }
}

fn scrub_json(value: &mut Value, depth: usize) {
    if depth > 32 {
        *value = Value::String(REDACTED.into());
        return;
    }
    match value {
        Value::Object(object) => {
            // HAR 和 Storage 也可能以 name/value 或 key/value 数组表达凭据。
            let sensitive_pair = ["name", "key"].iter().any(|key| {
                object
                    .get(*key)
                    .and_then(Value::as_str)
                    .is_some_and(sensitive)
            });
            for (key, value) in object {
                if sensitive(key) || (sensitive_pair && key.eq_ignore_ascii_case("value")) {
                    *value = Value::String(REDACTED.into());
                } else {
                    scrub_json(value, depth + 1);
                }
            }
        }
        Value::Array(values) => values
            .iter_mut()
            .for_each(|value| scrub_json(value, depth + 1)),
        Value::String(text) => *text = scrub_text(text, depth + 1),
        _ => {}
    }
}

fn scrub_url(raw: &str, depth: usize) -> String {
    let Ok(mut url) = reqwest::Url::parse(raw) else {
        return REDACTED.into();
    };
    if !url.username().is_empty() || url.password().is_some() {
        let _ = url.set_username("redacted");
        let _ = url.set_password(None);
    }
    if url.query().is_some() {
        let pairs: Vec<_> = url
            .query_pairs()
            .map(|(key, value)| {
                let value = if sensitive(&key) {
                    REDACTED.into()
                } else {
                    scrub_text(&value, depth + 1)
                };
                (key.into_owned(), value)
            })
            .collect();
        url.query_pairs_mut().clear().extend_pairs(pairs);
    }
    // OAuth 也可把 access_token 放进 fragment，不能原样保留。
    if let Some(fragment) = url.fragment().map(str::to_owned) {
        url.set_fragment(Some(&scrub_text(&fragment, depth + 1)));
    }
    url.into()
}

fn scrub_text(text: &str, depth: usize) -> String {
    if depth > 32 {
        return REDACTED.into();
    }
    let trimmed = text.trim();
    if trimmed.starts_with('{') || trimmed.starts_with('[') {
        return match serde_json::from_str::<Value>(text) {
            Ok(mut value) => {
                scrub_json(&mut value, depth + 1);
                serde_json::to_string(&value).unwrap_or_else(|_| REDACTED.into())
            }
            Err(_) => REDACTED.into(),
        };
    }
    static BLOCKS: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?is)<(script|textarea)\b[^>]*>.*?(?:</\1\s*>|\z)").unwrap());
    static INPUTS: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"(?is)<input\b(?:[^>"']|"[^"]*"|'[^']*')*>"#).unwrap());
    static VALUE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"(?is)(\bvalue\s*=\s*)(?:"[^"]*"|'[^']*'|[^\s>]+)"#).unwrap()
    });
    static HEADERS: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"(?im)(\b(?:cookie|set-cookie|authorization|proxy-authorization)\s*[:=])\s*[^\r\n]*",
        )
        .unwrap()
    });
    static BEARER: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)\bBearer[\t ]+[a-z0-9._~+/-]+=*").unwrap());
    static URLS: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"(?i)https?://[^\s<>"']+"#).unwrap());
    static ASSIGNMENTS: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"(?i)([a-z_][a-z0-9_.-]*)(\s*[:=]\s*)(?:"[^"]*"|'[^']*'|[^\s&;,<>\[\]{}"']+)"#)
            .unwrap()
    });
    let text = replace(&BLOCKS, text, "<redacted></redacted>");
    let text = replace(&INPUTS, &text, |caps: &fancy_regex::Captures<'_>| {
        replace(&VALUE, &caps[0], |value: &fancy_regex::Captures<'_>| {
            format!("{}\"{REDACTED}\"", &value[1])
        })
    });
    let text = replace(&HEADERS, &text, |caps: &fancy_regex::Captures<'_>| {
        format!("{} {REDACTED}", &caps[1])
    });
    let text = replace(&BEARER, &text, "Bearer <redacted>");
    let text = replace(&URLS, &text, |caps: &fancy_regex::Captures<'_>| {
        scrub_url(&caps[0], depth)
    });
    replace(&ASSIGNMENTS, &text, |caps: &fancy_regex::Captures<'_>| {
        if sensitive(&caps[1]) {
            format!("{}{}{REDACTED}", &caps[1], &caps[2])
        } else {
            caps[0].to_owned()
        }
    })
}
