//! Android org.json(API 35)运行时面语义锁 — AndroidValue 三处 serde
//! 不可表达点(裁决 2026-12-13)+ readLiteral/readObject/readArray 边界。
//!
//! oracle 双源: Robolectric android-all-instrumented-15(API 35)与
//! org.json:json 20260814 JVM jar, 输出
//! /tmp/sg_bridge_oracle/oracle3_android_sdk35.txt(标量/嵌套)、
//! oracle4(字面量/键约束/转义)、oracle5(容器序列化/孤代理/NULL 哨兵)。
//! JVM 分叉行(quote 斜杠等)以安卓生产面为准, 已在报告记档。

use sleepy_jw::orgjson::{
    android_array, android_next_value, android_object, android_quote, AndroidValue,
};

fn get_str(input: &str, key: &str) -> Option<String> {
    let entries = android_object(input).expect("对象解析成功");
    entries
        .iter()
        .find(|(k, _)| k == key)
        .and_then(|(_, v)| v.get_string())
}

#[test]
fn object_preserves_insertion_order_not_alphabetical() {
    // 乱序键 toString 保插入序(LinkedHashMap), 不是 BTreeMap 字母序。
    let v = android_next_value("{\"z\":1,\"a\":2,\"m\":3}").unwrap();
    assert_eq!("{\"z\":1,\"a\":2,\"m\":3}", v.java_to_string());
}

#[test]
fn duplicate_keys_last_wins_but_keep_original_position() {
    let v = android_next_value("{\"a\":1,\"b\":2,\"a\":9}").unwrap();
    assert_eq!("{\"a\":9,\"b\":2}", v.java_to_string());
}

#[test]
fn lone_surrogate_units_roundtrip_without_loss() {
    // oracle5: str_lone_high_surrogate ok=1(length 保真), pair ok=2。
    let v = android_next_value("\"\\ud83d\"").unwrap();
    match v {
        AndroidValue::Str(u) => assert_eq!(vec![0xd83d], u),
        other => panic!("期望 Str, 实际 {other:?}"),
    }
    let pair = android_next_value("\"\\ud83d\\ude00\"").unwrap();
    match pair {
        AndroidValue::Str(u) => assert_eq!(vec![0xd83d, 0xde00], u),
        other => panic!("期望 Str, 实际 {other:?}"),
    }
}

#[test]
fn int_long_double_scalar_faces_diverge() {
    // readLiteral: 无 '.' 走 Long.parseLong → i32 内 Int, 超界 Long;
    // 带 '.' 走 Double。getString 标量面各自 toString。
    assert_eq!(AndroidValue::Int(1), android_next_value("1").unwrap());
    assert_eq!(
        AndroidValue::Long(9223372036854775807),
        android_next_value("9223372036854775807").unwrap()
    );
    assert_eq!(
        AndroidValue::Double(1.0),
        android_next_value("1.0").unwrap()
    );
    // oracle4 literal_vt: Double.toString 保留 ".0"。
    assert_eq!("1.0", get_str("{\"v\":1.0}", "v").unwrap());
    assert_eq!("1", get_str("{\"v\":1}", "v").unwrap());
    // oracle3 opt_str_suffix_d "1d" → Double(1.0) → "1.0"。
    assert_eq!("1.0", get_str("{\"v\":1d}", "v").unwrap());
    // oracle3 opt_str_hexfloat 0x1.8p1 → 3.0 → "3.0"。
    assert_eq!("3.0", get_str("{\"v\":0x1.8p1}", "v").unwrap());
    // oracle3 opt_str_big_double 1e20 → "1.0E20"; small → "1.0E-4"。
    assert_eq!("1.0E20", get_str("{\"v\":1e20}", "v").unwrap());
    assert_eq!("1.0E-4", get_str("{\"v\":1e-4}", "v").unwrap());
    // oracle3 opt_str_negzero → "-0.0"(标量面) 对比容器面 "-0"。
    assert_eq!("-0.0", get_str("{\"v\":-0.0}", "v").unwrap());
    // oracle3 opt_str_huge_int: 2^63 溢出 Long → Double → 科学文本。
    assert_eq!(
        "9.223372036854776E18",
        get_str("{\"v\":9223372036854775808}", "v").unwrap()
    );
}

#[test]
fn java_null_vs_null_sentinel_get_string_opt_string_diverge() {
    // oracle5: obj JavaNull(getString 抛 JSONException); NULL 哨兵
    // toString()="null" → getString/optString 得 "null"。
    // 数组整体 getString = String.valueOf(toString);
    // "[,]" = 首个 ',' 插 JavaNull + 尾逗号在 ']' 再插 JavaNull = 两项。
    assert_eq!("[null,null]", get_str("{\"a\":[,]}", "a").unwrap());
    let arr = android_array("[,]").unwrap();
    assert_eq!(vec![AndroidValue::JavaNull, AndroidValue::JavaNull], arr);
    assert_eq!(None, arr[0].get_string());
    assert_eq!("", arr[0].opt_string());
    let sentinel = android_next_value("null").unwrap();
    assert_eq!(AndroidValue::Null, sentinel);
    assert_eq!("null", sentinel.get_string().unwrap());
    assert_eq!("null", sentinel.opt_string());
    assert_eq!("null", get_str("{\"a\":null}", "a").unwrap());
}

#[test]
fn container_serialization_matches_android_bytecode_faces() {
    // oracle5 nested_* 行: numberToString 收整值, '/' 转义, JavaNull 文本。
    let v = android_next_value("{\"a\":1.0}").unwrap();
    assert_eq!("{\"a\":1}", v.java_to_string());
    let v = android_next_value("{\"a\":-0.0}").unwrap();
    assert_eq!("{\"a\":-0}", v.java_to_string());
    let v = android_next_value("{\"a\":1.5,\"b\":100.0,\"c\":0.001}").unwrap();
    assert_eq!("{\"a\":1.5,\"b\":100,\"c\":0.001}", v.java_to_string());
    let v = android_next_value("{\"a\":9223372036854775807}").unwrap();
    assert_eq!("{\"a\":9223372036854775807}", v.java_to_string());
    let v = android_next_value("[1,2,]").unwrap();
    assert_eq!("[1,2,null]", v.java_to_string());
    let v = android_next_value("[,1]").unwrap();
    assert_eq!("[null,1]", v.java_to_string());
    let v = android_next_value("{\"a\":{\"b\":[\"x/y\",null,true,2]}}").unwrap();
    assert_eq!(
        "{\"a\":{\"b\":[\"x\\/y\",null,true,2]}}",
        v.java_to_string()
    );
}

#[test]
fn object_rejects_nan_infinity_literals_and_trailing_comma() {
    // put(Object) checkDouble 拒非有限 Double(含 1e999 溢出);
    // readObject 尾逗号 → nextValue 遇 '}' 抛。
    assert!(android_object("{\"a\":NaN}").is_none());
    assert!(android_object("{\"a\":Infinity}").is_none());
    assert!(android_object("{\"a\":-Infinity}").is_none());
    assert!(android_object("{\"a\":1e999}").is_none());
    assert!(android_object("{\"a\":1,}").is_none());
    // 数组同样过 checkDouble。
    assert!(android_array("[NaN]").is_none());
    assert!(android_array("[1e999]").is_none());
}

#[test]
fn tolerant_faces_preserved_as_baseline_defects() {
    // 数组尾逗号/前置逗号容忍(JavaNull 占位); 单引号/裸键/'=' 分隔/
    // '>' 可选/行注释与块注释/尾部垃圾容忍 — 全部基线行为原样。
    assert!(android_array("[1,2,]").is_some());
    assert!(android_object("{'a':'b'}").is_some());
    assert!(android_object("{a=1>2}").is_some());
    assert!(android_object("{\"a\":1} trailing garbage").is_some());
    assert!(android_object("{\"a\":1 // line\n}").is_some());
    assert!(android_object("{\"a\":/* c */1}").is_some());
    assert!(android_object("{\"a\":1#comment\n}").is_some());
}

#[test]
fn object_keys_must_be_strings_not_numbers_or_bools() {
    // oracle4 obj_key_coerce_bool throw=JSONException。
    assert!(android_object("{true:1}").is_none());
    assert!(android_object("{1:2}").is_none());
    assert!(android_object("{\"1\":2}").is_some());
}

#[test]
fn literal_radix_and_case_faces() {
    // readLiteral: null/true/false equalsIgnoreCase; 0x 十六进制去前缀,
    // 前导 0 八进制; '+' 前缀 parseLong 接受。
    assert_eq!(AndroidValue::Null, android_next_value("NULL").unwrap());
    assert_eq!(
        AndroidValue::Bool(true),
        android_next_value("TrUe").unwrap()
    );
    assert_eq!(
        AndroidValue::Bool(false),
        android_next_value("FALSE").unwrap()
    );
    assert_eq!(AndroidValue::Int(255), android_next_value("0xff").unwrap());
    assert_eq!(AndroidValue::Int(8), android_next_value("010").unwrap());
    assert_eq!(AndroidValue::Int(5), android_next_value("+5").unwrap());
    assert_eq!(AndroidValue::Int(1), android_next_value("01").unwrap());
    // oracle4 literal_bare_word / word_with_digits → 原样 String。
    assert_eq!(
        AndroidValue::Str("hello".encode_utf16().collect()),
        android_next_value("hello").unwrap()
    );
    assert_eq!(
        AndroidValue::Str("abc123".encode_utf16().collect()),
        android_next_value("abc123").unwrap()
    );
}

#[test]
fn escape_faces_unknown_passthrough_and_unicode_plus() {
    // readEscapeCharacter: 未知转义原样透传('\q'→'q'); \u 走
    // Integer.parseInt(radix16) 接受前导 '+'。
    let v = android_next_value("\"\\q\"").unwrap();
    assert_eq!(AndroidValue::Str(vec![u16::from(b'q')]), v);
    let v = android_next_value("\"\\u+041\"").unwrap();
    assert_eq!(AndroidValue::Str(vec![u16::from(b'A')]), v);
}

#[test]
fn next_clean_skips_only_space_tab_cr_lf_not_formfeed() {
    // nextCleanInternal 不跳 \f/\u000B: nextValue 把 \f 交回 readLiteral,
    // nextToInternal 的终止集含 \f → 字面量为空 → JSONException;
    // \f 在字面量中间同样在 \f 处截断, 截断后的下一字符不是合法分隔符。
    assert!(android_object("{\"a\":\u{000c}1}").is_none());
    assert!(android_object("{\"a\":1\u{000c}2}").is_none());
    // 引号字符串内的 \f 原样保留(不走 readLiteral)。
    let v = android_next_value("{\"a\":\"\u{000c}\"}").unwrap();
    assert_eq!(
        AndroidValue::Str(vec![0x000c]),
        v.object_get("a").unwrap().clone()
    );
}

#[test]
fn quote_android_face_diverges_from_jvm_jar() {
    // 双源分叉锁: 安卓 '/' 恒转义(JVM jar 不转义), U+2028/29 原样。
    assert_eq!("\"\\/\"", android_quote("/"));
    assert_eq!("\"\u{2028}\u{2029}\"", android_quote("\u{2028}\u{2029}"));
}
// 修复轮 1(P1): 十六进制浮点收编按 OpenJDK17 FloatingDecimal.parseHexString
// 忠实直译后的位级回归锁。oracle 双源 = Temurin JDK 17.0.18 与
// android-all-instrumented-15(API35), 生成方法见 fixtures/oracle/
// hex_oracle_provenance.txt。

fn hex_bits(literal: &str) -> Option<u64> {
    match android_next_value(literal) {
        Some(AndroidValue::Double(d)) => Some(d.to_bits()),
        _ => None,
    }
}

#[test]
fn hex_fixed_rows_match_jdk17_and_api35_bit_for_bit() {
    let corpus = include_str!("fixtures/oracle/hex_fixed_rows.txt");
    let mut rows = 0usize;
    for line in corpus.lines() {
        if line.is_empty() {
            continue;
        }
        let (literal, expected) = line.split_once('\t').expect("行格式 字面量 TAB 期望");
        if expected == "NFE" {
            // readLiteral 文法拒绝 → 原样字符串保留(不是 Double)。
            assert!(
                matches!(android_next_value(literal), Some(AndroidValue::Str(_))),
                "{literal} 应文法拒绝落字符串"
            );
        } else {
            // Java doubleToLongBits 打印带符号 long, 位模式按补码还原。
            let bits = expected.parse::<i64>().expect("期望是位模式十进制") as u64;
            assert_eq!(Some(bits), hex_bits(literal), "{literal} 位级分歧");
        }
        rows += 1;
    }
    assert_eq!(32, rows);
}

#[test]
fn hex_random_sweep_600_matches_dual_oracle_bit_for_bit() {
    let corpus = include_str!("fixtures/oracle/hex_sweep_corpus.txt");
    let mut rows = 0usize;
    for line in corpus.lines() {
        if line.is_empty() {
            continue;
        }
        let (literal, expected) = line.split_once('\t').expect("行格式 字面量 TAB 期望");
        let bits = expected.parse::<i64>().expect("sweep 无 NFE 行") as u64;
        assert_eq!(Some(bits), hex_bits(literal), "{literal} 位级分歧");
        rows += 1;
    }
    assert_eq!(600, rows);
}

#[test]
fn hex_network_face_subnormal_overflow_and_long_mantissa() {
    // API35 JSONObject 网络面三例(NetHex.java 实证):
    // 次正规不归零; 指数饱和 → Infinity → checkDouble 抛 JSONException
    // (整次解析失败); 超长尾数 sticky 只参与舍入不污染保留位。
    let obj = android_object("{\"a\":0x1p-1074}").expect("次正规必须可解析");
    match &obj[0].1 {
        AndroidValue::Double(d) => assert_eq!(1u64, d.to_bits(), "0x1p-1074 必须是 4.9E-324"),
        other => panic!("期望 Double(4.9E-324), 实际 {other:?}"),
    }
    assert!(
        android_object("{\"a\":0x1p2147483648}").is_none(),
        "饱和指数必须整次拒绝"
    );
    assert!(android_object("{\"a\":0x1p999999999999}").is_none());
    let obj = android_object("{\"a\":0x1.0000000000000000000000000001p0}").expect("长尾数可解析");
    match &obj[0].1 {
        AndroidValue::Double(d) => assert_eq!(4607182418800017408u64, d.to_bits()),
        other => panic!("期望 Double(1.0), 实际 {other:?}"),
    }
    // toString 网络面: 4.9E-324 与 1(整值收编)。
    assert_eq!(
        "{\"a\":4.9E-324}",
        android_next_value("{\"a\":0x1p-1074}")
            .unwrap()
            .java_to_string()
    );
    assert_eq!(
        "{\"a\":1}",
        android_next_value("{\"a\":0x1.0000000000000000000000000001p0}")
            .unwrap()
            .java_to_string()
    );
}
