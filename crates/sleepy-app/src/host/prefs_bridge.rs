//! 交付 1: 宿主启动快照 — 四键全部经 core AppPrefs typed getter
//! (cast_or_panic 崩溃语义单点, 禁另写宽松通道); core UiStyle→shell
//! 接缝枚举全函数双射转换 (shell/nav.rs 接缝参数注释的对位落点)。

use crate::shell::nav::UiStyle as ShellUiStyle;
use crate::shell::tabs::TabSessionState;
use sleepy_core::prefs::store::{AppPrefs, PrefsStore, UiStyle as CoreUiStyle};

/// core UiStyle → shell 接缝枚举 (全函数, 双射)。
pub fn to_shell_ui_style(style: CoreUiStyle) -> ShellUiStyle {
    match style {
        CoreUiStyle::Classic => ShellUiStyle::Classic,
        CoreUiStyle::LiquidGlass => ShellUiStyle::LiquidGlass,
    }
}

/// shell 接缝枚举 → core UiStyle (反向, 双射锁)。
pub fn to_core_ui_style(style: ShellUiStyle) -> CoreUiStyle {
    match style {
        ShellUiStyle::Classic => CoreUiStyle::Classic,
        ShellUiStyle::LiquidGlass => CoreUiStyle::LiquidGlass,
    }
}

/// 宿主启动时从 prefs 读的启动配置快照。
/// start_view 协议对位 MainActivity.kt:257-259 (getStartView == "today" → Tab.Today);
/// nav_dock/ui_style/theme 经 typed getter, 类型损坏 panic 不吞。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostPrefsSnapshot {
    pub start_view: String,
    pub nav_dock: bool,
    pub ui_style: ShellUiStyle,
    pub theme_mode: String,
    pub theme_key: String,
}

impl HostPrefsSnapshot {
    pub fn read<S: PrefsStore>(prefs: &AppPrefs<S>) -> Self {
        Self {
            start_view: prefs.get_start_view(),
            nav_dock: prefs.is_nav_dock(),
            ui_style: to_shell_ui_style(prefs.get_ui_style()),
            theme_mode: prefs.get_theme_mode(),
            theme_key: prefs.get_theme_key(),
        }
    }

    /// 冷启动会话态: start_view 字符串协议直入 TabSessionState::new。
    pub fn new_tab_session(&self) -> TabSessionState {
        TabSessionState::new(&self.start_view)
    }
}

/// host-runtime 义务 14: Segmented 行选中态 prefs 播种。
/// 基线初值点(ScheduleDisplayGroups.kt): :294 subInfo =
/// AppPrefs.getGridSubInfo(默认 "room", AppPrefs.kt:469),
/// :380 style = getHolidayStyle(默认 "grey", :1082)。
/// 无 core 对位键的行返回 None, 宿主回退首项本地态。
pub fn read_segmented<S: PrefsStore>(prefs: &mut AppPrefs<S>, row_key: &str) -> Option<String> {
    match row_key {
        "settings_grid_sub_info" => Some(prefs.get_grid_sub_info()),
        "settings_holiday_style" => Some(prefs.get_holiday_style()),
        _ => None,
    }
}

/// host-runtime 义务 14: Segmented 点击写穿 core typed setter。
/// 基线 onSelect(ScheduleDisplayGroups.kt:315/:408)直接 setXxx,
/// 值域 require 崩溃语义在 core setter 单点。返回是否命中持久化行
/// (true = 已写穿, 宿主负责显式落盘; false = 无对位键, 只留本地态)。
pub fn write_segmented<S: PrefsStore>(prefs: &mut AppPrefs<S>, row_key: &str, value: &str) -> bool {
    match row_key {
        "settings_grid_sub_info" => {
            prefs.set_grid_sub_info(value);
            true
        }
        "settings_holiday_style" => {
            prefs.set_holiday_style(value);
            true
        }
        _ => false,
    }
}

/// 课表显示设置页布尔开关的 row key → core AppPrefs 读取对照。未知 key 返回 None。
pub fn read_toggle<S: PrefsStore>(prefs: &AppPrefs<S>, row_key: &str) -> Option<bool> {
    match row_key {
        "settings_show_view_switcher" => Some(prefs.is_show_view_switcher()),
        "settings_appearance_header_date" => Some(prefs.is_show_date()),
        "settings_nearest_busy_day" => Some(prefs.is_nearest_busy_day()),
        "settings_nearest_busy_day_scope_schedule" => Some(prefs.is_nearest_busy_day_schedule()),
        "settings_nearest_busy_day_scope_today" => Some(prefs.is_nearest_busy_day_today()),
        "settings_nearest_busy_day_scope_widget_today" => {
            Some(prefs.is_nearest_busy_day_widget_today())
        }
        "settings_nearest_busy_day_scope_widget_twoday" => {
            Some(prefs.is_nearest_busy_day_widget_two_day())
        }
        "settings_nearest_busy_day_scope_widget_weekgrid" => {
            Some(prefs.is_nearest_busy_day_widget_week_grid())
        }
        "settings_nearest_busy_day_scope_widget_weeklist" => {
            Some(prefs.is_nearest_busy_day_widget_week_list())
        }
        "settings_week_two_column" => Some(prefs.is_week_two_column()),
        "settings_week_hide_empty" => Some(prefs.is_week_hide_empty_days()),
        "settings_week_alias" => Some(prefs.is_week_use_alias()),
        "settings_grid_alias" => Some(prefs.is_grid_use_alias()),
        "settings_grid_adaptive_height" => Some(prefs.is_grid_adaptive_height()),
        "settings_grid_pinch_zoom" => Some(prefs.is_grid_pinch_zoom()),
        "settings_grid_auto_hide_evening" => Some(prefs.is_grid_auto_hide_empty_evening()),
        "settings_grid_show_separators" => Some(prefs.is_grid_show_separators()),
        "settings_grid_long_break_spacing" => Some(prefs.is_grid_long_break_spacing()),
        "settings_holiday_holiday" => Some(prefs.is_holiday_grey_holiday()),
        "settings_holiday_weekend" => Some(prefs.is_holiday_grey_weekend()),
        "settings_appearance_workday_visible" => Some(prefs.is_holiday_ignore_workday()),
        _ => None,
    }
}

/// 课表显示设置页布尔开关的写穿对照, 经 core typed setter 写入。
/// 未知 key 返回 false 且不写入任何键。
pub fn write_toggle<S: PrefsStore>(prefs: &mut AppPrefs<S>, row_key: &str, value: bool) -> bool {
    match row_key {
        "settings_show_view_switcher" => {
            prefs.set_show_view_switcher(value);
            true
        }
        "settings_appearance_header_date" => {
            prefs.set_show_date(value);
            true
        }
        "settings_nearest_busy_day" => {
            prefs.set_nearest_busy_day(value);
            true
        }
        "settings_nearest_busy_day_scope_schedule" => {
            prefs.set_nearest_busy_day_schedule(value);
            true
        }
        "settings_nearest_busy_day_scope_today" => {
            prefs.set_nearest_busy_day_today(value);
            true
        }
        "settings_nearest_busy_day_scope_widget_today" => {
            prefs.set_nearest_busy_day_widget_today(value);
            true
        }
        "settings_nearest_busy_day_scope_widget_twoday" => {
            prefs.set_nearest_busy_day_widget_two_day(value);
            true
        }
        "settings_nearest_busy_day_scope_widget_weekgrid" => {
            prefs.set_nearest_busy_day_widget_week_grid(value);
            true
        }
        "settings_nearest_busy_day_scope_widget_weeklist" => {
            prefs.set_nearest_busy_day_widget_week_list(value);
            true
        }
        "settings_week_two_column" => {
            prefs.set_week_two_column(value);
            true
        }
        "settings_week_hide_empty" => {
            prefs.set_week_hide_empty_days(value);
            true
        }
        "settings_week_alias" => {
            prefs.set_week_use_alias(value);
            true
        }
        "settings_grid_alias" => {
            prefs.set_grid_use_alias(value);
            true
        }
        "settings_grid_adaptive_height" => {
            prefs.set_grid_adaptive_height(value);
            true
        }
        "settings_grid_pinch_zoom" => {
            prefs.set_grid_pinch_zoom(value);
            true
        }
        "settings_grid_auto_hide_evening" => {
            prefs.set_grid_auto_hide_empty_evening(value);
            true
        }
        "settings_grid_show_separators" => {
            prefs.set_grid_show_separators(value);
            true
        }
        "settings_grid_long_break_spacing" => {
            prefs.set_grid_long_break_spacing(value);
            true
        }
        "settings_holiday_holiday" => {
            prefs.set_holiday_grey_holiday(value);
            true
        }
        "settings_holiday_weekend" => {
            prefs.set_holiday_grey_weekend(value);
            true
        }
        "settings_appearance_workday_visible" => {
            prefs.set_holiday_ignore_workday(value);
            true
        }
        _ => false,
    }
}

/// host-runtime 义务 15: 课表页/浮卡环境实值装配。
/// 基线读取点(CourseTableView.kt): :323 getGridScale, :324
/// getGridCornerRatio, :248 isGridLongBreakSpacing, :1743 isGridUseAlias,
/// :329-337 节次表头对齐方式以外的五项(对齐方式在 PeriodHeaderCellContent.kt:395 读取;
/// 六项键与出厂值见 AppPrefs.kt:153-158);
/// 钳位与归一语义在 core typed getter 单点。density/font_scale 为平台注入
/// (LocalDensity.density / LocalConfiguration.fontScale 对位:
/// ctx.pixels_per_point / ctx.zoom_factor), 本层只透传。
pub fn schedule_page_env<S: PrefsStore>(
    prefs: &AppPrefs<S>,
    density: f32,
    font_scale: f32,
) -> crate::render::pages::SchedulePageEnv {
    use crate::screens::schedule::header::{normalize_header_layout, normalize_time_alignment};
    crate::render::pages::SchedulePageEnv {
        scale: prefs.get_grid_scale(),
        density,
        font_scale,
        corner_ratio: prefs.get_grid_corner_ratio(),
        long_break_spacing: prefs.is_grid_long_break_spacing(),
        use_alias: prefs.is_grid_use_alias(),
        // G8: 会话缩放在宿主 paint_schedule 注入(RowScaleSession), 桥面默认 1.0。
        row_height_scale: 1.0,
        header_layout: normalize_header_layout(&prefs.get_period_header_layout()),
        // getPeriodHeaderStyle(AppPrefs.kt:954-955)不归一: 五种以外的原值记为空串,
        // 与安卓一样按非 arabic 格式化。
        header_style: match prefs.get_period_header_style().as_str() {
            "arabic" => "arabic",
            "chinese" => "chinese",
            "financial" => "financial",
            "circled" => "circled",
            "roman" => "roman",
            _ => "",
        },
        header_hanging: prefs.get_period_header_hanging(),
        header_show_x: prefs.is_period_header_show_x(),
        header_hide_time: prefs.is_period_header_hide_time(),
        header_time_alignment: normalize_time_alignment(&prefs.get_period_header_time_alignment()),
        // KEY_SHOW_DATE(AppPrefs.kt, 出厂值 true), 与课表 Full 视图 WeekPageContext.show_date
        // 同一个 prefs 键(main.rs 装配处亦用 prefs.is_show_date())。
        show_date: prefs.is_show_date(),
        // 拖拽置灰目标由宿主 paint_schedule 逐帧按会话态注入(同 row_height_scale)。
        drag_dim: None,
    }
}
