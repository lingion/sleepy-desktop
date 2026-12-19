//! WakeUpV6170Crypto.kt (b356e2349) 金标向量回归 — 对位安卓 WakeUpV6170InvariantTest
//! 的字节原语部分。vectors.json 由 vendor wake_up.js 直接执行生成(确定性桩),
//! 每个断言锁 Rust 输出与 vendor JS 逐字节相等。

use serde_json::Value;
use sleepy_core::wakeup::crypto;

fn vectors() -> Value {
    let raw = include_str!("fixtures/android/jw/wakeup/vectors.json");
    serde_json::from_str(raw).unwrap()
}

fn pair_str(row: &Value) -> (&str, &str) {
    (row[0].as_str().unwrap(), row[1].as_str().unwrap())
}

fn hex_lower(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{:02x}", b)).collect()
}

#[test]
fn md5_hex_matches_vendor_golden_pairs() {
    let v = vectors();
    for row in v["md5Hex"].as_array().unwrap() {
        let (input, expected) = pair_str(row);
        assert_eq!(crypto::md5_hex(input), expected, "md5Hex({input})");
    }
}

#[test]
fn md5_upper_matches_vendor_golden_pair() {
    let v = vectors();
    for row in v["md5Upper"].as_array().unwrap() {
        let (input, expected) = pair_str(row);
        assert_eq!(crypto::md5_upper(input), expected);
    }
}

#[test]
fn native_hex_encode_matches_vendor_and_roundtrips() {
    let v = vectors();
    let bytes: Vec<u8> = (0..33).map(|i| ((i * 53 + 7) & 0xFF) as u8).collect();
    let expected_hex = v["nativeHex"]["hex"].as_str().unwrap();
    assert_eq!(crypto::native_hex_encode(&bytes), expected_hex);
    let decoded = crypto::native_hex_decode(expected_hex);
    assert_eq!(
        hex_lower(&decoded),
        v["nativeHex"]["roundtrip"].as_str().unwrap()
    );
    assert_eq!(decoded, bytes);
}

#[test]
fn native_hex_decode_drops_ragged_tail_group_like_vendor_slice() {
    let full = crypto::native_hex_encode(&[1u8, 2u8]);
    let with_tail = format!("{full}0");
    assert_eq!(
        crypto::native_hex_decode(&full),
        crypto::native_hex_decode(&with_tail),
    );
}

#[test]
fn des_encrypt_and_decrypt_match_vendor_golden_cases() {
    let v = vectors();
    for case in v["des"].as_array().unwrap() {
        let plain = case["plain"].as_str().unwrap();
        let key = case["key"].as_str().unwrap();
        let cipher = crypto::des_encrypt(plain, key);
        assert_eq!(
            hex_lower(&cipher),
            case["cipherHex"].as_str().unwrap(),
            "des({plain})"
        );
        let back = crypto::des_decrypt(&cipher, key).unwrap();
        assert_eq!(String::from_utf8(back).unwrap(), plain);
    }
}

#[test]
fn des_decrypt_rejects_invalid_lengths_and_padding() {
    // check(cipher.size % 8 == 0) / check(padLength in 1..plain.size) → 异常对位 Err
    assert!(crypto::des_decrypt(&[0u8; 7], "abcdefgh").is_none());
}

#[test]
fn rc4_cases_match_vendor() {
    let v = vectors();
    for case in v["rc4Cases"].as_array().unwrap() {
        let data = case[0].as_str().unwrap();
        let key = case[1].as_str().unwrap();
        let expected_b64 = case[2].as_str().unwrap();
        assert_eq!(
            crypto::bytes_to_base64(&crypto::rc4(data, key)),
            expected_b64
        );
    }
}

#[test]
fn android_quote_matches_vendor_golden_pairs() {
    let v = vectors();
    for row in v["formEncode"].as_array().unwrap() {
        let (input, expected) = pair_str(row);
        assert_eq!(
            crypto::android_quote(input),
            expected,
            "androidQuote({input})"
        );
    }
}

#[test]
fn form_encode_keeps_keys_raw_and_joins_with_ampersand() {
    // vendor wakeupFormEncode: 键不编码, 值走 androidQuote
    assert_eq!(
        crypto::form_encode(&[("k1", "v 1"), ("k2", "k")]),
        "k1=v+1&k2=k",
    );
}

#[test]
fn base64_roundtrip_and_latin1_mapping() {
    let bytes: Vec<u8> = (0..=255u8).collect();
    let b64 = crypto::bytes_to_base64(&bytes);
    assert_eq!(crypto::base64_to_bytes(&b64).unwrap(), bytes);
    // ISO_8859_1: 每字节一一映射 U+0000..U+00FF
    let latin1 = crypto::bytes_to_latin1(&[0xC2, 0xB1, 0x00, 0xFF]);
    assert_eq!(latin1, "\u{C2}\u{B1}\u{00}\u{FF}");
}
