//! JDK17 legacy FloatingDecimal(Double.toString)直译验收闸(裁决 2026-12-13)。
//!
//! 双源: Robolectric android-all-instrumented-15(API 35)实测与
//! Temurin JDK 17.0.18 实测, 833 行输出逐字节相同(证据
//! /tmp/sg_bridge_oracle/dtoa_sweep_corpus.txt, 已复制进 fixtures/oracle/)。
//! 语料: Random(20261213L) 33 个固定值 + 400 个随机位模式 + 400 个缩放值。
//! 分叉锁: 28 行 legacy 数字串与最短往返算法不同的值逐个断言(fixtures/
//! oracle/dtoa_divergence_rows.txt), 若被换成最短往返策略, 这些断言必红。
//! 消费面: AndroidValue::Double 的 getString 标量面 = Double.toString。

use sleepy_jw::orgjson::AndroidValue;

fn java_double_to_string(d: f64) -> String {
    AndroidValue::Double(d)
        .get_string()
        .expect("Double 标量面恒有文本")
}

fn parse_row(line: &str) -> (u64, &str) {
    let (bits, expected) = line.split_once(':').expect("语料行 = bits:expected");
    // 语料 bits 列 = Java Long.toString(doubleToLongBits) 的有符号十进制。
    let signed: i64 = bits.parse().expect("bits 有符号十进制");
    (signed as u64, expected)
}

#[test]
fn sweep_matches_jdk17_oracle_for_all_833_values() {
    let corpus = include_str!("fixtures/oracle/dtoa_sweep_corpus.txt");
    let mut rows = 0usize;
    for line in corpus.lines() {
        if line.is_empty() {
            continue;
        }
        rows += 1;
        let (bits, expected) = parse_row(line);
        let d = f64::from_bits(bits);
        assert_eq!(expected, java_double_to_string(d), "bits={bits}");
    }
    assert_eq!(833, rows, "语料行数固定 833");
}

#[test]
fn legacy_digit_divergence_rows_are_locked_individually() {
    let rows = include_str!("fixtures/oracle/dtoa_divergence_rows.txt");
    let corpus = include_str!("fixtures/oracle/dtoa_sweep_corpus.txt");
    let mut locked = 0usize;
    let mut sweep_hits = 0usize;
    for line in rows.lines() {
        if line.is_empty() {
            continue;
        }
        locked += 1;
        let (bits, expected) = parse_row(line);
        let d = f64::from_bits(bits);
        assert_eq!(expected, java_double_to_string(d), "分叉位模式 bits={bits}");
        // 分叉语义: legacy 数字串与最短往返数字串不同。
        let shortest = shortest_roundtrip_digits(d);
        assert_ne!(
            shortest,
            digits_of(expected),
            "bits={bits} 必须保留 legacy 数字串而非最短往返"
        );
        sweep_hits += corpus.lines().filter(|l| *l == line).count();
    }
    assert_eq!(27, locked, "分叉位模式固定 27 个");
    assert_eq!(
        28, sweep_hits,
        "833 语料中分叉行固定 28 行(4.9E-324 出现两次)"
    );
}

fn digits_of(text: &str) -> String {
    let mut digits = String::new();
    let mut in_exponent = false;
    for c in text.chars() {
        match c {
            'e' | 'E' => in_exponent = true,
            _ if in_exponent => {}
            '.' | '-' | '+' => {}
            c => digits.push(c),
        }
    }
    digits.trim_start_matches('0').to_string()
}

fn shortest_roundtrip_digits(d: f64) -> String {
    digits_of(&format!("{d:e}"))
}

#[test]
fn explicit_edge_values() {
    assert_eq!("4.9E-324", java_double_to_string(f64::from_bits(1)));
    assert_eq!("1.0E-323", java_double_to_string(f64::from_bits(2)));
    assert_eq!(
        "2.2250738585072014E-308",
        java_double_to_string(f64::from_bits(4503599627370496))
    );
    assert_eq!(
        "1.7976931348623157E308",
        java_double_to_string(f64::from_bits(9218868437227405311))
    );
    assert_eq!("0.0", java_double_to_string(0.0));
    assert_eq!("-0.0", java_double_to_string(-0.0));
}

#[test]
fn number_to_string_container_face_differs_from_scalar_get_string() {
    // JSONStringer.value(Number) → JSONObject.numberToString: 整值 Double
    // 收成整数文本; getString 标量面走 Double.toString 保留 ".0"。
    let container = AndroidValue::Object(vec![("a".into(), AndroidValue::Double(1.0))]);
    assert_eq!("{\"a\":1}", container.java_to_string());
    assert_eq!("1.0", AndroidValue::Double(1.0).get_string().unwrap());
    let neg_zero = AndroidValue::Object(vec![("a".into(), AndroidValue::Double(-0.0))]);
    assert_eq!("{\"a\":-0}", neg_zero.java_to_string());
    assert_eq!("-0.0", AndroidValue::Double(-0.0).get_string().unwrap());
    assert_eq!("1.0E20", AndroidValue::Double(1e20).get_string().unwrap());
}
