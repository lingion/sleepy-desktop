//! G02-006.b: JwPostgradSchoolParser.kt xjtu 的日位须按 UTF-16 code unit
//! 定位(而非 Unicode 标量), 并接受全角数字(U+FF10-FF19), 与 Android
//! digitToIntOrNull 对齐。

use sleepy_jw::parsers::common;

#[test]
fn utf16_digit_at_accepts_fullwidth_digit() {
    assert_eq!(common::utf16_digit_at("abc３", 3), Some(3));
}

/// 增补平面前缀字符后, 第 4 个 UTF-16 单元(而非第 4 个 Unicode 标量)
/// 才是目标数字位。
#[test]
fn utf16_digit_at_indexes_by_code_unit_not_scalar() {
    // "𠮷" 占两个 UTF-16 单元, 紧随其后的 a 占一单元, 第 4 单元落在 "5"。
    let id = "𠮷a5";
    assert_eq!(common::utf16_digit_at(id, 3), Some(5));
}

#[test]
fn utf16_digit_at_rejects_non_digit_unit() {
    assert_eq!(common::utf16_digit_at("abcd", 3), None);
}
