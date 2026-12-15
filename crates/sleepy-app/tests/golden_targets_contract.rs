//! desktop-2 金像目标表契约 (DESIGN.md:143-146 验收双轨)。
//! 目标表覆盖双栏/单栏/五形态小窗/主题切换; 渲染入口契约见
//! render_entry_frame_composition_is_wired (帧组装纯 CPU, GPU 实跑归 CI)。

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
fn widget_targets_use_declared_tiers() {
    // verify-2 D9: 五形态 × 三档声明尺寸 (forms.rs L/M/S 常量), 每形态
    // 三档齐全; 旧 320x240 不对应任何 res/xml 档位, 出现即红。
    let tiers: BTreeSet<(u32, u32)> = [
        (300, 250), // standard L_W/L_H
        (300, 160), // wide M_W/M_H
        (110, 110), // small S_W/S_H
    ]
    .into_iter()
    .collect();
    for form in [
        WidgetForm::Today,
        WidgetForm::TwoDay,
        WidgetForm::WeekList,
        WidgetForm::WeekView,
        WidgetForm::WeekGrid,
    ] {
        // 竖排极矮卡夹具组 (widget/vertical/) 是专门触发截断/首字缩放的
        // 场景, 不是声明档位, 单独锁; 本锁只管常规三档。
        let sizes: BTreeSet<(u32, u32)> = golden_targets()
            .iter()
            .filter(|t| t.widget_form == Some(form) && !t.id.starts_with("widget/vertical/"))
            .map(|t| (t.width, t.height))
            .collect();
        assert_eq!(sizes, tiers, "{form:?} 档位尺寸必须与 forms.rs 三档一致");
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
            ThemeVariant::ClassicLight
            | ThemeVariant::ClassicDark
            | ThemeVariant::CustomLight
            | ThemeVariant::CustomDark => {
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
            GoldenFamily::Shell | GoldenFamily::Nav => {
                assert!(meta.pane_outline.is_none(), "{}", t.id)
            }
        }
        let expected = match t.theme {
            ThemeVariant::GlassLight => Some(-1),
            ThemeVariant::GlassDark => Some(1),
            ThemeVariant::ClassicLight
            | ThemeVariant::ClassicDark
            | ThemeVariant::CustomLight
            | ThemeVariant::CustomDark => None,
        };
        assert_eq!(meta.growth_direction, expected, "{}", t.id);
    }
}

#[test]
fn capture_instance_descriptor_is_env_driven() {
    // verify-2 D3 注释锁: capture_target_to_png 必须用
    // new_without_display_handle_from_env (读 WGPU_BACKEND), 非 env 构造
    // backends 恒 all, CI llvmpipe 后端钉扎失效 → 基线跨 runner 漂移。
    // 源码级锁 (本机禁跑 GPU, 无法运行时断言 Instance 内部 backends)。
    let src = include_str!("../../../tests/golden/targets.rs");
    let capture_fn = src
        .split("pub fn capture_target_to_png")
        .nth(1)
        .expect("capture_target_to_png 存在");
    assert!(
        capture_fn.contains("new_without_display_handle_from_env()"),
        "capture 入口必须走 env 构造以尊重 WGPU_BACKEND (D3)"
    );
    let construct_line = capture_fn
        .lines()
        .find(|l| l.contains("InstanceDescriptor::new_without_display_handle"))
        .expect("instance 构造行存在");
    assert!(
        !construct_line.contains("new_without_display_handle()"),
        "禁回退到非 env 构造 (backends 恒 all, D3 根因)"
    );
}

#[test]
fn glass_frames_differ_from_classic_frames() {
    // verify-2 D1: 玻璃金像必须真开闸。旧实现主壳帧 glass_available=false
    // 且 NavStyle.tier=None, 小窗帧丢弃 ui_style → 14 个玻璃目标与经典
    // 逐图元相同, 容差策略四条玻璃规则空转。锁帧组装序列化图元差异
    // (纯 CPU, 本机禁 GPU 下唯一可执行判别面)。
    let all = targets::golden_targets();
    for glass in all
        .iter()
        .filter(|t| matches!(t.theme, ThemeVariant::GlassLight | ThemeVariant::GlassDark))
    {
        // 双栏壳基线即官方 NavigationRail (非玻璃控件), 玻璃与经典同帧
        // 是基线行为, 不锁差异; 单栏底栏与五形态小窗才是玻璃分叉面。
        if glass.family == GoldenFamily::Shell && glass.width >= 600 {
            continue;
        }
        // 导航四形态组 (nav/) 的形态编码在 id 里 (attached_classic vs
        // attached_glass), 无同 id 经典对位; 形态差异由 nav_forms_cover
        // 契约锁, 本锁只管 Shell/Widget 的同主题对位。
        if glass.family == GoldenFamily::Nav {
            continue;
        }
        let classic_slug = if glass.theme == ThemeVariant::GlassLight {
            "classic_light"
        } else {
            "classic_dark"
        };
        let classic_id = glass
            .id
            .replace("glass_light", classic_slug)
            .replace("glass_dark", classic_slug);
        let classic = all
            .iter()
            .find(|t| t.id == classic_id)
            .unwrap_or_else(|| panic!("classic counterpart missing for {}", glass.id));
        let mut c = targets::compose_target_frame(classic);
        let mut g = targets::compose_target_frame(glass);
        let dump = |f: &targets::ComposedFrame| format!("{:?}", f.primitives);
        let same = dump(&c) == dump(&g);
        // epaint TexturesDelta 带 Drop 断言, 本机契约不上传字形纹理,
        // 显式 clear 后再 drop (与 render_entry_frame_composition 同口径)。
        c.textures_delta.clear();
        g.textures_delta.clear();
        assert!(!same, "{}: 玻璃与经典帧不得逐图元相同 (D1)", glass.id);
    }
}

#[test]
fn nav_forms_cover_four_shapes_on_two_screens() {
    // verify-2 单元7: 单栏导航四形态 (贴底经典/贴底玻璃/悬浮药丸/玻璃 Dock)
    // × 今日/课表两屏, 每形态两主题变体。id 编码形态, 锁集合齐全。
    let navs: BTreeSet<&str> = golden_targets()
        .iter()
        .filter(|t| t.family == GoldenFamily::Nav)
        .map(|t| t.id)
        .collect();
    let mut expected = BTreeSet::new();
    for (form, themes) in [
        ("attached_classic", ["classic_light", "classic_dark"]),
        ("attached_glass", ["glass_light", "glass_dark"]),
        ("pill_classic", ["classic_light", "classic_dark"]),
        ("dock_glass", ["glass_light", "glass_dark"]),
    ] {
        for screen in ["schedule", "today"] {
            for theme in themes {
                expected.insert(leak(format!("nav/{form}/{screen}/{theme}.png")));
            }
        }
    }
    assert_eq!(navs, expected, "导航四形态 × 两屏 × 两主题必须齐全");
}

#[test]
fn scene_source_groups_p1_disabled_and_p0_count_matches() {
    // verify-2 单元7: scenes.json 是真源, P0 组 enabled 展开目标, P1 组
    // enabled=false 不产目标。锁 P0 目标数与展开一致 (壳48 + 导航16 +
    // 小窗60 + 竖排12 = 136), 且 P1 blocked_by 组不泄漏进目标表。
    let doc = targets::scenes_doc();
    let p1_ids: Vec<&str> = doc["groups"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|g| !g["enabled"].as_bool().unwrap_or(false))
        .map(|g| g["id"].as_str().unwrap())
        .collect();
    assert!(p1_ids.contains(&"schedule_cards"));
    assert!(p1_ids.contains(&"import_preview"));
    // P1 组一律带 blocked_by, 禁静默丢弃。
    for g in doc["groups"].as_array().unwrap() {
        if !g["enabled"].as_bool().unwrap_or(false) {
            assert!(
                g["blocked_by"].as_str().is_some_and(|s| !s.is_empty()),
                "P1 组 {} 必须记 blocked_by",
                g["id"]
            );
        }
    }
    let total = golden_targets().len();
    assert_eq!(total, 136, "P0 目标数 = 壳48 + 导航16 + 小窗60 + 竖排12");
    // Cards / 导入预览 / 设置子页 P1 未接线, 不得出现在目标 id。
    for t in golden_targets() {
        assert!(
            !t.id.contains("cards"),
            "Cards P1 未接线, 不应产目标: {}",
            t.id
        );
        assert!(!t.id.starts_with("import/"), "导入预览 P1 未接线: {}", t.id);
        assert!(
            !t.id.starts_with("settings/"),
            "设置子页 P1 未接线: {}",
            t.id
        );
    }
}

fn leak(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

#[test]
fn render_entry_frame_composition_is_wired() {
    // host-runtime 义务 11 (u11t): 截屏入口接真实离屏渲染。
    // 帧组装纯 CPU 可验: 每个目标都能产出非空 tessellation 图元;
    // GPU 实跑仍归 CI xvfb+llvmpipe (harness #[ignore]), 本机禁渲染执行。
    for target in golden_targets() {
        let mut frame = targets::compose_target_frame(&target);
        assert!(
            !frame.primitives.is_empty(),
            "{}: 帧组装必须产出非空图元, 禁空帧伪造截屏",
            target.id
        );
        // 纯 CPU 契约不上传字形纹理 (GPU 消费在 capture_target_to_png),
        // 显式 clear 对位既有无头录制先例 (render_widgets record)。
        frame.textures_delta.clear();
    }
}

#[test]
fn png_encoder_roundtrips_and_rejects_bad_dimensions() {
    // 手写 PNG 编码器契约: 8bit RGBA 非交错, compare.py read_png_rgba
    // 直接可解; 尺寸与数据长不符显式报错, 禁静默截断。
    let rgba: Vec<u8> = vec![
        10, 20, 30, 255, 40, 50, 60, 128, 70, 80, 90, 0, 255, 0, 0, 255,
    ];
    let png = targets::encode_png_rgba(2, 2, &rgba).expect("2x2 rgba encode");
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    // IHDR 宽高/位深/彩色类型逐字段核对 (compare.py 同口径)。
    assert_eq!(&png[12..16], b"IHDR");
    assert_eq!(u32::from_be_bytes(png[16..20].try_into().unwrap()), 2);
    assert_eq!(u32::from_be_bytes(png[20..24].try_into().unwrap()), 2);
    assert_eq!(png[24], 8, "bit depth 8");
    assert_eq!(png[25], 6, "color type RGBA");
    assert!(targets::encode_png_rgba(2, 2, &rgba[..15]).is_err());
    assert!(targets::encode_png_rgba(0, 2, &[]).is_err());
}
