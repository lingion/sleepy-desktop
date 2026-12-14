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

#[test]
fn time_slot_container_clocks_keep_fallback_out_of_scope() {
    // 容器口径偏差(安卓 toString vs 桌面 fallback)不属本批, 锁现状不变。
    let rows = parse_time_slot_rows(r#"[{"node":1,"start":{},"end":[]}]"#);
    assert_eq!("08:00", rows[0].start, "容器仍走 fallback(本批禁顺手改)");
    assert_eq!("09:40", rows[0].end, "node1 smart_end_default=09:40");
}
