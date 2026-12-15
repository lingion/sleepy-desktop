//! 自定义主题域契约锁 (task shell-2) — CustomThemeCoreTest / CustomSchemeDeriverTest
//! 逐条移植 + 编辑器纯逻辑契约 + org.json 序列化/解析语义锁。
//! 源: 冻结参照树 b356e2349 data/CustomThemeStore.kt:51-126、
//! ui/theme/CustomSchemeDeriver.kt:32-196、ui/theme/CustomThemeEditorScreen.kt
//! (:100-113 草稿默认 / :283 保存 / :330-355 取色确认 / :566-596 工具函数)。
//! org.json 语义源: Android libcore JSONObject/JSONArray/JSONTokener/JSONStringer/JSON。
//! 色值断言逐位 u32 ARGB; f32 断言 to_bits; 黄金值由 Kotlin/JVM f32 逐位仿真生成。

use sleepy_app::theme::custom::{
    apply_picker_confirm, default_draft, hex_at_hue, parse_hex_channel, random_draft, save_draft,
    surface_preview_hex, CustomSchemeDeriver, CustomTheme, CustomThemeCore, CustomThemeStore,
    EditorRng, DEFAULT_SURFACE_CHROMA, DEFAULT_SURFACE_HUE, KEY_THEMES, PREFS_NAME, ROLE_PRIMARY,
    ROLE_SECONDARY, ROLE_SEED_PRIMARY, ROLE_SURFACE, ROLE_TERTIARY,
};
use sleepy_app::theme::palette::{to_argb, ColorRole, WakeUpColorScheme};
use sleepy_core::prefs::store::{JsonFilePrefs, PrefsStore};

fn sample() -> CustomTheme {
    CustomTheme {
        id: "11111111-2222-3333-4444-555555555555".into(),
        name: "主题 1".into(),
        primary: "#AABBCC".into(),
        secondary: "#112233".into(),
        tertiary: "#445566".into(),
        surface_hue: 265.0,
        surface_chroma: 8.0,
        created_at: 1700000000,
    }
}

fn fake_theme(
    primary: &str,
    secondary: &str,
    tertiary: &str,
    hue: f64,
    chroma: f64,
) -> CustomTheme {
    CustomTheme {
        id: "test".into(),
        name: "test".into(),
        primary: primary.into(),
        secondary: secondary.into(),
        tertiary: tertiary.into(),
        surface_hue: hue,
        surface_chroma: chroma,
        created_at: 0,
    }
}

fn default_fake() -> CustomTheme {
    fake_theme("#7C4DFF", "#546E7A", "#EF6C00", 265.0, 8.0)
}

// ============================ CustomThemeCoreTest 移植 ============================

#[test]
fn core_constants_match_source() {
    assert_eq!(KEY_THEMES, "custom_themes");
    assert_eq!(PREFS_NAME, "custom_themes");
    assert_eq!(DEFAULT_SURFACE_HUE, 265.0);
    assert_eq!(DEFAULT_SURFACE_CHROMA, 8.0);
}

#[test]
fn serialized_json_contains_all_documented_fields() {
    let json = CustomThemeCore::to_json(&[sample()]);
    for field in [
        "id",
        "name",
        "primary",
        "secondary",
        "tertiary",
        "surfaceHue",
        "surfaceChroma",
        "createdAt",
    ] {
        assert!(
            json.contains(&format!("\"{field}\"")),
            "serialized JSON must contain field {field}"
        );
    }
}

#[test]
fn serialized_json_exact_org_json_shape() {
    // org.json numberToString: 整值 double 走 Long.toString 无 ".0";
    // 键序 = put 序; 中文不转义; 紧凑无空白。
    let json = CustomThemeCore::to_json(&[sample()]);
    assert_eq!(
        json,
        "[{\"id\":\"11111111-2222-3333-4444-555555555555\",\"name\":\"主题 1\",\
         \"primary\":\"#AABBCC\",\"secondary\":\"#112233\",\"tertiary\":\"#445566\",\
         \"surfaceHue\":265,\"surfaceChroma\":8,\"createdAt\":1700000000}]"
            .replace("         ", "")
    );
}

#[test]
fn roundtrip_preserves_all_fields() {
    let json = CustomThemeCore::to_json(&[sample()]);
    let parsed = CustomThemeCore::parse(&json);
    assert_eq!(parsed.len(), 1);
    assert_eq!(parsed[0], sample());
}

#[test]
fn roundtrip_multiple_themes_preserves_order() {
    let mut second = sample();
    second.id = "aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee".into();
    second.name = "主题 2".into();
    let json = CustomThemeCore::to_json(&[sample(), second.clone()]);
    let parsed = CustomThemeCore::parse(&json);
    let ids: Vec<&str> = parsed.iter().map(|t| t.id.as_str()).collect();
    assert_eq!(ids, [sample().id, second.id]);
}

#[test]
fn malformed_json_returns_empty_list() {
    assert!(CustomThemeCore::parse("{not json").is_empty());
    assert!(CustomThemeCore::parse("").is_empty());
    assert!(CustomThemeCore::parse("null").is_empty());
    assert!(CustomThemeCore::parse("{\"id\":\"x\"}").is_empty());
}

#[test]
fn bad_rows_skipped_good_rows_kept() {
    let json = r##"[
      {"id":"good-1","name":"好主题","primary":"#AABBCC","secondary":"#112233","tertiary":"#445566","surfaceHue":265.0,"surfaceChroma":8.0,"createdAt":1},
      {"name":"缺 id 的坏行","primary":"#FFFFFF","secondary":"#FFFFFF","tertiary":"#FFFFFF","surfaceHue":0.0,"surfaceChroma":0.0,"createdAt":2},
      {"id":"good-2","name":"也好","primary":"#000001","secondary":"#000002","tertiary":"#000003","surfaceHue":120.0,"surfaceChroma":4.0,"createdAt":3}
    ]"##;
    let parsed = CustomThemeCore::parse(json);
    let ids: Vec<&str> = parsed.iter().map(|t| t.id.as_str()).collect();
    assert_eq!(ids, ["good-1", "good-2"]);
}

#[test]
fn missing_optional_fields_fall_back_to_defaults() {
    let json = r##"[{"id":"minimal","name":"M","primary":"#AABBCC","secondary":"#112233","tertiary":"#445566"}]"##;
    let parsed = CustomThemeCore::parse(json);
    assert_eq!(parsed.len(), 1);
    let t = &parsed[0];
    assert_eq!(t.surface_hue, 265.0);
    assert_eq!(t.surface_chroma, 8.0);
    assert_eq!(t.created_at, 0);
}

#[test]
fn missing_string_fields_fall_back_to_documented_defaults() {
    let parsed = CustomThemeCore::parse(r#"[{"id":"x"}]"#);
    assert_eq!(parsed.len(), 1);
    let t = &parsed[0];
    assert_eq!(t.name, "");
    assert_eq!(t.primary, "#6750A4");
    assert_eq!(t.secondary, "#625B71");
    assert_eq!(t.tertiary, "#7D5260");
}

#[test]
fn upsert_existing_id_replaces_in_place() {
    let mut list = vec![sample()];
    let mut renamed = sample();
    renamed.name = "改名了".into();
    renamed.secondary = "#999999".into();
    CustomThemeCore::upsert(&mut list, renamed);
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].name, "改名了");
    assert_eq!(list[0].secondary, "#999999");
}

#[test]
fn upsert_new_id_appends() {
    let mut list: Vec<CustomTheme> = Vec::new();
    CustomThemeCore::upsert(&mut list, sample());
    assert_eq!(list, vec![sample()]);
}

#[test]
fn delete_removes_only_target_id() {
    let mut other = sample();
    other.id = "other-id".into();
    let mut list = vec![sample(), other.clone()];
    assert!(CustomThemeCore::delete(&mut list, &sample().id));
    assert_eq!(list, vec![other]);
}

#[test]
fn delete_unknown_id_returns_false_and_mutates_nothing() {
    let mut list = vec![sample()];
    assert!(CustomThemeCore::get_by_id(&list, "missing").is_none());
    assert!(!CustomThemeCore::delete(&mut list, "missing"));
    assert_eq!(list, vec![sample()]);
}

#[test]
fn get_by_id_finds_exact_match() {
    let mut other = sample();
    other.id = "other-id".into();
    let list = vec![sample(), other.clone()];
    assert_eq!(
        CustomThemeCore::get_by_id(&list, &sample().id),
        Some(sample())
    );
    assert_eq!(CustomThemeCore::get_by_id(&list, "other-id"), Some(other));
}

#[test]
fn get_by_id_empty_list_returns_none() {
    assert!(CustomThemeCore::get_by_id(&[], &sample().id).is_none());
}

// ============================ org.json 语义锁 ============================

#[test]
fn org_json_numeric_id_coerces_via_string_value_of() {
    // JSON.toString: 非 String 非 null → String.valueOf; Int → 十进制。
    let parsed = CustomThemeCore::parse(r#"[{"id":123}]"#);
    assert_eq!(parsed.len(), 1);
    assert_eq!(parsed[0].id, "123");
}

#[test]
fn org_json_null_id_becomes_literal_null_string_and_row_survives() {
    // JSONObject.NULL 非 Java null: String.valueOf(NULL)="null" → 非空白 → 行保留(源语义)。
    let parsed = CustomThemeCore::parse(r#"[{"id":null}]"#);
    assert_eq!(parsed.len(), 1);
    assert_eq!(parsed[0].id, "null");
}

#[test]
fn org_json_double_name_formats_java_style() {
    let parsed = CustomThemeCore::parse(
        r#"[{"id":"x","name":265.0},{"id":"y","name":265},{"id":"z","name":true}]"#,
    );
    assert_eq!(parsed[0].name, "265.0");
    assert_eq!(parsed[1].name, "265");
    assert_eq!(parsed[2].name, "true");
}

#[test]
fn org_json_double_scientific_format_thresholds() {
    // Java Double.toString: |d|>=1e7 或 <1e-3 走科学计数 "x.yEn"。
    let parsed = CustomThemeCore::parse(r#"[{"id":"a","name":1e7},{"id":"b","name":0.0001}]"#);
    assert_eq!(parsed[0].name, "1.0E7");
    assert_eq!(parsed[1].name, "1.0E-4");
}

#[test]
fn org_json_opt_double_coerces_strings_and_numbers() {
    let parsed = CustomThemeCore::parse(
        r#"[{"id":"a","surfaceHue":"120.5"},{"id":"b","surfaceHue":90},{"id":"c","surfaceHue":"abc"},{"id":"d","surfaceHue":"NaN"}]"#,
    );
    assert_eq!(parsed[0].surface_hue, 120.5);
    assert_eq!(parsed[1].surface_hue, 90.0);
    assert_eq!(parsed[2].surface_hue, 265.0); // 解析失败落默认
    assert!(parsed[3].surface_hue.is_nan()); // Double.valueOf("NaN") 成功 → NaN 原样保留(源缺陷语义)
}

#[test]
fn org_json_opt_long_coerces_via_double_narrowing() {
    let parsed = CustomThemeCore::parse(
        r#"[{"id":"a","createdAt":"42"},{"id":"b","createdAt":3.9},{"id":"c","createdAt":-3.9},{"id":"d","createdAt":"abc"}]"#,
    );
    assert_eq!(parsed[0].created_at, 42);
    assert_eq!(parsed[1].created_at, 3); // (long)double 向零截断
    assert_eq!(parsed[2].created_at, -3);
    assert_eq!(parsed[3].created_at, 0);
}

#[test]
fn org_json_hex_and_octal_literals() {
    // readLiteral: 无 '.' → 0x 前缀 16 进制 / 前导 0 八进制; 八进制非法数字回落 Double。
    let parsed = CustomThemeCore::parse(
        r#"[{"id":"a","surfaceHue":0x10},{"id":"b","surfaceHue":010},{"id":"c","surfaceHue":08}]"#,
    );
    assert_eq!(parsed[0].surface_hue, 16.0);
    assert_eq!(parsed[1].surface_hue, 8.0);
    assert_eq!(parsed[2].surface_hue, 8.0); // "08" 八进制失败 → Double.valueOf("08")=8.0
}

#[test]
fn org_json_comments_and_unquoted_strings_tolerated() {
    let parsed =
        CustomThemeCore::parse("[// line comment\n{\"id\":\"x\",primary:garbage} /* block */ ]");
    assert_eq!(parsed.len(), 1);
    assert_eq!(parsed[0].primary, "garbage");
}

#[test]
fn org_json_trailing_separator_yields_null_row_skipped() {
    let parsed = CustomThemeCore::parse(r#"[{"id":"a"},]"#);
    assert_eq!(parsed.len(), 1);
    assert_eq!(parsed[0].id, "a");
}

#[test]
fn org_json_non_object_rows_skipped() {
    assert!(CustomThemeCore::parse("[1,2,\"s\",null]").is_empty());
}

#[test]
fn org_json_negative_zero_serializes_minus_zero() {
    let mut t = sample();
    t.surface_hue = -0.0;
    let json = CustomThemeCore::to_json(&[t]);
    assert!(json.contains("\"surfaceHue\":-0,"), "got {json}");
    // 回读 "-0" → Long.parseLong=0 → 正零(源不对称语义保留)
    let parsed = CustomThemeCore::parse(&json);
    assert_eq!(parsed[0].surface_hue.to_bits(), 0.0f64.to_bits());
}

#[test]
fn org_json_fractional_double_keeps_fraction() {
    let mut t = sample();
    t.surface_hue = 265.5;
    t.surface_chroma = 0.08;
    let json = CustomThemeCore::to_json(&[t]);
    assert!(json.contains("\"surfaceHue\":265.5,"), "got {json}");
    assert!(json.contains("\"surfaceChroma\":0.08,"), "got {json}");
    let parsed = CustomThemeCore::parse(&json);
    assert_eq!(parsed[0].surface_hue, 265.5);
    assert_eq!(parsed[0].surface_chroma, 0.08);
}

#[test]
fn org_json_string_escaping_rules() {
    // JSONStringer.string: " \ / 反斜杠转义; \t\b\n\r\f 短式; 其余 <=0x1F → \u%04x 小写。
    let mut t = sample();
    t.name = "a\"b\\c/d\te\u{8}f\ng\rh\u{c}i\u{1}j".into();
    let json = CustomThemeCore::to_json(&[t.clone()]);
    assert!(
        json.contains(r#""name":"a\"b\\c\/d\te\bf\ng\rh\fi\u0001j""#),
        "got {json}"
    );
    let parsed = CustomThemeCore::parse(&json);
    assert_eq!(parsed[0].name, t.name);
}

#[test]
#[should_panic]
fn to_json_rejects_nan_like_org_json_check_double() {
    let mut t = sample();
    t.surface_hue = f64::NAN;
    CustomThemeCore::to_json(&[t]); // JSON.checkDouble 抛 JSONException 对位
}

// ============================ Store 门面 (PrefsStore 注入) ============================

#[test]
fn store_save_and_get_all_roundtrip() {
    let mut prefs = JsonFilePrefs::in_memory();
    assert!(CustomThemeStore::get_all(&prefs).is_empty());
    CustomThemeStore::save(&mut prefs, sample());
    let all = CustomThemeStore::get_all(&prefs);
    assert_eq!(all, vec![sample()]);
    assert_eq!(
        prefs.get_string_opt(KEY_THEMES).as_deref(),
        Some(CustomThemeCore::to_json(&[sample()]).as_str())
    );
}

#[test]
fn store_save_upserts_by_id() {
    let mut prefs = JsonFilePrefs::in_memory();
    CustomThemeStore::save(&mut prefs, sample());
    let mut renamed = sample();
    renamed.name = "新名".into();
    CustomThemeStore::save(&mut prefs, renamed.clone());
    assert_eq!(CustomThemeStore::get_all(&prefs), vec![renamed.clone()]);
    assert_eq!(
        CustomThemeStore::get_by_id(&prefs, &sample().id),
        Some(renamed)
    );
}

#[test]
fn store_delete_unknown_does_not_write() {
    let mut prefs = JsonFilePrefs::in_memory();
    CustomThemeStore::save(&mut prefs, sample());
    let before = prefs.get_string_opt(KEY_THEMES);
    assert!(!CustomThemeStore::delete(&mut prefs, "missing"));
    assert_eq!(prefs.get_string_opt(KEY_THEMES), before);
    assert!(CustomThemeStore::delete(&mut prefs, &sample().id));
    assert!(CustomThemeStore::get_all(&prefs).is_empty());
}

#[test]
fn store_corrupt_document_loads_empty() {
    let mut prefs = JsonFilePrefs::in_memory();
    prefs.put_string(KEY_THEMES, "{corrupt");
    assert!(CustomThemeStore::get_all(&prefs).is_empty());
    assert!(CustomThemeStore::get_by_id(&prefs, "x").is_none());
}

// ============================ CustomSchemeDeriverTest 移植 ============================

const DERIVED_DEFAULT_LIGHT: [(ColorRole, u32); 30] = [
    (ColorRole::Primary, 0xFF6650A4),
    (ColorRole::OnPrimary, 0xFFFFFFFF),
    (ColorRole::PrimaryContainer, 0xFFE6DDFF),
    (ColorRole::OnPrimaryContainer, 0xFF19005D),
    (ColorRole::Secondary, 0xFF5B6A71),
    (ColorRole::OnSecondary, 0xFFFFFFFF),
    (ColorRole::SecondaryContainer, 0xFFDEF0F8),
    (ColorRole::OnSecondaryContainer, 0xFF19252B),
    (ColorRole::Tertiary, 0xFF7D6552),
    (ColorRole::OnTertiary, 0xFFFFFFFF),
    (ColorRole::TertiaryContainer, 0xFFFFEAD8),
    (ColorRole::OnTertiaryContainer, 0xFF311F11),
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

const DERIVED_DEFAULT_DARK: [(ColorRole, u32); 30] = [
    (ColorRole::Primary, 0xFFCEBCFF),
    (ColorRole::OnPrimary, 0xFF000000),
    (ColorRole::PrimaryContainer, 0xFF4D378B),
    (ColorRole::OnPrimaryContainer, 0xFFE6DDFF),
    (ColorRole::Secondary, 0xFFC2D4DC),
    (ColorRole::OnSecondary, 0xFF000000),
    (ColorRole::SecondaryContainer, 0xFF445258),
    (ColorRole::OnSecondaryContainer, 0xFFDEF0F8),
    (ColorRole::Tertiary, 0xFFEFD1B8),
    (ColorRole::OnTertiary, 0xFF000000),
    (ColorRole::TertiaryContainer, 0xFF634D3B),
    (ColorRole::OnTertiaryContainer, 0xFFFFEAD8),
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

fn lum(c: egui::Color32) -> f32 {
    let [r, g, b, _] = c.to_array();
    0.299 * (r as f32 / 255.0) + 0.587 * (g as f32 / 255.0) + 0.114 * (b as f32 / 255.0)
}

fn probe_hue(c: egui::Color32) -> f32 {
    // 测试探针与安卓 CustomSchemeDeriverTest.hueOf 同式(1e-6 阈值, 负值 +360 一次)。
    let [r, g, b, _] = c.to_array();
    let (r, g, b) = (r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    if d < 1e-6 {
        return 0.0;
    }
    let h = if max == r {
        60.0 * (((g - b) / d) % 6.0)
    } else if max == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    if h < 0.0 {
        h + 360.0
    } else {
        h
    }
}

#[test]
fn derive_default_theme_light_all_roles_bit_exact() {
    let scheme = CustomSchemeDeriver::derive(&default_fake(), false);
    assert_scheme(&scheme, &DERIVED_DEFAULT_LIGHT, "derive/default/light");
}

#[test]
fn derive_default_theme_dark_all_roles_bit_exact() {
    let scheme = CustomSchemeDeriver::derive(&default_fake(), true);
    assert_scheme(&scheme, &DERIVED_DEFAULT_DARK, "derive/default/dark");
}

fn assert_scheme_healthy(scheme: &WakeUpColorScheme, label: &str) {
    for (role, c) in scheme.roles() {
        let [r, g, b, _] = c.to_array();
        let _ = (r, g, b); // Color32 通道天然 0..=255 非 NaN; 锁全角色可取且 alpha 不透明
        assert_eq!(c.a(), 255, "{label}: {role:?} 派生色必须不透明");
    }
}

#[test]
fn derive_never_crashes_on_extreme_seed_colors() {
    for seed in [
        "#000000", "#FFFFFF", "#FF0000", "#00FF00", "#0000FF", "#7C4DFF", "garbage", "", "#FFF",
        "#12",
    ] {
        let t = fake_theme(seed, seed, seed, 265.0, 8.0);
        assert_scheme_healthy(
            &CustomSchemeDeriver::derive(&t, false),
            &format!("light/{seed}"),
        );
        assert_scheme_healthy(
            &CustomSchemeDeriver::derive(&t, true),
            &format!("dark/{seed}"),
        );
    }
}

#[test]
fn derive_never_crashes_on_extreme_surface_tendency() {
    for (hue, chroma) in [(0.0, 0.0), (360.0, 100.0), (-40.0, -5.0)] {
        let t = fake_theme("#7C4DFF", "#546E7A", "#EF6C00", hue, chroma);
        assert_scheme_healthy(
            &CustomSchemeDeriver::derive(&t, false),
            &format!("light/hue={hue}"),
        );
        assert_scheme_healthy(
            &CustomSchemeDeriver::derive(&t, true),
            &format!("dark/hue={hue}"),
        );
    }
}

#[test]
fn error_family_copies_template_exactly() {
    let light = CustomSchemeDeriver::derive(&default_fake(), false);
    let dark = CustomSchemeDeriver::derive(&default_fake(), true);
    let tl = sleepy_app::theme::palette::light_scheme();
    let td = sleepy_app::theme::palette::dark_scheme();
    for role in [
        ColorRole::Error,
        ColorRole::OnError,
        ColorRole::ErrorContainer,
        ColorRole::OnErrorContainer,
    ] {
        assert_eq!(to_argb(light.get(role)), to_argb(tl.get(role)));
        assert_eq!(to_argb(dark.get(role)), to_argb(td.get(role)));
    }
}

#[test]
fn scrim_copies_template_exactly() {
    assert_eq!(
        to_argb(CustomSchemeDeriver::derive(&default_fake(), false).scrim),
        to_argb(sleepy_app::theme::palette::light_scheme().scrim)
    );
    assert_eq!(
        to_argb(CustomSchemeDeriver::derive(&default_fake(), true).scrim),
        to_argb(sleepy_app::theme::palette::dark_scheme().scrim)
    );
}

#[test]
fn dark_primary_container_is_darker_than_light() {
    let light = CustomSchemeDeriver::derive(&default_fake(), false);
    let dark = CustomSchemeDeriver::derive(&default_fake(), true);
    assert!(lum(dark.primary_container) < lum(light.primary_container));
    assert!(lum(dark.surface) < lum(light.surface));
}

#[test]
fn primary_hue_follows_seed_hue() {
    let red = CustomSchemeDeriver::derive(
        &fake_theme("#E53935", "#546E7A", "#EF6C00", 265.0, 8.0),
        false,
    );
    let h = probe_hue(red.primary);
    assert!(
        h < 30.0 || h > 330.0,
        "red seed should stay red-ish, got {h}"
    );
    let green = CustomSchemeDeriver::derive(
        &fake_theme("#43A047", "#546E7A", "#EF6C00", 265.0, 8.0),
        false,
    );
    let g = probe_hue(green.primary);
    assert!(
        (90.0..=150.0).contains(&g),
        "green seed should stay green-ish, got {g}"
    );
}

#[test]
fn on_primary_contrasts_with_derived_primary() {
    let light = CustomSchemeDeriver::derive(&default_fake(), false);
    assert!(lum(light.primary) < 0.5 && lum(light.on_primary) > 0.5);
    let dark = CustomSchemeDeriver::derive(&default_fake(), true);
    assert!(lum(dark.primary) > 0.5 && lum(dark.on_primary) < 0.5);
}

#[test]
fn achromatic_seed_derives_template_luminance_structure() {
    let for_white = CustomSchemeDeriver::derive(
        &fake_theme("#FFFFFF", "#546E7A", "#EF6C00", 265.0, 8.0),
        false,
    );
    let for_black = CustomSchemeDeriver::derive(
        &fake_theme("#000000", "#546E7A", "#EF6C00", 265.0, 8.0),
        false,
    );
    let tmpl = lum(sleepy_app::theme::palette::light_scheme().primary);
    assert!((lum(for_white.primary) - tmpl).abs() < 0.2);
    assert!((lum(for_black.primary) - tmpl).abs() < 0.2);
}

#[test]
fn surface_family_uses_surface_tendency_not_primary_seed() {
    let t = fake_theme("#E53935", "#546E7A", "#EF6C00", 120.0, 10.0);
    let surface = CustomSchemeDeriver::derive(&t, false).surface;
    let h = probe_hue(surface);
    assert!(
        !(h < 30.0 || h > 330.0),
        "surface must not inherit red hue, got {h}"
    );
}

#[test]
fn both_modes_share_seed_theme_but_differ_in_brightness() {
    let light = CustomSchemeDeriver::derive(&default_fake(), false);
    let dark = CustomSchemeDeriver::derive(&default_fake(), true);
    assert_ne!(light.roles(), dark.roles());
    assert!(lum(dark.background) < 0.5);
    assert!(lum(light.background) > 0.5);
}

// ============================ 派生引擎探针逐位锁 ============================

#[test]
fn trim_treats_file_separators_1c_1f_as_whitespace() {
    // JDK Character.isWhitespace 对 U+001C..U+001F 返回 true(Kotlin trim 剥除);
    // Rust White_Space 不含它们, 判定式必须显式覆盖(与 core format 同口径)。
    assert_eq!(
        CustomSchemeDeriver::parse_hex_argb(" #6750A4\u{1C}"),
        Some(0xFF6750A4)
    );
    assert_eq!(
        CustomSchemeDeriver::parse_hex_argb("\u{1F}#6750A4\u{1E}"),
        Some(0xFF6750A4)
    );
}

#[test]
fn nel_0085_is_not_whitespace_for_blank_checks() {
    // Java isWhitespace 排除 NEL U+0085: 包裹 NEL 的 id 非 blank,
    // 主题 id 存取与 save_draft 均不得当空白处理。
    // 纯 NEL id 是判别点: Java 口径非 blank(保留), Rust White_Space 口径误判 blank(被换/被跳)。
    let nel_id = "\u{85}";
    let mut draft = sample();
    draft.id = nel_id.to_string();
    let saved = save_draft(&draft, &|| "SHOULD-NOT-BE-USED".to_string());
    assert_eq!(saved.id, nel_id, "NEL 包裹 id 非 blank, 不注入 UUID");
    let json = CustomThemeCore::to_json(std::slice::from_ref(&saved));
    let parsed = CustomThemeCore::parse(&json);
    assert_eq!(parsed, vec![saved], "NEL id 行不得被 blank 过滤跳过");
}

#[test]
fn trim_treats_figure_space_and_narrow_nbsp_as_whitespace() {
    // isSpaceChar 对全部 Zs 为 true: U+2007/U+202F 经并集应为空白。
    // U+202F 用例是回归证明 — ca877d0 旧实现 true, Fix round 1 误改 false, 本轮修回。
    assert_eq!(
        CustomSchemeDeriver::parse_hex_argb("\u{202F}#6750A4\u{202F}"),
        Some(0xFF6750A4)
    );
    assert_eq!(
        CustomSchemeDeriver::parse_hex_argb("\u{2007}#6750A4\u{2007}"),
        Some(0xFF6750A4)
    );
    // 纯 202F/2007 id 非 blank 之外: 应 blank → save_draft 注入 UUID, parse 跳行
    let mut draft = sample();
    draft.id = "\u{202F}".to_string();
    let saved = save_draft(&draft, &|| "INJECTED".to_string());
    assert_eq!(
        saved.id, "INJECTED",
        "纯 NARROW NBSP id 应 blank 被注入 UUID"
    );
    let mut other = sample();
    other.id = "\u{2007}".to_string();
    let json = CustomThemeCore::to_json(&[sample(), other]);
    let parsed = CustomThemeCore::parse(&json);
    assert_eq!(
        parsed,
        vec![sample()],
        "纯 FIGURE SPACE id 行应 blank 被跳过"
    );
}

#[test]
fn parse_hex_valid_and_invalid_cases() {
    for (hex, expected) in [
        ("#7C4DFF", Some(0xFF7C4DFFu32)),
        ("#546E7A", Some(0xFF546E7A)),
        ("#EF6C00", Some(0xFFEF6C00)),
        ("#808080", Some(0xFF808080)),
        ("garbage", None),
        ("", None),
        ("#FFF", None),
        ("#12", None),
        (" #-7C4DFF ", None), // trim 后仍含内部空格 → toLong 失败
        ("#FF7C4DFF", Some(0xFF7C4DFF)),
    ] {
        assert_eq!(
            CustomSchemeDeriver::parse_hex_argb(hex),
            expected,
            "parse_hex({hex:?})"
        );
    }
    // Long.parseLong 带符号 + toInt 截断: "#-00001"(7 字符, 6 位 body 含符号) → -1L → 0xFF000000 or → toInt = 0xFFFFFFFF
    assert_eq!(
        CustomSchemeDeriver::parse_hex_argb("#-00001"),
        Some(0xFFFFFFFF)
    );
    // 8 位 body 带 alpha 原样保留
    assert_eq!(
        CustomSchemeDeriver::parse_hex_argb("#807C4DFF"),
        Some(0x807C4DFF)
    );
    // Kotlin trim 去首尾空白
    assert_eq!(
        CustomSchemeDeriver::parse_hex_argb("  #7C4DFF\t"),
        Some(0xFF7C4DFF)
    );
    // 不透明路径 Color32 往返逐位
    assert_eq!(
        to_argb(CustomSchemeDeriver::parse_hex("#7C4DFF").unwrap()),
        0xFF7C4DFF
    );
}

#[test]
fn rgb_to_hsv_clamps_and_branch_goldens() {
    let (h, s, v) = CustomSchemeDeriver::rgb_to_hsv(124.0 / 255.0, 77.0 / 255.0, 255.0 / 255.0);
    assert_eq!(h.to_bits(), 0x437FD7BA);
    assert_eq!(s.to_bits(), 0x3F32B2B2);
    assert_eq!(v.to_bits(), 0x3F800000);
    let (h, s, v) = CustomSchemeDeriver::rgb_to_hsv(0.5, 0.5, 0.5);
    assert_eq!((h.to_bits(), s.to_bits(), v.to_bits()), (0, 0, 0x3F000000));
    // 越界输入: max/min 各自钳位后比较原始 r/g/b — else 分支可产出 h>360(源语义, 不归一)
    let (h, s, v) = CustomSchemeDeriver::rgb_to_hsv(2.0, -1.0, 0.5);
    assert_eq!(h.to_bits(), 0x43D20000); // 420.0
    assert_eq!(s.to_bits(), 0x3F800000);
    assert_eq!(v.to_bits(), 0x3F800000);
    let (h, s, v) = CustomSchemeDeriver::rgb_to_hsv(0.0, 0.0, 0.0);
    assert_eq!((h.to_bits(), s.to_bits(), v.to_bits()), (0, 0, 0));
}

#[test]
fn hsv_to_color_round_to_int_goldens() {
    for (h, s, v, expected) in [
        (265.0f32, 0.08f32, 0.92f32, 0xFFE0D8EBu32),
        (0.0, 1.0, 1.0, 0xFFFF0000),
        (120.0, 1.0, 0.5, 0xFF008000),
        (-40.0, 0.55, 0.50, 0xFF803968),
        (400.0, 0.45, 0.45, 0xFF73623F),
        (f32::NAN, 0.5, 0.5, 0xFF804040), // normalizeHue(NaN)→0
    ] {
        assert_eq!(
            to_argb(CustomSchemeDeriver::hsv_to_color(h, s, v)),
            expected,
            "hsv({h},{s},{v})"
        );
    }
}

#[test]
fn normalize_hue_double_semantics_bit_exact() {
    for (h, bits) in [
        (-40.0f64, 0x43A00000u32), // 320
        (360.0, 0x00000000),
        (725.0, 0x40A00000), // 5
        (0.0, 0x00000000),
        (-0.0, 0x80000000), // 负零保留(m<0 为 false, 不 +360)
        (f64::NAN, 0x00000000),
        (f64::INFINITY, 0x00000000),
    ] {
        assert_eq!(
            CustomSchemeDeriver::normalize_hue(h).to_bits(),
            bits,
            "normalize_hue({h})"
        );
    }
}

#[test]
fn hue_of_seed_and_hue_of_thresholds() {
    // hueOf: s<1e-4 → None; 纯灰 s=0 → None
    assert!(CustomSchemeDeriver::hue_of(egui::Color32::from_rgb(0x80, 0x80, 0x80)).is_none());
    let h = CustomSchemeDeriver::hue_of(egui::Color32::from_rgb(0x7C, 0x4D, 0xFF)).unwrap();
    assert_eq!(h.to_bits(), 0x437FD7BA);
    // hueOrFallback(默认紫 6750A4): s>=0.02 → h=256.4285583496094
    // 经 derive 全表已锁; 此处锁 achromatic 种子回退后 primary 与模板同相。
    let t = fake_theme("#FFFFFF", "#FFFFFF", "#FFFFFF", 265.0, 8.0);
    let scheme = CustomSchemeDeriver::derive(&t, false);
    assert_eq!(to_argb(scheme.primary), 0xFF6750A4); // 回退模板相 + 模板 S/V = 模板原色
}

// ============================ 编辑器纯逻辑契约 ============================

#[test]
fn default_draft_matches_source_defaults() {
    let d = default_draft(3, 1_700_000_123_456);
    assert_eq!(d.id, "");
    assert_eq!(d.name, "主题 3");
    assert_eq!(d.primary, "#7C4DFF");
    assert_eq!(d.secondary, "#546E7A");
    assert_eq!(d.tertiary, "#EF6C00");
    assert_eq!(d.surface_hue, 265.0);
    assert_eq!(d.surface_chroma, 8.0);
    assert_eq!(d.created_at, 1_700_000_123); // millis/1000 Long 除法向零截断
    assert_eq!(default_draft(1, -1500).created_at, -1);
}

#[test]
fn parse_hex_channel_returns_raw_0_255_floats_defect_preserved() {
    // 源缺陷: 返回 0-255 原始浮点喂给 rgbToHsv(0-1 域), 钳位后产生退化 HSV。
    assert_eq!(parse_hex_channel("#7C4DFF", 0), 124.0);
    assert_eq!(parse_hex_channel("#7C4DFF", 2), 77.0);
    assert_eq!(parse_hex_channel("#7C4DFF", 4), 255.0);
    assert_eq!(parse_hex_channel("7C4DFF", 0), 124.0); // removePrefix 无 # 也成立
    assert_eq!(parse_hex_channel("#12", 4), 0.0); // 长度不足回退 0
    assert_eq!(parse_hex_channel("#GGHHII", 0), 0.0); // 非法 hex 回退 0
    assert_eq!(parse_hex_channel("#-10000", 0), -1.0); // toIntOrNull 接受符号(源语义)
}

#[test]
fn picker_seed_primary_generates_family_with_defect_hue() {
    // "#7C4DFF" 经缺陷通道 → hsv(0,0,1) → seedHue=0 → secondary=hexAtHue(40,.45,.45),
    // tertiary=hexAtHue(-40,.55,.50), surfaceHue=0, chroma=8。
    let d = apply_picker_confirm(&default_draft(1, 0), ROLE_SEED_PRIMARY, "#7C4DFF");
    assert_eq!(d.primary, "#7C4DFF");
    assert_eq!(d.secondary, "#73623F");
    assert_eq!(d.tertiary, "#803968");
    assert_eq!(d.surface_hue, 0.0);
    assert_eq!(d.surface_chroma, 8.0);
    // "#00FF00": g=255 钳到 1, r/b=0 → max==g 分支 h=60*(0-0+2)? 实算 h=-14700 → normalize→60
    let d = apply_picker_confirm(&default_draft(1, 0), ROLE_SEED_PRIMARY, "#00FF00");
    assert_eq!(d.surface_hue, 60.0);
    assert_eq!(d.secondary, "#50733F");
    assert_eq!(d.tertiary, "#805139");
}

#[test]
fn picker_single_role_copies_hex_only() {
    let base = default_draft(1, 0);
    let d = apply_picker_confirm(&base, ROLE_PRIMARY, "#123456");
    assert_eq!(d.primary, "#123456");
    assert_eq!(d.secondary, base.secondary);
    assert_eq!(d.tertiary, base.tertiary);
    assert_eq!(d.surface_hue, base.surface_hue);
    let d = apply_picker_confirm(&base, ROLE_SECONDARY, "#223344");
    assert_eq!(d.secondary, "#223344");
    assert_eq!(d.primary, base.primary);
    let d = apply_picker_confirm(&base, ROLE_TERTIARY, "#334455");
    assert_eq!(d.tertiary, "#334455");
}

#[test]
fn picker_surface_takes_hue_and_clamps_chroma_to_4_12() {
    let mut base = default_draft(1, 0);
    base.surface_chroma = 2.0;
    let d = apply_picker_confirm(&base, ROLE_SURFACE, "#00FF00");
    assert_eq!(d.surface_hue, 60.0);
    assert_eq!(d.surface_chroma, 4.0);
    base.surface_chroma = 20.0;
    let d = apply_picker_confirm(&base, ROLE_SURFACE, "#00FF00");
    assert_eq!(d.surface_chroma, 12.0);
    base.surface_chroma = 8.0;
    let d = apply_picker_confirm(&base, ROLE_SURFACE, "#00FF00");
    assert_eq!(d.surface_chroma, 8.0);
    assert_eq!(d.primary, base.primary); // 表面选择不改种子色
}

#[test]
fn picker_unknown_role_leaves_draft_unchanged() {
    let base = default_draft(1, 0);
    assert_eq!(apply_picker_confirm(&base, "nope", "#FFFFFF"), base);
}

#[test]
fn hex_at_hue_truncating_format_goldens() {
    assert_eq!(hex_at_hue(40.0, 0.45, 0.45), "#73623F");
    assert_eq!(hex_at_hue(-40.0, 0.55, 0.50), "#803968");
    assert_eq!(hex_at_hue(200.0, 0.70, 0.55), "#2A6C8C");
}

#[test]
fn surface_preview_hex_clamps_chroma_0_48() {
    assert_eq!(surface_preview_hex(265.0, 8.0), "#E0D8EB");
    assert_eq!(surface_preview_hex(120.0, 100.0), "#7AEB7A"); // 钳到 48
    assert_eq!(
        surface_preview_hex(265.0, -5.0),
        surface_preview_hex(265.0, 0.0)
    );
}

struct ScriptedRng {
    floats: Vec<f32>,
    doubles: Vec<f64>,
    fi: usize,
    di: usize,
}

impl EditorRng for ScriptedRng {
    fn next_float(&mut self) -> f32 {
        let v = self.floats[self.fi];
        self.fi += 1;
        v
    }
    fn next_double(&mut self) -> f64 {
        let v = self.doubles[self.di];
        self.di += 1;
        v
    }
}

#[test]
fn random_draft_consumes_rng_in_source_order() {
    // 调用序: pHue/sHue/tHue 三 float → surfaceHue float → chroma double。
    let mut rng = ScriptedRng {
        floats: vec![0.5, 0.25, 0.75, 0.1],
        doubles: vec![0.5],
        fi: 0,
        di: 0,
    };
    let base = default_draft(1, 0);
    let d = random_draft(&base, &mut rng);
    assert_eq!(d.primary, "#2A8C8C"); // hexAtHue(180, .70, .55)
    assert_eq!(d.secondary, "#66804D"); // hexAtHue(90, .40, .50)
    assert_eq!(d.tertiary, "#69468C"); // hexAtHue(270, .50, .55)
    assert_eq!(d.surface_hue, 36.0);
    assert_eq!(d.surface_chroma, 8.0); // 4 + 0.5*8
    assert_eq!(d.id, base.id); // copy 只动 5 字段
    assert_eq!(d.name, base.name);
    assert_eq!(d.created_at, base.created_at);
    assert_eq!(rng.fi, 4);
    assert_eq!(rng.di, 1);
}

#[test]
fn save_draft_blank_id_gets_injected_uuid() {
    let mut d = default_draft(1, 0);
    let saved = save_draft(&d, &|| "fixed-uuid".to_string());
    assert_eq!(saved.id, "fixed-uuid");
    d.id = "  ".into(); // isBlank 空白同样触发
    assert_eq!(
        save_draft(&d, &|| "fixed-uuid".to_string()).id,
        "fixed-uuid"
    );
    d.id = "keep-me".into();
    assert_eq!(save_draft(&d, &|| "fixed-uuid".to_string()).id, "keep-me");
}

#[test]
fn role_constants_match_source_literals() {
    assert_eq!(ROLE_SEED_PRIMARY, "seed_primary");
    assert_eq!(ROLE_PRIMARY, "primary");
    assert_eq!(ROLE_SECONDARY, "secondary");
    assert_eq!(ROLE_TERTIARY, "tertiary");
    assert_eq!(ROLE_SURFACE, "surface");
}
