//! screens/widgets/edit — 编辑页表单状态/分区序/预览联动契约(widgets-2 单元 3)。
//! 基线(b356e2349)逐条:
//! - WidgetEditScreen.kt:34-45 分区序(预览承载分区恒在所有交互控件之前,
//!   WideGrid 与 Appearance 互斥; Schedule/Alias 恒在; Compact 与 Scroll 条件);
//! - WidgetEditViewModel.kt:63-88 reload 组装(counts 失败→0, displayBinding,
//!   迁移语义 scroll/compact); :97-102 receiver 解析(provider 优先 configure 兜底);
//!   :108-156/:158-203 setter 管线(copy 直替 / reload+notify / remove|put+reload+notify);
//!   :114-128 addCustomColor(normalize 失败早退, opacity==0→85);
//!   :130-146 removeCustomColor(当前底色命中才清底色并落库);
//! - WidgetEditAppearanceSection.kt:112-124/:236-259 滑杆 roundToInt+coerce+去重写;
//!   :117-119 幽灵基线进页采样一次; :194-197 removable; :315-336 色板并集与点击;
//!   :344-376 开关仅标准预览族; :378-387 重置;
//! - WidgetEditScheduleSection.kt:38-52 / AliasSection.kt:38-50 / CompactWindowSection.kt:40-52
//!   选项行序与选中判定; ScrollSection.kt:36/:48-51/:61-66 开启确认弹窗/关闭直写;
//! - WidgetEditWideGridSection.kt:93-151 状态文案/无帧分支/单帧/比例/侧位行仅 HORIZONTAL;
//! - TodayWidgetAppearance.kt:73-127 存储门面(四键/规整/钳制/custom_bg_colors);
//! - WidgetAppearancePreview.kt:22-40 样本课(负 id 不入库); :79-89 loadToday 决策;
//!   :91-113 loadTwoDay 决策(最近有课日双日窗); :42-77 loadOtherBitmap 尺寸路由。
//!   基线测试对位: WidgetEditCoreTest 6(widgets-1 已锁) / WidgetEditPreviewOrderTest 1 /
//!   WidgetGalleryEmpiricalTest 之外的编辑页 UI 决策折算 / WidgetAppearancePreviewTest
//!   前 5 例+第 10 例(6-9 例导航 toggle 属实例数据管线, 记档归渲染/实例批) /
//!   WeekGridWideShapeScreenTest 1 / WeekGridWideEmpiricalStressTest 1 /
//!   WeekGridWidePreviewTest 7 例中决策可折算部分。
//!   widgets-1 去重: display_binding/filter_available_tables/configure/scroll/compact/
//!   binding raw 核心、wide_settings_read/write/remove、resolve_wide_preview_status、
//!   normalize_hex/add_custom_color/remove_custom_color、find_nearest_busy_days、
//!   week_grid_minimum_today_data 全部只消费。

use std::collections::{BTreeMap, HashMap};

use chrono::{Datelike, NaiveDate};
use sleepy_app::screens::widgets::edit::{
    add_custom_color_effects, appearance_store, build_alias_options, build_compact_options,
    build_edit_sections, build_edit_state, build_schedule_options, build_scroll_toggle_decision,
    default_swatch_click, marker_capsule_visible, opacity_ghost_baseline, opacity_slider_change,
    opacity_slider_finish, other_preview_route, removable_hex, remove_custom_color_effects,
    reset_appearance, resolve_receiver_simple_name, sample_courses, scroll_confirm,
    set_appearance_effects, set_binding_effects, set_compact_effects, set_scroll_effects,
    set_use_alias_effects, set_wide_label_side_effects, swatch_click, swatch_list,
    today_preview_plan, two_day_preview_plan, wide_preview_decision, EditReloadInputs, EditSection,
    OtherPreviewRoute, ScrollConfirmDecision, ScrollToggleDecision, TodayPreviewPlan,
    TwoDayPreviewPlan,
};
use sleepy_app::widgets::appearance::{TodayWidgetAppearance, PRESET_BACKGROUND_HEXES};
use sleepy_app::widgets::forms::{
    all_widget_variants, edit_wide_grid_applies_to, WidgetVariantInfo,
};
use sleepy_app::widgets::geometry::{
    WeekGridWideLabelSide, WeekGridWideMode, WeekGridWideSettings,
};
use sleepy_app::widgets::models::{DayData, WeekDisplayStatus};
use sleepy_app::widgets::preview::WidePreviewStatus;
use sleepy_app::widgets::today_nav::PrefValue;
use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs};

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap()
}

fn variant(name: &str) -> WidgetVariantInfo {
    *all_widget_variants()
        .iter()
        .find(|v| v.receiver_name == name)
        .unwrap()
}

fn default_inputs() -> EditReloadInputs {
    EditReloadInputs {
        widget_id: 96,
        tables: vec![(1, "本人课表".into()), (2, "空表".into())],
        course_counts: HashMap::from([(1, 3), (2, 0)]),
        raw_binding: None,
        prefs: AppPrefs::new(JsonFilePrefs::in_memory()),
        scroll_raw: HashMap::new(),
        compact_raw: HashMap::new(),
        wide_raw: HashMap::new(),
        appearance_raw: BTreeMap::new(),
        receiver_class_name: Some("com.lingion.sleepy.widget.TodayWidgetReceiver".into()),
        configure_class_name: None,
    }
}

// ---- reload 组装(WidgetEditViewModel.kt:63-88) ----

#[test]
fn reload_filters_empty_tables_and_translates_sentinel_binding() {
    let mut inputs = default_inputs();
    inputs.raw_binding = Some(0); // 首添哨兵
    let state = build_edit_state(&inputs);
    assert_eq!(
        state.available_tables,
        vec![(1, "本人课表".to_string())],
        "空表被滤(:72)"
    );
    assert_eq!(state.current_binding, None, "哨兵译回跟随默认(:77)");
    assert!(!state.use_alias);
    assert!(!state.scroll_enabled, "未显式设置 → 旧全局 false");
    assert!(state.compact_today_first, "未显式设置 → 旧全局 true");
    assert_eq!(
        state.receiver_simple_name.as_deref(),
        Some("TodayWidgetReceiver")
    );
    assert_eq!(state.appearance, TodayWidgetAppearance::default());
    assert!(state.custom_background_colors.is_empty());
}

#[test]
fn reload_counts_lookup_failure_defaults_to_zero_and_hides_table() {
    let mut inputs = default_inputs();
    inputs.course_counts.remove(&1); // runCatching 失败 → getOrDefault(0)(:70)
    let state = build_edit_state(&inputs);
    assert!(state.available_tables.is_empty(), "计数缺失按 0 → 全部隐藏");
}

#[test]
fn reload_explicit_binding_and_per_widget_migration_semantics() {
    let mut inputs = default_inputs();
    inputs.raw_binding = Some(1);
    inputs.prefs.set_widget_use_alias(true);
    // 旧全局滚动键只读不设(core 已删 setter): 经 store_mut 直写旧键模拟历史遗留值。
    use sleepy_core::prefs::store::PrefsStore;
    inputs
        .prefs
        .store_mut()
        .put_bool(sleepy_core::prefs::keys::KEY_WIDGET_SCROLL_ENABLED, true); // 旧全局开
    inputs.prefs.set_compact_window_today_first(false); // 旧全局关
    let state = build_edit_state(&inputs);
    assert_eq!(state.current_binding, Some(1));
    assert!(state.use_alias);
    assert!(state.scroll_enabled, "未显式设置继承旧全局(:81)");
    assert!(!state.compact_today_first);
    // 显式设置后与旧全局脱钩。
    sleepy_app::widgets::cores::scroll::write(&mut inputs.scroll_raw, 96, false);
    sleepy_app::widgets::cores::compact_window::write(&mut inputs.compact_raw, 96, true);
    let state = build_edit_state(&inputs);
    assert!(!state.scroll_enabled);
    assert!(state.compact_today_first);
}

#[test]
fn receiver_resolution_prefers_provider_then_configure_then_null() {
    // :97-102 provider 优先; configure 兜底; 双缺 → None; substringAfterLast('.')。
    assert_eq!(
        resolve_receiver_simple_name(
            Some("com.lingion.sleepy.widget.WeekListSmallWidgetReceiver"),
            Some("X.Configure")
        ),
        Some("WeekListSmallWidgetReceiver".to_string())
    );
    assert_eq!(
        resolve_receiver_simple_name(None, Some("com.lingion.sleepy.widget.TodayWidgetReceiver")),
        Some("TodayWidgetReceiver".to_string())
    );
    assert_eq!(resolve_receiver_simple_name(None, None), None);
    assert_eq!(
        resolve_receiver_simple_name(Some("NoDots"), None),
        Some("NoDots".to_string())
    );
}

// ---- 分区序(WidgetEditScreen.kt:34-45, 顺序锁完整 Vec) ----

#[test]
fn section_order_wide_grid_receiver_preview_first() {
    let sections = build_edit_sections(Some("WeekGridHorizontalWidgetProvider"));
    assert_eq!(
        sections,
        vec![
            EditSection::WideGrid,
            EditSection::Appearance,
            EditSection::Schedule,
            EditSection::Alias
        ],
        "宽网格: 预览在 WideGrid; Compact 不属; Scroll 因 WeekGrid 隐藏"
    );
}

#[test]
fn wide_grid_applies_to_four_counterexamples_null_wide_base_grid_and_grid_small() {
    // WeekGridWideShapeScreenTest 案例 3(:87 sectionOnlyAppliesToTheTwoNewComponents)
    // 四反例专门断言: null / Wide 抽象基类 / WeekGrid / WeekGridSmall 全不适用,
    // 仅两新组件(竖直/横向)适用。
    assert!(!edit_wide_grid_applies_to(None), "null 不适用");
    assert!(
        !edit_wide_grid_applies_to(Some("WeekGridWideWidgetProvider")),
        "Wide 抽象基类不在注册表"
    );
    assert!(
        !edit_wide_grid_applies_to(Some("WeekGridWidgetProvider")),
        "WeekGrid 不适用"
    );
    assert!(
        !edit_wide_grid_applies_to(Some("WeekGridSmallWidgetProvider")),
        "WeekGridSmall 不适用"
    );
    assert!(edit_wide_grid_applies_to(Some(
        "WeekGridVerticalWidgetProvider"
    )));
    assert!(edit_wide_grid_applies_to(Some(
        "WeekGridHorizontalWidgetProvider"
    )));
    // 分区序同口径: 四反例均无 WideGrid 分区。
    for receiver in [
        None,
        Some("WeekGridWideWidgetProvider"),
        Some("WeekGridWidgetProvider"),
        Some("WeekGridSmallWidgetProvider"),
    ] {
        assert!(
            !build_edit_sections(receiver).contains(&EditSection::WideGrid),
            "{receiver:?} 不得出现 WideGrid 分区"
        );
    }
}

#[test]
fn section_order_today_family_appearance_carries_preview() {
    let sections = build_edit_sections(Some("TodayWidgetReceiver"));
    assert_eq!(
        sections,
        vec![
            EditSection::Appearance,
            EditSection::Schedule,
            EditSection::Alias,
            EditSection::Scroll
        ],
        "今日族: Appearance 承预览; 无 Compact"
    );
}

#[test]
fn section_order_small_list_receiver_has_compact_and_no_scroll_for_grid() {
    assert_eq!(
        build_edit_sections(Some("WeekListSmallWidgetReceiver")),
        vec![
            EditSection::Appearance,
            EditSection::Schedule,
            EditSection::Alias,
            EditSection::Compact,
            EditSection::Scroll
        ]
    );
    assert_eq!(
        build_edit_sections(Some("WeekViewSmallWidgetReceiver")),
        vec![
            EditSection::Appearance,
            EditSection::Schedule,
            EditSection::Alias,
            EditSection::Compact,
            EditSection::Scroll
        ]
    );
    // WeekGridSmall: 含 WeekGrid → 无 Scroll; 非 compact 门控 → 无 Compact。
    assert_eq!(
        build_edit_sections(Some("WeekGridSmallWidgetProvider")),
        vec![
            EditSection::Appearance,
            EditSection::Schedule,
            EditSection::Alias
        ]
    );
}

#[test]
fn section_order_unknown_receiver_hides_family_sections_but_keeps_scroll() {
    // :39-44 未知(null): WideGrid/Appearance/Compact 隐藏; Scroll 因 !=true 显示。
    assert_eq!(
        build_edit_sections(None),
        vec![
            EditSection::Schedule,
            EditSection::Alias,
            EditSection::Scroll
        ]
    );
    assert_eq!(
        build_edit_sections(Some("MysteryWidgetReceiver")),
        vec![
            EditSection::Schedule,
            EditSection::Alias,
            EditSection::Scroll
        ]
    );
}

#[test]
fn preview_section_always_precedes_every_interactive_section() {
    // WidgetEditPreviewOrderTest 位置不变量: 谁承载预览谁先上, 恒在 Schedule 之前。
    for info in all_widget_variants() {
        let sections = build_edit_sections(Some(info.receiver_name));
        let schedule_at = sections
            .iter()
            .position(|s| *s == EditSection::Schedule)
            .unwrap();
        let preview_at = sections
            .iter()
            .position(|s| matches!(s, EditSection::WideGrid | EditSection::Appearance));
        if let Some(p) = preview_at {
            assert!(
                p < schedule_at,
                "{} 预览必须先于交互控件",
                info.receiver_name
            );
            assert_eq!(p, 0, "{} 预览分区恒为第一分区", info.receiver_name);
        }
        // WideGrid 与 Appearance 互斥承载预览。
        let wide = sections.contains(&EditSection::WideGrid);
        if wide {
            assert!(
                sections.contains(&EditSection::Appearance),
                "Appearance 分区仍在但预览归 WideGrid"
            );
        }
    }
}

// ---- 课表/别名/紧凑窗选项行(顺序锁) ----

#[test]
fn schedule_options_default_row_first_then_tables_in_input_order() {
    let state = build_edit_state(&default_inputs());
    let rows = build_schedule_options(&state);
    let labels: Vec<(Option<i64>, bool)> = rows.iter().map(|r| (r.table_id, r.selected)).collect();
    assert_eq!(
        labels,
        vec![(None, true), (Some(1), false)],
        "默认行恒首(:38-44), 无绑定选中默认"
    );
    let mut bound = state.clone();
    bound.current_binding = Some(1);
    let rows = build_schedule_options(&bound);
    assert_eq!(
        rows.iter()
            .map(|r| (r.table_id, r.selected))
            .collect::<Vec<_>>(),
        vec![(None, false), (Some(1), true)]
    );
}

#[test]
fn alias_options_original_first_and_selection_follows_global_flag() {
    let rows = build_alias_options(false);
    assert_eq!(
        rows.iter()
            .map(|r| (r.label_res, r.selected, r.value))
            .collect::<Vec<_>>(),
        vec![
            ("settings_name_original", true, false),
            ("settings_name_alias", false, true)
        ]
    );
    let rows = build_alias_options(true);
    assert_eq!(
        rows.iter().map(|r| r.selected).collect::<Vec<_>>(),
        vec![false, true]
    );
}

#[test]
fn compact_options_today_first_then_second() {
    let rows = build_compact_options(true);
    assert_eq!(
        rows.iter()
            .map(|r| (r.label_res, r.selected, r.value))
            .collect::<Vec<_>>(),
        vec![
            ("widget_edit_compact_today_first", true, true),
            ("widget_edit_compact_today_second", false, false),
        ]
    );
    let rows = build_compact_options(false);
    assert_eq!(
        rows.iter().map(|r| r.selected).collect::<Vec<_>>(),
        vec![false, true]
    );
}

// ---- 滚动开关确认流(WidgetEditScrollSection.kt) ----

#[test]
fn scroll_toggle_on_opens_confirm_off_writes_directly() {
    assert_eq!(
        build_scroll_toggle_decision(true),
        ScrollToggleDecision::ShowConfirm,
        ":49 开启先确认"
    );
    assert_eq!(
        build_scroll_toggle_decision(false),
        ScrollToggleDecision::Write(false),
        ":50 关闭直写"
    );
}

#[test]
fn scroll_confirm_writes_true_and_dismiss_writes_nothing() {
    assert_eq!(
        scroll_confirm(true),
        ScrollConfirmDecision::Write(true),
        ":61-63 确认才写"
    );
    assert_eq!(
        scroll_confirm(false),
        ScrollConfirmDecision::NoWrite,
        ":66 取消回弹不写入"
    );
}

// ---- 透明度滑杆(WidgetEditAppearanceSection.kt:236-259) ----

#[test]
fn opacity_slider_rounds_clamps_and_dedupes_writes() {
    let appearance = TodayWidgetAppearance {
        opacity: 80,
        ..Default::default()
    };
    // 拖动到 42.4 → round 42, 与当前 80 不同 → 写。
    let (shown, write) = opacity_slider_change(&appearance, 42.4);
    assert_eq!(shown, 42);
    assert_eq!(write.map(|a| a.opacity), Some(42));
    // round 后与当前相同 → 不写(:240)。
    let (shown, write) = opacity_slider_change(&appearance, 80.2);
    assert_eq!(shown, 80);
    assert_eq!(write, None);
    // 越界钳制。
    let (shown, write) = opacity_slider_change(&appearance, 130.0);
    assert_eq!(shown, 100);
    assert_eq!(write.map(|a| a.opacity), Some(100));
    let (shown, _) = opacity_slider_change(&appearance, -20.0);
    assert_eq!(shown, 0);
}

#[test]
fn opacity_finish_commits_local_value_with_dedupe() {
    let appearance = TodayWidgetAppearance {
        opacity: 80,
        ..Default::default()
    };
    assert_eq!(
        opacity_slider_finish(&appearance, 55).map(|a| a.opacity),
        Some(55)
    );
    assert_eq!(opacity_slider_finish(&appearance, 80), None);
    assert_eq!(
        opacity_slider_finish(&appearance, 250).map(|a| a.opacity),
        Some(100)
    );
}

#[test]
fn ghost_baseline_sampled_once_from_store_not_live_setter() {
    // :117-119 幽灵基线锚进页时刻, 拖动落库不改变基线。
    let mut raw = BTreeMap::new();
    appearance_store::write(
        &mut raw,
        96,
        &TodayWidgetAppearance {
            opacity: 60,
            ..Default::default()
        },
    );
    let baseline = opacity_ghost_baseline(&raw, 96);
    assert_eq!(baseline, 60);
    appearance_store::write(
        &mut raw,
        96,
        &TodayWidgetAppearance {
            opacity: 20,
            ..Default::default()
        },
    );
    assert_eq!(baseline, 60, "基线独立采样一次, 不随落库跑");
}

// ---- 色板(WidgetEditAppearanceSection.kt:194-197/:315-336) ----

#[test]
fn swatch_list_is_presets_plus_custom_distinct_in_order() {
    let custom = vec![
        "#ABCDEF".to_string(),
        PRESET_BACKGROUND_HEXES[0].to_string(),
        "#123456".to_string(),
    ];
    let list = swatch_list(&custom);
    let mut expect: Vec<String> = PRESET_BACKGROUND_HEXES
        .iter()
        .map(|s| s.to_string())
        .collect();
    expect.push("#ABCDEF".to_string());
    expect.push("#123456".to_string());
    assert_eq!(
        list, expect,
        "预设在前, 自定义追加, 重复去除(:316 distinct)"
    );
}

#[test]
fn swatch_click_with_zero_opacity_lifts_to_85() {
    let appearance = TodayWidgetAppearance {
        opacity: 0,
        ..Default::default()
    };
    let next = swatch_click(&appearance, "#E3EDF7");
    assert_eq!(next.opacity, 85, ":326 opacity==0 → 85");
    assert_eq!(next.background_color_hex.as_deref(), Some("#E3EDF7"));
    let appearance = TodayWidgetAppearance {
        opacity: 40,
        ..Default::default()
    };
    let next = swatch_click(&appearance, "#E3EDF7");
    assert_eq!(next.opacity, 40, "非零透明度保持");
}

#[test]
fn default_swatch_click_clears_background_only() {
    let appearance = TodayWidgetAppearance {
        opacity: 40,
        background_color_hex: Some("#E3EDF7".into()),
        course_color_marker: true,
        show_remaining_course_capsule: false,
    };
    let next = default_swatch_click(&appearance);
    assert_eq!(next.background_color_hex, None);
    assert_eq!(next.opacity, 40, ":311 只清底色不动透明度");
    assert!(next.course_color_marker);
    assert!(!next.show_remaining_course_capsule);
}

#[test]
fn removable_hex_only_when_selected_bg_is_custom_case_insensitive() {
    let custom = vec!["#ABCDEF".to_string()];
    let appearance = TodayWidgetAppearance {
        background_color_hex: Some("#abcdef".into()),
        ..Default::default()
    };
    assert_eq!(
        removable_hex(&appearance, &custom).as_deref(),
        Some("#ABCDEF"),
        "规整后命中自定义才可删(:195-197)"
    );
    let preset = TodayWidgetAppearance {
        background_color_hex: Some(PRESET_BACKGROUND_HEXES[0].into()),
        ..Default::default()
    };
    assert_eq!(removable_hex(&preset, &custom), None, "预设色不可删");
    let none = TodayWidgetAppearance::default();
    assert_eq!(removable_hex(&none, &custom), None);
}

#[test]
fn reset_appearance_restores_defaults() {
    let next = reset_appearance();
    assert_eq!(
        next,
        TodayWidgetAppearance::default(),
        ":382 TodayWidgetAppearance()"
    );
    assert_eq!(next.opacity, 100);
}

#[test]
fn marker_and_capsule_toggles_only_visible_for_standard_preview_families() {
    // :103/:344 standardPreview = Today* || TwoDay*。
    for name in [
        "TodayWidgetReceiver",
        "TodaySmallWidgetReceiver",
        "TodayWideWidgetReceiver",
        "TwoDayWidgetReceiver",
        "TwoDaySmallWidgetReceiver",
        "TwoDayWideWidgetReceiver",
    ] {
        assert!(marker_capsule_visible(Some(name)), "{name}");
    }
    for name in [
        "WeekListWidgetReceiver",
        "WeekViewSmallWidgetReceiver",
        "WeekGridWidgetProvider",
        "WeekGridVerticalWidgetProvider",
    ] {
        assert!(!marker_capsule_visible(Some(name)), "{name}");
    }
    assert!(!marker_capsule_visible(None));
}

// ---- 外观存储门面(TodayWidgetAppearance.kt:73-127) ----

#[test]
fn appearance_store_roundtrip_clamps_and_normalizes() {
    let mut raw = BTreeMap::new();
    let appearance = TodayWidgetAppearance {
        opacity: 250,
        course_color_marker: true,
        show_remaining_course_capsule: false,
        background_color_hex: Some(" #aabbcc ".into()),
    };
    appearance_store::write(&mut raw, 7, &appearance);
    let read = appearance_store::read(&raw, 7);
    assert_eq!(read.opacity, 100, ":91 写入钳 0..100");
    assert!(read.course_color_marker);
    assert!(!read.show_remaining_course_capsule);
    assert_eq!(
        read.background_color_hex.as_deref(),
        Some("#AABBCC"),
        ":94-96 规整落盘"
    );
    // 无效底色 → remove 键(:95)。
    let bad = TodayWidgetAppearance {
        background_color_hex: Some("not-a-color".into()),
        ..Default::default()
    };
    appearance_store::write(&mut raw, 7, &bad);
    assert_eq!(appearance_store::read(&raw, 7).background_color_hex, None);
    assert!(!raw.contains_key("bg_color_7"));
}

#[test]
fn appearance_store_defaults_for_absent_instance() {
    let raw = BTreeMap::new();
    let read = appearance_store::read(&raw, 42);
    assert_eq!(
        read,
        TodayWidgetAppearance::default(),
        ":82-85 缺省 100/false/true/null"
    );
}

#[test]
fn appearance_store_type_filtered_read_ignores_foreign_value_types() {
    // SharedPreferences.getInt/getBoolean/getString 类型不符 → 默认值。
    let mut raw: BTreeMap<String, PrefValue> = BTreeMap::new();
    raw.insert("42".into(), PrefValue::String("not-int".into()));
    raw.insert("course_marker_42".into(), PrefValue::Int(1));
    raw.insert("bg_color_42".into(), PrefValue::Bool(true));
    let read = appearance_store::read(&raw, 42);
    assert_eq!(read, TodayWidgetAppearance::default());
}

#[test]
fn appearance_store_remove_clears_all_four_instance_keys() {
    let mut raw = BTreeMap::new();
    appearance_store::write(
        &mut raw,
        7,
        &TodayWidgetAppearance {
            background_color_hex: Some("#123456".into()),
            ..Default::default()
        },
    );
    appearance_store::write(&mut raw, 8, &TodayWidgetAppearance::default());
    appearance_store::remove(&mut raw, 7);
    for key in ["7", "course_marker_7", "remaining_capsule_7", "bg_color_7"] {
        assert!(!raw.contains_key(key), ":100-107 四键全清");
    }
    assert!(raw.contains_key("8"), "他实例不受影响");
}

#[test]
fn custom_colors_store_roundtrip_through_serialization() {
    let mut raw = BTreeMap::new();
    let updated = appearance_store::add_custom_color(&mut raw, "#abcdef");
    assert_eq!(updated, vec!["#ABCDEF".to_string()]);
    assert_eq!(
        appearance_store::read_custom_colors(&raw),
        vec!["#ABCDEF".to_string()]
    );
    let updated = appearance_store::remove_custom_color(&mut raw, "#ABCDEF");
    assert!(updated.is_empty());
    assert!(appearance_store::read_custom_colors(&raw).is_empty());
}

// ---- 宽网格预览内容(WidgetEditWideGridSection.kt:93-151) ----

#[test]
fn wide_preview_status_messages_match_baseline_resources() {
    let expect = [
        (WidePreviewStatus::Loading, Some("loading")),
        (WidePreviewStatus::Stale, Some("loading")),
        (WidePreviewStatus::NoTable, Some("widget_create_schedule")),
        (WidePreviewStatus::Empty, Some("widget_wide_grid_empty")),
        (
            WidePreviewStatus::Unavailable,
            Some("widget_wide_grid_unavailable"),
        ),
        (
            WidePreviewStatus::Error,
            Some("widget_wide_grid_preview_error"),
        ),
        (WidePreviewStatus::Ready, None),
    ];
    for (status, message) in expect {
        let decision = wide_preview_decision(status, false, WeekGridWideMode::Vertical);
        assert_eq!(decision.message_res, message, "{status:?}");
    }
}

#[test]
fn wide_preview_message_only_shown_without_frames_and_spinner_for_loading_stale() {
    // :101 message 仅无帧时显示; :129-133 无帧时 LOADING/STALE 转圈, 其余文案。
    let with_frame =
        wide_preview_decision(WidePreviewStatus::Empty, true, WeekGridWideMode::Vertical);
    assert!(!with_frame.show_message, "有帧不显示状态文案");
    let loading = wide_preview_decision(
        WidePreviewStatus::Loading,
        false,
        WeekGridWideMode::Vertical,
    );
    assert!(loading.show_message);
    assert!(loading.show_spinner);
    let stale = wide_preview_decision(WidePreviewStatus::Stale, false, WeekGridWideMode::Vertical);
    assert!(stale.show_spinner);
    let no_table = wide_preview_decision(
        WidePreviewStatus::NoTable,
        false,
        WeekGridWideMode::Vertical,
    );
    assert!(!no_table.show_spinner);
    assert_eq!(no_table.no_frame_message_res, "widget_create_schedule");
    // 无帧且无 message(READY 无帧) → 兜底 error 文案(:132)。
    let ready_no_frame =
        wide_preview_decision(WidePreviewStatus::Ready, false, WeekGridWideMode::Vertical);
    assert_eq!(
        ready_no_frame.no_frame_message_res,
        "widget_wide_grid_preview_error"
    );
}

#[test]
fn wide_preview_side_rows_only_for_horizontal_in_enum_order() {
    let h = wide_preview_decision(WidePreviewStatus::Ready, true, WeekGridWideMode::Horizontal);
    assert_eq!(
        h.side_options,
        vec![WeekGridWideLabelSide::Left, WeekGridWideLabelSide::Right],
        ":138-150 entries 序"
    );
    let v = wide_preview_decision(WidePreviewStatus::Ready, true, WeekGridWideMode::Vertical);
    assert!(v.side_options.is_empty(), "VERTICAL 无侧位行");
    assert_eq!(h.preview_aspect, 300.0 / 160.0, ":123 固定 300/160");
}

#[test]
fn wide_preview_keeps_fixed_layout_for_every_status_no_shape_selector() {
    // WeekGridWideEmpiricalStressTest: 全状态保留固定布局, 永不出现形态选择器。
    for status in [
        WidePreviewStatus::Loading,
        WidePreviewStatus::Ready,
        WidePreviewStatus::Empty,
        WidePreviewStatus::NoTable,
        WidePreviewStatus::Unavailable,
        WidePreviewStatus::Stale,
        WidePreviewStatus::Error,
    ] {
        let decision = wide_preview_decision(
            status,
            status == WidePreviewStatus::Ready,
            WeekGridWideMode::Vertical,
        );
        assert!(decision.fixed_layout, "{status:?} 固定布局恒在");
        assert!(!decision.shape_selector, "永不提供 ORIGINAL/其他形态选择");
    }
}

// ---- setter 管线(WidgetEditViewModel.kt) ----

#[test]
fn set_binding_null_removes_and_positive_puts_then_reload_notify() {
    let effects = set_binding_effects(96, None);
    assert!(!effects.put, ":197 null → remove");
    assert_eq!(effects.widget_id, 96);
    assert!(effects.reload);
    assert!(effects.notify_data_changed);
    let effects = set_binding_effects(96, Some(5));
    assert!(effects.put);
    assert_eq!(effects.table_id, Some(5));
}

#[test]
fn alias_scroll_compact_setters_write_then_reload_and_notify() {
    // :158-188 三者同管线: 写 store/prefs → reload → notifyDataChanged。
    let a = set_use_alias_effects(true);
    assert!(a.write_global_pref);
    assert!(a.reload);
    assert!(a.notify_data_changed);
    let s = set_scroll_effects(96, true);
    assert_eq!(s.widget_id, 96);
    assert!(s.write_per_widget);
    assert!(s.reload);
    assert!(s.notify_data_changed);
    let c = set_compact_effects(96, false);
    assert!(c.write_per_widget);
    assert!(c.reload);
    assert!(c.notify_data_changed);
}

#[test]
fn set_appearance_copies_state_directly_without_reload() {
    // :108-112 setAppearance: 写 store + copy 直替, 不 reload。
    let effects = set_appearance_effects();
    assert!(!effects.reload, "copy 直替不重读");
    assert!(effects.notify_data_changed);
}

#[test]
fn add_custom_color_invalid_hex_is_early_return_noop() {
    let state = build_edit_state(&default_inputs());
    assert_eq!(
        add_custom_color_effects(&state, "junk"),
        None,
        ":115 normalize 失败早退"
    );
}

#[test]
fn add_custom_color_updates_list_and_lifts_zero_opacity() {
    let mut state = build_edit_state(&default_inputs());
    state.appearance.opacity = 0;
    let effects = add_custom_color_effects(&state, "#abcdef").unwrap();
    assert_eq!(effects.custom_colors, vec!["#ABCDEF".to_string()]);
    assert_eq!(
        effects.appearance.background_color_hex.as_deref(),
        Some("#ABCDEF")
    );
    assert_eq!(effects.appearance.opacity, 85, ":120 opacity==0 → 85");
    assert!(effects.notify_data_changed);
    // 非零保持。
    state.appearance.opacity = 40;
    let effects = add_custom_color_effects(&state, "#123456").unwrap();
    assert_eq!(effects.appearance.opacity, 40);
}

#[test]
fn remove_custom_color_clears_selected_bg_only_on_case_insensitive_match() {
    let mut state = build_edit_state(&default_inputs());
    state.custom_background_colors = vec!["#ABCDEF".to_string()];
    state.appearance.background_color_hex = Some("#abcdef".into());
    let effects = remove_custom_color_effects(&state, "#ABCDEF").unwrap();
    assert!(effects.custom_colors.is_empty());
    assert_eq!(
        effects.appearance.background_color_hex, None,
        ":134-137 命中清底色"
    );
    assert!(effects.appearance_write, "清底色须落库(:136)");
    assert!(effects.notify_data_changed);
    // 未命中 → 外观不动不落库。
    state.appearance.background_color_hex = Some("#123456".into());
    state.custom_background_colors = vec!["#ABCDEF".to_string()];
    let effects = remove_custom_color_effects(&state, "#ABCDEF").unwrap();
    assert_eq!(
        effects.appearance.background_color_hex.as_deref(),
        Some("#123456")
    );
    assert!(!effects.appearance_write);
    // 无效 hex 早退。
    assert_eq!(remove_custom_color_effects(&state, "junk"), None);
}

#[test]
fn wide_label_side_setter_reads_current_settings_and_writes_copy() {
    // :148-156 read → copy(labelSide) → write + copy 直替 + notify。
    let mut raw = HashMap::new();
    sleepy_app::widgets::wide_layout::wide_settings_write(
        &mut raw,
        96,
        WeekGridWideSettings {
            mode: WeekGridWideMode::Horizontal,
            label_side: WeekGridWideLabelSide::Left,
        },
    );
    let effects = set_wide_label_side_effects(
        &raw,
        96,
        Some("WeekGridHorizontalWidgetProvider"),
        WeekGridWideLabelSide::Right,
    );
    assert_eq!(
        effects.settings.mode,
        WeekGridWideMode::Horizontal,
        "mode 由 receiver 固定不被改"
    );
    assert_eq!(effects.settings.label_side, WeekGridWideLabelSide::Right);
    assert!(effects.notify_data_changed);
    assert!(!effects.reload);
}

// ---- 预览样本与数据决策(WidgetAppearancePreview.kt) ----

#[test]
fn sample_courses_are_two_negative_id_courses_on_today_weekday() {
    let today = d(2026, 12, 10); // 周四
    let samples = sample_courses(today);
    assert_eq!(samples.len(), 2);
    assert!(samples.iter().all(|c| c.id < 0), "样本负 id 永不入库(:77)");
    assert_eq!(samples[0].course_name, "高等数学");
    assert_eq!(samples[0].room, "主楼 201");
    assert_eq!(samples[0].group_id, "preview-1");
    assert_eq!(samples[0].table_id, -1);
    assert_eq!(samples[0].start_node, 1);
    assert_eq!(samples[0].step, 2);
    assert_eq!((samples[0].start_week, samples[0].end_week), (1, 16));
    assert_eq!(samples[0].color, "#FF6750A4");
    assert_eq!(samples[1].course_name, "大学英语");
    assert_eq!(samples[1].room, "外语楼 305");
    assert_eq!(samples[1].start_node, 3);
    assert_eq!(samples[1].color, "#FF3D8BCD");
    assert!(samples
        .iter()
        .all(|c| c.day == today.weekday().number_from_monday() as i32));
}

#[test]
fn today_preview_uses_real_courses_when_today_non_empty() {
    let today = d(2026, 12, 10);
    // (today, has_source, today_has_courses, target_date, target_has_courses, loaded_data_non_empty)
    let plan = today_preview_plan(today, true, true, d(2026, 12, 12), false, true);
    assert_eq!(
        plan,
        TodayPreviewPlan::RealData(today),
        ":83 今日有课用今日"
    );
}

#[test]
fn today_preview_falls_to_nearest_busy_target_when_today_empty() {
    let today = d(2026, 12, 10);
    let target = d(2026, 12, 12);
    let plan = today_preview_plan(today, true, false, target, true, true);
    assert_eq!(
        plan,
        TodayPreviewPlan::RealData(target),
        ":84 target 有课用 target"
    );
    // target 也无课 → 回今日(:84 takeIf ?: today)。
    let plan = today_preview_plan(today, true, false, target, false, true);
    assert_eq!(plan, TodayPreviewPlan::RealData(today));
}

#[test]
fn today_preview_no_source_or_empty_data_shows_samples() {
    let today = d(2026, 12, 10);
    assert_eq!(
        today_preview_plan(today, false, false, today, false, false),
        TodayPreviewPlan::Sample,
        ":82 source null → 样本"
    );
    assert_eq!(
        today_preview_plan(today, true, true, today, false, false),
        TodayPreviewPlan::SampleKeepTheme,
        ":86-88 数据空 → 样本但保留 isDark/themeKey"
    );
}

#[test]
fn two_day_preview_real_days_win_over_nearest_busy() {
    let today = d(2026, 12, 10);
    let plan = two_day_preview_plan(today, true, false, None, vec![], true);
    assert_eq!(
        plan,
        TwoDayPreviewPlan::RealData,
        ":95 任一天有课直接用真数据"
    );
}

#[test]
fn two_day_preview_nearest_busy_uses_two_dates_or_target_pair_fallback() {
    let today = d(2026, 12, 10);
    let target = d(2026, 12, 12);
    // nearest 满 2 → take(2)(:103)。
    let nearest = vec![d(2026, 12, 12), d(2026, 12, 19), d(2026, 12, 26)];
    let plan = two_day_preview_plan(today, false, true, Some(target), nearest, true);
    assert_eq!(
        plan,
        TwoDayPreviewPlan::NearestBusy(vec![d(2026, 12, 12), d(2026, 12, 19)])
    );
    // nearest 不足 2 → [target, target+1]。
    let plan = two_day_preview_plan(
        today,
        false,
        true,
        Some(target),
        vec![d(2026, 12, 12)],
        true,
    );
    assert_eq!(
        plan,
        TwoDayPreviewPlan::NearestBusy(vec![target, target + chrono::Duration::days(1)])
    );
    // target 无课 → 掉样本(:104 coursesOn(target) 空)。
    let plan = two_day_preview_plan(
        today,
        false,
        true,
        Some(target),
        vec![d(2026, 12, 12), d(2026, 12, 19)],
        false,
    );
    assert_eq!(plan, TwoDayPreviewPlan::Sample);
}

#[test]
fn two_day_preview_sample_shape_today_plus_tomorrow_empty_second_day() {
    let today = d(2026, 12, 10);
    let plan = two_day_preview_plan(today, false, false, None, vec![], false);
    assert_eq!(
        plan,
        TwoDayPreviewPlan::Sample,
        ":108-112 样本 = 今日+明日(明日空课)"
    );
}

#[test]
fn other_preview_route_matches_receiver_prefixes_and_sizes() {
    // :46-76 前缀路由与尺寸。
    assert_eq!(
        other_preview_route("WeekGridVerticalWidgetProvider"),
        OtherPreviewRoute::WideGrid {
            width_dp: 280.0,
            height_dp: 160.0
        }
    );
    assert_eq!(
        other_preview_route("WeekGridHorizontalWidgetProvider"),
        OtherPreviewRoute::WideGrid {
            width_dp: 280.0,
            height_dp: 160.0
        }
    );
    assert_eq!(
        other_preview_route("WeekListSmallWidgetReceiver"),
        OtherPreviewRoute::WeekList {
            width_dp: 140.0,
            height_dp: 160.0,
            small: true
        }
    );
    assert_eq!(
        other_preview_route("WeekListWideWidgetReceiver"),
        OtherPreviewRoute::WeekList {
            width_dp: 280.0,
            height_dp: 160.0,
            small: false
        },
        "Wide 不算 small(:61 只认 Small 前缀)"
    );
    assert_eq!(
        other_preview_route("WeekViewSmallWidgetReceiver"),
        OtherPreviewRoute::WeekView {
            width_dp: 140.0,
            height_dp: 160.0,
            small: true
        }
    );
    assert_eq!(
        other_preview_route("WeekViewWidgetReceiver"),
        OtherPreviewRoute::WeekView {
            width_dp: 280.0,
            height_dp: 160.0,
            small: false
        }
    );
    assert_eq!(
        other_preview_route("WeekGridSmallWidgetProvider"),
        OtherPreviewRoute::GridSmallToday {
            width_dp: 160.0,
            height_dp: 160.0
        },
        ":70-73 最小档走今日脸 160x160"
    );
    assert_eq!(
        other_preview_route("WeekGridWidgetProvider"),
        OtherPreviewRoute::GridFull {
            width_dp: 280.0,
            height_dp: 250.0
        }
    );
}

// ---- 与 widgets-1 预览状态机接缝(消费不重译) ----

#[test]
fn wide_preview_status_resolution_consumes_widgets1_single_point() {
    use sleepy_app::widgets::preview::{resolve_wide_preview_status, WidePreviewInput};
    let input = WidePreviewInput {
        mode_known: true,
        receiver_unchanged: true,
        binding_unchanged: true,
        settings_unchanged: true,
        theme_unchanged: true,
        alias_unchanged: true,
        has_source: true,
        all_days_empty: false,
    };
    assert_eq!(
        resolve_wide_preview_status(&input),
        WidePreviewStatus::Ready
    );
    let decision =
        wide_preview_decision(WidePreviewStatus::Ready, true, WeekGridWideMode::Horizontal);
    assert_eq!(decision.message_res, None);
}

#[test]
fn edit_state_wide_settings_default_vertical_left() {
    let state = build_edit_state(&default_inputs());
    assert_eq!(state.wide_grid_settings, WeekGridWideSettings::default());
    assert_eq!(state.wide_grid_settings.mode, WeekGridWideMode::Vertical);
    assert_eq!(
        state.wide_grid_settings.label_side,
        WeekGridWideLabelSide::Left
    );
}

#[test]
fn nearest_busy_two_day_window_dates_match_baseline_empirical_pair() {
    // WidgetAppearancePreviewTest.twoDayPreviewUsesNearestBusyDaysWhenTodayAndTomorrowAreEmpty:
    // 2026-12-07 开学, 周四课, today=12-10 → [12-12, 12-19](基线 :92 逐值)。
    use sleepy_app::widgets::week_display::find_nearest_busy_days;
    use sleepy_core::model::Course;
    let today = d(2026, 12, 10);
    let course = Course {
        course_name: "Real course".into(),
        day: d(2026, 12, 12).weekday().number_from_monday() as i32,
        start_node: 1,
        step: 2,
        start_week: 1,
        end_week: 16,
        ..Default::default()
    };
    let nearest = find_nearest_busy_days("2026-12-07", 1, 20, today, &[course], 2, &[]);
    assert_eq!(nearest, vec![d(2026, 12, 12), d(2026, 12, 19)]);
}

#[test]
fn week_display_status_enum_consumed_from_models_single_point() {
    assert_eq!(WeekDisplayStatus::default(), WeekDisplayStatus::Normal);
    let day = DayData::new(d(2026, 12, 10), 4, vec![], String::new());
    assert!(day.is_today(d(2026, 12, 10)));
}
