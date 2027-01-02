//! Equal-length lexical mask. Kotlin parity: JwScriptMask.kt:3-91 (b356e2349).
//! Comments/strings/regex are hidden while offsets are preserved; `plain`
//! keeps string/template contents, `code` hides them too. No JS is executed.

use super::grammar;

/// Returns (plain, code), both the same length as `raw` in UTF-16 units.
pub fn read(raw: &str) -> (String, String) {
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
    // JwScriptMask.kt:26,48 — `raw[i] !in "\r\n"` is exact-char membership.
    let is_cr_or_lf = |c: u16| c == u16::from(b'\r') || c == u16::from(b'\n');

    while i < u.len() {
        let c = u[i];
        let next = u.get(i + 1).copied();
        // Kotlin Char.isWhitespace() = Character.isWhitespace || isSpaceChar,
        // which excludes NBSP/NNBSP/BOM but includes U+001C..U+001F.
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
            // raw.indexOf("*/", i + 2)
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
            // JwScriptMask.kt:67-71 — numeric token, letterOrDigit + "._" tail.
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
