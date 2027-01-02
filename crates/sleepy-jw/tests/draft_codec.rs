//! JwImportDraftTest.kt(12 用例)+ JwSchoolSourceCodecTest.kt(7 用例)逐条移植。
//! JSON 变异用 serde_json Value 手术对位 org.json put/remove;
//! 期望值独立字面量, 不复用 Codec 产物。

use serde_json::{json, Value};
use sleepy_jw::catalog::{
    School, STATUS_GRAD_SUPPORTED, STATUS_GRAD_UNVERIFIED, STATUS_PENDING, STATUS_SUPPORTED,
    STATUS_UNVERIFIED,
};
use sleepy_jw::course::Course;
use sleepy_jw::draft::{
    JwImportDraftCodec, JwImportDraftPeriod, JwImportDraftPhase, JwImportDraftSnapshot,
};

fn school() -> School {
    School {
        sort_key: "H".into(),
        name: "哈尔滨工程大学".into(),
        url: "https://jw.example.edu.cn".into(),
        ty: Some("qz".into()),
        status: STATUS_SUPPORTED.into(),
        aliases: vec!["哈工程".into()],
        sort_key_full: "haerbingongchengdaxue".into(),
        enable_fetch: true,
        catalog_id: "school:hrbeu".into(),
        ..School::default()
    }
}

fn snapshot() -> JwImportDraftSnapshot {
    JwImportDraftSnapshot {
        school: school(),
        courses: vec![
            Course {
                course_type: 0,
                ..Course::new("高等数学", "教一101", "张老师", 1, 1, 2, 1, 16)
            },
            Course {
                course_type: 2,
                ..Course::new("实验课", "实验楼", "李老师", 3, 5, 5, 2, 8)
            },
        ],
        periods: vec![
            JwImportDraftPeriod {
                node: 1,
                start: "08:00".into(),
                end: "08:45".into(),
            },
            JwImportDraftPeriod {
                node: 2,
                start: "08:55".into(),
                end: "09:40".into(),
            },
        ],
        term_start_date: "2026-09-07".into(),
        table_name: "教务导入 - 哈工程".into(),
        smart_config_json: r#"{"enabled":true,"morningStart":"08:00"}"#.into(),
        ..JwImportDraftSnapshot::default()
    }
}

fn mutate(snap: &JwImportDraftSnapshot, f: impl FnOnce(&mut Value)) -> String {
    let mut v: Value = serde_json::from_str(&JwImportDraftCodec::to_json(snap)).unwrap();
    f(&mut v);
    v.to_string()
}

// ---- JwImportDraftTest ----

#[test]
fn snapshot_round_trips_all_import_confirmation_fields() {
    let snap = snapshot();
    let decoded = JwImportDraftCodec::from_json(&JwImportDraftCodec::to_json(&snap)).unwrap();
    assert_eq!(decoded, snap);
    assert_eq!(
        decoded.smart_config_json,
        r#"{"enabled":true,"morningStart":"08:00"}"#
    );
}

#[test]
fn login_draft_restoration_preserves_supported_access_but_reconfirms_unverified_entries() {
    let restored = |status: &str, url: &str, ty: Option<&str>| {
        let mut snap = snapshot();
        snap.phase = JwImportDraftPhase::WebviewLogin;
        snap.school.status = status.into();
        snap.school.url = url.into();
        snap.school.ty = ty.map(str::to_string);
        JwImportDraftCodec::from_json(&JwImportDraftCodec::to_json(&snap)).unwrap()
    };
    let url = "https://jw.example.edu.cn";
    assert!(!restored(STATUS_SUPPORTED, url, Some("qz")).requires_school_confirmation());
    assert!(!restored(STATUS_GRAD_SUPPORTED, url, Some("qz")).requires_school_confirmation());
    assert!(restored(STATUS_UNVERIFIED, url, Some("qz")).requires_school_confirmation());
    assert!(restored(STATUS_GRAD_UNVERIFIED, url, Some("qz")).requires_school_confirmation());
    assert!(restored(STATUS_PENDING, url, Some("qz")).requires_school_confirmation());
    assert!(restored("unknown_status", url, Some("qz")).requires_school_confirmation());
    assert!(restored(STATUS_SUPPORTED, "", Some("qz")).requires_school_confirmation());
    assert!(
        restored(STATUS_UNVERIFIED, url, Some("unknown_protocol")).requires_school_confirmation()
    );
    // 已解析预览不重开登录页, 也不丢弃已恢复课程。
    let mut preview = snapshot();
    preview.school.status = STATUS_UNVERIFIED.into();
    assert!(!preview.requires_school_confirmation());
}

#[test]
fn optional_school_values_remain_distinguishable_when_absent() {
    let minimal = JwImportDraftSnapshot {
        school: School {
            sort_key: "X".into(),
            name: "测试学校".into(),
            ..School::default()
        },
        ..JwImportDraftSnapshot::default()
    };
    let decoded = JwImportDraftCodec::from_json(&JwImportDraftCodec::to_json(&minimal)).unwrap();
    assert_eq!(decoded, minimal);
    assert_eq!(decoded.school.ty, None);
    assert!(decoded.school.aliases.is_empty());
}

#[test]
fn old_drafts_without_catalog_identity_remain_readable() {
    let json = mutate(&snapshot(), |v| {
        v["school"].as_object_mut().unwrap().remove("catalogId");
    });
    let restored = JwImportDraftCodec::from_json(&json).unwrap();
    assert_eq!(restored.school.stable_key(), "H_哈尔滨工程大学");
}

#[test]
fn drafts_preserve_unverified_admission_and_reject_unknown_status_upgrade() {
    let mut candidate = snapshot();
    candidate.school.status = STATUS_UNVERIFIED.into();
    let restored = JwImportDraftCodec::from_json(&JwImportDraftCodec::to_json(&candidate)).unwrap();
    assert!(restored.school.is_unverified());
    let upgraded = mutate(&candidate, |v| {
        v["school"]["status"] = json!("future_status")
    });
    assert_eq!(
        JwImportDraftCodec::from_json(&upgraded)
            .unwrap()
            .school
            .status,
        STATUS_PENDING
    );
    let nulled = mutate(&candidate, |v| v["school"]["type"] = Value::Null);
    assert_eq!(
        JwImportDraftCodec::from_json(&nulled).unwrap().school.ty,
        None
    );
}

#[test]
fn codec_rejects_unsupported_version_and_missing_required_fields() {
    assert_eq!(
        JwImportDraftCodec::from_json(r#"{"schemaVersion":99}"#),
        None
    );
    assert_eq!(
        JwImportDraftCodec::from_json(r#"{"schemaVersion":1,"school":{"name":""},"courses":[]}"#),
        None
    );
    assert_eq!(JwImportDraftCodec::from_json("not-json"), None);
}

#[test]
fn codec_rejects_malformed_course_and_period_entries() {
    let malformed_course = r#"{
        "schemaVersion":1,
        "school":{"sortKey":"X","name":"测试学校"},
        "courses":[{"name":"","day":1,"startNode":1,"endNode":1,"startWeek":1,"endWeek":1}],
        "periods":[]
    }"#;
    let malformed_period = r#"{
        "schemaVersion":1,
        "school":{"sortKey":"X","name":"测试学校"},
        "courses":[{"name":"课","day":1,"startNode":1,"endNode":1,"startWeek":1,"endWeek":1}],
        "periods":[{"node":0,"start":"08:00","end":"08:45"}]
    }"#;
    assert_eq!(JwImportDraftCodec::from_json(malformed_course), None);
    assert_eq!(JwImportDraftCodec::from_json(malformed_period), None);
}

#[test]
fn webview_draft_round_trips_without_courses() {
    let webview = JwImportDraftSnapshot {
        school: school(),
        phase: JwImportDraftPhase::WebviewLogin,
        ..JwImportDraftSnapshot::default()
    };
    let decoded = JwImportDraftCodec::from_json(&JwImportDraftCodec::to_json(&webview)).unwrap();
    assert_eq!(decoded, webview);
    assert_eq!(decoded.phase, JwImportDraftPhase::WebviewLogin);
}

#[test]
fn editable_semester_text_preserves_invalid_incomplete_and_formatted_input() {
    for typed in ["367", "", "abc", "2147483648", "00024"] {
        let json = mutate(&snapshot(), |v| v["termWeekText"] = json!(typed));
        let restored = JwImportDraftCodec::from_json(&json).unwrap_or_else(|| {
            panic!("Editor text is recoverable even before validation: {typed}")
        });
        let encoded: Value = serde_json::from_str(&JwImportDraftCodec::to_json(&restored)).unwrap();
        assert_eq!(
            encoded["termWeekText"],
            json!(typed),
            "Raw editor text must survive exactly"
        );
        assert_eq!(restored.term_week_count, 0);
        assert_eq!(restored.courses, snapshot().courses);
        assert_eq!(restored.periods, snapshot().periods);
    }
}

#[test]
fn editor_text_does_not_relax_numeric_week_bounds_or_coerce_other_json_types() {
    let mut outside = snapshot();
    outside.term_week_count = 367;
    let json = mutate(&outside, |v| v["termWeekText"] = json!("367"));
    assert_eq!(JwImportDraftCodec::from_json(&json), None);
    for invalid in [Value::Null, json!(367), json!(true), json!([])] {
        let json = mutate(&snapshot(), |v| v["termWeekText"] = invalid.clone());
        assert_eq!(
            JwImportDraftCodec::from_json(&json),
            None,
            "Only a JSON string is accepted when editor text is present: {invalid}"
        );
    }
}

#[test]
fn legacy_drafts_without_editor_text_retain_their_explicit_semester_length() {
    let mut legacy = snapshot();
    legacy.term_week_count = 24;
    let json = mutate(&legacy, |v| {
        v.as_object_mut().unwrap().remove("termWeekText");
    });
    let restored = JwImportDraftCodec::from_json(&json).unwrap();
    assert_eq!(restored, legacy);
    assert_eq!(restored.term_week_count, 24);
    let encoded: Value = serde_json::from_str(&JwImportDraftCodec::to_json(&restored)).unwrap();
    assert!(encoded.get("termWeekText").is_none());
}

#[test]
fn json_uses_explicit_schema_and_preserves_course_ordering() {
    let json = JwImportDraftCodec::to_json(&snapshot());
    assert!(json.contains("\"schemaVersion\":1"));
    assert!(json.find("高等数学").unwrap() < json.find("实验课").unwrap());
    assert!(json.contains("\"type\":2"));
}

// ---- JwSchoolSourceCodecTest ----

fn source_school() -> School {
    School {
        sort_key: "H".into(),
        name: "哈尔滨示例大学".into(),
        url: "https://jw.example.edu.cn/".into(),
        ty: Some("wisedu".into()),
        catalog_id: "example-university-undergraduate".into(),
        ..School::default()
    }
}

#[test]
fn source_snapshot_preserves_school_identity_and_protocol_entry() {
    let s = source_school();
    let decoded = JwImportDraftCodec::school_from_source_json(
        &JwImportDraftCodec::to_school_source_json(&s),
        std::slice::from_ref(&s),
        true,
    )
    .unwrap();
    assert_eq!(decoded.name, "哈尔滨示例大学");
    assert_eq!(decoded.url, "https://jw.example.edu.cn/");
    assert_eq!(decoded.ty.as_deref(), Some("wisedu"));
    assert_eq!(decoded.catalog_id, "example-university-undergraduate");
}

#[test]
fn non_jw_and_malformed_snapshots_are_not_eligible_for_update() {
    assert_eq!(
        JwImportDraftCodec::school_from_source_json("", &[], true),
        None
    );
    assert_eq!(
        JwImportDraftCodec::school_from_source_json(
            r#"{"schemaVersion":1,"sourceType":"file"}"#,
            &[],
            true
        ),
        None
    );
    assert_eq!(
        JwImportDraftCodec::school_from_source_json("not json", &[], true),
        None
    );
    let snap = JwImportDraftCodec::to_school_source_json(&School::new(
        "H",
        "学校",
        "https://jw.example.edu",
        Some("wisedu"),
    ));
    assert_eq!(
        JwImportDraftCodec::school_from_source_json(&snap, &[], false),
        None
    );
}

#[test]
fn source_url_is_taken_from_the_catalog_instead_of_an_imported_snapshot() {
    let s = source_school();
    let forged = JwImportDraftCodec::to_school_source_json(&School {
        url: "https://attacker.example/login".into(),
        ..s.clone()
    });
    let resolved =
        JwImportDraftCodec::school_from_source_json(&forged, std::slice::from_ref(&s), true)
            .unwrap();
    assert_eq!(resolved.url, "https://jw.example.edu.cn/");
    assert_eq!(resolved.catalog_id, "example-university-undergraduate");
}

#[test]
fn unknown_catalog_identity_cannot_enable_an_update_action() {
    let s = source_school();
    let forged = JwImportDraftCodec::to_school_source_json(&School {
        url: "https://attacker.example/login".into(),
        catalog_id: "unknown-school".into(),
        ..s.clone()
    });
    assert_eq!(
        JwImportDraftCodec::school_from_source_json(&forged, &[s], true),
        None
    );
}

#[test]
fn catalog_identity_cannot_override_a_mismatched_school_name_or_protocol() {
    let s = source_school();
    let forged = JwImportDraftCodec::to_school_source_json(&School {
        name: "另一所学校".into(),
        ty: Some("newzf".into()),
        ..s.clone()
    });
    assert_eq!(
        JwImportDraftCodec::school_from_source_json(&forged, &[s], true),
        None
    );
}

#[test]
fn verified_custom_school_outside_catalog_keeps_its_exact_url() {
    let s = School::new(
        "",
        "自定义教务",
        "https://jw.custom.example/login",
        Some("wisedu"),
    );
    let resolved = JwImportDraftCodec::school_from_source_json(
        &JwImportDraftCodec::to_school_source_json(&s),
        &[],
        true,
    )
    .unwrap();
    assert_eq!(resolved.url, "https://jw.custom.example/login");
    assert_eq!(resolved.name, "自定义教务");
}

#[test]
fn custom_source_cannot_use_unsafe_url_or_missing_trust_marker() {
    let custom = School::new(
        "",
        "自定义教务",
        "https://user:pass@jw.example/login",
        Some("wisedu"),
    );
    assert_eq!(
        JwImportDraftCodec::school_from_source_json(
            &JwImportDraftCodec::to_school_source_json(&custom),
            &[],
            true
        ),
        None
    );
    assert_eq!(
        JwImportDraftCodec::school_from_source_json(
            &JwImportDraftCodec::to_school_source_json(&School {
                url: "javascript:alert(1)".into(),
                ..custom.clone()
            }),
            &[],
            true
        ),
        None
    );
    assert_eq!(
        JwImportDraftCodec::school_from_source_json(
            &JwImportDraftCodec::to_school_source_json(&School {
                url: "https://jw.example/login".into(),
                ..custom
            }),
            &[],
            false
        ),
        None
    );
}
// ---- toIntOrNull / toLongOrNull Unicode Nd 语义(修复轮 1 Important 2) ----
// Kotlin toIntOrNull 按 UTF-16 Char 走 Character.digit(cp,10): BMP 内 Nd
// (全角/阿拉伯-印度数字等)合法; 增补平面(U+1D7D8 数学双线体等)char 重载
// 不识别 → None。红证形态: 单位数(两位数会被范围检查偶然拒)。

#[test]
fn fullwidth_week_text_is_accepted_like_android() {
    // 全角 "１６" 安卓 toIntOrNull=16 → 确认通过; 恢复链 count 同步。
    let jw_courses = [Course::new("课", "", "", 1, 1, 2, 1, 16)];
    assert_eq!(
        sleepy_jw::draft::validate_confirmed_weeks(&jw_courses, "１６").unwrap(),
        16
    );
    let mut snap = snapshot();
    snap.term_week_text = Some("１６".into());
    let restored = sleepy_jw::draft::restore_draft_config(&snap);
    assert_eq!(restored.term_week_text, "１６");
    assert_eq!(restored.term_week_count, 16);
}

#[test]
fn supplementary_plane_digits_are_rejected_even_single_digit() {
    // U+1D7E0 = 数学双线体 8(增补平面), 单位数分钟/周数形态。
    let jw_courses = [Course::new("课", "", "", 1, 1, 2, 1, 1)];
    assert!(sleepy_jw::draft::validate_confirmed_weeks(&jw_courses, "\u{1D7D8}").is_err());
    let mut snap = snapshot();
    snap.term_week_text = Some("\u{1D7E0}".into());
    assert_eq!(
        sleepy_jw::draft::restore_draft_config(&snap).term_week_count,
        0
    );
    // Codec termWeekCount 走同一解析: 全角字符串数字合法, 增补平面拒绝。
    let ok = mutate(&snapshot(), |v| {
        v["termWeekCount"] = json!("２４");
    });
    assert_eq!(
        JwImportDraftCodec::from_json(&ok).unwrap().term_week_count,
        24
    );
    let bad = mutate(&snapshot(), |v| {
        v["termWeekCount"] = json!("\u{1D7DA}\u{1D7DC}");
    });
    assert!(JwImportDraftCodec::from_json(&bad).is_none());
}

#[test]
fn arabic_indic_and_other_bmp_nd_digits_parse() {
    // 阿拉伯-印度数字 ٢٤ (U+0662 U+0664) = 24; 天城体 २४ (U+0968 U+096A) = 24。
    let mut snap = snapshot();
    snap.term_week_text = Some("٢٤".into());
    assert_eq!(
        sleepy_jw::draft::restore_draft_config(&snap).term_week_count,
        24
    );
    snap.term_week_text = Some("२४".into());
    assert_eq!(
        sleepy_jw::draft::restore_draft_config(&snap).term_week_count,
        24
    );
}

#[test]
fn ascii_quirks_are_preserved_after_unicode_fix() {
    let mut snap = snapshot();
    // 无 trim: 首尾空白拒绝。
    snap.term_week_text = Some(" 24".into());
    assert_eq!(
        sleepy_jw::draft::restore_draft_config(&snap).term_week_count,
        0
    );
    // +/- 前缀合法; 溢出 None; i32 边界。
    snap.term_week_text = Some("+24".into());
    assert_eq!(
        sleepy_jw::draft::restore_draft_config(&snap).term_week_count,
        24
    );
    snap.term_week_text = Some("-0".into());
    assert_eq!(
        sleepy_jw::draft::restore_draft_config(&snap).term_week_count,
        0
    );
    snap.term_week_text = Some("2147483648".into());
    assert_eq!(
        sleepy_jw::draft::restore_draft_config(&snap).term_week_count,
        0
    );
    snap.term_week_text = Some("-2147483648".into());
    assert_eq!(
        sleepy_jw::draft::restore_draft_config(&snap).term_week_count,
        -2147483648
    );
    snap.term_week_text = Some("24x".into());
    assert_eq!(
        sleepy_jw::draft::restore_draft_config(&snap).term_week_count,
        0
    );
    // 非 Nd 的字母数字形态(罗马数字/带圈数字)拒绝。
    snap.term_week_text = Some("②④".into());
    assert_eq!(
        sleepy_jw::draft::restore_draft_config(&snap).term_week_count,
        0
    );
}

#[test]
fn source_metadata_long_path_ascii_and_bounds_are_preserved() {
    // JwSgSourceMetadata.kt:41 value.toString().toLongOrNull(): 消费点限定
    // value is Number(org.json 数字串会转 Number, 但全角串 Character.digit
    // 判 ASCII 才转 → 全角串在安卓仍是 String 被 is Number 拒), 故 long 路径
    // 实际输入恒 ASCII; 修复不得改变 Number 主路径与边界。
    let ok = r#"{"schemaVersion":1,"config":{"semesterTotalWeeks":24,"firstDayOfWeek":7}}"#;
    assert!(sleepy_jw::draft::JwSgSourceMetadata::read(ok).is_some());
    let over = r#"{"schemaVersion":1,"config":{"semesterTotalWeeks":367}}"#;
    assert!(sleepy_jw::draft::JwSgSourceMetadata::read(over).is_none());
    let neg = r#"{"schemaVersion":1,"config":{"defaultBreakDuration":-1}}"#;
    assert!(sleepy_jw::draft::JwSgSourceMetadata::read(neg).is_none());
}

// ---- optstring-microfix: 双参 optString 安卓 API35 生产面 ----
// 安卓 optString(k,fb) 对显式 JSON null 返回 "null" 而非 fallback
// (双 oracle /tmp/optstring_audit/optstring_null_android_sdk35.txt);
// 对位 JwImportDraft.kt:80 phase / :194 aliases(JSONArray.optString(i,""))。

#[test]
fn android_draft_phase_null_rejects_whole_snapshot() {
    let snap = snapshot();
    let text = mutate(&snap, |v| v["phase"] = Value::Null);
    assert!(
        JwImportDraftCodec::from_json(&text).is_none(),
        "phase=null 安卓口径 \"null\" 非合法相位 → 整份拒绝; JVM 面回落默认相位接受"
    );
}

#[test]
fn android_draft_aliases_null_element_becomes_literal_null_alias() {
    let snap = snapshot();
    let text = mutate(&snap, |v| v["school"]["aliases"] = json!(["哈工程", null]));
    let decoded = JwImportDraftCodec::from_json(&text)
        .expect("aliases null 元素安卓口径成 \"null\" 别名, 草稿保留");
    assert_eq!(
        vec!["哈工程".to_string(), "null".to_string()],
        decoded.school.aliases,
        "JSONArray.optString(i,\"\") 对 null 返回 \"null\"; JVM 面空串触发整校拒收"
    );
}
