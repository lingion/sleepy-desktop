//! core-5 公共谓词契约: Kotlin toIntOrNull/toLongOrNull 的 JDK Character.digit
//! 口径(BMP Nd 逐字符 digit 值, 增补平面拒), 以及 Char.isWhitespace 的 JDK
//! 28 码点集。单点真源 = wakeup::compat::grammar 的冻结 JDK17 oracle 表;
//! format 侧函数为薄转发。
//!
//! 红证据锚点(修复前 format 用 is_ascii_digit):
//!   - 全角 '１'(U+FF11) 安卓 toIntOrNull = 1, 旧 core 返回 None;
//!   - 增补平面数学数字 U+1D7D8 安卓 null(Kotlin 按 UTF-16 Char 迭代), 必须拒。

use sleepy_core::format::{
    kotlin_char_is_whitespace, kotlin_is_blank, kotlin_to_int, kotlin_to_long, kotlin_trim,
};

#[test]
fn to_int_accepts_bmp_unicode_nd_digits() {
    assert_eq!(Some(123), kotlin_to_int("１２３"), "全角数字应被接受");
    assert_eq!(Some(123), kotlin_to_int("١٢٣"), "阿拉伯-印度数字应被接受");
    assert_eq!(Some(12), kotlin_to_int("१२"), "天城体数字应被接受");
    assert_eq!(Some(42), kotlin_to_int("+４２"));
    assert_eq!(Some(-42), kotlin_to_int("-４２"));
    assert_eq!(Some(0), kotlin_to_int("０"));
}

#[test]
fn to_int_rejects_supplementary_plane_and_mixed_forms() {
    assert_eq!(
        None,
        kotlin_to_int("𝟙𝟚𝟛"),
        "增补平面 Nd 超出 UTF-16 Char 口径"
    );
    assert_eq!(
        Some(123),
        kotlin_to_int("1２3"),
        "ASCII 与全角 Nd 混排逐字符 digit 值累加, 安卓接受"
    );
    assert_eq!(None, kotlin_to_int("１２ ３"), "内部空白 → null");
    assert_eq!(None, kotlin_to_int("１２a"), "非数字尾字符 → null");
    assert_eq!(None, kotlin_to_int(""), "空串 → null");
    assert_eq!(None, kotlin_to_int("+"), "只有符号 → null");
    assert_eq!(
        None,
        kotlin_to_int("\u{FF0B}1"),
        "全角加号不是 ASCII 符号前缀"
    );
}

#[test]
fn to_int_i32_bounds_match_parse_int() {
    assert_eq!(Some(2_147_483_647), kotlin_to_int("2147483647"));
    assert_eq!(None, kotlin_to_int("2147483648"));
    assert_eq!(Some(-2_147_483_648), kotlin_to_int("-2147483648"));
    assert_eq!(None, kotlin_to_int("-2147483649"));
    assert_eq!(None, kotlin_to_int("+2147483648"));
}

#[test]
fn to_long_bounds_match_parse_long() {
    assert_eq!(
        Some(9_223_372_036_854_775_807),
        kotlin_to_long("9223372036854775807")
    );
    assert_eq!(None, kotlin_to_long("9223372036854775808"));
    assert_eq!(
        Some(-9_223_372_036_854_775_808),
        kotlin_to_long("-9223372036854775808")
    );
    assert_eq!(Some(123), kotlin_to_long("１２３"));
}

#[test]
fn whitespace_matches_jdk_union_set() {
    // 09..0D 与 20
    for c in ['\u{09}', '\u{0A}', '\u{0B}', '\u{0C}', '\u{0D}', '\u{20}'] {
        assert!(kotlin_char_is_whitespace(c), "U+{:04X} 应为空白", c as u32);
    }
    // 1C..1F: Rust White_Space 不含, JDK Character.isWhitespace 含
    for c in ['\u{1C}', '\u{1D}', '\u{1E}', '\u{1F}'] {
        assert!(kotlin_char_is_whitespace(c), "U+{:04X} 应为空白", c as u32);
    }
    // Zs/Zl/Zp 全含
    for c in [
        '\u{00A0}', '\u{1680}', '\u{2007}', '\u{2000}', '\u{200A}', '\u{2028}', '\u{2029}',
        '\u{202F}', '\u{205F}', '\u{3000}',
    ] {
        assert!(kotlin_char_is_whitespace(c), "U+{:04X} 应为空白", c as u32);
    }
    // NEL 与普通字符不是空白
    assert!(!kotlin_char_is_whitespace('\u{0085}'));
    assert!(!kotlin_char_is_whitespace('x'));
    assert!(!kotlin_char_is_whitespace('\u{1A}'));
}

#[test]
fn trim_and_blank_use_the_same_predicate() {
    assert_eq!(
        "x",
        kotlin_trim("\u{1C} x \u{3000}"),
        "1C 与全角空格都应被剥"
    );
    assert_eq!(
        "\u{0085}x\u{0085}",
        kotlin_trim("\u{0085}x\u{0085}"),
        "NEL 不剥"
    );
    assert!(kotlin_is_blank("\u{1C}\u{00A0}"));
    assert!(kotlin_is_blank(""));
    assert!(!kotlin_is_blank("\u{0085}"));
    assert!(!kotlin_is_blank("x"));
}

/// 单点锁: format 转发面与 grammar 的 JDK17 oracle 表在全部 BMP 码点零分歧。
#[test]
fn format_predicate_equals_grammar_oracle_across_bmp() {
    for cp in 0u32..=0xFFFF {
        let Some(ch) = char::from_u32(cp) else {
            continue;
        };
        let format = kotlin_char_is_whitespace(ch);
        let grammar = sleepy_core::wakeup::compat::grammar::char_is_kotlin_whitespace(cp as u16);
        assert_eq!(format, grammar, "U+{cp:04X} 判定分歧");
    }
}
