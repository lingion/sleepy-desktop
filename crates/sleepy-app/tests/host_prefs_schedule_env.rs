//! host-runtime 义务 15: prefs scale/cornerRatio 实值管线。
//! 基线读取点(b356e2349 CourseTableView.kt): :323 scale=getGridScale
//! (0.7..1.3 钳), :324 cornerRatio=getGridCornerRatio(0..2 钳),
//! :248 longBreakSpacing=isGridLongBreakSpacing, :1743
//! effectiveUseAlias=isGridUseAlias; :380 mealGapExtra 乘系统 fontScale。
//! 桌面缝: density=ctx.pixels_per_point, font_scale=ctx.zoom_factor
//! (LocalDensity/LocalConfiguration.fontScale 对位), 由宿主注入。
//! main.rs 浮卡与课表页原取 SchedulePageEnv::default()(恒 1.0),
//! 本锁补真值装配并源扫描锁两处接线。

use sleepy_app::host::prefs_bridge::schedule_page_env;
use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs};

fn prefs() -> AppPrefs<JsonFilePrefs> {
    AppPrefs::new(JsonFilePrefs::in_memory())
}

#[test]
fn defaults_match_baseline_factory_defaults() {
    let env = schedule_page_env(&prefs(), 2.0, 1.25);
    assert_eq!(env.scale, 1.0);
    assert_eq!(env.corner_ratio, 1.0);
    // 基线出厂默认: DEFAULT_GRID_LONG_BREAK_SPACING=false(AppPrefs.kt:123),
    // isGridUseAlias 默认 false(:1041)。SchedulePageEnv::default 的 true
    // 是渲染层占位, 非基线默认 — 装配必须走 prefs 真值。
    assert!(!env.long_break_spacing);
    assert!(!env.use_alias);
    assert_eq!(env.density, 2.0, "density 注入 LocalDensity 对位");
    assert_eq!(env.font_scale, 1.25, "font_scale 注入系统字缩放对位");
}

#[test]
fn stored_values_flow_through_typed_getters_with_clamps() {
    let mut p = prefs();
    p.set_grid_scale(0.8);
    p.set_grid_corner_ratio(0.5);
    p.set_grid_long_break_spacing(true);
    p.set_grid_use_alias(true);
    let env = schedule_page_env(&p, 1.0, 1.0);
    assert_eq!(env.scale, 0.8);
    assert_eq!(env.corner_ratio, 0.5);
    assert!(env.long_break_spacing);
    assert!(env.use_alias);
    // 越界写经 typed setter 钳位(0.7..1.3 / 0..2)。
    p.set_grid_scale(5.0);
    p.set_grid_corner_ratio(-1.0);
    let env = schedule_page_env(&p, 1.0, 1.0);
    assert_eq!(env.scale, 1.3);
    assert_eq!(env.corner_ratio, 0.0);
}

#[test]
fn main_wires_real_env_at_float_card_and_schedule_page() {
    // GUI 禁跑 → 源扫描锁接线: main.rs 禁再用恒 1.0 默认 env。
    let src = include_str!("../src/main.rs");
    assert!(
        !src.contains("SchedulePageEnv::default()"),
        "浮卡与课表页必须走 prefs 实值装配, 禁恒 1.0 默认"
    );
    assert!(
        src.matches("schedule_page_env(").count() >= 2,
        "浮卡覆盖层与 paint_schedule 两处都必须接 prefs 装配"
    );
}
