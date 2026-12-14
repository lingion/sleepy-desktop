//! optstring-microfix 核心 crate 行为锁: wakeup::compat::orgjson 单点、
//! model 双参闭包、time_table 双参包装切安卓 API35 生产面。
//! 双 oracle: /tmp/optstring_audit/optstring_null_android_sdk35.txt —
//! 显式 JSON null → "null"(单参双参同), 缺失键才 ""/fallback;
//! JVM org.json 20260814 为 ""/fallback(测试面)。
//! 抽验(brief 43 点要求): jz xmu SKDD 回退 + helpers parse_activity 别名链。
//! 对位基线 b356e2349: JwWakeUpCompatParsers.kt:457-466/:1259-1264/:1328、
//! TimeTableEntity.kt:116-127、TimeTableUtils.kt:450-452。

use sleepy_core::model::TimeTable;
use sleepy_core::time_table::parse_time_slot_rows;
use sleepy_core::wakeup::compat::{self, jz, orgjson};

// ---- 点 2 单点: orgjson::opt_string ----
#[test]
fn android_orgjson_opt_string_null_is_literal_null_missing_is_empty() {
    let map: serde_json::Map<String, serde_json::Value> = serde_json::from_str(
        r#"{"nul":null,"num":1,"bool":true,"str":"s","obj":{"a":1},"arr":[1,2]}"#,
    ).unwrap();
    assert_eq!("null", orgjson::opt_string(&map, "nul"));
    assert_eq!("", orgjson::opt_string(&map, "absent"));
    assert_eq!("1", orgjson::opt_string(&map, "num"));
    assert_eq!("true", orgjson::opt_string(&map, "bool"));
    assert_eq!("s", orgjson::opt_string(&map, "str"));
    assert_eq!("{\"a\":1}", orgjson::opt_string(&map, "obj"));
    assert_eq!("[1,2]", orgjson::opt_string(&map, "arr"));
}

// ---- 抽验: helpers parse_activity 别名链(null 命中即停) ----
// 基线 first(:1328) optString(k,"") isNotBlank 即返回。
#[test]
fn android_helpers_name_null_stops_alias_fallback() {
    let source = r#"[{"courseName":null,"name":"真名","weekday":1,"startSection":1,"endSection":2,"weeksStr":"1-16","room":"A101","teacher":"张老师"}]"#;
    let courses = compat::parse(source, &[], false);
    assert_eq!(1, courses.len());
    assert_eq!("null", courses[0].name,
        "courseName=null 安卓 \"null\" 非 blank 即停; JVM 面空串继续取 name=真名");
}

#[test]
fn android_helpers_weeks_null_rejects_row_without_alias_fallback() {
    let source = r#"[{"courseName":"课","weekday":1,"startSection":1,"endSection":2,"weeksStr":null,"week":"1-16","room":"A101","teacher":"张老师"}]"#;
    let courses = compat::parse(source, &[], false);
    assert!(courses.is_empty(),
        "weeksStr=null 安卓 \"null\" 无周次直接拒绝; JVM 面空串继续取 week 别名产课");
}

#[test]
fn android_helpers_room_teacher_null_stop_alias_fallback() {
    let source = r#"[{"courseName":"课","weekday":1,"startSection":1,"endSection":2,"weeksStr":"1-16","room":null,"classroom":"B202","teacher":null,"teacherName":"李老师"}]"#;
    let courses = compat::parse(source, &[], false);
    assert_eq!(1, courses.len());
    assert_eq!("null", courses[0].room, "room=null 不试 classroom 别名");
    assert_eq!("null", courses[0].teacher, "teacher=null 不试 teacherName 别名");
}

// ---- 抽验: jz xmu SKDD null 不做 YPSJDD 兜底 (基线 :462) ----
#[test]
fn android_jz_xmu_skdd_null_does_not_fall_back_to_ypsjdd() {
    let source = r#"<script>var scheduleList=[{"KCM":"数学","SKJS":null,"SKDD":null,"YPSJDD":"备用地点","SKZC":"101","KSJC":3,"JSJC":4,"SKXQ":7}];</script>"#;
    let courses = jz::parse_jz_xmu(source);
    assert_eq!(2, courses.len(), "SKZC=101 → 第 1/3 周各一课");
    for c in &courses {
        assert_eq!("null", c.room,
            "SKDD=null 安卓 \"null\" 非 blank 不兜底; JVM 面空串回退 YPSJDD=备用地点");
        assert_eq!("null", c.teacher, "SKJS=null → \"null\" 教师文本");
    }
}

// ---- 点 8: model restored_for_unbind 双参闭包 ----
#[test]
fn android_unbind_snapshot_null_columns_restore_literal_null_text() {
    let table = TimeTable {
        time_json: "current-t".into(),
        smart_config_json: "current-s".into(),
        pre_bind_snapshot_json: r#"{"n":1,"t":null,"s":null}"#.into(),
        ..Default::default()
    };
    let unbound = table.restored_for_unbind();
    assert_eq!("null", unbound.time_json,
        "t=null 安卓恢复 \"null\" 文本; JVM 面保持当前值 current-t");
    assert_eq!("null", unbound.smart_config_json,
        "s=null 安卓恢复 \"null\" 文本; JVM 面保持 current-s");
}

// ---- 点 9: time_table 双参包装(容器口径不属本次, 锁不变) ----
#[test]
fn android_time_slot_null_clocks_become_literal_null_not_smart_default() {
    let rows = parse_time_slot_rows(r#"[{"node":1,"start":null,"end":"08:45"}]"#);
    assert_eq!(1, rows.len());
    assert_eq!("null", rows[0].start,
        "start=null 安卓行值 \"null\"(非法时钟); JVM 面填智能默认 08:00");
    assert_eq!("08:45", rows[0].end);
}

// ---- container-fold: time_table 双参包装容器口径(安卓 API35 生产面) ----
// 双 oracle: /tmp/optstring_audit/optstring_null_android_sdk35.txt object/array 行 —
// 对象 {"a":1} 与数组 [1,2] optString 两侧均返回 toString 紧凑 JSON, 不折 fallback。
// 对位基线 TimeTableUtils.kt:450-452(JSONObject.optString 双参)。
#[test]
fn android_time_slot_container_clocks_become_compact_json_not_smart_default() {
    let rows = parse_time_slot_rows(r#"[{"node":1,"start":{},"end":[]}]"#);
    assert_eq!("{}", rows[0].start,
        "start 为对象时安卓 optString 返回紧凑文本, JVM 面才折 fallback 08:00");
    assert_eq!("[]", rows[0].end, "end 为数组时安卓返回紧凑文本 \"[]\"; JVM 面折 09:40");

    let rows = parse_time_slot_rows(r#"[{"node":1,"start":{"a":1},"end":"08:45"}]"#);
    assert_eq!(r#"{"a":1}"#, rows[0].start, "嵌套对象 → 紧凑 JSON 文本");

    let rows = parse_time_slot_rows(r#"[{"node":1,"start":[1,2],"end":"08:45"}]"#);
    assert_eq!("[1,2]", rows[0].start, "数组 → 紧凑 JSON 文本");

    let rows = parse_time_slot_rows(r#"[{"node":1,"end":"08:45"}]"#);
    assert_eq!("08:00", rows[0].start, "缺键(opt==null)才折 smart fallback");

    let rows = parse_time_slot_rows(r#"[{"node":1,"start":null,"end":"08:45"}]"#);
    assert_eq!("null", rows[0].start, "显式 null 仍 \"null\"(optstring 批口径不回退)");
}

// 键序判别: 安卓 LinkedHashMap 插入序; serde_json 默认 Map=BTreeMap 字母序,
// 若解析路径走 serde_json 默认, toString 会给出 {"a":2,"z":1}(红)。
#[test]
fn android_time_slot_container_object_keys_keep_insertion_order() {
    let rows = parse_time_slot_rows(r#"[{"node":1,"start":{"z":1,"a":2},"end":"08:45"}]"#);
    assert_eq!(r#"{"z":1,"a":2}"#, rows[0].start,
        "安卓 JSONObject.toString 保插入序 z 前 a 后; 字母序实现输出 a 在前");
}

// 容器内数字走 JSONObject.numberToString: Double 精确 longValue 回环
// (1.0→1), -0 特判(-0.0→-0), 与 jw orgjson number_to_string_double 同口径。
#[test]
fn android_time_slot_container_numbers_use_number_to_string() {
    let rows = parse_time_slot_rows(r#"[{"node":1,"start":{"a":1.0,"b":-0.0,"c":1.5},"end":"08:45"}]"#);
    assert_eq!(r#"{"a":1,"b":-0,"c":1.5}"#, rows[0].start,
        "numberToString: 1.0→1(精确回环), -0.0→-0, 1.5→1.5");
}

// 容器内字符串经 JSONObject.quote 安卓面: '/' 恒转义, U+2028/2029 不转义。
#[test]
fn android_time_slot_container_strings_use_android_quote() {
    let rows = parse_time_slot_rows(r#"[{"node":1,"start":{"k":"a/b\u2028c"},"end":"08:45"}]"#);
    assert_eq!("{\"k\":\"a\\/b\u{2028}c\"}", rows[0].start,
        "安卓 JSONStringer.string: / → \\/, U+2028 原样");
}

// ordered_value_to_string: KeyOrder 保序面; Leaf(无排序信息)段退化 serde
// Map 现有遍历序(字母序), 但数字/转义仍走安卓口径, 逐字对位 jw orgjson.rs
// AndroidValue::java_to_string 段。
#[test]
fn android_orgjson_ordered_value_to_string_leaf_uses_android_scalar_semantics() {
    let value: serde_json::Value = serde_json::from_str(
        r#"{"z":1,"a":{"y":1.0,"x":[2,-0.0]},"s":"a/b"}"#,
    ).unwrap();
    assert_eq!(r#"{"a":{"x":[2,-0],"y":1},"s":"a\/b","z":1}"#,
        orgjson::ordered_value_to_string(&value, &orgjson::KeyOrder::Leaf),
        "无 KeyOrder 时按 serde Map 现有遍历序(字母序), 数字/转义仍走安卓面");
}

// ordered_value_to_string + 解析 sidecar: 插入序完整保留(多键乱序判别)。
#[test]
fn android_orgjson_ordered_value_to_string_with_sidecar_keeps_insertion_order() {
    let (value, order) = orgjson::strict_value_ordered(
        r#"{"z":1,"a":{"y":1.0,"x":[2,-0.0]},"s":"a/b"}"#,
    ).unwrap();
    assert_eq!(r#"{"z":1,"a":{"y":1,"x":[2,-0]},"s":"a\/b"}"#,
        orgjson::ordered_value_to_string(&value, &order),
        "sidecar 保序: z 前 a 后, 嵌套 y 前 x 后; numberToString 1.0→1, -0.0→-0");
}
