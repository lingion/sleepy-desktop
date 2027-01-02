//! shell-1 双栏几何契约锁 (DESIGN.md 不变量 1/2/3)。
//! 基线 b356e2349 ui/nav/SleepyNavHost.kt:636,640,642,652,777-816。
//! 锁的不变量: 600dp 阈值/横屏并列闸/逐帧重判/全部 dp 逐值/右半课表派生。

use sleepy_app::shell::layout::{
    dock_bottom_inset, effective_right_tab, is_split, rail_items, split_geometry, split_panes,
    RailItem, CARD_CORNER_RADIUS, COMBINED_CAPSULE_HEIGHT, COMBINED_CAPSULE_WIDTH,
    DOCK_BOTTOM_FLOAT, DOCK_CAPSULE_HEIGHT, GUTTER_WIDTH, HALF_SPACING, OUTER_PADDING_HORIZONTAL,
    OUTER_PADDING_VERTICAL, SPLIT_MIN_WIDTH,
};
use sleepy_app::shell::tabs::Tab;

#[test]
fn split_threshold_is_exactly_600dp() {
    assert_eq!(SPLIT_MIN_WIDTH.to_bits(), 600.0_f32.to_bits());
    assert!(!is_split(599.9, 400.0), "599.9dp 仍为 Compact 单栏");
    assert!(is_split(600.0, 400.0), "600dp 横屏必须双栏");
}

#[test]
fn split_requires_landscape_or_square_geometry() {
    assert!(!is_split(800.0, 900.0), "宽 < 高竖屏永远单栏");
    assert!(is_split(800.0, 800.0), "宽 == 高非竖屏且宽 >= 600");
    assert!(is_split(900.0, 800.0), "横屏宽 >= 600 双栏");
    assert!(!is_split(500.0, 400.0), "横屏但宽不足 600 单栏");
    assert!(!is_split(500.0, 600.0), "窄竖屏单栏");
}

#[test]
fn split_geometry_constants_match_baseline_dp_values() {
    // :777-779 padding(horizontal=16, vertical=12) + spacedBy(16)
    assert_eq!(OUTER_PADDING_HORIZONTAL.to_bits(), 16.0_f32.to_bits());
    assert_eq!(OUTER_PADDING_VERTICAL.to_bits(), 12.0_f32.to_bits());
    assert_eq!(HALF_SPACING.to_bits(), 16.0_f32.to_bits());
    // :803 width(12.dp) 背景色沟槽
    assert_eq!(GUTTER_WIDTH.to_bits(), 12.0_f32.to_bits());
    // :786/:812 RoundedCornerShape(16.dp)
    assert_eq!(CARD_CORNER_RADIUS.to_bits(), 16.0_f32.to_bits());
    // :1019 GlassNavigationIcon 跑道胶囊 size(64.dp, 32.dp)
    assert_eq!(COMBINED_CAPSULE_WIDTH.to_bits(), 64.0_f32.to_bits());
    assert_eq!(COMBINED_CAPSULE_HEIGHT.to_bits(), 32.0_f32.to_bits());
}

#[test]
fn split_geometry_pads_window_and_leaves_two_equal_halves() {
    // 1000x800: 内容宽 = 1000 - 2*16 = 968, 高 = 800 - 2*12 = 776。
    let g = split_geometry(1000.0, 800.0);
    assert_eq!(g.content_width.to_bits(), 968.0_f32.to_bits());
    assert_eq!(g.content_height.to_bits(), 776.0_f32.to_bits());
    // 内容 Row 三子项 (左 weight(1f) / 沟槽 width(12) / 右 weight(1f)),
    // spacedBy(16) 在每对相邻子项间各放 16 (:779): 固定占用 16+12+16=44。
    // 968 = half + 44 + half → half = 462。
    assert_eq!(g.half_width.to_bits(), 462.0_f32.to_bits());
    assert_eq!(
        (2.0 * g.half_width + 2.0 * HALF_SPACING + GUTTER_WIDTH).to_bits(),
        g.content_width.to_bits()
    );
    // 第二组黄金值: 1280x800 → 内容宽 1248, half = (1248-44)/2 = 602。
    let g2 = split_geometry(1280.0, 800.0);
    assert_eq!(g2.half_width.to_bits(), 602.0_f32.to_bits());
}

#[test]
fn split_panes_keep_schedule_left_and_derived_tab_right() {
    let panes = split_panes(Tab::Schedule);
    assert_eq!(panes.left, Tab::Schedule, "左半课表永久固定");
    assert_eq!(panes.right, Tab::Today, "课表选中派生右半今日");
    for tab in [Tab::Today, Tab::Manage, Tab::Mine] {
        let panes = split_panes(tab);
        assert_eq!(panes.left, Tab::Schedule);
        assert_eq!(panes.right, tab);
    }
}

#[test]
fn effective_right_tab_maps_only_schedule_to_today() {
    // :652 派生只发生在 Schedule, 其余 tab 原样。
    assert_eq!(effective_right_tab(Tab::Schedule), Tab::Today);
    assert_eq!(effective_right_tab(Tab::Today), Tab::Today);
    assert_eq!(effective_right_tab(Tab::Manage), Tab::Manage);
    assert_eq!(effective_right_tab(Tab::Mine), Tab::Mine);
}

#[test]
fn rail_items_order_is_always_today_manage_mine_with_combined_at_current() {
    // 锁顺序本身: :673-771 三个 when 分支的项序恒为 Today/Manage/Mine,
    // 合成跑道胶囊 (课表+当前 tab) 落在当前 tab 的位置, 其余两项普通。
    for (current, combined_position) in [
        (Tab::Schedule, 0), // 派生 Today
        (Tab::Today, 0),
        (Tab::Manage, 1),
        (Tab::Mine, 2),
    ] {
        let items = rail_items(current);
        let tabs: Vec<Tab> = items.iter().map(|item| item.tab()).collect();
        assert_eq!(
            tabs,
            vec![Tab::Today, Tab::Manage, Tab::Mine],
            "current={current:?}"
        );
        for (idx, item) in items.iter().enumerate() {
            if idx == combined_position {
                assert!(
                    matches!(item, RailItem::Combined { tab, selected: true } if *tab == effective_right_tab(current)),
                    "current={current:?} idx={idx} 应为选中合成胶囊"
                );
            } else {
                assert!(
                    matches!(
                        item,
                        RailItem::Plain {
                            selected: false,
                            ..
                        }
                    ),
                    "current={current:?} idx={idx} 应为普通未选项"
                );
            }
        }
    }
}

#[test]
fn rail_update_dot_only_rides_mine_item() {
    // :675-770 只有 Mine 项接 updateNoticeVisible, 合成项的从 tab 为 Mine 时同样带点。
    let items = rail_items(Tab::Today);
    assert!(!items[0].show_update_dot(true));
    assert!(!items[1].show_update_dot(true));
    assert!(items[2].show_update_dot(true));
    assert!(!items[2].show_update_dot(false));
    let mine_combined = rail_items(Tab::Mine);
    assert!(mine_combined[2].show_update_dot(true));
    assert!(!mine_combined[0].show_update_dot(true));
}

#[test]
fn dock_first_frame_inset_estimates_capsule_plus_float() {
    // DESIGN.md 不变量 8 / :855 首帧 = NavDockSpec.capsuleHeight + bottomFloat。
    // PillNavigationBar.kt:107-108: bottomFloat=12, capsuleHeight=64。
    assert_eq!(DOCK_CAPSULE_HEIGHT.to_bits(), 64.0_f32.to_bits());
    assert_eq!(DOCK_BOTTOM_FLOAT.to_bits(), 12.0_f32.to_bits());
    assert_eq!(dock_bottom_inset(0.0).to_bits(), 76.0_f32.to_bits());
}

#[test]
fn dock_measured_overlay_replaces_estimate() {
    // :853-855 dockOverlayPx > 0 → 实测遮挡高度注入, 不再用估算。
    assert_eq!(dock_bottom_inset(91.0).to_bits(), 91.0_f32.to_bits());
    assert_eq!(dock_bottom_inset(0.5).to_bits(), 0.5_f32.to_bits());
    // 实测尚未产生 (0) 时回到估算, 不出现零余量遮挡。
    assert_eq!(dock_bottom_inset(0.0).to_bits(), 76.0_f32.to_bits());
}

#[test]
fn geometry_changes_are_rejudged_without_cached_lag() {
    // 同一调用方依次注入突变几何, 不得出现上一帧布局滞留。
    let frames = [
        ((1200.0, 800.0), true),
        ((390.0, 844.0), false),
        ((800.0, 1280.0), false),
        ((1280.0, 800.0), true),
        ((599.9, 400.0), false),
    ];
    for ((width, height), expected) in frames {
        assert_eq!(is_split(width, height), expected, "{width}x{height}");
    }
}
