//! TodayDateNavCore.kt(b356e2349)契约: 今日日期导航状态核心 + raw map 存储。
//! 每实例独立 (selected, anchor); anchor==today → 显示 selected(导航态);
//! anchor 过期/未来 → 显示今天(跨天回今天); 偏移钳 ±92 天。
//! 基线测试 TodayDateNavCoreTest 全用例 + TodayDateNavWiringTest 纯函数部分
//! (action 常量/navDelta/navRequestCode/中央钮目标; 源码守卫/XML 白名单归平台壳)。

use std::collections::BTreeMap;

use chrono::NaiveDate;
use sleepy_app::widgets::today_nav::{
    delete, key_anchor, key_sel, nav_delta, nav_request_code, parse_all, read,
    resolve_center_button_target, resolve_target_epoch_day, shift, target, write, Entry, NavStore,
    PrefValue, ACTION_NEXT_DAY, ACTION_PREV_DAY, ACTION_RESET_DAY, KEY_ANCHOR_PREFIX,
    KEY_SEL_PREFIX, MAX_ABS_OFFSET_DAYS, PREFS_NAME,
};

fn epoch_of(date: NaiveDate) -> i64 {
    (date - NaiveDate::from_ymd_opt(1970, 1, 1).unwrap()).num_days()
}

fn today_epoch() -> i64 {
    epoch_of(d(2026, 9, 9))
}

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

#[test]
fn prefs_name_and_key_prefixes_are_stable_contract() {
    assert_eq!(PREFS_NAME, "widget_today_nav");
    assert_eq!(KEY_SEL_PREFIX, "today_nav_sel_");
    assert_eq!(KEY_ANCHOR_PREFIX, "today_nav_anchor_");
    assert_eq!(key_sel(42), "today_nav_sel_42");
    assert_eq!(key_anchor(42), "today_nav_anchor_42");
}

#[test]
fn parse_all_keeps_only_own_widget_entries_ignoring_foreign_keys() {
    let mut raw = BTreeMap::new();
    raw.insert("today_nav_sel_1".into(), PrefValue::Long(100));
    raw.insert("today_nav_anchor_1".into(), PrefValue::Long(100));
    raw.insert("today_nav_sel_abc".into(), PrefValue::Long(7));
    raw.insert("app_widget_1".into(), PrefValue::Long(999));
    raw.insert("random".into(), PrefValue::Long(5));
    let parsed = parse_all(&raw);
    assert_eq!(parsed.len(), 1);
    let e = parsed.get(&1).unwrap();
    assert_eq!(e.selected_epoch_day, 100);
    assert_eq!(e.anchor_epoch_day, 100);
}

#[test]
fn parse_all_ignores_non_long_values_and_incomplete_pairs() {
    let mut raw = BTreeMap::new();
    raw.insert("today_nav_sel_1".into(), PrefValue::Int(100));
    raw.insert("today_nav_anchor_1".into(), PrefValue::Long(100));
    raw.insert("today_nav_sel_2".into(), PrefValue::Long(200));
    raw.insert("today_nav_sel_3".into(), PrefValue::String("x".into()));
    raw.insert("today_nav_anchor_3".into(), PrefValue::Long(300));
    let parsed = parse_all(&raw);
    assert!(parsed.is_empty(), "非 Long/缺对/类型不符全部忽略");
}

#[test]
fn parse_all_on_empty_map_returns_empty() {
    assert!(parse_all(&BTreeMap::new()).is_empty());
}

#[test]
fn parse_all_id_follows_kotlin_to_int_or_null_unicode_digits() {
    // W4: sel/anchor 双 key 的 id 解析 = toIntOrNull(Unicode Nd 含全角);
    // 增补平面代理半字拒绝; i32 溢出拒绝。
    let mut raw = BTreeMap::new();
    raw.insert(
        "today_nav_sel_\u{FF14}\u{FF12}".to_string(),
        PrefValue::Long(100),
    );
    raw.insert(
        "today_nav_anchor_\u{FF14}\u{FF12}".to_string(),
        PrefValue::Long(100),
    );
    raw.insert("today_nav_sel_\u{1D7D8}".to_string(), PrefValue::Long(7));
    raw.insert("today_nav_anchor_\u{1D7D8}".to_string(), PrefValue::Long(7));
    raw.insert("today_nav_sel_2147483648".to_string(), PrefValue::Long(8));
    raw.insert(
        "today_nav_anchor_2147483648".to_string(),
        PrefValue::Long(8),
    );
    let parsed = parse_all(&raw);
    assert_eq!(parsed.len(), 1, "仅全角 id 42 合法; 增补平面/溢出拒绝");
    assert_eq!(parsed.get(&42).unwrap().selected_epoch_day, 100);
}

#[test]
fn resolve_target_returns_today_when_nothing_stored() {
    assert_eq!(resolve_target_epoch_day(None, today_epoch()), today_epoch());
}

#[test]
fn resolve_target_returns_selected_date_while_anchor_is_current_day() {
    let e = Entry {
        selected_epoch_day: today_epoch() + 1,
        anchor_epoch_day: today_epoch(),
    };
    assert_eq!(
        resolve_target_epoch_day(Some(&e), today_epoch()),
        today_epoch() + 1
    );
}

#[test]
fn resolve_target_falls_back_to_today_after_crossing_midnight() {
    let stale = Entry {
        selected_epoch_day: epoch_of(d(2026, 9, 10)),
        anchor_epoch_day: epoch_of(d(2026, 9, 8)),
    };
    assert_eq!(
        resolve_target_epoch_day(Some(&stale), today_epoch()),
        today_epoch()
    );
}

#[test]
fn resolve_target_is_defensive_against_future_anchor() {
    let future = Entry {
        selected_epoch_day: today_epoch(),
        anchor_epoch_day: today_epoch() + 5,
    };
    assert_eq!(
        resolve_target_epoch_day(Some(&future), today_epoch()),
        today_epoch()
    );
}

#[test]
fn shift_with_no_state_starts_from_today() {
    let e = shift(None, today_epoch(), 1);
    assert_eq!(e.selected_epoch_day, today_epoch() + 1);
    assert_eq!(e.anchor_epoch_day, today_epoch());
}

#[test]
fn shift_chains_across_calls_to_accumulate_offset() {
    let e1 = shift(None, today_epoch(), 1);
    let e2 = shift(Some(&e1), today_epoch(), 1);
    assert_eq!(e2.selected_epoch_day, today_epoch() + 2);
}

#[test]
fn shift_backwards_from_today_goes_to_previous_day() {
    let e = shift(None, today_epoch(), -1);
    assert_eq!(e.selected_epoch_day, today_epoch() - 1);
}

#[test]
fn shift_rebases_on_today_when_previous_entry_is_stale() {
    let stale = Entry {
        selected_epoch_day: epoch_of(d(2026, 9, 8)) + 3,
        anchor_epoch_day: epoch_of(d(2026, 9, 8)),
    };
    let e = shift(Some(&stale), today_epoch(), 1);
    assert_eq!(e.selected_epoch_day, today_epoch() + 1);
}

#[test]
fn shift_clamps_at_max_forward_offset() {
    let mut e: Option<Entry> = None;
    for _ in 0..200 {
        e = Some(shift(e.as_ref(), today_epoch(), 1));
    }
    assert_eq!(
        e.unwrap().selected_epoch_day,
        today_epoch() + MAX_ABS_OFFSET_DAYS
    );
}

#[test]
fn shift_clamps_at_max_backward_offset() {
    let mut e: Option<Entry> = None;
    for _ in 0..200 {
        e = Some(shift(e.as_ref(), today_epoch(), -1));
    }
    assert_eq!(
        e.unwrap().selected_epoch_day,
        today_epoch() - MAX_ABS_OFFSET_DAYS
    );
}

#[test]
fn shift_clamped_entry_stays_put_when_trying_to_exceed_limit() {
    let at_limit = Entry {
        selected_epoch_day: today_epoch() + MAX_ABS_OFFSET_DAYS,
        anchor_epoch_day: today_epoch(),
    };
    let e = shift(Some(&at_limit), today_epoch(), 1);
    assert_eq!(e.selected_epoch_day, today_epoch() + MAX_ABS_OFFSET_DAYS);
}

#[test]
fn different_widget_ids_keep_independent_selections() {
    let mut state = BTreeMap::new();
    write(&mut state, 42, shift(None, today_epoch(), 1));
    write(&mut state, 43, shift(None, today_epoch(), -1));
    assert_eq!(
        read(&state, 42).unwrap().selected_epoch_day,
        today_epoch() + 1
    );
    assert_eq!(
        read(&state, 43).unwrap().selected_epoch_day,
        today_epoch() - 1
    );
}

#[test]
fn read_returns_null_when_absent_or_incomplete() {
    assert!(read(&BTreeMap::new(), 42).is_none());
    let mut state = BTreeMap::new();
    state.insert(key_sel(42), today_epoch());
    assert!(
        read(&state, 42).is_none(),
        "只有 sel 缺 anchor → 无效 entry"
    );
}

#[test]
fn delete_removes_only_the_target_widget_entry() {
    let mut state = BTreeMap::new();
    write(
        &mut state,
        42,
        Entry {
            selected_epoch_day: today_epoch() + 1,
            anchor_epoch_day: today_epoch(),
        },
    );
    write(
        &mut state,
        43,
        Entry {
            selected_epoch_day: today_epoch() - 1,
            anchor_epoch_day: today_epoch(),
        },
    );
    delete(&mut state, 42);
    assert!(read(&state, 42).is_none());
    assert_eq!(
        read(&state, 43).unwrap().selected_epoch_day,
        today_epoch() - 1
    );
}

#[test]
fn write_uses_both_sel_and_anchor_keys() {
    let mut state = BTreeMap::new();
    write(
        &mut state,
        42,
        Entry {
            selected_epoch_day: today_epoch() + 1,
            anchor_epoch_day: today_epoch(),
        },
    );
    assert!(state.contains_key("today_nav_sel_42"));
    assert!(state.contains_key("today_nav_anchor_42"));
    assert!(!state.contains_key("today_nav_sel_43"));
}

#[test]
fn store_target_shift_select_remove_roundtrip() {
    let mut store = NavStore::default();
    let today = d(2026, 9, 9);
    assert_eq!(store.target(42, today), today);
    assert!(!store.has_navigation(42, today));
    store.shift(42, today, 1);
    assert_eq!(store.target(42, today), d(2026, 9, 10));
    assert!(store.has_navigation(42, today));
    store.shift(42, today, -1);
    assert_eq!(store.target(42, today), today);
    // select 显式选择(中央钮最近有课日/今天切换)。
    store.select(42, today, d(2026, 12, 12));
    assert_eq!(store.target(42, today), d(2026, 12, 12));
    // 跨天: 锚点失效 → 回新今天。
    assert_eq!(store.target(42, d(2026, 9, 10)), d(2026, 9, 10));
    assert!(!store.has_navigation(42, d(2026, 9, 10)));
    store.remove(42);
    assert_eq!(store.target(42, today), today);
}

#[test]
fn action_constants_are_distinct_and_well_formed() {
    for a in [ACTION_PREV_DAY, ACTION_NEXT_DAY, ACTION_RESET_DAY] {
        assert!(a.starts_with("com.lingion.sleepy.widget"));
    }
    assert_ne!(ACTION_PREV_DAY, ACTION_NEXT_DAY);
    assert_ne!(ACTION_PREV_DAY, ACTION_RESET_DAY);
    assert_ne!(ACTION_NEXT_DAY, ACTION_RESET_DAY);
    assert_eq!(ACTION_PREV_DAY, "com.lingion.sleepy.widget.TODAY_NAV_PREV");
    assert_eq!(ACTION_NEXT_DAY, "com.lingion.sleepy.widget.TODAY_NAV_NEXT");
    assert_eq!(
        ACTION_RESET_DAY,
        "com.lingion.sleepy.widget.TODAY_NAV_RESET"
    );
}

#[test]
fn nav_delta_maps_prev_next_and_unknown_actions() {
    assert_eq!(nav_delta(Some(ACTION_PREV_DAY)), Some(-1));
    assert_eq!(nav_delta(Some(ACTION_NEXT_DAY)), Some(1));
    assert_eq!(nav_delta(Some(ACTION_RESET_DAY)), None);
    assert_eq!(nav_delta(None), None);
    assert_eq!(
        nav_delta(Some("android.appwidget.action.APPWIDGET_UPDATE")),
        None
    );
}

#[test]
fn center_button_toggles_nearest_busy_day_and_today() {
    let today = d(2026, 12, 10);
    let nearest = d(2026, 12, 12);
    assert_eq!(
        resolve_center_button_target(nearest, Some(nearest), today),
        Some(today)
    );
    assert_eq!(
        resolve_center_button_target(today, Some(nearest), today),
        Some(nearest)
    );
    assert_eq!(resolve_center_button_target(today, None, today), None);
}

#[test]
fn nav_request_code_distinct_for_each_widget_id_and_zone_ordinal() {
    let mut codes = Vec::new();
    for id in 1..=6 {
        for ord in 0..=2 {
            codes.push(nav_request_code(id, ord));
        }
    }
    let unique: std::collections::HashSet<i32> = codes.iter().copied().collect();
    assert_eq!(unique.len(), codes.len());
    assert_ne!(nav_request_code(42, 0), 42);
    assert_eq!(nav_request_code(42, 1), 127);
}

#[test]
fn target_helper_matches_core_semantics() {
    let mut store = NavStore::default();
    let today = d(2026, 9, 9);
    store.select(1, today, today + chrono::Duration::days(3));
    assert_eq!(target(&store, 1, today), today + chrono::Duration::days(3));
}
