//! 课程底色单一事实来源 — 三模式派生/harmony/recalc/缓存语义直译 (task shell-2)。
//! 安卓源: 冻结参照树 b356e2349 util/CourseColorUtil.kt:24-527、
//! util/CourseColorWriteGlue.kt:28-137、util/CourseHueStore.kt:35-94、
//! data/dao/CourseColorDao.kt、data/entity/CourseColorEntity.kt:17-26。
//!
//! 数值语义: Kotlin/JVM f32 运算逐位复刻 (`%` = IEEE fmod 同 Rust f32 `%`;
//! Long×Float 先 toFloat; Int 通道量化三套并存: Compose 浮点构造 +0.5 截断、
//! Canvas 路径直接截断、派生引擎 roundToInt)。Compose sRGB Color(Float…)
//! 构造实际按 (channel.coerceIn(0,1)*255+0.5).toInt() 落 8bit
//! (ComposeColor.kt:413-419), 与 egui Color32 一一对应(不透明路径)。
//!
//! 平台缝: DAO 以 trait 注入(测试 FakeDao 对位安卓 CourseColorRecalcTest.FakeDao);
//! CourseHueStore 的协程/changeBus 异步刷新管线归 wiring 批, 本层保留
//! refresh/hue_for 纯语义; WriteGlue 的 invalidate 通知同属 wiring 缝。

use crate::theme::palette::color_from_argb;
use egui::Color32;
use sleepy_core::model::{course_color_mode, Course, CourseColor};
use sleepy_core::prefs::keys::{
    COURSE_COLOR_MODE_CLASSIC, COURSE_COLOR_MODE_CUSTOM, COURSE_COLOR_MODE_FOLLOW_THEME,
};
use std::collections::HashMap;

// ============================ 常量层 (CourseColorUtil.kt:26-53) ============================

/// 黄金角 137.508° (CourseColorUtil.kt:29)。
pub const GOLDEN_ANGLE: f32 = 137.508;
/// 允许弧参数域总长 = 两段 120° (:32)。
const ARC_UNITS: i32 = 240;
/// 避让扫描步长(度) (:35)。
const ARC_STEP_DEG: i32 = 2;
/// 课色最小环距保证(重算路径) (:38 internal)。
pub const MIN_SEP_DEG: f32 = 10.0;
/// 哨兵色, 标记「未设置颜色」; 与主题默认紫相同(源 TODO Phase2 缺陷保留) (:41)。
pub const SENTINEL_COLOR: &str = "#FF6750A4";
pub const S_LIGHT: f32 = 0.55;
pub const S_DARK: f32 = 0.40;
pub const L_LIGHT: f32 = 0.82;
pub const L_DARK: f32 = 0.28;

// ============================ JVM 语义助手 ============================

/// Java String.hashCode: s[0]*31^(n-1)+… 按 UTF-16 code unit, i32 回绕。
pub fn java_string_hash_code(s: &str) -> i32 {
    let mut h: i32 = 0;
    for u in s.encode_utf16() {
        h = h.wrapping_mul(31).wrapping_add(u as i32);
    }
    h
}

/// Kotlin String.isBlank — core-5 收敛后直接 re-export core 单点
/// (真源 = sleepy_core::format, 底层 JDK17 oracle 冻结表), 本地副本已删。
pub use sleepy_core::format::kotlin_is_blank;

/// Kotlin Float.coerceIn(比较式, NaN 原样返回)。
fn coerce_in(x: f32, min: f32, max: f32) -> f32 {
    if x < min {
        min
    } else if x > max {
        max
    } else {
        x
    }
}

/// Kotlin maxOf(Float…) = Math.max 链(NaN 传播)。
fn kotlin_max(a: f32, b: f32) -> f32 {
    if a.is_nan() || b.is_nan() {
        f32::NAN
    } else if a == b {
        // Math.max 对 ±0 取 +0
        if a.to_bits() == 0x8000_0000 {
            b
        } else {
            a
        }
    } else if a > b {
        a
    } else {
        b
    }
}

/// Kotlin minOf(Float…) = Math.min 链(NaN 传播)。
fn kotlin_min(a: f32, b: f32) -> f32 {
    if a.is_nan() || b.is_nan() {
        f32::NAN
    } else if a == b {
        if a.to_bits() == 0x8000_0000 {
            a
        } else {
            b
        }
    } else if a < b {
        a
    } else {
        b
    }
}

/// Kotlin Float.toInt(): 向零截断, NaN→0, 越界钳到 Int 边界。
fn f32_to_int(x: f32) -> i32 {
    if x.is_nan() {
        0
    } else if x >= i32::MAX as f32 {
        i32::MAX
    } else if x <= i32::MIN as f32 {
        i32::MIN
    } else {
        x as i32
    }
}

/// Compose sRGB Color(Float…) 通道量化: (coerceIn(0,1)*255+0.5).toInt()
/// (ComposeColor.kt:413-419)。
fn compose_quant(v: f32) -> i32 {
    f32_to_int(coerce_in(v, 0.0, 1.0) * 255.0 + 0.5)
}

/// Canvas hslToColorInt 通道量化: coerceIn(0,1)*255 直接截断 (:330-333)。
fn canvas_quant(v: f32) -> i32 {
    f32_to_int(coerce_in(v, 0.0, 1.0) * 255.0)
}

// ============================ 纯逻辑层 (CourseColorUtil.kt:55-230) ============================

/// stableHue (:61-62): hashCode.toLong()×137.508f (Long×Float→先 toFloat) 双模归一。
pub fn stable_hue(group_id: &str) -> f32 {
    let h = java_string_hash_code(group_id) as f32;
    ((h * GOLDEN_ANGLE) % 360.0 + 360.0) % 360.0
}

/// seedT (:79): (hashCode and Int.MAX_VALUE) % 240。
fn seed_t(group_id: &str) -> i32 {
    (java_string_hash_code(group_id) & i32::MAX) % ARC_UNITS
}

/// hueFromT (:82-85): [0,120)→弧A(anchor+30..150), [120,240)→弧B(anchor+210..330)。
fn hue_from_t(anchor: f32, t: i32) -> f32 {
    let offset = if t < ARC_UNITS / 2 {
        30.0 + t as f32
    } else {
        210.0 + (t - ARC_UNITS / 2) as f32
    };
    (((anchor + offset) % 360.0) + 360.0) % 360.0
}

/// safeArcHue (:75-76): 主题和谐化色相, 纯函数确定性。
pub fn safe_arc_hue(anchor: f32, group_id: &str) -> f32 {
    hue_from_t(anchor, seed_t(group_id))
}

/// ringDelta (:123-126): 环上最短角距 (0..180)。
fn ring_delta(a: f32, b: f32) -> f32 {
    let d = ((a - b) % 360.0 + 360.0) % 360.0;
    if d > 180.0 {
        360.0 - d
    } else {
        d
    }
}

/// resolveHueWithSpacing (:101-120): 增量避让取色, 弧饱和退化为最大最小间距槽位。
pub fn resolve_hue_with_spacing(anchor: f32, group_id: &str, taken: &[f32], min_sep: f32) -> f32 {
    let t0 = seed_t(group_id);
    if taken.is_empty() {
        return hue_from_t(anchor, t0);
    }
    let mut t = t0;
    let mut best_t = t0;
    let mut best_gap = -1.0f32;
    for _ in 0..(ARC_UNITS / ARC_STEP_DEG) {
        let hue = hue_from_t(anchor, t);
        // Kotlin minOf 首元素起算(非 NaN 种子)
        let gap = taken
            .iter()
            .map(|it| ring_delta(hue, *it))
            .reduce(kotlin_min)
            .expect("taken 非空");
        if gap >= min_sep {
            return hue;
        }
        if gap > best_gap {
            best_gap = gap;
            best_t = t;
        }
        t = (t + ARC_STEP_DEG) % ARC_UNITS;
    }
    hue_from_t(anchor, best_t)
}

/// hueOf(Int) (:135-148): ARGB→色相, 无彩度回 0。
pub fn hue_of_argb(argb: u32) -> f32 {
    let r = ((argb >> 16) & 0xFF) as f32 / 255.0;
    let g = ((argb >> 8) & 0xFF) as f32 / 255.0;
    let b = (argb & 0xFF) as f32 / 255.0;
    let max = kotlin_max(kotlin_max(r, g), b);
    let min = kotlin_min(kotlin_min(r, g), b);
    let delta = max - min;
    if delta < 0.0001 {
        return 0.0;
    }
    let h = if max == r {
        60.0 * (((g - b) / delta) % 6.0)
    } else if max == g {
        60.0 * ((b - r) / delta + 2.0)
    } else {
        60.0 * ((r - g) / delta + 4.0)
    };
    ((h % 360.0) + 360.0) % 360.0
}

/// Color32 → 通道 f32 (Compose 8bit 路径 byte/255f 精确, ComposeColor.kt:151-200)。
fn channels(c: Color32) -> (f32, f32, f32) {
    let [r, g, b, _] = c.to_array();
    (r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0)
}

/// 手拼 ARGB (hueOf(Color) :155-161 / WriteGlue.toArgb :132-136 同一式):
/// (channel*255).toInt().coerceIn(0,255), alpha 强制 FF。
pub fn to_argb_color(c: Color32) -> u32 {
    let (r, g, b) = channels(c);
    let q = |x: f32| (f32_to_int(x * 255.0).clamp(0, 255)) as u32;
    0xFF00_0000 | (q(r) << 16) | (q(g) << 8) | q(b)
}

/// hueOf(Color) (:155-161)。
pub fn hue_of_color(c: Color32) -> f32 {
    hue_of_argb(to_argb_color(c))
}

/// resolveAnchor 三档决策 (:173-178)。
pub fn resolve_anchor(mode: i32, theme_primary_argb: u32, seed_hue: f32) -> Option<f32> {
    match mode {
        COURSE_COLOR_MODE_FOLLOW_THEME => Some(hue_of_argb(theme_primary_argb)),
        COURSE_COLOR_MODE_CUSTOM => {
            if seed_hue >= 0.0 {
                Some(((seed_hue % 360.0) + 360.0) % 360.0)
            } else {
                Some(hue_of_argb(theme_primary_argb))
            }
        }
        _ => None,
    }
}

/// planHuesForGroups (:187-202): 增量补色规划; LinkedHashMap 键序 = gids 序,
/// 同批重复 gid 只产一次; anchor=None → 空规划。桌面以 Vec 保序对位。
pub fn plan_hues_for_groups(
    anchor: Option<f32>,
    existing_hues: &[f32],
    gids: &[String],
) -> Vec<(String, f32)> {
    let Some(anchor) = anchor else {
        return Vec::new();
    };
    let mut taken: Vec<f32> = existing_hues.to_vec();
    let mut plan: Vec<(String, f32)> = Vec::new();
    for gid in gids {
        if plan.iter().any(|(g, _)| g == gid) {
            continue;
        }
        let hue = resolve_hue_with_spacing(anchor, gid, &taken, MIN_SEP_DEG);
        plan.push((gid.clone(), hue));
        taken.push(hue);
    }
    plan
}

/// hasCustomColor (:211-212): 非空白且非哨兵(大小写不敏感)。
pub fn has_custom_color(course: &Course) -> bool {
    has_custom_color_hex(&course.color)
}

/// hasCustomColorHex (:218-219): 判定口径与实体版一致。
pub fn has_custom_color_hex(hex: &str) -> bool {
    !kotlin_is_blank(hex) && !hex.eq_ignore_ascii_case(SENTINEL_COLOR)
}

/// isPaletteDark (:226-230): 读 CoursePalette.primary 亮度(勿用 scheme.primary)。
pub fn is_palette_dark(primary: Color32) -> bool {
    let (r, g, b) = channels(primary);
    let lum = 0.299 * r + 0.587 * g + 0.114 * b;
    lum < 0.5
}

/// luminance(Int) (:238-243): BT.601 加权。
pub fn luminance_argb(color: u32) -> f32 {
    let r = ((color >> 16) & 0xFF) as f32 / 255.0;
    let g = ((color >> 8) & 0xFF) as f32 / 255.0;
    let b = (color & 0xFF) as f32 / 255.0;
    0.299 * r + 0.587 * g + 0.114 * b
}

/// luminance(Color) (:246-247)。
pub fn luminance_color(c: Color32) -> f32 {
    let (r, g, b) = channels(c);
    0.299 * r + 0.587 * g + 0.114 * b
}

/// textColorOn(Color) (:258-262)。
pub fn text_color_on_color(bg: Color32, is_dark: bool, on_surface: Color32) -> Color32 {
    if luminance_color(bg) < 0.5 {
        Color32::WHITE
    } else if is_dark {
        Color32::BLACK
    } else {
        on_surface
    }
}

/// textColorOn(Int) (:265-269): 同一决策树, Canvas 路径。
pub fn text_color_on_int(bg: u32, is_dark: bool, on_surface: u32) -> u32 {
    if luminance_argb(bg) < 0.5 {
        0xFFFF_FFFF
    } else if is_dark {
        0xFF00_0000
    } else {
        on_surface
    }
}

// ============================ HSL 转换与解析缓存 (:271-338) ============================

/// HSL→RGB 通道 (hslToColor/hslToColorInt 共用主干, :297-307/:319-329)。
fn hsl_channels(h: f32, s: f32, l: f32) -> (f32, f32, f32) {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = l - c / 2.0;
    let (r1, g1, b1) = if h < 60.0 {
        (c, x, 0.0)
    } else if h < 120.0 {
        (x, c, 0.0)
    } else if h < 180.0 {
        (0.0, c, x)
    } else if h < 240.0 {
        (0.0, x, c)
    } else if h < 300.0 {
        (x, 0.0, c)
    } else {
        (c, 0.0, x)
    };
    (r1 + m, g1 + m, b1 + m)
}

/// hslToColor (:294-313): Compose 路径, sRGB 浮点构造 +0.5 截断量化。
pub fn hsl_to_color(h: f32, s: f32, l: f32) -> Color32 {
    let (r, g, b) = hsl_channels(h, s, l);
    Color32::from_rgb(
        compose_quant(r) as u8,
        compose_quant(g) as u8,
        compose_quant(b) as u8,
    )
}

/// hslToColorInt (:316-338): Canvas 路径, coerceIn 后直接截断量化。
pub fn hsl_to_color_int(h: f32, s: f32, l: f32) -> u32 {
    let (r, g, b) = hsl_channels(h, s, l);
    0xFF00_0000
        | ((canvas_quant(r) as u32) << 16)
        | ((canvas_quant(g) as u32) << 8)
        | canvas_quant(b) as u32
}

/// Java Long.parseLong(s, 16): 可选 +/- 号, 溢出/非法字符抛(→None)。
fn java_parse_long_radix16(s: &str) -> Option<i64> {
    if s.is_empty() {
        return None;
    }
    let (neg, digits) = match s.as_bytes()[0] {
        b'-' => (true, &s[1..]),
        b'+' => (false, &s[1..]),
        _ => (false, s),
    };
    if digits.is_empty() {
        return None;
    }
    let mut acc: i64 = 0;
    for ch in digits.chars() {
        let d = ch.to_digit(16)? as i64;
        acc = acc.checked_mul(16)?.checked_add(if neg { -d } else { d })?;
    }
    Some(acc)
}

/// android.graphics.Color.parseColor (AndroidColor.java:1385-1403 + 命名色表 :1481-1506)。
pub fn android_parse_color(color_string: &str) -> Option<u32> {
    if let Some(hex) = color_string.strip_prefix('#') {
        let mut color = java_parse_long_radix16(hex)?;
        if color_string.chars().count() == 7 {
            color |= 0x0000_0000_ff00_0000;
        } else if color_string.chars().count() != 9 {
            return None;
        }
        Some(color as u32)
    } else {
        // toLowerCase(Locale.ROOT) — ASCII 语义即 to_lowercase 的无 locale 特例。
        let name = color_string.to_lowercase();
        let v: u32 = match name.as_str() {
            "black" => 0xFF000000,
            "darkgray" | "darkgrey" => 0xFF444444,
            "gray" | "grey" => 0xFF888888,
            "lightgray" | "lightgrey" => 0xFFCCCCCC,
            "white" => 0xFFFFFFFF,
            "red" => 0xFFFF0000,
            "green" => 0xFF00FF00,
            "blue" => 0xFF0000FF,
            "yellow" => 0xFFFFFF00,
            "cyan" | "aqua" => 0xFF00FFFF,
            "magenta" | "fuchsia" => 0xFFFF00FF,
            "lime" => 0xFF00FF00,
            "maroon" => 0xFF800000,
            "navy" => 0xFF000080,
            "olive" => 0xFF808000,
            "purple" => 0xFF800080,
            "silver" => 0xFFC0C0C0,
            "teal" => 0xFF008080,
            _ => return None,
        };
        Some(v)
    }
}

/// HslCacheKey 对位: Kotlin data class Float 装箱 equals —
/// 0.0 与 -0.0 不等、NaN 自等; f32 位键在此域(非 NaN 输入)语义一致。
type HslKey = (u32, u32, u32);

fn hsl_key(h: f32, s: f32, l: f32) -> HslKey {
    let norm = |x: f32| if x.is_nan() { 0x7FC0_0000 } else { x.to_bits() };
    (norm(h), norm(s), norm(l))
}

/// 三缓存对位 (:273-276): ConcurrentHashMap 上限 256, 满后停止收新不逐出。
/// 安卓为进程级全局; 桌面收敛为显式实例(测试隔离, wiring 批持全局单例)。
#[derive(Default)]
pub struct CourseColorCache {
    parsed: HashMap<String, u32>,
    hsl_compose: HashMap<HslKey, Color32>,
    hsl_int: HashMap<HslKey, u32>,
}

impl CourseColorCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn parsed_len(&self) -> usize {
        self.parsed.len()
    }

    pub fn hsl_compose_len(&self) -> usize {
        self.hsl_compose.len()
    }

    pub fn hsl_int_len(&self) -> usize {
        self.hsl_int.len()
    }

    /// safeParseColorInt (:279-291): 空白→None; 解析失败→None 不入缓存。
    pub fn safe_parse_color_int(&mut self, hex: &str) -> Option<u32> {
        if kotlin_is_blank(hex) {
            return None;
        }
        if let Some(v) = self.parsed.get(hex) {
            return Some(*v);
        }
        let parsed = android_parse_color(hex)?;
        if self.parsed.len() < 256 {
            self.parsed.insert(hex.to_string(), parsed);
        }
        Some(parsed)
    }

    pub fn hsl_to_color(&mut self, h: f32, s: f32, l: f32) -> Color32 {
        let key = hsl_key(h, s, l);
        if let Some(c) = self.hsl_compose.get(&key) {
            return *c;
        }
        let result = hsl_to_color(h, s, l);
        if self.hsl_compose.len() < 256 {
            self.hsl_compose.insert(key, result);
        }
        result
    }

    pub fn hsl_to_color_int(&mut self, h: f32, s: f32, l: f32) -> u32 {
        let key = hsl_key(h, s, l);
        if let Some(c) = self.hsl_int.get(&key) {
            return *c;
        }
        let result = hsl_to_color_int(h, s, l);
        if self.hsl_int.len() < 256 {
            self.hsl_int.insert(key, result);
        }
        result
    }
}

/// ARGB Int → Color32 (Color(Int) 语义, alpha 原样保留)。
/// egui 为预乘存储: 不透明色逐位无损; 带 alpha 的课程自定义色经
/// unmultiplied 常量构造存入, 通道往返存在 egui 8bit 预乘量化(≤1/255),
/// 本域全部预设/派生/HSL 色 alpha 恒 FF 不受影响。
fn color_from_int(argb: u32) -> Color32 {
    let a = (argb >> 24) as u8;
    if a == 0xFF {
        color_from_argb(argb)
    } else {
        Color32::from_rgba_unmultiplied_const(
            ((argb >> 16) & 0xFF) as u8,
            ((argb >> 8) & 0xFF) as u8,
            (argb & 0xFF) as u8,
            a,
        )
    }
}

// ============================ 平台适配入口 (:340-479) ============================

/// pickCourseColorCompose (:349-364): 自定义色 > colorless > persistedHue/stableHue。
pub fn pick_course_color_compose(
    course: &Course,
    is_dark: bool,
    neutral_color: Color32,
    colorless: bool,
    persisted_hue: Option<f32>,
    cache: &mut CourseColorCache,
) -> Color32 {
    if has_custom_color(course) {
        if let Some(v) = cache.safe_parse_color_int(&course.color) {
            return color_from_int(v);
        }
    }
    if colorless {
        return neutral_color;
    }
    let hue = persisted_hue.unwrap_or_else(|| stable_hue(&course.group_id));
    let (s, l) = if is_dark {
        (S_DARK, L_DARK)
    } else {
        (S_LIGHT, L_LIGHT)
    };
    cache.hsl_to_color(hue, s, l)
}

/// pickCourseColorInt (:371-386): Canvas 路径同源。
pub fn pick_course_color_int(
    course: &Course,
    is_dark: bool,
    neutral_color_int: u32,
    colorless: bool,
    persisted_hue: Option<f32>,
    cache: &mut CourseColorCache,
) -> u32 {
    if has_custom_color(course) {
        if let Some(v) = cache.safe_parse_color_int(&course.color) {
            return v;
        }
    }
    if colorless {
        return neutral_color_int;
    }
    let hue = persisted_hue.unwrap_or_else(|| stable_hue(&course.group_id));
    let (s, l) = if is_dark {
        (S_DARK, L_DARK)
    } else {
        (S_LIGHT, L_LIGHT)
    };
    cache.hsl_to_color_int(hue, s, l)
}

/// pickCourseColorComposeWithGroupRows (:405-436): issue#22 三态取色。
/// CUSTOM 分支 safeParse?:neutral, 不做哨兵/colorless 判定(源语义, 缺陷保留);
/// AUTO 忽略 row.color; GROUP/未知走旧决策树。
pub fn pick_course_color_compose_with_group_rows(
    row: &Course,
    group_rows: &[Course],
    is_dark: bool,
    neutral_color: Color32,
    colorless: bool,
    persisted_hue: Option<f32>,
    cache: &mut CourseColorCache,
) -> Color32 {
    match row.color_mode {
        course_color_mode::CUSTOM => cache
            .safe_parse_color_int(&row.color)
            .map(color_from_int)
            .unwrap_or(neutral_color),
        course_color_mode::AUTO => {
            if colorless {
                return neutral_color;
            }
            let source = group_source_color_hex(group_rows);
            let hue = GoldenAngleColor::for_row(row, group_rows, Some(&source), persisted_hue);
            let (s, l) = GoldenAngleColor::hsl(hue, is_dark);
            cache.hsl_to_color(hue, s, l)
        }
        _ => {
            if has_custom_color(row) {
                if let Some(v) = cache.safe_parse_color_int(&row.color) {
                    return color_from_int(v);
                }
            }
            if colorless {
                return neutral_color;
            }
            let hue = persisted_hue.unwrap_or_else(|| stable_hue(&row.group_id));
            let (s, l) = if is_dark {
                (S_DARK, L_DARK)
            } else {
                (S_LIGHT, L_LIGHT)
            };
            cache.hsl_to_color(hue, s, l)
        }
    }
}

/// pickCourseColorIntWithGroupRows (:439-470)。
pub fn pick_course_color_int_with_group_rows(
    row: &Course,
    group_rows: &[Course],
    is_dark: bool,
    neutral_color_int: u32,
    colorless: bool,
    persisted_hue: Option<f32>,
    cache: &mut CourseColorCache,
) -> u32 {
    match row.color_mode {
        course_color_mode::CUSTOM => cache
            .safe_parse_color_int(&row.color)
            .unwrap_or(neutral_color_int),
        course_color_mode::AUTO => {
            if colorless {
                return neutral_color_int;
            }
            let source = group_source_color_hex(group_rows);
            let hue = GoldenAngleColor::for_row(row, group_rows, Some(&source), persisted_hue);
            let (s, l) = GoldenAngleColor::hsl(hue, is_dark);
            cache.hsl_to_color_int(hue, s, l)
        }
        _ => {
            if has_custom_color(row) {
                if let Some(v) = cache.safe_parse_color_int(&row.color) {
                    return v;
                }
            }
            if colorless {
                return neutral_color_int;
            }
            let hue = persisted_hue.unwrap_or_else(|| stable_hue(&row.group_id));
            let (s, l) = if is_dark {
                (S_DARK, L_DARK)
            } else {
                (S_LIGHT, L_LIGHT)
            };
            cache.hsl_to_color_int(hue, s, l)
        }
    }
}

/// groupSourceColorHex (:473-479): GROUP 行中 id 最小者的 color; 无 GROUP 行回落全组最小 id。
pub fn group_source_color_hex(group_rows: &[Course]) -> String {
    let min_by_id = |rows: &[&Course]| -> Option<String> {
        let mut best: Option<&Course> = None;
        for r in rows {
            match best {
                None => best = Some(r),
                Some(b) if r.id < b.id => best = Some(r),
                _ => {}
            }
        }
        best.map(|r| r.color.clone())
    };
    let group_rows_filtered: Vec<&Course> = group_rows
        .iter()
        .filter(|r| r.color_mode == course_color_mode::GROUP)
        .collect();
    if let Some(hex) = min_by_id(&group_rows_filtered) {
        return hex;
    }
    let all: Vec<&Course> = group_rows.iter().collect();
    min_by_id(&all).unwrap_or_default()
}

/// GoldenAngleColor (:487-527): AUTO 模式行序黄金角推进, 不落库确定性重算。
pub struct GoldenAngleColor;

impl GoldenAngleColor {
    const GOLDEN_ANGLE_DEG: f32 = 137.508;
    const SATURATION_LIGHT: f32 = 0.55;
    const SATURATION_DARK: f32 = 0.40;
    const LIGHTNESS_LIGHT: f32 = 0.82;
    const LIGHTNESS_DARK: f32 = 0.28;

    /// forRow (:502-513): baseHue = persisted ?: parseHexHue(组色源);
    /// idx = 按 id 稳定排序后 row.id 的首个位置, 查无→0。
    pub fn for_row(
        row: &Course,
        group_rows: &[Course],
        group_source_color_hex: Option<&str>,
        persisted_base_hue: Option<f32>,
    ) -> f32 {
        let base_hue = persisted_base_hue.unwrap_or_else(|| parse_hex_hue(group_source_color_hex));
        let mut sorted: Vec<&Course> = group_rows.iter().collect();
        sorted.sort_by_key(|r| r.id); // 稳定排序 = Kotlin sortedBy
        let idx = sorted.iter().position(|r| r.id == row.id).unwrap_or(0);
        (((base_hue + idx as f32 * Self::GOLDEN_ANGLE_DEG) % 360.0) + 360.0) % 360.0
    }

    /// hsl (:516-518)。
    pub fn hsl(_hue: f32, is_dark: bool) -> (f32, f32) {
        if is_dark {
            (Self::SATURATION_DARK, Self::LIGHTNESS_DARK)
        } else {
            (Self::SATURATION_LIGHT, Self::LIGHTNESS_LIGHT)
        }
    }
}

/// parseHexHue (:520-526): null/空白→0; 解析异常→0。
fn parse_hex_hue(hex: Option<&str>) -> f32 {
    let Some(hex) = hex else { return 0.0 };
    if kotlin_is_blank(hex) {
        return 0.0;
    }
    android_parse_color(hex).map(hue_of_argb).unwrap_or(0.0)
}

// ============================ 写侧胶水 (CourseColorWriteGlue.kt) ============================

/// CourseColorDao 对位 trait (data/dao/CourseColorDao.kt)。
/// 安卓 suspend + Room 事务; 桌面纯逻辑层以同步 trait 注入, IO 实现归 db/wiring 批。
/// getHueMap 返回保序键值对(Room Map 查询序)，读取失败时回空。
/// try_get_hue_map 保留失败信息，供快照回落与写侧跳过补色使用。
pub trait CourseColorDao {
    fn upsert_all(&mut self, rows: &[CourseColor]);
    fn upsert(&mut self, row: CourseColor);
    fn get_hue_map(&mut self, table_key: &str) -> Vec<(String, f32)>;
    fn try_get_hue_map(&mut self, table_key: &str) -> Result<Vec<(String, f32)>, String> {
        Ok(self.get_hue_map(table_key))
    }
    fn get_hue(&mut self, table_key: &str, group_id: &str) -> Option<f32>;
    fn clear(&mut self, table_key: &str);
}

/// 安卓 CourseHueStore.refresh 的整表失败回落；每次失败只记一次，不保留部分结果。
pub(crate) fn hue_map_or_empty(result: Result<Vec<(String, f32)>, String>) -> Vec<(String, f32)> {
    result.unwrap_or_else(|error| {
        eprintln!("[course-color] hue read failed; using default colors: {error}");
        Vec::new()
    })
}

/// FakeDao 对位 (CourseColorRecalcTest.kt:21-30, 追加读计数供 CLASSIC 零读断言)。
/// upsert 语义 = REPLACE 同 (tableKey,groupId); 契约测试与实现同居一模块供复用。
#[derive(Default)]
pub struct FakeDao {
    pub written: Vec<CourseColor>,
    pub read_count: usize,
}

impl FakeDao {
    pub fn new() -> Self {
        Self::default()
    }
}

impl CourseColorDao for FakeDao {
    fn upsert_all(&mut self, rows: &[CourseColor]) {
        for r in rows {
            self.upsert(r.clone());
        }
    }

    fn upsert(&mut self, row: CourseColor) {
        if let Some(existing) = self
            .written
            .iter_mut()
            .find(|r| r.table_key == row.table_key && r.group_id == row.group_id)
        {
            *existing = row;
        } else {
            self.written.push(row);
        }
    }

    fn get_hue_map(&mut self, table_key: &str) -> Vec<(String, f32)> {
        self.read_count += 1;
        self.written
            .iter()
            .filter(|r| r.table_key == table_key)
            .map(|r| (r.group_id.clone(), r.hue))
            .collect()
    }

    fn get_hue(&mut self, table_key: &str, group_id: &str) -> Option<f32> {
        self.read_count += 1;
        self.written
            .iter()
            .find(|r| r.table_key == table_key && r.group_id == group_id)
            .map(|r| r.hue)
    }

    fn clear(&mut self, table_key: &str) {
        self.written.retain(|r| r.table_key != table_key);
    }
}

/// CourseColorWriteGlue 对位。安卓 ctx 读 prefs/解析 anchor; 桌面把
/// (mode, anchor) 作参数注入(决议函数见 mode.rs), invalidate 通知归 wiring 缝。
pub struct WriteGlue;

impl WriteGlue {
    /// persistNewGroupHues (:31-55): CLASSIC 零读零写; 只给表中查无的新组补色;
    /// 既有组钉死; 空白 gid 过滤 + distinct 保序。
    pub fn persist_new_group_hues(
        mode: i32,
        anchor: Option<f32>,
        dao: &mut dyn CourseColorDao,
        entities: &[Course],
    ) -> Vec<(String, f32)> {
        if mode == COURSE_COLOR_MODE_CLASSIC {
            return Vec::new();
        }
        let Some(anchor) = anchor else {
            return Vec::new();
        };
        let table_key = CourseColor::GLOBAL_TABLE_KEY;
        let persisted = match dao.try_get_hue_map(table_key) {
            Ok(persisted) => persisted,
            Err(error) => {
                // 无法判定哪些组已有色相，禁止把空回落当作缺失数据覆盖原记录。
                eprintln!("[course-color] hue read failed; skipping hue writes: {error}");
                return Vec::new();
            }
        };
        let mut new_gids: Vec<String> = Vec::new();
        for e in entities {
            let gid = &e.group_id;
            if kotlin_is_blank(gid) || persisted.iter().any(|(g, _)| g == gid) {
                continue;
            }
            if !new_gids.iter().any(|g| g == gid) {
                new_gids.push(gid.clone());
            }
        }
        if new_gids.is_empty() {
            return Vec::new();
        }
        let existing: Vec<f32> = persisted.iter().map(|(_, h)| *h).collect();
        let plan = plan_hues_for_groups(Some(anchor), &existing, &new_gids);
        if !plan.is_empty() {
            let rows: Vec<CourseColor> = plan
                .iter()
                .map(|(gid, hue)| CourseColor {
                    table_key: table_key.to_string(),
                    group_id: gid.clone(),
                    hue: *hue,
                })
                .collect();
            dao.upsert_all(&rows);
            // CourseHueStore.invalidate() 通知归 wiring 批(异步管线缝)。
        }
        plan
    }

    /// recalcWithAnchor (:68-82): 全表重算, anchor=None 零写;
    /// 非空白去重保序; 换 anchor 重排所有组(用户批准行为)。
    pub fn recalc_with_anchor(
        anchor: Option<f32>,
        dao: &mut dyn CourseColorDao,
        gids: &[String],
    ) -> Vec<(String, f32)> {
        let mut distinct: Vec<String> = Vec::new();
        for g in gids {
            if kotlin_is_blank(g) {
                continue;
            }
            if !distinct.iter().any(|d| d == g) {
                distinct.push(g.clone());
            }
        }
        let plan = plan_hues_for_groups(anchor, &[], &distinct);
        if !plan.is_empty() {
            let rows: Vec<CourseColor> = plan
                .iter()
                .map(|(gid, hue)| CourseColor {
                    table_key: CourseColor::GLOBAL_TABLE_KEY.to_string(),
                    group_id: gid.clone(),
                    hue: *hue,
                })
                .collect();
            dao.upsert_all(&rows);
        }
        plan
    }

    /// recalcAll (:85-90): Context 系入口对位, 返回重算组数。
    pub fn recalc_all(
        mode: i32,
        anchor: Option<f32>,
        dao: &mut dyn CourseColorDao,
        gids: &[String],
    ) -> usize {
        if mode == COURSE_COLOR_MODE_CLASSIC {
            return 0;
        }
        if anchor.is_none() {
            return 0;
        }
        Self::recalc_with_anchor(anchor, dao, gids).len()
    }
}

/// CourseHueStore 对位 (CourseHueStore.kt:35-94): 渲染层只读快照。
/// 协程刷新/changeBus 订阅归 wiring 批; 本层保留 refresh/hue_for/invalidate 纯语义。
#[derive(Default)]
pub struct CourseHueStore {
    hue_map: Vec<(String, f32)>,
    invalidate_pending: bool,
}

impl CourseHueStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// hueFor (:53): CLASSIC/查无 → None → 渲染走 stableHue 老路径。
    pub fn hue_for(&self, group_id: &str) -> Option<f32> {
        self.hue_map
            .iter()
            .find(|(g, _)| g == group_id)
            .map(|(_, h)| *h)
    }

    /// invalidate (:74-76): 置待刷新标记, wiring 层消费后调 refresh。
    pub fn invalidate(&mut self) {
        self.invalidate_pending = true;
    }

    pub fn take_invalidate(&mut self) -> bool {
        std::mem::take(&mut self.invalidate_pending)
    }

    /// refresh (:82-93): CLASSIC → 空快照；否则读全局表，失败也用空快照。
    pub fn refresh(&mut self, mode: i32, dao: &mut dyn CourseColorDao) {
        self.hue_map = if mode == COURSE_COLOR_MODE_CLASSIC {
            Vec::new()
        } else {
            hue_map_or_empty(dao.try_get_hue_map(CourseColor::GLOBAL_TABLE_KEY))
        };
    }
}
