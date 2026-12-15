//! host-runtime 义务 14: Segmented 选中态持久化写 prefs。
//! 基线读写点(b356e2349 ScheduleDisplayGroups.kt): :294 subInfo 初值
//! remember mutableStateOf(AppPrefs.getGridSubInfo) 默认 "room"
//! (AppPrefs.kt:469), :315 onSelect setGridSubInfo(require 三值域);
//! :380 style 初值 getHolidayStyle 默认 "grey"(:1082), :408 onSelect
//! setHolidayStyle(require 两值域)。bf26c0a 已闭本地态+点击回传,
//! 本锁补 prefs 实值播种 + typed setter 写穿 + 显式落盘接线。

use sleepy_app::host::prefs_bridge::{read_segmented, write_segmented};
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
