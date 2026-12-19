//! optstring-microfix 抽验: 43 处协议可空点随 common::opt_string 单点切
//! 安卓 API35 生产面后的行为锁(brief 要求至少 6 点)。
//! 双 oracle: /tmp/optstring_audit/optstring_null_android_sdk35.txt —
//! 安卓 optString(k)/optString(k,fb) 对显式 JSON null 均返回 "null",
//! 缺失键才返回 ""/fallback; JVM org.json 20260814 返回 ""/fallback(测试面)。
//! 覆盖: cf_new qssj/jssj/zc/ps/pe(5 点)+ helpers first_str 别名链(1 点)。
//! 对位基线 b356e2349: JwCfNewParser.kt:78-123、JwWakeUpCompatParsers.kt:1328。

use sleepy_jw::parsers::cf_new::generate;

fn ntss_source(rows: Vec<serde_json::Value>, periods: serde_json::Value, bucket: i32) -> String {
    serde_json::json!({
        "sleepyCfNtss": true,
        "periods": periods,
        "weeks": [{"week": bucket, "rows": rows}]
    })
    .to_string()
}

/// 基础行: ps/pe 显式, 无时刻字段, zc 显式单周, week 桶 4。
fn base_row() -> serde_json::Value {
    serde_json::json!({
        "kcmc": "实验", "teaxms": "张/李", "jxcdmc": "A101",
        "xq": "3", "ps": "1", "pe": "2", "zc": "4"
    })
}

fn with_null(key: &str) -> serde_json::Value {
    let mut row = base_row();
    row[key] = serde_json::Value::Null;
    row
}

// ---- cf_new qssj: 非空 "null" 且 normTime 空 → 守卫丢行 (基线 :103) ----
#[test]
fn android_cf_new_qssj_null_drops_row_via_nonblank_guard() {
    let source = ntss_source(vec![with_null("qssj")], serde_json::json!([]), 4);
    assert!(
        generate(&source).unwrap().is_empty(),
        "qssj=null 安卓口径 \"null\" 非空且 normTime 空 → continue; JVM 面空串不触发守卫会产课"
    );
}

// ---- cf_new jssj: 同上 (基线 :104) ----
#[test]
fn android_cf_new_jssj_null_drops_row_via_nonblank_guard() {
    let source = ntss_source(vec![with_null("jssj")], serde_json::json!([]), 4);
    assert!(
        generate(&source).unwrap().is_empty(),
        "jssj=null 安卓口径 \"null\" 非空且 normTime 空 → continue"
    );
}

// ---- cf_new zc: 非空 "null" → strictWeeks 空丢行, 不回退 week_no (基线 :117) ----
#[test]
fn android_cf_new_zc_null_drops_row_without_week_bucket_fallback() {
    let source = ntss_source(vec![with_null("zc")], serde_json::json!([]), 4);
    assert!(
        generate(&source).unwrap().is_empty(),
        "zc=null 安卓口径 \"null\" 非空走 strictWeeks 空 → 丢行; JVM 面空串回退 week_no=4 产课"
    );
}

// ---- cf_new ps: 非空 "null" → toIntOrNull 失败丢行, 不走时刻表回填 (基线 :79/:106) ----
#[test]
fn android_cf_new_ps_null_drops_row_without_period_backfill() {
    let mut row = base_row();
    row["ps"] = serde_json::Value::Null;
    row["qssj"] = serde_json::json!("08:00");
    row["jssj"] = serde_json::json!("09:40");
    let periods = serde_json::json!([{"node": 3, "start": "08:00", "end": "09:40"}]);
    let source = ntss_source(vec![row], periods, 4);
    assert!(
        generate(&source).unwrap().is_empty(),
        "ps=null 安卓口径 \"null\" 非空转整数失败 → 丢行; JVM 面空串走 periods 回填 node=3 产课"
    );
}

// ---- cf_new pe: 同上 (基线 :81/:107) ----
#[test]
fn android_cf_new_pe_null_drops_row_without_period_backfill() {
    let mut row = base_row();
    row["pe"] = serde_json::Value::Null;
    row["qssj"] = serde_json::json!("08:00");
    row["jssj"] = serde_json::json!("09:40");
    let periods = serde_json::json!([{"node": 3, "start": "08:00", "end": "09:40"}]);
    let source = ntss_source(vec![row], periods, 4);
    assert!(
        generate(&source).unwrap().is_empty(),
        "pe=null 安卓口径 \"null\" 非空转整数失败 → 丢行; JVM 面空串走 periods 回填产课"
    );
}

// ---- helpers first_str 别名链: null 命中即停, 不试后续别名 ----
// 基线 JwWakeUpCompatParsers.kt:1328 firstStr: optString(k,"").trim()
// isNotBlank 即返回; 安卓 "null" 4 字符非 blank → 停止回退。
#[test]
fn android_helpers_first_str_alias_chain_stops_at_null_key() {
    use sleepy_jw::parsers::common::{first_str, opt_string};
    let map: serde_json::Map<String, serde_json::Value> =
        serde_json::from_str(r#"{"kcmc":null,"courseName":"真名"}"#).unwrap();
    assert_eq!(
        "null",
        opt_string(&map, "kcmc"),
        "单点: 显式 null → \"null\""
    );
    assert_eq!("", opt_string(&map, "absent"), "缺失键才回空串");
    assert_eq!(
        "null",
        first_str(&map, &["kcmc", "courseName"]),
        "别名链在 null 键命中 \"null\" 即停; JVM 面跳过 null 继续取 courseName"
    );
}
