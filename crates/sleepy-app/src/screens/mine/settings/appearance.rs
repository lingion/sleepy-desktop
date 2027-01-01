//! 外观页纯逻辑: 分区序/深浅三段/主题网格/底栏样式/界面风格/课程配色四档与试算预览。
//! 基线证据 (冻结 b356e2349) — AppearanceScreen.kt:
//! - :181-205 深浅三段 system/light/dark; :194 同值不写不回调; :199 FOLLOW_THEME
//!   下切深浅重算课程色。
//! - :207-258 主题色彩: 系统卡 + 2 列网格; :221-227 单元序 = 预设 → 自定义 →
//!   加号永远最后 (2026-09-11 用户定稿), :229-254 chunked(2) 奇数行补空位。
//! - :260-278 底栏样式 贴底(0)/悬浮(1); 同值不写。
//! - :279-323 界面风格: glasmio 行式 (index>0 分隔线, 选中行 accent 勾);
//!   经典分段 classic/liquid_glass, 实验标签仅 liquid_glass (:309)。
//! - :325-374 课程配色区挂载; 具体状态机在 :639-733 CourseColorSection:
//!   :656-668 四档 null/CLASSIC(0)/FOLLOW_THEME(1)/CUSTOM(2), selected =
//!   if (colorless) null else mode; :331-334 选 null → colorless=true 落库;
//!   :335-350 非 null 档 → colorless=false 恒写; CUSTOM 且 seed==UNSET → 播种
//!   anchor (hueOf(primary)); 真换档 → 写 mode+重排+刷组件, 同档只清 colorless;
//!   :689-691 CUSTOM 编辑区滑条本地值 coerceAtLeast(0) 且随 seed≥0 回灌;
//!   :697 读数 roundToInt+"°"; :700-709 非玻璃拖动即取整, 玻璃连续, 提交恒取整;
//!   :705-707 预览 items 空 → 5 个 "preview-N" 占位; :711-733 planned 只算
//!   无持久记录的组 (anchor=None → stableHue), persisted 覆盖优先;
//!   :728-737 colorless 隐藏重排按钮。
//! - :380-408 编辑器 overlay: 保存无条件切主题键 custom:<id>; 删除当前主题
//!   回落 default (与 unknown-key 回落语义一致)。
//!   上游单点: 色相公式/规划/锚点全部消费 theme::course_color (已有移植);
//!   常量消费 core-2 prefs::keys; 主题键前缀消费 theme::palette。

use crate::render::strings::resolve_string;
use crate::theme::course_color::{plan_hues_for_groups, stable_hue};
use crate::theme::palette::{CUSTOM_KEY_PREFIX, KEY_DEFAULT};
use sleepy_core::prefs::keys::{
    COURSE_COLOR_MODE_CUSTOM, COURSE_COLOR_MODE_FOLLOW_THEME, COURSE_COLOR_SEED_UNSET,
};

/// 分区 (:181-374)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AppearanceSection {
    pub key: &'static str,
    pub first: bool,
}

pub fn appearance_sections() -> Vec<AppearanceSection> {
    vec![
        AppearanceSection {
            key: "theme_appearance",
            first: true,
        },
        AppearanceSection {
            key: "appearance_section_theme",
            first: false,
        },
        AppearanceSection {
            key: "settings_appearance_navigation",
            first: false,
        },
        AppearanceSection {
            key: "appearance_section_dock_theme",
            first: false,
        },
        AppearanceSection {
            key: "appearance_section_course_color",
            first: false,
        },
    ]
}

/// 深浅三段 (:183-187)。
pub fn theme_mode_options() -> [(&'static str, String); 3] {
    [
        ("system", resolve_string("theme_mode_system")),
        ("light", resolve_string("theme_mode_light")),
        ("dark", resolve_string("theme_mode_dark")),
    ]
}

/// 同值不写 (:194)。
pub fn select_theme_mode(next: &'static str, current: &str) -> Option<&'static str> {
    if next == current {
        None
    } else {
        Some(next)
    }
}

/// 深浅切换落点效果 (G10-016, :193-200): 同值不写不回调(沿用 select_theme_mode);
/// 真换档 → 恒持久化 + 恒回调(由调用方写 prefs/appearance_mode) + 恒刷组件(调用方
/// 职责, 本函数不碰渲染); FOLLOW_THEME 档额外要求重算全部课程色锚点(:199
/// recalcAllCourses, anchor 随新深浅下的 primary 色相改变)。CUSTOM/CLASSIC 档
/// anchor 与深浅无关, 不重算(与 :199 判断一致)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThemeModeChangeEffect {
    pub new_mode: &'static str,
    pub recalc_courses: bool,
}

pub fn theme_mode_change_effect(
    next: &'static str,
    current: &str,
    course_color_mode: i32,
) -> Option<ThemeModeChangeEffect> {
    let new_mode = select_theme_mode(next, current)?;
    Some(ThemeModeChangeEffect {
        new_mode,
        recalc_courses: course_color_mode == COURSE_COLOR_MODE_FOLLOW_THEME,
    })
}

/// 主题网格单元 (:223-227)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ThemeGridCell {
    Preset(String),
    Custom(String),
    NewTheme,
    /// 奇数行补空位 (:254)。
    Padding,
}

pub fn theme_grid_cells(presets: &[&str], custom_ids: &[&str]) -> Vec<ThemeGridCell> {
    let mut cells: Vec<ThemeGridCell> = presets
        .iter()
        .map(|k| ThemeGridCell::Preset((*k).to_string()))
        .collect();
    cells.extend(
        custom_ids
            .iter()
            .map(|id| ThemeGridCell::Custom((*id).to_string())),
    );
    cells.push(ThemeGridCell::NewTheme);
    cells
}

/// chunked(2) + 空位补齐 (:229-254)。
pub fn theme_grid_rows(presets: &[&str], custom_ids: &[&str]) -> Vec<Vec<ThemeGridCell>> {
    let cells = theme_grid_cells(presets, custom_ids);
    cells
        .chunks(2)
        .map(|row| {
            let mut row = row.to_vec();
            while row.len() < 2 {
                row.push(ThemeGridCell::Padding);
            }
            row
        })
        .collect()
}

/// 底栏样式 (:268, :272-275)。
pub fn nav_style_selected(nav_dock: bool) -> usize {
    if nav_dock {
        1
    } else {
        0
    }
}

pub fn select_nav_style(nav_dock: bool, index: usize) -> Option<bool> {
    let on = index == 1;
    if on == nav_dock {
        None
    } else {
        Some(on)
    }
}

/// 界面风格选项 (:284-285, :301-310)。
pub const DOCK_THEME_CLASSIC: &str = "classic";
pub const DOCK_THEME_LIQUID_GLASS: &str = "liquid_glass";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DockThemeOption {
    pub key: &'static str,
    /// 资源键，绘制时解析，保留的模型不会缓存旧语言。
    pub label: &'static str,
    /// 实验标签仅 liquid_glass。
    pub badge: Option<&'static str>,
}

pub fn dock_theme_options() -> [DockThemeOption; 2] {
    [
        DockThemeOption {
            key: DOCK_THEME_CLASSIC,
            label: "dock_theme_classic",
            badge: None,
        },
        DockThemeOption {
            key: DOCK_THEME_LIQUID_GLASS,
            label: "dock_theme_liquid_glass",
            badge: Some("dock_theme_experimental"),
        },
    ]
}

/// 同值不写 (:289, :316)。
pub fn select_dock_theme(current: &str, next: &'static str) -> Option<&'static str> {
    if next == current {
        None
    } else {
        Some(next)
    }
}

/// glasmio 行式 (:286-297)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GlasmioDockRow {
    pub key: &'static str,
    pub selected: bool,
    pub show_top_separator: bool,
    pub trailing_check: bool,
}

pub fn glasmio_dock_rows(selected_key: &str) -> Vec<GlasmioDockRow> {
    dock_theme_options()
        .into_iter()
        .enumerate()
        .map(|(index, option)| GlasmioDockRow {
            key: option.key,
            selected: option.key == selected_key,
            show_top_separator: index > 0,
            trailing_check: option.key == selected_key,
        })
        .collect()
}

pub fn dock_theme_row(key: &str) -> Option<DockThemeOption> {
    dock_theme_options().into_iter().find(|o| o.key == key)
}

/// 课程配色档位 (:656-668)。
pub fn course_color_options() -> [(Option<i32>, &'static str); 4] {
    [
        (None, "course_color_uniform"),
        (Some(0), "course_color_classic"),
        (Some(1), "course_color_follow_theme"),
        (Some(2), "course_color_custom_seed"),
    ]
}

pub fn course_color_selected(colorless: bool, mode: i32) -> Option<i32> {
    if colorless {
        None
    } else {
        Some(mode)
    }
}

/// 无色档枚举 (与常量一一对应)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorMode {
    Classic,
    FollowTheme,
    Custom,
}

/// 选 null → colorless 落库 (:331-334)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ColorlessEffect {
    pub colorless: bool,
    pub persist_colorless: bool,
}

pub fn on_colorless_select() -> ColorlessEffect {
    ColorlessEffect {
        colorless: true,
        persist_colorless: true,
    }
}

/// 非 null 档迁移 (:335-350)。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColorModeChange {
    pub clear_colorless: bool,
    /// Some(hue) = 播种种子。
    pub seed: Option<f32>,
    pub persist_mode: Option<i32>,
    pub recalc: bool,
    pub refresh_widgets: bool,
}

pub fn on_mode_change(
    current_mode: i32,
    current_seed: f32,
    new_mode: i32,
    anchor_hue: f32,
) -> ColorModeChange {
    let changed = new_mode != current_mode;
    let seed = if changed
        && new_mode == COURSE_COLOR_MODE_CUSTOM
        && current_seed == COURSE_COLOR_SEED_UNSET
    {
        Some(anchor_hue)
    } else {
        None
    };
    ColorModeChange {
        clear_colorless: true,
        seed,
        persist_mode: if changed { Some(new_mode) } else { None },
        recalc: changed,
        refresh_widgets: changed,
    }
}

/// CUSTOM 编辑区可见 (:679)。
pub fn seed_row_visible(colorless: bool, mode: i32) -> bool {
    !colorless && mode == COURSE_COLOR_MODE_CUSTOM
}

/// 色相读数 (:697)。
pub fn seed_text(hue: f32) -> String {
    format!("{}°", hue.round() as i32)
}

/// 拖动: 玻璃连续, 非玻璃立即取整 (:700-703)。
pub fn hue_drag(raw: f32, continuous_glass_input: bool) -> f32 {
    if continuous_glass_input {
        raw
    } else {
        raw.round()
    }
}

/// 提交恒取整 (:707-709)。
pub fn hue_commit(raw: f32, _continuous_glass_input: bool) -> f32 {
    raw.round()
}

/// 预览 items (:705-707): 空 → 5 个占位。
pub fn preview_items(gids: &[(String, String)], placeholder: &str) -> Vec<(String, String)> {
    if gids.is_empty() {
        (1..=5)
            .map(|n| (format!("preview-{n}"), placeholder.to_string()))
            .collect()
    } else {
        gids.to_vec()
    }
}

/// 试算规划 (:711-716): anchor None → stableHue 逐组; Some → planHuesForGroups。
pub fn plan_preview_hues(anchor: Option<f32>, items: &[(String, String)]) -> Vec<(String, f32)> {
    let gids: Vec<String> = items.iter().map(|(gid, _)| gid.clone()).collect();
    match anchor {
        None => gids
            .into_iter()
            .map(|gid| {
                let hue = stable_hue(&gid);
                (gid, hue)
            })
            .collect(),
        Some(anchor) => plan_hues_for_groups(Some(anchor), &[], &gids),
    }
}

/// 持久快照覆盖优先 (:711-726)。
pub fn merge_preview_hues(
    planned: &[(String, f32)],
    persisted: &[(String, f32)],
) -> Vec<(String, f32)> {
    planned
        .iter()
        .map(|(gid, hue)| {
            let value = persisted
                .iter()
                .find(|(p, _)| p == gid)
                .map(|(_, v)| *v)
                .unwrap_or(*hue);
            (gid.clone(), value)
        })
        .collect()
}

/// 重排按钮 (:728-737)。
pub fn preview_recalc_visible(colorless: bool) -> bool {
    !colorless
}

/// 编辑器保存 (:385-393): 无条件切 custom:<id>。
pub fn editor_saved_key(theme_id: &str) -> String {
    format!("{CUSTOM_KEY_PREFIX}{theme_id}")
}

/// 编辑器删除 (:397-404): 删的是当前主题才回落 default。
pub fn editor_deleted_key(current_key: &str, theme_id: &str) -> Option<&'static str> {
    if current_key == format!("{CUSTOM_KEY_PREFIX}{theme_id}") {
        Some(KEY_DEFAULT)
    } else {
        None
    }
}
