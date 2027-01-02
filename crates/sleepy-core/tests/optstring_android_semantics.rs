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
    )
    .unwrap();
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
    assert_eq!(
        "null", courses[0].name,
        "courseName=null 安卓 \"null\" 非 blank 即停; JVM 面空串继续取 name=真名"
    );
}

#[test]
fn android_helpers_weeks_null_rejects_row_without_alias_fallback() {
    let source = r#"[{"courseName":"课","weekday":1,"startSection":1,"endSection":2,"weeksStr":null,"week":"1-16","room":"A101","teacher":"张老师"}]"#;
    let courses = compat::parse(source, &[], false);
    assert!(
        courses.is_empty(),
        "weeksStr=null 安卓 \"null\" 无周次直接拒绝; JVM 面空串继续取 week 别名产课"
    );
}

#[test]
fn android_helpers_room_teacher_null_stop_alias_fallback() {
    let source = r#"[{"courseName":"课","weekday":1,"startSection":1,"endSection":2,"weeksStr":"1-16","room":null,"classroom":"B202","teacher":null,"teacherName":"李老师"}]"#;
    let courses = compat::parse(source, &[], false);
    assert_eq!(1, courses.len());
    assert_eq!("null", courses[0].room, "room=null 不试 classroom 别名");
    assert_eq!(
        "null", courses[0].teacher,
        "teacher=null 不试 teacherName 别名"
    );
}

// ---- 抽验: jz xmu SKDD null 不做 YPSJDD 兜底 (基线 :462) ----
#[test]
fn android_jz_xmu_skdd_null_does_not_fall_back_to_ypsjdd() {
    let source = r#"<script>var scheduleList=[{"KCM":"数学","SKJS":null,"SKDD":null,"YPSJDD":"备用地点","SKZC":"101","KSJC":3,"JSJC":4,"SKXQ":7}];</script>"#;
    let courses = jz::parse_jz_xmu(source);
    assert_eq!(2, courses.len(), "SKZC=101 → 第 1/3 周各一课");
    for c in &courses {
        assert_eq!(
            "null", c.room,
            "SKDD=null 安卓 \"null\" 非 blank 不兜底; JVM 面空串回退 YPSJDD=备用地点"
        );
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
    assert_eq!(
        "null", unbound.time_json,
        "t=null 安卓恢复 \"null\" 文本; JVM 面保持当前值 current-t"
    );
    assert_eq!(
        "null", unbound.smart_config_json,
        "s=null 安卓恢复 \"null\" 文本; JVM 面保持 current-s"
    );
}

// ---- 点 9: time_table 双参包装(容器口径不属本次, 锁不变) ----
#[test]
fn android_time_slot_null_clocks_become_literal_null_not_smart_default() {
    let rows = parse_time_slot_rows(r#"[{"node":1,"start":null,"end":"08:45"}]"#);
    assert_eq!(1, rows.len());
    assert_eq!(
        "null", rows[0].start,
        "start=null 安卓行值 \"null\"(非法时钟); JVM 面填智能默认 08:00"
    );
    assert_eq!("08:45", rows[0].end);
}

// ---- container-fold: time_table 双参包装容器口径(安卓 API35 生产面) ----
// 双 oracle: /tmp/optstring_audit/optstring_null_android_sdk35.txt object/array 行 —
// 对象 {"a":1} 与数组 [1,2] optString 两侧均返回 toString 紧凑 JSON, 不折 fallback。
// 对位基线 TimeTableUtils.kt:450-452(JSONObject.optString 双参)。
#[test]
fn android_time_slot_container_clocks_become_compact_json_not_smart_default() {
    let rows = parse_time_slot_rows(r#"[{"node":1,"start":{},"end":[]}]"#);
    assert_eq!(
        "{}", rows[0].start,
        "start 为对象时安卓 optString 返回紧凑文本, JVM 面才折 fallback 08:00"
    );
    assert_eq!(
        "[]", rows[0].end,
        "end 为数组时安卓返回紧凑文本 \"[]\"; JVM 面折 09:40"
    );

    let rows = parse_time_slot_rows(r#"[{"node":1,"start":{"a":1},"end":"08:45"}]"#);
    assert_eq!(r#"{"a":1}"#, rows[0].start, "嵌套对象 → 紧凑 JSON 文本");

    let rows = parse_time_slot_rows(r#"[{"node":1,"start":[1,2],"end":"08:45"}]"#);
    assert_eq!("[1,2]", rows[0].start, "数组 → 紧凑 JSON 文本");

    let rows = parse_time_slot_rows(r#"[{"node":1,"end":"08:45"}]"#);
    assert_eq!("08:00", rows[0].start, "缺键(opt==null)才折 smart fallback");

    let rows = parse_time_slot_rows(r#"[{"node":1,"start":null,"end":"08:45"}]"#);
    assert_eq!(
        "null", rows[0].start,
        "显式 null 仍 \"null\"(optstring 批口径不回退)"
    );
}

// 键序判别: 安卓 LinkedHashMap 插入序; serde_json 默认 Map=BTreeMap 字母序,
// 若解析路径走 serde_json 默认, toString 会给出 {"a":2,"z":1}(红)。
#[test]
fn android_time_slot_container_object_keys_keep_insertion_order() {
    let rows = parse_time_slot_rows(r#"[{"node":1,"start":{"z":1,"a":2},"end":"08:45"}]"#);
    assert_eq!(
        r#"{"z":1,"a":2}"#, rows[0].start,
        "安卓 JSONObject.toString 保插入序 z 前 a 后; 字母序实现输出 a 在前"
    );
}

// 容器内数字走 JSONObject.numberToString: Double 精确 longValue 回环
// (1.0→1), -0 特判(-0.0→-0), 与 jw orgjson number_to_string_double 同口径。
#[test]
fn android_time_slot_container_numbers_use_number_to_string() {
    let rows =
        parse_time_slot_rows(r#"[{"node":1,"start":{"a":1.0,"b":-0.0,"c":1.5},"end":"08:45"}]"#);
    assert_eq!(
        r#"{"a":1,"b":-0,"c":1.5}"#, rows[0].start,
        "numberToString: 1.0→1(精确回环), -0.0→-0, 1.5→1.5"
    );
}

// 容器内字符串经 JSONObject.quote 安卓面: '/' 恒转义, U+2028/2029 不转义。
#[test]
fn android_time_slot_container_strings_use_android_quote() {
    let rows = parse_time_slot_rows(r#"[{"node":1,"start":{"k":"a/b\u2028c"},"end":"08:45"}]"#);
    assert_eq!(
        "{\"k\":\"a\\/b\u{2028}c\"}", rows[0].start,
        "安卓 JSONStringer.string: / → \\/, U+2028 原样"
    );
}

// ordered_value_to_string: KeyOrder 保序面; Leaf(无排序信息)段退化 serde
// Map 现有遍历序(字母序), 但数字/转义仍走安卓口径, 逐字对位 jw orgjson.rs
// AndroidValue::java_to_string 段。
#[test]
fn android_orgjson_ordered_value_to_string_leaf_uses_android_scalar_semantics() {
    let value: serde_json::Value =
        serde_json::from_str(r#"{"z":1,"a":{"y":1.0,"x":[2,-0.0]},"s":"a/b"}"#).unwrap();
    assert_eq!(
        r#"{"a":{"x":[2,-0],"y":1},"s":"a\/b","z":1}"#,
        orgjson::ordered_value_to_string(&value, &orgjson::KeyOrder::Leaf),
        "无 KeyOrder 时按 serde Map 现有遍历序(字母序), 数字/转义仍走安卓面"
    );
}

// ordered_value_to_string + 解析 sidecar: 插入序完整保留(多键乱序判别)。
#[test]
fn android_orgjson_ordered_value_to_string_with_sidecar_keeps_insertion_order() {
    let (value, order) =
        orgjson::strict_value_ordered(r#"{"z":1,"a":{"y":1.0,"x":[2,-0.0]},"s":"a/b"}"#).unwrap();
    assert_eq!(
        r#"{"z":1,"a":{"y":1,"x":[2,-0]},"s":"a\/b"}"#,
        orgjson::ordered_value_to_string(&value, &order),
        "sidecar 保序: z 前 a 后, 嵌套 y 前 x 后; numberToString 1.0→1, -0.0→-0"
    );
}

// ---- container-fold 修复轮 1: 安卓 API35 JSONArray 构造词法面(保序) ----
// 评审 P1: strict_value_ordered 是 JVM org.json 宽容面(对象尾逗号接受/
// NaN/Infinity 落串/字面量大小写敏感/整数只走十进制且拒尾随垃圾);
// 安卓 API35 JSONArray(JSONTokener) 构造: 对象尾逗号/NaN/Infinity/裸数字键
// 抛异常 → TimeTableUtils.parseTimeSlotRowsUncached catch → 12 行智能默认;
// 保留数组尾逗号(JavaNull 占位, 转对象失败同样整表回退)/单引号/无引号键/
// 尾部垃圾容忍(控制器裁决 progress.md:734)。

#[test]
fn android_time_slot_constructor_rejects_object_trailing_comma() {
    let rows = parse_time_slot_rows(r#"[{"node":1,"start":"08:00","end":"08:45",}]"#);
    assert_eq!(
        12,
        rows.len(),
        "对象尾逗号安卓构造抛 JSONException → 12 行智能默认; JVM 面接受 → 1 行"
    );
    assert_eq!("08:00", rows[0].start, "回退后 node1 智能默认 08:00");
}

#[test]
fn android_time_slot_constructor_rejects_nan_and_infinity_literals() {
    let rows = parse_time_slot_rows(r#"[{"node":1,"start":NaN,"end":"08:45"}]"#);
    assert_eq!(12, rows.len(),
        "NaN 先落 Double 再被 checkDouble 拒(构造期 JSONException) → 12 行; JVM 面落串 \"NaN\" → 1 行");
    let rows = parse_time_slot_rows(r#"[{"node":1,"start":Infinity,"end":"08:45"}]"#);
    assert_eq!(12, rows.len(), "Infinity 同 NaN 拒(不落串) → 12 行");
    let rows = parse_time_slot_rows(r#"[{"node":1,"start":-Infinity,"end":"08:45"}]"#);
    assert_eq!(12, rows.len(), "-Infinity 同拒 → 12 行");
}

#[test]
fn android_time_slot_constructor_tolerates_trailing_garbage_after_array() {
    let rows = parse_time_slot_rows(r#"[{"node":1,"start":"08:00","end":"08:45"}] 尾部垃圾"#);
    assert_eq!(1, rows.len(),
        "安卓 JSONArray(JSONTokener) 只取 nextValue, 尾部垃圾容忍 → 1 行; JVM 面全量消费拒绝 → 12 行");
}

#[test]
fn android_time_slot_constructor_accepts_single_quotes_and_unquoted_keys() {
    let rows = parse_time_slot_rows(r#"[{node:1,start:'08:00',end:'08:45'}]"#);
    assert_eq!(1, rows.len(), "单引号/裸键安卓 tolerant → 1 行");
    assert_eq!("08:00", rows[0].start);
}

#[test]
fn android_time_slot_constructor_array_trailing_comma_placeholder_fails_row_object() {
    let rows = parse_time_slot_rows(r#"[{"node":1,"start":"08:00","end":"08:45"},]"#);
    assert_eq!(
        12,
        rows.len(),
        "数组尾逗号追加 JavaNull 占位, getJSONObject 失败 → 整表回退 12 行"
    );
}

#[test]
fn android_time_slot_constructor_case_insensitive_literals() {
    let rows = parse_time_slot_rows(r#"[{"node":1,"start":NULL,"end":"08:45"}]"#);
    assert_eq!(1, rows.len());
    assert_eq!(
        "null", rows[0].start,
        "NULL 忽略大小写 → JSONObject.NULL → optString \"null\""
    );
    let rows = parse_time_slot_rows(r#"[{"node":1,"start":"08:00","end":TRUE, "edge":null}]"#);
    assert_eq!(1, rows.len(), "TRUE 忽略大小写 → Bool(true), 不强拒");
}

#[test]
fn android_time_slot_constructor_hex_and_octal_numbers() {
    let rows = parse_time_slot_rows(r#"[{"node":0x10,"start":"08:00","end":"08:45"}]"#);
    assert_eq!(16, rows[0].node, "0x10 → 16(十六进制去前缀解析)");
    let rows = parse_time_slot_rows(r#"[{"node":010,"start":"08:00","end":"08:45"}]"#);
    assert_eq!(
        8, rows[0].node,
        "前导 0 且长度>1 → 八进制 010 = 8; JVM 面十进制 10"
    );
}

#[test]
fn android_time_slot_constructor_rejects_bare_numeric_object_key() {
    let rows = parse_time_slot_rows(r#"[{1:2,"start":"08:00","end":"08:45"}]"#);
    assert_eq!(
        12,
        rows.len(),
        "readObject 键必须 String, 裸数字键解析成 Int → JSONException → 12 行"
    );
}

// ---- vts-fold: value_to_string 全仓安卓口径收口判别锁 ----
// 真源 task-vts-fold-brief.md; 基线 b356e2349 逐消费点对位见
// task-vts-fold-report.md §1。标量 Double 面 = Double.toString(保留 .0),
// 容器面 = numberToString + android_quote + 插入序(jw orgjson.rs 已评审参照)。

// 单点标量面: Double.toString 保留 ".0"/"-0.0", 科学计数 Java 词法
// (1e21 → "1.0E21", serde 面输出 "1e21" 红)。对位 jw get_string Double 分支。
#[test]
fn android_orgjson_value_to_string_scalar_double_uses_double_to_string() {
    use serde_json::json;
    assert_eq!("1.0", orgjson::value_to_string(&json!(1.0)));
    assert_eq!("-0.0", orgjson::value_to_string(&json!(-0.0)));
    assert_eq!(
        "1.0E21",
        orgjson::value_to_string(&json!(1e21)),
        "Java Double.toString 科学计数; serde 面 1e21 红"
    );
    assert_eq!("1.0E-4", orgjson::value_to_string(&json!(1e-4)));
    assert_eq!("1.5", orgjson::value_to_string(&json!(1.5)));
    assert_eq!("7", orgjson::value_to_string(&json!(7)));
    assert_eq!(
        "s",
        orgjson::value_to_string(&json!("s")),
        "String 原样裸串"
    );
    assert_eq!("null", orgjson::value_to_string(&json!(null)));
    assert_eq!("true", orgjson::value_to_string(&json!(true)));
}

// 单点容器面: numberToString(1.0→1, -0.0→-0) + android_quote('/' 恒转义)。
// serde 序列化面 1.0 保留 .0、斜杠不转义, 双红。
#[test]
fn android_orgjson_value_to_string_container_uses_number_to_string_and_quote() {
    let value: serde_json::Value =
        serde_json::from_str(r#"{"a":1.0,"b":-0.0,"s":"a/b","c":"x\ny\u0001z"}"#).unwrap();
    assert_eq!(
        r#"{"a":1,"b":-0,"c":"x\ny\u0001z","s":"a\/b"}"#,
        orgjson::value_to_string(&value),
        "容器 numberToString 1.0→1/-0.0→-0; quote '/' 转义、\\n 缩写、U+0001 小写; Leaf 无 sidecar 退化 serde 字母序");
}

// ---- vts-fold 消费点 5: model restored_for_unbind 容器口径 ----
// 基线 TimeTableEntity.kt:121-123 optString("t"/"s", fallback): 容器值 →
// toString 插入序紧凑文本(历史脏数据/外部快照可达), 不折 fallback。
#[test]
fn android_unbind_snapshot_container_columns_restore_insertion_order_json() {
    let table = TimeTable {
        time_json: "current-t".into(),
        smart_config_json: "current-s".into(),
        pre_bind_snapshot_json: r#"{"n":1,"t":{"z":1.0,"a":"p/q"},"s":[1,"a/b",null]}"#.into(),
        ..Default::default()
    };
    let unbound = table.restored_for_unbind();
    assert_eq!(
        r#"{"z":1,"a":"p\/q"}"#, unbound.time_json,
        "容器 t → toString: z 前 a 后插入序, 1.0→1 numberToString, '/' 转义"
    );
    assert_eq!(
        r#"[1,"a\/b",null]"#, unbound.smart_config_json,
        "数组 s → toString 紧凑文本, 字符串元素带引号且 '/' 转义"
    );
}

// vts-fold 消费点 5 构造词法: 安卓 JSONObject(preBindSnapshotJson) 拒对象
// 尾逗号(runCatching null → 按原样解绑); 尾部垃圾容忍(只取 nextValue)。
#[test]
fn android_unbind_snapshot_constructor_rejects_object_trailing_comma_tolerates_garbage() {
    let bad = TimeTable {
        time_json: "current-t".into(),
        pre_bind_snapshot_json: r#"{"n":9,"t":"restored",}"#.into(),
        ..Default::default()
    };
    let unbound = bad.restored_for_unbind();
    assert_eq!(
        "current-t", unbound.time_json,
        "对象尾逗号安卓构造抛异常 → 快照 null → 兼容列保持当前值; JVM 面接受会恢复 restored"
    );
    let garbage = TimeTable {
        time_json: "current-t".into(),
        pre_bind_snapshot_json: r#"{"n":9,"t":"restored"} 尾部垃圾"#.into(),
        ..Default::default()
    };
    let unbound = garbage.restored_for_unbind();
    assert_eq!(
        "restored", unbound.time_json,
        "安卓构造只取 nextValue, 尾部垃圾容忍"
    );
}

// ---- vts-fold 消费点 6: sanitize_time_json_for_display 非对象元素 ----
// 基线 TimeTableUtils.kt:766-782 optJSONObject ?: continue 只跳过改写,
// array.toString() 仍序列化全部元素(JSONStringer.value 面)。
#[test]
fn android_sanitize_non_object_items_serialize_with_android_value_face() {
    use sleepy_core::time_table::sanitize_time_json_for_display;
    // 字符串元素: toString 带引号 + '/' 转义(旧 value_to_string 裸串无引号, 红)。
    let src = r#"["x/y",{"node":1,"start":" 08:00 ","end":"08:45"}]"#;
    assert_eq!(
        r#"["x\/y",{"node":1,"start":"08:00","end":"08:45"}]"#,
        sanitize_time_json_for_display(src),
        "非对象字符串元素进 array.toString 必须带引号且安卓 quote"
    );
    // 数字元素: numberToString 1.0→1, -0.0→-0(旧 serde 面保留 .0, 红)。
    let src = r#"[1.0,-0.0,{"node":1,"start":" 08:00 ","end":"08:45"}]"#;
    assert_eq!(
        r#"[1,-0,{"node":1,"start":"08:00","end":"08:45"}]"#,
        sanitize_time_json_for_display(src),
        "非对象数字元素 numberToString: 1.0→1, -0.0→-0"
    );
    // 嵌套对象元素: 键保插入序 z 前 a 后(旧 serde 字母序, 红)。
    let src = r#"[{"z":1.0,"a":"p/q"},{"node":1,"start":" 08:00 ","end":"08:45"}]"#;
    assert_eq!(
        r#"[{"z":1,"a":"p\/q"},{"node":1,"start":"08:00","end":"08:45"}]"#,
        sanitize_time_json_for_display(src),
        "非对象容器元素键保插入序 + numberToString + quote"
    );
    // 对象行内嵌套值键序同样保留(render_object child 子树)。
    let src = r#"[{"node":1,"start":" 08:00 ","end":"08:45","meta":{"z":1.0,"a":"p/q"}}]"#;
    assert_eq!(
        r#"[{"node":1,"start":"08:00","end":"08:45","meta":{"z":1,"a":"p\/q"}}]"#,
        sanitize_time_json_for_display(src),
        "对象行嵌套容器值键序/数字/quote 同安卓面"
    );
}
