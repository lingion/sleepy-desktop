//! desktop-2 金像目标表契约 (DESIGN.md:143-146 验收双轨)。
//! 目标表覆盖双栏/单栏/五形态小窗/主题切换; 截图渲染入口未收口,
//! 本批只锁目标清单与 harness 骨架, 不实现渲染逻辑。

#[path = "../../../tests/golden/targets.rs"]
mod targets;

use std::collections::BTreeSet;
use targets::{golden_targets, GoldenFamily, ThemeVariant, WidgetForm};

#[test]
fn targets_include_dual_and_single_pane() {
    let targets = golden_targets();
    assert!(targets.iter().any(|t| t.id.starts_with("shell/dual_pane/")));
    assert!(targets
        .iter()
        .any(|t| t.id.starts_with("shell/single_pane/")));
}

#[test]
fn targets_include_all_five_widget_families() {
    let targets = golden_targets();
    let forms: BTreeSet<WidgetForm> = targets.iter().filter_map(|t| t.widget_form).collect();
    let expected = [
        WidgetForm::Today,
        WidgetForm::TwoDay,
        WidgetForm::WeekList,
        WidgetForm::WeekView,
        WidgetForm::WeekGrid,
    ]
    .into_iter()
    .collect();
    assert_eq!(forms, expected);
}

#[test]
fn theme_switch_covers_classic_and_glass_light_dark() {
    let targets = golden_targets();
    for family in [GoldenFamily::Shell, GoldenFamily::Widget] {
        for variant in [
            ThemeVariant::ClassicLight,
            ThemeVariant::ClassicDark,
            ThemeVariant::GlassLight,
            ThemeVariant::GlassDark,
        ] {
            assert!(
                targets
                    .iter()
                    .any(|t| t.family == family && t.theme == variant),
                "missing {family:?}/{variant:?}"
            );
        }
    }
}

#[test]
fn ids_are_unique_and_deterministically_sorted() {
    let targets = golden_targets();
    let ids: Vec<&str> = targets.iter().map(|t| t.id).collect();
    let unique: BTreeSet<&str> = ids.iter().copied().collect();
    assert_eq!(ids.len(), unique.len(), "duplicate golden id");
    let mut sorted = ids.clone();
    sorted.sort_unstable();
    assert_eq!(ids, sorted, "target order must be stable sorted");
}

#[test]
fn sizes_are_nonzero_and_seed_is_fixed() {
    for target in golden_targets() {
        assert!(target.width > 0 && target.height > 0, "{}", target.id);
        assert_eq!(target.seed, 1_735_654_321, "{}", target.id);
        assert!(target.id.ends_with(".png"), "{}", target.id);
    }
}

#[test]
fn baseline_path_is_under_tests_golden_baselines() {
    for target in golden_targets() {
        let path = target.baseline_path();
        assert!(path.starts_with("tests/golden/baselines/"));
        assert!(path.ends_with(&target.id));
    }
}

#[test]
fn glass_targets_carry_border_rgb_from_dock_hairline() {
    // 义务6: border.rgb 元数据单点取自 render::golden_meta (dock 发丝真源);
    // 浅色黑发丝 / 深色白发丝, 经典档无发丝。
    for t in golden_targets() {
        let meta = targets::target_meta(&t);
        match t.theme {
            ThemeVariant::GlassLight => {
                assert_eq!(meta.border_rgb8, Some([0, 0, 0]), "{}", t.id)
            }
            ThemeVariant::GlassDark => {
                assert_eq!(meta.border_rgb8, Some([255, 255, 255]), "{}", t.id)
            }
            ThemeVariant::ClassicLight | ThemeVariant::ClassicDark => {
                assert_eq!(meta.border_rgb8, None, "{}", t.id)
            }
        }
    }
}

#[test]
fn widget_targets_carry_16dp_pane_outline_and_theme_growth_direction() {
    // 义务6: 小窗 pane 轮廓 (16dp 四角) 随目标尺寸; 增长方向按 border.rgb
    // 亮度定向 (玻璃浅色主题暗发丝 = 负增长, Ruling 509)。
    for t in golden_targets() {
        let meta = targets::target_meta(&t);
        match t.family {
            GoldenFamily::Widget => {
                let pane = meta.pane_outline.expect("widget pane outline required");
                assert_eq!(pane.width_dp, t.width as f32, "{}", t.id);
                assert_eq!(pane.height_dp, t.height as f32, "{}", t.id);
                assert_eq!(pane.corners_dp, [16.0; 4], "{}", t.id);
            }
            GoldenFamily::Shell => {
                assert!(meta.pane_outline.is_none(), "{}", t.id)
            }
        }
        let expected = match t.theme {
            ThemeVariant::GlassLight => Some(-1),
            ThemeVariant::GlassDark => Some(1),
            ThemeVariant::ClassicLight | ThemeVariant::ClassicDark => None,
        };
        assert_eq!(meta.growth_direction, expected, "{}", t.id);
    }
}

#[test]
fn render_entry_is_explicitly_unwired() {
    // TODO(渲染批收口): glass_host 生产端/widgets 渲染接线在飞;
    // 入口未接线必须显式报错, 禁止伪造空 PNG 当基线。
    let err = targets::capture_via_unwired_entry(&golden_targets()[0]).unwrap_err();
    assert!(err.contains("TODO(render-entry)"));
}
