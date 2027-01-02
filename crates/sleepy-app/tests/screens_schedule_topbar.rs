//! screens-1 topbar: ScheduleToolbarLayout(Test) 档位降级算法 + ScheduleScreen.kt
//! :660-716 宽度预算/周文案/openWeek + ScheduleViewModel.kt changeWeek/withWeekRange
//! 钳制 + ScheduleWeekPager.kt 页决策/浮层周回写 + UndoManager 注入接缝(core-6 缺口)。
//! 基线 b356e2349。
//!
//! 移植边界(报告记录):
//! - Kotlin roundToPx/ceil 取整归渲染层, 本层全 f32 dp 域几何。
//! - SubcomposeLayout 测量/placeWithLayer 不移植, 只输出 mode/side/inset/gap 决策
//!   与 fitScale/居中公式。
//! - core-6 UndoManager 未落地: 本层只定义只读 ScheduleUndoSource 接缝
//!   (has_undo/has_redo 快照), 严禁第二份撤销栈实现。

use sleepy_app::render::strings::{resolve_string, set_ui_locale};
use sleepy_app::screens::schedule::topbar::{
    action_size_dp, beyond_viewport_page_count, change_week, clamp_selected_week,
    decide_toolbar_layout, float_week_effect_decision, grouped_label_width,
    history_capsule_interactive, history_present, side_width_dp, toolbar_action_x,
    toolbar_available_width, toolbar_center_x, toolbar_fit_scale, toolbar_required_width,
    toolbar_width_budget, week_description, week_full_label, week_label_click,
    week_label_max_width, week_number_label, week_target_page, week_visible_label,
    FloatWeekEffectDecision, FloatWeekEffectInput, ScheduleUndoSource, SemesterStatus,
    ToolbarLayoutInput, ToolbarSideDensity, ToolbarSideWidths, ToolbarWidthBudget, ViewMode,
    WeekControlDensity, WeekLabelClick, TOOLBAR_MARGIN_LADDER, TOOLBAR_SCALE_LADDER,
};

fn near(a: f32, b: f32) {
    assert!((a - b).abs() < 0.01, "{a} != {b}");
}

fn bits_eq(a: f32, b: f32) {
    assert_eq!(a.to_bits(), b.to_bits(), "{a} != {b} (bit equality)");
}

// ===== 常量与枚举 =====

#[test]
fn margin_ladder_and_scale_ladder_order_is_locked() {
    // 边距档位: 先耗尽边距, 再缩控件(顺序即契约)。
    assert_eq!(
        &[(8.0, 4.0, 4.0), (4.0, 0.0, 0.0), (0.0, 0.0, 0.0)],
        TOOLBAR_MARGIN_LADDER
    );
    let scales = &TOOLBAR_SCALE_LADDER;
    assert_eq!(7, scales.len());
    near(0.95, scales[0]);
    near(0.9, scales[1]);
    near(0.85, scales[2]);
    near(0.8, scales[3]);
    near(0.75, scales[4]);
    near(0.7, scales[5]);
    near(2.0 / 3.0, scales[6]);
    // 单调递减(逐级让步)。
    for w in scales.windows(2) {
        assert!(w[0] > w[1]);
    }
}

#[test]
fn view_mode_and_semester_status_variants() {
    assert_ne!(ViewMode::Full, ViewMode::Cards);
    assert_ne!(SemesterStatus::BeforeStart, SemesterStatus::InRange);
    assert_ne!(SemesterStatus::AfterEnd, SemesterStatus::InRange);
}

// ===== side_width 插值(ToolbarLayout.kt:38-39) =====

#[test]
fn side_width_interpolates_normal_to_tight_by_gap_then_scales() {
    let widths = ToolbarSideWidths {
        normal: 109.0,
        tight: 101.0,
    };
    // gap=8 → normal; gap=0 → tight; gap=4 → 中点。
    near(
        109.0,
        side_width_dp(
            &widths,
            &ToolbarSideDensity {
                gap: 8.0,
                scale: 1.0,
            },
        ),
    );
    near(
        101.0,
        side_width_dp(
            &widths,
            &ToolbarSideDensity {
                gap: 0.0,
                scale: 1.0,
            },
        ),
    );
    near(
        105.0,
        side_width_dp(
            &widths,
            &ToolbarSideDensity {
                gap: 4.0,
                scale: 1.0,
            },
        ),
    );
    // scale 乘在插值之后。
    near(
        101.0 * 0.5,
        side_width_dp(
            &widths,
            &ToolbarSideDensity {
                gap: 0.0,
                scale: 0.5,
            },
        ),
    );
}

// ===== available/fits(ScheduleToolbarLayout:40-42) =====

#[test]
fn available_width_reserves_larger_side_on_both_sides() {
    // max(start,end) 两侧对称预留, 不向短侧偏移。
    near(
        360.0 - 2.0 * (12.0 + 8.0 + 109.0),
        toolbar_available_width(360.0, 12.0, 8.0, 109.0, 80.0),
    );
    near(
        360.0 - 2.0 * (12.0 + 8.0 + 109.0),
        toolbar_available_width(360.0, 12.0, 8.0, 80.0, 109.0),
    );
    // 钳 0。
    bits_eq(0.0, toolbar_available_width(50.0, 12.0, 8.0, 109.0, 80.0));
}

// ===== 档位降级决策(ScheduleToolbarLayout:36-71) =====

fn input(width: f32) -> ToolbarLayoutInput {
    // liquidGlass actionSize=36, historyPresent, fullTextWidth=60。
    let budget = toolbar_width_budget(36.0, 60.0, 8.0, true, false);
    ToolbarLayoutInput {
        width,
        center_full: budget.center_full,
        center_grouped: budget.center_grouped,
        start: budget.start,
        end: budget.end,
    }
}

#[test]
fn wide_toolbar_keeps_full_density_with_default_margins() {
    let d = decide_toolbar_layout(&input(840.0));
    assert_eq!(WeekControlDensity::Full, d.mode);
    near(8.0, d.side.gap);
    near(1.0, d.side.scale);
    near(12.0, d.inset);
    near(8.0, d.gap);
}

#[test]
fn margins_are_exhausted_before_shrinking_any_control() {
    // 第一档 available = 420-258 = 162 < 178 → 边距第二档 (8,4,4) 成功。
    let d = decide_toolbar_layout(&input(420.0));
    assert_eq!(WeekControlDensity::Full, d.mode);
    near(8.0, d.inset);
    near(4.0, d.gap);
    near(4.0, d.side.gap);
    near(1.0, d.side.scale);
}

#[test]
fn margin_ladder_walks_third_then_fourth_rung() {
    let d = decide_toolbar_layout(&input(395.0));
    assert_eq!(WeekControlDensity::Full, d.mode);
    near(4.0, d.inset);
    bits_eq(0.0, d.gap);
    bits_eq(0.0, d.side.gap);
    near(1.0, d.side.scale);

    let d = decide_toolbar_layout(&input(384.0));
    assert_eq!(WeekControlDensity::Full, d.mode);
    bits_eq(0.0, d.inset);
    bits_eq(0.0, d.gap);
    near(1.0, d.side.scale);
}

#[test]
fn side_actions_scale_before_full_week_label_is_shortened() {
    // 375: 四档 margin 全失败 → scale .95 成功, 仍是 Full 文案。
    let d = decide_toolbar_layout(&input(375.0));
    assert_eq!(WeekControlDensity::Full, d.mode);
    near(0.95, d.side.scale);
    bits_eq(0.0, d.side.gap);
    bits_eq(0.0, d.inset);
    bits_eq(0.0, d.gap);
}

#[test]
fn scale_ladder_picks_the_first_fitting_scale() {
    // 368: .95 失败(available 176.1 < 178), .9 成功。
    let d = decide_toolbar_layout(&input(368.0));
    assert_eq!(WeekControlDensity::Full, d.mode);
    near(0.9, d.side.scale);
}

#[test]
fn grouped_is_the_last_resort_with_final_side_density() {
    // 300: 2/3 也不足(available 165.33 < 178) → Grouped 兜底。
    let d = decide_toolbar_layout(&input(300.0));
    assert_eq!(WeekControlDensity::Grouped, d.mode);
    near(2.0 / 3.0, d.side.scale);
    bits_eq(0.0, d.side.gap);
    bits_eq(0.0, d.inset);
    bits_eq(0.0, d.gap);
}

#[test]
fn decision_order_is_margin_then_scale_then_grouped() {
    // 顺序锁: 375 必须落在 scale 档而不是 Grouped;
    // 420 必须落在 margin 档而不是 scale 档(scale 恒 1)。
    let margin = decide_toolbar_layout(&input(420.0));
    near(1.0, margin.side.scale);
    assert_eq!(WeekControlDensity::Full, margin.mode);
    let scaled = decide_toolbar_layout(&input(375.0));
    assert_ne!(WeekControlDensity::Grouped, scaled.mode);
    assert!(scaled.side.scale < 1.0);
}

// ===== fitScale/居中/放置公式(:76-104) =====

#[test]
fn required_width_counts_middle_and_symmetric_sides() {
    near(
        100.0 + 2.0 * 60.0 + 2.0 * 8.0 + 2.0,
        toolbar_required_width(100.0, 60.0, 40.0, 8.0),
    );
}

#[test]
fn fit_scale_never_exceeds_one_and_clamps_negative_space() {
    bits_eq(1.0, toolbar_fit_scale(840.0, 12.0, 8.0, 100.0, 60.0, 40.0));
    // requiredWidth=238; width-2inset=100 → 100/238。
    near(
        100.0 / 238.0,
        toolbar_fit_scale(124.0, 12.0, 8.0, 100.0, 60.0, 40.0),
    );
    // 空间为负 → 0。
    bits_eq(0.0, toolbar_fit_scale(10.0, 12.0, 8.0, 100.0, 60.0, 40.0));
}

#[test]
fn center_slot_owns_exact_horizontal_center_including_fractional_pixels() {
    // x = (width - middle×fitScale)/2 — 居中公式对任意宽度成立。
    near((360.0 - 100.0) / 2.0, toolbar_center_x(360.0, 100.0, 1.0));
    near(
        (109.0 - 60.0 * 0.5) / 2.0,
        toolbar_center_x(109.0, 60.0, 0.5),
    );
}

#[test]
fn action_slots_anchor_to_edges_and_mirror_in_rtl() {
    // LTR: 左贴 inset, 右贴 width-inset-w×fitScale。
    near(12.0, toolbar_action_x(360.0, 12.0, 48.0, 1.0, true, true));
    near(
        360.0 - 12.0 - 48.0,
        toolbar_action_x(360.0, 12.0, 48.0, 1.0, false, true),
    );
    // RTL: leading 组放右缘。
    near(
        360.0 - 12.0 - 48.0,
        toolbar_action_x(360.0, 12.0, 48.0, 1.0, true, false),
    );
    near(12.0, toolbar_action_x(360.0, 12.0, 48.0, 1.0, false, false));
    // fitScale 参与右缘计算。
    near(
        360.0 - 12.0 - 24.0,
        toolbar_action_x(360.0, 12.0, 48.0, 0.5, false, true),
    );
}

// ===== 宽度预算(ScheduleScreen.kt:703-716) =====

#[test]
fn action_size_is_36_for_liquid_glass_and_48_for_material() {
    near(36.0, action_size_dp(true));
    near(48.0, action_size_dp(false));
}

#[test]
fn grouped_label_width_has_32_floor() {
    near(32.0, grouped_label_width(8.0));
    near(32.0, grouped_label_width(24.0));
    near(40.0, grouped_label_width(32.0));
}

#[test]
fn center_budgets_follow_action_size_and_text_width() {
    let budget: ToolbarWidthBudget = toolbar_width_budget(36.0, 60.0, 8.0, true, false);
    // Full = 2a + 16 + 28 + fullText = 72+44+60 = 176。
    near(176.0, budget.center_full);
    // Grouped = 64 + 2 + max(32, 8+8) = 98。
    near(98.0, budget.center_grouped);
    let material = toolbar_width_budget(48.0, 60.0, 8.0, false, false);
    near(96.0 + 44.0 + 60.0, material.center_full);
}

#[test]
fn side_budgets_add_history_and_scale_confirm_seats() {
    // historyPresent=true, scaleUncommitted=false。
    let b = toolbar_width_budget(36.0, 60.0, 8.0, true, false);
    near(36.0 + 73.0, b.start.normal);
    near(36.0 + 65.0, b.start.tight);
    near(72.0 + 8.0, b.end.normal);
    near(72.0, b.end.tight);
    // 无历史无确认。
    let b = toolbar_width_budget(36.0, 60.0, 8.0, false, false);
    near(36.0, b.start.normal);
    near(36.0, b.start.tight);
    // 历史+缩放确认: start normal 加 actionSize+8, tight 加 actionSize。
    let b = toolbar_width_budget(36.0, 60.0, 8.0, true, true);
    near(36.0 + 73.0 + 44.0, b.start.normal);
    near(36.0 + 65.0 + 36.0, b.start.tight);
}

// ===== 周文案与描述(:678-683/781-805) =====

#[test]
fn full_and_grouped_week_labels() {
    assert_eq!("第 2 周", week_full_label(2));
    assert_eq!("2", week_number_label(2));
    assert_eq!("第 2 周", week_visible_label(WeekControlDensity::Full, 2));
    assert_eq!("2", week_visible_label(WeekControlDensity::Grouped, 2));
}

/// ScheduleScreen.kt:678-679: weekLabel 走 stringResource(schedule_current_week),
/// 随界面语言切换; 覆盖安卓五语言资源目录(zh/en/es/ja/zh-TW)。切换后必须复位
/// 默认 zh-CN, 不污染其它用例(线程本地, 但同线程内顺序执行的用例仍需手动复位)。
#[test]
fn week_full_label_follows_ui_locale_across_five_languages() {
    let cases: &[(&str, &str)] = &[
        ("zh-CN", "第 3 周"),
        ("en", "Week 3"),
        ("es", "Semana 3"),
        ("ja", "第 3 週"),
        ("zh-TW", "第 3 週"),
    ];
    for (locale, expected) in cases {
        set_ui_locale(locale);
        assert_eq!(
            *expected,
            week_full_label(3),
            "locale {locale} 下 week_full_label 文案不匹配"
        );
        assert_eq!(
            *expected,
            week_visible_label(WeekControlDensity::Full, 3),
            "locale {locale} 下 week_visible_label(Full) 文案不匹配"
        );
        assert_eq!(
            *expected,
            week_description(SemesterStatus::InRange, 3, None),
            "locale {locale} 下 week_description 文案不匹配"
        );
        // 与 resolve_string 单点一致, 避免两处各翻一份文案。
        assert_eq!(
            resolve_string("schedule_current_week").replace("%1$d", "3"),
            week_full_label(3)
        );
    }
    set_ui_locale("zh-CN");
}

// ===== 周文案最大宽截断(:755-766) =====

#[test]
fn week_label_max_width_matches_android_formula() {
    // ScheduleScreen.kt:756: labelMaxWidth = (maxWidth - actionSize*2 - gap*2).coerceAtLeast(0)。
    near(
        200.0 - 2.0 * 36.0 - 2.0 * 8.0,
        week_label_max_width(200.0, 36.0, 8.0),
    );
    // 钳 0: 可用宽度小于两按钮+两间距时不得为负。
    near(0.0, week_label_max_width(50.0, 36.0, 8.0));
    near(0.0, week_label_max_width(0.0, 36.0, 8.0));
}

#[test]
fn narrow_width_keeps_next_week_arrow_within_available_space() {
    // 窄窗口: 中心槽 120dp, actionSize=36, gap=8; 周文案天然宽远超上限时按上限截断,
    // 保证 两按钮+两间距+截断后的文案宽度 不超过中心槽宽度, 右箭头不被挤出。
    let center_slot_w = 120.0_f32;
    let action = 36.0_f32;
    let gap = 8.0_f32;
    let natural_label_w = 500.0_f32; // 超长周文案(如长学期状态拼接)实测宽。
    let label_max_w = week_label_max_width(center_slot_w, action, gap);
    let label_w = natural_label_w.min(label_max_w);
    let consumed = 2.0 * action + 2.0 * gap + label_w;
    assert!(
        consumed <= center_slot_w + 0.01,
        "consumed={consumed} 超出中心槽宽度 {center_slot_w}, 右箭头会被挤出"
    );
}

#[test]
fn week_description_prepends_semester_status_when_present() {
    assert_eq!(
        "第 2 周",
        week_description(SemesterStatus::InRange, 2, Some("学期未开始"))
    );
    assert_eq!(
        "学期未开始 · 第 2 周",
        week_description(SemesterStatus::BeforeStart, 2, Some("学期未开始"))
    );
    assert_eq!(
        "学期已结束 · 第 20 周",
        week_description(SemesterStatus::AfterEnd, 20, Some("学期已结束"))
    );
}

// ===== 历史胶囊(撤销/重做)退场途中点击失效(ScheduleScreen.kt:724-735) =====

#[test]
fn history_capsule_is_interactive_only_while_target_present() {
    // 目标态可见(含正在进场): 立即可点。
    assert!(history_capsule_interactive(true));
    // 目标态已变为不可见(正在退场淡出途中): 不响应点击, 即使动画还没播完。
    assert!(!history_capsule_interactive(false));
}

#[test]
fn center_full_budget_rounds_measured_text_width_before_summing() {
    // ScheduleScreen.kt:704-709: fullTextWidth 在相加前先 roundToPx() 取整,
    // 常量项(action/8dp/14dp)本身是整数取整不变, 只有实测文字宽会被取整。
    let budget = toolbar_width_budget(36.0, 60.4, 8.0, false, false);
    near(2.0 * 36.0 + 16.0 + 28.0 + 60.0, budget.center_full);
    let budget = toolbar_width_budget(36.0, 60.6, 8.0, false, false);
    near(2.0 * 36.0 + 16.0 + 28.0 + 61.0, budget.center_full);
}

#[test]
fn open_week_click_opens_picker_only_on_actual_week() {
    assert_eq!(WeekLabelClick::OpenPicker, week_label_click(true));
    assert_eq!(WeekLabelClick::JumpToActual, week_label_click(false));
}

// ===== 周导航钳制(ScheduleViewModel.kt:719-724/80-88) =====

#[test]
fn change_week_rejects_out_of_semester_range() {
    assert_eq!(None, change_week(0, 20));
    assert_eq!(None, change_week(-3, 20));
    assert_eq!(None, change_week(21, 20));
    assert_eq!(Some(1), change_week(1, 20));
    assert_eq!(Some(20), change_week(20, 20));
    assert_eq!(Some(7), change_week(7, 20));
}

#[test]
fn with_week_range_clamps_selected_week_to_display_max() {
    assert_eq!(5, clamp_selected_week(5, 20));
    assert_eq!(1, clamp_selected_week(0, 20));
    assert_eq!(20, clamp_selected_week(25, 20));
}

// ===== 页决策(ScheduleWeekPager.kt) =====

#[test]
fn target_page_clamps_into_pager_bounds() {
    assert_eq!(2, week_target_page(3, 10));
    assert_eq!(0, week_target_page(0, 10));
    assert_eq!(9, week_target_page(15, 10));
}

#[test]
fn extra_beyond_viewport_page_only_while_dragging_course() {
    assert_eq!(0, beyond_viewport_page_count(false));
    assert_eq!(1, beyond_viewport_page_count(true));
}

// ===== 浮层周回写(ScheduleFloatWeekEffect:42-54) =====

#[test]
fn dragging_blocks_all_float_week_side_effects() {
    let d = float_week_effect_decision(&FloatWeekEffectInput {
        dragging: true,
        chip_pending: true,
        settled_week: Some(3),
        selected_week: 3,
        active: true,
        card_week: 1,
    });
    assert_eq!(
        FloatWeekEffectDecision {
            clear_chip: false,
            dismiss: false
        },
        d
    );
}

#[test]
fn chip_pending_waits_until_settled_week_matches_selection() {
    // settled 未到选中周(含滚动中 null) → 等待, 不清 chip 不收层。
    for settled in [None, Some(2)] {
        let d = float_week_effect_decision(&FloatWeekEffectInput {
            dragging: false,
            chip_pending: true,
            settled_week: settled,
            selected_week: 3,
            active: true,
            card_week: 1,
        });
        assert_eq!(
            FloatWeekEffectDecision {
                clear_chip: false,
                dismiss: false
            },
            d
        );
    }
}

#[test]
fn chip_pending_consumes_once_settled_and_dismisses_stale_card() {
    let d = float_week_effect_decision(&FloatWeekEffectInput {
        dragging: false,
        chip_pending: true,
        settled_week: Some(3),
        selected_week: 3,
        active: true,
        card_week: 1,
    });
    assert_eq!(
        FloatWeekEffectDecision {
            clear_chip: true,
            dismiss: true
        },
        d
    );
}

#[test]
fn no_chip_pending_dismisses_only_when_card_week_differs() {
    let base = FloatWeekEffectInput {
        dragging: false,
        chip_pending: false,
        settled_week: Some(3),
        selected_week: 3,
        active: true,
        card_week: 1,
    };
    assert_eq!(
        FloatWeekEffectDecision {
            clear_chip: false,
            dismiss: true
        },
        float_week_effect_decision(&base)
    );
    // 同周 → 保留浮层。
    assert_eq!(
        FloatWeekEffectDecision {
            clear_chip: false,
            dismiss: false
        },
        float_week_effect_decision(&FloatWeekEffectInput {
            card_week: 3,
            ..base
        })
    );
    // 非浮起 → 不收层。
    assert_eq!(
        FloatWeekEffectDecision {
            clear_chip: false,
            dismiss: false
        },
        float_week_effect_decision(&FloatWeekEffectInput {
            active: false,
            ..base
        })
    );
}

// ===== UndoManager 注入接缝(core-6 缺口) =====

struct StubUndo {
    undo: bool,
    redo: bool,
}

impl ScheduleUndoSource for StubUndo {
    fn has_undo(&self) -> bool {
        self.undo
    }

    fn has_redo(&self) -> bool {
        self.redo
    }
}

#[test]
fn history_present_is_undo_or_redo_snapshot() {
    assert!(!history_present(&StubUndo {
        undo: false,
        redo: false
    }));
    assert!(history_present(&StubUndo {
        undo: true,
        redo: false
    }));
    assert!(history_present(&StubUndo {
        undo: false,
        redo: true
    }));
    assert!(history_present(&StubUndo {
        undo: true,
        redo: true
    }));
}
