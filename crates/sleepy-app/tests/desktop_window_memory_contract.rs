//! desktop-1 窗口几何记忆契约 (桌面新增能力, DESIGN.md:141; 安卓无对位)。
//! 几何持久化到 prefs 动态键 (desktop_window_geometry, STRING JSON),
//! 冷启动恢复, 越界钳制到屏幕工作区; 首启无记忆用 main.rs spike 默认 420x800。

use sleepy_app::desktop::window_memory::{
    clamp_to_work_area, restore_geometry, save_geometry, WindowGeometry, WorkArea,
    DEFAULT_INNER_HEIGHT, DEFAULT_INNER_WIDTH, KEY_WINDOW_GEOMETRY, MIN_INNER_HEIGHT,
    MIN_INNER_WIDTH,
};
use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs, PrefsStore};

fn work() -> WorkArea {
    WorkArea {
        x: 0.0,
        y: 0.0,
        width: 1920.0,
        height: 1040.0,
    }
}

#[test]
fn default_geometry_matches_the_entry_spike_inner_size() {
    // main.rs:20 with_inner_size([420.0, 800.0]); 常量锁, 接线批消费。
    assert_eq!(420.0, DEFAULT_INNER_WIDTH);
    assert_eq!(800.0, DEFAULT_INNER_HEIGHT);
}

#[test]
fn cold_start_without_memory_returns_default_geometry() {
    let mut prefs = AppPrefs::new(JsonFilePrefs::in_memory());
    let g = restore_geometry(&mut prefs, work());
    assert_eq!(
        WindowGeometry {
            x: None,
            y: None,
            width: DEFAULT_INNER_WIDTH,
            height: DEFAULT_INNER_HEIGHT
        },
        g
    );
}

#[test]
fn saved_geometry_roundtrips_through_prefs_dynamic_key() {
    let mut prefs = AppPrefs::new(JsonFilePrefs::in_memory());
    let saved = WindowGeometry {
        x: Some(100.0),
        y: Some(50.0),
        width: 1280.0,
        height: 800.0,
    };
    save_geometry(&mut prefs, saved);
    assert!(prefs.store().contains(KEY_WINDOW_GEOMETRY));
    let restored = restore_geometry(&mut prefs, work());
    assert_eq!(saved, restored);
}

#[test]
fn geometry_larger_than_work_area_is_clamped_to_it() {
    let mut prefs = AppPrefs::new(JsonFilePrefs::in_memory());
    save_geometry(
        &mut prefs,
        WindowGeometry {
            x: Some(0.0),
            y: Some(0.0),
            width: 4000.0,
            height: 3000.0,
        },
    );
    let g = restore_geometry(&mut prefs, work());
    assert_eq!(1920.0, g.width);
    assert_eq!(1040.0, g.height);
}

#[test]
fn position_outside_work_area_is_clamped_so_window_stays_reachable() {
    let mut prefs = AppPrefs::new(JsonFilePrefs::in_memory());
    // 记忆位置在已拔掉的第二屏 → 钳回工作区内 (右/下缘不越界)。
    save_geometry(
        &mut prefs,
        WindowGeometry {
            x: Some(3000.0),
            y: Some(2000.0),
            width: 800.0,
            height: 600.0,
        },
    );
    let g = restore_geometry(&mut prefs, work());
    assert_eq!(Some(1920.0 - 800.0), g.x);
    assert_eq!(Some(1040.0 - 600.0), g.y);
    // 负偏移 (左上越界) → 钳到工作区原点。
    save_geometry(
        &mut prefs,
        WindowGeometry {
            x: Some(-500.0),
            y: Some(-300.0),
            width: 800.0,
            height: 600.0,
        },
    );
    let g = restore_geometry(&mut prefs, work());
    assert_eq!(Some(0.0), g.x);
    assert_eq!(Some(0.0), g.y);
}

#[test]
fn undersized_geometry_is_raised_to_minimum_inner_size() {
    let mut prefs = AppPrefs::new(JsonFilePrefs::in_memory());
    save_geometry(
        &mut prefs,
        WindowGeometry {
            x: None,
            y: None,
            width: 10.0,
            height: 20.0,
        },
    );
    let g = restore_geometry(&mut prefs, work());
    assert_eq!(MIN_INNER_WIDTH, g.width);
    assert_eq!(MIN_INNER_HEIGHT, g.height);
}

#[test]
fn corrupt_or_non_finite_memory_falls_back_to_defaults() {
    let mut prefs = AppPrefs::new(JsonFilePrefs::in_memory());
    prefs
        .store_mut()
        .put_string(KEY_WINDOW_GEOMETRY, "not json");
    assert_eq!(
        DEFAULT_INNER_WIDTH,
        restore_geometry(&mut prefs, work()).width
    );
    // NaN/无穷 (JSON 里写成字符串或超大数) → 回默认。
    prefs.store_mut().put_string(
        KEY_WINDOW_GEOMETRY,
        r#"{"x":1e999,"y":0,"width":800,"height":600}"#,
    );
    let g = restore_geometry(&mut prefs, work());
    assert_eq!(DEFAULT_INNER_WIDTH, g.width);
    assert_eq!(DEFAULT_INNER_HEIGHT, g.height);
    // 负尺寸 → 最小值; 缺字段 → 默认宽高。
    prefs
        .store_mut()
        .put_string(KEY_WINDOW_GEOMETRY, r#"{"width":-5}"#);
    let g = restore_geometry(&mut prefs, work());
    assert_eq!(MIN_INNER_WIDTH, g.width);
    assert_eq!(DEFAULT_INNER_HEIGHT, g.height);
}

#[test]
fn work_area_offset_is_respected_by_clamping() {
    let area = WorkArea {
        x: 100.0,
        y: 40.0,
        width: 1200.0,
        height: 900.0,
    };
    let g = clamp_to_work_area(
        WindowGeometry {
            x: Some(-50.0),
            y: Some(10.0),
            width: 2000.0,
            height: 2000.0,
        },
        area,
    );
    assert_eq!(1200.0, g.width);
    assert_eq!(900.0, g.height);
    assert_eq!(Some(100.0), g.x);
    assert_eq!(Some(40.0), g.y);
}
