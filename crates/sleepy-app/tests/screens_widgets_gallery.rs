//! screens/widgets/gallery — 样式库页级决策契约(widgets-2 单元 2)。
//! 基线(b356e2349) WidgetGalleryScreen.kt 逐条:
//! - :82 GALLERY_COLUMNS = 2; :87-89 extractBaseName(split(" · ") 首段);
//! - :110-147 buildGalleryRowItems: 无展开 → 两列折叠行; 展开组独占整行,
//!   before/after 各自从组序头重新两列分排; rowKey 命名逐字;
//! - :321-328/:343-348 折叠卡点击: 多尺寸 → 展开该组; 单尺寸 → 直接创建;
//!   :302 展开头点击 → 收起; :483 变体卡点击 → 创建(唯一通路);
//! - :167/:222-239 pin 冷却 2000ms 按 receiverClass 全名, 互不影响他卡;
//! - :187-220 失焦/ON_PAUSE/ON_STOP 释放按压; 回焦/ON_RESUME(曾失焦/曾暂停)清冷却;
//! - :175-185 全局互斥按压: 同时只允许一张卡按压;
//! - :312/:333/:473 行框比例越界回落 1.2f; :488-492 奇数项补空占位。
//! - 桌面新增(DESIGN.md :135-137 + 用户裁决): 创建入口文案键
//!   widget_create_floating_title; pin 三态 → 创建结果三态语义对位见 create.rs。
//!   widgets-1 去重: build_groups / row_box_aspect_ratios(分组/行缩放)已在
//!   widgets::gallery 与 widgets_gallery_management_contract.rs 锁定, 本批只消费。

use sleepy_app::screens::widgets::gallery::{
    box_ratio_at, build_gallery_rows, card_enabled, collapsed_display_name, expanded_display_name,
    extract_base_name, gallery_click, on_focus_gained, on_focus_lost, on_pause, on_resume,
    pin_begin, pin_cooldown_expired, press_begin, press_end, GalleryClickOutcome,
    GalleryInteraction, GalleryRow, GALLERY_COLUMNS, PIN_COOLDOWN_MS,
};
use sleepy_app::widgets::gallery::build_groups;

#[path = "support/widget_gallery.rs"]
mod widget_gallery_fixture;

fn groups() -> Vec<sleepy_app::widgets::gallery::WidgetGalleryGroup> {
    build_groups()
}

// ---- extractBaseName(:87-89) ----

#[test]
fn base_name_splits_on_spaced_dot_and_takes_first_segment() {
    assert_eq!(
        extract_base_name("本周课表（网格） · 小"),
        "本周课表（网格）"
    );
    assert_eq!(extract_base_name("今日课程"), "今日课程");
    // 无空格的 "·" 不切分(split 的字面量是 " · ")。
    assert_eq!(
        extract_base_name("本周课表（竖向七天）· 4×2"),
        "本周课表（竖向七天）· 4×2"
    );
    assert_eq!(extract_base_name(""), "");
}

// ---- buildGalleryRowItems(:110-147) ----

#[test]
fn collapsed_layout_pairs_groups_two_per_row_with_literal_row_keys() {
    let rows = build_gallery_rows(&groups(), None);
    assert_eq!(rows.len(), 3, "5 组两列 → 3 行");
    let keys: Vec<String> = rows.iter().map(|r| r.key()).collect();
    assert_eq!(
        keys,
        vec![
            "collapsed_row_WeekGrid_Today",
            "collapsed_row_WeekList_WeekView",
            "collapsed_row_TwoDay_none",
        ],
        "rowKey 命名逐字(:120/:132/:142), 奇数组尾 none 占位"
    );
    match &rows[2] {
        GalleryRow::Collapsed { first, second, .. } => {
            assert_eq!(first.key, "TwoDay");
            assert!(second.is_none(), "奇数项第二槽空(:352-354 Spacer 占位)");
        }
        _ => panic!("第三行必须折叠行"),
    }
}

#[test]
fn expanded_group_takes_whole_row_and_neighbors_repair_from_sequence_head() {
    // 展开 WeekList(序 2): before=[WeekGrid,Today] 一行, expanded 独占, after=[WeekView,TwoDay] 一行。
    let rows = build_gallery_rows(&groups(), Some("WeekList"));
    let keys: Vec<String> = rows.iter().map(|r| r.key()).collect();
    assert_eq!(
        keys,
        vec![
            "collapsed_row_WeekGrid_Today",
            "expanded_WeekList",
            "collapsed_row_WeekView_TwoDay",
        ],
        "before/after 各自重新分排(:124-146), 不延续展开前的配对"
    );
}

#[test]
fn expanding_odd_position_realigns_trailing_pairs() {
    // 展开 Today(序 1): before=[WeekGrid] 奇行, after=[WeekList,WeekView,TwoDay] → 2 行。
    let rows = build_gallery_rows(&groups(), Some("Today"));
    let keys: Vec<String> = rows.iter().map(|r| r.key()).collect();
    assert_eq!(
        keys,
        vec![
            "collapsed_row_WeekGrid_none",
            "expanded_Today",
            "collapsed_row_WeekList_WeekView",
            "collapsed_row_TwoDay_none",
        ]
    );
}

#[test]
fn unknown_expanded_key_falls_back_to_collapsed_layout() {
    // :114 firstOrNull 无命中 → expandedGroup=null → 全折叠。
    let rows = build_gallery_rows(&groups(), Some("NoSuchFamily"));
    assert_eq!(rows.len(), 3);
    assert!(rows
        .iter()
        .all(|r| matches!(r, GalleryRow::Collapsed { .. })));
}

#[test]
fn expanded_row_lists_all_variants_in_area_order_two_per_row() {
    // :462 chunked(2) + 面积降序(widgets-1 分组序单点)。
    let gs = groups();
    let rows = build_gallery_rows(&gs, Some("WeekGrid"));
    let expanded = rows
        .iter()
        .find_map(|r| match r {
            GalleryRow::Expanded { group } => Some(group),
            _ => None,
        })
        .unwrap();
    let names: Vec<&str> = expanded
        .all_variants
        .iter()
        .map(|v| v.receiver_name)
        .collect();
    assert_eq!(
        names,
        vec![
            "WeekGridWidgetProvider",
            "WeekGridVerticalWidgetProvider",
            "WeekGridHorizontalWidgetProvider",
            "WeekGridSmallWidgetProvider",
        ],
        "组内面积降序稳定序(消费 widgets-1)"
    );
    assert_eq!(GALLERY_COLUMNS, 2);
}

// ---- 标题(:375-379/:431-432) ----

#[test]
fn collapsed_title_appends_multi_size_suffix_only_for_multi_size_groups() {
    let gs = groups();
    let weekgrid = gs.iter().find(|g| g.key == "WeekGrid").unwrap();
    assert_eq!(
        collapsed_display_name(weekgrid, "本周课表（网格）", "%1$s（多尺寸）"),
        "本周课表（网格）（多尺寸）"
    );
    // 单尺寸组: 只显示基础名, 无后缀(:377)。
    let single = widget_gallery_fixture::single_size_group(weekgrid.clone());
    assert_eq!(
        collapsed_display_name(&single, "今日课程", "%1$s（多尺寸）"),
        "今日课程"
    );
}

#[test]
fn expanded_title_is_base_name_without_suffix() {
    let gs = groups();
    let today = gs.iter().find(|g| g.key == "Today").unwrap();
    assert_eq!(expanded_display_name(today, "今日课程"), "今日课程");
}

// ---- 点击决策(:321-328/:343-348/:302/:483) ----

#[test]
fn collapsed_multi_size_card_click_expands_its_group() {
    let gs = groups();
    let weekgrid = gs.iter().find(|g| g.key == "WeekGrid").unwrap();
    assert_eq!(
        gallery_click(weekgrid),
        GalleryClickOutcome::ExpandGroup("WeekGrid")
    );
}

#[test]
fn collapsed_single_size_card_click_creates_primary_variant_directly() {
    let gs = groups();
    let single = widget_gallery_fixture::single_size_group(gs[1].clone());
    let outcome = gallery_click(&single);
    assert_eq!(
        outcome,
        GalleryClickOutcome::CreateVariant(single.primary_variant.receiver_name),
        "单尺寸折叠卡点击直进创建唯一通路(:326)"
    );
}

// ---- 冷却(:167/:222-239) ----

#[test]
fn pin_begin_marks_receiver_cooling_and_releases_press() {
    let mut ui = GalleryInteraction::default();
    press_begin(&mut ui, "group_WeekGrid");
    pin_begin(&mut ui, "WeekGridWidgetProvider");
    assert_eq!(ui.active_pressed_card, None, ":224 pin 即释放按压");
    assert!(ui.cooling.contains("WeekGridWidgetProvider"));
    assert!(
        !card_enabled(&ui, "WeekGridWidgetProvider"),
        "冷却中该卡不可点"
    );
    assert!(
        card_enabled(&ui, "WeekGridVerticalWidgetProvider"),
        "同族他卡不受影响(:214-218)"
    );
    assert!(card_enabled(&ui, "TodayWidgetReceiver"));
}

#[test]
fn cooldown_expires_after_two_seconds_and_reenables_card() {
    let mut ui = GalleryInteraction::default();
    pin_begin(&mut ui, "TodaySmallWidgetReceiver");
    pin_cooldown_expired(&mut ui, "TodaySmallWidgetReceiver");
    assert!(
        card_enabled(&ui, "TodaySmallWidgetReceiver"),
        ":235-238 delay(2000) 后移出冷却集"
    );
    assert_eq!(PIN_COOLDOWN_MS, 2000);
}

#[test]
fn refocus_after_unfocus_clears_all_cooling_and_press() {
    // :187-196: 失焦置 saw 并释放按压; 回焦且曾失焦 → 清冷却。
    let mut ui = GalleryInteraction::default();
    pin_begin(&mut ui, "WeekGridWidgetProvider");
    press_begin(&mut ui, "group_Today");
    on_focus_lost(&mut ui);
    assert_eq!(ui.active_pressed_card, None);
    assert!(ui.saw_window_unfocused);
    on_focus_gained(&mut ui);
    assert!(ui.cooling.is_empty(), ":194 cooling.value = emptySet()");
    assert!(!ui.saw_window_unfocused);
    assert_eq!(ui.active_pressed_card, None);
}

#[test]
fn refocus_without_prior_unfocus_keeps_cooling() {
    let mut ui = GalleryInteraction::default();
    pin_begin(&mut ui, "WeekGridWidgetProvider");
    on_focus_gained(&mut ui);
    assert!(
        ui.cooling.contains("WeekGridWidgetProvider"),
        ":191 else if(sawWindowUnfocused) 才清"
    );
}

#[test]
fn pause_releases_press_and_resume_clears_cooling_only_if_paused() {
    // :202-212 ON_PAUSE/ON_STOP 置 saw+释放; ON_RESUME 恒释放按压, 曾暂停才清冷却。
    let mut ui = GalleryInteraction::default();
    press_begin(&mut ui, "group_WeekList");
    pin_begin(&mut ui, "WeekListWidgetReceiver");
    on_pause(&mut ui);
    assert_eq!(ui.active_pressed_card, None);
    assert!(ui.saw_lifecycle_paused);
    on_resume(&mut ui);
    assert!(ui.cooling.is_empty());
    assert!(!ui.saw_lifecycle_paused);
    // 未暂停过的 resume 不清冷却。
    pin_begin(&mut ui, "WeekViewWidgetReceiver");
    on_resume(&mut ui);
    assert!(ui.cooling.contains("WeekViewWidgetReceiver"));
}

// ---- 互斥按压(:175-185) ----

#[test]
fn only_one_card_can_be_pressed_at_a_time() {
    let mut ui = GalleryInteraction::default();
    assert!(press_begin(&mut ui, "group_WeekGrid"));
    assert!(!press_begin(&mut ui, "group_Today"), "他卡按压中被拒(:176)");
    assert!(press_begin(&mut ui, "group_WeekGrid"), "同卡重入允许");
    press_end(&mut ui, "group_Today");
    assert_eq!(
        ui.active_pressed_card.as_deref(),
        Some("group_WeekGrid"),
        "非当前卡松手不清(:182)"
    );
    press_end(&mut ui, "group_WeekGrid");
    assert_eq!(ui.active_pressed_card, None);
    assert!(press_begin(&mut ui, "group_Today"));
}

// ---- 行框比例回落(:312/:333/:473) ----

#[test]
fn box_ratio_falls_back_to_1_2_when_index_out_of_range() {
    let ratios = [1.2f32, 1.875];
    assert_eq!(box_ratio_at(&ratios, 0), 1.2);
    assert_eq!(box_ratio_at(&ratios, 1), 1.875);
    assert_eq!(box_ratio_at(&ratios, 2), 1.2, "越界回落(:312 else 1.2f)");
    assert_eq!(box_ratio_at(&[], 0), 1.2);
}

// ---- 与 widgets-1 行缩放接缝 ----

#[test]
fn primary_row_ratios_come_from_widgets1_single_point() {
    use sleepy_app::widgets::gallery::row_box_aspect_ratios;
    let gs = groups();
    let primaries: Vec<_> = gs.iter().map(|g| g.primary_variant).collect();
    let ratios = row_box_aspect_ratios(&primaries, GALLERY_COLUMNS);
    // 5 主卡全 300x250 → 每排比例 1.2; 消费 widgets-1 不重算。
    assert_eq!(ratios, vec![1.2, 1.2, 1.2, 1.2, 1.2]);
}
