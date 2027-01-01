//! host-runtime 义务 14: Segmented 选中态持久化写 prefs。
//! 基线读写点(b356e2349 ScheduleDisplayGroups.kt): :294 subInfo 初值
//! remember mutableStateOf(AppPrefs.getGridSubInfo) 默认 "room"
//! (AppPrefs.kt:469), :315 onSelect setGridSubInfo(require 三值域);
//! :380 style 初值 getHolidayStyle 默认 "grey"(:1082), :408 onSelect
//! setHolidayStyle(require 两值域)。bf26c0a 已闭本地态+点击回传,
//! 本锁补 prefs 实值播种 + typed setter 写穿 + 显式落盘接线。

use sleepy_app::host::prefs_bridge::{read_segmented, read_toggle, write_segmented, write_toggle};
use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs};

fn prefs() -> AppPrefs<JsonFilePrefs> {
    AppPrefs::new(JsonFilePrefs::in_memory())
}

#[test]
fn read_seeds_from_prefs_defaults_matching_baseline() {
    let mut p = prefs();
    // 基线默认: grid_sub_info="room"(AppPrefs.kt:469), holiday_style="grey"(:1082)。
    assert_eq!(
        read_segmented(&mut p, "settings_grid_sub_info").as_deref(),
        Some("room")
    );
    assert_eq!(
        read_segmented(&mut p, "settings_holiday_style").as_deref(),
        Some("grey")
    );
    // 非持久化行(无 core 对位键) → None, 宿主回退首项本地态。
    assert_eq!(read_segmented(&mut p, "settings_unknown_row"), None);
}

#[test]
fn read_returns_stored_value_not_first_option() {
    let mut p = prefs();
    p.set_grid_sub_info("none");
    p.set_holiday_style("strikethrough");
    assert_eq!(
        read_segmented(&mut p, "settings_grid_sub_info").as_deref(),
        Some("none")
    );
    assert_eq!(
        read_segmented(&mut p, "settings_holiday_style").as_deref(),
        Some("strikethrough")
    );
}

#[test]
fn write_goes_through_typed_setters_and_reports_persisted_rows() {
    let mut p = prefs();
    assert!(write_segmented(&mut p, "settings_grid_sub_info", "teacher"));
    assert_eq!(p.get_grid_sub_info(), "teacher");
    assert!(write_segmented(
        &mut p,
        "settings_holiday_style",
        "strikethrough"
    ));
    assert_eq!(p.get_holiday_style(), "strikethrough");
    // 无对位键的行不写(返回 false, 宿主只留本地态)。
    assert!(!write_segmented(&mut p, "settings_unknown_row", "x"));
}

#[test]
fn write_invalid_value_panics_via_core_single_point() {
    // 基线 require(value in 三值域) 崩溃语义走 core typed setter 单点。
    let result = std::panic::catch_unwind(|| {
        let mut p = prefs();
        write_segmented(&mut p, "settings_grid_sub_info", "bogus");
    });
    assert!(
        result.is_err(),
        "非法值必须经 core setter assert 崩溃, 禁宽松通道"
    );
}

#[test]
fn main_wires_prefs_seed_write_through_and_persist() {
    // GUI 禁跑 → 源扫描锁接线: Segmented 臂必须消费 prefs 播种+写穿+落盘。
    let src = include_str!("../src/main.rs");
    assert!(
        src.contains("read_segmented("),
        "选中态初值必须从 prefs 读, 禁恒首项"
    );
    assert!(
        src.contains("write_segmented("),
        "点击必须写穿 core typed setter"
    );
    assert!(
        src.contains(".persist()"),
        "写穿后必须显式落盘(基线 apply 对位)"
    );
}

const TOGGLE_KEYS: [&str; 21] = [
    "settings_show_view_switcher",
    "settings_appearance_header_date",
    "settings_nearest_busy_day",
    "settings_nearest_busy_day_scope_schedule",
    "settings_nearest_busy_day_scope_today",
    "settings_nearest_busy_day_scope_widget_today",
    "settings_nearest_busy_day_scope_widget_twoday",
    "settings_nearest_busy_day_scope_widget_weekgrid",
    "settings_nearest_busy_day_scope_widget_weeklist",
    "settings_week_two_column",
    "settings_week_hide_empty",
    "settings_week_alias",
    "settings_grid_alias",
    "settings_grid_adaptive_height",
    "settings_grid_pinch_zoom",
    "settings_grid_auto_hide_evening",
    "settings_grid_show_separators",
    "settings_grid_long_break_spacing",
    "settings_holiday_holiday",
    "settings_holiday_weekend",
    "settings_appearance_workday_visible",
];

fn read_all_toggles(p: &AppPrefs<JsonFilePrefs>) -> Vec<bool> {
    TOGGLE_KEYS
        .iter()
        .map(|key| read_toggle(p, key).expect("对照表内的 key 必须可读"))
        .collect()
}

#[test]
fn toggle_each_key_flips_only_its_own_setting() {
    for (index, &key) in TOGGLE_KEYS.iter().enumerate() {
        let mut p = prefs();
        let before = read_all_toggles(&p);
        let initial = before[index];
        assert_eq!(read_toggle(&p, key), Some(initial), "{key} 初值读取");
        assert!(write_toggle(&mut p, key, !initial), "{key} 必须命中对照表");
        assert_eq!(read_toggle(&p, key), Some(!initial), "{key} 写后读回取反");
        let after = read_all_toggles(&p);
        for (other, (b, a)) in before.iter().zip(after.iter()).enumerate() {
            if other != index {
                assert_eq!(b, a, "写 {key} 不得改变 {}", TOGGLE_KEYS[other]);
            }
        }
    }
}

#[test]
fn toggle_unknown_key_reads_none_and_writes_nothing() {
    let mut p = prefs();
    let before = read_all_toggles(&p);
    assert_eq!(read_toggle(&p, "settings_unknown_toggle"), None);
    assert!(!write_toggle(&mut p, "settings_unknown_toggle", true));
    assert_eq!(
        read_all_toggles(&p),
        before,
        "未知 key 写入不得改动任何对照键"
    );
}
