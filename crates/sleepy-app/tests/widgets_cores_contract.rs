//! WidgetScrollCore / WidgetCompactWindowCore / WidgetResizeCore / WidgetBindingCore /
//! WidgetConfigureCore + WidgetEditCore(b356e2349)契约测试。
//! 基线测试逐值: WidgetScrollCoreTest 4 / WidgetCompactWindowCoreTest 5 /
//! WidgetResizeCoreTest 8 / WidgetBindingCoreTest 14 / WidgetConfigureCoreTest 5。
//! 迁移语义(显式优先, 未设置才继承旧全局)与键名空间为顺序/值锁;
//! removePrefix 怪癖(外部纯数字键漏进 by-id 视图)为缺陷保留锁。

use sleepy_app::widgets::cores::{binding, compact_window, configure, edit, resize, scroll};

// ---- WidgetScrollCoreTest ----

#[test]
fn scroll_key_is_namespaced_per_widget_id() {
    assert_eq!(scroll::key(7), "scroll_7");
    assert_eq!(scroll::key(-1), "scroll_-1");
}

#[test]
fn scroll_read_write_delete_roundtrip() {
    let mut raw = std::collections::HashMap::new();
    assert_eq!(scroll::read(&raw, 1), None);
    scroll::write(&mut raw, 1, true);
    scroll::write(&mut raw, 2, false);
    assert_eq!(scroll::read(&raw, 1), Some(true));
    assert_eq!(scroll::read(&raw, 2), Some(false));
    scroll::delete(&mut raw, 1);
    assert_eq!(scroll::read(&raw, 1), None);
    assert_eq!(scroll::read(&raw, 2), Some(false));
}

#[test]
fn scroll_explicit_value_wins_over_legacy_global() {
    assert!(scroll::resolve(Some(true), false));
    assert!(!scroll::resolve(Some(false), true));
}

#[test]
fn scroll_unset_inherits_legacy_global_for_migration() {
    assert!(scroll::resolve(None, true));
    assert!(!scroll::resolve(None, false));
    assert_eq!(scroll::PREFS_NAME, "widget_scroll_prefs");
}

// ---- WidgetCompactWindowCoreTest ----

#[test]
fn compact_read_returns_none_until_explicitly_written() {
    let raw = std::collections::HashMap::new();
    assert_eq!(compact_window::read(&raw, 7), None);
    assert_eq!(compact_window::key(7), "compact_today_first_7");
}

#[test]
fn compact_write_then_read_round_trips_per_widget_id() {
    let mut raw = std::collections::HashMap::new();
    compact_window::write(&mut raw, 1, false);
    compact_window::write(&mut raw, 2, true);
    assert_eq!(compact_window::read(&raw, 1), Some(false));
    assert_eq!(compact_window::read(&raw, 2), Some(true));
    assert_eq!(compact_window::read(&raw, 3), None);
}

#[test]
fn compact_delete_clears_only_target_widget() {
    let mut raw = std::collections::HashMap::new();
    compact_window::write(&mut raw, 1, false);
    compact_window::write(&mut raw, 2, false);
    compact_window::delete(&mut raw, 1);
    assert_eq!(compact_window::read(&raw, 1), None);
    assert_eq!(compact_window::read(&raw, 2), Some(false));
    assert_eq!(compact_window::PREFS_NAME, "widget_compact_window_prefs");
}

#[test]
fn compact_resolve_prefers_explicit_and_falls_back_to_legacy_global() {
    assert!(compact_window::resolve(None, true));
    assert!(!compact_window::resolve(None, false));
    assert!(compact_window::resolve(Some(true), false));
    assert!(!compact_window::resolve(Some(false), true));
}

#[test]
fn compact_applies_to_only_two_small_week_receivers() {
    assert!(compact_window::applies_to(Some(
        "WeekListSmallWidgetReceiver"
    )));
    assert!(compact_window::applies_to(Some(
        "WeekViewSmallWidgetReceiver"
    )));
    assert!(!compact_window::applies_to(Some("WeekListWidgetReceiver")));
    assert!(!compact_window::applies_to(Some("WeekViewWidgetReceiver")));
    assert!(!compact_window::applies_to(Some(
        "TodaySmallWidgetReceiver"
    )));
    assert!(!compact_window::applies_to(Some(
        "WeekGridSmallWidgetProvider"
    )));
    assert!(!compact_window::applies_to(None));
}

// ---- WidgetResizeCoreTest(单测内独立 id, 避免并行用例互相干扰) ----

#[test]
fn resize_current_returns_zero_for_unknown_widget_id() {
    assert_eq!(resize::current(990_001), 0);
}

#[test]
fn resize_bump_increments_monotonically_per_widget() {
    let id = 990_002;
    resize::remove(id);
    let g1 = resize::bump(id);
    let g2 = resize::bump(id);
    assert!(g2 > g1);
    assert_eq!(resize::current(id), g2);
}

#[test]
fn resize_different_widget_ids_have_independent_generations() {
    let a = 990_003;
    let b = 990_004;
    resize::remove(a);
    resize::remove(b);
    let ga = resize::bump(a);
    resize::bump(b);
    resize::bump(b);
    assert_eq!(resize::current(a), ga);
}

#[test]
fn resize_is_stale_false_right_after_bump_with_same_snapshot() {
    let id = 990_005;
    resize::remove(id);
    let gen = resize::bump(id);
    assert!(!resize::is_stale(id, gen));
}

#[test]
fn resize_is_stale_true_after_newer_bump_supersedes_snapshot() {
    let id = 990_006;
    resize::remove(id);
    let gen = resize::bump(id);
    resize::bump(id);
    assert!(resize::is_stale(id, gen));
}

#[test]
fn resize_is_stale_for_unknown_id_and_gen_zero_is_not_stale() {
    assert!(!resize::is_stale(990_007, 0));
}

#[test]
fn resize_remove_clears_generation_so_reused_id_starts_fresh() {
    let id = 990_008;
    resize::remove(id);
    resize::bump(id);
    resize::bump(id);
    resize::remove(id);
    assert_eq!(resize::current(id), 0);
}

#[test]
fn resize_concurrent_bumps_never_lose_increments() {
    use std::sync::{Arc, Barrier};
    let id = 990_009;
    resize::remove(id);
    let threads = 8;
    let per_thread = 50;
    let barrier = Arc::new(Barrier::new(threads));
    let mut handles = Vec::new();
    for _ in 0..threads {
        let b = Arc::clone(&barrier);
        handles.push(std::thread::spawn(move || {
            b.wait();
            for _ in 0..per_thread {
                resize::bump(id);
            }
        }));
    }
    for h in handles {
        h.join().unwrap();
    }
    assert_eq!(resize::current(id), (threads * per_thread) as i64);
    resize::remove(id);
}

// ---- WidgetBindingCoreTest ----

#[test]
fn binding_prefs_name_and_key_shape_are_stable() {
    assert_eq!(binding::PREFS_NAME, "widget_bindings");
    assert_eq!(binding::KEY_PREFIX, "app_widget_");
    assert_eq!(binding::key(42), "app_widget_42");
}

#[test]
fn binding_read_write_delete_roundtrip_per_id() {
    let mut data = std::collections::HashMap::new();
    assert_eq!(binding::read(&data, 42), None);
    binding::write(&mut data, 42, 7);
    assert_eq!(binding::read(&data, 42), Some(7));
    binding::write(&mut data, 43, 8);
    assert_eq!(binding::read(&data, 42), Some(7));
    assert_eq!(binding::read(&data, 43), Some(8));
    binding::delete(&mut data, 42);
    assert_eq!(binding::read(&data, 42), None);
    assert_eq!(binding::read(&data, 43), Some(8));
}

#[test]
fn binding_parse_all_ignores_foreign_non_numeric_keys() {
    let raw: std::collections::HashMap<String, i64> = [
        ("app_widget_1".to_string(), 100),
        ("app_widget_2".to_string(), 200),
        ("other_key".to_string(), 999),
        ("app_widget_abc".to_string(), 1),
    ]
    .into_iter()
    .collect();
    let parsed = binding::parse_all(&raw);
    assert_eq!(parsed.len(), 2);
    assert_eq!(parsed.get(&1), Some(&100));
    assert_eq!(parsed.get(&2), Some(&200));
    assert!(binding::parse_all(&std::collections::HashMap::new()).is_empty());
}

#[test]
fn binding_parse_all_remove_prefix_quirk_lets_bare_numeric_keys_in() {
    // 缺陷保留: Kotlin removePrefix 对不带前缀的键原样返回, toIntOrNull 仍解析成功,
    // 故外部纯数字键(如 "42")会作为 widget id 42 漏进 by-id 视图。
    let raw: std::collections::HashMap<String, i64> = [("42".to_string(), 7)].into_iter().collect();
    let parsed = binding::parse_all(&raw);
    assert_eq!(parsed.get(&42), Some(&7));
}

#[test]
fn binding_parse_all_id_follows_kotlin_to_int_or_null_unicode_digits() {
    // W4: 基线 toIntOrNull = Integer.parseInt 逐 UTF-16 字符 Character.digit,
    // BMP Unicode Nd(含全角)接受; 增补平面代理半字拒绝; i32 溢出拒绝。
    let raw: std::collections::HashMap<String, i64> = [
        ("app_widget_\u{FF14}\u{FF12}".to_string(), 7), // 全角"４２" → 42
        ("app_widget_\u{1D7D8}".to_string(), 8),        // 数学粗体数字 0(增补平面) → 拒绝
        ("app_widget_2147483648".to_string(), 9),       // i32 溢出 → 拒绝
        ("app_widget_2147483647".to_string(), 10),      // i32 上界 → 接受
        ("app_widget_ 1".to_string(), 11),              // 不 trim → 拒绝
    ]
    .into_iter()
    .collect();
    let parsed = binding::parse_all(&raw);
    assert_eq!(parsed.get(&42), Some(&7), "全角数字 id 必须接受");
    assert_eq!(parsed.get(&i32::MAX), Some(&10), "i32 上界必须接受");
    assert_eq!(parsed.len(), 2, "增补平面/溢出/带空白 id 必须拒绝");
}

#[test]
fn binding_negative_id_and_sentinel_round_trip() {
    let mut data = std::collections::HashMap::new();
    binding::write(&mut data, -1, 5);
    assert_eq!(binding::key(-1), "app_widget_-1");
    assert_eq!(binding::read(&data, -1), Some(5));
    binding::write(&mut data, 42, 0);
    assert_eq!(binding::read(&data, 42), Some(0));
    let parsed = binding::parse_all(&data);
    assert_eq!(
        parsed.get(&42),
        Some(&0),
        "首添哨兵 0 必须挺过持久化-解析循环"
    );
}

#[test]
fn binding_rebind_overwrites_sentinel_and_ids_stay_independent() {
    let mut data = std::collections::HashMap::new();
    binding::write(&mut data, 42, 0);
    binding::write(&mut data, 43, 7);
    binding::write(&mut data, 42, 9);
    assert_eq!(binding::read(&data, 42), Some(9));
    assert_eq!(binding::read(&data, 43), Some(7));
}

// ---- WidgetConfigureCoreTest + WidgetEditCore.displayBinding ----

#[test]
fn configure_first_add_has_no_entry() {
    assert!(configure::is_first_add(None));
    assert_eq!(configure::FIRST_ADD_BINDING, 0);
}

#[test]
fn configure_sentinel_or_real_binding_means_editor() {
    assert!(!configure::is_first_add(Some(configure::FIRST_ADD_BINDING)));
    assert!(!configure::is_first_add(Some(7)));
}

#[test]
fn edit_display_binding_maps_sentinel_and_absent_to_none() {
    assert_eq!(
        edit::display_binding(Some(configure::FIRST_ADD_BINDING)),
        None
    );
    assert_eq!(edit::display_binding(None), None);
    assert_eq!(edit::display_binding(Some(7)), Some(7));
    assert_eq!(
        edit::display_binding(Some(-3)),
        None,
        "仅正值算显式绑定(takeIf > 0)"
    );
}
