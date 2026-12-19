//! JwSgAssetManifestTest(b356e2349, 2 方法)1:1 对位 + NFKC 边界与
//! org.json JSONObject.quote 安卓生产面锁定。
//! oracle 双源: Robolectric android-all-instrumented-15(API 35, 基线
//! InteractionTest @Config(sdk=[35]) 同源 org.json)与 org.json:json 20260814
//! JVM jar(基线 testImplementation 声明), JDK 17.0.18 Normalizer;
//! 输出 /tmp/sg_bridge_oracle/oracle2_android_sdk35.txt 与 oracle2_jvm_20260814.txt。
//! quote 取安卓生产面(运行时 evaluateJavascript 注入语义):
//! '/' 恒转义, U+2028/2029 不转义 — JVM jar 行为相反, 已记档分叉。

use sleepy_jw::parsers::sg_bridge::{nfk, parse_manifest, quote, restore_choice, SchoolEntry};

fn entry(adapter_id: &str, adapter_name: &str) -> SchoolEntry {
    SchoolEntry {
        sg_name: "学校".into(),
        js_asset_path: "same.js".into(),
        import_url: "https://example.edu/a".into(),
        adapter_id: adapter_id.into(),
        adapter_name: adapter_name.into(),
        category: "BACHELOR".into(),
        school_id: "school".into(),
    }
}

#[test]
fn same_script_with_different_login_url_is_not_deduplicated() {
    let parsed = parse_manifest(
        "{\"schools\":[{\"sgName\":\"学校Ａ\",\"adapters\":[\n          {\"adapterId\":\"one\",\"adapterName\":\"本科\",\"jsPath\":\"same.js\",\"importUrl\":\"https://example.edu/a\"},\n          {\"adapterId\":\"two\",\"adapterName\":\"研究生\",\"jsPath\":\"same.js\",\"importUrl\":\"https://example.edu/b\"}\n        ]}]}",
    )
    .expect("manifest 解析成功");
    let entries = parsed.get("学校A").expect("全角Ａ经 NFKC 归一为 A");
    assert_eq!(
        vec!["one", "two"],
        entries
            .iter()
            .map(|e| e.adapter_id.as_str())
            .collect::<Vec<_>>()
    );
    assert_eq!(
        vec!["https://example.edu/a", "https://example.edu/b"],
        entries
            .iter()
            .map(|e| e.import_url.as_str())
            .collect::<Vec<_>>()
    );
}

#[test]
fn saved_entry_is_revalidated_and_obsolete_ids_never_select_a_replacement() {
    let one = entry("one", "本科");
    let two = SchoolEntry {
        adapter_id: "two".into(),
        adapter_name: "研究生".into(),
        ..entry("two", "研究生")
    };
    assert_eq!(Some(&one), restore_choice(std::slice::from_ref(&one), ""));
    assert_eq!(None, restore_choice(&[one.clone(), two.clone()], ""));
    assert_eq!(
        Some(&two),
        restore_choice(&[one.clone(), two.clone()], "two")
    );
    assert_eq!(None, restore_choice(std::slice::from_ref(&one), "obsolete"));
    assert_eq!(None, restore_choice(&[one.clone(), one.clone()], "one"));
}

#[test]
fn nfk_trims_kotlin_whitespace_then_normalizes_fullwidth() {
    assert_eq!("学校A", nfk(" 学校Ａ "));
}

#[test]
fn nfk_compat_decomposition_boundaries_match_jdk17_oracle() {
    assert_eq!("finance 1", nfk("ﬁnance ①"));
    assert_eq!("ガク", nfk("ｶﾞｸ"));
    assert_eq!("XII 学", nfk("Ⅻ 学"));
    assert_eq!("A课", nfk("Ⓐ课"));
    assert_eq!("x2 + kg", nfk("x² + ㎏"));
}

#[test]
fn nfk_kotlin_trim_strips_nbsp_and_ideographic_space_edges() {
    assert_eq!("学校", nfk("\u{00a0}学校\u{00a0}"));
    assert_eq!("学校", nfk("\u{3000}学校\u{3000}"));
}

#[test]
fn nfk_order_is_trim_first_then_nfkc() {
    // U+00A8 NFKC 分解为 空格+组合分音符; 先 trim 后 NFKC 保留该空格。
    // 若先 NFKC 后 trim, 前导空格被剥掉, 结果变 "\u{308}A" — oracle 双源一致
    // 输出 0020 0308 0041, 锁死基线 :40 顺序。
    assert_eq!(" \u{308}A", nfk("\u{00a8}Ａ"));
}

#[test]
fn quote_android_face_escapes_every_slash() {
    assert_eq!("\"a\\/b\"", quote("a/b"));
    assert_eq!("\"a<\\/b\"", quote("a</b"));
    assert_eq!("\"a<b\"", quote("a<b"));
}

#[test]
fn quote_android_face_keeps_line_separators_literal() {
    assert_eq!("\"a\u{2028}b\u{2029}c\"", quote("a\u{2028}b\u{2029}c"));
}

#[test]
fn quote_android_face_control_characters() {
    assert_eq!(
        "\"\\b\\t\\n\\f\\r\\u000b\\u0000\"",
        quote("\u{0008}\t\n\u{000c}\r\u{000b}\u{0000}")
    );
}

#[test]
fn quote_android_face_quote_and_backslash() {
    assert_eq!(
        "\"he said \\\"hi\\\" back\\\\slash\"",
        quote("he said \"hi\" back\\slash")
    );
    assert_eq!("\"\"", quote(""));
}

#[test]
fn quote_android_face_session_and_text_injection_vectors() {
    assert_eq!(
        "\"session\\\"\\n);unexpected();\\/\\/\"",
        quote("session\"\n);unexpected();//")
    );
    assert_eq!(
        "\"\\\"\\n<\\/script>);unexpected();\\/\\/\u{2028}\"",
        quote("\"\n</script>);unexpected();//\u{2028}")
    );
}
/// NFKC 双源 oracle 对照(裁决要求的 JDK Normalizer 证据落测试):
/// 语料 fixtures/oracle/nfkc_corpus.tsv 由 JDK17 java.text.Normalizer
/// 实测生成(kotlin trim 先行),python unicodedata 13.0.0 独立复算
/// 16 行零分歧(证据 /tmp/sg_bridge_oracle/nfk/)。
#[test]
fn nfk_matches_jdk17_normalizer_oracle_corpus() {
    let corpus = include_str!("fixtures/oracle/nfkc_corpus.tsv");
    let mut rows = 0usize;
    for line in corpus.lines() {
        if line.is_empty() {
            continue;
        }
        rows += 1;
        let (input_hex, expected_hex) = line.split_once('\t').expect("语料行 = input<TAB>nfkc");
        let decode = |hex: &str| -> String {
            hex.split_whitespace()
                .map(|h| char::from_u32(u32::from_str_radix(h, 16).unwrap()).unwrap())
                .collect()
        };
        let input = decode(input_hex);
        let expected = decode(expected_hex);
        assert_eq!(
            expected,
            sleepy_jw::parsers::sg_bridge::nfk(&input),
            "input={input_hex}"
        );
    }
    assert_eq!(16, rows, "NFKC 语料行数固定 16");
}
