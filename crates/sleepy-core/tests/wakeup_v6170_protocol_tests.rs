//! WakeUpShareProtocol.kt (b356e2349) 金标向量回归 — 对位安卓 WakeUpV6170InvariantTest
//! 的协议纯函数部分。期望值全部来自 vendor 生成的 vectors.json 或测试内独立字面量。

use serde_json::{json, Value};
use sleepy_core::wakeup::protocol::{self, Constants, Device};

fn vectors() -> Value {
    let raw = include_str!("fixtures/android/jw/wakeup/vectors.json");
    serde_json::from_str(raw).unwrap()
}

fn vstr(v: &Value, key: &str) -> String {
    v[key].as_str().unwrap().to_string()
}

#[test]
fn constants_match_vendor_wakeup_v6170_verbatim() {
    let v = vectors();
    let e = &v["constants"];
    let a: Constants = protocol::V6170;
    assert_eq!(a.host, vstr(e, "host"));
    assert_eq!(a.antispam_path, vstr(e, "antispamPath"));
    assert_eq!(a.share_path, vstr(e, "sharePath"));
    assert_eq!(a.package_name, vstr(e, "packageName"));
    assert_eq!(a.version_name, vstr(e, "versionName"));
    assert_eq!(a.version_code, e["versionCode"].as_i64().unwrap() as i32);
    assert_eq!(a.channel, vstr(e, "channel"));
    assert_eq!(a.public_token, vstr(e, "publicToken"));
    assert_eq!(a.signature_md5, vstr(e, "signatureMd5"));
    assert_eq!(a.magic, vstr(e, "magic"));
    assert_eq!(a.sign_a_key, vstr(e, "signAKey"));
    assert_eq!(a.key_salt, vstr(e, "keySalt"));
}

#[test]
fn cuid_and_adid_derive_from_android_id_exactly_as_vendor() {
    let v = vectors();
    let ids = &v["deviceWithIds"];
    assert_eq!(
        protocol::cuid_from_android_id("0000000000000000"),
        vstr(ids, "cuid")
    );
    assert_eq!(
        protocol::adid_from_android_id("0000000000000000"),
        vstr(ids, "adid")
    );
    let device = Device::create("0000000000000000", "", "");
    assert_eq!(device.cuid, vstr(ids, "cuid"));
    assert_eq!(device.adid, vstr(ids, "adid"));
}

#[test]
fn sign_a_matches_vendor_for_fixed_rand10() {
    let v = vectors();
    let f = &v["signA"];
    let device = Device::create("0000000000000000", "", "");
    let rand10 = vstr(f, "rand10");
    let (sign_a, echoed) = protocol::make_sign_a(&device.cuid, &rand10, &protocol::V6170);
    assert_eq!(sign_a, vstr(f, "signA"));
    assert_eq!(echoed, rand10);
}

#[test]
fn token_from_sign_b_recovers_vendor_token_and_rejects_rand10_mismatch() {
    let v = vectors();
    let f = &v["signB"];
    let rand10 = vstr(&v, "fixRand10");
    let cipher = vstr(f, "cipherNativeHex");
    assert_eq!(
        protocol::token_from_sign_b(&cipher, &rand10).unwrap(),
        vstr(f, "token")
    );
    assert_eq!(
        protocol::token_from_sign_b(&cipher, "ABCDEFGHIX").unwrap_err(),
        "WakeUP antispam token 校验失败。",
    );
}

#[test]
fn get_rc4_key_matches_vendor_transform_chain() {
    let v = vectors();
    let f = &v["rc4Key"];
    assert_eq!(
        protocol::get_rc4_key(&vstr(f, "token"), &protocol::V6170),
        vstr(f, "key")
    );
}

#[test]
fn get_sign_matches_vendor() {
    let v = vectors();
    let b64 = sleepy_core::wakeup::crypto::bytes_to_base64(b"a=1b=2");
    assert_eq!(
        protocol::get_sign(&b64, &vstr(&v, "token10"), &protocol::V6170),
        vstr(&v, "sign"),
    );
}

#[test]
fn build_share_request_body_matches_vendor_byte_for_byte() {
    let v = vectors();
    let f = &v["buildShareRequest"];
    let device = Device::create("0000000000000000", "", "");
    let common = protocol::make_common_params(&device, &protocol::V6170);
    let req = protocol::build_share_request(
        &vstr(f, "code"),
        &vstr(&v, "token10"),
        &device,
        &common,
        v["nowMs"].as_i64().unwrap(),
        &protocol::V6170,
    );
    assert_eq!(req.rc4_key, vstr(f, "rc4Key"));
    assert_eq!(req.body, vstr(f, "body"));
}

#[test]
fn common_params_order_and_values_match_vendor_list() {
    let v = vectors();
    let device = Device::create("0000000000000000", "", "");
    let actual = protocol::make_common_params(&device, &protocol::V6170);
    let expected: Vec<(String, String)> = v["commonParams"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| {
            (
                p[0].as_str().unwrap().to_string(),
                p[1].as_str().unwrap().to_string(),
            )
        })
        .collect();
    assert_eq!(actual, expected);
}

#[test]
fn antispam_body_follows_vendor_concatenation_shape() {
    let body = protocol::antispam_body("SIGN A±", &[("k1", "v 1"), ("k2", "k")]);
    assert_eq!(body, "data=SIGN+A%C2%B1&k1=v+1&k2=k&");
}

#[test]
fn extract_key_and_validate_key_match_vendor_table() {
    let v = vectors();
    for row in v["extractKey"].as_array().unwrap() {
        let text = row[0].as_str().unwrap();
        let extracted = row[1].as_str().unwrap();
        assert_eq!(
            protocol::extract_key_from_text(Some(text)),
            extracted,
            "extract: {text}"
        );
        let error = protocol::validate_key(Some(text));
        if row[2].as_bool() == Some(true) {
            assert_eq!(error, None, "validate should pass: {text}");
        } else {
            assert_eq!(
                error.as_deref(),
                row[2].as_str(),
                "validate message: {text}"
            );
        }
    }
}

#[test]
fn validate_key_rejects_empty_input_with_vendor_message() {
    assert_eq!(
        protocol::validate_key(None).as_deref(),
        Some("输入不能为空！")
    );
    assert_eq!(
        protocol::validate_key(Some("   ")).as_deref(),
        Some("输入不能为空！")
    );
    assert_eq!(protocol::extract_key_from_text(None), "");
}

/// 跨语言 invariant: 三个口令 regex 与 vendor wake_up.js L62/L65/L68 字面量逐字符相等。
#[test]
fn key_regexes_are_character_identical_to_vendor_literals() {
    assert_eq!(protocol::KEY_PATTERN_SRC, "^[A-Za-z0-9_-]{8,200}$");
    assert_eq!(
        protocol::LABELLED_PATTERN_SRC,
        "分享口令(?:为)?\\s*[「“\"]?\\s*([A-Za-z0-9_-]{1,200})\\s*[」”\"]?",
    );
    assert_eq!(
        protocol::QUOTED_PATTERN_SRC,
        "[「“\"]\\s*([A-Za-z0-9_-]{8,200})\\s*[」”\"]",
    );
    assert_eq!(protocol::BARE_PATTERN_SRC, "[A-Za-z0-9_-]{8,200}");
}

#[test]
fn extract_sign_b_matches_vendor_fallback_chain() {
    let v = vectors();
    let inputs = [
        json!({"data": {"data": "STR"}}),
        json!({"data": "STR2"}),
        json!({"result": {"data": "STR3"}}),
        Value::Null,
        json!({"data": 5}),
    ];
    let expected: Vec<String> = v["extractSignB"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap().to_string())
        .collect();
    let actual: Vec<String> = inputs.iter().map(protocol::extract_sign_b).collect();
    assert_eq!(actual, expected);
}

fn share_parts() -> protocol::ShareParts {
    let v = vectors();
    protocol::parse_raw_schedule_data(v["shareData"].as_str().unwrap()).unwrap()
}

#[test]
fn parse_raw_schedule_data_rejects_short_input_with_vendor_message() {
    assert_eq!(
        protocol::parse_raw_schedule_data("{\"a\":1}\n{}").unwrap_err(),
        "数据格式不完整，预期至少包含 5 个部分。",
    );
}

#[test]
fn time_slots_double_filter_matches_vendor() {
    let v = vectors();
    let parts = share_parts();
    let nodes = protocol::normalize_nodes(&parts.ui_config);
    assert_eq!(nodes.into_iter().collect::<Vec<_>>(), vec![1, 2, 3, 4, 5]);
    let slots = protocol::convert_time_slots(
        &parts.time_slots_raw,
        &protocol::normalize_nodes(&parts.ui_config),
    );
    let expected = v["shareDataPartsParsed"]["timeSlots"].as_array().unwrap();
    assert_eq!(slots.len(), expected.len());
    for (i, (node, start, end)) in slots.iter().enumerate() {
        let o = &expected[i];
        assert_eq!(*node as i64, o["number"].as_i64().unwrap());
        assert_eq!(start, o["startTime"].as_str().unwrap());
        assert_eq!(end, o["endTime"].as_str().unwrap());
    }
}

#[test]
fn normalize_nodes_expands_scalar_and_defaults_empty() {
    let obj: serde_json::Map<String, Value> = serde_json::from_str(r#"{"nodes":3}"#).unwrap();
    assert_eq!(
        protocol::normalize_nodes(&obj)
            .into_iter()
            .collect::<Vec<_>>(),
        vec![1, 2, 3]
    );
    let obj: serde_json::Map<String, Value> = serde_json::from_str(r#"{"nodes":0}"#).unwrap();
    assert!(protocol::normalize_nodes(&obj).is_empty());
    assert!(protocol::normalize_nodes(&serde_json::Map::new()).is_empty());
}

#[test]
fn convert_to_course_json_model_matches_vendor_golden_courses() {
    // 期望串独立字面量, 键序即 vendor 输出键序(name,teacher,position,day,startSection,endSection,weeks)
    let expected = [
        r#"{"name":"高等数学","teacher":"张老师","position":"A101","day":1,"startSection":1,"endSection":2,"weeks":[1,2,3,4,5,6,7,8]}"#,
        r#"{"name":"大学英语","teacher":"","position":"","day":3,"startSection":5,"endSection":5,"weeks":[2,4,6,8,10]}"#,
        r#"{"name":"高等数学","teacher":"张老师","position":"B202","day":5,"startSection":3,"endSection":4,"weeks":[1,3,5,7]}"#,
    ];
    let actual = protocol::convert_to_course_json_model(&share_parts());
    let actual: Vec<String> = actual.iter().map(|j| j.to_json_string()).collect();
    assert_eq!(actual, expected);
}

#[test]
fn date_conversion_samples_match_vendor_js_date_subset() {
    let v = vectors();
    for row in v["dateConvertSamples"].as_array().unwrap() {
        let input = row[0].as_str();
        let expected = row[1].as_str();
        assert_eq!(
            protocol::convert_to_semester_start_date(input).as_deref(),
            expected,
            "date convert: {input:?}",
        );
    }
}

#[test]
fn course_config_shape_fields_survive_the_port() {
    let v = vectors();
    let parts = share_parts();
    let shape = &v["courseConfigShape"];
    assert_eq!(
        protocol::convert_to_semester_start_date(parts.ui_config["startDate"].as_str()).as_deref(),
        shape["semesterStartDate"].as_str(),
    );
    assert_eq!(
        parts.ui_config["maxWeek"].as_i64().unwrap(),
        shape["semesterTotalWeeks"].as_i64().unwrap()
    );
    assert_eq!(
        parts.base_config["courseLen"].as_i64().unwrap(),
        shape["defaultClassDuration"].as_i64().unwrap()
    );
    assert_eq!(
        parts.base_config["theBreakLen"].as_i64().unwrap(),
        shape["defaultBreakDuration"].as_i64().unwrap()
    );
}

#[test]
fn decode_share_payload_unwraps_both_data_shapes_like_vendor() {
    let v = vectors();
    let share_data = vstr(&v, "shareData");
    let rc4_key = protocol::get_rc4_key(&vstr(&v, "token10"), &protocol::V6170);
    let inner = json!({"shareData": share_data}).to_string();
    let encrypted = sleepy_core::wakeup::crypto::bytes_to_base64(
        &sleepy_core::wakeup::crypto::rc4(&inner, &rc4_key),
    );
    let flat = json!({"code": 0, "data": encrypted});
    assert_eq!(
        protocol::decode_share_payload(&flat, &rc4_key).unwrap(),
        share_data
    );
    let nested = json!({"code": 0, "data": {"data": encrypted}});
    assert_eq!(
        protocol::decode_share_payload(&nested, &rc4_key).unwrap(),
        share_data
    );
}

#[test]
fn decode_share_payload_throws_vendor_messages() {
    let v = vectors();
    let rc4_key = protocol::get_rc4_key(&vstr(&v, "token10"), &protocol::V6170);
    assert_eq!(
        protocol::decode_share_payload(&json!({"code": 1}), &rc4_key).unwrap_err(),
        "WakeUP 课表响应未包含加密数据。",
    );
    assert_eq!(
        protocol::decode_share_payload(&json!({"data": "not-base64!!"}), &rc4_key).unwrap_err(),
        "WakeUP 课表响应解密失败。",
    );
}

#[test]
fn generate_rand10_has_vendor_shape() {
    let r = protocol::generate_rand10();
    assert_eq!(r.len(), 10);
    assert!(r.bytes().all(|b| b.is_ascii_alphanumeric()));
}
