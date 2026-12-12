//! shell-1 底栏四分支决策契约锁 (DESIGN.md 不变量 4)。
//! 基线 b356e2349 ui/nav/SleepyNavHost.kt:642/825-826/904/910/969 +
//! GlasmioChromeBridge.kt:93 (API31 且 LiquidGlass; 桌面 API 门槛换管线成败)。
//! 锁的不变量: 五输入全组合真值表 32 行, 玻璃失败降级不黑屏。

use sleepy_app::shell::nav::{decide_nav_form, NavForm};
use sleepy_core::prefs::store::UiStyle;

/// 全组合真值表: is_compact × portrait × nav_dock × ui_style × glass_available。
/// 期望行为逐行手写 (非从实现反推):
/// - 非 Compact 且横屏 → Rail (与 dock/样式/玻璃无关, 8 行)。
/// - 其余 (Compact 或竖屏) 悬浮 dock: 玻璃样式且管线可用 → GlassDock;
///   否则 (经典, 或玻璃管线失败) → PillNavigationBar。
/// - 其余贴底: 玻璃样式且管线可用 → GlassAttachedNavigationBar;
///   否则 → NavigationBar。
#[test]
fn nav_form_truth_table_all_32_combinations() {
    let mut rows = 0;
    for is_compact in [false, true] {
        for portrait in [false, true] {
            for nav_dock in [false, true] {
                for ui_style in [UiStyle::Classic, UiStyle::LiquidGlass] {
                    for glass_available in [false, true] {
                        let expected = if !is_compact && !portrait {
                            NavForm::Rail
                        } else if nav_dock {
                            if ui_style == UiStyle::LiquidGlass && glass_available {
                                NavForm::GlassDock
                            } else {
                                NavForm::PillNavigationBar
                            }
                        } else if ui_style == UiStyle::LiquidGlass && glass_available {
                            NavForm::GlassAttachedNavigationBar
                        } else {
                            NavForm::NavigationBar
                        };
                        let actual = decide_nav_form(
                            is_compact,
                            portrait,
                            nav_dock,
                            ui_style,
                            glass_available,
                        );
                        assert_eq!(
                            actual, expected,
                            "compact={is_compact} portrait={portrait} dock={nav_dock} \
                             style={ui_style:?} glass={glass_available}"
                        );
                        rows += 1;
                    }
                }
            }
        }
    }
    assert_eq!(rows, 32, "真值表必须覆盖全部 2^5 组合");
}

#[test]
fn rail_branch_ignores_dock_style_and_glass() {
    // :642 非 Compact 横屏优先于一切底栏设置。
    for nav_dock in [false, true] {
        for ui_style in [UiStyle::Classic, UiStyle::LiquidGlass] {
            for glass_available in [false, true] {
                assert_eq!(
                    decide_nav_form(false, false, nav_dock, ui_style, glass_available),
                    NavForm::Rail
                );
            }
        }
    }
}

#[test]
fn portrait_wide_window_never_gets_rail() {
    // :637-640 同学报修回归锁: 平板竖屏宽度虽非 Compact, 竖屏闸仍强制单栏底栏。
    for nav_dock in [false, true] {
        for ui_style in [UiStyle::Classic, UiStyle::LiquidGlass] {
            let form = decide_nav_form(false, true, nav_dock, ui_style, true);
            assert_ne!(form, NavForm::Rail, "dock={nav_dock} style={ui_style:?}");
        }
    }
}

#[test]
fn glass_pipeline_failure_degrades_without_black_screen() {
    // 管线失败: LiquidGlass 用户降级到经典形态, 每个分支都有可用形态。
    assert_eq!(
        decide_nav_form(true, true, true, UiStyle::LiquidGlass, false),
        NavForm::PillNavigationBar
    );
    assert_eq!(
        decide_nav_form(true, true, false, UiStyle::LiquidGlass, false),
        NavForm::NavigationBar
    );
    // Classic 用户不受玻璃管线状态影响。
    for glass_available in [false, true] {
        assert_eq!(
            decide_nav_form(true, true, true, UiStyle::Classic, glass_available),
            NavForm::PillNavigationBar
        );
        assert_eq!(
            decide_nav_form(true, true, false, UiStyle::Classic, glass_available),
            NavForm::NavigationBar
        );
    }
}