//! Classic M3 色板 — WakeUpColorScheme + 全部预设逐值移植 (task shell-2)。
//! 安卓源: 冻结参照树 b356e2349 ui/theme/Theme.kt:48-228 与 ui/theme/ThemePresets.kt 全文。
//!
//! 角色数事实核定: 源 WakeUpColorScheme 恰为 30 个字段 (brief 写 31, 以源为准,
//! 差异记录见 task-shell-2-report.md)。色值以 u32 ARGB 逐位保存, egui Color32
//! 仅在不透明色 (全部预设 alpha=FF) 下与 ARGB 一一对应。
//!
//! wakeToM3Scheme (Theme.kt:91-116) 三分支共用同一份 30 角色同名同值直传;
//! 桌面无 androidx M3 ColorScheme 类型, 等价映射即恒等 (wake_to_m3),
//! m3SchemeToWake 反向 (:122-133) 同为恒等, 由契约测试锁全角色往返不变。

use egui::Color32;

/// 30 色彩角色, 顺序 = Theme.kt:48-84 字段声明顺序。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ColorRole {
    Primary,
    OnPrimary,
    PrimaryContainer,
    OnPrimaryContainer,
    Secondary,
    OnSecondary,
    SecondaryContainer,
    OnSecondaryContainer,
    Tertiary,
    OnTertiary,
    TertiaryContainer,
    OnTertiaryContainer,
    Background,
    OnBackground,
    Surface,
    OnSurface,
    SurfaceVariant,
    OnSurfaceVariant,
    SurfaceContainerLowest,
    SurfaceContainerLow,
    SurfaceContainer,
    SurfaceContainerHigh,
    SurfaceContainerHighest,
    Outline,
    OutlineVariant,
    Scrim,
    Error,
    OnError,
    ErrorContainer,
    OnErrorContainer,
}

impl ColorRole {
    pub const ALL: [ColorRole; 30] = [
        ColorRole::Primary,
        ColorRole::OnPrimary,
        ColorRole::PrimaryContainer,
        ColorRole::OnPrimaryContainer,
        ColorRole::Secondary,
        ColorRole::OnSecondary,
        ColorRole::SecondaryContainer,
        ColorRole::OnSecondaryContainer,
        ColorRole::Tertiary,
        ColorRole::OnTertiary,
        ColorRole::TertiaryContainer,
        ColorRole::OnTertiaryContainer,
        ColorRole::Background,
        ColorRole::OnBackground,
        ColorRole::Surface,
        ColorRole::OnSurface,
        ColorRole::SurfaceVariant,
        ColorRole::OnSurfaceVariant,
        ColorRole::SurfaceContainerLowest,
        ColorRole::SurfaceContainerLow,
        ColorRole::SurfaceContainer,
        ColorRole::SurfaceContainerHigh,
        ColorRole::SurfaceContainerHighest,
        ColorRole::Outline,
        ColorRole::OutlineVariant,
        ColorRole::Scrim,
        ColorRole::Error,
        ColorRole::OnError,
        ColorRole::ErrorContainer,
        ColorRole::OnErrorContainer,
    ];
}

/// 不透明 ARGB → Color32 (预设与派生色 alpha 恒 FF, 预乘存储无差别)。
pub const fn color_from_argb(argb: u32) -> Color32 {
    Color32::from_rgb(
        ((argb >> 16) & 0xFF) as u8,
        ((argb >> 8) & 0xFF) as u8,
        (argb & 0xFF) as u8,
    )
}

/// Color32 → u32 ARGB (不透明路径; alpha 通道原样保留)。
pub fn to_argb(c: Color32) -> u32 {
    let [r, g, b, a] = c.to_array();
    ((a as u32) << 24) | ((r as u32) << 16) | ((g as u32) << 8) | b as u32
}

/// WakeUpColorScheme 对位 struct — 30 角色, 字段序与源一致。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WakeUpColorScheme {
    pub primary: Color32,
    pub on_primary: Color32,
    pub primary_container: Color32,
    pub on_primary_container: Color32,
    pub secondary: Color32,
    pub on_secondary: Color32,
    pub secondary_container: Color32,
    pub on_secondary_container: Color32,
    pub tertiary: Color32,
    pub on_tertiary: Color32,
    pub tertiary_container: Color32,
    pub on_tertiary_container: Color32,
    pub background: Color32,
    pub on_background: Color32,
    pub surface: Color32,
    pub on_surface: Color32,
    pub surface_variant: Color32,
    pub on_surface_variant: Color32,
    pub surface_container_lowest: Color32,
    pub surface_container_low: Color32,
    pub surface_container: Color32,
    pub surface_container_high: Color32,
    pub surface_container_highest: Color32,
    pub outline: Color32,
    pub outline_variant: Color32,
    pub scrim: Color32,
    pub error: Color32,
    pub on_error: Color32,
    pub error_container: Color32,
    pub on_error_container: Color32,
}

impl WakeUpColorScheme {
    /// 按角色取值。
    pub fn get(&self, role: ColorRole) -> Color32 {
        match role {
            ColorRole::Primary => self.primary,
            ColorRole::OnPrimary => self.on_primary,
            ColorRole::PrimaryContainer => self.primary_container,
            ColorRole::OnPrimaryContainer => self.on_primary_container,
            ColorRole::Secondary => self.secondary,
            ColorRole::OnSecondary => self.on_secondary,
            ColorRole::SecondaryContainer => self.secondary_container,
            ColorRole::OnSecondaryContainer => self.on_secondary_container,
            ColorRole::Tertiary => self.tertiary,
            ColorRole::OnTertiary => self.on_tertiary,
            ColorRole::TertiaryContainer => self.tertiary_container,
            ColorRole::OnTertiaryContainer => self.on_tertiary_container,
            ColorRole::Background => self.background,
            ColorRole::OnBackground => self.on_background,
            ColorRole::Surface => self.surface,
            ColorRole::OnSurface => self.on_surface,
            ColorRole::SurfaceVariant => self.surface_variant,
            ColorRole::OnSurfaceVariant => self.on_surface_variant,
            ColorRole::SurfaceContainerLowest => self.surface_container_lowest,
            ColorRole::SurfaceContainerLow => self.surface_container_low,
            ColorRole::SurfaceContainer => self.surface_container,
            ColorRole::SurfaceContainerHigh => self.surface_container_high,
            ColorRole::SurfaceContainerHighest => self.surface_container_highest,
            ColorRole::Outline => self.outline,
            ColorRole::OutlineVariant => self.outline_variant,
            ColorRole::Scrim => self.scrim,
            ColorRole::Error => self.error,
            ColorRole::OnError => self.on_error,
            ColorRole::ErrorContainer => self.error_container,
            ColorRole::OnErrorContainer => self.on_error_container,
        }
    }

    /// (角色, 颜色) 全量列表, 顺序 = 源字段声明顺序。
    pub fn roles(&self) -> [(ColorRole, Color32); 30] {
        ColorRole::ALL.map(|r| (r, self.get(r)))
    }
}

/// Theme.kt:91-116 wakeToM3Scheme 等价: 30 角色同名同值直传 → 桌面恒等映射。
pub fn wake_to_m3(scheme: &WakeUpColorScheme) -> WakeUpColorScheme {
    *scheme
}

/// Theme.kt:122-133 m3SchemeToWake 等价 (dynamic 分支回写): 同为恒等。
pub fn m3_to_wake(scheme: &WakeUpColorScheme) -> WakeUpColorScheme {
    *scheme
}

/// Theme.kt:135-171 LightScheme (默认淡紫 light)。
pub fn light_scheme() -> WakeUpColorScheme {
    WakeUpColorScheme {
        primary: color_from_argb(0xFF6750A4),
        on_primary: color_from_argb(0xFFFFFFFF),
        primary_container: color_from_argb(0xFFEADDFF),
        on_primary_container: color_from_argb(0xFF21005D),
        secondary: color_from_argb(0xFF625B71),
        on_secondary: color_from_argb(0xFFFFFFFF),
        secondary_container: color_from_argb(0xFFE8DEF8),
        on_secondary_container: color_from_argb(0xFF1D192B),
        tertiary: color_from_argb(0xFF7D5260),
        on_tertiary: color_from_argb(0xFFFFFFFF),
        tertiary_container: color_from_argb(0xFFFFD8E4),
        on_tertiary_container: color_from_argb(0xFF31111D),
        background: color_from_argb(0xFFFEF7FF),
        on_background: color_from_argb(0xFF1D1B20),
        surface: color_from_argb(0xFFFEF7FF),
        on_surface: color_from_argb(0xFF1D1B20),
        surface_variant: color_from_argb(0xFFE7E0EC),
        on_surface_variant: color_from_argb(0xFF49454F),
        surface_container_lowest: color_from_argb(0xFFFFFFFF),
        surface_container_low: color_from_argb(0xFFF7F2FA),
        surface_container: color_from_argb(0xFFF3EDF7),
        surface_container_high: color_from_argb(0xFFECE6F0),
        surface_container_highest: color_from_argb(0xFFE6E0E9),
        outline: color_from_argb(0xFF79747E),
        outline_variant: color_from_argb(0xFFCAC4D0),
        scrim: color_from_argb(0xFF000000),
        error: color_from_argb(0xFFB3261E),
        on_error: color_from_argb(0xFFFFFFFF),
        error_container: color_from_argb(0xFFF9DEDC),
        on_error_container: color_from_argb(0xFF410E0B),
    }
}

/// Theme.kt:173-209 DarkScheme (默认淡紫 dark)。
pub fn dark_scheme() -> WakeUpColorScheme {
    WakeUpColorScheme {
        primary: color_from_argb(0xFFD0BCFF),
        on_primary: color_from_argb(0xFF381E72),
        primary_container: color_from_argb(0xFF4F378B),
        on_primary_container: color_from_argb(0xFFEADDFF),
        secondary: color_from_argb(0xFFCCC2DC),
        on_secondary: color_from_argb(0xFF332D41),
        secondary_container: color_from_argb(0xFF4A4458),
        on_secondary_container: color_from_argb(0xFFE8DEF8),
        tertiary: color_from_argb(0xFFEFB8C8),
        on_tertiary: color_from_argb(0xFF492532),
        tertiary_container: color_from_argb(0xFF633B48),
        on_tertiary_container: color_from_argb(0xFFFFD8E4),
        background: color_from_argb(0xFF141218),
        on_background: color_from_argb(0xFFE6E0E9),
        surface: color_from_argb(0xFF141218),
        on_surface: color_from_argb(0xFFE6E0E9),
        surface_variant: color_from_argb(0xFF49454F),
        on_surface_variant: color_from_argb(0xFFCAC4D0),
        surface_container_lowest: color_from_argb(0xFF0F0D13),
        surface_container_low: color_from_argb(0xFF1D1B20),
        surface_container: color_from_argb(0xFF211F26),
        surface_container_high: color_from_argb(0xFF2B2930),
        surface_container_highest: color_from_argb(0xFF36343B),
        outline: color_from_argb(0xFF938F99),
        outline_variant: color_from_argb(0xFF49454F),
        scrim: color_from_argb(0xFF000000),
        error: color_from_argb(0xFFF2B8B5),
        on_error: color_from_argb(0xFF601410),
        error_container: color_from_argb(0xFF8C1D18),
        on_error_container: color_from_argb(0xFFF9DEDC),
    }
}

/// ThemePresets.kt SpringLight。
pub fn spring_light() -> WakeUpColorScheme {
    WakeUpColorScheme {
        primary: color_from_argb(0xFF386A20),
        on_primary: color_from_argb(0xFFFFFFFF),
        primary_container: color_from_argb(0xFFB7F397),
        on_primary_container: color_from_argb(0xFF002200),
        secondary: color_from_argb(0xFF55624C),
        on_secondary: color_from_argb(0xFFFFFFFF),
        secondary_container: color_from_argb(0xFFD9E7CC),
        on_secondary_container: color_from_argb(0xFF131F0F),
        tertiary: color_from_argb(0xFF386666),
        on_tertiary: color_from_argb(0xFFFFFFFF),
        tertiary_container: color_from_argb(0xFFBCEBEB),
        on_tertiary_container: color_from_argb(0xFF002020),
        background: color_from_argb(0xFFFCFDF6),
        on_background: color_from_argb(0xFF1A1C18),
        surface: color_from_argb(0xFFFCFDF6),
        on_surface: color_from_argb(0xFF1A1C18),
        surface_variant: color_from_argb(0xFFDFE4D7),
        on_surface_variant: color_from_argb(0xFF43483E),
        surface_container_lowest: color_from_argb(0xFFFFFFFF),
        surface_container_low: color_from_argb(0xFFF6F7F0),
        surface_container: color_from_argb(0xFFF0F1EA),
        surface_container_high: color_from_argb(0xFFEAEBE5),
        surface_container_highest: color_from_argb(0xFFE4E5DF),
        outline: color_from_argb(0xFF74796D),
        outline_variant: color_from_argb(0xFFC4C8BC),
        scrim: color_from_argb(0xFF000000),
        error: color_from_argb(0xFFBA1A1A),
        on_error: color_from_argb(0xFFFFFFFF),
        error_container: color_from_argb(0xFFFFDAD6),
        on_error_container: color_from_argb(0xFF410002),
    }
}

/// ThemePresets.kt SpringDark。
pub fn spring_dark() -> WakeUpColorScheme {
    WakeUpColorScheme {
        primary: color_from_argb(0xFF9CD67D),
        on_primary: color_from_argb(0xFF0A3900),
        primary_container: color_from_argb(0xFF1E5109),
        on_primary_container: color_from_argb(0xFFB7F397),
        secondary: color_from_argb(0xFFBDCBB1),
        on_secondary: color_from_argb(0xFF273420),
        secondary_container: color_from_argb(0xFF3D4B35),
        on_secondary_container: color_from_argb(0xFFD9E7CC),
        tertiary: color_from_argb(0xFFA0CFCF),
        on_tertiary: color_from_argb(0xFF003737),
        tertiary_container: color_from_argb(0xFF1E4E4E),
        on_tertiary_container: color_from_argb(0xFFBCEBEB),
        background: color_from_argb(0xFF1A1C18),
        on_background: color_from_argb(0xFFE3E3DC),
        surface: color_from_argb(0xFF1A1C18),
        on_surface: color_from_argb(0xFFE3E3DC),
        surface_variant: color_from_argb(0xFF43483E),
        on_surface_variant: color_from_argb(0xFFC4C8BC),
        surface_container_lowest: color_from_argb(0xFF0D0F0C),
        surface_container_low: color_from_argb(0xFF22241F),
        surface_container: color_from_argb(0xFF262924),
        surface_container_high: color_from_argb(0xFF31332E),
        surface_container_highest: color_from_argb(0xFF3C3E39),
        outline: color_from_argb(0xFF8E9387),
        outline_variant: color_from_argb(0xFF43483E),
        scrim: color_from_argb(0xFF000000),
        error: color_from_argb(0xFFFFB4AB),
        on_error: color_from_argb(0xFF690005),
        error_container: color_from_argb(0xFF93000A),
        on_error_container: color_from_argb(0xFFFFDAD6),
    }
}

/// ThemePresets.kt OceanLight。
pub fn ocean_light() -> WakeUpColorScheme {
    WakeUpColorScheme {
        primary: color_from_argb(0xFF0061A4),
        on_primary: color_from_argb(0xFFFFFFFF),
        primary_container: color_from_argb(0xFFD1E4FF),
        on_primary_container: color_from_argb(0xFF001D36),
        secondary: color_from_argb(0xFF535F70),
        on_secondary: color_from_argb(0xFFFFFFFF),
        secondary_container: color_from_argb(0xFFD7E3F7),
        on_secondary_container: color_from_argb(0xFF101C2B),
        tertiary: color_from_argb(0xFF6B5778),
        on_tertiary: color_from_argb(0xFFFFFFFF),
        tertiary_container: color_from_argb(0xFFF2DAFF),
        on_tertiary_container: color_from_argb(0xFF251431),
        background: color_from_argb(0xFFFDFCFF),
        on_background: color_from_argb(0xFF1A1C1E),
        surface: color_from_argb(0xFFFDFCFF),
        on_surface: color_from_argb(0xFF1A1C1E),
        surface_variant: color_from_argb(0xFFDFE2EB),
        on_surface_variant: color_from_argb(0xFF43474E),
        surface_container_lowest: color_from_argb(0xFFFFFFFF),
        surface_container_low: color_from_argb(0xFFF7F8FA),
        surface_container: color_from_argb(0xFFEEF0F4),
        surface_container_high: color_from_argb(0xFFE8E9EE),
        surface_container_highest: color_from_argb(0xFFE2E3E8),
        outline: color_from_argb(0xFF73777F),
        outline_variant: color_from_argb(0xFFC3C7CF),
        scrim: color_from_argb(0xFF000000),
        error: color_from_argb(0xFFBA1A1A),
        on_error: color_from_argb(0xFFFFFFFF),
        error_container: color_from_argb(0xFFFFDAD6),
        on_error_container: color_from_argb(0xFF410002),
    }
}

/// ThemePresets.kt OceanDark。
pub fn ocean_dark() -> WakeUpColorScheme {
    WakeUpColorScheme {
        primary: color_from_argb(0xFF9ECAFF),
        on_primary: color_from_argb(0xFF003258),
        primary_container: color_from_argb(0xFF00497D),
        on_primary_container: color_from_argb(0xFFD1E4FF),
        secondary: color_from_argb(0xFFBBC7DB),
        on_secondary: color_from_argb(0xFF253140),
        secondary_container: color_from_argb(0xFF3B4858),
        on_secondary_container: color_from_argb(0xFFD7E3F7),
        tertiary: color_from_argb(0xFFD6BEE4),
        on_tertiary: color_from_argb(0xFF3B2948),
        tertiary_container: color_from_argb(0xFF523F5F),
        on_tertiary_container: color_from_argb(0xFFF2DAFF),
        background: color_from_argb(0xFF1A1C1E),
        on_background: color_from_argb(0xFFE3E2E6),
        surface: color_from_argb(0xFF1A1C1E),
        on_surface: color_from_argb(0xFFE3E2E6),
        surface_variant: color_from_argb(0xFF43474E),
        on_surface_variant: color_from_argb(0xFFC3C7CF),
        surface_container_lowest: color_from_argb(0xFF0D0F12),
        surface_container_low: color_from_argb(0xFF222426),
        surface_container: color_from_argb(0xFF26282C),
        surface_container_high: color_from_argb(0xFF313338),
        surface_container_highest: color_from_argb(0xFF3C3E43),
        outline: color_from_argb(0xFF8D9199),
        outline_variant: color_from_argb(0xFF43474E),
        scrim: color_from_argb(0xFF000000),
        error: color_from_argb(0xFFFFB4AB),
        on_error: color_from_argb(0xFF690005),
        error_container: color_from_argb(0xFF93000A),
        on_error_container: color_from_argb(0xFFFFDAD6),
    }
}

/// ThemePresets.kt PeachLight。
pub fn peach_light() -> WakeUpColorScheme {
    WakeUpColorScheme {
        primary: color_from_argb(0xFF9D4400),
        on_primary: color_from_argb(0xFFFFFFFF),
        primary_container: color_from_argb(0xFFFFDBC8),
        on_primary_container: color_from_argb(0xFF341000),
        secondary: color_from_argb(0xFF765848),
        on_secondary: color_from_argb(0xFFFFFFFF),
        secondary_container: color_from_argb(0xFFFFDBC8),
        on_secondary_container: color_from_argb(0xFF2B160A),
        tertiary: color_from_argb(0xFF636032),
        on_tertiary: color_from_argb(0xFFFFFFFF),
        tertiary_container: color_from_argb(0xFFE9E4AA),
        on_tertiary_container: color_from_argb(0xFF1E1C00),
        background: color_from_argb(0xFFFFFBFF),
        on_background: color_from_argb(0xFF201A17),
        surface: color_from_argb(0xFFFFFBFF),
        on_surface: color_from_argb(0xFF201A17),
        surface_variant: color_from_argb(0xFFF4DED4),
        on_surface_variant: color_from_argb(0xFF52443D),
        surface_container_lowest: color_from_argb(0xFFFFFFFF),
        surface_container_low: color_from_argb(0xFFFFF4ED),
        surface_container: color_from_argb(0xFFFCEEE5),
        surface_container_high: color_from_argb(0xFFF6E8DE),
        surface_container_highest: color_from_argb(0xFFF0E2D7),
        outline: color_from_argb(0xFF85746C),
        outline_variant: color_from_argb(0xFFD7C2B8),
        scrim: color_from_argb(0xFF000000),
        error: color_from_argb(0xFFBA1A1A),
        on_error: color_from_argb(0xFFFFFFFF),
        error_container: color_from_argb(0xFFFFDAD6),
        on_error_container: color_from_argb(0xFF410002),
    }
}

/// ThemePresets.kt PeachDark。
pub fn peach_dark() -> WakeUpColorScheme {
    WakeUpColorScheme {
        primary: color_from_argb(0xFFFFB689),
        on_primary: color_from_argb(0xFF552100),
        primary_container: color_from_argb(0xFF783200),
        on_primary_container: color_from_argb(0xFFFFDBC8),
        secondary: color_from_argb(0xFFE6C0AB),
        on_secondary: color_from_argb(0xFF442B1D),
        secondary_container: color_from_argb(0xFF5D4132),
        on_secondary_container: color_from_argb(0xFFFFDBC8),
        tertiary: color_from_argb(0xFFCCC890),
        on_tertiary: color_from_argb(0xFF333208),
        tertiary_container: color_from_argb(0xFF4A481D),
        on_tertiary_container: color_from_argb(0xFFE9E4AA),
        background: color_from_argb(0xFF201A17),
        on_background: color_from_argb(0xFFECE0DA),
        surface: color_from_argb(0xFF201A17),
        on_surface: color_from_argb(0xFFECE0DA),
        surface_variant: color_from_argb(0xFF52443D),
        on_surface_variant: color_from_argb(0xFFD7C2B8),
        surface_container_lowest: color_from_argb(0xFF1A120E),
        surface_container_low: color_from_argb(0xFF28221E),
        surface_container: color_from_argb(0xFF2D2622),
        surface_container_high: color_from_argb(0xFF38312D),
        surface_container_highest: color_from_argb(0xFF433C37),
        outline: color_from_argb(0xFFA08D84),
        outline_variant: color_from_argb(0xFF52443D),
        scrim: color_from_argb(0xFF000000),
        error: color_from_argb(0xFFFFB4AB),
        on_error: color_from_argb(0xFF690005),
        error_container: color_from_argb(0xFF93000A),
        on_error_container: color_from_argb(0xFFFFDAD6),
    }
}

/// ThemePresets.kt SlateLight。
pub fn slate_light() -> WakeUpColorScheme {
    WakeUpColorScheme {
        primary: color_from_argb(0xFF3F4945),
        on_primary: color_from_argb(0xFFFFFFFF),
        primary_container: color_from_argb(0xFFC3D2CD),
        on_primary_container: color_from_argb(0xFF00201C),
        secondary: color_from_argb(0xFF4F635E),
        on_secondary: color_from_argb(0xFFFFFFFF),
        secondary_container: color_from_argb(0xFFD2E7E0),
        on_secondary_container: color_from_argb(0xFF0B1D1A),
        tertiary: color_from_argb(0xFF3D6373),
        on_tertiary: color_from_argb(0xFFFFFFFF),
        tertiary_container: color_from_argb(0xFFC0E8FA),
        on_tertiary_container: color_from_argb(0xFF001F29),
        background: color_from_argb(0xFFFAFDFB),
        on_background: color_from_argb(0xFF191C1B),
        surface: color_from_argb(0xFFFAFDFB),
        on_surface: color_from_argb(0xFF191C1B),
        surface_variant: color_from_argb(0xFFDBE5E1),
        on_surface_variant: color_from_argb(0xFF3F4945),
        surface_container_lowest: color_from_argb(0xFFFFFFFF),
        surface_container_low: color_from_argb(0xFFF4F6F4),
        surface_container: color_from_argb(0xFFEEF1EE),
        surface_container_high: color_from_argb(0xFFE8EBE9),
        surface_container_highest: color_from_argb(0xFFE2E5E3),
        outline: color_from_argb(0xFF6F7975),
        outline_variant: color_from_argb(0xFFBEC9C4),
        scrim: color_from_argb(0xFF000000),
        error: color_from_argb(0xFFBA1A1A),
        on_error: color_from_argb(0xFFFFFFFF),
        error_container: color_from_argb(0xFFFFDAD6),
        on_error_container: color_from_argb(0xFF410002),
    }
}

/// ThemePresets.kt SlateDark。
pub fn slate_dark() -> WakeUpColorScheme {
    WakeUpColorScheme {
        primary: color_from_argb(0xFFA7C2BD),
        on_primary: color_from_argb(0xFF0E2E29),
        primary_container: color_from_argb(0xFF25403C),
        on_primary_container: color_from_argb(0xFFC3D2CD),
        secondary: color_from_argb(0xFFB6CBC4),
        on_secondary: color_from_argb(0xFF213530),
        secondary_container: color_from_argb(0xFF384B47),
        on_secondary_container: color_from_argb(0xFFD2E7E0),
        tertiary: color_from_argb(0xFFA4CCDE),
        on_tertiary: color_from_argb(0xFF073542),
        tertiary_container: color_from_argb(0xFF234B5A),
        on_tertiary_container: color_from_argb(0xFFC0E8FA),
        background: color_from_argb(0xFF191C1B),
        on_background: color_from_argb(0xFFE0E3E0),
        surface: color_from_argb(0xFF191C1B),
        on_surface: color_from_argb(0xFFE0E3E0),
        surface_variant: color_from_argb(0xFF3F4945),
        on_surface_variant: color_from_argb(0xFFBEC9C4),
        surface_container_lowest: color_from_argb(0xFF0B0F0E),
        surface_container_low: color_from_argb(0xFF212523),
        surface_container: color_from_argb(0xFF252927),
        surface_container_high: color_from_argb(0xFF303432),
        surface_container_highest: color_from_argb(0xFF3B3F3D),
        outline: color_from_argb(0xFF89938F),
        outline_variant: color_from_argb(0xFF3F4945),
        scrim: color_from_argb(0xFF000000),
        error: color_from_argb(0xFFFFB4AB),
        on_error: color_from_argb(0xFF690005),
        error_container: color_from_argb(0xFF93000A),
        on_error_container: color_from_argb(0xFFFFDAD6),
    }
}

/// Theme.kt:222-228 CoursePalette 明暗探针 (亮=primaryContainer)。
pub fn light_course_palette_primary() -> Color32 {
    color_from_argb(0xFFEADDFF)
}

pub fn dark_course_palette_primary() -> Color32 {
    color_from_argb(0xFF4F378B)
}

// ===== ThemePresets.kt 预设表 =====

pub const KEY_DEFAULT: &str = "default";
pub const KEY_SPRING: &str = "spring";
pub const KEY_OCEAN: &str = "ocean";
pub const KEY_PEACH: &str = "peach";
pub const KEY_SLATE: &str = "slate";
pub const KEY_SYSTEM: &str = "system";

/// ThemePresets.kt:34 — theme_key 存 "custom:<uuid>" 走自定义派生分支。
pub const CUSTOM_KEY_PREFIX: &str = "custom:";

/// ThemePreset 对位: key + 显示名 (strings.xml:956-960) + light/dark 一对。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThemePreset {
    pub key: &'static str,
    /// 显示名资源键；绘制时解析，主题实例不缓存已翻译文字。
    pub name: &'static str,
    pub light: WakeUpColorScheme,
    pub dark: WakeUpColorScheme,
}

pub fn default_preset() -> ThemePreset {
    ThemePreset {
        key: KEY_DEFAULT,
        name: "theme_name_default",
        light: light_scheme(),
        dark: dark_scheme(),
    }
}

pub fn spring_preset() -> ThemePreset {
    ThemePreset {
        key: KEY_SPRING,
        name: "theme_name_spring",
        light: spring_light(),
        dark: spring_dark(),
    }
}

pub fn ocean_preset() -> ThemePreset {
    ThemePreset {
        key: KEY_OCEAN,
        name: "theme_name_ocean",
        light: ocean_light(),
        dark: ocean_dark(),
    }
}

pub fn peach_preset() -> ThemePreset {
    ThemePreset {
        key: KEY_PEACH,
        name: "theme_name_peach",
        light: peach_light(),
        dark: peach_dark(),
    }
}

pub fn slate_preset() -> ThemePreset {
    ThemePreset {
        key: KEY_SLATE,
        name: "theme_name_slate",
        light: slate_light(),
        dark: slate_dark(),
    }
}

/// ThemePresets.kt:372 all — system 不在表内 (provider 特殊分支)。
pub fn all() -> [ThemePreset; 5] {
    [
        default_preset(),
        spring_preset(),
        ocean_preset(),
        peach_preset(),
        slate_preset(),
    ]
}

/// ThemePresets.kt:374-377 byKey: null/未知键 → Default。
pub fn by_key(key: Option<&str>) -> ThemePreset {
    match key {
        None => default_preset(),
        Some(k) => all()
            .into_iter()
            .find(|p| p.key == k)
            .unwrap_or_else(default_preset),
    }
}
