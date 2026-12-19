//! 竖排课名 token 化契约锁(对安卓 v1.1.0 基线 b356e2349
//! WeekGridWidgetProvider.kt :915-1001)。
//!
//! 锁的不变量:
//! 1. 字符分类逐区间对源:Latin 仅 ASCII 字母数字(:957-958),
//!    CJK 仅 U+4E00..=U+9FFF / U+3400..=U+4DBF / U+F900..=U+FAFF(:960-961),
//!    其余(含全角拉丁、假名、Emoji、未列符号)落 CJK 直立(:990 else 分支)。
//! 2. Latin run 长度≥2 整组不拆(:997-1000);长度 1 改判 CJK 直立。
//! 3. 方案B(vert_punct_replace=true)先把 VERT_FORM_MAP 内标点替换为
//!    Vertical Forms 再分类(:985),替换后走出 CJK 直立;未映射标点仍 PUNCT。
//! 4. 去空白只删 '\n' 与 ' '(:969),制表符/全角空格保留且按 CJK 处理。

use sleepy_glass::vertical::tokenize::{
    is_cjk, is_latin, is_punct, tokenize_name, NameToken, TokenType,
};

fn toks(text: &str, vert: bool) -> Vec<(TokenType, String)> {
    tokenize_name(text, vert)
        .into_iter()
        .map(|t| (t.kind, t.text))
        .collect()
}

#[test]
fn cjk_runs_merge_and_latin_groups_stay_whole() {
    // :986-994 连续 run 归并;:997-1000 Latin≥2 整组。
    assert_eq!(
        toks("高等数学AB", false),
        vec![
            (TokenType::Cjk, "高等数学".to_string()),
            (TokenType::Latin, "AB".to_string()),
        ]
    );
    assert_eq!(
        toks("程序设计基础C语言", false),
        vec![
            (TokenType::Cjk, "程序设计基础".to_string()),
            (TokenType::Cjk, "C".to_string()), // 单字 Latin 改判 CJK(:999)
            (TokenType::Cjk, "语言".to_string()),
        ]
    );
}

#[test]
fn single_latin_becomes_cjk_upright() {
    // :997-1000
    assert_eq!(
        toks("高数A", false),
        vec![
            (TokenType::Cjk, "高数".to_string()),
            (TokenType::Cjk, "A".to_string()),
        ]
    );
    assert_eq!(toks("A", false), vec![(TokenType::Cjk, "A".to_string())]);
    assert_eq!(
        toks("AB", false),
        vec![(TokenType::Latin, "AB".to_string())]
    );
    assert_eq!(toks("5", false), vec![(TokenType::Cjk, "5".to_string())]);
    assert_eq!(
        toks("51", false),
        vec![(TokenType::Latin, "51".to_string())]
    );
}

#[test]
fn latin_is_ascii_only_fullwidth_letters_fall_to_cjk() {
    // :957-958 仅 'A'..'Z' / 'a'..'z' / '0'..'9';全角Ａ(:FF21)不在其中。
    assert!(is_latin('A') && is_latin('z') && is_latin('0') && is_latin('9'));
    assert!(!is_latin('Ａ'));
    assert!(!is_latin('ａ'));
    assert!(!is_latin('０'));
    assert!(!is_latin('_'));
    assert!(!is_latin('+'));
    assert!(!is_latin('-'));
    assert_eq!(
        toks("ＡＢ", false),
        vec![(TokenType::Cjk, "ＡＢ".to_string())] // :990 else 分支
    );
}

#[test]
fn cjk_ranges_match_baseline_exactly() {
    // :960-961 三段闭区间端点。
    for c in ['一', '鿿', '㐀', '䶿', '豈', '﫿'] {
        assert!(is_cjk(c), "{c:?} 应判 CJK");
    }
    for c in [
        '\u{33ff}', '\u{a000}', '\u{4dc0}', '\u{f8ff}', '\u{fb00}', 'あ', '🀄',
    ] {
        assert!(!is_cjk(c), "{c:?} 不应判 CJK(走 :990 else)");
    }
    // 区间外字符仍归 CJK token(:990 else),但 is_cjk 谓词为 false。
    assert!(!is_cjk('あ'));
    assert_eq!(
        toks("あいう", false),
        vec![(TokenType::Cjk, "あいう".to_string())]
    );
}

#[test]
fn punct_set_is_exact_baseline_44_chars() {
    // :926-931 44 个去重字符(〈〉重复出现只计一次)。
    let expected = "( ) （ ） 〔 〕 【 】 《 》 〈 〉 「 」 『 』 [ ] { } — – ～ ~ … · ・ 、 ， 。 ： ； ！ ？ ” “ ’ ‘ \" ' / ／ ｜ |";
    let mut count = 0;
    for c in expected.split(' ') {
        assert!(is_punct(c.chars().next().unwrap()), "{c} 应在 PUNCT_CHARS");
        count += 1;
    }
    assert_eq!(count, 44);
    // 未列入的符号不是 PUNCT(走 else→CJK)。
    for c in [
        '+', '-', '_', '=', '@', '#', '$', '%', '^', '&', '*', '\\', '`', '<', '>',
    ] {
        assert!(!is_punct(c), "{c} 不在 PUNCT_CHARS");
    }
}

#[test]
fn scheme_a_punct_rotates_as_punct_tokens() {
    // :966 useVertForms=false → 标点保持原样,绘制时逐字旋转。
    assert_eq!(
        toks("体育(一)", false),
        vec![
            (TokenType::Cjk, "体育".to_string()),
            (TokenType::Punct, "(".to_string()),
            (TokenType::Cjk, "一".to_string()),
            (TokenType::Punct, ")".to_string()),
        ]
    );
    // 相邻标点合并成一个 PUNCT run(:992-993):"》(" 连写归同一 token。
    assert_eq!(
        toks("《高数》(上)", false),
        vec![
            (TokenType::Punct, "《".to_string()),
            (TokenType::Cjk, "高数".to_string()),
            (TokenType::Punct, "》(".to_string()),
            (TokenType::Cjk, "上".to_string()),
            (TokenType::Punct, ")".to_string()),
        ]
    );
    assert_eq!(
        toks("高数——难题", false),
        vec![
            (TokenType::Cjk, "高数".to_string()),
            (TokenType::Punct, "——".to_string()),
            (TokenType::Cjk, "难题".to_string()),
        ]
    );
}

#[test]
fn scheme_b_maps_punct_to_vertical_forms_as_cjk() {
    // :985 + :934-955 VERT_FORM_MAP 逐键值。
    assert_eq!(
        toks("体育(一)", true),
        vec![(TokenType::Cjk, "体育︵一︶".to_string())]
    );
    assert_eq!(
        toks("【高数】《上》", true),
        vec![(TokenType::Cjk, "︻高数︼︽上︾".to_string())]
    );
    assert_eq!(toks("[", true), vec![(TokenType::Cjk, "︻".to_string())]);
    assert_eq!(toks("]", true), vec![(TokenType::Cjk, "︼".to_string())]);
    assert_eq!(toks("{", true), vec![(TokenType::Cjk, "︷".to_string())]);
    assert_eq!(toks("}", true), vec![(TokenType::Cjk, "︸".to_string())]);
    assert_eq!(toks("〔", true), vec![(TokenType::Cjk, "︹".to_string())]);
    assert_eq!(toks("〕", true), vec![(TokenType::Cjk, "︺".to_string())]);
    assert_eq!(toks("〈", true), vec![(TokenType::Cjk, "︿".to_string())]);
    assert_eq!(toks("〉", true), vec![(TokenType::Cjk, "﹀".to_string())]);
    assert_eq!(toks("「", true), vec![(TokenType::Cjk, "﹁".to_string())]);
    assert_eq!(toks("」", true), vec![(TokenType::Cjk, "﹂".to_string())]);
    assert_eq!(toks("『", true), vec![(TokenType::Cjk, "﹃".to_string())]);
    assert_eq!(toks("』", true), vec![(TokenType::Cjk, "﹄".to_string())]);
    assert_eq!(toks("—", true), vec![(TokenType::Cjk, "︱".to_string())]);
    assert_eq!(toks("…", true), vec![(TokenType::Cjk, "︙".to_string())]);
    // 半角圆括号与全角同映射(:935-936)。
    assert_eq!(toks("（", true), vec![(TokenType::Cjk, "︵".to_string())]);
    assert_eq!(toks("）", true), vec![(TokenType::Cjk, "︶".to_string())]);
}

#[test]
fn scheme_b_unmapped_punct_stays_punct() {
    // VERT_FORM_MAP 只含 :934-955 列出的键;'、''·''：' 等未映射 → 仍 PUNCT。
    assert_eq!(toks("、", true), vec![(TokenType::Punct, "、".to_string())]);
    assert_eq!(toks("·", true), vec![(TokenType::Punct, "·".to_string())]);
    assert_eq!(toks("：", true), vec![(TokenType::Punct, "：".to_string())]);
    assert_eq!(toks("～", true), vec![(TokenType::Punct, "～".to_string())]);
    assert_eq!(toks("“”", true), vec![(TokenType::Punct, "“”".to_string())]);
}

#[test]
fn whitespace_filter_only_newline_and_ascii_space() {
    // :969 filter { it != '\n' && it != ' ' }。
    assert_eq!(
        toks(" 高等\n数学 ", false),
        vec![(TokenType::Cjk, "高等数学".to_string())]
    );
    assert!(toks(" \n ", false).is_empty());
    assert!(toks("", false).is_empty());
    // 制表符与全角空格保留(:990 else→CJK)。
    assert_eq!(toks("\t", false), vec![(TokenType::Cjk, "\t".to_string())]);
    assert_eq!(toks("　", false), vec![(TokenType::Cjk, "　".to_string())]);
    // 空格删除把两侧 Latin 并成一个 run(filter 先于扫描)。
    assert_eq!(
        toks("A B", false),
        vec![(TokenType::Latin, "AB".to_string())]
    );
}

#[test]
fn mixed_runs_order_is_stable() {
    // 复合课名: CJK/Latin/PUNCT 交错保持原序(:983-995)。
    assert_eq!(
        toks("Web开发(实验)II", false),
        vec![
            (TokenType::Latin, "Web".to_string()),
            (TokenType::Cjk, "开发".to_string()),
            (TokenType::Punct, "(".to_string()),
            (TokenType::Cjk, "实验".to_string()),
            (TokenType::Punct, ")".to_string()),
            (TokenType::Latin, "II".to_string()),
        ]
    );
    assert_eq!(
        toks("Web开发(实验)II", true),
        vec![
            (TokenType::Latin, "Web".to_string()),
            (TokenType::Cjk, "开发︵实验︶".to_string()),
            (TokenType::Latin, "II".to_string()),
        ]
    );
}

#[test]
fn name_token_fields_are_public_typed() {
    let t: NameToken = tokenize_name("AB", false).remove(0);
    assert_eq!(t.kind, TokenType::Latin);
    assert_eq!(t.text, "AB");
}
