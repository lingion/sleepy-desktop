//! TodayWidgetAppearance.kt + WidgetBitmapRenderers.resolveTodayScheme(b356e2349)契约。
//! 基线测试 WidgetAppearanceTest 纯逻辑用例逐条(配色派生/自定义色板管理),
//! ARGB 颜色断言逐值相等; XML 布局与 receiver 注册类断言折算到 forms 契约/平台壳。

use sleepy_app::theme::course_color::luminance_argb;
use sleepy_app::widgets::appearance::{
    add_custom_color, blend_rgb, format_rgb_hex, normalize_hex, parse_custom_colors, parse_hex_rgb,
    remove_custom_color, resolve_today_scheme, serialize_custom_colors, TodayWidgetAppearance,
    WidgetScheme, MAX_CUSTOM_COLORS, PRESET_BACKGROUND_HEXES,
};

fn light_base() -> WidgetScheme {
    WidgetScheme {
        bg: 0xFFFEF7FF,
        primary: 0xFF6750A4,
        primary_container: 0xFFEADDFF,
        secondary_container: 0xFFE8DEF8,
        on_primary_container: 0xFF21005D,
        on_surface: 0xFF1D1B20,
        on_surface_variant: 0xFF49454F,
        surface_container: 0xFFF3EDF7,
        surface_container_lowest: 0xFFFFFFFF,
        surface_variant: 0xFFE7E0EC,
        is_dark: false,
        minimal: false,
        course_color_marker: false,
        course_fill_alpha: None,
    }
}

#[test]
fn default_appearance_keeps_base_theme_scheme_untouched() {
    let base = light_base();
    let resolved = resolve_today_scheme(&base, Some(&TodayWidgetAppearance::default()));
    assert_eq!(resolved.bg, base.bg);
    assert_eq!(resolved.primary, base.primary);
    assert_eq!(resolved.on_surface, base.on_surface);
    assert_eq!(resolved.on_surface_variant, base.on_surface_variant);
    assert_eq!(resolved.surface_variant, base.surface_variant);
    assert!(!resolved.minimal);
    assert!(!resolved.course_color_marker);
    assert_eq!(resolved.course_fill_alpha, None);
}

#[test]
fn none_appearance_returns_base_verbatim() {
    let base = light_base();
    assert_eq!(resolve_today_scheme(&base, None), base);
}

#[test]
fn translucent_default_appearance_preserves_theme_hues_and_applies_background_alpha() {
    let base = light_base();
    let appearance = TodayWidgetAppearance {
        opacity: 50,
        course_color_marker: true,
        ..Default::default()
    };
    let resolved = resolve_today_scheme(&base, Some(&appearance));
    let expected_alpha: u32 = (255 * 50 + 50) / 100;
    assert_eq!(
        resolved.bg,
        (expected_alpha << 24) | (base.bg & 0x00FF_FFFF)
    );
    assert_eq!(
        resolved.surface_variant,
        (expected_alpha << 24) | (base.surface_variant & 0x00FF_FFFF)
    );
    assert_eq!(resolved.primary, base.primary);
    assert_eq!(resolved.on_surface, base.on_surface);
    assert_eq!(resolved.course_fill_alpha, Some(expected_alpha as i32));
    assert!(resolved.course_color_marker);
    assert!(!resolved.minimal);
}

#[test]
fn zero_opacity_enters_minimal_mode_with_warm_white_foreground_and_transparent_background() {
    let base = light_base();
    let appearance = TodayWidgetAppearance {
        opacity: 0,
        background_color_hex: Some("#141619".into()),
        course_color_marker: true,
        ..Default::default()
    };
    let resolved = resolve_today_scheme(&base, Some(&appearance));
    assert!(resolved.minimal);
    assert_eq!(resolved.bg >> 24, 0);
    assert_eq!(resolved.surface_variant, 0);
    assert_eq!(resolved.on_surface, 0xFFFFF8EB);
    assert_eq!(resolved.primary, 0xFFFFF8EB);
    assert_eq!(resolved.course_fill_alpha, Some(0));
    assert!(resolved.course_color_marker);
}

#[test]
fn custom_dark_background_adapts_ink_to_light_and_marks_scheme_dark() {
    let base = light_base();
    let appearance = TodayWidgetAppearance {
        opacity: 80,
        background_color_hex: Some("#141619".into()),
        ..Default::default()
    };
    let resolved = resolve_today_scheme(&base, Some(&appearance));
    assert!(resolved.is_dark);
    assert!(!resolved.minimal);
    assert_eq!(resolved.bg & 0x00FF_FFFF, 0x141619);
    assert_eq!(resolved.bg >> 24, ((255 * 80 + 50) / 100) as u32);
    assert!(luminance_argb(resolved.on_surface) > 0.7, "深底必须亮字");
    assert!(luminance_argb(resolved.primary) > 0.7, "深底必须亮强调色");
}

#[test]
fn custom_light_background_adapts_ink_to_dark_and_marks_scheme_light() {
    let mut base = light_base();
    base.is_dark = true;
    let appearance = TodayWidgetAppearance {
        opacity: 100,
        background_color_hex: Some("#FFF6EC".into()),
        ..Default::default()
    };
    let resolved = resolve_today_scheme(&base, Some(&appearance));
    assert!(!resolved.is_dark);
    assert_eq!(resolved.bg & 0x00FF_FFFF, 0xFFF6EC);
    assert_eq!(resolved.bg >> 24, 0xFF);
    assert_eq!(resolved.course_fill_alpha, None);
    assert!(luminance_argb(resolved.on_surface) < 0.3, "浅底必须深字");
}

#[test]
fn background_alpha_rounds_half_up_and_clamps() {
    let a = TodayWidgetAppearance {
        opacity: 50,
        ..Default::default()
    };
    assert_eq!(a.background_alpha(), 128);
    let a = TodayWidgetAppearance {
        opacity: 1,
        ..Default::default()
    };
    assert_eq!(a.background_alpha(), 3, "(255+50)/100 整除 = 3");
    let a = TodayWidgetAppearance {
        opacity: 150,
        ..Default::default()
    };
    assert_eq!(a.background_alpha(), 255, "钳到 100");
    let a = TodayWidgetAppearance {
        opacity: -10,
        ..Default::default()
    };
    assert_eq!(a.background_alpha(), 0, "钳到 0");
}

#[test]
fn appearance_defaults_match_baseline() {
    let a = TodayWidgetAppearance::default();
    assert_eq!(a.opacity, 100);
    assert!(!a.course_color_marker);
    assert!(a.show_remaining_course_capsule);
    assert_eq!(a.background_color_hex, None);
}

#[test]
fn parse_hex_accepts_rgb_and_argb_dropping_alpha() {
    assert_eq!(parse_hex_rgb(Some("#1A2B3C")), Some(0xFF1A2B3C));
    assert_eq!(
        parse_hex_rgb(Some("#ff1a2b3c")),
        Some(0xFF1A2B3C),
        "AA 段丢弃强制不透明"
    );
    assert_eq!(parse_hex_rgb(Some(" #1a2b3c ")), Some(0xFF1A2B3C));
    assert_eq!(parse_hex_rgb(Some("not-a-color")), None);
    assert_eq!(parse_hex_rgb(Some("#12345")), None);
    assert_eq!(parse_hex_rgb(None), None);
}

#[test]
fn parse_hex_radix16_follows_kotlin_to_long_or_null_unicode_digits() {
    // W4: 基线 body.toLongOrNull(16) 逐 UTF-16 字符 Character.digit(c,16):
    // BMP Nd(含全角)取 0..9, A-F/a-f 取 10..15; 增补平面拒绝; 正负号怪癖照搬;
    // i64 溢出拒绝。
    assert_eq!(
        parse_hex_rgb(Some("#\u{FF11}A2B3C")),
        Some(0xFF1A2B3C),
        "全角１按 digit 1 接受"
    );
    assert_eq!(
        parse_hex_rgb(Some("#\u{1D7D8}A2B3C")),
        None,
        "增补平面数字拒绝"
    );
    assert_eq!(
        parse_hex_rgb(Some("#-A2B3C")),
        Some(0xFF000000 | 0xF5D4C4),
        "负号怪癖照搬: -0xA2B3C & 0xFFFFFF = 0xF5D4C4"
    );
    assert_eq!(parse_hex_rgb(Some("#+A2B3C")), Some(0xFF0A2B3C), "正号接受");
    // 基线长度闸(7/9 字符 → body 6/8 位)先于解析, 8 位十六进制不可能溢出 i64;
    // i64 溢出拒绝在实现内防御性保留, 公共面无溢出可达例, 用 8 位上界锁边界。
    assert_eq!(
        parse_hex_rgb(Some("#FFFFFFFF")),
        Some(0xFF000000 | 0xFFFFFF),
        "8 位上界接受"
    );
    assert_eq!(
        parse_hex_rgb(Some("#123456789")),
        None,
        "9 位 body 超长度闸拒绝"
    );
}

#[test]
fn parse_hex_trim_follows_kotlin_char_whitespace_not_rust() {
    // W3: U+001C/1F 属 Kotlin 空白(剥后合法); NEL U+0085 非空白(保留则非法)。
    assert_eq!(parse_hex_rgb(Some("\u{1C}#1a2b3c\u{1F}")), Some(0xFF1A2B3C));
    assert_eq!(parse_hex_rgb(Some("\u{85}#1a2b3c\u{85}")), None);
}

#[test]
fn normalize_and_format_are_uppercase_six_digit() {
    assert_eq!(normalize_hex(Some("#ff1a2b3c")).as_deref(), Some("#1A2B3C"));
    assert_eq!(normalize_hex(Some(" #1a2b3c ")).as_deref(), Some("#1A2B3C"));
    assert_eq!(normalize_hex(Some("not-a-color")), None);
    assert_eq!(normalize_hex(Some("#12345")), None);
    assert_eq!(format_rgb_hex(0x121A2B3C), "#1A2B3C");
}

#[test]
fn blend_rgb_forces_opaque_and_rounds() {
    // 黑到白中点: 0.5*255=127.5 → roundToInt=128。
    assert_eq!(blend_rgb(0xFF000000, 0xFFFFFFFF, 0.5), 0xFF808080);
    assert_eq!(blend_rgb(0x12000000, 0x34FFFFFF, 0.0), 0xFF000000);
    assert_eq!(blend_rgb(0x12000000, 0x34FFFFFF, 1.0), 0xFFFFFFFF);
    // ratio 钳制。
    assert_eq!(blend_rgb(0xFF000000, 0xFFFFFFFF, 2.0), 0xFFFFFFFF);
    assert_eq!(blend_rgb(0xFF000000, 0xFFFFFFFF, -1.0), 0xFF000000);
}

#[test]
fn custom_color_helpers_normalize_dedup_cap_and_remove_cleanly() {
    let mut list: Vec<String> = Vec::new();
    // 预设色不进自定义板。
    list = add_custom_color(&list, PRESET_BACKGROUND_HEXES[0]);
    assert!(list.is_empty());
    for i in 1..=15 {
        list = add_custom_color(&list, &format!("#{i:02X}1122"));
    }
    assert_eq!(list.len(), MAX_CUSTOM_COLORS);
    // 重复添加(大小写不敏感输入经 normalize)不变。
    let dup = add_custom_color(&list, &list[0].to_lowercase());
    assert_eq!(dup, list);
    let removed = remove_custom_color(&list, &list.last().unwrap().to_lowercase());
    assert_eq!(removed.len(), list.len() - 1);
    assert!(!removed.contains(list.last().unwrap()));
}

#[test]
fn add_custom_color_takes_last_twelve_evicting_oldest() {
    let mut list: Vec<String> = Vec::new();
    for i in 1..=13 {
        list = add_custom_color(&list, &format!("#{i:02X}1122"));
    }
    assert_eq!(list.len(), 12);
    assert_eq!(list[0], "#021122", "最老 #011122 被逐出");
    assert_eq!(list[11], "#0D1122");
}

#[test]
fn parse_custom_colors_order_preserving_global_dedup_take_twelve() {
    // Kotlin distinct() = 保序全局去重(非相邻去重); take(12) 在去重之后。
    let raw = "#010101,#020202,#010101,#030303,garbage,#040404";
    let parsed = parse_custom_colors(Some(raw));
    assert_eq!(parsed, vec!["#010101", "#020202", "#030303", "#040404"]);
    assert!(parse_custom_colors(None).is_empty());
    assert!(parse_custom_colors(Some("   ")).is_empty());
    let many: Vec<String> = (1..=20).map(|i| format!("#{i:02X}ABCD")).collect();
    let parsed = parse_custom_colors(Some(&many.join(",")));
    assert_eq!(parsed.len(), 12);
    assert_eq!(parsed[11], "#0CABCD");
}

#[test]
fn serialize_custom_colors_normalizes_dedups_caps() {
    let list = vec![
        "#ff010101".to_string(),
        "#010101".to_string(),
        "#020202".to_string(),
    ];
    assert_eq!(serialize_custom_colors(&list), "#010101,#020202");
}

#[test]
fn preset_background_hexes_match_baseline_order() {
    assert_eq!(
        PRESET_BACKGROUND_HEXES,
        ["#FFF6EC", "#E3EDF7", "#E4EFE4", "#262A30", "#141619"]
    );
}
