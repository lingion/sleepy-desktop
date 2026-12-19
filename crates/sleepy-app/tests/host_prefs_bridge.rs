//! shell-3 交付 1: AppPrefs 宿主消费契约锁。
//! 锁的不变量: 启动快照四键 (start_view/nav_dock/ui_style/theme) 全部经 core
//! typed getter 崩溃语义单点; core UiStyle→shell 接缝枚举双射;
//! start_view "today" 冷启动初值对位 MainActivity.kt:257-259。

use sleepy_app::host::prefs_bridge::{to_core_ui_style, to_shell_ui_style, HostPrefsSnapshot};
use sleepy_app::shell::nav::UiStyle as ShellUiStyle;
use sleepy_app::shell::tabs::Tab;
use sleepy_core::prefs::keys::{KEY_START_VIEW, KEY_UI_STYLE};
use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs, PrefsStore, UiStyle as CoreUiStyle};

#[test]
fn default_snapshot_matches_factory_cold_start() {
    let prefs = AppPrefs::new(JsonFilePrefs::in_memory());
    let snap = HostPrefsSnapshot::read(&prefs);
    assert_eq!(snap.start_view, "cards", "AppPrefs.kt:94 出厂默认 cards");
    assert!(!snap.nav_dock, "nav_dock 出厂 false");
    assert_eq!(snap.ui_style, ShellUiStyle::Classic);
    assert_eq!(snap.theme_mode, "system");
    assert_eq!(snap.theme_key, "default");
    let session = snap.new_tab_session();
    assert_eq!(session.selected(), Tab::Schedule, "cards → 课表主页");
    assert!(!session.today_first());
}

#[test]
fn start_view_today_enters_today_tab_on_cold_start() {
    // MainActivity.kt:257-259: getStartView == "today" → Tab.Today。
    let mut prefs = AppPrefs::new(JsonFilePrefs::in_memory());
    prefs.set_start_view("today");
    let snap = HostPrefsSnapshot::read(&prefs);
    let session = snap.new_tab_session();
    assert_eq!(session.selected(), Tab::Today);
    assert!(session.today_first());
}

#[test]
fn start_view_full_keeps_schedule_home() {
    let mut prefs = AppPrefs::new(JsonFilePrefs::in_memory());
    prefs.set_start_view("full");
    let snap = HostPrefsSnapshot::read(&prefs);
    assert_eq!(snap.new_tab_session().selected(), Tab::Schedule);
}

#[test]
fn nav_dock_true_is_read_through_typed_getter() {
    let mut prefs = AppPrefs::new(JsonFilePrefs::in_memory());
    prefs.set_nav_dock(true);
    assert!(HostPrefsSnapshot::read(&prefs).nav_dock);
}

#[test]
fn ui_style_conversion_is_bijection() {
    // 全函数转换: core 两变体各有明确 shell 对位, 反向亦覆盖, 禁漏变体静默 Classic。
    assert_eq!(
        to_shell_ui_style(CoreUiStyle::Classic),
        ShellUiStyle::Classic
    );
    assert_eq!(
        to_shell_ui_style(CoreUiStyle::LiquidGlass),
        ShellUiStyle::LiquidGlass
    );
    assert_eq!(
        to_core_ui_style(ShellUiStyle::Classic),
        CoreUiStyle::Classic
    );
    assert_eq!(
        to_core_ui_style(ShellUiStyle::LiquidGlass),
        CoreUiStyle::LiquidGlass
    );
    for core in [CoreUiStyle::Classic, CoreUiStyle::LiquidGlass] {
        assert_eq!(to_core_ui_style(to_shell_ui_style(core)), core, "往返恒等");
    }
}

#[test]
fn liquid_glass_pref_reaches_shell_seam_enum() {
    let mut prefs = AppPrefs::new(JsonFilePrefs::in_memory());
    prefs.set_ui_style(CoreUiStyle::LiquidGlass);
    assert_eq!(
        HostPrefsSnapshot::read(&prefs).ui_style,
        ShellUiStyle::LiquidGlass
    );
}

#[test]
fn legacy_dock_theme_key_migrates_on_read() {
    // ui_style 缺失读停写键 dock_theme (AppPrefs.kt:426-430 只读迁移)。
    let mut prefs = AppPrefs::new(JsonFilePrefs::in_memory());
    // 直写停写旧键模拟历史数据 (set_dock_theme 兼容 API 会同步写新键)。
    prefs
        .store_mut()
        .put_string(sleepy_core::prefs::keys::KEY_DOCK_THEME, "liquid_glass");
    assert!(!prefs.store().contains(KEY_UI_STYLE));
    assert_eq!(
        HostPrefsSnapshot::read(&prefs).ui_style,
        ShellUiStyle::LiquidGlass
    );
}

#[test]
#[should_panic(expected = "ClassCastException")]
fn wrong_typed_start_view_panics_not_silently_defaults() {
    // 类型损坏必须走 cast_or_panic 崩溃语义, 禁宽松通道吞成默认值。
    let mut prefs = AppPrefs::new(JsonFilePrefs::in_memory());
    prefs.store_mut().put_int(KEY_START_VIEW, 1);
    let _ = HostPrefsSnapshot::read(&prefs);
}

#[test]
#[should_panic(expected = "ClassCastException")]
fn wrong_typed_ui_style_panics_not_silently_classic() {
    let mut prefs = AppPrefs::new(JsonFilePrefs::in_memory());
    prefs.store_mut().put_bool(KEY_UI_STYLE, true);
    let _ = HostPrefsSnapshot::read(&prefs);
}
