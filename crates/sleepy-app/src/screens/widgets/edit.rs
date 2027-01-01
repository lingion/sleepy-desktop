//! WidgetEditScreen / WidgetEditViewModel / 编辑页各分区(b356e2349)页级决策直译。
//! - 分区序 :34-45: 预览承载分区恒在交互控件之前; WideGrid 与 Appearance 互斥承载
//!   (WideGrid 承网格预览, Appearance 承今日/双日/其余族预览); Schedule/Alias 恒在;
//!   Compact 仅两「· 小」; Scroll 仅非 WeekGrid(未知 receiver 视为显示)。
//! - reload 组装 :63-88: 计数失败按 0; displayBinding 哨兵回默认; 滚动/紧凑窗
//!   未显式设置继承旧全局; 外观/自定义色板走外观门面。
//! - setter 管线 :108-203: 外观 copy 直替不重读; 别名/滚动/紧凑窗/绑定写后
//!   reload + notifyDataChanged; add/remove 自定义色 normalize 失败早退、
//!   opacity==0 → 85、当前底色命中才清并落库。
//! - 滑杆 :236-259 roundToInt + coerce + 去重写; 幽灵基线进页采样一次。
//! - 预览 :22-113 样本负 id 不入库; loadToday/loadTwoDay 决策; :42-76 位图路由尺寸。
//!   单点消费(widgets-1): cores::edit::display_binding/filter_available_tables、
//!   cores::scroll/compact_window 读写与 resolve、wide_layout::wide_settings_read、
//!   mode_for_receiver_name、appearance 之 normalize_hex/add_custom_color/
//!   remove_custom_color/parse_custom_colors/serialize_custom_colors、preview::WidePreviewStatus。
//!   roundToInt: 仓内已有两份私有副本(theme/custom.rs f32_round_to_int 与
//!   widgets/appearance.rs kotlin_round_to_int); 本模块沿用同一公式并记档,
//!   待 core 提供公共单点时随迁(与 widgets-1 W4/W5 递延同口径, 禁当第三份长期留存)。

use std::collections::{BTreeMap, HashMap};

use chrono::{Datelike, NaiveDate};
use sleepy_core::model::Course;
use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs};

use crate::widgets::appearance::{
    add_custom_color, normalize_hex, remove_custom_color, TodayWidgetAppearance,
    PRESET_BACKGROUND_HEXES,
};
use crate::widgets::cores::{compact_window, edit as edit_core, scroll};
use crate::widgets::forms::{all_widget_variants, edit_wide_grid_applies_to};
use crate::widgets::geometry::{WeekGridWideLabelSide, WeekGridWideMode, WeekGridWideSettings};
use crate::widgets::preview::WidePreviewStatus;
use crate::widgets::today_nav::PrefValue;
use crate::widgets::wide_layout::wide_settings_read;

/// Kotlin Float.roundToInt() = floor(x + 0.5)。见模块头 roundToInt 记档说明。
fn kotlin_round_to_int(x: f32) -> i32 {
    (x + 0.5).floor() as i32
}

// ── 外观存储门面(TodayWidgetAppearance.kt:73-127) ──

pub mod appearance_store {
    use std::collections::BTreeMap;

    use crate::widgets::appearance::{
        add_custom_color as list_add, normalize_hex, parse_custom_colors,
        remove_custom_color as list_remove, serialize_custom_colors, TodayWidgetAppearance,
    };
    use crate::widgets::today_nav::PrefValue;

    /// 自定义色板键(:74 KEY_CUSTOM_COLORS)。
    pub const KEY_CUSTOM_COLORS: &str = "custom_bg_colors";
    /// 存储文件名(:77)。
    pub const PREFS_NAME: &str = "widget_today_appearance";

    fn int(raw: &BTreeMap<String, PrefValue>, key: &str) -> Option<i32> {
        match raw.get(key) {
            Some(PrefValue::Int(v)) => Some(*v),
            _ => None,
        }
    }

    fn bool_of(raw: &BTreeMap<String, PrefValue>, key: &str) -> Option<bool> {
        match raw.get(key) {
            Some(PrefValue::Bool(v)) => Some(*v),
            _ => None,
        }
    }

    fn string_of(raw: &BTreeMap<String, PrefValue>, key: &str) -> Option<String> {
        match raw.get(key) {
            Some(PrefValue::String(v)) => Some(v.clone()),
            _ => None,
        }
    }

    /// read(:79-87): 类型不符 → 缺省; opacity 读后钳 0..100; 底色规整。
    pub fn read(raw: &BTreeMap<String, PrefValue>, widget_id: i32) -> TodayWidgetAppearance {
        TodayWidgetAppearance {
            opacity: int(raw, &widget_id.to_string())
                .unwrap_or(100)
                .clamp(0, 100),
            course_color_marker: bool_of(raw, &format!("course_marker_{widget_id}"))
                .unwrap_or(false),
            show_remaining_course_capsule: bool_of(raw, &format!("remaining_capsule_{widget_id}"))
                .unwrap_or(true),
            background_color_hex: normalize_hex(
                string_of(raw, &format!("bg_color_{widget_id}")).as_deref(),
            ),
        }
    }

    /// write(:89-98): opacity 写前钳; 无效底色移除键。
    pub fn write(
        raw: &mut BTreeMap<String, PrefValue>,
        widget_id: i32,
        appearance: &TodayWidgetAppearance,
    ) {
        raw.insert(
            widget_id.to_string(),
            PrefValue::Int(appearance.opacity.clamp(0, 100)),
        );
        raw.insert(
            format!("course_marker_{widget_id}"),
            PrefValue::Bool(appearance.course_color_marker),
        );
        raw.insert(
            format!("remaining_capsule_{widget_id}"),
            PrefValue::Bool(appearance.show_remaining_course_capsule),
        );
        match normalize_hex(appearance.background_color_hex.as_deref()) {
            Some(hex) => {
                raw.insert(format!("bg_color_{widget_id}"), PrefValue::String(hex));
            }
            None => {
                raw.remove(&format!("bg_color_{widget_id}"));
            }
        }
    }

    /// remove(:100-107): 四实例键全清。
    pub fn remove(raw: &mut BTreeMap<String, PrefValue>, widget_id: i32) {
        raw.remove(&widget_id.to_string());
        raw.remove(&format!("course_marker_{widget_id}"));
        raw.remove(&format!("remaining_capsule_{widget_id}"));
        raw.remove(&format!("bg_color_{widget_id}"));
    }

    /// readCustomColors(:109-110)。
    pub fn read_custom_colors(raw: &BTreeMap<String, PrefValue>) -> Vec<String> {
        parse_custom_colors(string_of(raw, KEY_CUSTOM_COLORS).as_deref())
    }

    /// addCustomColor(:112-118): 规整并入, 序列化落盘, 返回新列表。
    pub fn add_custom_color(raw: &mut BTreeMap<String, PrefValue>, hex: &str) -> Vec<String> {
        let updated = list_add(&read_custom_colors(raw), hex);
        raw.insert(
            KEY_CUSTOM_COLORS.to_string(),
            PrefValue::String(serialize_custom_colors(&updated)),
        );
        updated
    }

    /// removeCustomColor(:120-126)。
    pub fn remove_custom_color(raw: &mut BTreeMap<String, PrefValue>, hex: &str) -> Vec<String> {
        let updated = list_remove(&read_custom_colors(raw), hex);
        raw.insert(
            KEY_CUSTOM_COLORS.to_string(),
            PrefValue::String(serialize_custom_colors(&updated)),
        );
        updated
    }
}

// ── 编辑页状态(WidgetEditViewModel.kt:23-37/:63-88) ──

/// 编辑页状态(WidgetEditUiState :23-37 逐字段)。
#[derive(Debug, Clone, PartialEq)]
pub struct EditState {
    pub widget_id: i32,
    /// :77 displayBinding 后; Some = 显式绑定, None = 跟随默认。
    pub current_binding: Option<i64>,
    /// :72 有课课表(输入序)。
    pub available_tables: Vec<(i64, String)>,
    /// :79 全局一档。
    pub use_alias: bool,
    /// :80 provider 解析结果。
    pub receiver_simple_name: Option<String>,
    /// :81 本实例一档(未设置继承旧全局)。
    pub scroll_enabled: bool,
    /// :82 本实例一档(出厂 true)。
    pub compact_today_first: bool,
    pub wide_grid_settings: WeekGridWideSettings,
    pub appearance: TodayWidgetAppearance,
    pub custom_background_colors: Vec<String>,
    /// 透明度滑杆原值标记基线(WidgetEditAppearanceSection.kt:250 initialValue):
    /// 进页时从存储采样一次(opacity_ghost_baseline), 编辑过程中不更新, 换一个
    /// 小组件时(build_edit_state 重新装配整个 EditState)才重新采样。
    pub opacity_baseline: i32,
}

// ── 外观区预览(WidgetEditAppearanceSection.kt 预览块) ──

/// 编辑页外观预览的跨帧缓存(宿主在打开编辑页/绑定课表/别名改变时装配一次,
/// 不每帧读库; 外观字段本身不缓存在这里, 由调用方在绘制时用正在编辑的
/// state.appearance 现织现画, 做到拖透明度/换底色立刻在预览里跟着变)。
#[derive(Debug, Clone)]
pub struct EditPreviewData {
    pub family: crate::widgets::forms::WidgetFamily,
    pub today: crate::widgets::models::WidgetData,
    pub two_day: crate::widgets::models::TwoDayData,
    pub week: crate::widgets::models::WeekData,
    pub resolved_today: NaiveDate,
    pub now_min: Option<i32>,
    pub colors: HashMap<i64, u32>,
    pub neutral: u32,
}

impl EditPreviewData {
    /// 把正在编辑的外观织进三个模型的 appearance 字段, 返回供
    /// `host::float_runtime::paint_widget_form` 直接使用的三份(今日/双日/周)数据。
    pub fn with_appearance(
        &self,
        appearance: &TodayWidgetAppearance,
    ) -> (
        crate::widgets::models::WidgetData,
        crate::widgets::models::TwoDayData,
        crate::widgets::models::WeekData,
    ) {
        let mut today = self.today.clone();
        today.appearance = Some(appearance.clone());
        let mut two_day = self.two_day.clone();
        two_day.appearance = Some(appearance.clone());
        let mut week = self.week.clone();
        week.appearance = Some(appearance.clone());
        (today, two_day, week)
    }
}

/// 单帧用的外观预览视图: 借用调用方当帧的 `prefs`, 携带已按正在编辑外观
/// 现织好的三份数据, 直接喂给 `paint_widget_form`。
pub struct EditAppearancePreview<'a> {
    pub prefs: &'a dyn sleepy_core::prefs::store::PrefsStore,
    pub family: crate::widgets::forms::WidgetFamily,
    pub today: crate::widgets::models::WidgetData,
    pub two_day: crate::widgets::models::TwoDayData,
    pub week: crate::widgets::models::WeekData,
    pub resolved_today: NaiveDate,
    pub now_min: Option<i32>,
    pub colors: HashMap<i64, u32>,
    pub neutral: u32,
}

/// reload 输入(平台壳取数的注入口)。
pub struct EditReloadInputs {
    pub widget_id: i32,
    pub tables: Vec<(i64, String)>,
    pub course_counts: HashMap<i64, i32>,
    pub raw_binding: Option<i64>,
    pub prefs: AppPrefs<JsonFilePrefs>,
    pub scroll_raw: HashMap<String, bool>,
    pub compact_raw: HashMap<String, bool>,
    pub wide_raw: HashMap<String, String>,
    pub appearance_raw: BTreeMap<String, PrefValue>,
    pub receiver_class_name: Option<String>,
    pub configure_class_name: Option<String>,
}

/// receiverSimpleName 解析(:97-102): provider 优先, configure 兜底, 取最后 '.' 后段。
pub fn resolve_receiver_simple_name(
    provider_class_name: Option<&str>,
    configure_class_name: Option<&str>,
) -> Option<String> {
    provider_class_name
        .or(configure_class_name)
        .map(|name| name.rsplit('.').next().unwrap_or(name).to_string())
}

/// reload 组装(:63-88)。
pub fn build_edit_state(inputs: &EditReloadInputs) -> EditState {
    let ids: Vec<i64> = inputs.tables.iter().map(|(id, _)| *id).collect();
    let counts = &inputs.course_counts;
    let kept = edit_core::filter_available_tables(&ids, |id| counts.get(&id).copied().unwrap_or(0));
    let available_tables: Vec<(i64, String)> = kept
        .into_iter()
        .filter_map(|id| inputs.tables.iter().find(|(tid, _)| *tid == id).cloned())
        .collect();
    let receiver_simple_name = resolve_receiver_simple_name(
        inputs.receiver_class_name.as_deref(),
        inputs.configure_class_name.as_deref(),
    );
    EditState {
        widget_id: inputs.widget_id,
        current_binding: edit_core::display_binding(inputs.raw_binding),
        available_tables,
        use_alias: inputs.prefs.is_widget_use_alias(),
        scroll_enabled: scroll::resolve(
            scroll::read(&inputs.scroll_raw, inputs.widget_id),
            inputs.prefs.is_widget_scroll_enabled(),
        ),
        compact_today_first: compact_window::resolve(
            compact_window::read(&inputs.compact_raw, inputs.widget_id),
            inputs.prefs.is_compact_window_today_first(),
        ),
        wide_grid_settings: wide_settings_read(
            &inputs.wide_raw,
            inputs.widget_id,
            receiver_simple_name.as_deref(),
        ),
        appearance: appearance_store::read(&inputs.appearance_raw, inputs.widget_id),
        custom_background_colors: appearance_store::read_custom_colors(&inputs.appearance_raw),
        receiver_simple_name,
        opacity_baseline: opacity_ghost_baseline(&inputs.appearance_raw, inputs.widget_id),
    }
}

// ── 分区序(WidgetEditScreen.kt:34-45) ──

/// 编辑页分区。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditSection {
    /// WeekGridWide 预览 + 侧位(仅两新竖直/横向接收器)。
    WideGrid,
    /// 外观(今日/双日族含预览; 其余族仅控件)。
    Appearance,
    Schedule,
    Alias,
    /// 三天窗口档位(仅两「· 小」)。
    Compact,
    /// 强制滚动(非 WeekGrid 族; 未知视为显示)。
    Scroll,
}

/// Appearance.appliesTo(:84-87): receiver 在注册表内。
pub fn appearance_applies_to(receiver: Option<&str>) -> bool {
    receiver.is_some_and(|name| {
        all_widget_variants()
            .iter()
            .any(|v| v.receiver_name == name)
    })
}

/// Scroll 分区显示条件(:44): receiver 不含 "WeekGrid"(null 视为显示)。
fn scroll_section_visible(receiver: Option<&str>) -> bool {
    !receiver.is_some_and(|name| name.contains("WeekGrid"))
}

/// buildEditSections(:34-45): 顺序即契约。
pub fn build_edit_sections(receiver: Option<&str>) -> Vec<EditSection> {
    let mut sections = Vec::new();
    if edit_wide_grid_applies_to(receiver) {
        sections.push(EditSection::WideGrid);
    }
    if appearance_applies_to(receiver) {
        sections.push(EditSection::Appearance);
    }
    sections.push(EditSection::Schedule);
    sections.push(EditSection::Alias);
    if compact_window::applies_to(receiver) {
        sections.push(EditSection::Compact);
    }
    if scroll_section_visible(receiver) {
        sections.push(EditSection::Scroll);
    }
    sections
}

// ── 选项行(WidgetEditSchedule/Alias/Compact) ──

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduleOption {
    pub table_id: Option<i64>,
    pub label: String,
    pub selected: bool,
}

/// 课表选项(:37-53): 默认行(=None)恒首, 随后输入序课表。
pub fn build_schedule_options(state: &EditState) -> Vec<ScheduleOption> {
    let mut rows = vec![ScheduleOption {
        table_id: None,
        label: "widget_edit_default_label".to_string(),
        selected: state.current_binding.is_none(),
    }];
    for (id, name) in &state.available_tables {
        rows.push(ScheduleOption {
            table_id: Some(*id),
            label: name.clone(),
            selected: state.current_binding == Some(*id),
        });
    }
    rows
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AliasOption {
    pub label_res: &'static str,
    pub selected: bool,
    pub value: bool,
}

/// 别名选项(:38-50): 原名在前, 别名在后。
pub fn build_alias_options(use_alias: bool) -> Vec<AliasOption> {
    vec![
        AliasOption {
            label_res: "settings_name_original",
            selected: !use_alias,
            value: false,
        },
        AliasOption {
            label_res: "settings_name_alias",
            selected: use_alias,
            value: true,
        },
    ]
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompactOption {
    pub label_res: &'static str,
    pub selected: bool,
    pub value: bool,
}

/// 三天窗口档位(:40-52): 今日居首在前。
pub fn build_compact_options(today_first: bool) -> Vec<CompactOption> {
    vec![
        CompactOption {
            label_res: "widget_edit_compact_today_first",
            selected: today_first,
            value: true,
        },
        CompactOption {
            label_res: "widget_edit_compact_today_second",
            selected: !today_first,
            value: false,
        },
    ]
}

// ── 滚动开关确认流(WidgetEditScrollSection.kt:48-51/:61-66) ──

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScrollToggleDecision {
    ShowConfirm,
    Write(bool),
}

pub fn build_scroll_toggle_decision(on: bool) -> ScrollToggleDecision {
    if on {
        ScrollToggleDecision::ShowConfirm
    } else {
        ScrollToggleDecision::Write(false)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScrollConfirmDecision {
    Write(bool),
    NoWrite,
}

/// 确认弹窗动作: 确认才写 true, 取消/回弹不写入。
pub fn scroll_confirm(confirmed: bool) -> ScrollConfirmDecision {
    if confirmed {
        ScrollConfirmDecision::Write(true)
    } else {
        ScrollConfirmDecision::NoWrite
    }
}

// ── 透明度滑杆(WidgetEditAppearanceSection.kt:236-259) ──

/// 拖动: roundToInt → 钳 0..100 → 与当前不同才写; 返回(本地显示值, 待写外观)。
pub fn opacity_slider_change(
    appearance: &TodayWidgetAppearance,
    value: f32,
) -> (i32, Option<TodayWidgetAppearance>) {
    let rounded = kotlin_round_to_int(value).clamp(0, 100);
    let write = if rounded != appearance.opacity {
        Some(TodayWidgetAppearance {
            opacity: rounded,
            ..appearance.clone()
        })
    } else {
        None
    };
    (rounded, write)
}

/// 松手: 提交本地值(钳 0..100), 去重。
pub fn opacity_slider_finish(
    appearance: &TodayWidgetAppearance,
    local: i32,
) -> Option<TodayWidgetAppearance> {
    let committed = local.clamp(0, 100);
    if committed != appearance.opacity {
        Some(TodayWidgetAppearance {
            opacity: committed,
            ..appearance.clone()
        })
    } else {
        None
    }
}

/// 幽灵基线(:117-119): 进页时从存储采样一次, 不接实时 setter。
pub fn opacity_ghost_baseline(raw: &BTreeMap<String, PrefValue>, widget_id: i32) -> i32 {
    appearance_store::read(raw, widget_id).opacity
}

// ── 色板(WidgetEditAppearanceSection.kt:194-197/:315-336) ──

/// 色板并集(:315-317): 预设在前 + 自定义(distinct 保首见序)。
pub fn swatch_list(custom: &[String]) -> Vec<String> {
    let mut out: Vec<String> = PRESET_BACKGROUND_HEXES
        .iter()
        .map(|s| s.to_string())
        .collect();
    for hex in custom {
        if !out.contains(hex) {
            out.push(hex.clone());
        }
    }
    out
}

/// 色板点击(:319-334): opacity==0 时提到 85, 其余保持; 底色置为该 hex。
pub fn swatch_click(appearance: &TodayWidgetAppearance, hex: &str) -> TodayWidgetAppearance {
    let next_opacity = if appearance.opacity == 0 {
        85
    } else {
        appearance.opacity
    };
    TodayWidgetAppearance {
        opacity: next_opacity,
        background_color_hex: Some(hex.to_string()),
        ..appearance.clone()
    }
}

/// 默认色板点击(:310-312): 只清底色。
pub fn default_swatch_click(appearance: &TodayWidgetAppearance) -> TodayWidgetAppearance {
    TodayWidgetAppearance {
        background_color_hex: None,
        ..appearance.clone()
    }
}

/// 重置(:380-383)。
pub fn reset_appearance() -> TodayWidgetAppearance {
    TodayWidgetAppearance::default()
}

/// 可删自定义色(:194-197): 当前底色规整后命中自定义集(忽略大小写)。
pub fn removable_hex(appearance: &TodayWidgetAppearance, custom: &[String]) -> Option<String> {
    let selected = normalize_hex(appearance.background_color_hex.as_deref())?;
    if custom.iter().any(|c| c.eq_ignore_ascii_case(&selected)) {
        Some(selected)
    } else {
        None
    }
}

/// 标记/胶囊开关仅标准预览族可见(:103/:344): Today* / TwoDay*。
pub fn marker_capsule_visible(receiver: Option<&str>) -> bool {
    receiver.is_some_and(|name| name.starts_with("Today") || name.starts_with("TwoDay"))
}

// ── 宽网格预览内容(WidgetEditWideGridSection.kt:93-151) ──

/// 宽网格区状态判定(桌面侧简化: 同步装配, 不会落在 LOADING/STALE/
/// UNAVAILABLE/ERROR 任一分支)。预览数据缺失(未绑定且无默认课表)
/// 即 NoTable; 有预览但周数据全空即 Empty(仍画真实空网格); 否则 Ready。
pub fn wide_preview_status_for(has_preview: bool, all_days_empty: bool) -> WidePreviewStatus {
    if !has_preview {
        WidePreviewStatus::NoTable
    } else if all_days_empty {
        WidePreviewStatus::Empty
    } else {
        WidePreviewStatus::Ready
    }
}

/// 预览内容决策。
#[derive(Debug, Clone, PartialEq)]
pub struct WidePreviewDecision {
    /// 状态文案资源(READY → None)。
    pub message_res: Option<&'static str>,
    /// 无帧时才显示文案(:101)。
    pub show_message: bool,
    /// 无帧且 LOADING/STALE 转圈(:129-133)。
    pub show_spinner: bool,
    /// 无帧且无文案时的兜底文案(:132)。
    pub no_frame_message_res: &'static str,
    /// 侧位行仅 HORIZONTAL, 顺序 LEFT/RIGHT(:138-150)。
    pub side_options: Vec<WeekGridWideLabelSide>,
    pub preview_aspect: f32,
    /// 固定布局恒在(WeekGridWideEmpiricalStressTest 锁)。
    pub fixed_layout: bool,
    /// 永不提供形态选择器。
    pub shape_selector: bool,
}

pub fn wide_preview_decision(
    status: WidePreviewStatus,
    has_frame: bool,
    mode: WeekGridWideMode,
) -> WidePreviewDecision {
    let message_res = match status {
        WidePreviewStatus::Loading | WidePreviewStatus::Stale => Some("loading"),
        WidePreviewStatus::NoTable => Some("widget_create_schedule"),
        WidePreviewStatus::Empty => Some("widget_wide_grid_empty"),
        WidePreviewStatus::Unavailable => Some("widget_wide_grid_unavailable"),
        WidePreviewStatus::Error => Some("widget_wide_grid_preview_error"),
        WidePreviewStatus::Ready => None,
    };
    let show_spinner = !has_frame
        && matches!(
            status,
            WidePreviewStatus::Loading | WidePreviewStatus::Stale
        );
    let side_options = if mode == WeekGridWideMode::Horizontal {
        vec![WeekGridWideLabelSide::Left, WeekGridWideLabelSide::Right]
    } else {
        Vec::new()
    };
    WidePreviewDecision {
        message_res,
        show_message: message_res.is_some() && !has_frame,
        show_spinner,
        no_frame_message_res: message_res.unwrap_or("widget_wide_grid_preview_error"),
        side_options,
        preview_aspect: 300.0 / 160.0,
        fixed_layout: true,
        shape_selector: false,
    }
}

// ── setter 管线(WidgetEditViewModel.kt:108-203) ──

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BindingEffects {
    pub widget_id: i32,
    pub put: bool,
    pub table_id: Option<i64>,
    pub reload: bool,
    pub notify_data_changed: bool,
}

/// :196-203 null → remove, 否则 put; 写后 reload + notify。
pub fn set_binding_effects(widget_id: i32, table_id: Option<i64>) -> BindingEffects {
    BindingEffects {
        widget_id,
        put: table_id.is_some(),
        table_id,
        reload: true,
        notify_data_changed: true,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AliasEffects {
    pub value: bool,
    pub write_global_pref: bool,
    pub reload: bool,
    pub notify_data_changed: bool,
}

/// :182-188 全局一档, 写 AppPrefs 后 reload + notify。
pub fn set_use_alias_effects(value: bool) -> AliasEffects {
    AliasEffects {
        value,
        write_global_pref: true,
        reload: true,
        notify_data_changed: true,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScrollEffects {
    pub widget_id: i32,
    pub value: bool,
    pub write_per_widget: bool,
    pub reload: bool,
    pub notify_data_changed: bool,
}

/// :158-164 本实例一档, 写 Store 后 reload + notify。
pub fn set_scroll_effects(widget_id: i32, value: bool) -> ScrollEffects {
    ScrollEffects {
        widget_id,
        value,
        write_per_widget: true,
        reload: true,
        notify_data_changed: true,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CompactEffects {
    pub widget_id: i32,
    pub value: bool,
    pub write_per_widget: bool,
    pub reload: bool,
    pub notify_data_changed: bool,
}

/// :170-176 本实例一档, 写 Store 后 reload + notify。
pub fn set_compact_effects(widget_id: i32, value: bool) -> CompactEffects {
    CompactEffects {
        widget_id,
        value,
        write_per_widget: true,
        reload: true,
        notify_data_changed: true,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AppearanceEffects {
    pub reload: bool,
    pub notify_data_changed: bool,
}

/// :108-112 写 Store + copy 直替, 不 reload。
pub fn set_appearance_effects() -> AppearanceEffects {
    AppearanceEffects {
        reload: false,
        notify_data_changed: true,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CustomColorEffects {
    pub custom_colors: Vec<String>,
    pub appearance: TodayWidgetAppearance,
    pub notify_data_changed: bool,
}

/// :114-128 normalize 失败 → None(早退); 成功 → 新列表 + 外观(opacity==0→85)。
pub fn add_custom_color_effects(state: &EditState, hex: &str) -> Option<CustomColorEffects> {
    let normalized = normalize_hex(Some(hex))?;
    let custom_colors = add_custom_color(&state.custom_background_colors, hex);
    let current = &state.appearance;
    let appearance = TodayWidgetAppearance {
        opacity: if current.opacity == 0 {
            85
        } else {
            current.opacity
        },
        background_color_hex: Some(normalized),
        ..current.clone()
    };
    Some(CustomColorEffects {
        custom_colors,
        appearance,
        notify_data_changed: true,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct RemoveColorEffects {
    pub custom_colors: Vec<String>,
    pub appearance: TodayWidgetAppearance,
    /// 当前底色命中 → 清底色须落库(:136)。
    pub appearance_write: bool,
    pub notify_data_changed: bool,
}

/// :130-146 normalize 失败 → None; 移除自定义色; 当前底色忽略大小写命中才清并落库。
pub fn remove_custom_color_effects(state: &EditState, hex: &str) -> Option<RemoveColorEffects> {
    let normalized = normalize_hex(Some(hex))?;
    let custom_colors = remove_custom_color(&state.custom_background_colors, hex);
    let current = &state.appearance;
    let hit = current
        .background_color_hex
        .as_deref()
        .is_some_and(|bg| bg.eq_ignore_ascii_case(&normalized));
    let (appearance, appearance_write) = if hit {
        (
            TodayWidgetAppearance {
                background_color_hex: None,
                ..current.clone()
            },
            true,
        )
    } else {
        (current.clone(), false)
    };
    Some(RemoveColorEffects {
        custom_colors,
        appearance,
        appearance_write,
        notify_data_changed: true,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WideLabelSideEffects {
    pub settings: WeekGridWideSettings,
    pub notify_data_changed: bool,
    pub reload: bool,
}

/// :148-156 read 当前设置 → copy(labelSide) → 写 + copy 直替 + notify(不 reload)。
pub fn set_wide_label_side_effects(
    raw: &HashMap<String, String>,
    widget_id: i32,
    receiver: Option<&str>,
    side: WeekGridWideLabelSide,
) -> WideLabelSideEffects {
    let current = wide_settings_read(raw, widget_id, receiver);
    let settings = WeekGridWideSettings {
        label_side: side,
        ..current
    };
    // 写路径由壳层用 wide_layout::wide_settings_write 同名单点执行(本决策只产出目标设置)。
    WideLabelSideEffects {
        settings,
        notify_data_changed: true,
        reload: false,
    }
}

// ── 预览样本与数据决策(WidgetAppearancePreview.kt) ──

/// 样本课(:22-35): 负 id 永不入库; 周几取 today 的星期。
pub fn sample_courses(today: NaiveDate) -> Vec<Course> {
    let day = today.weekday().number_from_monday() as i32;
    vec![
        Course {
            id: -1,
            group_id: "preview-1".into(),
            table_id: -1,
            course_name: "高等数学".into(),
            room: "主楼 201".into(),
            day,
            start_node: 1,
            step: 2,
            start_week: 1,
            end_week: 16,
            color: "#FF6750A4".into(),
            ..Default::default()
        },
        Course {
            id: -2,
            group_id: "preview-2".into(),
            table_id: -1,
            course_name: "大学英语".into(),
            room: "外语楼 305".into(),
            day,
            start_node: 3,
            step: 2,
            start_week: 1,
            end_week: 16,
            color: "#FF3D8BCD".into(),
            ..Default::default()
        },
    ]
}

/// loadToday 决策(:79-89)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TodayPreviewPlan {
    /// source 缺失 → 样本(:82)。
    Sample,
    /// 有源且载入非空 → 真实数据(:83-85)。
    RealData(NaiveDate),
    /// 载入为空 → 样本但保留 isDark/themeKey(:86-88)。
    SampleKeepTheme,
}

/// loadToday 决策: 今日有课用今日; 否则 target 有课用 target; 都无 → 今日;
/// 载入数据空 → 样本(保留主题)。
pub fn today_preview_plan(
    today: NaiveDate,
    has_source: bool,
    today_has_courses: bool,
    target_date: NaiveDate,
    target_has_courses: bool,
    loaded_data_non_empty: bool,
) -> TodayPreviewPlan {
    if !has_source {
        return TodayPreviewPlan::Sample;
    }
    let date = if today_has_courses {
        today
    } else if target_has_courses {
        target_date
    } else {
        today
    };
    if loaded_data_non_empty {
        TodayPreviewPlan::RealData(date)
    } else {
        TodayPreviewPlan::SampleKeepTheme
    }
}

/// loadTwoDay 决策(:91-113)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TwoDayPreviewPlan {
    /// 任一有课直接用真数据(:95)。
    RealData,
    /// 最近有课日双日窗(:103-106)。
    NearestBusy(Vec<NaiveDate>),
    /// 样本(:108-112)。
    Sample,
}

/// loadTwoDay 决策。
pub fn two_day_preview_plan(
    _today: NaiveDate,
    any_day_has_courses: bool,
    nearest_busy_status: bool,
    target_date: Option<NaiveDate>,
    nearest: Vec<NaiveDate>,
    target_has_courses: bool,
) -> TwoDayPreviewPlan {
    if any_day_has_courses {
        return TwoDayPreviewPlan::RealData;
    }
    if nearest_busy_status {
        if let Some(target) = target_date {
            let dates = if nearest.len() >= 2 {
                nearest.into_iter().take(2).collect()
            } else {
                vec![target, target + chrono::Duration::days(1)]
            };
            if target_has_courses {
                return TwoDayPreviewPlan::NearestBusy(dates);
            }
        }
    }
    TwoDayPreviewPlan::Sample
}

/// loadOtherBitmap 位图路由(:42-76)。
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum OtherPreviewRoute {
    WideGrid {
        width_dp: f32,
        height_dp: f32,
    },
    WeekList {
        width_dp: f32,
        height_dp: f32,
        small: bool,
    },
    WeekView {
        width_dp: f32,
        height_dp: f32,
        small: bool,
    },
    GridSmallToday {
        width_dp: f32,
        height_dp: f32,
    },
    GridFull {
        width_dp: f32,
        height_dp: f32,
    },
}

pub fn other_preview_route(receiver_name: &str) -> OtherPreviewRoute {
    if receiver_name.starts_with("WeekGridVertical")
        || receiver_name.starts_with("WeekGridHorizontal")
    {
        return OtherPreviewRoute::WideGrid {
            width_dp: 280.0,
            height_dp: 160.0,
        };
    }
    let small =
        receiver_name.starts_with("WeekListSmall") || receiver_name.starts_with("WeekViewSmall");
    let width = if small { 140.0 } else { 280.0 };
    if receiver_name.starts_with("WeekList") {
        return OtherPreviewRoute::WeekList {
            width_dp: width,
            height_dp: 160.0,
            small,
        };
    }
    if receiver_name.starts_with("WeekView") {
        return OtherPreviewRoute::WeekView {
            width_dp: width,
            height_dp: 160.0,
            small,
        };
    }
    if receiver_name.starts_with("WeekGridSmall") {
        return OtherPreviewRoute::GridSmallToday {
            width_dp: 160.0,
            height_dp: 160.0,
        };
    }
    OtherPreviewRoute::GridFull {
        width_dp: 280.0,
        height_dp: 250.0,
    }
}

#[cfg(test)]
mod config_list_tests {
    //! 配置项清单锁定(WidgetEditScreen.kt:34-45 顺序; AliasSection:38-50、
    //! CompactWindowSection:40-52、TodayWidgetAppearance.kt:17-25 默认值/取值范围)。
    use super::*;

    #[test]
    fn section_order_today_family() {
        use EditSection::*;
        assert_eq!(
            build_edit_sections(Some("TodayWidgetReceiver")),
            [Appearance, Schedule, Alias, Scroll]
        );
        assert_eq!(
            build_edit_sections(Some("TwoDaySmallWidgetReceiver")),
            [Appearance, Schedule, Alias, Scroll]
        );
    }

    #[test]
    fn section_order_week_grid_wide_family() {
        use EditSection::*;
        assert_eq!(
            build_edit_sections(Some("WeekGridHorizontalWidgetProvider")),
            [WideGrid, Appearance, Schedule, Alias]
        );
        assert_eq!(
            build_edit_sections(Some("WeekGridVerticalWidgetProvider")),
            [WideGrid, Appearance, Schedule, Alias]
        );
    }

    #[test]
    fn section_order_plain_week_grid_excludes_scroll_and_wide() {
        use EditSection::*;
        // 含 "WeekGrid" 但非横/竖宽网格接收器: 无 WideGrid 分区, 无 Scroll 分区。
        assert_eq!(
            build_edit_sections(Some("WeekGridWidgetProvider")),
            [Appearance, Schedule, Alias]
        );
    }

    #[test]
    fn section_order_compact_family() {
        use EditSection::*;
        // 仅两「· 小」变体带 Compact 分区, Scroll 恒在(不含 "WeekGrid")。
        assert_eq!(
            build_edit_sections(Some("WeekListSmallWidgetReceiver")),
            [Appearance, Schedule, Alias, Compact, Scroll]
        );
        assert_eq!(
            build_edit_sections(Some("WeekViewSmallWidgetReceiver")),
            [Appearance, Schedule, Alias, Compact, Scroll]
        );
    }

    #[test]
    fn section_order_unknown_receiver_treated_as_visible() {
        use EditSection::*;
        // 未知/缺失 receiver: Appearance/Compact 不适用, Scroll 按"null 视为显示"。
        assert_eq!(build_edit_sections(None), [Schedule, Alias, Scroll]);
    }

    #[test]
    fn alias_options_order_and_defaults() {
        // 原名在前、别名在后(AliasSection.kt:38-50); 默认(use_alias=false)原名选中。
        let opts = build_alias_options(false);
        assert_eq!(opts.len(), 2);
        assert_eq!(opts[0].label_res, "settings_name_original");
        assert!(opts[0].selected);
        assert!(!opts[0].value);
        assert_eq!(opts[1].label_res, "settings_name_alias");
        assert!(!opts[1].selected);
        assert!(opts[1].value);

        let opts_on = build_alias_options(true);
        assert!(!opts_on[0].selected);
        assert!(opts_on[1].selected);
    }

    #[test]
    fn compact_options_order_and_defaults() {
        // 今日居首在前(CompactWindowSection.kt:40-52); 出厂默认 today_first=true。
        let opts = build_compact_options(true);
        assert_eq!(opts.len(), 2);
        assert_eq!(opts[0].label_res, "widget_edit_compact_today_first");
        assert!(opts[0].selected);
        assert!(opts[0].value);
        assert_eq!(opts[1].label_res, "widget_edit_compact_today_second");
        assert!(!opts[1].selected);
        assert!(!opts[1].value);

        let opts_off = build_compact_options(false);
        assert!(!opts_off[0].selected);
        assert!(opts_off[1].selected);
    }

    #[test]
    fn schedule_options_default_row_first_then_input_order() {
        let state = EditState {
            widget_id: 1,
            current_binding: None,
            available_tables: vec![(9, "乙".to_string()), (7, "甲".to_string())],
            use_alias: false,
            receiver_simple_name: None,
            scroll_enabled: false,
            compact_today_first: true,
            wide_grid_settings: WeekGridWideSettings::default(),
            appearance: TodayWidgetAppearance::default(),
            custom_background_colors: vec![],
            opacity_baseline: 100,
        };
        let rows = build_schedule_options(&state);
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0].table_id, None);
        assert!(rows[0].selected);
        // 随后按输入序(课表加载序), 不按名称或 id 重排。
        assert_eq!(rows[1].table_id, Some(9));
        assert_eq!(rows[2].table_id, Some(7));
        assert!(!rows[1].selected && !rows[2].selected);
    }

    #[test]
    fn opacity_default_and_range() {
        assert_eq!(TodayWidgetAppearance::default().opacity, 100);
        // roundToInt + coerce 0..100(WidgetEditAppearanceSection.kt:236-259)。
        let base = TodayWidgetAppearance::default();
        let (shown, _) = opacity_slider_change(&base, 150.0);
        assert_eq!(shown, 100);
        let (shown_neg, _) = opacity_slider_change(&base, -10.0);
        assert_eq!(shown_neg, 0);
        // 默认 opacity 已是 100: 999 钳到 100 与当前值相同, 不触发写(None)。
        assert!(opacity_slider_finish(&base, 999).is_none());
        assert_eq!(opacity_slider_finish(&base, -999).unwrap().opacity, 0);
        // 从非默认值出发时, 钳到 100 才是真变化。
        let low = TodayWidgetAppearance {
            opacity: 0,
            ..base.clone()
        };
        assert_eq!(opacity_slider_finish(&low, 999).unwrap().opacity, 100);
    }

    #[test]
    fn swatch_list_preset_order_then_custom_dedup() {
        // 预设五色固定序(TodayWidgetAppearance.kt:17-25), 自定义去重追加保首见序。
        let swatches = swatch_list(&["#AABBCC".to_string(), "#FFF6EC".to_string()]);
        assert_eq!(
            swatches,
            vec![
                "#FFF6EC".to_string(),
                "#E3EDF7".to_string(),
                "#E4EFE4".to_string(),
                "#262A30".to_string(),
                "#141619".to_string(),
                "#AABBCC".to_string(),
            ]
        );
    }
}

#[cfg(test)]
mod preview_data_tests {
    //! 外观区预览数据模型: with_appearance 只换 appearance 字段, 其余(课程/
    //! 课表水合结果)原样透传, 做到拖透明度/换底色时预览立刻用上正在编辑的
    //! 外观, 不需要重新装配 today/two_day/week 这三份(见 route_seam 的
    //! rebuild_edit_preview + preview_dirty 单点)。
    use super::*;
    use crate::widgets::models::{TwoDayData, WeekData, WidgetData};
    use std::collections::HashMap;

    fn sample() -> EditPreviewData {
        EditPreviewData {
            family: crate::widgets::forms::WidgetFamily::Today,
            today: WidgetData::new(
                NaiveDate::from_ymd_opt(2026, 12, 29).unwrap(),
                Vec::new(),
                sleepy_core::time_table::DEFAULT_TIME_JSON.to_string(),
                true,
            ),
            two_day: TwoDayData::new(Vec::new(), false),
            week: WeekData::new(Vec::new(), false),
            resolved_today: NaiveDate::from_ymd_opt(2026, 12, 29).unwrap(),
            now_min: Some(540),
            colors: HashMap::new(),
            neutral: 0xFF8899AA,
        }
    }

    /// 拖透明度/换底色: with_appearance 把新外观原样写进三份模型, 其余字段
    /// (如 today.is_today/是否今天数据)保持装配时的样子不变。
    #[test]
    fn with_appearance_overrides_only_appearance_field() {
        let data = sample();
        let before_today_is_today = data.today.is_today;
        let appearance = TodayWidgetAppearance {
            opacity: 42,
            ..TodayWidgetAppearance::default()
        };
        let (today, two_day, week) = data.with_appearance(&appearance);
        assert_eq!(today.appearance, Some(appearance.clone()));
        assert_eq!(two_day.appearance, Some(appearance.clone()));
        assert_eq!(week.appearance, Some(appearance.clone()));
        assert_eq!(today.is_today, before_today_is_today);

        // 再换一次外观(模拟再拖一下滑杆): 返回值跟着新外观走, 不残留上一次的值。
        let next = TodayWidgetAppearance {
            opacity: 7,
            ..TodayWidgetAppearance::default()
        };
        let (today2, _, _) = data.with_appearance(&next);
        assert_eq!(today2.appearance, Some(next));
    }
}
