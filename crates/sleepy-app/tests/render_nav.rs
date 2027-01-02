//! render-1 义务2/8: 壳层导航绘制接线的纯逻辑面。
//! 真源: shell-1 nav.rs 已锁 NavForm 分派; 基线 SleepyNavHost.kt:853-855 /
//! GlasmioChromeBridge.kt:180-184 Dock 实测遮挡语义; glass-3 plan.rs
//! 捕获先行/pane 深度。本测试只锁接线映射, 不测像素。

use egui::{Pos2, Rect};
use sleepy_app::host::dock_inset::DockOverlaySeam;
use sleepy_app::render::nav::{
    dock_glass_plan, floating_dock_estimate, measures_overlay, pill_dock_capsule, pill_dock_fill,
    pill_dock_shadow, report_dock_measurement, tab_label,
};
use sleepy_app::shell::nav::NavForm;
use sleepy_app::shell::tabs::Tab;
use sleepy_glass::pipeline::decide::PipelineTier;

#[test]
fn tab_labels_match_strings_source_order() {
    assert_eq!(tab_label(Tab::Schedule), "课表");
    assert_eq!(tab_label(Tab::Today), "今日");
    assert_eq!(tab_label(Tab::Manage), "课表管理");
    assert_eq!(tab_label(Tab::Mine), "我的");
}

#[test]
fn tab_labels_come_from_the_string_table() {
    use sleepy_app::render::strings::resolve_string;
    for (tab, key) in [
        (Tab::Schedule, "tab_schedule"),
        (Tab::Today, "tab_today"),
        (Tab::Manage, "tab_manage"),
        (Tab::Mine, "tab_mine"),
    ] {
        assert_eq!(tab_label(tab), resolve_string(key), "{key}");
    }
}

#[test]
fn floating_estimates_use_each_control_own_height() {
    // 经典 Pill: capsuleHeight 64 + bottomFloat 12 = 76(shell-1 已锁公式同值)。
    assert_eq!(floating_dock_estimate(NavForm::PillNavigationBar), 76.0);
    // 玻璃 Dock: BAR_HEIGHT 62 + bottomFloat 12 = 74(两控件常量禁合并)。
    assert_eq!(floating_dock_estimate(NavForm::GlassDock), 74.0);
}

#[test]
fn only_overlay_forms_report_measurement() {
    assert!(measures_overlay(NavForm::GlassDock));
    assert!(measures_overlay(NavForm::PillNavigationBar));
    assert!(measures_overlay(NavForm::GlassAttachedNavigationBar));
    assert!(!measures_overlay(NavForm::NavigationBar));
    assert!(!measures_overlay(NavForm::Rail));
}

#[test]
fn measured_overlay_flows_into_seam_and_zero_restores_estimate() {
    let mut seam = DockOverlaySeam::new();
    let rect = Rect::from_min_max(Pos2::new(0.0, 726.0), Pos2::new(420.0, 800.0));
    report_dock_measurement(&mut seam, NavForm::GlassDock, rect);
    assert_eq!(seam.measured_overlay(), 74.0);
    assert_eq!(seam.bottom_inset(), 74.0);
    // Rail/经典贴底不遮挡: 上报 0, 回落到已锁估算 76。
    report_dock_measurement(&mut seam, NavForm::Rail, rect);
    assert_eq!(seam.measured_overlay(), 0.0);
    assert_eq!(seam.bottom_inset(), 76.0);
}

#[test]
fn glass_plan_only_for_glass_forms_with_pipeline() {
    // Full/BlurVibrancy 玻璃形态: 捕获先行 + pane 深度 0 请求。
    let (capture, pane) = dock_glass_plan(NavForm::GlassDock, Some(PipelineTier::Full)).unwrap();
    assert_eq!(capture.id, pane.source);
    assert_eq!(pane.depth, 0.0);
    assert!(dock_glass_plan(
        NavForm::GlassAttachedNavigationBar,
        Some(PipelineTier::BlurVibrancy)
    )
    .is_some());
    // TintOnly 纯 CPU 档/缺渲染器/经典形态: 无 pane 请求。
    assert!(dock_glass_plan(NavForm::GlassDock, Some(PipelineTier::TintOnly)).is_none());
    assert!(dock_glass_plan(NavForm::GlassDock, None).is_none());
    assert!(dock_glass_plan(NavForm::PillNavigationBar, Some(PipelineTier::Full)).is_none());
    assert!(dock_glass_plan(NavForm::Rail, Some(PipelineTier::Full)).is_none());
}

#[test]
fn glass_plan_passes_plan_frame_validation() {
    use sleepy_app::glass_host::plan::plan_frame;
    let (capture, pane) = dock_glass_plan(NavForm::GlassDock, Some(PipelineTier::Full)).unwrap();
    let steps = plan_frame(&[capture], &[pane]).expect("捕获先行 + 深度序必须通过 plan_frame");
    assert_eq!(steps.len(), 2);
} // ==================== 修复轮 P2-6: Rail 合成项竖跑道胶囊 ====================

mod rail_combined_fix {
    //! 基线 SleepyNavHost.kt:1055-1121 CombinedRailItem:
    //! 外 padding(h8,v4); 内 Column width56 clip RoundedCornerShape(percent=50)
    //! bg selected?primaryContainer:Transparent padding(vertical4);
    //! 上下 Box28 Icon22; HorizontalDivider padding(h10) thickness0.5
    //! onSurfaceVariant@hairline; 图标色 selected?onPrimaryContainer:onSurfaceVariant;
    //! 下半 Box TopEnd 7dp primary 圆点; 无 label。图标资源缺位画占位,
    //! 资源批进报告第四节记档。
    use egui::{Context, RawInput, Shape};
    use sleepy_app::render::nav::{show_rail, NavStyle};
    use sleepy_app::shell::tabs::Tab;
    use sleepy_app::theme::fonts::install_fonts;
    use sleepy_app::theme::palette::light_scheme;

    struct Rec {
        rects: Vec<(egui::Rect, egui::Color32, u8)>,
        lines: Vec<([egui::Pos2; 2], egui::Stroke)>,
        circles: Vec<(egui::Pos2, f32, egui::Color32)>,
        texts: Vec<String>,
        meshes: Vec<std::sync::Arc<egui::epaint::Mesh>>,
    }

    fn record(current: Tab, update_dot: bool) -> Rec {
        let ctx = Context::default();
        install_fonts(&ctx);
        let style = NavStyle {
            scheme: light_scheme(),
            tier: None,
            locale: "zh",
        };
        let input = RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(96.0, 800.0),
            )),
            ..Default::default()
        };
        let rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(96.0, 800.0));
        let mut output = ctx.run_ui(input, |ui| {
            show_rail(ui, rect, current, update_dot, &style);
        });
        output.textures_delta.clear();
        let mut rec = Rec {
            rects: Vec::new(),
            lines: Vec::new(),
            circles: Vec::new(),
            texts: Vec::new(),
            meshes: Vec::new(),
        };
        for clipped in &output.shapes {
            match &clipped.shape {
                Shape::Rect(r) => rec.rects.push((r.rect, r.fill, r.corner_radius.nw)),
                Shape::LineSegment { points, stroke } => rec.lines.push((*points, *stroke)),
                Shape::Circle(c) => rec.circles.push((c.center, c.radius, c.fill)),
                Shape::Text(t) => rec.texts.push(t.galley.job.text.clone()),
                Shape::Mesh(m) => rec.meshes.push(m.clone()),
                _ => {}
            }
        }
        rec
    }

    #[test]
    fn combined_item_is_56_wide_half_round_capsule_with_primary_container() {
        let scheme = light_scheme();
        let rec = record(Tab::Manage, false);
        let capsule = rec
            .rects
            .iter()
            .find(|(_, f, _)| *f == scheme.primary_container)
            .expect("合成项选中整组 primaryContainer 胶囊");
        assert!(
            (capsule.0.width() - 56.0).abs() < 0.5,
            "内胶囊宽 56dp, 实际 {}",
            capsule.0.width()
        );
        // percent=50 圆角 = 短边一半(竖胶囊 → 宽/2=28)。
        assert_eq!(
            28, capsule.2,
            "RoundedCornerShape(percent=50) 圆角应为短边一半"
        );
        // 高 = v4 + Box28 + divider0.5 + Box28 + v4 = 64.5。
        assert!(
            (capsule.0.height() - 64.5).abs() < 0.6,
            "胶囊高 4+28+0.5+28+4=64.5, 实际 {}",
            capsule.0.height()
        );
        // 无 label: 合成项不画 tab 文字(普通两项仍有)。
        assert!(
            !rec.texts.iter().any(|t| t == "课表管理"),
            "合成项无 label, 不应画从 tab 文字"
        );
        assert!(rec.texts.iter().any(|t| t == "今日"), "普通项保留标签");
        assert!(rec.texts.iter().any(|t| t == "我的"), "普通项保留标签");
    }

    #[test]
    fn combined_item_divider_is_hairline_05_inset_10() {
        let scheme = light_scheme();
        let rec = record(Tab::Manage, false);
        let capsule = rec
            .rects
            .iter()
            .find(|(_, f, _)| *f == scheme.primary_container)
            .unwrap()
            .0;
        let expected_color = sleepy_app::render::theme::with_alpha(scheme.on_surface_variant, 0.3);
        let divider = rec
            .lines
            .iter()
            .find(|(_, s)| s.color == expected_color)
            .expect("中线分隔 onSurfaceVariant@hairline");
        assert!(
            (divider.1.width - 0.5).abs() < 0.01,
            "divider thickness 0.5dp"
        );
        let [a, b] = divider.0;
        assert!((a.y - b.y).abs() < 0.01, "水平分隔线");
        assert!(
            (a.x - (capsule.left() + 10.0)).abs() < 0.5,
            "divider 左缩进 10dp"
        );
        assert!(
            (b.x - (capsule.right() - 10.0)).abs() < 0.5,
            "divider 右缩进 10dp"
        );
        // 中线在胶囊竖直中点(上下两半各 28+v4 对称)。
        assert!(
            (a.y - capsule.center().y).abs() < 0.5,
            "divider 位于胶囊竖直中线"
        );
    }

    #[test]
    fn combined_item_icon_slots_28_and_update_dot_7_at_bottom_slot_top_end() {
        let scheme = light_scheme();
        let rec = record(Tab::Mine, true);
        let capsule = rec
            .rects
            .iter()
            .find(|(_, f, _)| *f == scheme.primary_container)
            .unwrap()
            .0;
        // 资源批断言重写: 占位方框换真图标 Mesh(基线 :1099 scheduleIcon /
        // :1110 tabIcon 各 22dp, MainActivity.kt:238-241 实体,
        // tint selected=onPrimaryContainer :1071-1075)。
        let meshes: Vec<_> = rec
            .meshes
            .iter()
            .filter(|m| capsule.expand(1.0).contains_rect(m.calc_bounds()))
            .collect();
        assert_eq!(2, meshes.len(), "上下两个 22dp 真图标 Mesh");
        let tint = scheme.on_primary_container;
        let top_slot = egui::Rect::from_center_size(
            egui::pos2(capsule.center().x, capsule.top() + 18.0),
            egui::vec2(22.0, 22.0),
        );
        let bottom_slot = egui::Rect::from_center_size(
            egui::pos2(capsule.center().x, capsule.bottom() - 18.0),
            egui::vec2(22.0, 22.0),
        );
        // 上=课表 CalendarMonth, 下=从 tab(Tab::Mine → Person): 与库直算
        // Mesh 全等(顶点数+包围盒)锁图标实体与 22dp 槽位。
        let expected_top = sleepy_app::render::icons::icon_mesh(
            &sleepy_app::render::icons::CALENDAR_MONTH_TAB,
            top_slot,
            tint,
        );
        let expected_bottom = sleepy_app::render::icons::icon_mesh(
            &sleepy_app::render::icons::PERSON_OUTLINED,
            bottom_slot,
            tint,
        );
        for (mesh, expected, slot) in [
            (meshes[0], &expected_top, top_slot),
            (meshes[1], &expected_bottom, bottom_slot),
        ] {
            assert_eq!(
                mesh.vertices.len(),
                expected.vertices.len(),
                "图标实体顶点数对位库直算"
            );
            assert_eq!(
                mesh.indices.len(),
                expected.indices.len(),
                "图标实体三角形数对位库直算"
            );
            let b = mesh.calc_bounds();
            let eb = expected.calc_bounds();
            assert!(
                (b.center().x - eb.center().x).abs() < 0.01
                    && (b.center().y - eb.center().y).abs() < 0.01,
                "图标包围盒中心对位"
            );
            // P1-1 修复: 尺寸硬锁(与 main.rs click_copy_icon 同口径 0.5dp)。
            // 顶点数/中心均缩放不变, 缺此两条则槽位 22→20/28dp 回归测不出。
            assert!(
                (b.width() - eb.width()).abs() <= 0.5,
                "图标墨迹宽对位 22dp 槽期望宽 {}",
                eb.width()
            );
            assert!(
                (b.height() - eb.height()).abs() <= 0.5,
                "图标墨迹高对位 22dp 槽期望高 {}",
                eb.height()
            );
            assert!(slot.expand(0.01).contains_rect(b), "图标落在 22dp 槽内");
            assert!(
                {
                    let mut has_opaque = false;
                    let ok = mesh.vertices.iter().all(|v| {
                        if v.color.a() == 0 {
                            true
                        } else {
                            has_opaque = true;
                            v.color == tint
                        }
                    });
                    has_opaque && ok
                },
                "tint onPrimaryContainer 单色"
            );
        }
        // P3-1 修复: 原"top_slot 中心 vs 自建同表达式"恒真行删除; 槽位
        // 竖直位置由上方 meshes[0] 包围盒中心对 expected_top(以胶囊顶+18
        // 构造)的比较锁住, 是对生产输出的断言。
        // 更新红点: 7dp 直径 → 半径 3.5, primary, 下半 Box28 TopEnd。
        let dot = rec
            .circles
            .iter()
            .find(|(_, r, f)| (*r - 3.5).abs() < 0.01 && *f == scheme.primary)
            .expect("7dp primary 更新圆点");
        let bottom_box = egui::Rect::from_center_size(
            egui::pos2(capsule.center().x, capsule.bottom() - 4.0 - 14.0),
            egui::vec2(28.0, 28.0),
        );
        assert!(
            (dot.0.x - (bottom_box.right() - 3.5)).abs() < 0.6,
            "红点贴下半 Box 右缘"
        );
        assert!(
            (dot.0.y - (bottom_box.top() + 3.5)).abs() < 0.6,
            "红点贴下半 Box 顶缘"
        );
    }
}

fn dock_bar(width: f32) -> Rect {
    // 宿主 bar rect: 胶囊高 64 + bottomFloat 12。
    Rect::from_min_size(Pos2::new(10.0, 500.0), egui::vec2(width, 76.0))
}

#[test]
fn pill_dock_capsule_is_fixed_width_centered_capsule() {
    let bar = dock_bar(1280.0);
    let capsule = pill_dock_capsule(bar, 4);
    // 56×4 座位 + 4×3 间距 + 8×2 内边距。
    assert_eq!(capsule.width(), 252.0);
    assert_eq!(capsule.height(), 64.0);
    assert_eq!(capsule.center().x, bar.center().x);
    // 胶囊底边悬于 bar 底之上 bottomFloat=12。
    assert_eq!(capsule.bottom(), bar.bottom() - 12.0);
}

#[test]
fn pill_dock_capsule_width_follows_tab_count() {
    let bar = dock_bar(1280.0);
    assert_eq!(
        pill_dock_capsule(bar, 3).width(),
        56.0 * 3.0 + 4.0 * 2.0 + 16.0
    );
    assert_eq!(pill_dock_capsule(bar, 1).width(), 56.0 + 16.0);
}

#[test]
fn pill_dock_capsule_never_exceeds_bar_width() {
    let bar = dock_bar(200.0);
    let capsule = pill_dock_capsule(bar, 4);
    assert!(capsule.width() <= bar.width());
    assert_eq!(capsule.center().x, bar.center().x);
}

#[test]
fn pill_dock_fill_is_translucent_surface_container() {
    let fill = pill_dock_fill(egui::Color32::from_rgb(230, 224, 233));
    assert_eq!(fill.a(), 219); // alpha 0.86
}

#[test]
fn pill_dock_shadow_is_elevation_12_black() {
    let shadow = pill_dock_shadow();
    assert_eq!(shadow.blur, 12);
    assert_eq!(shadow.color.r(), 0);
    assert_eq!(shadow.color.g(), 0);
    assert_eq!(shadow.color.b(), 0);
    assert!(shadow.color.a() > 0);
}

fn dock_capsule_for(count: usize) -> Rect {
    let bar = Rect::from_min_size(Pos2::new(0.0, 0.0), egui::Vec2::new(400.0, 100.0));
    sleepy_app::render::nav::pill_dock_capsule(bar, count)
}

#[test]
fn pill_dock_seats_are_56_by_64_spaced_4_inside_inner_pad() {
    let capsule = dock_capsule_for(4);
    let seats = sleepy_app::render::nav::pill_dock_seat_rects(capsule, 4);
    assert_eq!(seats.len(), 4);
    for seat in &seats {
        assert_eq!(seat.width(), 56.0);
        assert_eq!(seat.height(), 64.0);
        assert_eq!(seat.top(), capsule.top());
    }
    for pair in seats.windows(2) {
        assert_eq!(pair[1].left() - pair[0].right(), 4.0);
    }
    assert_eq!(seats[0].left(), capsule.left() + 8.0);
    assert_eq!(seats[3].right(), capsule.right() - 8.0);
}

#[test]
fn pill_dock_thumb_is_56_by_52_starting_6_below_seat_top() {
    let capsule = dock_capsule_for(4);
    let seat = sleepy_app::render::nav::pill_dock_seat_rects(capsule, 4)[2];
    let thumb = sleepy_app::render::nav::pill_dock_thumb_rect(seat);
    assert_eq!(thumb.width(), 56.0);
    assert_eq!(thumb.height(), 52.0);
    assert_eq!(thumb.left(), seat.left());
    assert_eq!(thumb.top(), seat.top() + 6.0);
}

#[test]
fn pill_dock_item_stacks_24_icon_2_gap_label_centered_in_seat() {
    let capsule = dock_capsule_for(4);
    let seat = sleepy_app::render::nav::pill_dock_seat_rects(capsule, 4)[1];
    let (icon, label) = sleepy_app::render::nav::pill_dock_item_geometry(seat);
    assert_eq!(icon.size(), egui::Vec2::splat(24.0));
    assert_eq!(icon.center().x, seat.center().x);
    assert_eq!(icon.top(), seat.top() + 12.0);
    assert_eq!(label.x, seat.center().x);
    assert_eq!(label.y, icon.bottom() + 2.0 + 7.0);
}

/// 基线 tab 文案走 stringResource(tab.labelRes), 随语言变化;
/// 桌面导航同样按偏好语言取 values-en / es / ja / zh-rTW 的原文。
#[test]
fn tab_labels_follow_the_selected_locale() {
    use sleepy_app::render::nav::tab_label_localized;
    let want: [(&str, [&str; 4]); 5] = [
        ("zh-CN", ["课表", "今日", "课表管理", "我的"]),
        ("en", ["Schedule", "Today", "Manage", "Me"]),
        ("es", ["Horario", "Hoy", "Gestionar", "Ajustes"]),
        ("ja", ["時間割", "今日", "管理", "マイ"]),
        ("zh-TW", ["課表", "今日", "課表管理", "我的"]),
    ];
    for (locale, labels) in want {
        for (tab, label) in [Tab::Schedule, Tab::Today, Tab::Manage, Tab::Mine]
            .into_iter()
            .zip(labels)
        {
            assert_eq!(tab_label_localized(tab, locale), label, "{locale} {tab:?}");
        }
    }
}

#[test]
fn nav_style_locale_tag_is_canonical() {
    use sleepy_app::render::nav::NavStyle;
    use sleepy_app::theme::palette::light_scheme;
    let base = NavStyle {
        scheme: light_scheme(),
        tier: None,
        locale: "zh",
    };
    for (input, tag) in [
        ("en", "en"),
        ("en-US", "en"),
        ("es-MX", "es"),
        ("ja-JP", "ja"),
        ("zh_TW", "zh-TW"),
        ("zh-Hant", "zh-TW"),
        ("zh-CN", "zh"),
        ("", "zh"),
        ("fr", "zh"),
    ] {
        assert_eq!(base.with_locale(input).locale, tag, "{input}");
    }
}

// GlassAttachedNavigationBar 背板装配(GlassOverlays.kt:413-420
// NativeGlassSheetTopSectionShape + GlassControlModifier.kt:136 role=Sheet
// blur 覆写): 角半径 TL/TR=36dp、BR/BL=0dp, 水平各收 8dp, 垂直不收;
// 浅色 blur 覆写为 10.0, 深色沿用 LiquidGlassStyle.sheet(true) 原值 12.0。
#[test]
fn attached_nav_backing_matches_sheet_top_section_shape() {
    use egui::{Pos2, Rect};
    use sleepy_app::render::nav::glass_attached_nav_backing;
    use sleepy_glass::pipeline::decide::PipelineTier;

    let bar_rect = Rect::from_min_max(Pos2::new(0.0, 726.0), Pos2::new(420.0, 806.0));
    let light = glass_attached_nav_backing(bar_rect, false, 1.0, PipelineTier::Full);
    assert_eq!(light.rect_dp.min, Pos2::new(8.0, 726.0));
    assert_eq!(light.rect_dp.max, Pos2::new(412.0, 806.0));
    assert_eq!(light.uniforms.u_corners, [36.0, 36.0, 0.0, 0.0]);
    assert_eq!(light.fallback.corners, [36.0, 36.0, 0.0, 0.0]);
    // u_shape = [w, h, bevel, blur(dp)]; role=Sheet 浅色覆写 blur=10.0。
    assert_eq!(light.uniforms.u_shape[3], 10.0);

    let dark = glass_attached_nav_backing(bar_rect, true, 1.0, PipelineTier::Full);
    // 深色不覆写, 沿用 LiquidGlassStyle::sheet(true) 的 blur=12.0。
    assert_eq!(dark.uniforms.u_shape[3], 12.0);
}

// TintOnly 不是本函数的闸(闸在 glass_pipeline_available/show_bottom_nav 调
// 用侧); 本函数本身对三档都应产出确定的 fallback(供 BlurVibrancy 消费),
// 回归 Full/BlurVibrancy 两档 uniforms/fallback 各自非零初始化。
#[test]
fn attached_nav_backing_blur_vibrancy_tier_reuses_same_shape() {
    use egui::{Pos2, Rect};
    use sleepy_app::render::nav::glass_attached_nav_backing;
    use sleepy_glass::pipeline::decide::PipelineTier;

    let bar_rect = Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(360.0, 80.0));
    let backing = glass_attached_nav_backing(bar_rect, false, 2.0, PipelineTier::BlurVibrancy);
    assert_eq!(backing.rect_dp.width(), 344.0);
    assert_eq!(backing.rect_dp.height(), 80.0);
    assert_eq!(backing.fallback.corners, [36.0, 36.0, 0.0, 0.0]);
}

mod lens_motion {
    use super::*;
    use egui::{Color32, Context, Event, PointerButton, RawInput, Shape, ViewportId};
    use sleepy_app::glass_host::dock_frame::dock_lens_shadow;
    use sleepy_app::render::nav::motion::LensMotion;
    use sleepy_app::render::nav::{assemble_dock_frame, show_bottom_nav, DockFrameInput, NavStyle};
    use sleepy_app::theme::{
        fonts::install_fonts,
        palette::{dark_scheme, light_scheme},
    };
    use sleepy_glass::material::LiquidGlassGlow;
    use std::time::Duration;

    #[test]
    fn lift_uses_android_250ms_spring_and_release_gate_then_stops() {
        let mut motion = LensMotion::new(0.0);
        assert!(!motion.needs_frame());
        motion.advance(0.0, Some(0.0), 30.0, true);
        assert_eq!(motion.lift(), 0.0, "按下帧不能预支旧帧时间");
        motion.advance(0.0, Some(0.0), 0.05, true);
        // 临界阻尼解析值：1 - (1 + omega*t) * exp(-omega*t)。
        assert!((motion.lift() - 0.357_74).abs() < 0.000_01);
        motion.advance(0.0, None, 0.0, true);
        let released = motion.lift();
        motion.advance(0.0, None, 0.05, true);
        assert!(motion.lift() > released, "松手后须先升到 LIFT_SNAP");
        for _ in 0..200 {
            motion.advance(0.0, None, 0.05, true);
        }
        assert_eq!(motion.lift(), 0.0);
        assert_eq!(motion.position(), 0.0);
        assert!(!motion.needs_frame());
    }

    #[test]
    fn lift_clamps_frame_gaps_and_disabled_animation_finishes_immediately() {
        let mut a = LensMotion::new(0.0);
        a.advance(0.0, Some(1.0), 0.0, true);
        let mut b = a.clone();
        a.advance(0.0, Some(1.0), 30.0, true);
        b.advance(0.0, Some(1.0), 0.05, true);
        assert_eq!(a.lift(), b.lift());
        assert_eq!(a.position(), b.position());
        a.advance(1.0, Some(1.0), 0.0, false);
        assert_eq!(a.lift(), 1.0);
        assert_eq!(a.position(), 1.0);
        assert!(!a.needs_frame());
        a.advance(1.0, None, 0.0, false);
        assert_eq!(a.lift(), 0.0);
        assert!(!a.needs_frame());
    }

    #[test]
    fn lens_shadow_has_android_alpha_offset_and_independent_blur() {
        let mut input = DockFrameInput {
            carrier_rect: Rect::from_min_size(egui::pos2(20.0, 500.0), egui::vec2(378.0, 86.0)),
            density: 2.0,
            count: 4,
            position: 1.0,
            lift: 0.5,
            jelly: 0.0,
            stretch_y: None,
            glow: LiquidGlassGlow::NONE,
            scheme: light_scheme(),
            dark: false,
            tier: PipelineTier::Full,
        };
        for (dark, alpha) in [(false, 22), (true, 44)] {
            input.dark = dark;
            let frame = assemble_dock_frame(&input);
            let shadow = dock_lens_shadow(&input, &frame).unwrap();
            let origin = sleepy_app::render::nav::lens_carrier_origin_px(
                &input,
                frame.layout,
                frame.lens_rect,
            );
            assert_eq!(shadow.fill, Color32::from_black_alpha(alpha));
            assert_eq!(shadow.blur_width, 8.0);
            assert_eq!(
                shadow.rect.top(),
                input.carrier_rect.top() + origin[1] / 2.0 + 4.0
            );
            assert_eq!(shadow.rect.width(), frame.lens_rect.width());
        }
        input.lift = 0.0;
        assert!(dock_lens_shadow(&input, &assemble_dock_frame(&input)).is_none());
    }

    fn draw(ctx: &Context, frame: usize, events: Vec<Event>) -> egui::FullOutput {
        draw_themed(ctx, frame, events, false, 1.0)
    }

    fn draw_themed(
        ctx: &Context,
        frame: usize,
        events: Vec<Event>,
        dark: bool,
        opacity: f32,
    ) -> egui::FullOutput {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(420.0, 800.0))),
            time: Some(frame as f64 * 0.05),
            predicted_dt: 0.05,
            events,
            ..Default::default()
        };
        let style = NavStyle {
            scheme: if dark { dark_scheme() } else { light_scheme() },
            tier: Some(PipelineTier::Full),
            locale: "zh",
        };
        let mut output = ctx.run_ui(input, |ui| {
            // main.rs 通过 ui.set_style 注入主题，不能依赖 Context 的默认深色。
            ui.visuals_mut().dark_mode = dark;
            ui.set_opacity(opacity);
            show_bottom_nav(
                ui,
                Rect::from_min_size(egui::pos2(0.0, 500.0), egui::vec2(420.0, 74.0)),
                NavForm::GlassDock,
                Tab::Schedule,
                false,
                false,
                &style,
            );
        });
        output.textures_delta.clear();
        output
    }

    fn dock_shadow(output: &egui::FullOutput) -> Option<&egui::epaint::RectShape> {
        let mut shadows = output
            .shapes
            .windows(2)
            .enumerate()
            .filter_map(|(index, pair)| match (&pair[0].shape, &pair[1].shape) {
                (Shape::Rect(shadow), Shape::Callback(lens))
                    if shadow.blur_width == 8.0
                        && output.shapes[..index].iter().any(|clipped| {
                            matches!(
                                &clipped.shape,
                                Shape::Callback(platter) if platter.rect == lens.rect
                            )
                        }) =>
                {
                    Some(shadow)
                }
                _ => None,
            });
        let shadow = shadows.next();
        assert!(
            shadows.next().is_none(),
            "镜片两段 callback 之间只能有一份投影"
        );
        shadow
    }

    fn button(pressed: bool) -> Vec<Event> {
        let pos = egui::pos2(60.0, 542.0);
        vec![
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            },
        ]
    }

    fn contains_text(shape: &Shape) -> bool {
        match shape {
            Shape::Text(_) => true,
            Shape::Vec(shapes) => shapes.iter().any(contains_text),
            _ => false,
        }
    }

    #[test]
    fn glass_dock_production_press_draws_shadow_between_passes_and_settles() {
        let ctx = Context::default();
        install_fonts(&ctx);
        let _ = draw(&ctx, 0, vec![]);
        let _ = draw(&ctx, 1, button(true));
        let middle = draw(&ctx, 2, vec![]);
        let end = &middle.shapes[middle.shapes.len() - 2..];
        let Shape::Rect(shadow) = &end[0].shape else {
            panic!("缺少独立镜片阴影")
        };
        assert_eq!(shadow.fill, Color32::from_black_alpha(16));
        assert_eq!(shadow.blur_width, 8.0);
        assert!(matches!(end[1].shape, Shape::Callback(_)));
        assert_eq!(dock_shadow(&middle), Some(shadow));
        let first_callback = middle
            .shapes
            .iter()
            .position(|s| matches!(s.shape, Shape::Callback(_)))
            .expect("缺少底盘 callback");
        let first_text = middle
            .shapes
            .iter()
            .position(|s| contains_text(&s.shape))
            .expect("缺少标签文字");
        assert!(first_callback < first_text);
        let _ = draw(&ctx, 3, button(false));
        let mut final_frame = draw(&ctx, 4, vec![]);
        for frame in 5..200 {
            final_frame = draw(&ctx, frame, vec![]);
        }
        assert_eq!(
            final_frame
                .shapes
                .iter()
                .filter(|s| matches!(s.shape, Shape::Callback(_)))
                .count(),
            2
        );
        assert!(final_frame.viewport_output[&ViewportId::ROOT].repaint_delay > Duration::ZERO);
    }

    #[test]
    fn glass_dock_disabled_animation_jumps_to_shadow_terminal_and_stops_repainting() {
        let ctx = Context::default();
        install_fonts(&ctx);
        ctx.all_styles_mut(|style| style.animation_time = 0.0);
        let _ = draw(&ctx, 0, vec![]);
        let pressed = draw(&ctx, 1, button(true));
        let shadow = dock_shadow(&pressed).expect("按下帧缺少镜片独立阴影");
        assert_eq!(shadow.blur_width, 8.0);
        assert_eq!(shadow.fill, Color32::from_black_alpha(45));
        let _ = draw(&ctx, 2, button(false));
        let mut settled = draw(&ctx, 3, vec![]);
        for frame in 4..10 {
            settled = draw(&ctx, frame, vec![]);
        }
        assert!(!settled
            .shapes
            .iter()
            .any(|s| matches!(&s.shape, Shape::Rect(r) if r.blur_width == 8.0)));
        assert!(settled.viewport_output[&ViewportId::ROOT].repaint_delay > Duration::ZERO);
    }

    #[test]
    fn glass_dock_shadow_uses_local_theme_and_painter_opacity() {
        for (dark, terminal_alpha, faded_alpha) in [(false, 45, 23), (true, 89, 45)] {
            for (opacity, alpha) in [(1.0, terminal_alpha), (0.5, faded_alpha)] {
                let ctx = Context::default();
                install_fonts(&ctx);
                ctx.set_theme(egui::Theme::from_dark_mode(!dark));
                ctx.all_styles_mut(|style| style.animation_time = 0.0);
                assert_ne!(ctx.global_style().visuals.dark_mode, dark);
                let _ = draw_themed(&ctx, 0, vec![], dark, opacity);
                let pressed = draw_themed(&ctx, 1, button(true), dark, opacity);
                let shadow = dock_shadow(&pressed).expect("零时长按压必须绘制镜片投影");
                assert_eq!(shadow.fill, Color32::from_black_alpha(alpha));
                assert_eq!(shadow.blur_width, 8.0);
                // 420dp 载体：span=412、pitch=101、lens=109；lift=1 后为 125×70。
                // 左边为 4+4-12，顶部为 500+12+4-8，再加 8dp 阴影偏移。
                assert_eq!(
                    shadow.rect,
                    Rect::from_min_max(egui::pos2(-4.0, 516.0), egui::pos2(121.0, 586.0))
                );
                let released = draw_themed(&ctx, 2, button(false), dark, opacity);
                assert!(dock_shadow(&released).is_none());
            }
        }
    }
}

mod icon_motion {
    use super::*;
    use egui::{Context, RawInput, Shape, ViewportId};
    use sleepy_app::render::nav::motion::{
        animated_icon_shape, fast_out_slow_in, part_transform, IconMotion, IconPhase, PartTransform,
    };
    use sleepy_app::render::nav::{show_bottom_nav, show_rail, NavStyle};
    use sleepy_app::theme::{fonts::install_fonts, palette::light_scheme};
    use std::time::Duration;

    #[test]
    fn icon_keyframes_have_numeric_midpoints_and_exact_150ms_terminals() {
        assert!((fast_out_slow_in(0.5) - 0.775_561_3).abs() < 0.000_01);
        let mut page = IconMotion::new(Tab::Today);
        page.advance(Tab::Schedule, 0.0, true);
        assert_eq!(page.phase(Tab::Schedule).pulse, 0.0);
        page.advance(Tab::Schedule, 0.025, true);
        assert!((page.phase(Tab::Schedule).pulse - 0.5).abs() < 0.000_01);
        page.advance(Tab::Schedule, 0.025, true);
        assert!((page.phase(Tab::Schedule).pulse - 1.0).abs() < 0.000_01);
        page.advance(Tab::Schedule, 0.05, true);
        assert!((page.phase(Tab::Schedule).pulse - 0.224_438_7).abs() < 0.000_01);
        page.advance(Tab::Schedule, 0.05, true);
        assert_eq!(page.phase(Tab::Schedule), IconPhase::default());
        assert!(!page.needs_frame());
        for tab in [Tab::Today, Tab::Mine, Tab::Manage] {
            let mut motion = IconMotion::new(Tab::Schedule);
            motion.advance(tab, 0.0, true);
            for _ in 0..3 {
                motion.advance(tab, 0.025, true);
            }
            let middle = motion.phase(tab);
            if tab == Tab::Manage {
                assert!(
                    (middle.spin_rad - std::f32::consts::FRAC_PI_2 * 0.775_561_3).abs() < 0.000_01
                );
            } else {
                assert!((middle.pulse - 0.224_438_7).abs() < 0.000_01);
            }
            for _ in 0..3 {
                motion.advance(tab, 0.025, true);
            }
            assert_eq!(motion.phase(tab).pulse, 0.0);
            assert_eq!(
                motion.phase(tab).spin_rad,
                if tab == Tab::Manage {
                    std::f32::consts::FRAC_PI_2
                } else {
                    0.0
                }
            );
            assert!(!motion.needs_frame());
        }
    }

    #[test]
    fn icon_parts_follow_android_stagger_pop_and_head_pivots() {
        let half = IconPhase {
            pulse: 0.5,
            spin_rad: 0.0,
        };
        assert_eq!(
            part_transform(Tab::Schedule, 0, half),
            PartTransform::default()
        );
        assert!((part_transform(Tab::Schedule, 1, half).scale[0] - 0.68).abs() < 0.000_01);
        let last = part_transform(Tab::Schedule, 6, half);
        assert!((last.scale[0] - 0.256_666_7).abs() < 0.000_01);
        assert!((last.alpha - 0.416_666_7).abs() < 0.000_01);
        assert!((part_transform(Tab::Today, 1, half).scale[0] - 0.85).abs() < 0.000_01);
        let head = part_transform(
            Tab::Mine,
            0,
            IconPhase {
                pulse: 0.875,
                spin_rad: 0.0,
            },
        );
        assert!((head.rotation_rad.to_degrees() - 15.75).abs() < 0.000_01);
        assert!((head.translation[0] - 1.05).abs() < 0.000_01);
        assert_eq!(part_transform(Tab::Mine, 1, half), PartTransform::default());
        assert!((part_transform(Tab::Manage, 1, half).scale[0] - 1.12).abs() < 0.000_01);
    }

    #[test]
    fn icon_mesh_moves_the_head_about_android_pivot_and_keeps_body_stable() {
        let rect = Rect::from_min_size(egui::pos2(40.0, 80.0), egui::vec2(24.0, 24.0));
        for density in [1.0, 2.0] {
            let shape = |pulse| {
                let Shape::Vec(parts) = animated_icon_shape(
                    Tab::Mine,
                    rect,
                    egui::Color32::BLACK,
                    IconPhase {
                        pulse,
                        spin_rad: 0.0,
                    },
                    density,
                )
                .unwrap() else {
                    panic!("缺少人头和身体部件")
                };
                parts
            };
            let rest = shape(1.0);
            let moving = shape(0.875);
            assert_eq!(rest[1], moving[1], "身体不得跟随人头摇摆");
            let (Shape::Mesh(before), Shape::Mesh(after)) = (&rest[0], &moving[0]) else {
                panic!("缺少人头网格")
            };
            assert!(!before.vertices.is_empty());
            assert_eq!(before.vertices.len(), after.vertices.len());
            // NavIconParts.kt:118-120、174：pivot=(12,10)，此相位转 15.75°、右移 1.05。
            let pivot = egui::pos2(52.0, 90.0);
            let (sin, cos) = 15.75_f32.to_radians().sin_cos();
            for (a, b) in before.vertices.iter().zip(&after.vertices) {
                let v = a.pos - pivot;
                let expected =
                    pivot + egui::vec2(v.x * cos - v.y * sin + 1.05, v.x * sin + v.y * cos);
                assert!((b.pos - expected).length() < 0.000_02);
            }
        }
    }

    #[test]
    fn icon_cold_start_coalescing_frame_clamp_and_zero_duration_are_stable() {
        let mut motion = IconMotion::new(Tab::Schedule);
        motion.advance(Tab::Schedule, 0.05, true);
        assert!(!motion.needs_frame());
        motion.advance(Tab::Today, 0.0, true);
        motion.advance(Tab::Today, 0.025, true);
        let phase = motion.phase(Tab::Today);
        motion.advance(Tab::Mine, 0.0, true);
        motion.advance(Tab::Today, 0.0, true);
        assert_eq!(motion.phase(Tab::Today), phase, "重选不能重置在飞脉冲");
        let mut capped = motion.clone();
        motion.advance(Tab::Today, 30.0, true);
        capped.advance(Tab::Today, 0.05, true);
        assert_eq!(motion.phase(Tab::Today), capped.phase(Tab::Today));
        motion.advance(Tab::Manage, 0.0, false);
        assert_eq!(
            motion.phase(Tab::Manage).spin_rad,
            std::f32::consts::FRAC_PI_2
        );
        for tab in [Tab::Schedule, Tab::Today, Tab::Mine] {
            assert_eq!(motion.phase(tab), IconPhase::default());
            assert!(animated_icon_shape(
                tab,
                Rect::from_min_size(Pos2::ZERO, egui::vec2(24.0, 24.0)),
                egui::Color32::BLACK,
                motion.phase(tab),
                1.0,
            )
            .is_none());
        }
        assert!(!motion.needs_frame());
    }

    #[test]
    fn gear_hold_uses_critical_spring_and_release_freezes_without_repaint() {
        let mut motion = IconMotion::new(Tab::Schedule);
        motion.set_pressed(Tab::Manage, true);
        motion.advance(Tab::Schedule, 0.05, true);
        let omega_t = 50.0_f64.sqrt() * 0.05;
        let expected = std::f64::consts::FRAC_PI_6 * (1.0 - (1.0 + omega_t) * (-omega_t).exp());
        assert!((f64::from(motion.phase(Tab::Manage).spin_rad) - expected).abs() < 0.000_001);
        assert!(motion.needs_frame());
        motion.set_pressed(Tab::Manage, false);
        let stopped = motion.phase(Tab::Manage);
        for _ in 0..20 {
            motion.advance(Tab::Schedule, 0.05, true);
        }
        assert_eq!(motion.phase(Tab::Manage), stopped);
        assert!(!motion.needs_frame());
        motion.set_pressed(Tab::Manage, true);
        motion.advance(Tab::Schedule, 0.0, false);
        assert_eq!(
            motion.phase(Tab::Manage).spin_rad,
            stopped.spin_rad + std::f32::consts::FRAC_PI_6
        );
        assert!(!motion.needs_frame());
    }

    fn draw(ctx: &Context, form: NavForm, tab: Tab, frame: usize) -> egui::FullOutput {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(420.0, 800.0))),
            time: Some(frame as f64 * 0.025),
            predicted_dt: 0.025,
            ..Default::default()
        };
        let style = NavStyle {
            scheme: light_scheme(),
            tier: Some(PipelineTier::Full),
            locale: "zh",
        };
        let mut output = ctx.run_ui(input, |ui| {
            ui.visuals_mut().dark_mode = false;
            if form == NavForm::Rail {
                show_rail(
                    ui,
                    Rect::from_min_size(Pos2::ZERO, egui::vec2(96.0, 800.0)),
                    tab,
                    false,
                    &style,
                );
            } else {
                show_bottom_nav(
                    ui,
                    Rect::from_min_size(egui::pos2(0.0, 600.0), egui::vec2(420.0, 80.0)),
                    form,
                    tab,
                    false,
                    false,
                    &style,
                );
            }
        });
        output.textures_delta.clear();
        output
    }

    fn parts(output: &egui::FullOutput) -> usize {
        output
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                Shape::Vec(parts) => Some(parts.len()),
                _ => None,
            })
            .sum()
    }

    fn visual_shapes(output: &egui::FullOutput) -> Vec<&Shape> {
        output
            .shapes
            .iter()
            .filter_map(|s| (!matches!(s.shape, Shape::Callback(_))).then_some(&s.shape))
            .collect()
    }

    #[test]
    fn all_nav_forms_paint_actual_icon_motion_and_stop_requesting_frames() {
        for form in [
            NavForm::NavigationBar,
            NavForm::GlassAttachedNavigationBar,
            NavForm::PillNavigationBar,
            NavForm::GlassDock,
            NavForm::Rail,
        ] {
            for target in [Tab::Schedule, Tab::Today, Tab::Manage, Tab::Mine] {
                let ctx = Context::default();
                install_fonts(&ctx);
                let initial = if target == Tab::Schedule {
                    Tab::Today
                } else {
                    Tab::Schedule
                };
                assert_eq!(
                    parts(&draw(&ctx, form, initial, 0)),
                    0,
                    "冷启动静置图标不变"
                );
                let _ = draw(&ctx, form, target, 1);
                let middle = draw(&ctx, form, target, 2);
                let expected = if form == NavForm::Rail && target == Tab::Schedule {
                    0
                } else if target == Tab::Schedule {
                    7
                } else {
                    2
                };
                assert_eq!(
                    parts(&middle),
                    expected,
                    "{form:?}/{target:?} 必须消费真实部件动效"
                );
                let mut settled = draw(&ctx, form, target, 3);
                let mut settled_frame = 3;
                let mut trace = Vec::new();
                // 图标在 150ms 结束，GlassDock 另有 400ms/bounce=.15 的 travel
                // 弹簧；它按位移和速度收敛，不能以 475ms 的固定截图当作终态。
                // 其余形态保留原来的第 19 帧期限，Dock 最多等到 1s。
                let last_frame = if form == NavForm::GlassDock { 40 } else { 19 };
                for frame in 4..=last_frame {
                    settled = draw(&ctx, form, target, frame);
                    settled_frame = frame;
                    let repaint_delay = settled.viewport_output[&ViewportId::ROOT].repaint_delay;
                    trace.push((
                        frame,
                        frame as f64 * 0.025,
                        parts(&settled),
                        repaint_delay,
                        ctx.repaint_causes(),
                    ));
                    if frame >= 19 && repaint_delay > Duration::ZERO {
                        break;
                    }
                }
                assert_eq!(parts(&settled), if target == Tab::Manage { 2 } else { 0 });
                assert!(
                    settled.viewport_output[&ViewportId::ROOT].repaint_delay > Duration::ZERO,
                    "{form:?}/{target:?} 结束后不得请求重绘：{trace:#?}"
                );
                let next = draw(&ctx, form, target, settled_frame + 1);
                assert!(
                    next.viewport_output[&ViewportId::ROOT].repaint_delay > Duration::ZERO,
                    "{form:?}/{target:?} 终态下一帧不得重新请求重绘：{trace:#?}"
                );
                assert_eq!(
                    visual_shapes(&settled),
                    visual_shapes(&next),
                    "{form:?}/{target:?} 终态不得漂移"
                );
            }
        }
    }

    #[test]
    fn all_nav_forms_with_zero_animation_reach_terminal_in_the_selection_frame() {
        for form in [
            NavForm::NavigationBar,
            NavForm::GlassAttachedNavigationBar,
            NavForm::PillNavigationBar,
            NavForm::GlassDock,
            NavForm::Rail,
        ] {
            let ctx = Context::default();
            install_fonts(&ctx);
            ctx.all_styles_mut(|s| s.animation_time = 0.0);
            let _ = draw(&ctx, form, Tab::Schedule, 0);
            for (frame, tab) in [Tab::Today, Tab::Mine, Tab::Schedule]
                .into_iter()
                .enumerate()
            {
                assert_eq!(parts(&draw(&ctx, form, tab, frame + 1)), 0);
            }
            let terminal = draw(&ctx, form, Tab::Manage, 4);
            assert_eq!(parts(&terminal), 2, "零时长仍须提交齿轮 90 度终值");
            let mut settled = draw(&ctx, form, Tab::Manage, 5);
            for frame in 6..10 {
                settled = draw(&ctx, form, Tab::Manage, frame);
            }
            assert!(settled.viewport_output[&ViewportId::ROOT].repaint_delay > Duration::ZERO);
        }
    }
}
