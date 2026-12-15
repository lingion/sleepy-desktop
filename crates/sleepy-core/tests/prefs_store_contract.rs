//! 契约锁: PrefsStore/JsonFilePrefs/AppPrefs 存储层 (core-2)。
//! 折算来源: AppPrefsIsolationTest (Robolectric Context → 存储层等价断言),
//! UiStylePreferenceTest (同), TomorrowReminderPrefsTest (常量+默认值读取),
//! CourseColorPersistedHueTest 第 4 组 (键字面量, 已在 keys 契约锁)。
//! 另锁: 六缓存写后语义 + clear 测试钩子, changeBus replay=1 / 容量 16 DROP_OLDEST,
//! 停写键只读迁移, INT/量程/clamp 语义, 备份互通零转换。

use chrono::NaiveDate;
use sleepy_core::prefs::codec::{self, PrefsFileSnapshot};
use sleepy_core::prefs::holiday::{HolidayRange, HolidayTransferEntry};
use sleepy_core::prefs::keys::*;
use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs, PrefsStore, UiStyle};
use std::collections::BTreeSet;

fn fresh() -> AppPrefs<JsonFilePrefs> {
    AppPrefs::new(JsonFilePrefs::in_memory())
}

fn date(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
}

// ───────── SharedPreferences 类型化读取语义 ─────────

#[test]
fn typed_getters_return_default_on_missing_key() {
    let store = JsonFilePrefs::in_memory();
    // 缺失 → 默认 (SharedPreferencesImpl 默认值只在键缺失时生效)
    assert_eq!(store.get_bool("absent", true), true);
    assert_eq!(store.get_int("absent", 42), 42);
    assert_eq!(store.get_long("absent", -1), -1);
    assert_eq!(store.get_float("absent", 1.5), 1.5);
    assert_eq!(store.get_string("absent", "d"), "d");
    assert_eq!(
        store.get_string_set("absent", &["x"]),
        vec!["x".to_string()]
    );
    // getString(key, null) 缺失 → None
    assert_eq!(store.get_string_opt("absent"), None);
}

#[test]
fn bool_lenient_wrong_type_returns_none_without_panic() {
    // 安全 cast (as? Boolean) 类型不符 → None, 不抛
    let mut store = JsonFilePrefs::in_memory();
    store.put_string("k", "text");
    assert_eq!(store.get_bool_lenient("k"), None);
    assert_eq!(store.get_bool_lenient("absent"), None);
}

fn panic_message(payload: Box<dyn std::any::Any + Send>) -> String {
    if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else if let Some(s) = payload.downcast_ref::<&str>() {
        s.to_string()
    } else {
        String::new()
    }
}

#[test]
fn string_class_cast_message_names_actual_and_expected_type() {
    let mut store = JsonFilePrefs::in_memory();
    store.put_int("k", 7);
    let err = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| store.get_string("k", "d")))
        .expect_err("wrong-type string read must panic");
    let msg = panic_message(err);
    assert!(
        msg.contains("ClassCastException"),
        "消息缺 ClassCastException: {msg}"
    );
    assert!(msg.contains("INT"), "消息缺实际类型 INT: {msg}");
    assert!(msg.contains("STRING"), "消息缺期望类型 STRING: {msg}");
}

#[test]
fn int_class_cast_message_names_actual_and_expected_type() {
    let mut store = JsonFilePrefs::in_memory();
    store.put_string("k", "text");
    let err = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| store.get_int("k", 9)))
        .expect_err("wrong-type int read must panic");
    let msg = panic_message(err);
    assert!(
        msg.contains("ClassCastException"),
        "消息缺 ClassCastException: {msg}"
    );
    assert!(msg.contains("STRING"), "消息缺实际类型 STRING: {msg}");
    assert!(msg.contains("INT"), "消息缺期望类型 INT: {msg}");
}

// 类型不符 → panic(ClassCastException): SharedPreferencesImpl 带默认值的 typed getter
// 对存量类型不符值同样抛, 默认值不得吞类型损坏 (core-2b 控制器裁决)

#[test]
#[should_panic(expected = "ClassCastException")]
fn get_bool_wrong_type_panics_like_class_cast() {
    let mut store = JsonFilePrefs::in_memory();
    store.put_string("k", "text");
    let _ = store.get_bool("k", false);
}

#[test]
#[should_panic(expected = "ClassCastException")]
fn get_int_wrong_type_panics_like_class_cast() {
    let mut store = JsonFilePrefs::in_memory();
    store.put_string("k", "text");
    let _ = store.get_int("k", 9);
}

#[test]
#[should_panic(expected = "ClassCastException")]
fn get_long_wrong_type_panics_like_class_cast() {
    let mut store = JsonFilePrefs::in_memory();
    store.put_bool("k", true);
    let _ = store.get_long("k", -1);
}

#[test]
#[should_panic(expected = "ClassCastException")]
fn get_float_wrong_type_panics_like_class_cast() {
    let mut store = JsonFilePrefs::in_memory();
    store.put_int("k", 7);
    let _ = store.get_float("k", 1.0);
}

#[test]
#[should_panic(expected = "ClassCastException")]
fn get_string_wrong_type_panics_like_class_cast() {
    let mut store = JsonFilePrefs::in_memory();
    store.put_int("k", 7);
    let _ = store.get_string("k", "d");
}

#[test]
#[should_panic(expected = "ClassCastException")]
fn get_string_set_wrong_type_panics_like_class_cast() {
    let mut store = JsonFilePrefs::in_memory();
    store.put_string("k", "text");
    let _ = store.get_string_set("k", &["x"]);
}

#[test]
fn dark_mode_legacy_read_stays_lenient_as_safe_cast() {
    // 基线 :191 是 all[KEY_DARK] as? Boolean — 全文件唯一宽松读取点:
    // 类型不符 → null → 落到三态路径, 不抛 (含缺陷保留, 不得顺手改严格)
    let mut p = fresh();
    p.store_mut().put_string(KEY_DARK, "corrupt");
    assert!(p.is_dark_mode(true));
    assert!(!p.is_dark_mode(false));
}

#[test]
fn json_file_persist_roundtrip_and_backup_zero_conversion() {
    let dir = std::env::temp_dir().join(format!("sleepy-prefs-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("sleepy_prefs.json");
    let mut store = JsonFilePrefs::open(&path).unwrap();
    store.put_bool(KEY_DARK, true);
    store.put_int(KEY_UNDO_DEPTH, 5);
    store.put_long(KEY_CURRENT_TABLE_ID, 1_727_000_000_000);
    store.put_float(KEY_GRID_SCALE, 1.25);
    store.put_string(KEY_DISPLAY_MODE, "time");
    store.put_string_set("quick_keys", &["b", "a"]);
    store.persist().unwrap();

    // 重开文件 → 值全等
    let reopened = JsonFilePrefs::open(&path).unwrap();
    assert_eq!(reopened.all(), store.all());

    // 备份零转换: 文件内容即 PrefsFileSnapshot (同构), 导出时刻 STRING_SET 排序 (collect 语义)
    let text = std::fs::read_to_string(&path).unwrap();
    let snapshot: PrefsFileSnapshot = serde_json::from_str(&text).unwrap();
    assert_eq!(snapshot.entries, reopened.all());
    let exported = codec::collect(reopened.all());
    assert_eq!(
        exported.entries.get("quick_keys").unwrap().string_set,
        vec!["a", "b"]
    );

    // apply merge=false 全量替换后与导出快照一致
    let mut dst = JsonFilePrefs::in_memory();
    dst.put_string("stale", "old");
    codec::apply(&mut dst.entries_mut(), &exported, false);
    assert!(!dst.contains("stale"));
    assert_eq!(dst.all(), exported.entries);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn json_file_missing_file_opens_empty_and_unknown_fields_tolerated() {
    let dir = std::env::temp_dir().join(format!("sleepy-prefs-missing-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("absent.json");
    let store = JsonFilePrefs::open(&path).unwrap();
    assert!(store.all().is_empty());
    // 手写含未知字段的文件 → 容忍
    std::fs::write(
        &path,
        r#"{"entries":{"dark_mode":{"type":"BOOL","bool":true,"future":1}},"futureTop":true}"#,
    )
    .unwrap();
    let loaded = JsonFilePrefs::open(&path).unwrap();
    assert_eq!(loaded.get_bool(KEY_DARK, false), true);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn json_file_corrupt_document_opens_empty_like_shared_preferences() {
    // 安卓 SharedPreferences 文件损坏时系统回空继续可用, open 不得 Err
    let dir = std::env::temp_dir().join(format!("sleepy-prefs-corrupt-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("sleepy_prefs.json");
    std::fs::write(&path, "{ this is not valid json ]").unwrap();
    let store = JsonFilePrefs::open(&path).unwrap();
    assert!(store.all().is_empty());
    assert_eq!(store.get_bool(KEY_DARK, true), true);
    assert_eq!(store.get_string(KEY_DISPLAY_MODE, "time"), "time");
    // 结构合法但 entries 类型损坏同样回空
    std::fs::write(&path, r#"{"entries": 42}"#).unwrap();
    let store2 = JsonFilePrefs::open(&path).unwrap();
    assert!(store2.all().is_empty());
    std::fs::remove_dir_all(&dir).ok();
}

// ───────── 跨文件隔离 (AppPrefsIsolationTest 折算) ─────────

#[test]
fn course_and_widget_color_settings_use_independent_persisted_keys() {
    let mut p = fresh();
    p.store_mut().put_bool("course_colorless", true);
    p.store_mut().put_bool("widget_colorless", false);
    assert!(p.is_course_colorless());
    assert!(!p.is_widget_colorless());
    p.set_widget_colorless(true);
    p.set_course_colorless(false);
    assert!(p.store().get_bool("widget_colorless", false));
    assert!(!p.store().get_bool("course_colorless", true));
}

#[test]
fn conflict_layer_preference_keeps_its_persisted_key() {
    assert_eq!(KEY_CONFLICT_DEFAULT_TOP, "conflict_default_top");
}

#[test]
fn grid_options_default_off_and_use_their_own_persisted_values() {
    let mut p = fresh();
    assert!(!p.is_grid_pinch_zoom());
    assert!(!p.is_grid_show_separators());
    assert!(!p.is_grid_long_break_spacing());
    p.store_mut().put_float("grid_row_scale", 1.25);
    p.set_grid_pinch_zoom(true);
    assert!(p.store().get_bool("grid_pinch_zoom", false));
    assert_eq!(p.get_grid_row_scale(), 1.25);
    assert!(p.is_grid_pinch_zoom());
    p.set_grid_show_separators(true);
    assert!(p.store().get_bool("grid_show_separators", false));
    assert!(p.is_grid_show_separators());
    assert!(!p.is_grid_long_break_spacing());
    p.set_grid_long_break_spacing(true);
    p.set_grid_show_separators(false);
    assert!(p.store().get_bool("grid_long_break_spacing", false));
    assert!(p.is_grid_long_break_spacing());
    assert!(!p.is_grid_show_separators());
}

#[test]
fn separate_files_do_not_leak_keys_across_modules() {
    let mut main = JsonFilePrefs::in_memory();
    let mut themes = JsonFilePrefs::in_memory();
    main.put_bool(KEY_DARK, true);
    themes.put_string("my_theme", "{}");
    assert!(!themes.contains(KEY_DARK));
    assert!(!main.contains("my_theme"));
    // merge=false 清空也只清本文件
    codec::apply(
        &mut themes.entries_mut(),
        &PrefsFileSnapshot::default(),
        false,
    );
    assert!(themes.all().is_empty());
    assert!(main.contains(KEY_DARK));
}

// ───────── UiStylePreferenceTest 折算 (5 条) ─────────

#[test]
fn first_install_is_classic_without_mutating_preferences_on_read() {
    let p = fresh();
    assert_eq!(p.get_ui_style(), UiStyle::Classic);
    assert!(!p.store().contains(KEY_UI_STYLE));
}

#[test]
fn old_dock_selection_is_inherited_without_changing_dock_shape() {
    let mut p = fresh();
    p.store_mut().put_string(KEY_DOCK_THEME, "liquid_glass");
    p.store_mut().put_bool(KEY_NAV_DOCK, false);
    assert_eq!(p.get_ui_style(), UiStyle::LiquidGlass);
    assert!(!p.is_nav_dock());
}

#[test]
fn new_key_wins_over_old_and_does_not_overwrite_color_theme() {
    let mut p = fresh();
    p.store_mut().put_string(KEY_DOCK_THEME, "liquid_glass");
    p.store_mut().put_string(KEY_THEME_MODE, "dark");
    p.set_ui_style(UiStyle::Classic);
    assert_eq!(p.get_ui_style(), UiStyle::Classic);
    assert_eq!(p.store().get_string(KEY_THEME_MODE, ""), "dark");
    assert_eq!(p.store().get_string(KEY_DOCK_THEME, ""), "liquid_glass");
}

#[test]
fn invalid_new_value_falls_back_without_resurrecting_old_glass() {
    let mut p = fresh();
    p.store_mut().put_string(KEY_DOCK_THEME, "liquid_glass");
    p.store_mut().put_string(KEY_UI_STYLE, "broken");
    assert_eq!(p.get_ui_style(), UiStyle::Classic);
}

#[test]
#[should_panic(expected = "ClassCastException")]
fn ui_style_wrong_type_value_panics_like_class_cast() {
    // 基线语义: prefs.getString(key, null) 对类型不符的存量值抛 ClassCastException,
    // 不是静默降级 Classic (备份导入/手改 JSON 可造出此损坏)
    let mut p = fresh();
    p.store_mut().put_bool(KEY_UI_STYLE, true);
    let _ = p.get_ui_style();
}

#[test]
#[should_panic(expected = "ClassCastException")]
fn dock_theme_wrong_type_value_panics_like_class_cast() {
    // 无新键时走 legacy dock_theme 读取路径, 同样崩溃语义
    let mut p = fresh();
    p.store_mut().put_int(KEY_DOCK_THEME, 3);
    let _ = p.get_ui_style();
}

#[test]
fn legacy_accessors_use_the_new_single_source() {
    let mut p = fresh();
    p.set_dock_theme(DOCK_THEME_LIQUID_GLASS);
    assert_eq!(p.store().get_string(KEY_UI_STYLE, ""), "liquid_glass");
    assert_eq!(p.get_ui_style(), UiStyle::LiquidGlass);
    assert_eq!(p.get_dock_theme(), "liquid_glass");
    // 停写: set_dock_theme 不落 dock_theme 键
    assert!(!p.store().contains(KEY_DOCK_THEME));
    p.set_ui_style(UiStyle::Classic);
    assert_eq!(p.get_dock_theme(), "classic");
}

// ───────── TomorrowReminderPrefsTest 折算 (存储层默认值) ─────────

#[test]
fn tomorrow_reminder_defaults_are_opt_in_at_ten_pm() {
    let p = fresh();
    assert!(p.is_today_reminder_enabled());
    assert!(!p.is_tomorrow_reminder_enabled());
    assert_eq!(p.get_tomorrow_reminder_time(), "22:00");
    assert_eq!(p.get_daily_reminder_time(), "07:00");
    assert!(p.is_daily_reminder_enabled());
    assert!(!p.is_reminder_enabled());
}

// ───────── 停写键只读迁移语义 ─────────

#[test]
fn conflict_insets_migrate_once_from_stopped_shared_key() {
    let mut p = fresh();
    p.store_mut().put_float(KEY_CONFLICT_TOP_INSET, 12.0);
    assert_eq!(p.get_conflict_stack_inset(), 12.0);
    assert_eq!(p.get_conflict_rail_inset(), 12.0);
    // 首读迁移落盘两新键, 旧键停写保留原值
    assert!(p.store().contains(KEY_CONFLICT_STACK_INSET));
    assert!(p.store().contains(KEY_CONFLICT_RAIL_INSET));
    assert_eq!(p.store().get_float(KEY_CONFLICT_TOP_INSET, 0.0), 12.0);
    // 再改旧键不再影响已迁移的新键
    p.store_mut().put_float(KEY_CONFLICT_TOP_INSET, 19.0);
    assert_eq!(p.get_conflict_stack_inset(), 12.0);
    // 两新键独立配置不共享
    p.set_conflict_stack_inset(9.0);
    assert_eq!(p.get_conflict_rail_inset(), 12.0);
}

#[test]
fn conflict_insets_default_when_no_legacy_value() {
    let mut p = fresh();
    assert_eq!(p.get_conflict_stack_inset(), 7.0);
    assert_eq!(p.get_conflict_rail_inset(), 7.0);
    assert_eq!(p.get_conflict_fold_size(), 16.0);
}

// ───────── 主题/形态派生读取 ─────────

#[test]
fn dark_mode_legacy_boolean_wins_when_theme_mode_absent() {
    let mut p = fresh();
    p.store_mut().put_bool(KEY_DARK, true);
    assert!(p.is_dark_mode(false));
    // 写了新三态后旧 boolean 失效
    p.set_theme_mode(THEME_MODE_LIGHT);
    assert!(!p.is_dark_mode(true));
    p.set_theme_mode(THEME_MODE_SYSTEM);
    assert!(p.is_dark_mode(true));
    assert!(!p.is_dark_mode(false));
    assert_eq!(fresh().get_theme_mode(), "system");
}

#[test]
fn before_class_mode_derives_from_legacy_fluid_flag() {
    let mut p = fresh();
    assert_eq!(p.get_before_class_mode(), "banner");
    p.store_mut().put_bool(KEY_BEFORE_CLASS_FLUID, true);
    assert_eq!(p.get_before_class_mode(), "fluid");
    // 显式 mode 优先于 legacy
    p.set_before_class_mode(BEFORE_CLASS_MODE_BANNER);
    assert_eq!(p.get_before_class_mode(), "banner");
}

#[test]
fn period_header_layout_maps_old_values_on_read() {
    let mut p = fresh();
    assert_eq!(p.get_period_header_layout(), "legacy");
    for old in ["three_line", "vertical"] {
        p.store_mut().put_string(KEY_PERIOD_HEADER_LAYOUT, old);
        assert_eq!(p.get_period_header_layout(), "three_line");
    }
    p.store_mut()
        .put_string(KEY_PERIOD_HEADER_LAYOUT, "horizontal");
    assert_eq!(p.get_period_header_layout(), "legacy");
}

#[test]
fn scale_getters_and_setters_clamp_like_android() {
    let mut p = fresh();
    p.store_mut().put_float(KEY_GRID_SCALE, 9.0);
    assert_eq!(p.get_grid_scale(), 1.3);
    p.set_week_scale(0.1);
    assert_eq!(p.store().get_float(KEY_WEEK_SCALE, 0.0), 0.7);
    p.set_grid_corner_ratio(5.0);
    assert_eq!(p.get_grid_corner_ratio(), 2.0);
    p.set_period_header_hanging(-3.0);
    assert_eq!(p.get_period_header_hanging(), -1.0);
    p.set_calendar_first_alarm_minutes(2000);
    assert_eq!(p.get_calendar_first_alarm_minutes(), 999);
    p.set_calendar_reminder_minutes(None);
    assert_eq!(p.store().get_int(KEY_CALENDAR_REMINDER_MINUTES, 0), -1);
    assert_eq!(p.get_calendar_reminder_minutes(), None);
    p.set_calendar_reminder_minutes(Some(15));
    assert_eq!(p.get_calendar_reminder_minutes(), Some(15));
}

#[test]
fn current_table_id_positive_only_and_clear() {
    let mut p = fresh();
    assert_eq!(p.get_current_table_id(), None);
    p.set_current_table_id(42);
    assert_eq!(p.get_current_table_id(), Some(42));
    p.clear_current_table_id();
    assert_eq!(p.get_current_table_id(), None);
    assert!(!p.store().contains(KEY_CURRENT_TABLE_ID));
}

// ───────── 六内存缓存: 写后语义 + clear 测试钩子 ─────────

#[test]
fn visible_days_cache_and_sorted_write() {
    let mut p = fresh();
    assert_eq!(p.get_visible_days(), BTreeSet::from([1, 2, 3, 4, 5, 6, 7]));
    p.set_visible_days(&BTreeSet::from([7, 1, 3]));
    assert_eq!(p.store().get_string(KEY_VISIBLE_DAYS, ""), "1,3,7");
    assert_eq!(p.get_visible_days(), BTreeSet::from([1, 3, 7]));
    // clear 钩子后重读盘 (外部改盘可见)
    p.store_mut().put_string(KEY_VISIBLE_DAYS, "2,4");
    p.clear_memory_caches_for_testing();
    assert_eq!(p.get_visible_days(), BTreeSet::from([2, 4]));
}

#[test]
fn grid_sub_info_and_holiday_style_cache_write_updates() {
    let mut p = fresh();
    assert_eq!(p.get_grid_sub_info(), "room");
    p.set_grid_sub_info("teacher");
    assert_eq!(p.get_grid_sub_info(), "teacher");
    assert_eq!(p.get_holiday_style(), "grey");
    p.set_holiday_style("strikethrough");
    assert_eq!(p.get_holiday_style(), "strikethrough");
    // clear 钩子失效后从盘重读
    p.store_mut().put_string(KEY_GRID_SUB_INFO, "none");
    p.store_mut().put_string(KEY_HOLIDAY_STYLE, "grey");
    p.clear_memory_caches_for_testing();
    assert_eq!(p.get_grid_sub_info(), "none");
    assert_eq!(p.get_holiday_style(), "grey");
}

#[test]
fn holiday_ranges_cache_roundtrip_and_clear() {
    let mut p = fresh();
    assert!(p.get_holiday_ranges().is_empty());
    let ranges = vec![HolidayRange {
        id: "ab12cd34".into(),
        name: "国庆".into(),
        start_date: date("2026-10-01"),
        end_date: date("2026-10-07"),
        kind: "public_holiday".into(),
        source_key: None,
    }];
    p.set_holiday_ranges(ranges.clone());
    assert_eq!(p.get_holiday_ranges(), ranges);
    p.clear_memory_caches_for_testing();
    assert_eq!(p.get_holiday_ranges(), ranges);
}

#[test]
fn holiday_transfers_cache_is_per_table_and_exclusive() {
    let mut p = fresh();
    let t1 = HolidayTransferEntry {
        source_date: date("2026-10-01"),
        target_date: date("2026-09-27"),
        segment_id: "seg1".into(),
    };
    p.set_holiday_transfers(1, vec![t1.clone()]);
    assert_eq!(p.get_holiday_transfers(1), vec![t1.clone()]);
    assert!(p.get_holiday_transfers(2).is_empty());
    // 互斥: 同 target 或同 source 的既有条目被替换
    let t2 = HolidayTransferEntry {
        source_date: date("2026-10-02"),
        target_date: date("2026-09-27"),
        segment_id: "seg1".into(),
    };
    p.update_holiday_transfer(1, t2.source_date, Some(t2.target_date), "seg1");
    assert_eq!(p.get_holiday_transfers(1), vec![t2.clone()]);
    // null target → 清除该放假日
    p.update_holiday_transfer(1, t2.source_date, None, "seg1");
    assert!(p.get_holiday_transfers(1).is_empty());
    // 删表清键 + clear 钩子清缓存
    p.set_holiday_transfers(1, vec![t1]);
    p.clear_holiday_transfers(1);
    assert!(!p.store().contains("holiday_transfer_1"));
    assert!(p.get_holiday_transfers(1).is_empty());
}

#[test]
fn recent_jw_schools_merge_dedupe_truncate_and_cache_clear() {
    let mut p = fresh();
    assert!(p.get_recent_jw_school_keys().is_empty());
    p.record_recent_jw_school("school-a");
    p.record_recent_jw_school("school-b");
    p.record_recent_jw_school("school-c");
    p.record_recent_jw_school("school-d");
    assert_eq!(
        p.get_recent_jw_school_keys(),
        vec!["school-d", "school-c", "school-b"]
    );
    // 重复 key 提到最前不重复
    p.record_recent_jw_school("school-b");
    assert_eq!(
        p.get_recent_jw_school_keys(),
        vec!["school-b", "school-d", "school-c"]
    );
    // 空 key 不写盘不打乱
    p.record_recent_jw_school("  ");
    assert_eq!(
        p.get_recent_jw_school_keys(),
        vec!["school-b", "school-d", "school-c"]
    );
    // clear 钩子后重读盘 + sanitize 坏数据
    p.store_mut().put_string(
        KEY_RECENT_JW_SCHOOLS,
        "[\"x\",\"x\",\"\",\"y\",\"z\",\"w\"]",
    );
    p.clear_memory_caches_for_testing();
    assert_eq!(p.get_recent_jw_school_keys(), vec!["x", "y", "z"]);
}

#[test]
fn conflict_default_top_memory_truth_source_and_prime() {
    let mut p = fresh();
    assert!(p.get_conflict_default_top().is_empty());
    p.put_conflict_default_top("1:1:2", Some(9));
    assert_eq!(p.get_conflict_default_top().get("1:1:2"), Some(&9));
    assert_eq!(
        p.store().get_string(KEY_CONFLICT_DEFAULT_TOP, ""),
        "{\"1:1:2\":9}"
    );
    p.put_conflict_default_top("1:1:2", None);
    assert!(p.get_conflict_default_top().is_empty());
    // prime: 盘上有值而内存空 → 装载; 坏 JSON → 空
    let mut q = fresh();
    q.store_mut()
        .put_string(KEY_CONFLICT_DEFAULT_TOP, "{\"3:2:1\":7}");
    assert!(q.get_conflict_default_top().is_empty());
    q.prime_conflict_default_top();
    assert_eq!(q.get_conflict_default_top().get("3:2:1"), Some(&7));
    let mut r = fresh();
    r.store_mut()
        .put_string(KEY_CONFLICT_DEFAULT_TOP, "not json");
    r.prime_conflict_default_top();
    assert!(r.get_conflict_default_top().is_empty());
}

// ───────── changeBus: replay=1 + 容量 16 DROP_OLDEST ─────────

#[test]
fn change_bus_replays_last_key_to_new_subscriber() {
    let mut p = fresh();
    p.set_nav_dock(true);
    let sub = p.subscribe_changes();
    assert_eq!(sub.try_recv().as_deref(), Ok(KEY_NAV_DOCK));
    // 空总线新订阅者收不到历史
    let mut q = fresh();
    let sub2 = q.subscribe_changes();
    assert!(sub2.try_recv().is_err());
}

#[test]
fn change_bus_emits_only_for_android_emit_sites() {
    let mut p = fresh();
    let sub = p.subscribe_changes();
    // 安卓 setter 无 tryEmit 的键不广播
    p.set_dark(true);
    p.set_daily_reminder_enabled(false);
    assert!(sub.try_recv().is_err());
    // 有 tryEmit 的键广播
    p.set_start_view("today");
    assert_eq!(sub.try_recv().as_deref(), Ok(KEY_START_VIEW));
    // nearest_busy_day 子开关双发射: 子键 + 总开关键
    p.set_nearest_busy_day_today(false);
    assert_eq!(sub.try_recv().as_deref(), Ok(KEY_NEAREST_BUSY_DAY_TODAY));
    assert_eq!(sub.try_recv().as_deref(), Ok(KEY_NEAREST_BUSY_DAY));
    assert!(sub.try_recv().is_err());
}

#[test]
fn change_bus_buffer_16_drops_oldest() {
    let mut p = fresh();
    let sub = p.subscribe_changes();
    // 慢订阅者不消费: 先发 10 次 EVENING 再发 10 次 ROW_SCALE,
    // 容量 16 DROP_OLDEST → 只剩 EVENING 后 6 条 + ROW_SCALE 10 条, 顺序保持
    for i in 0..10 {
        p.set_grid_evening_start(&format!("18:{i:02}"));
    }
    for i in 0..10 {
        p.set_grid_row_scale(1.0 + i as f32 * 0.01);
    }
    let mut got = Vec::new();
    while let Ok(k) = sub.try_recv() {
        got.push(k);
    }
    assert_eq!(got.len(), 16);
    assert!(got[..6].iter().all(|k| k == KEY_GRID_EVENING_START));
    assert!(got[6..].iter().all(|k| k == KEY_GRID_ROW_SCALE));
}
