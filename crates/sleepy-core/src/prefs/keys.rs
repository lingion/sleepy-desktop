//! AppPrefs 103 键常量 + 每键类型与默认值表 (core-2)。
//! 安卓源: app/src/main/java/com/lingion/sleepy/util/AppPrefs.kt (基线 b356e2349)。
//! 默认值以 getter 实码为准, 注释只是提示。

use super::codec::PrefType;

/// 主设置文件名。
pub const FILE: &str = "sleepy_prefs";

pub const KEY_DARK: &str = "dark_mode";
pub const KEY_REMINDER: &str = "reminder_master";
pub const KEY_DAILY_ENABLED: &str = "daily_reminder";
pub const KEY_DAILY_TIME: &str = "daily_reminder_time";
pub const KEY_TOMORROW_REMINDER_ENABLED: &str = "tomorrow_reminder";
pub const KEY_TOMORROW_REMINDER_TIME: &str = "tomorrow_reminder_time";
pub const KEY_TODAY_REMINDER_ENABLED: &str = "today_reminder";
pub const DEFAULT_TODAY_REMINDER_ENABLED: bool = true;
pub const DEFAULT_TOMORROW_REMINDER_ENABLED: bool = false;
pub const DEFAULT_TOMORROW_REMINDER_TIME: &str = "22:00";
pub const KEY_BEFORE_CLASS_ENABLED: &str = "before_class_enabled";
pub const KEY_BEFORE_CLASS_MINUTES: &str = "before_class_minutes";
pub const KEY_CLASS_DND_ENABLED: &str = "class_dnd_enabled";
pub const KEY_CALENDAR_TARGET_ID: &str = "calendar_import_target_id";
pub const KEY_CALENDAR_IMPORT_RANGE: &str = "calendar_import_range";
pub const KEY_CALENDAR_APPLY_TRANSFERS: &str = "calendar_import_apply_transfers";
pub const KEY_CALENDAR_REMINDER_MINUTES: &str = "calendar_import_reminder_minutes";
pub const KEY_CALENDAR_FIRST_ALARM: &str = "calendar_import_first_alarm";
pub const KEY_CALENDAR_FIRST_ALARM_MINUTES: &str = "calendar_import_first_alarm_minutes";
pub const KEY_BEFORE_CLASS_BANNER: &str = "before_class_banner";
pub const KEY_BEFORE_CLASS_FLUID: &str = "before_class_fluid";
pub const KEY_BEFORE_CLASS_MODE: &str = "before_class_mode";
pub const BEFORE_CLASS_MODE_BANNER: &str = "banner";
pub const BEFORE_CLASS_MODE_FLUID: &str = "fluid";
pub const KEY_BEFORE_CLASS_FLUID_FIELDS: &str = "before_class_fluid_fields";
pub const KEY_BEFORE_CLASS_FLUID_PRIMARY: &str = "before_class_fluid_primary";
pub const KEY_THEME: &str = "theme_key";
pub const KEY_LANG: &str = "language";
pub const KEY_DISPLAY_MODE: &str = "display_mode";
pub const KEY_GRID_SUB_INFO: &str = "grid_sub_info";
pub const KEY_CONFLICT_STYLE: &str = "conflict_style";
/// 已拆分停写: 旧共用值, 读取仅作迁移源。
pub const KEY_CONFLICT_TOP_INSET: &str = "conflict_top_inset";
pub const CONFLICT_TOP_INSET_RANGE: (f32, f32) = (4.0, 20.0);
pub const CONFLICT_TOP_INSET_DEFAULT: f32 = 7.0;
pub const KEY_CONFLICT_STACK_INSET: &str = "conflict_stack_inset";
pub const KEY_CONFLICT_RAIL_INSET: &str = "conflict_rail_inset";
pub const KEY_CONFLICT_FOLD_SIZE: &str = "conflict_fold_size";
pub const CONFLICT_FOLD_SIZE_RANGE: (f32, f32) = (8.0, 28.0);
pub const CONFLICT_FOLD_SIZE_DEFAULT: f32 = 16.0;
pub const KEY_START_VIEW: &str = "start_view";
pub const KEY_SHOW_VIEW_SWITCHER: &str = "show_view_switcher";
pub const KEY_SHOW_DATE: &str = "show_date";
pub const KEY_VISIBLE_DAYS: &str = "visible_days";
pub const KEY_COMPACT_WINDOW_TODAY_FIRST: &str = "compact_window_today_first";
pub const KEY_VERT_PUNCT_REPLACE: &str = "vert_punct_replace";
pub const KEY_WIDGET_COLORLESS: &str = "widget_colorless";
pub const KEY_COURSE_COLORLESS: &str = "course_colorless";
pub const KEY_UNDO_DEPTH: &str = "undo_depth";
pub const KEY_COURSE_COLOR_MODE: &str = "course_color_mode";
pub const KEY_COURSE_COLOR_SEED_HUE: &str = "course_color_seed_hue";
pub const COURSE_COLOR_MODE_CLASSIC: i32 = 0;
pub const COURSE_COLOR_MODE_FOLLOW_THEME: i32 = 1;
pub const COURSE_COLOR_MODE_CUSTOM: i32 = 2;
pub const COURSE_COLOR_SEED_UNSET: f32 = -1.0;
pub const KEY_WIDGET_SEPARATOR: &str = "widget_separator";
pub const KEY_GRID_SCALE: &str = "grid_scale";
pub const KEY_GRID_AUTO_HIDE_EMPTY_EVENING: &str = "grid_auto_hide_empty_evening";
pub const KEY_GRID_ADAPTIVE_HEIGHT: &str = "grid_adaptive_height";
pub const KEY_GRID_EVENING_START: &str = "grid_evening_start";
pub const KEY_GRID_ROW_SCALE: &str = "grid_row_scale";
pub const KEY_GRID_PINCH_ZOOM: &str = "grid_pinch_zoom";
pub const DEFAULT_GRID_PINCH_ZOOM: bool = false;
pub const KEY_GRID_SHOW_SEPARATORS: &str = "grid_show_separators";
pub const DEFAULT_GRID_SHOW_SEPARATORS: bool = false;
pub const KEY_GRID_LONG_BREAK_SPACING: &str = "grid_long_break_spacing";
pub const DEFAULT_GRID_LONG_BREAK_SPACING: bool = false;
pub const KEY_NEAREST_BUSY_DAY: &str = "nearest_busy_day";
pub const DEFAULT_NEAREST_BUSY_DAY: bool = false;
pub const KEY_NEAREST_BUSY_DAY_TRIGGER: &str = "nearest_busy_day_trigger";
pub const NEAREST_BUSY_DAY_TRIGGER_AFTER_CLASSES: &str = "after_classes";
pub const NEAREST_BUSY_DAY_TRIGGER_EMPTY_DAY: &str = "empty_day";
pub const KEY_NEAREST_BUSY_DAY_SCHEDULE: &str = "nearest_busy_day_schedule";
pub const KEY_NEAREST_BUSY_DAY_TODAY: &str = "nearest_busy_day_today";
pub const KEY_NEAREST_BUSY_DAY_WIDGET_TODAY: &str = "nearest_busy_day_widget_today";
pub const KEY_NEAREST_BUSY_DAY_WIDGET_TWODAY: &str = "nearest_busy_day_widget_twoday";
pub const KEY_NEAREST_BUSY_DAY_WIDGET_WEEKGRID: &str = "nearest_busy_day_widget_weekgrid";
pub const KEY_NEAREST_BUSY_DAY_WIDGET_WEEKLIST: &str = "nearest_busy_day_widget_weeklist";
pub const KEY_WEEK_SCALE: &str = "week_scale";
pub const KEY_GRID_CORNER_RATIO: &str = "grid_corner_ratio";
pub const KEY_WEEK_TWO_COLUMN: &str = "week_two_column";
pub const KEY_WEEK_TWO_COLUMN_MODE: &str = "week_two_column_mode";
pub const KEY_WEEK_HIDE_EMPTY_DAYS: &str = "week_hide_empty_days";
pub const KEY_WEEK_USE_ALIAS: &str = "week_use_alias";
pub const KEY_GRID_USE_ALIAS: &str = "grid_use_alias";
pub const KEY_WIDGET_USE_ALIAS: &str = "widget_use_alias";
/// 只作从未显式设置过实例的迁移默认, 不再写入 (per-widget 化后)。
pub const KEY_WIDGET_SCROLL_ENABLED: &str = "widget_scroll_enabled";
pub const KEY_UPDATE_CHECK_ENABLED: &str = "update_check_enabled";
pub const KEY_UPDATE_NOTICE_DISMISSED_VERSION: &str = "update_notice_dismissed_version";
pub const KEY_HIGH_REFRESH: &str = "high_refresh_rate";
pub const KEY_NAV_DOCK: &str = "nav_dock";
pub const KEY_UI_STYLE: &str = "ui_style";
/// Legacy read-only migration source。
pub const KEY_DOCK_THEME: &str = "dock_theme";
pub const DOCK_THEME_CLASSIC: &str = "classic";
pub const DOCK_THEME_LIQUID_GLASS: &str = "liquid_glass";
pub const KEY_PERIOD_HEADER_LAYOUT: &str = "period_header_layout";
pub const KEY_PERIOD_HEADER_STYLE: &str = "period_header_style";
pub const KEY_PERIOD_HEADER_HANGING: &str = "period_header_hanging";
pub const KEY_PERIOD_HEADER_FONT_SCALE: &str = "period_header_font_scale";
pub const KEY_PERIOD_HEADER_WIDTH_SCALE: &str = "period_header_width_scale";
pub const KEY_GRID_NAME_TEXT_SCALE: &str = "grid_name_text_scale";
pub const KEY_GRID_NAME_MAX_LINES: &str = "grid_name_max_lines";
pub const KEY_GRID_NAME_POS_X: &str = "grid_name_pos_x";
pub const KEY_GRID_NAME_POS_Y: &str = "grid_name_pos_y";
pub const KEY_GRID_SUB_TEXT_SCALE: &str = "grid_sub_text_scale";
pub const KEY_GRID_SUB_MAX_LINES: &str = "grid_sub_max_lines";
pub const KEY_GRID_SUB_POS_X: &str = "grid_sub_pos_x";
pub const KEY_GRID_SUB_POS_Y: &str = "grid_sub_pos_y";
pub const KEY_PERIOD_HEADER_SHOW_X: &str = "period_header_show_x";
pub const KEY_PERIOD_HEADER_HIDE_TIME: &str = "period_header_hide_time";
pub const KEY_PERIOD_HEADER_TIME_ALIGNMENT: &str = "period_header_time_alignment";
pub const KEY_THEME_MODE: &str = "theme_mode";
pub const THEME_MODE_LIGHT: &str = "light";
pub const THEME_MODE_DARK: &str = "dark";
pub const THEME_MODE_SYSTEM: &str = "system";
pub const KEY_CURRENT_TABLE_ID: &str = "current_selected_table_id";
pub const KEY_HOLIDAY_GREY_HOLIDAY: &str = "holiday_grey_holiday";
pub const KEY_HOLIDAY_GREY_WEEKEND: &str = "holiday_grey_weekend";
pub const KEY_HOLIDAY_STYLE: &str = "holiday_style";
pub const KEY_HOLIDAY_IGNORE_WORKDAY: &str = "holiday_ignore_workday";
pub const KEY_HOLIDAY_OVERRIDES: &str = "holiday_overrides";
pub const KEY_CONFLICT_DEFAULT_TOP: &str = "conflict_default_top";
pub const KEY_HOLIDAY_REMINDER_RULES_ENABLED: &str = "holiday_reminder_rules_enabled";
pub const KEY_HOLIDAY_REMINDER_PUBLIC_HOLIDAY: &str = "holiday_reminder_public_holiday";
pub const KEY_HOLIDAY_REMINDER_TRANSFER_HOLIDAY: &str = "holiday_reminder_transfer_holiday";
pub const KEY_HOLIDAY_REMINDER_MAKEUP_WORKDAY: &str = "holiday_reminder_makeup_workday";
pub const KEY_HOLIDAY_REMINDER_ORDINARY_WEEKEND: &str = "holiday_reminder_ordinary_weekend";
pub const KEY_RECENT_JW_SCHOOLS: &str = "recent_jw_schools";

/// ThemePresets.KEY_DEFAULT (主题色出厂键)。
pub const THEME_KEY_DEFAULT: &str = "default";
/// UndoManager.DEFAULT_MAX_DEPTH。
pub const UNDO_DEFAULT_MAX_DEPTH: i32 = 5;

/// 键默认值 (存储层原始形态; 派生语义见 store 层 getter)。
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum KeyDefault {
    Bool(bool),
    Int(i32),
    Long(i64),
    Float(f32),
    Str(&'static str),
}

/// 单键规格: 常量名 / 键字面量 / 信封类型 / 默认值 / 是否停写只读迁移源。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KeySpec {
    pub const_name: &'static str,
    pub key: &'static str,
    pub kind: PrefType,
    pub default: KeyDefault,
    pub stopped_write: bool,
}

macro_rules! spec {
    ($const_name:ident, $kind:ident, $default:expr) => {
        KeySpec {
            const_name: stringify!($const_name),
            key: $const_name,
            kind: PrefType::$kind,
            default: $default,
            stopped_write: false,
        }
    };
}

macro_rules! stopped_spec {
    ($const_name:ident, $kind:ident, $default:expr) => {
        KeySpec {
            const_name: stringify!($const_name),
            key: $const_name,
            kind: PrefType::$kind,
            default: $default,
            stopped_write: true,
        }
    };
}

/// 103 键规格表, 顺序与 AppPrefs.kt 声明一致。
pub const KEY_SPECS: [KeySpec; 103] = [
    spec!(KEY_DARK, BOOL, KeyDefault::Bool(false)),
    spec!(KEY_REMINDER, BOOL, KeyDefault::Bool(false)),
    spec!(KEY_DAILY_ENABLED, BOOL, KeyDefault::Bool(true)),
    spec!(KEY_DAILY_TIME, STRING, KeyDefault::Str("07:00")),
    spec!(KEY_TOMORROW_REMINDER_ENABLED, BOOL, KeyDefault::Bool(false)),
    spec!(KEY_TOMORROW_REMINDER_TIME, STRING, KeyDefault::Str("22:00")),
    spec!(KEY_TODAY_REMINDER_ENABLED, BOOL, KeyDefault::Bool(true)),
    spec!(KEY_BEFORE_CLASS_ENABLED, BOOL, KeyDefault::Bool(false)),
    spec!(KEY_BEFORE_CLASS_MINUTES, INT, KeyDefault::Int(10)),
    spec!(KEY_CLASS_DND_ENABLED, BOOL, KeyDefault::Bool(false)),
    spec!(KEY_CALENDAR_TARGET_ID, LONG, KeyDefault::Long(-1)),
    spec!(
        KEY_CALENDAR_IMPORT_RANGE,
        STRING,
        KeyDefault::Str("NEXT_WEEK")
    ),
    spec!(KEY_CALENDAR_APPLY_TRANSFERS, BOOL, KeyDefault::Bool(true)),
    spec!(KEY_CALENDAR_REMINDER_MINUTES, INT, KeyDefault::Int(15)),
    spec!(KEY_CALENDAR_FIRST_ALARM, BOOL, KeyDefault::Bool(false)),
    spec!(KEY_CALENDAR_FIRST_ALARM_MINUTES, INT, KeyDefault::Int(60)),
    // before_class_banner 无 getter, 注释提示 true 但实码无读取路径; 按 BOOL false 记 (报告坑位)
    spec!(KEY_BEFORE_CLASS_BANNER, BOOL, KeyDefault::Bool(false)),
    spec!(KEY_BEFORE_CLASS_FLUID, BOOL, KeyDefault::Bool(false)),
    // getter 无 mode 时由 legacy fluid 推导 banner, 出厂默认 "banner"
    spec!(KEY_BEFORE_CLASS_MODE, STRING, KeyDefault::Str("banner")),
    spec!(
        KEY_BEFORE_CLASS_FLUID_FIELDS,
        STRING,
        KeyDefault::Str("name,time,room,teacher")
    ),
    spec!(
        KEY_BEFORE_CLASS_FLUID_PRIMARY,
        STRING,
        KeyDefault::Str("room")
    ),
    spec!(KEY_THEME, STRING, KeyDefault::Str(THEME_KEY_DEFAULT)),
    spec!(KEY_LANG, STRING, KeyDefault::Str("zh-CN")),
    spec!(KEY_DISPLAY_MODE, STRING, KeyDefault::Str("time")),
    spec!(KEY_GRID_SUB_INFO, STRING, KeyDefault::Str("room")),
    spec!(KEY_CONFLICT_STYLE, STRING, KeyDefault::Str("rail")),
    stopped_spec!(
        KEY_CONFLICT_TOP_INSET,
        FLOAT,
        KeyDefault::Float(CONFLICT_TOP_INSET_DEFAULT)
    ),
    spec!(
        KEY_CONFLICT_STACK_INSET,
        FLOAT,
        KeyDefault::Float(CONFLICT_TOP_INSET_DEFAULT)
    ),
    spec!(
        KEY_CONFLICT_RAIL_INSET,
        FLOAT,
        KeyDefault::Float(CONFLICT_TOP_INSET_DEFAULT)
    ),
    spec!(
        KEY_CONFLICT_FOLD_SIZE,
        FLOAT,
        KeyDefault::Float(CONFLICT_FOLD_SIZE_DEFAULT)
    ),
    spec!(KEY_START_VIEW, STRING, KeyDefault::Str("cards")),
    spec!(KEY_SHOW_VIEW_SWITCHER, BOOL, KeyDefault::Bool(true)),
    spec!(KEY_SHOW_DATE, BOOL, KeyDefault::Bool(true)),
    spec!(KEY_VISIBLE_DAYS, STRING, KeyDefault::Str("1,2,3,4,5,6,7")),
    spec!(KEY_COMPACT_WINDOW_TODAY_FIRST, BOOL, KeyDefault::Bool(true)),
    spec!(KEY_VERT_PUNCT_REPLACE, BOOL, KeyDefault::Bool(false)),
    spec!(KEY_WIDGET_COLORLESS, BOOL, KeyDefault::Bool(false)),
    spec!(KEY_COURSE_COLORLESS, BOOL, KeyDefault::Bool(false)),
    spec!(KEY_UNDO_DEPTH, INT, KeyDefault::Int(UNDO_DEFAULT_MAX_DEPTH)),
    spec!(
        KEY_COURSE_COLOR_MODE,
        INT,
        KeyDefault::Int(COURSE_COLOR_MODE_CLASSIC)
    ),
    spec!(
        KEY_COURSE_COLOR_SEED_HUE,
        FLOAT,
        KeyDefault::Float(COURSE_COLOR_SEED_UNSET)
    ),
    spec!(KEY_WIDGET_SEPARATOR, BOOL, KeyDefault::Bool(true)),
    spec!(KEY_GRID_SCALE, FLOAT, KeyDefault::Float(1.0)),
    spec!(
        KEY_GRID_AUTO_HIDE_EMPTY_EVENING,
        BOOL,
        KeyDefault::Bool(false)
    ),
    spec!(KEY_GRID_ADAPTIVE_HEIGHT, BOOL, KeyDefault::Bool(false)),
    spec!(KEY_GRID_EVENING_START, STRING, KeyDefault::Str("18:00")),
    spec!(KEY_GRID_ROW_SCALE, FLOAT, KeyDefault::Float(1.0)),
    spec!(
        KEY_GRID_PINCH_ZOOM,
        BOOL,
        KeyDefault::Bool(DEFAULT_GRID_PINCH_ZOOM)
    ),
    spec!(
        KEY_GRID_SHOW_SEPARATORS,
        BOOL,
        KeyDefault::Bool(DEFAULT_GRID_SHOW_SEPARATORS)
    ),
    spec!(
        KEY_GRID_LONG_BREAK_SPACING,
        BOOL,
        KeyDefault::Bool(DEFAULT_GRID_LONG_BREAK_SPACING)
    ),
    spec!(
        KEY_NEAREST_BUSY_DAY,
        BOOL,
        KeyDefault::Bool(DEFAULT_NEAREST_BUSY_DAY)
    ),
    spec!(
        KEY_NEAREST_BUSY_DAY_TRIGGER,
        STRING,
        KeyDefault::Str(NEAREST_BUSY_DAY_TRIGGER_AFTER_CLASSES)
    ),
    spec!(KEY_NEAREST_BUSY_DAY_SCHEDULE, BOOL, KeyDefault::Bool(true)),
    spec!(KEY_NEAREST_BUSY_DAY_TODAY, BOOL, KeyDefault::Bool(true)),
    spec!(
        KEY_NEAREST_BUSY_DAY_WIDGET_TODAY,
        BOOL,
        KeyDefault::Bool(true)
    ),
    spec!(
        KEY_NEAREST_BUSY_DAY_WIDGET_TWODAY,
        BOOL,
        KeyDefault::Bool(true)
    ),
    spec!(
        KEY_NEAREST_BUSY_DAY_WIDGET_WEEKGRID,
        BOOL,
        KeyDefault::Bool(true)
    ),
    spec!(
        KEY_NEAREST_BUSY_DAY_WIDGET_WEEKLIST,
        BOOL,
        KeyDefault::Bool(true)
    ),
    spec!(KEY_WEEK_SCALE, FLOAT, KeyDefault::Float(1.0)),
    spec!(KEY_GRID_CORNER_RATIO, FLOAT, KeyDefault::Float(1.0)),
    spec!(KEY_WEEK_TWO_COLUMN, BOOL, KeyDefault::Bool(false)),
    spec!(KEY_WEEK_TWO_COLUMN_MODE, STRING, KeyDefault::Str("days")),
    spec!(KEY_WEEK_HIDE_EMPTY_DAYS, BOOL, KeyDefault::Bool(false)),
    spec!(KEY_WEEK_USE_ALIAS, BOOL, KeyDefault::Bool(false)),
    spec!(KEY_GRID_USE_ALIAS, BOOL, KeyDefault::Bool(false)),
    spec!(KEY_WIDGET_USE_ALIAS, BOOL, KeyDefault::Bool(false)),
    spec!(KEY_WIDGET_SCROLL_ENABLED, BOOL, KeyDefault::Bool(false)),
    spec!(KEY_UPDATE_CHECK_ENABLED, BOOL, KeyDefault::Bool(true)),
    spec!(
        KEY_UPDATE_NOTICE_DISMISSED_VERSION,
        STRING,
        KeyDefault::Str("")
    ),
    spec!(KEY_HIGH_REFRESH, BOOL, KeyDefault::Bool(true)),
    spec!(KEY_NAV_DOCK, BOOL, KeyDefault::Bool(false)),
    // getUiStyle 未写时 UiStyle.fromKey(null) = Classic
    spec!(KEY_UI_STYLE, STRING, KeyDefault::Str(DOCK_THEME_CLASSIC)),
    stopped_spec!(KEY_DOCK_THEME, STRING, KeyDefault::Str(DOCK_THEME_CLASSIC)),
    spec!(KEY_PERIOD_HEADER_LAYOUT, STRING, KeyDefault::Str("legacy")),
    spec!(KEY_PERIOD_HEADER_STYLE, STRING, KeyDefault::Str("arabic")),
    spec!(KEY_PERIOD_HEADER_HANGING, FLOAT, KeyDefault::Float(0.0)),
    spec!(KEY_PERIOD_HEADER_FONT_SCALE, FLOAT, KeyDefault::Float(1.0)),
    spec!(KEY_PERIOD_HEADER_WIDTH_SCALE, FLOAT, KeyDefault::Float(1.0)),
    spec!(KEY_GRID_NAME_TEXT_SCALE, FLOAT, KeyDefault::Float(1.0)),
    spec!(KEY_GRID_NAME_MAX_LINES, INT, KeyDefault::Int(6)),
    spec!(KEY_GRID_NAME_POS_X, FLOAT, KeyDefault::Float(0.5)),
    spec!(KEY_GRID_NAME_POS_Y, FLOAT, KeyDefault::Float(0.5)),
    spec!(KEY_GRID_SUB_TEXT_SCALE, FLOAT, KeyDefault::Float(1.0)),
    spec!(KEY_GRID_SUB_MAX_LINES, INT, KeyDefault::Int(2)),
    spec!(KEY_GRID_SUB_POS_X, FLOAT, KeyDefault::Float(0.5)),
    spec!(KEY_GRID_SUB_POS_Y, FLOAT, KeyDefault::Float(1.0)),
    spec!(KEY_PERIOD_HEADER_SHOW_X, BOOL, KeyDefault::Bool(false)),
    spec!(KEY_PERIOD_HEADER_HIDE_TIME, BOOL, KeyDefault::Bool(false)),
    spec!(
        KEY_PERIOD_HEADER_TIME_ALIGNMENT,
        STRING,
        KeyDefault::Str("dash")
    ),
    spec!(KEY_THEME_MODE, STRING, KeyDefault::Str(THEME_MODE_SYSTEM)),
    spec!(KEY_CURRENT_TABLE_ID, LONG, KeyDefault::Long(-1)),
    spec!(KEY_HOLIDAY_GREY_HOLIDAY, BOOL, KeyDefault::Bool(true)),
    spec!(KEY_HOLIDAY_GREY_WEEKEND, BOOL, KeyDefault::Bool(true)),
    spec!(KEY_HOLIDAY_STYLE, STRING, KeyDefault::Str("grey")),
    spec!(KEY_HOLIDAY_IGNORE_WORKDAY, BOOL, KeyDefault::Bool(true)),
    spec!(KEY_HOLIDAY_OVERRIDES, STRING, KeyDefault::Str("[]")),
    spec!(KEY_CONFLICT_DEFAULT_TOP, STRING, KeyDefault::Str("{}")),
    spec!(
        KEY_HOLIDAY_REMINDER_RULES_ENABLED,
        BOOL,
        KeyDefault::Bool(false)
    ),
    spec!(
        KEY_HOLIDAY_REMINDER_PUBLIC_HOLIDAY,
        BOOL,
        KeyDefault::Bool(true)
    ),
    spec!(
        KEY_HOLIDAY_REMINDER_TRANSFER_HOLIDAY,
        BOOL,
        KeyDefault::Bool(true)
    ),
    spec!(
        KEY_HOLIDAY_REMINDER_MAKEUP_WORKDAY,
        BOOL,
        KeyDefault::Bool(true)
    ),
    spec!(
        KEY_HOLIDAY_REMINDER_ORDINARY_WEEKEND,
        BOOL,
        KeyDefault::Bool(true)
    ),
    spec!(KEY_RECENT_JW_SCHOOLS, STRING, KeyDefault::Str("[]")),
];
