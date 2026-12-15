//! jw-5 WakeUp 兼容余项: WakeUpV6170InvariantTest.kt(b356e2349)悬空 2 例
//! (end to end offline chain 三课全链 / buildScheduleJson 坏日期省略 startDate)
//! + WakeUpLiveCrossVerifyTest.kt 离线重放 1 例逐字搬入。
//!   其余 invariant 29 例在 sleepy-core wakeup_v6170_{crypto,protocol}_tests,
//!   share 6 例在 wakeup_share_import_regression_tests, compat 20 例在
//!   wakeup_compat_tests(core 批已收口, 禁重复翻译)。
//!   宿主层记档: WakeUpLiveCrossVerifyTest 活体直连例(SLEEPY_WAKEUP_LIVE=1,
//!   HttpURLConnection javaFetch + createDevice 随机设备)属宿主网络面,
//!   基线自身 CI 无变量即 Assume 跳过; 本仓离线重放例保持同一环境闸语义
//!   (SLEEPY_WAKEUP_XINPUT 未设或文件缺失时早退)。

use serde_json::Value;
use sleepy_core::format::schedule_parser;
use sleepy_core::wakeup::protocol::{self, Device};

fn vectors() -> Value {
    serde_json::from_str(include_str!(
        "../../../tests/fixtures/android/jw/wakeup/vectors.json"
    ))
    .expect("vectors")
}

fn share_parts() -> protocol::ShareParts {
    let v = vectors();
    protocol::parse_raw_schedule_data(v["shareData"].as_str().unwrap()).expect("shareData")
}

// 基线: end to end offline chain feeds ScheduleParser with three courses。
#[test]
fn wakeup_end_to_end_offline_chain_three_courses() {
    let schedule_json = protocol::build_schedule_json(&share_parts());
    let result = schedule_parser::parse(&schedule_json, 42, "#FF6750A4").expect("parse");
    assert_eq!("WakeUP 分享课表", result.table_name);
    assert_eq!("2025-09-01", result.start_date);
    assert_eq!(3, result.courses.len());
    let first = &result.courses[0];
    assert_eq!("高等数学", first.course_name);
    assert_eq!("张老师", first.teacher);
    assert_eq!("A101", first.room);
    assert_eq!(1, first.day);
    assert_eq!(1, first.start_node);
    assert_eq!(2, first.step);
    assert_eq!(1, first.start_week);
    assert_eq!(8, first.end_week);
    assert_eq!(42, first.table_id);
    // 双过滤后节次 1/2/5 收割, 声明 nodesPerDay=5。
    assert_eq!(5, result.nodes_per_day);
    assert!(result.time_json.contains("08:00"));
    assert!(result.time_json.contains("14:55"));
    // 双周课与类型透传。
    let english = &result.courses[1];
    assert_eq!("大学英语", english.course_name);
    assert_eq!(2, english.start_week);
    assert_eq!(2, english.week_type);
}

// 基线: buildScheduleJson omits startDate when semester date unusable。
#[test]
fn wakeup_build_schedule_json_omits_unusable_start_date() {
    let v = vectors();
    let raw = v["shareData"]
        .as_str()
        .unwrap()
        .replace("\"startDate\":\"2025/9/1\"", "\"startDate\":\"2025/13/45\"");
    let parts = protocol::parse_raw_schedule_data(&raw).expect("shareData 坏日期");
    let body = protocol::build_schedule_json(&parts);
    let root: Value = serde_json::from_str(&body).expect("body json");
    assert!(
        root.as_object().unwrap().get("startDate").is_none(),
        "坏日期不得伪造 startDate"
    );
}

fn str_of(root: &Value, key: &str) -> String {
    root[key].as_str().unwrap().to_string()
}

// 基线 WakeUpLiveCrossVerifyTest: 离线重放 真实服务器握手产物 Kotlin与vendorJS逐字节相等。
#[test]
fn wakeup_live_cross_verify_offline_replay() {
    // 基线 Assume.assumeTrue 环境闸: 未提供 SLEEPY_WAKEUP_XINPUT 或文件缺失即跳过。
    let Ok(path) = std::env::var("SLEEPY_WAKEUP_XINPUT") else {
        return;
    };
    let Ok(text) = std::fs::read_to_string(&path) else {
        return;
    };
    let x: Value = serde_json::from_str(&text).expect("xinput json");

    let rand10 = str_of(&x, "rand10");
    let sign_a = str_of(&x, "signA");
    let sign_b = str_of(&x, "signB");
    let token = str_of(&x, "token");
    let rc4_key = str_of(&x, "rc4Key");
    let code = str_of(&x, "code");
    let now_ms: i64 = str_of(&x, "nowMs").parse().expect("nowMs");

    // 设备与公共参数按 JS 侧 dump 原样重建。
    let dj = &x["device"];
    let device = Device {
        android_id: str_of(dj, "androidId"),
        sdk: str_of(dj, "sdk"),
        device: str_of(dj, "device"),
        brand: str_of(dj, "brand"),
        screensize: str_of(dj, "screensize"),
        abis: str_of(dj, "abis"),
        app_bit: str_of(dj, "appBit"),
        app_id: str_of(dj, "appId"),
        download_type: str_of(dj, "downloadType"),
        nt: str_of(dj, "nt"),
        province: str_of(dj, "province"),
        city: str_of(dj, "city"),
        area: str_of(dj, "area"),
        device_id: str_of(dj, "deviceId"),
        operatorid: str_of(dj, "operatorid"),
        adid: str_of(dj, "adid"),
        did: str_of(dj, "did"),
        cuid: str_of(dj, "cuid"),
    };
    let common: Vec<(String, String)> = x["commonParams"]
        .as_array()
        .unwrap()
        .iter()
        .map(|pair| {
            (
                pair[0].as_str().unwrap().to_string(),
                pair[1].as_str().unwrap().to_string(),
            )
        })
        .collect();

    // 1) signA: 同 rand10 同 cuid 必须逐字节复现 vendor DES+nativeHexEncode 输出。
    let (k_sign_a, k_rand10) = protocol::make_sign_a(&device.cuid, &rand10, &protocol::V6170);
    assert_eq!(sign_a, k_sign_a, "vendor signA 复现");
    assert_eq!(rand10, k_rand10, "rand10 注入回显");

    // 2) antispam 请求体逐字节。
    let refs: Vec<(&str, &str)> = common
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    assert_eq!(
        str_of(&x, "antispamBody"),
        protocol::antispam_body(&k_sign_a, &refs),
        "antispam body 逐字节"
    );

    // 3) 真实 signB → token。
    assert_eq!(
        token,
        protocol::token_from_sign_b(&sign_b, &rand10).expect("tokenFromSignB"),
        "tokenFromSignB 对真实响应"
    );

    // 4) rc4Key 对真实 token。
    assert_eq!(
        rc4_key,
        protocol::get_rc4_key(&token, &protocol::V6170),
        "getRc4Key"
    );

    // 5) 分享请求体逐字节(真实 nowMs + 假口令 + 真实 token 的全签名链)。
    let req =
        protocol::build_share_request(&code, &token, &device, &common, now_ms, &protocol::V6170);
    assert_eq!(str_of(&x, "shareBody"), req.body, "share body 逐字节");
    assert_eq!(rc4_key, req.rc4_key, "share rc4Key");

    // 6) 假口令的真实载荷: errNo=0 后 data.data 解密 shareData=""。
    let share_json: Value = serde_json::from_str(&str_of(&x, "shareJson")).expect("shareJson");
    let js_share_data = x["jsShareData"].as_str().expect("采集器未产出 jsShareData");
    let rust_share_data =
        protocol::decode_share_payload(&share_json, &rc4_key).expect("decodeSharePayload");
    assert_eq!(js_share_data, rust_share_data, "两侧 shareData 逐字节相等");
}
