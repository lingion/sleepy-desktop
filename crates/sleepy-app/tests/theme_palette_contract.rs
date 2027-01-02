//! Classic M3 色板契约锁 (task shell-2)。
//! 源: 冻结参照树 b356e2349 Theme.kt:48-84(角色声明)/:91-133(映射)/:135-228(默认对+课程探针)、
//! ThemePresets.kt 全文(4 预设各 30 角色 light/dark)。色值断言逐位 u32 ARGB。
//!
//! 角色数事实核定: WakeUpColorScheme 源字段恰为 30 个(brief 写 31, 源为准),
//! 本测试按源全量 30 角色逐位断言, 差异已记录在 task-shell-2-report.md。

use egui::Color32;
use sleepy_app::theme::palette::{
    by_key, dark_course_palette_primary, light_course_palette_primary, to_argb, ColorRole,
    ThemePreset, CUSTOM_KEY_PREFIX, KEY_DEFAULT, KEY_OCEAN, KEY_PEACH, KEY_SLATE, KEY_SPRING,
    KEY_SYSTEM,
};

fn argb(c: Color32) -> u32 {
    to_argb(c)
}

/// (角色, 期望 u32 ARGB), 顺序 = 源字段声明顺序。
const DEFAULT_LIGHT: [(ColorRole, u32); 30] = [
    (ColorRole::Primary, 0xFF6750A4),
    (ColorRole::OnPrimary, 0xFFFFFFFF),
    (ColorRole::PrimaryContainer, 0xFFEADDFF),
    (ColorRole::OnPrimaryContainer, 0xFF21005D),
    (ColorRole::Secondary, 0xFF625B71),
    (ColorRole::OnSecondary, 0xFFFFFFFF),
    (ColorRole::SecondaryContainer, 0xFFE8DEF8),
    (ColorRole::OnSecondaryContainer, 0xFF1D192B),
    (ColorRole::Tertiary, 0xFF7D5260),
    (ColorRole::OnTertiary, 0xFFFFFFFF),
    (ColorRole::TertiaryContainer, 0xFFFFD8E4),
    (ColorRole::OnTertiaryContainer, 0xFF31111D),
    (ColorRole::Background, 0xFFFEF7FF),
    (ColorRole::OnBackground, 0xFF1D1B20),
    (ColorRole::Surface, 0xFFFEF7FF),
    (ColorRole::OnSurface, 0xFF1D1B20),
    (ColorRole::SurfaceVariant, 0xFFE7E0EC),
    (ColorRole::OnSurfaceVariant, 0xFF49454F),
    (ColorRole::SurfaceContainerLowest, 0xFFFFFFFF),
    (ColorRole::SurfaceContainerLow, 0xFFF7F2FA),
    (ColorRole::SurfaceContainer, 0xFFF3EDF7),
    (ColorRole::SurfaceContainerHigh, 0xFFECE6F0),
    (ColorRole::SurfaceContainerHighest, 0xFFE6E0E9),
    (ColorRole::Outline, 0xFF79747E),
    (ColorRole::OutlineVariant, 0xFFCAC4D0),
    (ColorRole::Scrim, 0xFF000000),
    (ColorRole::Error, 0xFFB3261E),
    (ColorRole::OnError, 0xFFFFFFFF),
    (ColorRole::ErrorContainer, 0xFFF9DEDC),
    (ColorRole::OnErrorContainer, 0xFF410E0B),
];

const DEFAULT_DARK: [(ColorRole, u32); 30] = [
    (ColorRole::Primary, 0xFFD0BCFF),
    (ColorRole::OnPrimary, 0xFF381E72),
    (ColorRole::PrimaryContainer, 0xFF4F378B),
    (ColorRole::OnPrimaryContainer, 0xFFEADDFF),
    (ColorRole::Secondary, 0xFFCCC2DC),
    (ColorRole::OnSecondary, 0xFF332D41),
    (ColorRole::SecondaryContainer, 0xFF4A4458),
    (ColorRole::OnSecondaryContainer, 0xFFE8DEF8),
    (ColorRole::Tertiary, 0xFFEFB8C8),
    (ColorRole::OnTertiary, 0xFF492532),
    (ColorRole::TertiaryContainer, 0xFF633B48),
    (ColorRole::OnTertiaryContainer, 0xFFFFD8E4),
    (ColorRole::Background, 0xFF141218),
    (ColorRole::OnBackground, 0xFFE6E0E9),
    (ColorRole::Surface, 0xFF141218),
    (ColorRole::OnSurface, 0xFFE6E0E9),
    (ColorRole::SurfaceVariant, 0xFF49454F),
    (ColorRole::OnSurfaceVariant, 0xFFCAC4D0),
    (ColorRole::SurfaceContainerLowest, 0xFF0F0D13),
    (ColorRole::SurfaceContainerLow, 0xFF1D1B20),
    (ColorRole::SurfaceContainer, 0xFF211F26),
    (ColorRole::SurfaceContainerHigh, 0xFF2B2930),
    (ColorRole::SurfaceContainerHighest, 0xFF36343B),
    (ColorRole::Outline, 0xFF938F99),
    (ColorRole::OutlineVariant, 0xFF49454F),
    (ColorRole::Scrim, 0xFF000000),
    (ColorRole::Error, 0xFFF2B8B5),
    (ColorRole::OnError, 0xFF601410),
    (ColorRole::ErrorContainer, 0xFF8C1D18),
    (ColorRole::OnErrorContainer, 0xFFF9DEDC),
];

const SPRING_LIGHT: [(ColorRole, u32); 30] = [
    (ColorRole::Primary, 0xFF386A20),
    (ColorRole::OnPrimary, 0xFFFFFFFF),
    (ColorRole::PrimaryContainer, 0xFFB7F397),
    (ColorRole::OnPrimaryContainer, 0xFF002200),
    (ColorRole::Secondary, 0xFF55624C),
    (ColorRole::OnSecondary, 0xFFFFFFFF),
    (ColorRole::SecondaryContainer, 0xFFD9E7CC),
    (ColorRole::OnSecondaryContainer, 0xFF131F0F),
    (ColorRole::Tertiary, 0xFF386666),
    (ColorRole::OnTertiary, 0xFFFFFFFF),
    (ColorRole::TertiaryContainer, 0xFFBCEBEB),
    (ColorRole::OnTertiaryContainer, 0xFF002020),
    (ColorRole::Background, 0xFFFCFDF6),
    (ColorRole::OnBackground, 0xFF1A1C18),
    (ColorRole::Surface, 0xFFFCFDF6),
    (ColorRole::OnSurface, 0xFF1A1C18),
    (ColorRole::SurfaceVariant, 0xFFDFE4D7),
    (ColorRole::OnSurfaceVariant, 0xFF43483E),
    (ColorRole::SurfaceContainerLowest, 0xFFFFFFFF),
    (ColorRole::SurfaceContainerLow, 0xFFF6F7F0),
    (ColorRole::SurfaceContainer, 0xFFF0F1EA),
    (ColorRole::SurfaceContainerHigh, 0xFFEAEBE5),
    (ColorRole::SurfaceContainerHighest, 0xFFE4E5DF),
    (ColorRole::Outline, 0xFF74796D),
    (ColorRole::OutlineVariant, 0xFFC4C8BC),
    (ColorRole::Scrim, 0xFF000000),
    (ColorRole::Error, 0xFFBA1A1A),
    (ColorRole::OnError, 0xFFFFFFFF),
    (ColorRole::ErrorContainer, 0xFFFFDAD6),
    (ColorRole::OnErrorContainer, 0xFF410002),
];

const SPRING_DARK: [(ColorRole, u32); 30] = [
    (ColorRole::Primary, 0xFF9CD67D),
    (ColorRole::OnPrimary, 0xFF0A3900),
    (ColorRole::PrimaryContainer, 0xFF1E5109),
    (ColorRole::OnPrimaryContainer, 0xFFB7F397),
    (ColorRole::Secondary, 0xFFBDCBB1),
    (ColorRole::OnSecondary, 0xFF273420),
    (ColorRole::SecondaryContainer, 0xFF3D4B35),
    (ColorRole::OnSecondaryContainer, 0xFFD9E7CC),
    (ColorRole::Tertiary, 0xFFA0CFCF),
    (ColorRole::OnTertiary, 0xFF003737),
    (ColorRole::TertiaryContainer, 0xFF1E4E4E),
    (ColorRole::OnTertiaryContainer, 0xFFBCEBEB),
    (ColorRole::Background, 0xFF1A1C18),
    (ColorRole::OnBackground, 0xFFE3E3DC),
    (ColorRole::Surface, 0xFF1A1C18),
    (ColorRole::OnSurface, 0xFFE3E3DC),
    (ColorRole::SurfaceVariant, 0xFF43483E),
    (ColorRole::OnSurfaceVariant, 0xFFC4C8BC),
    (ColorRole::SurfaceContainerLowest, 0xFF0D0F0C),
    (ColorRole::SurfaceContainerLow, 0xFF22241F),
    (ColorRole::SurfaceContainer, 0xFF262924),
    (ColorRole::SurfaceContainerHigh, 0xFF31332E),
    (ColorRole::SurfaceContainerHighest, 0xFF3C3E39),
    (ColorRole::Outline, 0xFF8E9387),
    (ColorRole::OutlineVariant, 0xFF43483E),
    (ColorRole::Scrim, 0xFF000000),
    (ColorRole::Error, 0xFFFFB4AB),
    (ColorRole::OnError, 0xFF690005),
    (ColorRole::ErrorContainer, 0xFF93000A),
    (ColorRole::OnErrorContainer, 0xFFFFDAD6),
];

const OCEAN_LIGHT: [(ColorRole, u32); 30] = [
    (ColorRole::Primary, 0xFF0061A4),
    (ColorRole::OnPrimary, 0xFFFFFFFF),
    (ColorRole::PrimaryContainer, 0xFFD1E4FF),
    (ColorRole::OnPrimaryContainer, 0xFF001D36),
    (ColorRole::Secondary, 0xFF535F70),
    (ColorRole::OnSecondary, 0xFFFFFFFF),
    (ColorRole::SecondaryContainer, 0xFFD7E3F7),
    (ColorRole::OnSecondaryContainer, 0xFF101C2B),
    (ColorRole::Tertiary, 0xFF6B5778),
    (ColorRole::OnTertiary, 0xFFFFFFFF),
    (ColorRole::TertiaryContainer, 0xFFF2DAFF),
    (ColorRole::OnTertiaryContainer, 0xFF251431),
    (ColorRole::Background, 0xFFFDFCFF),
    (ColorRole::OnBackground, 0xFF1A1C1E),
    (ColorRole::Surface, 0xFFFDFCFF),
    (ColorRole::OnSurface, 0xFF1A1C1E),
    (ColorRole::SurfaceVariant, 0xFFDFE2EB),
    (ColorRole::OnSurfaceVariant, 0xFF43474E),
    (ColorRole::SurfaceContainerLowest, 0xFFFFFFFF),
    (ColorRole::SurfaceContainerLow, 0xFFF7F8FA),
    (ColorRole::SurfaceContainer, 0xFFEEF0F4),
    (ColorRole::SurfaceContainerHigh, 0xFFE8E9EE),
    (ColorRole::SurfaceContainerHighest, 0xFFE2E3E8),
    (ColorRole::Outline, 0xFF73777F),
    (ColorRole::OutlineVariant, 0xFFC3C7CF),
    (ColorRole::Scrim, 0xFF000000),
    (ColorRole::Error, 0xFFBA1A1A),
    (ColorRole::OnError, 0xFFFFFFFF),
    (ColorRole::ErrorContainer, 0xFFFFDAD6),
    (ColorRole::OnErrorContainer, 0xFF410002),
];

const OCEAN_DARK: [(ColorRole, u32); 30] = [
    (ColorRole::Primary, 0xFF9ECAFF),
    (ColorRole::OnPrimary, 0xFF003258),
    (ColorRole::PrimaryContainer, 0xFF00497D),
    (ColorRole::OnPrimaryContainer, 0xFFD1E4FF),
    (ColorRole::Secondary, 0xFFBBC7DB),
    (ColorRole::OnSecondary, 0xFF253140),
    (ColorRole::SecondaryContainer, 0xFF3B4858),
    (ColorRole::OnSecondaryContainer, 0xFFD7E3F7),
    (ColorRole::Tertiary, 0xFFD6BEE4),
    (ColorRole::OnTertiary, 0xFF3B2948),
    (ColorRole::TertiaryContainer, 0xFF523F5F),
    (ColorRole::OnTertiaryContainer, 0xFFF2DAFF),
    (ColorRole::Background, 0xFF1A1C1E),
    (ColorRole::OnBackground, 0xFFE3E2E6),
    (ColorRole::Surface, 0xFF1A1C1E),
    (ColorRole::OnSurface, 0xFFE3E2E6),
    (ColorRole::SurfaceVariant, 0xFF43474E),
    (ColorRole::OnSurfaceVariant, 0xFFC3C7CF),
    (ColorRole::SurfaceContainerLowest, 0xFF0D0F12),
    (ColorRole::SurfaceContainerLow, 0xFF222426),
    (ColorRole::SurfaceContainer, 0xFF26282C),
    (ColorRole::SurfaceContainerHigh, 0xFF313338),
    (ColorRole::SurfaceContainerHighest, 0xFF3C3E43),
    (ColorRole::Outline, 0xFF8D9199),
    (ColorRole::OutlineVariant, 0xFF43474E),
    (ColorRole::Scrim, 0xFF000000),
    (ColorRole::Error, 0xFFFFB4AB),
    (ColorRole::OnError, 0xFF690005),
    (ColorRole::ErrorContainer, 0xFF93000A),
    (ColorRole::OnErrorContainer, 0xFFFFDAD6),
];

const PEACH_LIGHT: [(ColorRole, u32); 30] = [
    (ColorRole::Primary, 0xFF9D4400),
    (ColorRole::OnPrimary, 0xFFFFFFFF),
    (ColorRole::PrimaryContainer, 0xFFFFDBC8),
    (ColorRole::OnPrimaryContainer, 0xFF341000),
    (ColorRole::Secondary, 0xFF765848),
    (ColorRole::OnSecondary, 0xFFFFFFFF),
    (ColorRole::SecondaryContainer, 0xFFFFDBC8),
    (ColorRole::OnSecondaryContainer, 0xFF2B160A),
    (ColorRole::Tertiary, 0xFF636032),
    (ColorRole::OnTertiary, 0xFFFFFFFF),
    (ColorRole::TertiaryContainer, 0xFFE9E4AA),
    (ColorRole::OnTertiaryContainer, 0xFF1E1C00),
    (ColorRole::Background, 0xFFFFFBFF),
    (ColorRole::OnBackground, 0xFF201A17),
    (ColorRole::Surface, 0xFFFFFBFF),
    (ColorRole::OnSurface, 0xFF201A17),
    (ColorRole::SurfaceVariant, 0xFFF4DED4),
    (ColorRole::OnSurfaceVariant, 0xFF52443D),
    (ColorRole::SurfaceContainerLowest, 0xFFFFFFFF),
    (ColorRole::SurfaceContainerLow, 0xFFFFF4ED),
    (ColorRole::SurfaceContainer, 0xFFFCEEE5),
    (ColorRole::SurfaceContainerHigh, 0xFFF6E8DE),
    (ColorRole::SurfaceContainerHighest, 0xFFF0E2D7),
    (ColorRole::Outline, 0xFF85746C),
    (ColorRole::OutlineVariant, 0xFFD7C2B8),
    (ColorRole::Scrim, 0xFF000000),
    (ColorRole::Error, 0xFFBA1A1A),
    (ColorRole::OnError, 0xFFFFFFFF),
    (ColorRole::ErrorContainer, 0xFFFFDAD6),
    (ColorRole::OnErrorContainer, 0xFF410002),
];

const PEACH_DARK: [(ColorRole, u32); 30] = [
    (ColorRole::Primary, 0xFFFFB689),
    (ColorRole::OnPrimary, 0xFF552100),
    (ColorRole::PrimaryContainer, 0xFF783200),
    (ColorRole::OnPrimaryContainer, 0xFFFFDBC8),
    (ColorRole::Secondary, 0xFFE6C0AB),
    (ColorRole::OnSecondary, 0xFF442B1D),
    (ColorRole::SecondaryContainer, 0xFF5D4132),
    (ColorRole::OnSecondaryContainer, 0xFFFFDBC8),
    (ColorRole::Tertiary, 0xFFCCC890),
    (ColorRole::OnTertiary, 0xFF333208),
    (ColorRole::TertiaryContainer, 0xFF4A481D),
    (ColorRole::OnTertiaryContainer, 0xFFE9E4AA),
    (ColorRole::Background, 0xFF201A17),
    (ColorRole::OnBackground, 0xFFECE0DA),
    (ColorRole::Surface, 0xFF201A17),
    (ColorRole::OnSurface, 0xFFECE0DA),
    (ColorRole::SurfaceVariant, 0xFF52443D),
    (ColorRole::OnSurfaceVariant, 0xFFD7C2B8),
    (ColorRole::SurfaceContainerLowest, 0xFF1A120E),
    (ColorRole::SurfaceContainerLow, 0xFF28221E),
    (ColorRole::SurfaceContainer, 0xFF2D2622),
    (ColorRole::SurfaceContainerHigh, 0xFF38312D),
    (ColorRole::SurfaceContainerHighest, 0xFF433C37),
    (ColorRole::Outline, 0xFFA08D84),
    (ColorRole::OutlineVariant, 0xFF52443D),
    (ColorRole::Scrim, 0xFF000000),
    (ColorRole::Error, 0xFFFFB4AB),
    (ColorRole::OnError, 0xFF690005),
    (ColorRole::ErrorContainer, 0xFF93000A),
    (ColorRole::OnErrorContainer, 0xFFFFDAD6),
];

const SLATE_LIGHT: [(ColorRole, u32); 30] = [
    (ColorRole::Primary, 0xFF3F4945),
    (ColorRole::OnPrimary, 0xFFFFFFFF),
    (ColorRole::PrimaryContainer, 0xFFC3D2CD),
    (ColorRole::OnPrimaryContainer, 0xFF00201C),
    (ColorRole::Secondary, 0xFF4F635E),
    (ColorRole::OnSecondary, 0xFFFFFFFF),
    (ColorRole::SecondaryContainer, 0xFFD2E7E0),
    (ColorRole::OnSecondaryContainer, 0xFF0B1D1A),
    (ColorRole::Tertiary, 0xFF3D6373),
    (ColorRole::OnTertiary, 0xFFFFFFFF),
    (ColorRole::TertiaryContainer, 0xFFC0E8FA),
    (ColorRole::OnTertiaryContainer, 0xFF001F29),
    (ColorRole::Background, 0xFFFAFDFB),
    (ColorRole::OnBackground, 0xFF191C1B),
    (ColorRole::Surface, 0xFFFAFDFB),
    (ColorRole::OnSurface, 0xFF191C1B),
    (ColorRole::SurfaceVariant, 0xFFDBE5E1),
    (ColorRole::OnSurfaceVariant, 0xFF3F4945),
    (ColorRole::SurfaceContainerLowest, 0xFFFFFFFF),
    (ColorRole::SurfaceContainerLow, 0xFFF4F6F4),
    (ColorRole::SurfaceContainer, 0xFFEEF1EE),
    (ColorRole::SurfaceContainerHigh, 0xFFE8EBE9),
    (ColorRole::SurfaceContainerHighest, 0xFFE2E5E3),
    (ColorRole::Outline, 0xFF6F7975),
    (ColorRole::OutlineVariant, 0xFFBEC9C4),
    (ColorRole::Scrim, 0xFF000000),
    (ColorRole::Error, 0xFFBA1A1A),
    (ColorRole::OnError, 0xFFFFFFFF),
    (ColorRole::ErrorContainer, 0xFFFFDAD6),
    (ColorRole::OnErrorContainer, 0xFF410002),
];

const SLATE_DARK: [(ColorRole, u32); 30] = [
    (ColorRole::Primary, 0xFFA7C2BD),
    (ColorRole::OnPrimary, 0xFF0E2E29),
    (ColorRole::PrimaryContainer, 0xFF25403C),
    (ColorRole::OnPrimaryContainer, 0xFFC3D2CD),
    (ColorRole::Secondary, 0xFFB6CBC4),
    (ColorRole::OnSecondary, 0xFF213530),
    (ColorRole::SecondaryContainer, 0xFF384B47),
    (ColorRole::OnSecondaryContainer, 0xFFD2E7E0),
    (ColorRole::Tertiary, 0xFFA4CCDE),
    (ColorRole::OnTertiary, 0xFF073542),
    (ColorRole::TertiaryContainer, 0xFF234B5A),
    (ColorRole::OnTertiaryContainer, 0xFFC0E8FA),
    (ColorRole::Background, 0xFF191C1B),
    (ColorRole::OnBackground, 0xFFE0E3E0),
    (ColorRole::Surface, 0xFF191C1B),
    (ColorRole::OnSurface, 0xFFE0E3E0),
    (ColorRole::SurfaceVariant, 0xFF3F4945),
    (ColorRole::OnSurfaceVariant, 0xFFBEC9C4),
    (ColorRole::SurfaceContainerLowest, 0xFF0B0F0E),
    (ColorRole::SurfaceContainerLow, 0xFF212523),
    (ColorRole::SurfaceContainer, 0xFF252927),
    (ColorRole::SurfaceContainerHigh, 0xFF303432),
    (ColorRole::SurfaceContainerHighest, 0xFF3B3F3D),
    (ColorRole::Outline, 0xFF89938F),
    (ColorRole::OutlineVariant, 0xFF3F4945),
    (ColorRole::Scrim, 0xFF000000),
    (ColorRole::Error, 0xFFFFB4AB),
    (ColorRole::OnError, 0xFF690005),
    (ColorRole::ErrorContainer, 0xFF93000A),
    (ColorRole::OnErrorContainer, 0xFFFFDAD6),
];

fn assert_scheme(
    scheme: &sleepy_app::theme::palette::WakeUpColorScheme,
    table: &[(ColorRole, u32); 30],
    label: &str,
) {
    assert_eq!(scheme.roles().len(), 30, "{label}: 角色数必须为源全量 30");
    for (i, (role, expected)) in table.iter().enumerate() {
        assert_eq!(scheme.roles()[i].0, *role, "{label}: 第 {i} 角色顺序漂移");
        assert_eq!(
            argb(scheme.get(*role)),
            *expected,
            "{label}: {role:?} 期望 0x{expected:08X}"
        );
    }
}

#[test]
fn default_light_all_roles_bit_exact() {
    assert_scheme(
        &sleepy_app::theme::palette::light_scheme(),
        &DEFAULT_LIGHT,
        "default/light",
    );
}

#[test]
fn default_dark_all_roles_bit_exact() {
    assert_scheme(
        &sleepy_app::theme::palette::dark_scheme(),
        &DEFAULT_DARK,
        "default/dark",
    );
}

#[test]
fn spring_light_all_roles_bit_exact() {
    assert_scheme(
        &sleepy_app::theme::palette::spring_light(),
        &SPRING_LIGHT,
        "spring/light",
    );
}

#[test]
fn spring_dark_all_roles_bit_exact() {
    assert_scheme(
        &sleepy_app::theme::palette::spring_dark(),
        &SPRING_DARK,
        "spring/dark",
    );
}

#[test]
fn ocean_light_all_roles_bit_exact() {
    assert_scheme(
        &sleepy_app::theme::palette::ocean_light(),
        &OCEAN_LIGHT,
        "ocean/light",
    );
}

#[test]
fn ocean_dark_all_roles_bit_exact() {
    assert_scheme(
        &sleepy_app::theme::palette::ocean_dark(),
        &OCEAN_DARK,
        "ocean/dark",
    );
}

#[test]
fn peach_light_all_roles_bit_exact() {
    assert_scheme(
        &sleepy_app::theme::palette::peach_light(),
        &PEACH_LIGHT,
        "peach/light",
    );
}

#[test]
fn peach_dark_all_roles_bit_exact() {
    assert_scheme(
        &sleepy_app::theme::palette::peach_dark(),
        &PEACH_DARK,
        "peach/dark",
    );
}

#[test]
fn slate_light_all_roles_bit_exact() {
    assert_scheme(
        &sleepy_app::theme::palette::slate_light(),
        &SLATE_LIGHT,
        "slate/light",
    );
}

#[test]
fn slate_dark_all_roles_bit_exact() {
    assert_scheme(
        &sleepy_app::theme::palette::slate_dark(),
        &SLATE_DARK,
        "slate/dark",
    );
}

#[test]
fn preset_keys_and_names_match_source() {
    assert_eq!(KEY_DEFAULT, "default");
    assert_eq!(KEY_SPRING, "spring");
    assert_eq!(KEY_OCEAN, "ocean");
    assert_eq!(KEY_PEACH, "peach");
    assert_eq!(KEY_SLATE, "slate");
    assert_eq!(KEY_SYSTEM, "system");
    assert_eq!(CUSTOM_KEY_PREFIX, "custom:");
    let all = sleepy_app::theme::palette::all();
    assert_eq!(all.len(), 5);
    let keys: Vec<&str> = all.iter().map(|p| p.key).collect();
    assert_eq!(keys, ["default", "spring", "ocean", "peach", "slate"]);
    let names: Vec<String> = all
        .iter()
        .map(|p| sleepy_app::render::strings::resolve_string(p.name))
        .collect();
    assert_eq!(names, ["淡紫", "春绿", "海蓝", "蜜桃粉", "石板灰"]);
}

#[test]
fn by_key_unknown_or_null_falls_back_to_default() {
    for key in [
        None,
        Some(""),
        Some("nope"),
        Some(KEY_SYSTEM),
        Some("custom:abc"),
    ] {
        let p: ThemePreset = by_key(key);
        assert_eq!(p.key, KEY_DEFAULT, "by_key({key:?}) 必须回落 Default");
    }
    assert_eq!(by_key(Some("spring")).key, "spring");
    assert_eq!(by_key(Some("slate")).key, "slate");
}

#[test]
fn default_preset_light_dark_are_the_shared_schemes() {
    let d = by_key(Some(KEY_DEFAULT));
    assert_scheme(&d.light, &DEFAULT_LIGHT, "Default.light");
    assert_scheme(&d.dark, &DEFAULT_DARK, "Default.dark");
}

#[test]
fn course_palette_probe_values_bit_exact() {
    assert_eq!(argb(light_course_palette_primary()), 0xFFEADDFF);
    assert_eq!(argb(dark_course_palette_primary()), 0xFF4F378B);
}

#[test]
fn wake_to_m3_mapping_is_same_name_same_value_identity() {
    // Theme.kt:91-133: 30 角色同名同值直传, 桌面无 M3 ColorScheme 类型,
    // 等价映射 = 恒等。锁全部预设 light/dark 十套逐角色往返不变。
    for p in sleepy_app::theme::palette::all() {
        for (scheme, label) in [(&p.light, "light"), (&p.dark, "dark")] {
            let mapped = sleepy_app::theme::palette::wake_to_m3(scheme);
            for role in ColorRole::ALL {
                assert_eq!(
                    argb(mapped.get(role)),
                    argb(scheme.get(role)),
                    "{} {label} {role:?} 映射必须同名同值",
                    p.key
                );
            }
        }
    }
}
