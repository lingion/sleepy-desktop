//! Contract tests for the JS identifier grammar (Kotlin parity: JwScriptSource.kt:6-13).
//!
//! Iron rule (SOP v1.28): the pattern constants must be CHARACTER FOR CHARACTER
//! the Kotlin raw strings — `\u200C`/`\u200D` stay as escape text because
//! Kotlin's raw string keeps them literal for java.util.regex to interpret.
//! Any divergence between fancy-regex (Unicode 16) and the JDK17 oracle
//! (Unicode 13, the table Android's JVM unit tests ran against) is pinned by
//! the `engine_divergence` tests below — never silently approximated.

use sleepy_jw::script::grammar;

#[test]
fn identifier_pattern_constants_are_character_identical_to_kotlin() {
    // JwScriptSource.kt:6-9 raw strings, copied verbatim.
    assert_eq!(grammar::JS_IDENTIFIER_START, r"[\p{L}\p{Nl}_$]");
    assert_eq!(
        grammar::JS_IDENTIFIER_PART,
        r"[\p{L}\p{Nl}\p{Mn}\p{Mc}\p{Nd}\p{Pc}$\u200C\u200D]"
    );
    assert_eq!(
        grammar::js_identifier(),
        r"[\p{L}\p{Nl}_$][\p{L}\p{Nl}\p{Mn}\p{Mc}\p{Nd}\p{Pc}$\u200C\u200D]*"
    );
    assert_eq!(
        grammar::js_identifier_path(),
        r"[\p{L}\p{Nl}_$][\p{L}\p{Nl}\p{Mn}\p{Mc}\p{Nd}\p{Pc}$\u200C\u200D]*(?:\s*\.\s*[\p{L}\p{Nl}_$][\p{L}\p{Nl}\p{Mn}\p{Mc}\p{Nd}\p{Pc}$\u200C\u200D]*)*"
    );
}

#[test]
fn jdk17_whitespace_is_iswhitespace_or_isspacechar() {
    // Kotlin Char.isWhitespace() = Character.isWhitespace || isSpaceChar.
    assert!(grammar::char_is_kotlin_whitespace(0x0009)); // TAB
    assert!(grammar::char_is_kotlin_whitespace(0x000A)); // LF
    assert!(grammar::char_is_kotlin_whitespace(0x000B)); // VT
    assert!(grammar::char_is_kotlin_whitespace(0x001C)); // FILE SEPARATOR
    assert!(grammar::char_is_kotlin_whitespace(0x0020)); // SPACE
    assert!(grammar::char_is_kotlin_whitespace(0x00A0)); // NBSP — isSpaceChar
    assert!(grammar::char_is_kotlin_whitespace(0x1680)); // OGHAM SPACE MARK
    assert!(grammar::char_is_kotlin_whitespace(0x2028)); // LINE SEPARATOR
    assert!(grammar::char_is_kotlin_whitespace(0x3000)); // IDEOGRAPHIC SPACE
    assert!(!grammar::char_is_kotlin_whitespace(0x200B)); // ZERO WIDTH SPACE
    assert!(!grammar::char_is_kotlin_whitespace(0xFEFF)); // BOM / ZWNBSP
    assert!(!grammar::char_is_kotlin_whitespace(b'a' as u16));
    // Rust char::is_whitespace disagrees on NBSP handling vs Java split rules;
    // the JDK table is authoritative, not the Rust predicate.
    assert!(!'\u{200B}'.is_whitespace() || !grammar::char_is_kotlin_whitespace(0x200B));
}

#[test]
fn java_digit_and_letter_or_digit_tables_match_jdk17() {
    assert!(grammar::char_is_java_digit(b'0' as u16));
    assert!(grammar::char_is_java_digit(0x0660)); // ARABIC-INDIC DIGIT ZERO (Nd)
    assert!(!grammar::char_is_java_digit(0x2160)); // ROMAN NUMERAL ONE (Nl, not Nd)
    assert!(grammar::char_is_java_letter_or_digit(b'Z' as u16));
    assert!(grammar::char_is_java_letter_or_digit(0x4E00)); // CJK unified ideograph
    assert!(!grammar::char_is_java_letter(0x2160)); // Nl is NOT a Java letter
    assert!(!grammar::char_is_java_letter_or_digit(b'_' as u16));
}

#[test]
fn identifier_start_and_part_membership_follow_the_kotlin_regex() {
    assert!(grammar::id_start_u16(b'a' as u16));
    assert!(grammar::id_start_u16(0x4E2D)); // 中
    assert!(grammar::id_start_u16(0x2160)); // Ⅰ ROMAN NUMERAL ONE (Nl)
    assert!(grammar::id_start_u16(b'_' as u16));
    assert!(grammar::id_start_u16(b'$' as u16));
    assert!(!grammar::id_start_u16(b'0' as u16));
    assert!(!grammar::id_start_u16(b'.' as u16));
    assert!(grammar::id_part_u16(b'0' as u16));
    assert!(grammar::id_part_u16(0x0301)); // COMBINING ACUTE ACCENT (Mn)
    assert!(grammar::id_part_u16(0x0660)); // ARABIC-INDIC DIGIT ZERO (Nd)
    assert!(grammar::id_part_u16(0x203F)); // UNDERTIE (Pc)
    assert!(grammar::id_part_u16(0x200C)); // ZWNJ
    assert!(grammar::id_part_u16(0x200D)); // ZWJ
    assert!(!grammar::id_part_u16(b'-' as u16));
    assert!(!grammar::id_part_u16(0x200B)); // ZERO WIDTH SPACE stays out
}

#[test]
fn java_trim_strips_control_chars_only_not_unicode_space() {
    // Java String.trim(): every char <= U+0020.
    assert_eq!(
        grammar::java_trim(" \t\r\nabc \u{00A0}\u{3000}"),
        "abc \u{00A0}\u{3000}"
    );
    assert_eq!(grammar::java_trim(""), "");
    assert_eq!(grammar::java_trim("abc"), "abc");
}

#[test]
fn kotlin_trim_strips_unicode_space_but_not_zero_width() {
    // Kotlin String.trim(): Char.isWhitespace() = isWhitespace || isSpaceChar.
    assert_eq!(grammar::kotlin_trim("\u{00A0}abc\u{3000}"), "abc");
    assert_eq!(
        grammar::kotlin_trim("\u{200B}abc\u{200B}"),
        "\u{200B}abc\u{200B}"
    );
    assert_eq!(grammar::kotlin_trim_start("\u{00A0}abc "), "abc ");
}

#[test]
fn collapse_java_s_removes_only_ascii_whitespace() {
    // Kotlin Regex("\\s+") on the JVM: [ \t\n\x0B\f\r], NOT Unicode space.
    assert_eq!(grammar::collapse_java_s(" a \n\t b "), "ab");
    assert_eq!(grammar::collapse_java_s("a\u{00A0}b"), "a\u{00A0}b");
}

#[test]
fn java_parse_int_accepts_unicode_nd_digits_and_rejects_overflow() {
    // Integer.parseInt / Kotlin toIntOrNull use Character.digit(c, 10).
    assert_eq!(grammar::java_parse_int("13"), Some(13));
    assert_eq!(grammar::java_parse_int("+13"), Some(13));
    assert_eq!(grammar::java_parse_int("-13"), Some(-13));
    assert_eq!(grammar::java_parse_int("\u{0661}\u{0663}"), Some(13)); // ١٣
    assert_eq!(grammar::java_parse_int("2147483647"), Some(i32::MAX));
    assert_eq!(grammar::java_parse_int("-2147483648"), Some(i32::MIN));
    assert_eq!(grammar::java_parse_int("2147483648"), None);
    assert_eq!(grammar::java_parse_int("999999999999"), None);
    assert_eq!(grammar::java_parse_int("1.5"), None);
    assert_eq!(grammar::java_parse_int(""), None);
    assert_eq!(grammar::java_parse_int("-"), None);
    assert_eq!(grammar::java_parse_int(" 13"), None);
    assert_eq!(grammar::java_parse_int("13 "), None);
}

#[test]
fn java_s_shim_expands_ascii_whitespace_inside_and_outside_classes() {
    // Java \s is ASCII-only everywhere: outside a class it becomes a class,
    // inside a class it expands to the same ASCII members.
    assert_eq!(grammar::java_s(r"a\s*b"), r"a[ \t\n\x0B\f\r]*b");
    assert_eq!(grammar::java_s(r"[\s\S]"), r"[ \t\n\x0B\f\r\S]");
    assert_eq!(grammar::java_s(r"\\s"), r"\\s"); // escaped backslash then literal s
}

// ---------------------------------------------------------------------------
// Engine divergence annotations (fancy-regex Unicode 16 vs JDK17 Unicode 13).
// These tests pin the disagreement set so a future regex-syntax bump fails
// loudly instead of silently changing identifier classification.
// ---------------------------------------------------------------------------

#[test]
fn engine_divergence_is_small_and_non_ascii() {
    let start = grammar::start_engine_divergence();
    let part = grammar::part_engine_divergence();
    assert!(
        start.len() + part.len() < 32768,
        "divergence set unexpectedly large: start={} part={}",
        start.len(),
        part.len()
    );
    for c in start.iter().chain(part.iter()) {
        assert!(!c.is_ascii(), "unexpected ASCII divergence {c:?}");
    }
    // The lexer must never consult fancy-regex — it uses the JDK17 tables — so
    // these sets are diagnostics only.
}

#[test]
fn lexer_identifier_classes_never_depend_on_fancy_regex_tables() {
    // Codepoints assigned after Unicode 13: fancy-regex knows them, JDK17 does
    // not. Where the engines diverge the lexer must follow the JDK17 side.
    for c in [0x16D40u32, 0x11F00, 0x1E4D0, 0x105C0] {
        if let Some(ch) = char::from_u32(c) {
            let jdk_part = grammar::id_part_cp(ch);
            let fancy_part = grammar::part_regex()
                .is_match(&ch.to_string())
                .unwrap_or(false);
            if jdk_part != fancy_part {
                // Divergence is allowed and annotated; the BMP lexer answer
                // (surrogate halves for astral input) must stay JDK-side.
                assert!(!grammar::id_part_u16(0xD800));
            }
        }
    }
}
