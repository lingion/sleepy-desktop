//! 课表设置页纯逻辑: 滑杆配置/幽灵基线/量化 + 每分组行序与联动可见性。
//! 基线证据 (冻结 b356e2349):
//! - ScheduleDisplayScreen.kt:47-70 六滑杆基线进页一次捕获, 绝不接 setter;
//!   :71-99 gridScale/weekScale 0.7..1.3 eps .025 截断 (it*20).toInt()/20f;
//!   :100-110 cornerRatio 0..2 eps .025 同量化;
//!   :116-120 stack/fold/rail 三档序, indexOfFirst.coerceAtLeast(0) 未知回落 stack;
//!   :140-166 inset 4..20 eps .5 roundToInt / fold 8..28;
//!   :257-277 DisplaySlider → GlassSlider;
//! - GlassSlider.kt:96-97 baseline coerceIn(range), ghost = abs(baseline-value) > eps;
//! - ScheduleDisplayGroups.kt:50-56 复杂分组内距 20/16;
//!   :91-244 共同行序 + nearestBusyDay 展开子块 (scope_schedule 无分隔线, 其余有);
//!   :136-141 显示星期最后一天守卫 (next 非空才写);
//!   :159 displayMode node=0/time=1; :187-191 trigger 未知回落 after_classes;
//!   :248-287 周 twoColumn 展开 days/balance;
//!   :290-372 网格 subInfo room/teacher/none + autoHideEvening 展开时间选择;
//!   :375-413 节假日 weekendGrey 展开补班日 + grey/strikethrough。
//!
//! 量化语义: Kotlin Float.toInt() = 向零截断; roundToInt = 四舍五入 (half-up 远离零)。
//! 上游单点: 范围常量消费 sleepy_core::prefs::keys (core-2)。

use sleepy_core::prefs::keys::{CONFLICT_FOLD_SIZE_RANGE, CONFLICT_TOP_INSET_RANGE};

/// DisplaySettingsGroup(richContent=true) 内距 (ScheduleDisplaySpacingContractTest)。
pub const RICH_GROUP_HORIZONTAL_INSET_DP: f32 = 20.0;
pub const RICH_GROUP_VERTICAL_INSET_DP: f32 = 16.0;

/// DisplayStyleSection。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplaySection {
    All,
    Week,
    Grid,
    Conflict,
}

/// 单条滑杆配置 (key/label/范围/epsilon/量化种类)。
#[derive(Debug, Clone, PartialEq)]
pub struct DisplaySliderConfig {
    pub key: &'static str,
    /// 资源键；状态可跨语言切换保留，绘制时交给 resolve_string。
    pub label: &'static str,
    pub range_start: f32,
    pub range_end: f32,
    pub epsilon: f32,
    pub scale_quantization: bool,
}

fn scale_slider(
    key: &'static str,
    label: &'static str,
    start: f32,
    end: f32,
) -> DisplaySliderConfig {
    DisplaySliderConfig {
        key,
        label,
        range_start: start,
        range_end: end,
        epsilon: 0.025,
        scale_quantization: true,
    }
}

fn inset_slider(
    key: &'static str,
    label: &'static str,
    start: f32,
    end: f32,
) -> DisplaySliderConfig {
    DisplaySliderConfig {
        key,
        label,
        range_start: start,
        range_end: end,
        epsilon: 0.5,
        scale_quantization: false,
    }
}

/// 冲突三档序 (stack/fold/rail)。
pub const CONFLICT_STYLE_OPTIONS: [(&str, &str); 3] = [
    ("stack", "settings_conflict_stack"),
    ("fold", "settings_conflict_fold"),
    ("rail", "settings_conflict_rail"),
];

/// indexOfFirst{...}.coerceAtLeast(0): 未知样式回落 stack (缺陷保留)。
pub fn selected_conflict_index(style: &str) -> usize {
    CONFLICT_STYLE_OPTIONS
        .iter()
        .position(|o| o.0 == style)
        .unwrap_or(0)
}

/// ScheduleDisplayContent 各 section 的滑杆集合与文档序。
pub fn display_content_sliders(
    section: DisplaySection,
    conflict_style: &str,
) -> Vec<DisplaySliderConfig> {
    let mut sliders = Vec::new();
    if matches!(section, DisplaySection::All | DisplaySection::Grid) {
        sliders.push(scale_slider("grid_scale", "settings_pill_scale", 0.7, 1.3));
    }
    if matches!(section, DisplaySection::All | DisplaySection::Week) {
        sliders.push(scale_slider(
            "week_scale",
            "settings_pill_week_scale",
            0.7,
            1.3,
        ));
    }
    if matches!(section, DisplaySection::All | DisplaySection::Grid) {
        sliders.push(scale_slider(
            "corner_ratio",
            "settings_pill_corner",
            0.0,
            2.0,
        ));
    }
    if matches!(section, DisplaySection::All | DisplaySection::Conflict) {
        let (key, label) = match CONFLICT_STYLE_OPTIONS[selected_conflict_index(conflict_style)].0 {
            "stack" => ("conflict_stack_inset", "settings_conflict_stack_inset"),
            "fold" => ("conflict_fold_size", "settings_conflict_fold_size"),
            _ => ("conflict_rail_inset", "settings_conflict_rail_inset"),
        };
        let range = if key == "conflict_fold_size" {
            CONFLICT_FOLD_SIZE_RANGE
        } else {
            CONFLICT_TOP_INSET_RANGE
        };
        sliders.push(inset_slider(key, label, range.0, range.1));
    }
    sliders
}

pub fn slider_config(row_key: &str) -> Option<DisplaySliderConfig> {
    let key = row_key.strip_suffix("_slider").unwrap_or(row_key);
    ["stack", "fold", "rail"]
        .into_iter()
        .flat_map(|style| display_content_sliders(DisplaySection::All, style))
        .find(|config| config.key == key)
}

pub fn read_slider<S: sleepy_core::prefs::store::PrefsStore>(
    prefs: &mut sleepy_core::prefs::store::AppPrefs<S>,
    key: &str,
) -> Option<f32> {
    Some(match key {
        "grid_scale" => prefs.get_grid_scale(),
        "week_scale" => prefs.get_week_scale(),
        "corner_ratio" => prefs.get_grid_corner_ratio(),
        "conflict_stack_inset" => prefs.get_conflict_stack_inset(),
        "conflict_rail_inset" => prefs.get_conflict_rail_inset(),
        "conflict_fold_size" => prefs.get_conflict_fold_size(),
        _ => return None,
    })
}

pub fn write_slider<S: sleepy_core::prefs::store::PrefsStore>(
    prefs: &mut sleepy_core::prefs::store::AppPrefs<S>,
    key: &str,
    value: f32,
) {
    match key {
        "grid_scale" => prefs.set_grid_scale(value),
        "week_scale" => prefs.set_week_scale(value),
        "corner_ratio" => prefs.set_grid_corner_ratio(value),
        "conflict_stack_inset" => prefs.set_conflict_stack_inset(value),
        "conflict_rail_inset" => prefs.set_conflict_rail_inset(value),
        "conflict_fold_size" => prefs.set_conflict_fold_size(value),
        _ => {}
    }
}

/// 缩放读数 "${(v*100).toInt()}%" (向零截断)。
pub fn scale_value_text(value: f32) -> String {
    format!("{}%", (value * 100.0) as i32)
}

/// 内缩读数 "${v.toInt()}dp"。
pub fn inset_value_text(value: f32) -> String {
    format!("{}dp", value as i32)
}

/// 非玻璃缩放量化: (it*20).toInt()/20f, Float 域运算保 1:1。
pub fn quantize_scale(value: f32) -> f32 {
    ((value * 20.0) as i32) as f32 / 20.0
}

/// 非玻璃内缩量化: roundToInt。
pub fn quantize_inset(value: f32) -> f32 {
    value.round()
}

/// GlassSlider.kt:97 幽灵判定 (基线已夹回范围)。
pub fn slider_ghost_visible(baseline: f32, value: f32, epsilon: f32) -> bool {
    (baseline - value).abs() > epsilon
}

/// 单滑杆状态机: 基线进页一次捕获, 拖动/松手折算为同步调用。
#[derive(Debug, Clone, PartialEq)]
pub struct DisplaySliderState {
    pub config: DisplaySliderConfig,
    pub baseline: f32,
    pub value: f32,
}

impl DisplaySliderState {
    /// 进页: 现值即基线; 基线 coerceIn(range) (GlassSlider.kt:96)。
    pub fn enter(value: f32, config: DisplaySliderConfig) -> Self {
        let baseline = value.clamp(config.range_start, config.range_end);
        Self {
            config,
            baseline,
            value,
        }
    }

    /// onValueChange: 玻璃拖动连续回显, 非玻璃立即量化。
    pub fn drag(&mut self, raw: f32, continuous_glass_input: bool) {
        self.value = if continuous_glass_input {
            raw
        } else if self.config.scale_quantization {
            quantize_scale(raw)
        } else {
            quantize_inset(raw)
        };
    }

    /// onValueChangeFinished: 玻璃松手一次量化; 返回落库值 (幽灵路径零 setter)。
    pub fn release(&mut self, continuous_glass_input: bool) -> f32 {
        if continuous_glass_input {
            self.value = if self.config.scale_quantization {
                quantize_scale(self.value)
            } else {
                quantize_inset(self.value)
            };
        }
        self.value
    }

    pub fn ghost_visible(&self) -> bool {
        slider_ghost_visible(self.baseline, self.value, self.config.epsilon)
    }

    pub fn value_text(&self) -> String {
        if self.config.scale_quantization {
            scale_value_text(self.value)
        } else {
            inset_value_text(self.value)
        }
    }
}

/// startView 三段 (ScheduleDisplayGroups.kt:100-111)。
pub fn selected_start_view(start_view: &str) -> usize {
    match start_view {
        "full" => 0,
        "today" => 2,
        _ => 1,
    }
}

/// twoColumnMode == "days" 选中判定 (:262)。
pub fn selected_two_column_mode_days(mode: &str) -> bool {
    mode == "days"
}

/// ScheduleDisplayGroups.kt:265-277: only these two rows write the week mode.
pub fn week_mode_value(row_key: &str) -> Option<&'static str> {
    match row_key {
        "settings_week_two_column_days" => Some("days"),
        "settings_week_two_column_balance" => Some("balance"),
        _ => None,
    }
}

pub fn select_week_mode<S: sleepy_core::prefs::store::PrefsStore>(
    prefs: &mut sleepy_core::prefs::store::AppPrefs<S>,
    row_key: &str,
) -> bool {
    let Some(value) = week_mode_value(row_key) else {
        return false;
    };
    prefs.set_week_two_column_mode(value);
    true
}

/// 共同/周/网格/节假日行种类。
#[derive(Debug, Clone, PartialEq)]
pub enum DisplayRowKind {
    FlatCard,
    Toggle,
    Card,
    Segmented {
        options: Vec<(&'static str, &'static str)>,
    },
    Subheading,
    TimePicker,
    Slider,
    ModeOption,
}

/// 单行模型: key=资源键, 可见性由构造函数按联动条件裁剪。
#[derive(Debug, Clone, PartialEq)]
pub struct DisplayRow {
    pub key: &'static str,
    pub kind: DisplayRowKind,
    pub show_top_separator: bool,
}

/// 共同行专用种类 (visibleDays 卡携带七行不变量)。
#[derive(Debug, Clone, PartialEq)]
pub enum CommonRowKind {
    StartViewCard,
    Toggle,
    VisibleDaysCard { day_count: usize },
    DisplayModeCard,
    TriggerSegmented,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CommonRow {
    pub key: &'static str,
    pub kind: CommonRowKind,
    pub show_top_separator: bool,
}

fn drow(key: &'static str, kind: DisplayRowKind, sep: bool) -> DisplayRow {
    DisplayRow {
        key,
        kind,
        show_top_separator: sep,
    }
}

/// CommonDisplaySettings 行序 (:91-244); nearest_busy_day 开 → 追加时机+六作用域。
pub fn common_rows(nearest_busy_day: bool) -> Vec<CommonRow> {
    let mut rows = vec![
        CommonRow {
            key: "settings_appearance_default_view",
            kind: CommonRowKind::StartViewCard,
            show_top_separator: false,
        },
        CommonRow {
            key: "settings_show_view_switcher",
            kind: CommonRowKind::Toggle,
            show_top_separator: false,
        },
        CommonRow {
            key: "settings_visible_days",
            kind: CommonRowKind::VisibleDaysCard { day_count: 7 },
            show_top_separator: false,
        },
        CommonRow {
            key: "settings_appearance_header_date",
            kind: CommonRowKind::Toggle,
            show_top_separator: false,
        },
        CommonRow {
            key: "settings_display_mode",
            kind: CommonRowKind::DisplayModeCard,
            show_top_separator: false,
        },
        CommonRow {
            key: "settings_nearest_busy_day",
            kind: CommonRowKind::Toggle,
            show_top_separator: false,
        },
    ];
    if nearest_busy_day {
        rows.push(CommonRow {
            key: "settings_nearest_busy_day_trigger",
            kind: CommonRowKind::TriggerSegmented,
            show_top_separator: false,
        });
        rows.push(CommonRow {
            key: "settings_nearest_busy_day_scope_schedule",
            kind: CommonRowKind::Toggle,
            show_top_separator: false,
        });
        rows.push(CommonRow {
            key: "settings_nearest_busy_day_scope_today",
            kind: CommonRowKind::Toggle,
            show_top_separator: true,
        });
        rows.push(CommonRow {
            key: "settings_nearest_busy_day_scope_widget_today",
            kind: CommonRowKind::Toggle,
            show_top_separator: true,
        });
        rows.push(CommonRow {
            key: "settings_nearest_busy_day_scope_widget_twoday",
            kind: CommonRowKind::Toggle,
            show_top_separator: true,
        });
        rows.push(CommonRow {
            key: "settings_nearest_busy_day_scope_widget_weekgrid",
            kind: CommonRowKind::Toggle,
            show_top_separator: true,
        });
        rows.push(CommonRow {
            key: "settings_nearest_busy_day_scope_widget_weeklist",
            kind: CommonRowKind::Toggle,
            show_top_separator: true,
        });
    }
    rows
}

/// 显示星期勾掉守卫 (:136-141): next 非空才接受, 否则保持原集合 (最后一天勾不掉)。
pub fn toggle_visible_day(current: &[u8], day: u8, selected: bool) -> Option<Vec<u8>> {
    let mut next: Vec<u8> = current.to_vec();
    if selected {
        if !next.contains(&day) {
            next.push(day);
            next.sort_unstable();
        }
    } else {
        next.retain(|d| *d != day);
    }
    if next.is_empty() {
        None
    } else {
        Some(next)
    }
}

/// trigger 未知值回落 after_classes (:187-191)。
pub fn normalized_nearest_trigger(raw: &str) -> &'static str {
    if raw == "empty_day" {
        "empty_day"
    } else {
        "after_classes"
    }
}

/// 开关行副标题资源键（ScheduleDisplayGroups.kt 各 SettingToggleRow 的 subtitle）。
pub fn toggle_subtitle(row_key: &str) -> Option<&'static str> {
    match row_key {
        "settings_appearance_header_date" => Some("settings_appearance_header_date_sub"),
        "settings_nearest_busy_day" => Some("settings_nearest_busy_day_sub"),
        "settings_nearest_busy_day_scope_widget_weekgrid" => {
            Some("settings_nearest_busy_day_scope_widget_weekgrid_sub")
        }
        "settings_grid_adaptive_height" => Some("settings_grid_adaptive_height_sub"),
        "settings_grid_pinch_zoom" => Some("settings_grid_pinch_zoom_sub"),
        "settings_grid_auto_hide_evening" => Some("settings_grid_auto_hide_evening_sub"),
        "settings_grid_show_separators" => Some("settings_appearance_separator_scope"),
        "settings_grid_long_break_spacing" => Some("settings_appearance_break_scope"),
        "settings_holiday_holiday" => Some("settings_holiday_holiday_sub"),
        "settings_holiday_weekend" => Some("settings_holiday_weekend_sub"),
        "settings_appearance_workday_visible" => Some("settings_holiday_workday_sub"),
        _ => None,
    }
}

/// 改动后安卓会 refreshWidgets() 的开关。
pub fn toggle_refreshes_widgets(row_key: &str) -> bool {
    matches!(
        row_key,
        "settings_appearance_header_date"
            | "settings_nearest_busy_day"
            | "settings_nearest_busy_day_scope_widget_today"
            | "settings_nearest_busy_day_scope_widget_twoday"
            | "settings_nearest_busy_day_scope_widget_weekgrid"
            | "settings_nearest_busy_day_scope_widget_weeklist"
            | "settings_grid_show_separators"
            | "settings_grid_long_break_spacing"
    )
}

/// WeekDisplaySettings 行序 (:248-287)。
pub fn week_rows(two_column: bool) -> Vec<DisplayRow> {
    let mut rows = vec![
        drow("week_scale_slider", DisplayRowKind::Slider, false),
        drow("settings_week_two_column", DisplayRowKind::Toggle, false),
    ];
    if two_column {
        rows.push(drow(
            "settings_week_two_column_days",
            DisplayRowKind::ModeOption,
            false,
        ));
        rows.push(drow(
            "settings_week_two_column_balance",
            DisplayRowKind::ModeOption,
            true,
        ));
    }
    rows.push(drow(
        "settings_week_hide_empty",
        DisplayRowKind::Toggle,
        true,
    ));
    rows.push(drow("settings_week_alias", DisplayRowKind::Toggle, true));
    rows
}

/// GridDisplaySettings 行序 (:290-372)。
pub fn grid_rows(auto_hide_evening: bool) -> Vec<DisplayRow> {
    let mut rows = vec![
        drow("grid_scale_slider", DisplayRowKind::Slider, false),
        drow("corner_ratio_slider", DisplayRowKind::Slider, false),
        drow(
            "settings_grid_sub_info",
            DisplayRowKind::Segmented {
                options: vec![
                    ("room", "settings_grid_sub_room"),
                    ("teacher", "settings_grid_sub_teacher"),
                    ("none", "settings_grid_sub_none"),
                ],
            },
            false,
        ),
        drow("settings_grid_alias", DisplayRowKind::Toggle, false),
        drow(
            "settings_appearance_advanced_experimental",
            DisplayRowKind::Subheading,
            false,
        ),
        drow(
            "settings_grid_adaptive_height",
            DisplayRowKind::Toggle,
            true,
        ),
        drow("settings_grid_pinch_zoom", DisplayRowKind::Toggle, true),
        drow(
            "settings_grid_auto_hide_evening",
            DisplayRowKind::Toggle,
            true,
        ),
    ];
    if auto_hide_evening {
        rows.push(drow(
            "settings_grid_evening_start",
            DisplayRowKind::TimePicker,
            false,
        ));
    }
    rows.push(drow(
        "settings_grid_show_separators",
        DisplayRowKind::Toggle,
        true,
    ));
    rows.push(drow(
        "settings_grid_long_break_spacing",
        DisplayRowKind::Toggle,
        true,
    ));
    rows
}

/// HolidayDisplaySettings 行序 (:375-413)。
pub fn holiday_rows(weekend_grey: bool) -> Vec<DisplayRow> {
    let mut rows = vec![
        drow("settings_holiday_holiday", DisplayRowKind::Toggle, false),
        drow("settings_holiday_weekend", DisplayRowKind::Toggle, true),
    ];
    if weekend_grey {
        rows.push(drow(
            "settings_appearance_workday_visible",
            DisplayRowKind::Toggle,
            true,
        ));
    }
    rows.push(drow(
        "settings_holiday_style",
        DisplayRowKind::Segmented {
            options: vec![
                ("grey", "settings_holiday_style_grey"),
                ("strikethrough", "settings_holiday_style_strikethrough"),
            ],
        },
        false,
    ));
    rows
}

/// ScheduleDisplayScreen 卡片序 (:200-244): 共同(+footer) → 周 → 网格 → 节次表头导航 → 冲突 → 节假日。
/// 四张折叠卡展开态默认 false (:178-181)。
pub const SCREEN_CARD_ORDER: [&str; 6] = [
    "settings_appearance_common",
    "settings_start_view_full",
    "settings_start_view_cards",
    "appearance_period_header",
    "settings_conflict_style",
    "settings_appearance_holidays",
];
