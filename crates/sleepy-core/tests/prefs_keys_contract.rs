//! 契约锁: 93 键字面量逐值 + 每键默认值逐值 (对 AppPrefs.kt getter 实码) (core-2)。
//! 安卓源: app/src/main/java/com/lingion/sleepy/util/AppPrefs.kt (基线 b356e2349)。
//! 默认值以 getter 实码为准, 注释只是提示 (KEY_BEFORE_CLASS_BANNER 注释 true 但无 getter, 表内记 false)。

use sleepy_core::prefs::codec::PrefType;
use sleepy_core::prefs::keys::{self, KeyDefault, KEY_SPECS};

#[test]
fn key_table_has_exactly_103_unique_entries() {
    assert_eq!(KEY_SPECS.len(), 103);
    let mut names: Vec<&str> = KEY_SPECS.iter().map(|s| s.key).collect();
    names.sort();
    let total = names.len();
    names.dedup();
    assert_eq!(names.len(), total);
}

#[test]
fn all_103_key_literals_match_android_verbatim() {
    let expected: [(&str, &str); 103] = [
        ("KEY_DARK", "dark_mode"),
        ("KEY_REMINDER", "reminder_master"),
        ("KEY_DAILY_ENABLED", "daily_reminder"),
        ("KEY_DAILY_TIME", "daily_reminder_time"),
        ("KEY_TOMORROW_REMINDER_ENABLED", "tomorrow_reminder"),
        ("KEY_TOMORROW_REMINDER_TIME", "tomorrow_reminder_time"),
        ("KEY_TODAY_REMINDER_ENABLED", "today_reminder"),
        ("KEY_BEFORE_CLASS_ENABLED", "before_class_enabled"),
        ("KEY_BEFORE_CLASS_MINUTES", "before_class_minutes"),
        ("KEY_CLASS_DND_ENABLED", "class_dnd_enabled"),
        ("KEY_CALENDAR_TARGET_ID", "calendar_import_target_id"),
        ("KEY_CALENDAR_IMPORT_RANGE", "calendar_import_range"),
        (
            "KEY_CALENDAR_APPLY_TRANSFERS",
            "calendar_import_apply_transfers",
        ),
        (
            "KEY_CALENDAR_REMINDER_MINUTES",
            "calendar_import_reminder_minutes",
        ),
        ("KEY_CALENDAR_FIRST_ALARM", "calendar_import_first_alarm"),
        (
            "KEY_CALENDAR_FIRST_ALARM_MINUTES",
            "calendar_import_first_alarm_minutes",
        ),
        ("KEY_BEFORE_CLASS_BANNER", "before_class_banner"),
        ("KEY_BEFORE_CLASS_FLUID", "before_class_fluid"),
        ("KEY_BEFORE_CLASS_MODE", "before_class_mode"),
        ("KEY_BEFORE_CLASS_FLUID_FIELDS", "before_class_fluid_fields"),
        (
            "KEY_BEFORE_CLASS_FLUID_PRIMARY",
            "before_class_fluid_primary",
        ),
        ("KEY_THEME", "theme_key"),
        ("KEY_LANG", "language"),
        ("KEY_DISPLAY_MODE", "display_mode"),
        ("KEY_GRID_SUB_INFO", "grid_sub_info"),
        ("KEY_CONFLICT_STYLE", "conflict_style"),
        ("KEY_CONFLICT_TOP_INSET", "conflict_top_inset"),
        ("KEY_CONFLICT_STACK_INSET", "conflict_stack_inset"),
        ("KEY_CONFLICT_RAIL_INSET", "conflict_rail_inset"),
        ("KEY_CONFLICT_FOLD_SIZE", "conflict_fold_size"),
        ("KEY_START_VIEW", "start_view"),
        ("KEY_SHOW_VIEW_SWITCHER", "show_view_switcher"),
        ("KEY_SHOW_DATE", "show_date"),
        ("KEY_VISIBLE_DAYS", "visible_days"),
        (
            "KEY_COMPACT_WINDOW_TODAY_FIRST",
            "compact_window_today_first",
        ),
        ("KEY_VERT_PUNCT_REPLACE", "vert_punct_replace"),
        ("KEY_WIDGET_COLORLESS", "widget_colorless"),
        ("KEY_COURSE_COLORLESS", "course_colorless"),
        ("KEY_UNDO_DEPTH", "undo_depth"),
        ("KEY_COURSE_COLOR_MODE", "course_color_mode"),
        ("KEY_COURSE_COLOR_SEED_HUE", "course_color_seed_hue"),
        ("KEY_WIDGET_SEPARATOR", "widget_separator"),
        ("KEY_GRID_SCALE", "grid_scale"),
        (
            "KEY_GRID_AUTO_HIDE_EMPTY_EVENING",
            "grid_auto_hide_empty_evening",
        ),
        ("KEY_GRID_ADAPTIVE_HEIGHT", "grid_adaptive_height"),
        ("KEY_GRID_EVENING_START", "grid_evening_start"),
        ("KEY_GRID_ROW_SCALE", "grid_row_scale"),
        ("KEY_GRID_PINCH_ZOOM", "grid_pinch_zoom"),
        ("KEY_GRID_SHOW_SEPARATORS", "grid_show_separators"),
        ("KEY_GRID_LONG_BREAK_SPACING", "grid_long_break_spacing"),
        ("KEY_NEAREST_BUSY_DAY", "nearest_busy_day"),
        ("KEY_NEAREST_BUSY_DAY_TRIGGER", "nearest_busy_day_trigger"),
        ("KEY_NEAREST_BUSY_DAY_SCHEDULE", "nearest_busy_day_schedule"),
        ("KEY_NEAREST_BUSY_DAY_TODAY", "nearest_busy_day_today"),
        (
            "KEY_NEAREST_BUSY_DAY_WIDGET_TODAY",
            "nearest_busy_day_widget_today",
        ),
        (
            "KEY_NEAREST_BUSY_DAY_WIDGET_TWODAY",
            "nearest_busy_day_widget_twoday",
        ),
        (
            "KEY_NEAREST_BUSY_DAY_WIDGET_WEEKGRID",
            "nearest_busy_day_widget_weekgrid",
        ),
        (
            "KEY_NEAREST_BUSY_DAY_WIDGET_WEEKLIST",
            "nearest_busy_day_widget_weeklist",
        ),
        ("KEY_WEEK_SCALE", "week_scale"),
        ("KEY_GRID_CORNER_RATIO", "grid_corner_ratio"),
        ("KEY_WEEK_TWO_COLUMN", "week_two_column"),
        ("KEY_WEEK_TWO_COLUMN_MODE", "week_two_column_mode"),
        ("KEY_WEEK_HIDE_EMPTY_DAYS", "week_hide_empty_days"),
        ("KEY_WEEK_USE_ALIAS", "week_use_alias"),
        ("KEY_GRID_USE_ALIAS", "grid_use_alias"),
        ("KEY_WIDGET_USE_ALIAS", "widget_use_alias"),
        ("KEY_WIDGET_SCROLL_ENABLED", "widget_scroll_enabled"),
        ("KEY_UPDATE_CHECK_ENABLED", "update_check_enabled"),
        (
            "KEY_UPDATE_NOTICE_DISMISSED_VERSION",
            "update_notice_dismissed_version",
        ),
        ("KEY_HIGH_REFRESH", "high_refresh_rate"),
        ("KEY_NAV_DOCK", "nav_dock"),
        ("KEY_UI_STYLE", "ui_style"),
        ("KEY_DOCK_THEME", "dock_theme"),
        ("KEY_PERIOD_HEADER_LAYOUT", "period_header_layout"),
        ("KEY_PERIOD_HEADER_STYLE", "period_header_style"),
        ("KEY_PERIOD_HEADER_HANGING", "period_header_hanging"),
        ("KEY_PERIOD_HEADER_FONT_SCALE", "period_header_font_scale"),
        ("KEY_PERIOD_HEADER_WIDTH_SCALE", "period_header_width_scale"),
        ("KEY_GRID_NAME_TEXT_SCALE", "grid_name_text_scale"),
        ("KEY_GRID_NAME_MAX_LINES", "grid_name_max_lines"),
        ("KEY_GRID_NAME_POS_X", "grid_name_pos_x"),
        ("KEY_GRID_NAME_POS_Y", "grid_name_pos_y"),
        ("KEY_GRID_SUB_TEXT_SCALE", "grid_sub_text_scale"),
        ("KEY_GRID_SUB_MAX_LINES", "grid_sub_max_lines"),
        ("KEY_GRID_SUB_POS_X", "grid_sub_pos_x"),
        ("KEY_GRID_SUB_POS_Y", "grid_sub_pos_y"),
        ("KEY_PERIOD_HEADER_SHOW_X", "period_header_show_x"),
        ("KEY_PERIOD_HEADER_HIDE_TIME", "period_header_hide_time"),
        (
            "KEY_PERIOD_HEADER_TIME_ALIGNMENT",
            "period_header_time_alignment",
        ),
        ("KEY_THEME_MODE", "theme_mode"),
        ("KEY_CURRENT_TABLE_ID", "current_selected_table_id"),
        ("KEY_HOLIDAY_GREY_HOLIDAY", "holiday_grey_holiday"),
        ("KEY_HOLIDAY_GREY_WEEKEND", "holiday_grey_weekend"),
        ("KEY_HOLIDAY_STYLE", "holiday_style"),
        ("KEY_HOLIDAY_IGNORE_WORKDAY", "holiday_ignore_workday"),
        ("KEY_HOLIDAY_OVERRIDES", "holiday_overrides"),
        ("KEY_CONFLICT_DEFAULT_TOP", "conflict_default_top"),
        (
            "KEY_HOLIDAY_REMINDER_RULES_ENABLED",
            "holiday_reminder_rules_enabled",
        ),
        (
            "KEY_HOLIDAY_REMINDER_PUBLIC_HOLIDAY",
            "holiday_reminder_public_holiday",
        ),
        (
            "KEY_HOLIDAY_REMINDER_TRANSFER_HOLIDAY",
            "holiday_reminder_transfer_holiday",
        ),
        (
            "KEY_HOLIDAY_REMINDER_MAKEUP_WORKDAY",
            "holiday_reminder_makeup_workday",
        ),
        (
            "KEY_HOLIDAY_REMINDER_ORDINARY_WEEKEND",
            "holiday_reminder_ordinary_weekend",
        ),
        ("KEY_RECENT_JW_SCHOOLS", "recent_jw_schools"),
    ];
    let by_literal: std::collections::HashMap<&str, &str> =
        KEY_SPECS.iter().map(|s| (s.const_name, s.key)).collect();
    for (const_name, literal) in expected {
        assert_eq!(
            by_literal.get(const_name),
            Some(&literal),
            "键 {const_name} 字面量漂移"
        );
    }
    // 常量本体与表一致 (防止表对常量错)
    assert_eq!(keys::KEY_DARK, "dark_mode");
    assert_eq!(keys::KEY_REMINDER, "reminder_master");
    assert_eq!(keys::KEY_DAILY_ENABLED, "daily_reminder");
    assert_eq!(keys::KEY_DAILY_TIME, "daily_reminder_time");
    assert_eq!(keys::KEY_TOMORROW_REMINDER_ENABLED, "tomorrow_reminder");
    assert_eq!(keys::KEY_TOMORROW_REMINDER_TIME, "tomorrow_reminder_time");
    assert_eq!(keys::KEY_TODAY_REMINDER_ENABLED, "today_reminder");
    assert_eq!(keys::KEY_BEFORE_CLASS_ENABLED, "before_class_enabled");
    assert_eq!(keys::KEY_BEFORE_CLASS_MINUTES, "before_class_minutes");
    assert_eq!(keys::KEY_CLASS_DND_ENABLED, "class_dnd_enabled");
    assert_eq!(keys::KEY_CALENDAR_TARGET_ID, "calendar_import_target_id");
    assert_eq!(keys::KEY_CALENDAR_IMPORT_RANGE, "calendar_import_range");
    assert_eq!(
        keys::KEY_CALENDAR_APPLY_TRANSFERS,
        "calendar_import_apply_transfers"
    );
    assert_eq!(
        keys::KEY_CALENDAR_REMINDER_MINUTES,
        "calendar_import_reminder_minutes"
    );
    assert_eq!(
        keys::KEY_CALENDAR_FIRST_ALARM,
        "calendar_import_first_alarm"
    );
    assert_eq!(
        keys::KEY_CALENDAR_FIRST_ALARM_MINUTES,
        "calendar_import_first_alarm_minutes"
    );
    assert_eq!(keys::KEY_BEFORE_CLASS_BANNER, "before_class_banner");
    assert_eq!(keys::KEY_BEFORE_CLASS_FLUID, "before_class_fluid");
    assert_eq!(keys::KEY_BEFORE_CLASS_MODE, "before_class_mode");
    assert_eq!(
        keys::KEY_BEFORE_CLASS_FLUID_FIELDS,
        "before_class_fluid_fields"
    );
    assert_eq!(
        keys::KEY_BEFORE_CLASS_FLUID_PRIMARY,
        "before_class_fluid_primary"
    );
    assert_eq!(keys::KEY_THEME, "theme_key");
    assert_eq!(keys::KEY_LANG, "language");
    assert_eq!(keys::KEY_DISPLAY_MODE, "display_mode");
    assert_eq!(keys::KEY_GRID_SUB_INFO, "grid_sub_info");
    assert_eq!(keys::KEY_CONFLICT_STYLE, "conflict_style");
    assert_eq!(keys::KEY_CONFLICT_TOP_INSET, "conflict_top_inset");
    assert_eq!(keys::KEY_CONFLICT_STACK_INSET, "conflict_stack_inset");
    assert_eq!(keys::KEY_CONFLICT_RAIL_INSET, "conflict_rail_inset");
    assert_eq!(keys::KEY_CONFLICT_FOLD_SIZE, "conflict_fold_size");
    assert_eq!(keys::KEY_START_VIEW, "start_view");
    assert_eq!(keys::KEY_SHOW_VIEW_SWITCHER, "show_view_switcher");
    assert_eq!(keys::KEY_SHOW_DATE, "show_date");
    assert_eq!(keys::KEY_VISIBLE_DAYS, "visible_days");
    assert_eq!(
        keys::KEY_COMPACT_WINDOW_TODAY_FIRST,
        "compact_window_today_first"
    );
    assert_eq!(keys::KEY_VERT_PUNCT_REPLACE, "vert_punct_replace");
    assert_eq!(keys::KEY_WIDGET_COLORLESS, "widget_colorless");
    assert_eq!(keys::KEY_COURSE_COLORLESS, "course_colorless");
    assert_eq!(keys::KEY_UNDO_DEPTH, "undo_depth");
    assert_eq!(keys::KEY_COURSE_COLOR_MODE, "course_color_mode");
    assert_eq!(keys::KEY_COURSE_COLOR_SEED_HUE, "course_color_seed_hue");
    assert_eq!(keys::KEY_WIDGET_SEPARATOR, "widget_separator");
    assert_eq!(keys::KEY_GRID_SCALE, "grid_scale");
    assert_eq!(
        keys::KEY_GRID_AUTO_HIDE_EMPTY_EVENING,
        "grid_auto_hide_empty_evening"
    );
    assert_eq!(keys::KEY_GRID_ADAPTIVE_HEIGHT, "grid_adaptive_height");
    assert_eq!(keys::KEY_GRID_EVENING_START, "grid_evening_start");
    assert_eq!(keys::KEY_GRID_ROW_SCALE, "grid_row_scale");
    assert_eq!(keys::KEY_GRID_PINCH_ZOOM, "grid_pinch_zoom");
    assert_eq!(keys::KEY_GRID_SHOW_SEPARATORS, "grid_show_separators");
    assert_eq!(keys::KEY_GRID_LONG_BREAK_SPACING, "grid_long_break_spacing");
    assert_eq!(keys::KEY_NEAREST_BUSY_DAY, "nearest_busy_day");
    assert_eq!(
        keys::KEY_NEAREST_BUSY_DAY_TRIGGER,
        "nearest_busy_day_trigger"
    );
    assert_eq!(
        keys::KEY_NEAREST_BUSY_DAY_SCHEDULE,
        "nearest_busy_day_schedule"
    );
    assert_eq!(keys::KEY_NEAREST_BUSY_DAY_TODAY, "nearest_busy_day_today");
    assert_eq!(
        keys::KEY_NEAREST_BUSY_DAY_WIDGET_TODAY,
        "nearest_busy_day_widget_today"
    );
    assert_eq!(
        keys::KEY_NEAREST_BUSY_DAY_WIDGET_TWODAY,
        "nearest_busy_day_widget_twoday"
    );
    assert_eq!(
        keys::KEY_NEAREST_BUSY_DAY_WIDGET_WEEKGRID,
        "nearest_busy_day_widget_weekgrid"
    );
    assert_eq!(
        keys::KEY_NEAREST_BUSY_DAY_WIDGET_WEEKLIST,
        "nearest_busy_day_widget_weeklist"
    );
    assert_eq!(keys::KEY_WEEK_SCALE, "week_scale");
    assert_eq!(keys::KEY_GRID_CORNER_RATIO, "grid_corner_ratio");
    assert_eq!(keys::KEY_WEEK_TWO_COLUMN, "week_two_column");
    assert_eq!(keys::KEY_WEEK_TWO_COLUMN_MODE, "week_two_column_mode");
    assert_eq!(keys::KEY_WEEK_HIDE_EMPTY_DAYS, "week_hide_empty_days");
    assert_eq!(keys::KEY_WEEK_USE_ALIAS, "week_use_alias");
    assert_eq!(keys::KEY_GRID_USE_ALIAS, "grid_use_alias");
    assert_eq!(keys::KEY_WIDGET_USE_ALIAS, "widget_use_alias");
    assert_eq!(keys::KEY_WIDGET_SCROLL_ENABLED, "widget_scroll_enabled");
    assert_eq!(keys::KEY_UPDATE_CHECK_ENABLED, "update_check_enabled");
    assert_eq!(
        keys::KEY_UPDATE_NOTICE_DISMISSED_VERSION,
        "update_notice_dismissed_version"
    );
    assert_eq!(keys::KEY_HIGH_REFRESH, "high_refresh_rate");
    assert_eq!(keys::KEY_NAV_DOCK, "nav_dock");
    assert_eq!(keys::KEY_UI_STYLE, "ui_style");
    assert_eq!(keys::KEY_DOCK_THEME, "dock_theme");
    assert_eq!(keys::KEY_PERIOD_HEADER_LAYOUT, "period_header_layout");
    assert_eq!(keys::KEY_PERIOD_HEADER_STYLE, "period_header_style");
    assert_eq!(keys::KEY_PERIOD_HEADER_HANGING, "period_header_hanging");
    assert_eq!(
        keys::KEY_PERIOD_HEADER_FONT_SCALE,
        "period_header_font_scale"
    );
    assert_eq!(
        keys::KEY_PERIOD_HEADER_WIDTH_SCALE,
        "period_header_width_scale"
    );
    assert_eq!(keys::KEY_GRID_NAME_TEXT_SCALE, "grid_name_text_scale");
    assert_eq!(keys::KEY_GRID_NAME_MAX_LINES, "grid_name_max_lines");
    assert_eq!(keys::KEY_GRID_NAME_POS_X, "grid_name_pos_x");
    assert_eq!(keys::KEY_GRID_NAME_POS_Y, "grid_name_pos_y");
    assert_eq!(keys::KEY_GRID_SUB_TEXT_SCALE, "grid_sub_text_scale");
    assert_eq!(keys::KEY_GRID_SUB_MAX_LINES, "grid_sub_max_lines");
    assert_eq!(keys::KEY_GRID_SUB_POS_X, "grid_sub_pos_x");
    assert_eq!(keys::KEY_GRID_SUB_POS_Y, "grid_sub_pos_y");
    assert_eq!(keys::KEY_PERIOD_HEADER_SHOW_X, "period_header_show_x");
    assert_eq!(keys::KEY_PERIOD_HEADER_HIDE_TIME, "period_header_hide_time");
    assert_eq!(
        keys::KEY_PERIOD_HEADER_TIME_ALIGNMENT,
        "period_header_time_alignment"
    );
    assert_eq!(keys::KEY_THEME_MODE, "theme_mode");
    assert_eq!(keys::KEY_CURRENT_TABLE_ID, "current_selected_table_id");
    assert_eq!(keys::KEY_HOLIDAY_GREY_HOLIDAY, "holiday_grey_holiday");
    assert_eq!(keys::KEY_HOLIDAY_GREY_WEEKEND, "holiday_grey_weekend");
    assert_eq!(keys::KEY_HOLIDAY_STYLE, "holiday_style");
    assert_eq!(keys::KEY_HOLIDAY_IGNORE_WORKDAY, "holiday_ignore_workday");
    assert_eq!(keys::KEY_HOLIDAY_OVERRIDES, "holiday_overrides");
    assert_eq!(keys::KEY_CONFLICT_DEFAULT_TOP, "conflict_default_top");
    assert_eq!(
        keys::KEY_HOLIDAY_REMINDER_RULES_ENABLED,
        "holiday_reminder_rules_enabled"
    );
    assert_eq!(
        keys::KEY_HOLIDAY_REMINDER_PUBLIC_HOLIDAY,
        "holiday_reminder_public_holiday"
    );
    assert_eq!(
        keys::KEY_HOLIDAY_REMINDER_TRANSFER_HOLIDAY,
        "holiday_reminder_transfer_holiday"
    );
    assert_eq!(
        keys::KEY_HOLIDAY_REMINDER_MAKEUP_WORKDAY,
        "holiday_reminder_makeup_workday"
    );
    assert_eq!(
        keys::KEY_HOLIDAY_REMINDER_ORDINARY_WEEKEND,
        "holiday_reminder_ordinary_weekend"
    );
    assert_eq!(keys::KEY_RECENT_JW_SCHOOLS, "recent_jw_schools");
}

#[test]
fn every_key_type_and_default_matches_getter_code() {
    let expected: [(&str, PrefType, KeyDefault); 103] = [
        ("dark_mode", PrefType::BOOL, KeyDefault::Bool(false)),
        ("reminder_master", PrefType::BOOL, KeyDefault::Bool(false)),
        ("daily_reminder", PrefType::BOOL, KeyDefault::Bool(true)),
        (
            "daily_reminder_time",
            PrefType::STRING,
            KeyDefault::Str("07:00"),
        ),
        ("tomorrow_reminder", PrefType::BOOL, KeyDefault::Bool(false)),
        (
            "tomorrow_reminder_time",
            PrefType::STRING,
            KeyDefault::Str("22:00"),
        ),
        ("today_reminder", PrefType::BOOL, KeyDefault::Bool(true)),
        (
            "before_class_enabled",
            PrefType::BOOL,
            KeyDefault::Bool(false),
        ),
        ("before_class_minutes", PrefType::INT, KeyDefault::Int(10)),
        ("class_dnd_enabled", PrefType::BOOL, KeyDefault::Bool(false)),
        (
            "calendar_import_target_id",
            PrefType::LONG,
            KeyDefault::Long(-1),
        ),
        (
            "calendar_import_range",
            PrefType::STRING,
            KeyDefault::Str("NEXT_WEEK"),
        ),
        (
            "calendar_import_apply_transfers",
            PrefType::BOOL,
            KeyDefault::Bool(true),
        ),
        (
            "calendar_import_reminder_minutes",
            PrefType::INT,
            KeyDefault::Int(15),
        ),
        (
            "calendar_import_first_alarm",
            PrefType::BOOL,
            KeyDefault::Bool(false),
        ),
        (
            "calendar_import_first_alarm_minutes",
            PrefType::INT,
            KeyDefault::Int(60),
        ),
        // 无 getter, 注释提示 true 但实码无读取路径; 按 BOOL false 记, 报告列坑位
        (
            "before_class_banner",
            PrefType::BOOL,
            KeyDefault::Bool(false),
        ),
        (
            "before_class_fluid",
            PrefType::BOOL,
            KeyDefault::Bool(false),
        ),
        // getter 无 mode 时由 legacy fluid 推导 banner, 出厂默认 "banner"
        (
            "before_class_mode",
            PrefType::STRING,
            KeyDefault::Str("banner"),
        ),
        (
            "before_class_fluid_fields",
            PrefType::STRING,
            KeyDefault::Str("name,time,room,teacher"),
        ),
        (
            "before_class_fluid_primary",
            PrefType::STRING,
            KeyDefault::Str("room"),
        ),
        ("theme_key", PrefType::STRING, KeyDefault::Str("default")),
        ("language", PrefType::STRING, KeyDefault::Str("zh-CN")),
        ("display_mode", PrefType::STRING, KeyDefault::Str("time")),
        ("grid_sub_info", PrefType::STRING, KeyDefault::Str("room")),
        ("conflict_style", PrefType::STRING, KeyDefault::Str("rail")),
        (
            "conflict_top_inset",
            PrefType::FLOAT,
            KeyDefault::Float(7.0),
        ),
        (
            "conflict_stack_inset",
            PrefType::FLOAT,
            KeyDefault::Float(7.0),
        ),
        (
            "conflict_rail_inset",
            PrefType::FLOAT,
            KeyDefault::Float(7.0),
        ),
        (
            "conflict_fold_size",
            PrefType::FLOAT,
            KeyDefault::Float(16.0),
        ),
        ("start_view", PrefType::STRING, KeyDefault::Str("cards")),
        ("show_view_switcher", PrefType::BOOL, KeyDefault::Bool(true)),
        ("show_date", PrefType::BOOL, KeyDefault::Bool(true)),
        (
            "visible_days",
            PrefType::STRING,
            KeyDefault::Str("1,2,3,4,5,6,7"),
        ),
        (
            "compact_window_today_first",
            PrefType::BOOL,
            KeyDefault::Bool(true),
        ),
        (
            "vert_punct_replace",
            PrefType::BOOL,
            KeyDefault::Bool(false),
        ),
        ("widget_colorless", PrefType::BOOL, KeyDefault::Bool(false)),
        ("course_colorless", PrefType::BOOL, KeyDefault::Bool(false)),
        ("undo_depth", PrefType::INT, KeyDefault::Int(5)),
        ("course_color_mode", PrefType::INT, KeyDefault::Int(0)),
        (
            "course_color_seed_hue",
            PrefType::FLOAT,
            KeyDefault::Float(-1.0),
        ),
        ("widget_separator", PrefType::BOOL, KeyDefault::Bool(true)),
        ("grid_scale", PrefType::FLOAT, KeyDefault::Float(1.0)),
        (
            "grid_auto_hide_empty_evening",
            PrefType::BOOL,
            KeyDefault::Bool(false),
        ),
        (
            "grid_adaptive_height",
            PrefType::BOOL,
            KeyDefault::Bool(false),
        ),
        (
            "grid_evening_start",
            PrefType::STRING,
            KeyDefault::Str("18:00"),
        ),
        ("grid_row_scale", PrefType::FLOAT, KeyDefault::Float(1.0)),
        ("grid_pinch_zoom", PrefType::BOOL, KeyDefault::Bool(false)),
        (
            "grid_show_separators",
            PrefType::BOOL,
            KeyDefault::Bool(false),
        ),
        (
            "grid_long_break_spacing",
            PrefType::BOOL,
            KeyDefault::Bool(false),
        ),
        ("nearest_busy_day", PrefType::BOOL, KeyDefault::Bool(false)),
        (
            "nearest_busy_day_trigger",
            PrefType::STRING,
            KeyDefault::Str("after_classes"),
        ),
        (
            "nearest_busy_day_schedule",
            PrefType::BOOL,
            KeyDefault::Bool(true),
        ),
        (
            "nearest_busy_day_today",
            PrefType::BOOL,
            KeyDefault::Bool(true),
        ),
        (
            "nearest_busy_day_widget_today",
            PrefType::BOOL,
            KeyDefault::Bool(true),
        ),
        (
            "nearest_busy_day_widget_twoday",
            PrefType::BOOL,
            KeyDefault::Bool(true),
        ),
        (
            "nearest_busy_day_widget_weekgrid",
            PrefType::BOOL,
            KeyDefault::Bool(true),
        ),
        (
            "nearest_busy_day_widget_weeklist",
            PrefType::BOOL,
            KeyDefault::Bool(true),
        ),
        ("week_scale", PrefType::FLOAT, KeyDefault::Float(1.0)),
        ("grid_corner_ratio", PrefType::FLOAT, KeyDefault::Float(1.0)),
        ("week_two_column", PrefType::BOOL, KeyDefault::Bool(false)),
        (
            "week_two_column_mode",
            PrefType::STRING,
            KeyDefault::Str("days"),
        ),
        (
            "week_hide_empty_days",
            PrefType::BOOL,
            KeyDefault::Bool(false),
        ),
        ("week_use_alias", PrefType::BOOL, KeyDefault::Bool(false)),
        ("grid_use_alias", PrefType::BOOL, KeyDefault::Bool(false)),
        ("widget_use_alias", PrefType::BOOL, KeyDefault::Bool(false)),
        (
            "widget_scroll_enabled",
            PrefType::BOOL,
            KeyDefault::Bool(false),
        ),
        (
            "update_check_enabled",
            PrefType::BOOL,
            KeyDefault::Bool(true),
        ),
        (
            "update_notice_dismissed_version",
            PrefType::STRING,
            KeyDefault::Str(""),
        ),
        ("high_refresh_rate", PrefType::BOOL, KeyDefault::Bool(true)),
        ("nav_dock", PrefType::BOOL, KeyDefault::Bool(false)),
        // getUiStyle 未写时 UiStyle.fromKey(null)=Classic
        ("ui_style", PrefType::STRING, KeyDefault::Str("classic")),
        // 停写只读迁移源, 读取走 getUiStyle 兜底 classic
        ("dock_theme", PrefType::STRING, KeyDefault::Str("classic")),
        (
            "period_header_layout",
            PrefType::STRING,
            KeyDefault::Str("legacy"),
        ),
        (
            "period_header_style",
            PrefType::STRING,
            KeyDefault::Str("arabic"),
        ),
        (
            "period_header_hanging",
            PrefType::FLOAT,
            KeyDefault::Float(0.0),
        ),
        (
            "period_header_font_scale",
            PrefType::FLOAT,
            KeyDefault::Float(1.0),
        ),
        (
            "period_header_width_scale",
            PrefType::FLOAT,
            KeyDefault::Float(1.0),
        ),
        (
            "grid_name_text_scale",
            PrefType::FLOAT,
            KeyDefault::Float(1.0),
        ),
        ("grid_name_max_lines", PrefType::INT, KeyDefault::Int(6)),
        ("grid_name_pos_x", PrefType::FLOAT, KeyDefault::Float(0.5)),
        ("grid_name_pos_y", PrefType::FLOAT, KeyDefault::Float(0.5)),
        (
            "grid_sub_text_scale",
            PrefType::FLOAT,
            KeyDefault::Float(1.0),
        ),
        ("grid_sub_max_lines", PrefType::INT, KeyDefault::Int(2)),
        ("grid_sub_pos_x", PrefType::FLOAT, KeyDefault::Float(0.5)),
        ("grid_sub_pos_y", PrefType::FLOAT, KeyDefault::Float(1.0)),
        (
            "period_header_show_x",
            PrefType::BOOL,
            KeyDefault::Bool(false),
        ),
        (
            "period_header_hide_time",
            PrefType::BOOL,
            KeyDefault::Bool(false),
        ),
        (
            "period_header_time_alignment",
            PrefType::STRING,
            KeyDefault::Str("dash"),
        ),
        ("theme_mode", PrefType::STRING, KeyDefault::Str("system")),
        (
            "current_selected_table_id",
            PrefType::LONG,
            KeyDefault::Long(-1),
        ),
        (
            "holiday_grey_holiday",
            PrefType::BOOL,
            KeyDefault::Bool(true),
        ),
        (
            "holiday_grey_weekend",
            PrefType::BOOL,
            KeyDefault::Bool(true),
        ),
        ("holiday_style", PrefType::STRING, KeyDefault::Str("grey")),
        (
            "holiday_ignore_workday",
            PrefType::BOOL,
            KeyDefault::Bool(true),
        ),
        ("holiday_overrides", PrefType::STRING, KeyDefault::Str("[]")),
        (
            "conflict_default_top",
            PrefType::STRING,
            KeyDefault::Str("{}"),
        ),
        (
            "holiday_reminder_rules_enabled",
            PrefType::BOOL,
            KeyDefault::Bool(false),
        ),
        (
            "holiday_reminder_public_holiday",
            PrefType::BOOL,
            KeyDefault::Bool(true),
        ),
        (
            "holiday_reminder_transfer_holiday",
            PrefType::BOOL,
            KeyDefault::Bool(true),
        ),
        (
            "holiday_reminder_makeup_workday",
            PrefType::BOOL,
            KeyDefault::Bool(true),
        ),
        (
            "holiday_reminder_ordinary_weekend",
            PrefType::BOOL,
            KeyDefault::Bool(true),
        ),
        ("recent_jw_schools", PrefType::STRING, KeyDefault::Str("[]")),
    ];
    let by_key: std::collections::HashMap<&str, (PrefType, KeyDefault)> = KEY_SPECS
        .iter()
        .map(|s| (s.key, (s.kind, s.default)))
        .collect();
    for (key, kind, default) in expected {
        assert_eq!(
            by_key.get(key),
            Some(&(kind, default)),
            "键 {key} 类型或默认值漂移"
        );
    }
}

#[test]
fn stopped_write_keys_are_flagged_read_only_migration_sources() {
    // 停写键: KEY_CONFLICT_TOP_INSET (拆分到 stack/rail 两键) 与 KEY_DOCK_THEME (并入 ui_style)
    let by_key: std::collections::HashMap<&str, bool> =
        KEY_SPECS.iter().map(|s| (s.key, s.stopped_write)).collect();
    assert_eq!(by_key.get("conflict_top_inset"), Some(&true));
    assert_eq!(by_key.get("dock_theme"), Some(&true));
    // 其余 91 键均非停写
    assert_eq!(KEY_SPECS.iter().filter(|s| s.stopped_write).count(), 2);
}

#[test]
fn aux_default_constants_match_android_literals() {
    // TomorrowReminderPrefsTest 逐条折算
    // 布尔常量放进 const 块做编译期断言: 锁的值不变, 常量被改时测试目标直接编译失败。
    const { assert!(keys::DEFAULT_TODAY_REMINDER_ENABLED) };
    const { assert!(!keys::DEFAULT_TOMORROW_REMINDER_ENABLED) };
    assert_eq!(keys::DEFAULT_TOMORROW_REMINDER_TIME, "22:00");
    // CourseColorPersistedHueTest 第 4 组
    assert_eq!(keys::COURSE_COLOR_MODE_CLASSIC, 0);
    assert_eq!(keys::COURSE_COLOR_MODE_FOLLOW_THEME, 1);
    assert_eq!(keys::COURSE_COLOR_MODE_CUSTOM, 2);
    assert_eq!(keys::COURSE_COLOR_SEED_UNSET, -1.0);
    // 其余辅助常量
    const { assert!(!keys::DEFAULT_GRID_PINCH_ZOOM) };
    const { assert!(!keys::DEFAULT_GRID_SHOW_SEPARATORS) };
    const { assert!(!keys::DEFAULT_GRID_LONG_BREAK_SPACING) };
    const { assert!(!keys::DEFAULT_NEAREST_BUSY_DAY) };
    assert_eq!(keys::CONFLICT_TOP_INSET_RANGE, (4.0, 20.0));
    assert_eq!(keys::CONFLICT_TOP_INSET_DEFAULT, 7.0);
    assert_eq!(keys::CONFLICT_FOLD_SIZE_RANGE, (8.0, 28.0));
    assert_eq!(keys::CONFLICT_FOLD_SIZE_DEFAULT, 16.0);
    assert_eq!(keys::THEME_MODE_LIGHT, "light");
    assert_eq!(keys::THEME_MODE_DARK, "dark");
    assert_eq!(keys::THEME_MODE_SYSTEM, "system");
    assert_eq!(keys::DOCK_THEME_CLASSIC, "classic");
    assert_eq!(keys::DOCK_THEME_LIQUID_GLASS, "liquid_glass");
    assert_eq!(keys::BEFORE_CLASS_MODE_BANNER, "banner");
    assert_eq!(keys::BEFORE_CLASS_MODE_FLUID, "fluid");
    assert_eq!(
        keys::NEAREST_BUSY_DAY_TRIGGER_AFTER_CLASSES,
        "after_classes"
    );
    assert_eq!(keys::NEAREST_BUSY_DAY_TRIGGER_EMPTY_DAY, "empty_day");
    assert_eq!(keys::THEME_KEY_DEFAULT, "default");
    assert_eq!(keys::UNDO_DEFAULT_MAX_DEPTH, 5);
    assert_eq!(keys::FILE, "sleepy_prefs");
}
