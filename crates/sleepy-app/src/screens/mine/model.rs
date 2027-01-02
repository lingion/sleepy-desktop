//! 我的页结构模型 (screens-4 批, 单元 1)。
//! 基线证据 (冻结 b356e2349):
//! - MineScreen.kt:88-98 styleSummary/startViewSummary/reminderSummary;
//!   :100-111 languageSummary/aboutSummary;
//!   :129-142 header(我的+副标题), 列间距 sectionGap=24;
//!   :145-157 StatsCard (courseCount = distinctBy { courseName.ifBlank { "#$groupId" } });
//!   :159-181 分组1 外观与显示(外观与主题/课表设置);
//!   :183-207 分组2 提醒与日程(提醒/节假日与调休/小组件);
//!   :209-227 分组3 通用与数据(通用/备份与恢复);
//!   :229-241 关于卡(highlighted=updateNoticeVisible);
//!   :272-286 Stats 三列(课表数/课程数/作息表数)。
//!
//! 上游单点: Kotlin isBlank/trim 一律走 sleepy_core::format (wakeup::compat::grammar)。
//! 文案真源: values-zh-rCN/strings.xml + settings_core.xml + schedule_settings_strings.xml。
//! 移植边界: Compose 渲染/导航栈不移植; 入口以 route 枚举+has_icon/icon/show_disclosure 表达,
//! icon 是 :167-238 各入口声明的 Material 符号(MineIcon), 渲染层按主题取 Filled 或 Outlined 图形。
//! 缺陷保留: start_view 未知值回落网格、language 未知值回落简体中文均按基线 else 分支保留。

use std::collections::HashSet;

use sleepy_core::format::kotlin_trim;

/// 入口目标路由 (对照 SleepyRoute 及导航回调)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MineRoute {
    AllTables,
    CourseList,
    PeriodTables,
    Appearance,
    ScheduleDisplay,
    Reminder,
    Holiday,
    Widget,
    General,
    Backup,
    About,
}

/// 入口图标符号 (MineScreen.kt:167-238 每个 SettingsItem 的 icon)。
/// 身份不随主题变化; 变体按 isLiquidGlass 取 Icons.Filled, 否则 Icons.Outlined。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MineIcon {
    /// :167 外观与主题。
    Palette,
    /// :174 课表设置。
    ViewWeek,
    /// :191 提醒。
    Notifications,
    /// :198 节假日与调休。
    DateRange,
    /// :203 小组件。
    Widgets,
    /// :219 通用。
    Tune,
    /// :226 备份与恢复。
    SaveAlt,
    /// :238 关于。
    Info,
}

impl MineIcon {
    /// assets/icons/icons_data.rs 的常量名: 液态玻璃取 *_FILLED, 否则 *_OUTLINED。
    pub const fn asset_name(self, liquid_glass: bool) -> &'static str {
        match (self, liquid_glass) {
            (Self::Palette, true) => "PALETTE_FILLED",
            (Self::Palette, false) => "PALETTE_OUTLINED",
            (Self::ViewWeek, true) => "VIEW_WEEK_FILLED",
            (Self::ViewWeek, false) => "VIEW_WEEK_OUTLINED",
            (Self::Notifications, true) => "NOTIFICATIONS_FILLED",
            (Self::Notifications, false) => "NOTIFICATIONS_OUTLINED",
            (Self::DateRange, true) => "DATE_RANGE_FILLED",
            (Self::DateRange, false) => "DATE_RANGE_OUTLINED",
            (Self::Widgets, true) => "WIDGETS_FILLED",
            (Self::Widgets, false) => "WIDGETS_OUTLINED",
            (Self::Tune, true) => "TUNE_FILLED",
            (Self::Tune, false) => "TUNE_OUTLINED",
            (Self::SaveAlt, true) => "SAVE_ALT_FILLED",
            (Self::SaveAlt, false) => "SAVE_ALT_OUTLINED",
            (Self::Info, true) => "INFO_FILLED",
            (Self::Info, false) => "INFO_OUTLINED",
        }
    }
}

/// 速览卡单列。
#[derive(Debug, Clone, PartialEq)]
pub struct MineStat {
    pub value: String,
    pub label: String,
    pub route: MineRoute,
}

/// 设置入口行。
#[derive(Debug, Clone, PartialEq)]
pub struct MineEntry {
    pub label: String,
    pub detail: Option<String>,
    pub route: MineRoute,
    pub highlighted: bool,
    pub show_top_separator: bool,
    /// MineScreen.kt:317-345: 行恒带前置图标 (mine-entry-icon)。
    pub has_icon: bool,
    /// 前置图标符号 (MineScreen.kt:167-238)。
    pub icon: MineIcon,
    /// 入口行恒 disclosure (settings-disclosure)。
    pub show_disclosure: bool,
}

/// 分组卡。
#[derive(Debug, Clone, PartialEq)]
pub struct MineSection {
    pub title: String,
    pub entries: Vec<MineEntry>,
}

/// 关于卡(无分组标题)。
#[derive(Debug, Clone, PartialEq)]
pub struct MineAboutCard {
    pub label: String,
    pub detail: Option<String>,
    pub route: MineRoute,
    pub highlighted: bool,
    pub show_top_separator: bool,
    pub has_icon: bool,
    /// :238 Info。
    pub icon: MineIcon,
    pub show_disclosure: bool,
}

/// 页输入快照。
#[derive(Debug, Clone)]
pub struct MineInput {
    pub table_count: usize,
    pub courses: Vec<MineCourse>,
    pub period_table_count: usize,
    pub liquid_glass: bool,
    pub start_view: String,
    pub reminder_enabled: bool,
    pub language: String,
    pub update_notice_visible: bool,
    pub version_name: String,
}

/// 课程去重所需最小字段。
#[derive(Debug, Clone, PartialEq)]
pub struct MineCourse {
    pub course_name: String,
    pub group_id: i64,
}

impl Default for MineInput {
    fn default() -> Self {
        Self {
            table_count: 0,
            courses: Vec::new(),
            period_table_count: 0,
            liquid_glass: false,
            start_view: "cards".to_string(),
            reminder_enabled: false,
            language: "zh-CN".to_string(),
            update_notice_visible: false,
            version_name: String::new(),
        }
    }
}

/// 整页视图模型。
#[derive(Debug, Clone, PartialEq)]
pub struct MineViewModel {
    pub header_title: String,
    pub header_subtitle: String,
    pub stats: Vec<MineStat>,
    pub sections: Vec<MineSection>,
    pub about: MineAboutCard,
}

fn entry(
    label: &str,
    detail: Option<String>,
    route: MineRoute,
    icon: MineIcon,
    first: bool,
) -> MineEntry {
    MineEntry {
        label: label.to_string(),
        detail,
        route,
        highlighted: false,
        show_top_separator: !first,
        has_icon: true,
        icon,
        show_disclosure: true,
    }
}

/// MineScreen.kt:88-90。
pub fn style_summary(liquid_glass: bool) -> &'static str {
    if liquid_glass {
        "dock_theme_liquid_glass"
    } else {
        "dock_theme_classic"
    }
}

/// MineScreen.kt:91-95。
pub fn start_view_summary(start_view: &str) -> &'static str {
    match start_view {
        "full" => "settings_start_view_full",
        "today" => "tab_today",
        _ => "settings_start_view_cards",
    }
}

/// MineScreen.kt:100-106。
pub fn language_summary(language: &str) -> &'static str {
    match language {
        "zh-TW" => "繁體中文",
        "en" => "English",
        "ja" => "日本語",
        "es" => "Español",
        _ => "简体中文",
    }
}

/// MineScreen.kt:149-151: distinctBy { courseName.ifBlank { "#$groupId" } }。
/// isBlank 走 core grammar (kotlin_trim 后为空 = Kotlin isBlank 定义)。
pub fn distinct_course_count(courses: &[MineCourse]) -> usize {
    let mut seen: HashSet<String> = HashSet::new();
    let mut count = 0;
    for course in courses {
        let key = if kotlin_trim(&course.course_name).is_empty() {
            format!("#{}", course.group_id)
        } else {
            course.course_name.clone()
        };
        if seen.insert(key) {
            count += 1;
        }
    }
    count
}

/// 整页构建, 顺序恒为 header → stats → 外观与显示 → 提醒与日程 → 通用与数据 → 关于。
pub fn build_mine_view_model(input: &MineInput) -> MineViewModel {
    let stats = vec![
        MineStat {
            value: input.table_count.to_string(),
            label: "mine_stat_tables".to_string(),
            route: MineRoute::AllTables,
        },
        MineStat {
            value: distinct_course_count(&input.courses).to_string(),
            label: "mine_stat_courses".to_string(),
            route: MineRoute::CourseList,
        },
        MineStat {
            value: input.period_table_count.to_string(),
            label: "mine_stat_period_tables".to_string(),
            route: MineRoute::PeriodTables,
        },
    ];
    let sections = vec![
        MineSection {
            title: "settings_group_appearance_display".to_string(),
            entries: vec![
                entry(
                    "mine_appearance",
                    Some(style_summary(input.liquid_glass).to_string()),
                    MineRoute::Appearance,
                    MineIcon::Palette,
                    true,
                ),
                entry(
                    "mine_schedule_settings",
                    Some(start_view_summary(&input.start_view).to_string()),
                    MineRoute::ScheduleDisplay,
                    MineIcon::ViewWeek,
                    false,
                ),
            ],
        },
        MineSection {
            title: "settings_group_schedule_reminders".to_string(),
            entries: vec![
                entry(
                    "reminder_title",
                    Some(
                        if input.reminder_enabled {
                            "settings_state_on"
                        } else {
                            "settings_state_off"
                        }
                        .to_string(),
                    ),
                    MineRoute::Reminder,
                    MineIcon::Notifications,
                    true,
                ),
                entry(
                    "settings_holidays",
                    None,
                    MineRoute::Holiday,
                    MineIcon::DateRange,
                    false,
                ),
                entry(
                    "mine_widget",
                    None,
                    MineRoute::Widget,
                    MineIcon::Widgets,
                    false,
                ),
            ],
        },
        MineSection {
            title: "settings_group_general_data".to_string(),
            entries: vec![
                entry(
                    "mine_general",
                    Some(language_summary(&input.language).to_string()),
                    MineRoute::General,
                    MineIcon::Tune,
                    true,
                ),
                entry(
                    "settings_backup",
                    None,
                    MineRoute::Backup,
                    MineIcon::SaveAlt,
                    false,
                ),
            ],
        },
    ];
    let about = MineAboutCard {
        label: "about_title".to_string(),
        detail: Some(if input.update_notice_visible {
            "settings_update_available_short".to_string()
        } else {
            format!("v{}", input.version_name)
        }),
        route: MineRoute::About,
        highlighted: input.update_notice_visible,
        show_top_separator: false,
        has_icon: true,
        icon: MineIcon::Info,
        show_disclosure: true,
    };
    MineViewModel {
        header_title: "tab_mine".to_string(),
        header_subtitle: "mine_subtitle".to_string(),
        stats,
        sections,
        about,
    }
}
