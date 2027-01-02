//! PinyinMatcher 直译契约测试。测试数据取自安卓真实学校目录条目
//! (schools.json, baseline b356e2349)。

use sleepy_jw::pinyin::{first_letter_of, matches_query, name_pinyin_short};

#[test]
fn name_pinyin_short_prefixes_single_letter_sort_key() {
    // 真实条目: 哈尔滨工程大学 / sortKey "H" / sortKeyFull "haerbingongchengdaxue"。
    assert_eq!(name_pinyin_short("哈尔滨工程大学", "H"), "hhebgcdx");
    assert_eq!(name_pinyin_short("安徽第二医学院", "A"), "aahdeyxy");
    assert_eq!(name_pinyin_short("广东东软学院", "G"), "ggddrxy");
    assert_eq!(name_pinyin_short("临夏现代职业学院", "L"), "llxxdyxy");
    assert_eq!(name_pinyin_short("昆山杜克大学", "K"), "kksdx");
}

#[test]
fn name_pinyin_short_skips_multi_char_sort_key_prefix() {
    // sortKey 长度不为 1 时不前置任何字母(即使单字符是字母)。
    assert_eq!(name_pinyin_short("哈尔滨工程大学", "HH"), "hebgcdx");
    assert_eq!(name_pinyin_short("哈尔滨工程大学", ""), "hebgcdx");
}

#[test]
fn name_pinyin_short_lowercases_ascii_letters_and_digits_in_name() {
    // ascii 字母/数字直接小写追加, 不查表。
    assert_eq!(name_pinyin_short("HRBEU2024", ""), "hrbeu2024");
}

#[test]
fn name_pinyin_short_skips_unmapped_characters() {
    // 表外字符(如全角标点)整体跳过, 不占位、不报错。
    assert_eq!(name_pinyin_short("A·B", ""), "ab");
}

#[test]
fn first_letter_of_resolves_declared_duplicate_overrides() {
    // Kotlin BASIC_MAP 对 辟/重/行 各重复声明过, 以最后一次声明为准。
    assert_eq!(first_letter_of('辟'), Some('P'));
    assert_eq!(first_letter_of('重'), Some('Z'));
    assert_eq!(first_letter_of('行'), Some('X'));
}

#[test]
fn first_letter_of_rejects_outside_cjk_basic_range() {
    assert_eq!(first_letter_of('a'), None);
    assert_eq!(first_letter_of('\u{3400}'), None); // CJK 扩展 A, 基本区之外
}

#[test]
fn matches_query_blank_always_matches() {
    assert!(matches_query("哈尔滨工程大学", "H", "", &[]));
    assert!(matches_query("哈尔滨工程大学", "H", "   ", &[]));
}

#[test]
fn matches_query_matches_name_alias_and_pinyin_case_insensitively() {
    assert!(matches_query("哈尔滨工程大学", "H", "工程", &[]));
    assert!(matches_query("哈尔滨工程大学", "H", "HEBGCDX", &[]));
    assert!(matches_query(
        "安徽第二医学院",
        "A",
        "AHYZ",
        &["ahyz".to_string(), "安徽医科大学".to_string()]
    ));
    assert!(!matches_query("哈尔滨工程大学", "H", "不存在", &[]));
}
