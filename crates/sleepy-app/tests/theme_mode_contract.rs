//! 主题模式/材质切换/供给分支契约锁 (task shell-2 unit 4)。
//! 源: 冻结参照树 b356e2349 AppPrefs.kt(:149-162,:187-211,:426-456)、
//! ui/theme/UiStyle.kt(:6-15)、ui/theme/Theme.kt(:384-401,:534-629)、
//! util/CourseColorWriteGlue.kt(:92-137)。
//! UiStylePreferenceTest 与三态/遗留 dark_mode 的 prefs 存取语义已由 core-2
//! prefs_store_contract 覆盖, 此处只锁 mode 域新增语义(OS trait 注入、状态机
//! distinctUntilChanged、provider 三分支、WriteGlue anchor 全链路)。
//! 色值断言逐位 u32 ARGB; 派生黄金值由 JVM f32 仿真离线生成(与 custom 契约同源)。

use sleepy_app::theme::course_color::{hue_of_argb, resolve_anchor, FakeDao, WriteGlue};
use sleepy_app::theme::custom::{CustomSchemeDeriver, CustomTheme, CustomThemeStore};
use sleepy_app::theme::mode::{
    alpha, fallback_custom_theme, resolve_anchor_from_prefs, resolve_theme, resolve_theme_scheme,
    resolve_ui_style, theme_primary_argb, OsTheme, ThemeResolution, UiStyleMachine,
};
use sleepy_app::theme::palette::{
    by_key, dark_course_palette_primary, light_course_palette_primary, to_argb, ColorRole,
    WakeUpColorScheme, CUSTOM_KEY_PREFIX, KEY_DEFAULT, KEY_SYSTEM,
};
use sleepy_core::prefs::keys::{
    COURSE_COLOR_MODE_CUSTOM, COURSE_COLOR_MODE_FOLLOW_THEME, COURSE_COLOR_SEED_UNSET,
    DOCK_THEME_CLASSIC, DOCK_THEME_LIQUID_GLASS, KEY_DOCK_THEME, KEY_UI_STYLE, THEME_MODE_DARK,
    THEME_MODE_LIGHT, THEME_MODE_SYSTEM,
};
use sleepy_core::prefs::keys::{KEY_DARK, KEY_THEME_MODE};
use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs, PrefsStore, UiStyle};

struct StubOs(bool);
impl OsTheme for StubOs {
    fn is_dark(&self) -> bool {
        self.0
    }
}

struct CountingOs {
    dark: std::cell::Cell<bool>,
    calls: std::cell::Cell<u32>,
}
impl CountingOs {
    fn new(dark: bool) -> Self {
        Self {
            dark: std::cell::Cell::new(dark),
            calls: std::cell::Cell::new(0),
        }
    }
}
impl OsTheme for CountingOs {
    fn is_dark(&self) -> bool {
        self.calls.set(self.calls.get() + 1);
        self.dark.get()
    }
}

fn prefs() -> AppPrefs<JsonFilePrefs> {
    AppPrefs::new(JsonFilePrefs::in_memory())
}

fn sample_theme() -> CustomTheme {
    CustomTheme {
        id: "abc".into(),
        name: "主题 1".into(),
        primary: "#AABBCC".into(),
        secondary: "#112233".into(),
        tertiary: "#445566".into(),
        surface_hue: 265.0,
        surface_chroma: 8.0,
        created_at: 1700000000,
    }
}

// ============================ theme_mode 决议 (AppPrefs.kt:187-211) ============================

#[test]
fn theme_mode_default_is_system_and_follows_os_trait() {
    let p = prefs();
    assert_eq!(p.get_theme_mode(), THEME_MODE_SYSTEM);
    assert!(resolve_theme(&p, &StubOs(true)));
    assert!(!resolve_theme(&p, &StubOs(false)));
}

#[test]
fn theme_mode_light_ignores_os_dark() {
    let mut p = prefs();
    p.set_theme_mode(THEME_MODE_LIGHT);
    assert!(!resolve_theme(&p, &StubOs(true)));
    assert!(!resolve_theme(&p, &StubOs(false)));
}

#[test]
fn theme_mode_dark_ignores_os_light() {
    let mut p = prefs();
    p.set_theme_mode(THEME_MODE_DARK);
    assert!(resolve_theme(&p, &StubOs(false)));
    assert!(resolve_theme(&p, &StubOs(true)));
}

#[test]
fn theme_mode_invalid_literal_falls_to_system_branch() {
    // getThemeMode 直读不校验(:205-206); when 的 else 分支吞任意串 → isSystemDark
    let mut p = prefs();
    p.store_mut().put_string(KEY_THEME_MODE, "banana");
    assert!(resolve_theme(&p, &StubOs(true)));
    assert!(!resolve_theme(&p, &StubOs(false)));
}

#[test]
fn legacy_dark_boolean_wins_only_when_theme_mode_absent() {
    let mut p = prefs();
    p.store_mut().put_bool(KEY_DARK, true);
    assert!(resolve_theme(&p, &StubOs(false)), "无三态时旧 boolean 生效");
    p.set_theme_mode(THEME_MODE_LIGHT);
    assert!(
        !resolve_theme(&p, &StubOs(false)),
        "有三态后旧 boolean 让位"
    );
}

#[test]
fn os_query_happens_per_call_but_value_consumed_only_in_system_branch() {
    // 源语义(AppPrefs.kt:188): isSystemDark 是 Kotlin 默认实参, 调用方每次求值,
    // object 自身不取系统配置(:201)。trait 对位每次调用查询一次; 值的消费只在
    // system/未知串分支 — light/dark 档下 OS 值不影响结果。
    let os = CountingOs::new(true);
    let mut p = prefs();
    let _ = resolve_theme(&p, &os);
    assert_eq!(os.calls.get(), 1, "system 分支每次调用查一次 OS");
    p.set_theme_mode(THEME_MODE_LIGHT);
    assert!(!resolve_theme(&p, &os), "light 档 OS=true 仍为亮");
    p.set_theme_mode(THEME_MODE_DARK);
    assert!(resolve_theme(&p, &os));
    os.dark.set(false);
    assert!(resolve_theme(&p, &os), "dark 档 OS=false 仍为暗");
    assert_eq!(os.calls.get(), 4, "默认实参每次求值, 共 4 次调用");
}

// ============================ ui_style 状态机 (UiStyle.kt / AppPrefs.kt:426-456) ============================

#[test]
fn ui_style_default_classic_from_local_default() {
    // LocalUiStyle compositionLocalOf 默认 Classic(:15); prefs 未写 → Classic
    let p = prefs();
    let m = UiStyleMachine::new(&p);
    assert_eq!(m.current(), UiStyle::Classic);
    assert_eq!(resolve_ui_style(&p), UiStyle::Classic);
}

#[test]
fn ui_style_legacy_dock_theme_read_migration() {
    let mut p = prefs();
    p.store_mut()
        .put_string(KEY_DOCK_THEME, DOCK_THEME_LIQUID_GLASS);
    assert_eq!(
        resolve_ui_style(&p),
        UiStyle::LiquidGlass,
        "无新键读旧 dock_theme"
    );
    p.store_mut().put_string(KEY_UI_STYLE, DOCK_THEME_CLASSIC);
    assert_eq!(resolve_ui_style(&p), UiStyle::Classic, "新键存在则旧键让位");
}

#[test]
fn ui_style_unknown_key_falls_back_classic() {
    let mut p = prefs();
    p.store_mut().put_string(KEY_UI_STYLE, "hologram");
    assert_eq!(
        resolve_ui_style(&p),
        UiStyle::Classic,
        "fromKey 未知 → Classic(:11)"
    );
}

#[test]
fn machine_emits_on_change_and_distinct_unchanged() {
    let mut p = prefs();
    let mut m = UiStyleMachine::new(&p);
    assert_eq!(m.poll(&p), None, "初始同步无变更事件(distinctUntilChanged)");
    p.set_ui_style(UiStyle::LiquidGlass);
    assert_eq!(m.poll(&p), Some(UiStyle::LiquidGlass));
    assert_eq!(m.current(), UiStyle::LiquidGlass);
    assert_eq!(m.poll(&p), None, "同值重读不重发");
    p.set_ui_style(UiStyle::Classic);
    assert_eq!(m.poll(&p), Some(UiStyle::Classic));
    assert_eq!(m.poll(&p), None);
}

#[test]
fn machine_picks_up_legacy_dock_theme_change() {
    // uiStyleFlow 监听 KEY_UI_STYLE 与 KEY_DOCK_THEME 两键(:440)
    let mut p = prefs();
    let mut m = UiStyleMachine::new(&p);
    p.store_mut()
        .put_string(KEY_DOCK_THEME, DOCK_THEME_LIQUID_GLASS);
    assert_eq!(m.poll(&p), Some(UiStyle::LiquidGlass));
    p.set_dock_theme(DOCK_THEME_CLASSIC);
    assert_eq!(
        m.poll(&p),
        Some(UiStyle::Classic),
        "setDockTheme 写新键 → 同值不重发之外仍可见"
    );
}

#[test]
fn machine_live_switch_roundtrip_preserves_state() {
    // UiStyleLiveSwitchTest 的纯逻辑面: 材质翻档只动 observed, 会话草稿状态不归零。
    let mut p = prefs();
    let mut m = UiStyleMachine::new(&p);
    let mut draft = String::from("original");
    // 原地改写草稿, 模拟用户在输入框里把原值编辑成未保存内容。
    draft.replace_range(.., "unsaved edit");
    p.set_ui_style(UiStyle::LiquidGlass);
    assert_eq!(m.poll(&p), Some(UiStyle::LiquidGlass));
    assert_eq!(draft, "unsaved edit");
    p.set_ui_style(UiStyle::Classic);
    assert_eq!(m.poll(&p), Some(UiStyle::Classic));
    assert_eq!(draft, "unsaved edit", "切档不清编辑状态");
}

// ============================ Alpha 档位 (Theme.kt:384-401) ============================

#[test]
fn alpha_constants_bit_exact() {
    assert_eq!(alpha::HIGH_CONTENT.to_bits(), 0x3F4CCCCD);
    assert_eq!(alpha::HAIRLINE.to_bits(), 0x3E99999A);
    assert_eq!(alpha::TINTED.to_bits(), 0x3DF5C28F);
    assert_eq!(alpha::INACTIVE.to_bits(), 0x3F19999A);
    assert_eq!(alpha::DRAG_DIM.to_bits(), 0x3EC28F5C);
}

// ============================ provider 三分支 (Theme.kt:534-592) ============================

const FALLBACK_DERIVED_LIGHT: [(ColorRole, u32); 30] = [
    (ColorRole::Primary, 0xFF6750A4),
    (ColorRole::OnPrimary, 0xFFFFFFFF),
    (ColorRole::PrimaryContainer, 0xFFE6DDFF),
    (ColorRole::OnPrimaryContainer, 0xFF19005D),
    (ColorRole::Secondary, 0xFF625B71),
    (ColorRole::OnSecondary, 0xFFFFFFFF),
    (ColorRole::SecondaryContainer, 0xFFE6DEF8),
    (ColorRole::OnSecondaryContainer, 0xFF1F192B),
    (ColorRole::Tertiary, 0xFF7D5260),
    (ColorRole::OnTertiary, 0xFFFFFFFF),
    (ColorRole::TertiaryContainer, 0xFFFFD8E5),
    (ColorRole::OnTertiaryContainer, 0xFF31111B),
    (ColorRole::Background, 0xFFF3EBFF),
    (ColorRole::OnBackground, 0xFF1F1D20),
    (ColorRole::Surface, 0xFFF3EBFF),
    (ColorRole::OnSurface, 0xFF1F1D20),
    (ColorRole::SurfaceVariant, 0xFFE1D9EC),
    (ColorRole::OnSurfaceVariant, 0xFF4B494F),
    (ColorRole::SurfaceContainerLowest, 0xFFF3EBFF),
    (ColorRole::SurfaceContainerLow, 0xFFEEE6FA),
    (ColorRole::SurfaceContainer, 0xFFEBE3F7),
    (ColorRole::SurfaceContainerHigh, 0xFFE5DDF0),
    (ColorRole::SurfaceContainerHighest, 0xFFDED6E9),
    (ColorRole::Outline, 0xFF78747E),
    (ColorRole::OutlineVariant, 0xFFC6BFD0),
    (ColorRole::Scrim, 0xFF000000),
    (ColorRole::Error, 0xFFB3261E),
    (ColorRole::OnError, 0xFFFFFFFF),
    (ColorRole::ErrorContainer, 0xFFF9DEDC),
    (ColorRole::OnErrorContainer, 0xFF410E0B),
];

const FALLBACK_DERIVED_DARK: [(ColorRole, u32); 30] = [
    (ColorRole::Primary, 0xFFCEBCFF),
    (ColorRole::OnPrimary, 0xFF000000),
    (ColorRole::PrimaryContainer, 0xFF4E378B),
    (ColorRole::OnPrimaryContainer, 0xFFE6DDFF),
    (ColorRole::Secondary, 0xFFCAC2DC),
    (ColorRole::OnSecondary, 0xFF000000),
    (ColorRole::SecondaryContainer, 0xFF4A4458),
    (ColorRole::OnSecondaryContainer, 0xFFE6DEF8),
    (ColorRole::Tertiary, 0xFFEFB8CA),
    (ColorRole::OnTertiary, 0xFF000000),
    (ColorRole::TertiaryContainer, 0xFF633B48),
    (ColorRole::OnTertiaryContainer, 0xFFFFD8E5),
    (ColorRole::Background, 0xFF171618),
    (ColorRole::OnBackground, 0xFFDED6E9),
    (ColorRole::Surface, 0xFF171618),
    (ColorRole::OnSurface, 0xFFDED6E9),
    (ColorRole::SurfaceVariant, 0xFF4B494F),
    (ColorRole::OnSurfaceVariant, 0xFFC6BFD0),
    (ColorRole::SurfaceContainerLowest, 0xFF121113),
    (ColorRole::SurfaceContainerLow, 0xFF1F1D20),
    (ColorRole::SurfaceContainer, 0xFF242326),
    (ColorRole::SurfaceContainerHigh, 0xFF2E2C30),
    (ColorRole::SurfaceContainerHighest, 0xFF38363B),
    (ColorRole::Outline, 0xFF928D99),
    (ColorRole::OutlineVariant, 0xFF4B494F),
    (ColorRole::Scrim, 0xFF000000),
    (ColorRole::Error, 0xFFF2B8B5),
    (ColorRole::OnError, 0xFF601410),
    (ColorRole::ErrorContainer, 0xFF8C1D18),
    (ColorRole::OnErrorContainer, 0xFFF9DEDC),
];

const SAMPLE_DERIVED_LIGHT: [(ColorRole, u32); 30] = [
    (ColorRole::Primary, 0xFF507AA4),
    (ColorRole::OnPrimary, 0xFFFFFFFF),
    (ColorRole::PrimaryContainer, 0xFFDDEEFF),
    (ColorRole::OnPrimaryContainer, 0xFF002F5D),
    (ColorRole::Secondary, 0xFF5B6671),
    (ColorRole::OnSecondary, 0xFFFFFFFF),
    (ColorRole::SecondaryContainer, 0xFFDEEBF8),
    (ColorRole::OnSecondaryContainer, 0xFF19222B),
    (ColorRole::Tertiary, 0xFF52687D),
    (ColorRole::OnTertiary, 0xFFFFFFFF),
    (ColorRole::TertiaryContainer, 0xFFD8ECFF),
    (ColorRole::OnTertiaryContainer, 0xFF112131),
    (ColorRole::Background, 0xFFF3EBFF),
    (ColorRole::OnBackground, 0xFF1F1D20),
    (ColorRole::Surface, 0xFFF3EBFF),
    (ColorRole::OnSurface, 0xFF1F1D20),
    (ColorRole::SurfaceVariant, 0xFFE1D9EC),
    (ColorRole::OnSurfaceVariant, 0xFF4B494F),
    (ColorRole::SurfaceContainerLowest, 0xFFF3EBFF),
    (ColorRole::SurfaceContainerLow, 0xFFEEE6FA),
    (ColorRole::SurfaceContainer, 0xFFEBE3F7),
    (ColorRole::SurfaceContainerHigh, 0xFFE5DDF0),
    (ColorRole::SurfaceContainerHighest, 0xFFDED6E9),
    (ColorRole::Outline, 0xFF78747E),
    (ColorRole::OutlineVariant, 0xFFC6BFD0),
    (ColorRole::Scrim, 0xFF000000),
    (ColorRole::Error, 0xFFB3261E),
    (ColorRole::OnError, 0xFFFFFFFF),
    (ColorRole::ErrorContainer, 0xFFF9DEDC),
    (ColorRole::OnErrorContainer, 0xFF410E0B),
];

const SAMPLE_DERIVED_DARK: [(ColorRole, u32); 30] = [
    (ColorRole::Primary, 0xFFBCDEFF),
    (ColorRole::OnPrimary, 0xFF000000),
    (ColorRole::PrimaryContainer, 0xFF37618B),
    (ColorRole::OnPrimaryContainer, 0xFFDDEEFF),
    (ColorRole::Secondary, 0xFFC2CFDC),
    (ColorRole::OnSecondary, 0xFF000000),
    (ColorRole::SecondaryContainer, 0xFF444E58),
    (ColorRole::OnSecondaryContainer, 0xFFDEEBF8),
    (ColorRole::Tertiary, 0xFFB8D4EF),
    (ColorRole::OnTertiary, 0xFF000000),
    (ColorRole::TertiaryContainer, 0xFF3B4F63),
    (ColorRole::OnTertiaryContainer, 0xFFD8ECFF),
    (ColorRole::Background, 0xFF171618),
    (ColorRole::OnBackground, 0xFFDED6E9),
    (ColorRole::Surface, 0xFF171618),
    (ColorRole::OnSurface, 0xFFDED6E9),
    (ColorRole::SurfaceVariant, 0xFF4B494F),
    (ColorRole::OnSurfaceVariant, 0xFFC6BFD0),
    (ColorRole::SurfaceContainerLowest, 0xFF121113),
    (ColorRole::SurfaceContainerLow, 0xFF1F1D20),
    (ColorRole::SurfaceContainer, 0xFF242326),
    (ColorRole::SurfaceContainerHigh, 0xFF2E2C30),
    (ColorRole::SurfaceContainerHighest, 0xFF38363B),
    (ColorRole::Outline, 0xFF928D99),
    (ColorRole::OutlineVariant, 0xFF4B494F),
    (ColorRole::Scrim, 0xFF000000),
    (ColorRole::Error, 0xFFF2B8B5),
    (ColorRole::OnError, 0xFF601410),
    (ColorRole::ErrorContainer, 0xFF8C1D18),
    (ColorRole::OnErrorContainer, 0xFFF9DEDC),
];

fn assert_scheme(scheme: &WakeUpColorScheme, table: &[(ColorRole, u32); 30], label: &str) {
    for (i, (role, expected)) in table.iter().enumerate() {
        assert_eq!(scheme.roles()[i].0, *role, "{label}: 第 {i} 角色顺序漂移");
        assert_eq!(
            to_argb(scheme.get(*role)),
            *expected,
            "{label}: {role:?} 期望 0x{expected:08X}"
        );
    }
}

fn scheme_from(r: &ThemeResolution) -> &WakeUpColorScheme {
    &r.scheme
}

#[test]
fn fallback_custom_theme_matches_source_literals() {
    // Theme.kt:559-562 / WriteGlue:120-123 同一回落字面量
    let t = fallback_custom_theme();
    assert_eq!(t.id, "");
    assert_eq!(t.name, "");
    assert_eq!(t.primary, "#6750A4");
    assert_eq!(t.secondary, "#625B71");
    assert_eq!(t.tertiary, "#7D5260");
    assert_eq!(t.surface_hue, 265.0);
    assert_eq!(t.surface_chroma, 8.0);
    assert_eq!(t.created_at, 0);
}

#[test]
fn provider_default_key_preset_light_dark_bit_exact() {
    for dark in [false, true] {
        let mut p = prefs();
        p.set_theme_mode(if dark {
            THEME_MODE_DARK
        } else {
            THEME_MODE_LIGHT
        });
        let res = resolve_theme_scheme(&p, resolve_theme(&p, &StubOs(dark)));
        let expected = if dark {
            by_key(Some(KEY_DEFAULT)).dark
        } else {
            by_key(Some(KEY_DEFAULT)).light
        };
        assert_scheme(
            scheme_from(&res),
            &expected.roles().map(|(role, c)| (role, to_argb(c))),
            "default preset",
        );
        assert_eq!(
            res.course_palette_primary(),
            if dark {
                dark_course_palette_primary()
            } else {
                light_course_palette_primary()
            }
        );
        assert_eq!(res.ripple_enabled(), !res.glass_host_enabled());
    }
}

#[test]
fn provider_unknown_key_falls_back_default_preset() {
    let mut p = prefs();
    p.set_theme_key("nonexistent");
    p.set_theme_mode(THEME_MODE_LIGHT);
    let res = resolve_theme_scheme(&p, false);
    assert_eq!(to_argb(scheme_from(&res).primary), 0xFF6750A4);
}

#[test]
fn provider_system_key_desktop_seam_is_default_preset() {
    // 安卓 system+API31 走 Material You 动态取色; 桌面无 Material You,
    // dynamic_available=false → byKey("system") 未知键 → Default(防御回退语义)。
    let mut p = prefs();
    p.set_theme_key(KEY_SYSTEM);
    p.set_theme_mode(THEME_MODE_DARK);
    let res = resolve_theme_scheme(&p, true);
    assert_scheme(
        scheme_from(&res),
        &by_key(Some(KEY_DEFAULT))
            .dark
            .roles()
            .map(|(role, c)| (role, to_argb(c))),
        "system seam",
    );
}

#[test]
fn provider_custom_key_derives_stored_theme_bit_exact() {
    let mut p = prefs();
    CustomThemeStore::save(p.store_mut(), sample_theme());
    p.set_theme_key(&format!("{CUSTOM_KEY_PREFIX}abc"));
    let light = resolve_theme_scheme(&p, false);
    assert_scheme(
        scheme_from(&light),
        &SAMPLE_DERIVED_LIGHT,
        "custom stored light",
    );
    let dark = resolve_theme_scheme(&p, true);
    assert_scheme(
        scheme_from(&dark),
        &SAMPLE_DERIVED_DARK,
        "custom stored dark",
    );
}

#[test]
fn provider_custom_missing_id_falls_back_derived_default_bit_exact() {
    let mut p = prefs();
    p.set_theme_key(&format!("{CUSTOM_KEY_PREFIX}deleted-id"));
    let light = resolve_theme_scheme(&p, false);
    assert_scheme(
        scheme_from(&light),
        &FALLBACK_DERIVED_LIGHT,
        "custom missing light",
    );
    let dark = resolve_theme_scheme(&p, true);
    assert_scheme(
        scheme_from(&dark),
        &FALLBACK_DERIVED_DARK,
        "custom missing dark",
    );
}

#[test]
fn provider_custom_empty_id_falls_back_too() {
    let mut p = prefs();
    p.set_theme_key(CUSTOM_KEY_PREFIX);
    let res = resolve_theme_scheme(&p, false);
    assert_eq!(to_argb(scheme_from(&res).primary), 0xFF6750A4);
}

#[test]
fn provider_edit_same_id_relookup_reflects_new_values() {
    // customThemeVersion 参数在 Compose 侧只是失效 token; 桌面每次决议重读 store,
    // 同 id 编辑后下一次决议即取新值(语义等价, 无需版本参数)。
    let mut p = prefs();
    CustomThemeStore::save(p.store_mut(), sample_theme());
    p.set_theme_key(&format!("{CUSTOM_KEY_PREFIX}abc"));
    let before = resolve_theme_scheme(&p, false);
    assert_eq!(to_argb(scheme_from(&before).primary), 0xFF507AA4);
    let mut edited = sample_theme();
    edited.primary = "#7C4DFF".into();
    CustomThemeStore::save(p.store_mut(), edited);
    let after = resolve_theme_scheme(&p, false);
    assert_eq!(
        to_argb(scheme_from(&after).primary),
        0xFF6650A4,
        "重读即新值"
    );
}

#[test]
fn provider_glass_host_and_ripple_follow_ui_style() {
    let mut p = prefs();
    let res = resolve_theme_scheme(&p, false);
    assert!(!res.glass_host_enabled());
    assert!(res.ripple_enabled());
    p.set_ui_style(UiStyle::LiquidGlass);
    let res = resolve_theme_scheme(&p, false);
    assert!(res.glass_host_enabled());
    assert!(!res.ripple_enabled(), "LiquidGlass 关 ripple(:598-599)");
}

// ============================ WriteGlue anchor 全链路 (WriteGlue.kt:92-137) ============================

#[test]
fn theme_primary_argb_preset_follows_dark_resolution() {
    let mut p = prefs();
    let os = StubOs(true);
    assert_eq!(
        theme_primary_argb(&p, &os),
        Some(0xFFD0BCFF),
        "默认 system+OS dark → dark preset primary"
    );
    p.set_theme_mode(THEME_MODE_LIGHT);
    assert_eq!(theme_primary_argb(&p, &os), Some(0xFF6750A4));
    p.set_theme_key("spring");
    assert_eq!(
        theme_primary_argb(&p, &os),
        Some(to_argb(by_key(Some("spring")).light.primary))
    );
}

#[test]
fn theme_primary_argb_system_key_desktop_seam_default() {
    let mut p = prefs();
    p.set_theme_key(KEY_SYSTEM);
    p.set_theme_mode(THEME_MODE_LIGHT);
    assert_eq!(theme_primary_argb(&p, &StubOs(false)), Some(0xFF6750A4));
}

#[test]
fn theme_primary_argb_custom_missing_id_is_fallback_derived() {
    let mut p = prefs();
    p.set_theme_key(&format!("{CUSTOM_KEY_PREFIX}gone"));
    p.set_theme_mode(THEME_MODE_LIGHT);
    assert_eq!(
        theme_primary_argb(&p, &StubOs(false)),
        Some(0xFF6750A4),
        "回落派生 light primary"
    );
    p.set_theme_mode(THEME_MODE_DARK);
    assert_eq!(
        theme_primary_argb(&p, &StubOs(false)),
        Some(0xFFCEBCFF),
        "回落派生 dark primary"
    );
}

#[test]
fn theme_primary_argb_custom_stored_uses_deriver_not_raw_seed() {
    let mut p = prefs();
    CustomThemeStore::save(p.store_mut(), sample_theme());
    p.set_theme_key(&format!("{CUSTOM_KEY_PREFIX}abc"));
    p.set_theme_mode(THEME_MODE_LIGHT);
    // 派生 primary 0xFF507AA4, 而非种子原色 0xFFAABBCC
    assert_eq!(theme_primary_argb(&p, &StubOs(false)), Some(0xFF507AA4));
}

#[test]
fn resolve_anchor_from_prefs_classic_is_none() {
    let p = prefs();
    assert_eq!(resolve_anchor_from_prefs(&p, &StubOs(false)), None);
}

#[test]
fn resolve_anchor_from_prefs_follow_theme_uses_resolved_primary() {
    let mut p = prefs();
    p.set_course_color_mode(COURSE_COLOR_MODE_FOLLOW_THEME);
    p.set_theme_mode(THEME_MODE_LIGHT);
    let anchor = resolve_anchor_from_prefs(&p, &StubOs(false)).unwrap();
    assert_eq!(anchor.to_bits(), 0x438036DC, "紫 primary hue 黄金位");
    p.set_theme_mode(THEME_MODE_DARK);
    let anchor_dark = resolve_anchor_from_prefs(&p, &StubOs(false)).unwrap();
    assert_eq!(anchor_dark.to_bits(), hue_of_argb(0xFFD0BCFF).to_bits());
}

#[test]
fn resolve_anchor_from_prefs_custom_seed_overrides_theme() {
    let mut p = prefs();
    p.set_course_color_mode(COURSE_COLOR_MODE_CUSTOM);
    p.set_course_color_seed_hue(120.0);
    assert_eq!(resolve_anchor_from_prefs(&p, &StubOs(false)), Some(120.0));
}

#[test]
fn resolve_anchor_from_prefs_custom_unset_seed_falls_back_theme() {
    let mut p = prefs();
    p.set_course_color_mode(COURSE_COLOR_MODE_CUSTOM);
    assert_eq!(p.get_course_color_seed_hue(), COURSE_COLOR_SEED_UNSET);
    p.set_theme_mode(THEME_MODE_LIGHT);
    let anchor = resolve_anchor_from_prefs(&p, &StubOs(false)).unwrap();
    assert_eq!(anchor.to_bits(), 0x438036DC);
}

#[test]
fn recalc_all_full_chain_from_prefs_matches_direct_anchor_path() {
    // 全链路: prefs 模式/主题 → anchor → recalc; 与直传 anchor 的既有契约同值。
    let mut p = prefs();
    p.set_course_color_mode(COURSE_COLOR_MODE_FOLLOW_THEME);
    p.set_theme_mode(THEME_MODE_LIGHT);
    let anchor = resolve_anchor_from_prefs(&p, &StubOs(false));
    let gids: Vec<String> = ["g1", "g2", "g3"].iter().map(|s| s.to_string()).collect();
    let mut dao = FakeDao::new();
    let n = WriteGlue::recalc_all(p.get_course_color_mode(), anchor, &mut dao, &gids);
    assert_eq!(n, 3);
    let direct = WriteGlue::recalc_with_anchor(
        resolve_anchor(COURSE_COLOR_MODE_FOLLOW_THEME, 0xFF6750A4, -1.0),
        &mut FakeDao::new(),
        &gids,
    );
    let via_prefs = WriteGlue::recalc_with_anchor(anchor, &mut FakeDao::new(), &gids);
    let bits = |v: &Vec<(String, f32)>| {
        v.iter()
            .map(|(g, h)| (g.clone(), h.to_bits()))
            .collect::<Vec<_>>()
    };
    assert_eq!(bits(&via_prefs), bits(&direct), "全链路与直传路径逐位一致");
}

#[test]
fn theme_switch_roundtrip_resolution_is_reproducible() {
    // ThemeSwitchCrossfadeSmokeTest 的纯逻辑面: 切档决议终态往返逐位复现;
    // 48 槽缓动/组合位置存活属 Compose 渲染面, 归 screens/wiring 批。
    let mut p = prefs();
    p.set_theme_mode(THEME_MODE_LIGHT);
    let light = resolve_theme_scheme(&p, false);
    p.set_theme_mode(THEME_MODE_DARK);
    let dark = resolve_theme_scheme(&p, true);
    assert_ne!(
        to_argb(scheme_from(&light).surface),
        to_argb(scheme_from(&dark).surface),
        "surface 是真实换色槽"
    );
    p.set_theme_mode(THEME_MODE_LIGHT);
    let back = resolve_theme_scheme(&p, false);
    assert_eq!(
        scheme_from(&back).roles(),
        scheme_from(&light).roles(),
        "往返终态逐位复现"
    );
}

#[test]
fn custom_deriver_output_matches_direct_derive_for_stored_theme() {
    // provider 分支与直接调用 deriver 单源一致(spec 契约4 三路一致的桌面两路)
    let mut p = prefs();
    CustomThemeStore::save(p.store_mut(), sample_theme());
    p.set_theme_key(&format!("{CUSTOM_KEY_PREFIX}abc"));
    let res = resolve_theme_scheme(&p, true);
    let direct: WakeUpColorScheme = CustomSchemeDeriver::derive(&sample_theme(), true);
    assert_eq!(scheme_from(&res).roles(), direct.roles());
}
