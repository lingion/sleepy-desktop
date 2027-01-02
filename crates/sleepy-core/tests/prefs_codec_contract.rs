//! 契约锁: MigrationPrefsCodec 直译 + 备份互通 (core-2)
//! 对安卓 app/src/test/.../MigrationPrefsCodecTest.kt 逐条, 另补信封默认值/未知字段/截断/保序。

use indexmap::IndexMap;
use sleepy_core::prefs::codec::{
    apply, collect, decode, encode, PrefType, PrefValue, PrefsFileSnapshot, PrefsSnapshot,
    PERSISTED_STATE, PREFERENCES, WIDGETS,
};

fn entries(pairs: Vec<(&str, PrefValue)>) -> IndexMap<String, PrefValue> {
    pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect()
}

#[test]
fn roundtrip_preserves_all_six_value_types() {
    let src = entries(vec![
        ("dark", PrefValue::bool(true)),
        ("weekCount", PrefValue::int(20)),
        ("installedAt", PrefValue::long(1_727_000_000_000)),
        ("fontScale", PrefValue::float(1.25)),
        ("tableId", PrefValue::string("42")),
        ("quickKeys", PrefValue::string_set(vec!["a", "b"])),
    ]);
    let snapshot = PrefsSnapshot {
        files: IndexMap::from([("sleepy_prefs".to_string(), collect(src))]),
    };
    let text = encode(&snapshot);
    let decoded = decode(&text).unwrap();

    let mut dst = IndexMap::new();
    apply(&mut dst, decoded.files.get("sleepy_prefs").unwrap(), false);

    assert_eq!(dst.get("dark").unwrap(), &PrefValue::bool(true));
    assert_eq!(dst.get("weekCount").unwrap(), &PrefValue::int(20));
    assert_eq!(
        dst.get("installedAt").unwrap(),
        &PrefValue::long(1_727_000_000_000)
    );
    assert_eq!(dst.get("fontScale").unwrap(), &PrefValue::float(1.25));
    assert_eq!(dst.get("tableId").unwrap(), &PrefValue::string("42"));
    assert_eq!(
        dst.get("quickKeys").unwrap(),
        &PrefValue::string_set(vec!["a", "b"])
    );
}

#[test]
fn overwrite_mode_clears_keys_absent_from_package() {
    let src = entries(vec![("keep", PrefValue::string("v"))]);
    let snapshot = PrefsSnapshot {
        files: IndexMap::from([("f".to_string(), collect(src))]),
    };
    let mut local = entries(vec![("stale", PrefValue::string("old"))]);
    apply(&mut local, snapshot.files.get("f").unwrap(), false);
    assert_eq!(local.get("keep").unwrap(), &PrefValue::string("v"));
    assert!(!local.contains_key("stale"));
}

#[test]
fn merge_mode_keeps_local_only_keys_and_overrides_same_name_keys() {
    let incoming = PrefsFileSnapshot {
        entries: entries(vec![("shared", PrefValue::string("new"))]),
    };
    let mut local = entries(vec![
        ("shared", PrefValue::string("old")),
        ("localOnly", PrefValue::string("mine")),
    ]);
    apply(&mut local, &incoming, true);
    assert_eq!(local.get("shared").unwrap(), &PrefValue::string("new"));
    assert_eq!(local.get("localOnly").unwrap(), &PrefValue::string("mine"));
}

#[test]
fn prefs_file_map_matches_design_module_boundaries() {
    assert_eq!(PREFERENCES, ["sleepy_prefs", "custom_themes"]);
    assert_eq!(
        WIDGETS,
        [
            "widget_bindings",
            "widget_scroll_prefs",
            "widget_compact_window_prefs",
            "widget_today_nav",
            "widget_today_appearance",
            "widget_wide_grid"
        ]
    );
    assert!(PERSISTED_STATE.is_empty());
    let all: Vec<&str> = PREFERENCES.iter().chain(WIDGETS.iter()).copied().collect();
    assert!(!all.contains(&"debug_import"));
}

#[test]
fn encode_defaults_true_emits_every_envelope_field() {
    let snapshot = PrefsSnapshot {
        files: IndexMap::from([(
            "sleepy_prefs".to_string(),
            PrefsFileSnapshot {
                entries: entries(vec![("dark", PrefValue::bool(true))]),
            },
        )]),
    };
    let text = encode(&snapshot);
    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
    let dark = &v["files"]["sleepy_prefs"]["entries"]["dark"];
    assert_eq!(dark["type"], "BOOL");
    assert_eq!(dark["bool"], true);
    // 默认值字段也输出 (encodeDefaults=true), 不是 omit
    assert_eq!(dark["number"], 0);
    assert_eq!(dark["float"], 0.0);
    assert_eq!(dark["string"], "");
    assert_eq!(dark["stringSet"], serde_json::json!([]));
}

#[test]
fn six_type_envelope_type_tags_match_android_literals() {
    for (value, tag) in [
        (PrefValue::bool(false), "BOOL"),
        (PrefValue::int(1), "INT"),
        (PrefValue::long(1), "LONG"),
        (PrefValue::float(1.0), "FLOAT"),
        (PrefValue::string("x"), "STRING"),
        (PrefValue::string_set(vec!["x"]), "STRING_SET"),
    ] {
        let snap = PrefsSnapshot {
            files: IndexMap::from([(
                "f".to_string(),
                PrefsFileSnapshot {
                    entries: entries(vec![("k", value)]),
                },
            )]),
        };
        let v: serde_json::Value = serde_json::from_str(&encode(&snap)).unwrap();
        assert_eq!(v["files"]["f"]["entries"]["k"]["type"], tag);
    }
}

#[test]
fn unknown_fields_are_tolerated_and_missing_fields_default() {
    let text = r#"{"files":{"sleepy_prefs":{"entries":{
        "weekCount":{"type":"INT","number":7,"futureField":123},
        "lang":{"type":"STRING","string":"zh-CN"}
    },"futureFileField":true}},"futureTop":1}"#;
    let snap = decode(text).unwrap();
    let file = snap.files.get("sleepy_prefs").unwrap();
    let week = file.entries.get("weekCount").unwrap();
    assert_eq!(week.kind, PrefType::INT);
    assert_eq!(week.number, 7);
    assert!(!week.bool);
    assert_eq!(week.float, 0.0);
    assert_eq!(week.string, "");
    assert!(week.string_set.is_empty());
    let lang = file.entries.get("lang").unwrap();
    assert_eq!(lang.kind, PrefType::STRING);
    assert_eq!(lang.string, "zh-CN");
    assert_eq!(lang.number, 0);
}

#[test]
fn collect_sorts_string_sets_lexicographically() {
    let src = entries(vec![(
        "quickKeys",
        PrefValue::string_set(vec!["b", "c", "a"]),
    )]);
    let snap = collect(src);
    assert_eq!(
        snap.entries.get("quickKeys").unwrap().string_set,
        vec!["a", "b", "c"]
    );
}

#[test]
fn apply_int_truncates_number_like_kotlin_to_int() {
    // 4294967299L.toInt() == 3 (低 32 位截断)
    let incoming = PrefsFileSnapshot {
        entries: entries(vec![(
            "n",
            PrefValue {
                kind: PrefType::INT,
                number: 4_294_967_299,
                ..PrefValue::int(0)
            },
        )]),
    };
    let mut local = IndexMap::new();
    apply(&mut local, &incoming, true);
    let stored = local.get("n").unwrap();
    assert_eq!(stored.kind, PrefType::INT);
    assert_eq!(stored.number, 3);
}

#[test]
fn index_map_preserves_file_and_entry_order() {
    let text = r#"{"files":{"b_file":{"entries":{"z":{"type":"INT","number":1},"a":{"type":"INT","number":2}}},"a_file":{"entries":{}}}}"#;
    let snap = decode(text).unwrap();
    let file_names: Vec<&String> = snap.files.keys().collect();
    assert_eq!(file_names, ["b_file", "a_file"]);
    let entry_names: Vec<&String> = snap.files.get("b_file").unwrap().entries.keys().collect();
    assert_eq!(entry_names, ["z", "a"]);
    // 往返保序: encode 输出文本中键出现顺序与输入一致
    // (serde_json::Value 默认按键排序, 故直接对输出文本查位置)
    let text = encode(&snap);
    assert!(text.find("\"b_file\"").unwrap() < text.find("\"a_file\"").unwrap());
    assert!(text.find("\"z\"").unwrap() < text.find("\"a\"").unwrap());
}

#[test]
fn backup_interop_full_snapshot_decode_encode_roundtrip() {
    // 六类型全组合快照, 锁字段名与默认值输出, decode→encode→decode 全等
    let snap = PrefsSnapshot {
        files: IndexMap::from([
            (
                "sleepy_prefs".to_string(),
                PrefsFileSnapshot {
                    entries: entries(vec![
                        ("dark_mode", PrefValue::bool(true)),
                        ("undo_depth", PrefValue::int(5)),
                        ("current_selected_table_id", PrefValue::long(-1)),
                        ("grid_scale", PrefValue::float(1.0)),
                        ("display_mode", PrefValue::string("time")),
                        ("visible_set", PrefValue::string_set(vec!["a", "b"])),
                    ]),
                },
            ),
            ("custom_themes".to_string(), PrefsFileSnapshot::default()),
        ]),
    };
    let text = encode(&snap);
    assert!(text.contains("\"stringSet\""));
    let decoded = decode(&text).unwrap();
    assert_eq!(decoded, snap);
    assert_eq!(encode(&decoded), text);
}
