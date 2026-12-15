//! 主题模式/材质切换/供给分支纯逻辑 — 冻结参照树 b356e2349。
//!
//! - AppPrefs.kt(:187-211): isDarkMode/getThemeMode/setThemeMode 三态 + 遗留 dark_mode。
//! - AppPrefs.kt(:426-456) + UiStyle.kt(:6-15): ui_style 单一真相源, dock_theme 停写只读迁移。
//! - Theme.kt(:534-629): SleepyThemeProvider 三分支(custom/system/preset) + 课程色板 + ripple 联动。
//! - CourseColorWriteGlue.kt(:92-137): resolveAnchor/themePrimaryArgb 写侧兜底。
//!
//! 桌面缝: 无 Material You 动态取色(Build.VERSION.SDK_INT >= S 恒假), system 键
//! 落 byKey 未知键 → Default 预设, 与 ThemePresets.byKey 未知键回落同一语义;
//! 色彩缓动(transitioning 48 槽)与组合位置存活属渲染面, 归 screens/wiring 批。

use egui::Color32;
use sleepy_core::prefs::store::{AppPrefs, PrefsStore, UiStyle};

use super::course_color::{resolve_anchor, to_argb_color};
use super::custom::{CustomSchemeDeriver, CustomTheme, CustomThemeStore};
use super::palette::{
    by_key, dark_course_palette_primary, light_course_palette_primary, WakeUpColorScheme,
    CUSTOM_KEY_PREFIX, KEY_SYSTEM,
};

// ===== OS 主题查询接口 (桌面注入; 安卓 = isSystemInDarkTheme()) =====

pub trait OsTheme {
    fn is_dark(&self) -> bool;
}

/// Theme.kt:384-401 语义 alpha 档位, 全 app 只许这几个。
pub mod alpha {
    pub const HIGH_CONTENT: f32 = 0.8;
    pub const HAIRLINE: f32 = 0.3;
    pub const TINTED: f32 = 0.12;
    pub const INACTIVE: f32 = 0.6;
    pub const DRAG_DIM: f32 = 0.38;
}

/// AppPrefs.isDarkMode 对位, OS 主题经 trait 注入(:187-199)。
/// 三态/遗留 dark_mode/类型不符安全 cast 的存取语义在 core-2 AppPrefs::is_dark_mode。
pub fn resolve_theme<S: PrefsStore>(prefs: &AppPrefs<S>, os: &dyn OsTheme) -> bool {
    prefs.is_dark_mode(os.is_dark())
}

/// AppPrefs.getUiStyle 对位(:426-430), 新键缺失读旧 dock_theme, 未知串 Classic。
pub fn resolve_ui_style<S: PrefsStore>(prefs: &AppPrefs<S>) -> UiStyle {
    prefs.get_ui_style()
}

/// uiStyleFlow 的纯逻辑面(:437-445): 初始同步当前值, 之后只在值变化时发事件
/// (distinctUntilChanged), 无重挂载语义 = 状态机本身不携带任何编辑状态。
pub struct UiStyleMachine {
    current: UiStyle,
}

impl UiStyleMachine {
    pub fn new<S: PrefsStore>(prefs: &AppPrefs<S>) -> Self {
        Self {
            current: resolve_ui_style(prefs),
        }
    }

    pub fn current(&self) -> UiStyle {
        self.current
    }

    /// 轮询最新 prefs 值; 与现值不同则更新并 Some(new), 同值 None。
    pub fn poll<S: PrefsStore>(&mut self, prefs: &AppPrefs<S>) -> Option<UiStyle> {
        let next = resolve_ui_style(prefs);
        if next == self.current {
            None
        } else {
            self.current = next;
            Some(next)
        }
    }
}

/// Theme.kt:559-562 / WriteGlue:120-123 同一回落字面量: 已删/损坏自定义主题的默认淡紫。
pub fn fallback_custom_theme() -> CustomTheme {
    CustomTheme {
        id: String::new(),
        name: String::new(),
        primary: "#6750A4".to_string(),
        secondary: "#625B71".to_string(),
        tertiary: "#7D5260".to_string(),
        surface_hue: 265.0,
        surface_chroma: 8.0,
        created_at: 0,
    }
}

/// Theme.kt:576-599 的供给决议结果: scheme + 深浅档 + 材质(CompositionLocal 三件套对位)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThemeResolution {
    pub scheme: WakeUpColorScheme,
    pub dark: bool,
    pub ui_style: UiStyle,
}

impl ThemeResolution {
    /// LocalCoursePalette(:590): 深浅档取 LightCoursePalette/DarkCoursePalette。
    pub fn course_palette_primary(&self) -> Color32 {
        if self.dark {
            dark_course_palette_primary()
        } else {
            light_course_palette_primary()
        }
    }

    /// GlassHost(enabled = uiStyle == LiquidGlass)(:626)
    pub fn glass_host_enabled(&self) -> bool {
        self.ui_style == UiStyle::LiquidGlass
    }

    /// LocalRippleConfiguration: LiquidGlass → null(:598-599)
    pub fn ripple_enabled(&self) -> bool {
        !self.glass_host_enabled()
    }
}

/// SleepyThemeProvider 的 WakeUpColorScheme 三分支解析(:554-589)。
/// custom: 前缀 → store getById → derive, 缺失 → fallback 字面量 derive;
/// system 键桌面无动态取色 → byKey 未知键回落 Default; 其余 byKey 预设。
fn resolve_scheme<S: PrefsStore>(prefs: &AppPrefs<S>, dark: bool) -> WakeUpColorScheme {
    let key = prefs.get_theme_key();
    if key.starts_with(CUSTOM_KEY_PREFIX) {
        let theme = CustomThemeStore::get_by_id(prefs.store(), &key[CUSTOM_KEY_PREFIX.len()..])
            .unwrap_or_else(fallback_custom_theme);
        return CustomSchemeDeriver::derive(&theme, dark);
    }
    let _ = KEY_SYSTEM; // 桌面 dynamic_available=false, system 键与未知键同走 byKey 回落
    let preset = by_key(Some(key.as_str()));
    if dark {
        preset.dark
    } else {
        preset.light
    }
}

/// 完整供给决议: scheme + 课程色板 + 材质联动(ripple/glass host)。
pub fn resolve_theme_scheme<S: PrefsStore>(prefs: &AppPrefs<S>, dark: bool) -> ThemeResolution {
    ThemeResolution {
        scheme: resolve_scheme(prefs, dark),
        dark,
        ui_style: resolve_ui_style(prefs),
    }
}

/// WriteGlue.themePrimaryArgb 对位(:103-129): system 分支桌面不可达(动态取色缝),
/// custom → deriver primary, 其余 preset primary; toArgb 用源的手拼截断式(:132-136)。
pub fn theme_primary_argb<S: PrefsStore>(prefs: &AppPrefs<S>, os: &dyn OsTheme) -> Option<u32> {
    let dark = resolve_theme(prefs, os);
    let scheme = resolve_scheme(prefs, dark);
    Some(to_argb_color(scheme.primary))
}

/// WriteGlue.resolveAnchor 对位(:92-96): 主题 primary ARGB → 三模式 anchor。
pub fn resolve_anchor_from_prefs<S: PrefsStore>(
    prefs: &AppPrefs<S>,
    os: &dyn OsTheme,
) -> Option<f32> {
    let argb = theme_primary_argb(prefs, os)?;
    resolve_anchor(
        prefs.get_course_color_mode(),
        argb,
        prefs.get_course_color_seed_hue(),
    )
}
