//! TodayWidgetAppearance.kt + WidgetBitmapRenderers.Scheme/resolveTodayScheme
//! (b356e2349)逐字直译: 外观模型/颜色规整/自定义色板/今日配色派生。
//! 颜色一律不透明 ARGB u32; Kotlin roundToInt = floor(x+0.5), 与 Rust round 的
//! half-away-from-zero 在负数域不同, 本域数值恒非负但照搬公式防漂移。

use crate::theme::course_color::{kotlin_is_blank, luminance_argb};
use sleepy_core::wakeup::compat::grammar::java_parse_int;

/// Kotlin toLongOrNull(16) 直译(TodayWidgetAppearanceCore.kt:31):
/// 可选 ASCII +/- 前缀后逐 UTF-16 码元 Character.digit(c, 16), i64 溢出拒绝。
/// A-F/a-f 取 10..15; 其余字符经 core java_parse_int 取得冻结 JDK17 表的
/// Unicode Nd 0..9(不另造第三份数字分类表); 增补平面代理半字自然拒绝。
fn kotlin_to_long_radix16(s: &str) -> Option<i64> {
    let mut units = s.encode_utf16();
    let negative = match s.as_bytes().first() {
        Some(b'-') => {
            units.next();
            true
        }
        Some(b'+') => {
            units.next();
            false
        }
        _ => false,
    };
    let mut value = 0i64;
    let mut any = false;
    for unit in units {
        let digit = match char::from_u32(unit as u32)? {
            c @ 'A'..='F' => (c as i64) - ('A' as i64) + 10,
            c @ 'a'..='f' => (c as i64) - ('a' as i64) + 10,
            c => java_parse_int(&c.to_string())? as i64,
        };
        any = true;
        value = value
            .checked_mul(16)?
            .checked_add(if negative { -digit } else { digit })?;
    }
    if any {
        Some(value)
    } else {
        None
    }
}

/// TodayWidgetAppearance(TodayWidgetAppearance.kt:6-13)。
#[derive(Debug, Clone, PartialEq)]
pub struct TodayWidgetAppearance {
    pub opacity: i32,
    pub course_color_marker: bool,
    pub show_remaining_course_capsule: bool,
    pub background_color_hex: Option<String>,
}

impl Default for TodayWidgetAppearance {
    fn default() -> Self {
        Self {
            opacity: 100,
            course_color_marker: false,
            show_remaining_course_capsule: true,
            background_color_hex: None,
        }
    }
}

impl TodayWidgetAppearance {
    /// backgroundAlpha(:12): (255*clamp(opacity,0,100)+50)/100 整除(四舍五入到整数 alpha)。
    pub fn background_alpha(&self) -> i32 {
        (255 * self.opacity.clamp(0, 100) + 50) / 100
    }
}

/// MAX_CUSTOM_COLORS(TodayWidgetAppearanceCore.kt:17)。
pub const MAX_CUSTOM_COLORS: usize = 12;

/// PRESET_BACKGROUND_HEXES(:19-25), 顺序即契约。
pub const PRESET_BACKGROUND_HEXES: [&str; 5] =
    ["#FFF6EC", "#E3EDF7", "#E4EFE4", "#262A30", "#141619"];

/// parseHexRgb(:28-35): #RRGGBB / #AARRGGBB → 不透明 ARGB; 无效 → None。
/// Kotlin toLongOrNull(16) 接受正负号(怪癖照搬), 溢出 Long 拒绝。
pub fn parse_hex_rgb(hex: Option<&str>) -> Option<u32> {
    let s = sleepy_core::wakeup::compat::grammar::kotlin_trim(hex?);
    if !s.starts_with('#') || (s.len() != 7 && s.len() != 9) {
        return None;
    }
    let body = &s[1..];
    let parsed = kotlin_to_long_radix16(body)?;
    let rgb = (parsed & 0xFF_FFFF) as u32;
    Some(0xFF00_0000 | rgb)
}

/// formatRgbHex(:38): 大写 #RRGGBB。
pub fn format_rgb_hex(argb: u32) -> String {
    format!("#{:06X}", argb & 0xFF_FFFF)
}

/// normalizeHex(:41)。
pub fn normalize_hex(hex: Option<&str>) -> Option<String> {
    parse_hex_rgb(hex).map(format_rgb_hex)
}

/// Kotlin Float.roundToInt() = Math.round = floor(x + 0.5f)。
fn kotlin_round_to_int(x: f32) -> i32 {
    (x + 0.5).floor() as i32
}

/// blendRgb(:44-51): RGB 线性插值, 强制不透明, 分量 round 后钳 [0,255]。
pub fn blend_rgb(from_argb: u32, to_argb: u32, ratio: f32) -> u32 {
    let t = ratio.clamp(0.0, 1.0);
    let inv = 1.0 - t;
    let ch = |shift: u32| {
        let f = ((from_argb >> shift) & 0xFF) as f32;
        let to = ((to_argb >> shift) & 0xFF) as f32;
        kotlin_round_to_int(f * inv + to * t).clamp(0, 255) as u32
    };
    let r = ch(16);
    let g = ch(8);
    let b = ch(0);
    0xFF00_0000 | (r << 16) | (g << 8) | b
}

/// parseCustomColors(:53-56): 逗号分隔 → 规整 → 保序全局去重(Kotlin distinct) → 取前 12。
pub fn parse_custom_colors(raw: Option<&str>) -> Vec<String> {
    let Some(raw) = raw else { return Vec::new() };
    if kotlin_is_blank(raw) {
        return Vec::new();
    }
    let mut out: Vec<String> = Vec::new();
    for part in raw.split(',') {
        if let Some(n) = normalize_hex(Some(part)) {
            if !out.contains(&n) {
                out.push(n);
            }
        }
    }
    out.truncate(MAX_CUSTOM_COLORS);
    out
}

/// serializeCustomColors(:58-59)。
pub fn serialize_custom_colors(colors: &[String]) -> String {
    let mut out: Vec<String> = Vec::new();
    for c in colors {
        if let Some(n) = normalize_hex(Some(c)) {
            if !out.contains(&n) {
                out.push(n);
            }
        }
    }
    out.truncate(MAX_CUSTOM_COLORS);
    out.join(",")
}

/// addCustomColor(:61-65): 预设/重复不加; 超限逐出最老(takeLast 12)。
pub fn add_custom_color(existing: &[String], hex: &str) -> Vec<String> {
    let Some(normalized) = normalize_hex(Some(hex)) else {
        return existing.to_vec();
    };
    if existing.contains(&normalized) || PRESET_BACKGROUND_HEXES.contains(&normalized.as_str()) {
        return existing.to_vec();
    }
    let mut out = existing.to_vec();
    out.push(normalized);
    if out.len() > MAX_CUSTOM_COLORS {
        out = out.split_off(out.len() - MAX_CUSTOM_COLORS);
    }
    out
}

/// removeCustomColor(:67-70): 忽略大小写移除。
pub fn remove_custom_color(existing: &[String], hex: &str) -> Vec<String> {
    let Some(normalized) = normalize_hex(Some(hex)) else {
        return existing.to_vec();
    };
    existing
        .iter()
        .filter(|c| !c.eq_ignore_ascii_case(&normalized))
        .cloned()
        .collect()
}

/// Scheme(WidgetBitmapRenderers.kt Scheme data class), 颜色为 ARGB u32。
#[derive(Debug, Clone, PartialEq)]
pub struct WidgetScheme {
    pub bg: u32,
    pub primary: u32,
    pub primary_container: u32,
    pub secondary_container: u32,
    pub on_primary_container: u32,
    pub on_surface: u32,
    pub on_surface_variant: u32,
    pub surface_container: u32,
    pub surface_container_lowest: u32,
    pub surface_variant: u32,
    pub is_dark: bool,
    pub minimal: bool,
    pub course_color_marker: bool,
    pub course_fill_alpha: Option<i32>,
}

/// applyAlpha(WidgetBitmapRenderers.kt): (alpha shl 24) or (color and 0x00FFFFFF)。
fn apply_alpha(color: u32, alpha: i32) -> u32 {
    ((alpha as u32) << 24) | (color & 0x00FF_FFFF)
}

/// resolveTodayScheme(WidgetBitmapRenderers.kt): 外观 → 配色派生。
/// opacity=0 → 极简档(暖白前景/透明底); 自定义底色 → 亮度判暗, 前景按比例混合;
/// 无自定义底色 → 主题色保色相只压 alpha。
pub fn resolve_today_scheme(
    base: &WidgetScheme,
    appearance: Option<&TodayWidgetAppearance>,
) -> WidgetScheme {
    let Some(appearance) = appearance else {
        return base.clone();
    };
    let alpha = appearance.background_alpha();
    if appearance.opacity == 0 {
        let ink = 0xFFFFF8EB;
        return WidgetScheme {
            bg: apply_alpha(base.bg, 0),
            primary: ink,
            on_surface: ink,
            on_surface_variant: ink,
            surface_variant: 0,
            minimal: true,
            course_color_marker: appearance.course_color_marker,
            course_fill_alpha: Some(0),
            ..base.clone()
        };
    }
    let fill_alpha = if alpha < 255 { Some(alpha) } else { None };
    let custom_rgb = parse_hex_rgb(appearance.background_color_hex.as_deref());
    let Some(custom_rgb) = custom_rgb else {
        return WidgetScheme {
            bg: apply_alpha(base.bg, alpha),
            surface_variant: apply_alpha(base.surface_variant, alpha),
            minimal: false,
            course_color_marker: appearance.course_color_marker,
            course_fill_alpha: fill_alpha,
            ..base.clone()
        };
    };
    let is_custom_dark = luminance_argb(custom_rgb) < 0.5;
    let target = if is_custom_dark {
        0xFFFFFFFF
    } else {
        0xFF000000
    };
    let ink = blend_rgb(custom_rgb, target, if is_custom_dark { 0.92 } else { 0.86 });
    let ink_variant = blend_rgb(custom_rgb, target, if is_custom_dark { 0.72 } else { 0.62 });
    let accent = blend_rgb(custom_rgb, target, if is_custom_dark { 0.88 } else { 0.78 });
    let btn_bg = blend_rgb(custom_rgb, target, if is_custom_dark { 0.16 } else { 0.10 });
    WidgetScheme {
        bg: apply_alpha(custom_rgb, alpha),
        primary: accent,
        on_primary_container: ink,
        on_surface: ink,
        on_surface_variant: ink_variant,
        surface_variant: apply_alpha(btn_bg, alpha),
        is_dark: is_custom_dark,
        minimal: false,
        course_color_marker: appearance.course_color_marker,
        course_fill_alpha: fill_alpha,
        ..base.clone()
    }
}
