//! desktop-2 金像目标表契约 (DESIGN.md:143-146 验收双轨)。
//! 目标表覆盖双栏/单栏/五形态小窗/主题切换; 渲染入口契约见
//! render_entry_frame_composition_is_wired (帧组装纯 CPU, GPU 实跑归 CI)。

#[path = "../../../tests/golden/targets.rs"]
mod targets;

use std::collections::BTreeSet;
use targets::{golden_targets, GoldenFamily, ThemeVariant, WidgetForm};

#[test]
fn school_select_scenes_cover_city_list_and_search_in_three_themes() {
    use targets::ComponentFamily::{SchoolSelectCityList, SchoolSelectSearchResults};
    let actual: BTreeSet<_> = golden_targets()
        .into_iter()
        .filter(|t| {
            matches!(
                t.component_family,
                Some(SchoolSelectCityList | SchoolSelectSearchResults)
            )
        })
        .map(|t| (t.id.to_owned(), t.width, t.height))
        .collect();
    let mut expected = BTreeSet::new();
    for component in [SchoolSelectCityList, SchoolSelectSearchResults] {
        for theme in [
            ThemeVariant::ClassicLight,
            ThemeVariant::GlassDark,
            ThemeVariant::CustomLight,
        ] {
            expected.insert((
                format!("component/{}/{}.png", component.slug(), theme.slug()),
                412,
                915,
            ));
        }
    }
    assert_eq!(actual, expected, "选校两态必须各有既有三主题组合");
}

#[test]
fn overlay_material_scenes_cover_capsule_orientations_and_sheet_in_five_themes() {
    use targets::ComponentFamily::{BottomSheetMaterial, FloatActionsRow, FloatActionsStacked};
    let actual: BTreeSet<_> = golden_targets()
        .into_iter()
        .filter(|t| {
            matches!(
                t.component_family,
                Some(FloatActionsRow | FloatActionsStacked | BottomSheetMaterial)
            )
        })
        .map(|t| (t.id.to_owned(), t.width, t.height))
        .collect();
    let mut expected = BTreeSet::new();
    for component in [FloatActionsRow, FloatActionsStacked, BottomSheetMaterial] {
        for theme in [
            ThemeVariant::ClassicLight,
            ThemeVariant::ClassicDark,
            ThemeVariant::GlassLight,
            ThemeVariant::GlassDark,
            ThemeVariant::CustomLight,
        ] {
            expected.insert((
                format!("component/{}/{}.png", component.slug(), theme.slug()),
                480,
                560,
            ));
        }
    }
    assert_eq!(actual, expected, "两种浮卡胶囊及整板需有玻璃明暗与实色对照");
}

#[test]
fn school_select_fixture_is_offline_and_exercises_both_states() {
    use sleepy_app::screens::import::school_select::{
        filtered_schools, recommended_schools, SchoolSelectStage,
    };
    let (city, schools) = targets::school_select_fixture(false);
    let (search, search_schools) = targets::school_select_fixture(true);
    assert_eq!(schools, search_schools, "两态共享固定目录");
    assert_eq!(
        schools,
        targets::school_select_fixture(false).1,
        "夹具必须确定"
    );
    assert_eq!(schools.len(), 6);
    assert_eq!(city.stage, SchoolSelectStage::Ready);
    assert!(city.query.is_empty());
    assert_eq!(city.selected_city.as_deref(), Some("哈尔滨"));
    assert!(city.recommendations_expanded);
    assert_eq!(search.query, "工程");
    assert_eq!(city.selected_city, search.selected_city);
    let recommended = recommended_schools(city.selected_city.as_deref(), &schools);
    assert_eq!(recommended.len(), 3, "列表态必须有城市推荐，不能退成空态");
    let matches = filtered_schools(&search.query, &search_schools);
    assert_eq!(matches.len(), 2, "搜索态必须缩小为两个匹配结果");
    assert!(matches
        .iter()
        .any(|s| s.status == sleepy_jw::catalog::STATUS_PENDING));
    assert!(schools
        .iter()
        .all(|s| s.url.starts_with("https://") && s.url.ends_with(".example.invalid/")));
    let ids: BTreeSet<_> = schools.iter().map(|s| s.stable_key()).collect();
    assert_eq!(ids.len(), schools.len(), "夹具学校标识不得重复");
}

fn material_scene_evidence(
    target: &targets::GoldenTarget,
) -> (Vec<(egui::Pos2, egui::Pos2, egui::Color32)>, usize) {
    let mut frame = targets::compose_target_frame(target);
    let mut visible_text = Vec::new();
    let mut mesh_textures = BTreeSet::new();
    let mut callbacks = 0;
    for primitive in &frame.primitives {
        match &primitive.primitive {
            egui::epaint::Primitive::Mesh(mesh) => {
                mesh_textures.insert(mesh.texture_id);
                visible_text.extend(mesh.vertices.iter().filter_map(|v| {
                    (v.uv != egui::epaint::WHITE_UV
                        && v.color.a() > 0
                        && primitive.clip_rect.contains(v.pos))
                    .then_some((v.pos, v.uv, v.color))
                }));
            }
            egui::epaint::Primitive::Callback(_) => callbacks += 1,
            egui::epaint::Primitive::Clear(_) => {}
        }
    }
    let missing: Vec<_> = mesh_textures
        .iter()
        .filter(|id| {
            !frame
                .textures_delta
                .set
                .get(*id)
                .and_then(|deltas| deltas.first())
                .is_some_and(|delta| delta.pos.is_none())
        })
        .copied()
        .collect();
    frame.textures_delta.clear();
    assert!(
        !visible_text.is_empty(),
        "{}: 预热后必须能看到正文，不能只有背景",
        target.id
    );
    assert!(
        missing.is_empty(),
        "{}: 多帧字体纹理必须保留完整初始化，缺少 {missing:?}",
        target.id
    );
    (visible_text, callbacks)
}

#[test]
fn school_select_frames_show_distinct_list_and_search_content() {
    use targets::ComponentFamily::{SchoolSelectCityList, SchoolSelectSearchResults};
    let all = golden_targets();
    for theme in [
        ThemeVariant::ClassicLight,
        ThemeVariant::GlassDark,
        ThemeVariant::CustomLight,
    ] {
        let target = |component| {
            all.iter()
                .find(|t| t.component_family == Some(component) && t.theme == theme)
                .unwrap()
        };
        let (list_text, _) = material_scene_evidence(target(SchoolSelectCityList));
        let (search_text, _) = material_scene_evidence(target(SchoolSelectSearchResults));
        assert_ne!(
            list_text, search_text,
            "{theme:?}: 两态必须显示不同的学校内容"
        );
    }
}

#[test]
fn p10_scenes_cover_live_controls_and_page_insets_in_four_themes() {
    let scenes: Vec<_> = golden_targets()
        .into_iter()
        .filter(|target| target.id.starts_with("component/p10_"))
        .collect();
    assert_eq!(scenes.len(), 56);
    for target in scenes {
        let mut frame = targets::compose_target_frame(&target);
        let has_visible_text = frame.primitives.iter().any(|primitive| {
            if let egui::epaint::Primitive::Mesh(mesh) = &primitive.primitive {
                mesh.vertices.iter().any(|vertex| {
                    vertex.uv != egui::epaint::WHITE_UV
                        && vertex.color.a() > 0
                        && primitive.clip_rect.contains(vertex.pos)
                })
            } else {
                false
            }
        });
        frame.textures_delta.clear();
        assert!(
            has_visible_text,
            "{} must paint visible production text",
            target.id
        );
    }
}

#[test]
fn overlay_material_frames_preserve_warmup_textures_and_optical_callbacks() {
    use targets::ComponentFamily::{BottomSheetMaterial, FloatActionsRow, FloatActionsStacked};
    for target in golden_targets().into_iter().filter(|t| {
        matches!(
            t.component_family,
            Some(FloatActionsRow | FloatActionsStacked | BottomSheetMaterial)
        )
    }) {
        let (_, callbacks) = material_scene_evidence(&target);
        if matches!(
            target.theme,
            ThemeVariant::GlassLight | ThemeVariant::GlassDark
        ) {
            let expected = if target.component_family == Some(FloatActionsStacked) {
                2
            } else {
                1
            };
            assert!(
                callbacks >= expected,
                "{}: 每枚玻璃载体必须发出公共材质回调",
                target.id
            );
        } else {
            assert_eq!(callbacks, 0, "{}: 实色对照不应触发光学回调", target.id);
        }
    }
}

#[test]
fn about_update_dialog_frames_include_visible_text() {
    let targets: Vec<_> = golden_targets()
        .into_iter()
        .filter(|t| {
            matches!(
                t.component_family,
                Some(targets::ComponentFamily::AboutUpdateDialogAvailable)
                    | Some(targets::ComponentFamily::AboutUpdateDialogFailed)
            )
        })
        .collect();
    assert_eq!(targets.len(), 6, "两种更新弹窗各保留三主题");
    for target in targets {
        let mut frame = targets::compose_target_frame(&target);
        // 仅有背景矩形也会产出非空图元，必须确认弹窗文字已经可见。
        let has_visible_text = frame.primitives.iter().any(|primitive| {
            if let egui::epaint::Primitive::Mesh(mesh) = &primitive.primitive {
                mesh.vertices.iter().any(|v| {
                    v.uv != egui::epaint::WHITE_UV
                        && v.color.a() > 0
                        && primitive.clip_rect.contains(v.pos)
                })
            } else {
                false
            }
        });
        frame.textures_delta.clear();
        assert!(has_visible_text, "{}: 不得采集弹窗测量帧", target.id);
    }
}

#[test]
fn conflict_picker_frames_initialize_every_mesh_texture() {
    let targets: Vec<_> = golden_targets()
        .into_iter()
        .filter(|t| {
            t.family == GoldenFamily::ConflictSchedule && t.header_variant == "picker_three_open"
        })
        .collect();
    assert_eq!(targets.len(), 3, "冲突选课弹窗保留三主题");
    for target in targets {
        let mut frame = targets::compose_target_frame(&target);
        let mesh_textures: BTreeSet<_> = frame
            .primitives
            .iter()
            .filter_map(|p| match &p.primitive {
                egui::epaint::Primitive::Mesh(mesh) => Some(mesh.texture_id),
                _ => None,
            })
            .collect();
        let missing: Vec<_> = mesh_textures
            .iter()
            .filter(|id| {
                !frame
                    .textures_delta
                    .set
                    .get(*id)
                    .and_then(|deltas| deltas.first())
                    .is_some_and(|delta| delta.pos.is_none())
            })
            .copied()
            .collect();
        frame.textures_delta.clear();
        assert!(!mesh_textures.is_empty(), "{}: 必须有网格图元", target.id);
        assert!(
            missing.is_empty(),
            "{}: 新渲染器需要先收到完整纹理，缺少 {missing:?}",
            target.id
        );
    }
}

#[test]
fn lifted_float_card_targets_include_a_real_blur_callback() {
    let targets: Vec<_> = golden_targets()
        .into_iter()
        .filter(|t| t.id.starts_with("shell/float_card/") && t.header_variant == "float_lifted")
        .collect();
    let ids: BTreeSet<_> = targets.iter().map(|t| t.id).collect();
    assert_eq!(
        ids,
        BTreeSet::from([
            "shell/float_card/float_lifted/single_pane/classic_light.png",
            "shell/float_card/float_lifted/single_pane/classic_dark.png",
            "shell/float_card/float_lifted/single_pane/glass_dark.png",
        ])
    );
    for target in targets {
        let mut frame = targets::compose_target_frame(&target);
        let callbacks = frame
            .primitives
            .iter()
            .filter(|p| matches!(p.primitive, egui::epaint::Primitive::Callback(_)))
            .count();
        frame.textures_delta.clear();
        if matches!(
            target.theme,
            ThemeVariant::ClassicLight | ThemeVariant::ClassicDark
        ) {
            assert_eq!(callbacks, 1, "经典主题也必须调用网格真模糊");
        } else {
            // 玻璃贴底导航额外绘制背板 callback；数量差异不能靠 callback 地址充数。
            assert!(callbacks >= 2, "玻璃主题须同时绘制网格模糊和玻璃背板");
        }
    }
}

#[test]
fn p07_screenshot_targets_preserve_all_page_shell_states_and_themes() {
    let variants = [
        "p07_history_keep",
        "p07_week_start",
        "p07_week_middle",
        "p07_week_end",
        "p07_switch_middle",
        "p07_week_held",
        "p07_action_held",
        "p07_manage_held",
        "p07_subpage_scrolled",
        "p07_subpage_color_middle",
        "p07_course_new",
        "p07_course_edit",
        "p07_course_quick",
        "p07_tab_start",
        "p07_tab_middle",
        "p07_tab_end",
        "p07_push_start",
        "p07_push_middle",
        "p07_push_end",
        "p07_pop_start",
        "p07_pop_middle",
        "p07_pop_end",
    ];
    let mut expected = BTreeSet::new();
    for variant in variants {
        for layout in ["single_pane", "dual_pane"] {
            for theme in ["classic_light", "classic_dark", "glass_light", "glass_dark"] {
                expected.insert(format!(
                    "shell/schedule_header/{variant}/{layout}/{theme}.png"
                ));
            }
        }
    }
    for theme in ["classic_light", "classic_dark", "glass_dark"] {
        expected.insert(format!(
            "shell/float_card/p07_other_week/single_pane/{theme}.png"
        ));
    }
    let targets = golden_targets();
    let actual: BTreeSet<_> = targets
        .iter()
        .filter(|t| t.header_variant.starts_with("p07_"))
        .map(|t| t.id.to_owned())
        .collect();
    assert_eq!(actual, expected);
    assert_eq!(expected.len(), 179);
}

#[test]
fn every_committed_baseline_has_a_target() {
    fn baseline_ids(root: &std::path::Path, dir: &std::path::Path, ids: &mut BTreeSet<String>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                baseline_ids(root, &path, ids);
            } else if path.extension().is_some_and(|ext| ext == "png") {
                ids.insert(
                    path.strip_prefix(root)
                        .unwrap()
                        .to_str()
                        .unwrap()
                        .replace('\\', "/"),
                );
            }
        }
    }
    let root =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden/baselines");
    let mut baselines = BTreeSet::new();
    baseline_ids(&root, &root, &mut baselines);
    let targets: BTreeSet<_> = golden_targets().iter().map(|t| t.id.to_owned()).collect();
    let orphans: Vec<_> = baselines.difference(&targets).collect();
    assert!(!baselines.is_empty(), "基线目录不能为空");
    assert!(orphans.is_empty(), "基线没有对应的截图目标: {orphans:?}");
}

#[test]
fn p07_transition_frames_include_the_warmup_font_atlas() {
    for variant in [
        "p07_tab_start",
        "p07_tab_middle",
        "p07_tab_end",
        "p07_push_start",
        "p07_push_middle",
        "p07_push_end",
        "p07_pop_start",
        "p07_pop_middle",
        "p07_pop_end",
    ] {
        let target = golden_targets()
            .into_iter()
            .find(|t| {
                t.header_variant == variant
                    && t.width == 412
                    && t.theme == ThemeVariant::ClassicLight
            })
            .unwrap();
        let mut frame = targets::compose_target_frame(&target);
        let has_full_atlas = frame
            .textures_delta
            .set
            .get(&egui::TextureId::Managed(0))
            .map(|deltas| deltas.iter().any(|delta| delta.pos.is_none()));
        frame.textures_delta.clear();
        assert!(
            !frame.primitives.is_empty(),
            "{variant} paints its composed page"
        );
        assert!(
            has_full_atlas
                .expect("all sizing and transition atlas updates must reach the renderer"),
            "{variant} lost its full atlas upload"
        );
    }
}

#[test]
fn p07_other_week_scene_has_no_active_grid_blur() {
    for target in golden_targets().into_iter().filter(|t| {
        t.header_variant == "p07_other_week"
            && matches!(
                t.theme,
                ThemeVariant::ClassicLight | ThemeVariant::ClassicDark
            )
    }) {
        let mut frame = targets::compose_target_frame(&target);
        frame.textures_delta.clear();
        assert!(
            frame
                .primitives
                .iter()
                .all(|p| !matches!(p.primitive, egui::epaint::Primitive::Callback(_))),
            "old-week float must release grid effects"
        );
    }
}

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
            GoldenFamily::Shell
            | GoldenFamily::Nav
            | GoldenFamily::Dropdown
            | GoldenFamily::Picker
            | GoldenFamily::Component
            | GoldenFamily::SettingsPage
            | GoldenFamily::WidgetScreen
            | GoldenFamily::PeriodPage
            | GoldenFamily::WeekPage
            | GoldenFamily::ConflictSchedule => assert!(meta.pane_outline.is_none(), "{}", t.id),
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
        // 设置子页族只接 classic_light/glass_dark/custom_light 三主题
        // (G13H/B06 台账固定, 无 classic_dark 变体), 同 id 经典对位不存在;
        // 其 classic 分叉由 theme_switch_covers_classic_and_glass_light_dark
        // 等既有契约另锁, 本锁跳过该族。
        if glass.family == GoldenFamily::SettingsPage {
            continue;
        }
        // 作息表页族同样只接 classic_light/glass_dark/custom_light 三主题
        // (C09g 第 8 步), 无 classic_dark 对位, 跳过同口径。
        if glass.family == GoldenFamily::PeriodPage {
            continue;
        }
        // 第 4 步(G13-conflict): 冲突叠层课表族只接 classic_light/
        // glass_dark/custom_light 三主题(与 scenes.json conflict_layers
        // 组台账固定, 同 SettingsPage 先例), 无 classic_dark 变体,
        // 同 id 经典对位不存在, 跳过本锁; 不放宽其他场景。
        if glass.family == GoldenFamily::ConflictSchedule {
            continue;
        }
        // 小组件画廊/管理子页整页场景同样只接 classic_light/glass_dark/
        // custom_light 三主题 (scenes.json widget_screens 组), 无
        // classic_dark 对位, 与 SettingsPage 同口径跳过。
        if glass.family == GoldenFamily::WidgetScreen {
            continue;
        }
        // 周视图整页 (week_page) 只画 WeekStrip+DetailPanel 内容区, 不过
        // Shell/Widget 的玻璃容器链路; CourseTableView.kt:1487-1488 的
        // LocalUiStyle 分叉只在课程菜单弹出态生效 (glassCourseMenu), 本帧
        // 组装是静态首帧 (无指针输入, 菜单未开), 安卓侧该分叉本就不触发,
        // 同 id 经典对位逐图元相同是正确基线, 与 Shell 双栏/Nav/SettingsPage
        // 同口径排除。
        if glass.family == GoldenFamily::WeekPage {
            continue;
        }
        // G06-11 批六: 教务玻璃底部提示条与导入按钮
        // (`jw_glass_capture_bar`)。安卓 `JwImportGlassCaptureBar`只在
        // 液态玻璃主题下被调用(`JwWebViewLoginScreen.kt:1090-1091`),
        // 经典主题下这个组件根本不存在, 没有同 id 经典对位场景, 场景表
        // 只定义了 glass_light/glass_dark 两张(见 `scenes.json`
        // `jw_glass_capture_bar_scenes`), 跳过本锁。不放宽其他组件。
        if glass.id.contains("jw_glass_capture_bar") {
            continue;
        }
        // G10-004: 关于页更新弹窗 (`about_update_dialog_available`/
        // `about_update_dialog_failed`) 场景表只取 classic_light/glass_dark/
        // custom_light 三主题 (见 `scenes.json` id `about_update_dialog`),
        // 没有 classic_dark 变体, 同 id 经典对位不存在, 跳过本锁。不放宽其他组件。
        if glass.id.contains("about_update_dialog") {
            continue;
        }
        // 选校列表与搜索场景只取 classic_light/glass_dark/custom_light 三主题，
        // 没有 classic_dark 对照，因此跳过同名经典帧比较。
        if glass.id.contains("school_select_city_list")
            || glass.id.contains("school_select_search_results")
        {
            continue;
        }
        // feat/edit-table-look 批次: 编辑课表页四场景只接台账三主题
        // (classic_light/glass_dark/custom_light, 同 SettingsPage 口径),
        // 无 classic_dark 变体, 没有同 id 经典对位场景, 跳过本锁。
        if glass.id.contains("edit_table_normal")
            || glass.id.contains("edit_table_slots_expanded")
            || glass.id.contains("edit_table_error")
            || glass.id.contains("edit_table_new")
        {
            continue;
        }
        // 教务玻璃工具条与抓取条的生产入口场景只有 glass_light/glass_dark，没有经典对位场景。
        if glass.id.contains("jw_glass_toolbar_production")
            || glass.id.contains("jw_glass_capture_production")
        {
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
    // enabled=false 不产目标。锁 P0 目标数与展开一致，且 P1 blocked_by 组不泄漏进目标表。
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
    let all = golden_targets();
    // P13 只新增这七种预览的经典明暗两态，逐个锁定14个目标。
    let preview_ids: BTreeSet<String> = all
        .iter()
        .filter(|target| target.id.starts_with("component/widget_edit_preview_"))
        .map(|target| target.id.to_owned())
        .collect();
    let mut expected_previews = BTreeSet::new();
    for component in [
        "widget_edit_preview_today_sample",
        "widget_edit_preview_today_nearest",
        "widget_edit_preview_week_grid_small",
        "widget_edit_preview_week_grid_small_empty",
        "widget_edit_preview_two_day_sample",
        "widget_edit_preview_two_day_nearest",
        "widget_edit_preview_two_day_normal",
    ] {
        for theme in ["classic_light", "classic_dark"] {
            expected_previews.insert(format!("component/{component}/{theme}.png"));
        }
    }
    assert_eq!(
        preview_ids, expected_previews,
        "P13预览必须恰好覆盖14个目标"
    );
    let total = all.len();
    assert_eq!(
        total, 522 + 22 * 2 * 4 + 3 + 12 + 8,
        "P0 目标数 = 浮卡模糊3 + 壳48 + 导航16 + 小窗60 + 竖排12 + 小窗头变体4 + 组件24(含导入按钮空闲/抓取中两态×四主题 + G06-11 批五玻璃工具条折叠/展开两态×四主题) + G06-11 批六玻璃底部提示条与导入按钮2(仅 glass_light/glass_dark, 安卓该组件只在液态玻璃主题下存在, JwWebViewLoginScreen.kt:1090-1091) + 选择器8 + 课表头变体4 + 课表头无日期8(单栏/双栏×四主题) + 分段切换器4 + 下拉组件8 + 小组件编辑页2 + 设置子页18(G13H/B06: 六路由×三主题) + 提醒页滚动到底部3(三主题) + 周视图整页8(G13H/B06: 两宽度×四主题) + 教务脚本弹窗6(jw-sg-asset 批次2: 提示/输入/单选三场景×经典明暗两主题, 画法与经典/液态玻璃主题无关不拍 glass 两态) + 关于页更新弹窗6(G10-004: 有新版与检查失败两态, 各三主题) + 作息表页18(C09g 第 8 步: 列表/编辑整页+保存预览/删除确认/复制命名/分享面板四弹窗, 共六路由×classic_light/glass_dark/custom_light 三主题) + 编辑课表页12(feat/edit-table-look: 普通/节次卡展开/日期错误/新建四态×台账三主题, 同 SettingsPage 口径不拍 classic_dark) + 冲突叠层课表15(G13-conflict: 两课stack/rail/fold三场景+三课徽标+徽标选课弹窗共五场景×classic_light/glass_dark/custom_light 三主题, 无 classic_dark 变体) + 小组件画廊/管理子页整页12(画廊折叠/展开+管理页空态/三行四场景×三主题, 与 settings 组同一套主题) + P13外观预览14(今日2态+小号周网格2态+两日3态, 各经典明暗两主题) + 教务玻璃生产入口6(工具条静置/抬升与抓取条三场景×glass_light/glass_dark) + 选校6 + 浮卡胶囊与整板材质15 + P10设置控件56 + P09弹窗96 + P05导入确认40 + 编辑页行为开关与删除行8"
    );
    let p09 = golden_targets()
        .into_iter()
        .filter(|target| target.id.contains("/p09_"))
        .count();
    assert_eq!(p09, 96, "P09 twenty-four states in four themes");
    let p05 = golden_targets()
        .into_iter()
        .filter(|target| target.id.contains("/p05_"))
        .count();
    assert_eq!(p05, 40, "P05 ten states in four themes");
    // Cards / 导入预览 / 设置子页 P1 未接线, 不得出现在目标 id。
    for t in golden_targets() {
        assert!(
            !t.id.contains("cards"),
            "Cards P1 未接线, 不应产目标: {}",
            t.id
        );
        assert!(!t.id.starts_with("import/"), "导入预览 P1 未接线: {}", t.id);
    }
}

#[test]
fn p05_import_scenes_compose_real_frames_in_all_four_themes() {
    let all = golden_targets();
    for slug in [
        "pure_period",
        "file_confirm",
        "jw_confirm",
        "conflict_preview",
        "conflict_busy",
        "selection",
        "selection_partial",
        "entry_create",
        "entry_add",
        "error_progress",
    ] {
        let scenes: Vec<_> = all
            .iter()
            .filter(|target| target.id.contains(&format!("/p05_{slug}/")))
            .collect();
        let themes: BTreeSet<_> = scenes.iter().map(|target| target.theme).collect();
        assert_eq!(
            themes,
            BTreeSet::from([
                ThemeVariant::ClassicLight,
                ThemeVariant::ClassicDark,
                ThemeVariant::GlassLight,
                ThemeVariant::GlassDark,
            ]),
            "{slug}"
        );
        assert_eq!(scenes.len(), 4, "{slug}");
        for target in scenes {
            let mut frame = targets::compose_target_frame(target);
            assert!(!frame.primitives.is_empty(), "{}", target.id);
            assert!(
                !frame.textures_delta.set.is_empty(),
                "{} must retain the warmup atlas",
                target.id
            );
            for updates in frame.textures_delta.set.values() {
                assert!(
                    updates.first().is_some_and(|delta| delta.pos.is_none()),
                    "{} must allocate before applying partial updates",
                    target.id
                );
            }
            frame.textures_delta.clear();
        }
    }
}

#[test]
fn p09_overlay_scenes_cover_material_motion_and_versioned_download_failure() {
    let all = golden_targets();
    let mut expected = Vec::new();
    for slug in [
        "save",
        "save_error",
        "delete_course",
        "candidate",
        "new_slot",
        "edit_slot",
        "slot_time",
        "date",
        "time",
        "actions_pressed",
        "actions_released",
        "actions_long",
        "period_preview",
        "period_delete",
        "period_copy",
        "update_narrow",
        "update_download_failed",
        "group_color",
        "delete_table",
        "duration",
        "range_held",
        "occurrence_menu",
        "occurrence_form",
        "occurrence_custom",
    ] {
        for theme in ["classic_light", "classic_dark", "glass_light", "glass_dark"] {
            expected.push(format!("component/p09_{slug}/{theme}.png"));
        }
    }
    expected.sort_unstable();
    let actual: Vec<_> = all
        .iter()
        .filter(|target| target.id.starts_with("component/p09_"))
        .map(|target| target.id.to_owned())
        .collect();
    assert_eq!(actual, expected, "P09 完整路径必须齐全且每项恰好一次");
    let source = include_str!("../../../tests/golden/p09.rs");
    assert!(source.contains("is_check_failure: false"));
    assert!(source.contains("version: \"9.9.9\".into()"));
}

#[test]
fn settings_page_scenes_cover_six_wired_routes_in_three_themes() {
    // G13H/B06: settings 组已接线六路由(general/appearance/reminder/widget/about/backup)
    // × 台账三主题(classic_light/glass_dark/custom_light), holiday 等未接线路由不得泄漏进目标表。
    use targets::{GoldenFamily, SettingsRoute};
    let pages: BTreeSet<&str> = golden_targets()
        .iter()
        .filter(|t| t.family == GoldenFamily::SettingsPage)
        .map(|t| t.id)
        .collect();
    let mut expected = BTreeSet::new();
    for route in [
        SettingsRoute::General,
        SettingsRoute::Appearance,
        SettingsRoute::Reminder,
        SettingsRoute::Widget,
        SettingsRoute::About,
        SettingsRoute::Backup,
    ] {
        for theme in ["classic_light", "glass_dark", "custom_light"] {
            expected.insert(leak(format!("component/{}/{theme}.png", route.slug())));
        }
    }
    // 本分支新增: 提醒页滚动到底部增补场景(三卡叠加超单栏画布高度), 仅
    // Reminder 路由、同一组三主题, 不是另一路由, 单独补进 expected。
    for theme in ["classic_light", "glass_dark", "custom_light"] {
        expected.insert(leak(format!(
            "component/settings_reminder_scroll_bottom/{theme}.png"
        )));
    }
    assert_eq!(pages, expected, "设置子页六路由 × 三主题必须齐全且无多余");
    for t in golden_targets() {
        assert!(
            !t.id.contains("settings_holiday"),
            "holiday 子页无 &SleepyApp 外独立绘制入口, 不应产目标: {}",
            t.id
        );
    }
}

#[test]
fn week_page_scenes_cover_normal_and_narrow_wrap_in_four_themes() {
    // G13H/B06: 周视图整页 = 两宽度变体(normal/narrow, narrow 核对日期胶囊换行)
    // × 四主题(classic_light/classic_dark/glass_light/glass_dark)。
    use targets::GoldenFamily;
    let pages: BTreeSet<&str> = golden_targets()
        .iter()
        .filter(|t| t.family == GoldenFamily::WeekPage)
        .map(|t| t.id)
        .collect();
    let mut expected = BTreeSet::new();
    for variant in ["normal", "narrow"] {
        for theme in ["classic_light", "classic_dark", "glass_light", "glass_dark"] {
            expected.insert(leak(format!("shell/week_page/{variant}/{theme}.png")));
        }
    }
    assert_eq!(pages, expected, "周视图整页两宽度 × 四主题必须齐全且无多余");
    let narrow = golden_targets()
        .into_iter()
        .find(|t| t.id == "shell/week_page/narrow/classic_light.png")
        .expect("narrow 变体必须存在");
    assert!(
        narrow.width < 412,
        "narrow 变体宽度必须窄于单栏壳基准(412dp), 否则测不到日期胶囊换行: {}",
        narrow.width
    );
}

#[test]
fn dropdown_scenes_cover_material_and_glass_in_four_themes() {
    // B05: 通用下拉选择器组件场景 = 两组件 × 经典/玻璃 × 明/暗, 画布 480×760,
    // 不接页面, 组件族由 dropdown_component 标明。
    use targets::DropdownComponent;
    let all = golden_targets();
    let dropdowns: Vec<&targets::GoldenTarget> = all
        .iter()
        .filter(|t| t.family == GoldenFamily::Dropdown)
        .collect();
    let mut expected = BTreeSet::new();
    for component in [
        DropdownComponent::MaterialDropdown,
        DropdownComponent::GlassDropdown,
    ] {
        for theme in [
            ThemeVariant::ClassicLight,
            ThemeVariant::ClassicDark,
            ThemeVariant::GlassLight,
            ThemeVariant::GlassDark,
        ] {
            expected.insert(leak(format!(
                "dropdown/{}/{}.png",
                component.slug(),
                theme.slug()
            )));
        }
    }
    let actual: BTreeSet<&str> = dropdowns.iter().map(|t| t.id).collect();
    assert_eq!(actual, expected, "B05 组件场景必须两组件 × 四主题齐全");
    for t in dropdowns {
        assert_eq!((t.width, t.height), (480, 760), "{}", t.id);
        assert!(t.dropdown_component.is_some(), "{}", t.id);
        assert!(t.tab.is_none(), "{}", t.id);
    }
    // 非 dropdown 家族不得携带 dropdown_component。
    for t in &all {
        if t.family != GoldenFamily::Dropdown {
            assert!(t.dropdown_component.is_none(), "{}", t.id);
        }
    }
}

#[test]
fn component_segmented_covers_classic_glass_light_dark() {
    // B02: 分段切换器组件场景经典/玻璃 × 深浅四态齐全, 每个目标都真组装出图元。
    let targets: Vec<_> = golden_targets()
        .into_iter()
        .filter(|t| t.family == GoldenFamily::Component && t.component_family.is_none())
        .collect();
    let ids: BTreeSet<&str> = targets.iter().map(|t| t.id).collect();
    let expected: BTreeSet<&str> = [
        "component/segmented/classic_light.png",
        "component/segmented/classic_dark.png",
        "component/segmented/glass_light.png",
        "component/segmented/glass_dark.png",
    ]
    .into_iter()
    .collect();
    assert_eq!(ids, expected, "组件场景四态必须齐全");
    for target in targets {
        assert_eq!(
            target.component_form,
            Some(targets::ComponentForm::Segmented)
        );
        let mut frame = targets::compose_target_frame(&target);
        assert!(
            !frame.primitives.is_empty(),
            "{}: 组件帧必须非空",
            target.id
        );
        frame.textures_delta.clear();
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

#[test]
fn picker_scenes_cover_date_and_time_in_four_themes() {
    // B04: 日期/时间选择器组件场景 = 两组件 × 经典/玻璃 × 明/暗, 画布 480×760,
    // 不接页面, 组件族由 picker_component 标明。
    use targets::PickerComponent;
    let all = golden_targets();
    let pickers: Vec<&targets::GoldenTarget> = all
        .iter()
        .filter(|t| t.family == GoldenFamily::Picker)
        .collect();
    let mut expected = BTreeSet::new();
    for component in [PickerComponent::DatePicker, PickerComponent::TimePicker] {
        for theme in [
            ThemeVariant::ClassicLight,
            ThemeVariant::ClassicDark,
            ThemeVariant::GlassLight,
            ThemeVariant::GlassDark,
        ] {
            expected.insert(leak(format!(
                "picker/{}/{}.png",
                component.slug(),
                theme.slug()
            )));
        }
    }
    let actual: BTreeSet<&str> = pickers.iter().map(|t| t.id).collect();
    assert_eq!(actual, expected, "B04 组件场景必须两组件 × 四主题齐全");
    for t in pickers {
        assert_eq!((t.width, t.height), (480, 760), "{}", t.id);
        assert!(t.picker_component.is_some(), "{}", t.id);
        assert!(t.tab.is_none(), "{}", t.id);
    }
    // 非 picker 家族不得携带 picker_component。
    for t in &all {
        if t.family != GoldenFamily::Picker {
            assert!(t.picker_component.is_none(), "{}", t.id);
        }
    }
}

#[test]
fn component_scenes_cover_accordion_and_shell_in_four_themes() {
    // B03: 可展开分组卡 / 子页通用外壳组件场景 = 两组件 × 经典/玻璃 × 明/暗,
    // 画布 480×320, 不接页面, 组件族由 component_family 标明。
    use targets::ComponentFamily;
    let all = golden_targets();
    let components: Vec<&targets::GoldenTarget> = all
        .iter()
        .filter(|t| {
            t.family == GoldenFamily::Component
                && matches!(
                    t.component_family,
                    Some(ComponentFamily::ExpandableCard | ComponentFamily::SubpageShell)
                )
        })
        .collect();
    let mut expected = BTreeSet::new();
    for component in [
        ComponentFamily::ExpandableCard,
        ComponentFamily::SubpageShell,
    ] {
        for theme in [
            ThemeVariant::ClassicLight,
            ThemeVariant::ClassicDark,
            ThemeVariant::GlassLight,
            ThemeVariant::GlassDark,
        ] {
            expected.insert(leak(format!(
                "component/{}/{}.png",
                component.slug(),
                theme.slug()
            )));
        }
    }
    let actual: BTreeSet<&str> = components.iter().map(|t| t.id).collect();
    assert_eq!(actual, expected, "B03 组件场景必须两组件 × 四主题齐全");
    for t in components {
        assert_eq!((t.width, t.height), (480, 320), "{}", t.id);
        assert!(t.component_form.is_none(), "{}", t.id);
        assert!(t.tab.is_none(), "{}", t.id);
    }
    // 非 component 家族不得携带 component_family。
    for t in &all {
        if t.family != GoldenFamily::Component {
            assert!(t.component_family.is_none(), "{}", t.id);
        }
    }
}

#[test]
fn widget_edit_today_preview_has_sample_and_real_nearest_scenes() {
    for component in [
        targets::ComponentFamily::WidgetEditPreviewTodaySample,
        targets::ComponentFamily::WidgetEditPreviewTodayNearest,
    ] {
        let scenes: Vec<_> = golden_targets()
            .into_iter()
            .filter(|t| t.component_family == Some(component))
            .collect();
        assert_eq!(scenes.len(), 2);
        for scene in scenes {
            assert_eq!((scene.width, scene.height), (412, 760));
            let mut frame = targets::compose_target_frame(&scene);
            assert!(!frame.primitives.is_empty(), "{}", scene.id);
            assert!(!frame.textures_delta.set.is_empty(), "{}", scene.id);
            // 纯CPU契约不上传字体图集；检查后显式丢弃，截图入口仍负责真实消费。
            frame.textures_delta.clear();
        }
    }
}

#[test]
fn widget_edit_small_grid_scenes_cover_real_and_empty_week_data() {
    for component in [
        targets::ComponentFamily::WidgetEditPreviewWeekGridSmall,
        targets::ComponentFamily::WidgetEditPreviewWeekGridSmallEmpty,
    ] {
        let scenes: Vec<_> = golden_targets()
            .into_iter()
            .filter(|t| t.component_family == Some(component))
            .collect();
        assert_eq!(scenes.len(), 2);
        for scene in scenes {
            let mut frame = targets::compose_target_frame(&scene);
            assert!(!frame.primitives.is_empty(), "{}", scene.id);
            assert!(!frame.textures_delta.set.is_empty(), "{}", scene.id);
            frame.textures_delta.clear();
        }
    }
}

#[test]
fn widget_edit_two_day_scenes_cover_normal_nearest_retry_and_sample_fallback() {
    for component in [
        targets::ComponentFamily::WidgetEditPreviewTwoDayNormal,
        targets::ComponentFamily::WidgetEditPreviewTwoDayNearest,
        targets::ComponentFamily::WidgetEditPreviewTwoDaySample,
    ] {
        let scenes: Vec<_> = golden_targets()
            .into_iter()
            .filter(|t| t.component_family == Some(component))
            .collect();
        assert_eq!(scenes.len(), 2);
        for scene in scenes {
            let mut frame = targets::compose_target_frame(&scene);
            assert!(!frame.primitives.is_empty(), "{}", scene.id);
            assert!(!frame.textures_delta.set.is_empty(), "{}", scene.id);
            frame.textures_delta.clear();
        }
    }
}

#[test]
fn widget_edit_has_light_and_dark_scenes() {
    let scenes: BTreeSet<_> = golden_targets()
        .into_iter()
        .filter(|target| target.component_family == Some(targets::ComponentFamily::WidgetEdit))
        .map(|target| (target.id, target.width, target.height))
        .collect();
    assert_eq!(
        scenes,
        BTreeSet::from([
            ("component/widget_edit/classic_light.png", 480, 760),
            ("component/widget_edit/classic_dark.png", 480, 760),
        ])
    );
}

#[test]
fn widget_edit_behavior_has_two_states_in_four_themes() {
    let actual: BTreeSet<_> = golden_targets()
        .into_iter()
        .filter(|target| target.id.starts_with("component/widget_edit_behavior_"))
        .map(|target| (target.id.to_string(), target.width, target.height))
        .collect();
    let mut expected = BTreeSet::new();
    for state in ["default", "click_through"] {
        for theme in ["classic_light", "classic_dark", "glass_light", "glass_dark"] {
            expected.insert((
                format!("component/widget_edit_behavior_{state}/{theme}.png"),
                412,
                300,
            ));
        }
    }
    assert_eq!(actual, expected);
}

#[test]
fn sg_interaction_dialog_has_three_scenes_in_light_and_dark() {
    // jw-sg-asset 批次2: 教务脚本弹窗提示框/输入框/单选列表三场景, 画法与
    // UiStyle/glass 无关(`show_sg_interaction_dialog` 不接收该参数), 故同
    // widget_edit 先例只拍经典明暗两态, 不拍 glass 两态。
    use targets::ComponentFamily;
    let scenes: BTreeSet<_> = golden_targets()
        .into_iter()
        .filter(|target| {
            matches!(
                target.component_family,
                Some(
                    ComponentFamily::JwSgAlertDialog
                        | ComponentFamily::JwSgPromptDialog
                        | ComponentFamily::JwSgSelectionDialog
                )
            )
        })
        .map(|target| (target.id, target.width, target.height))
        .collect();
    assert_eq!(
        scenes,
        BTreeSet::from([
            (
                "component/sg_interaction_dialog_alert/classic_light.png",
                480,
                560
            ),
            (
                "component/sg_interaction_dialog_alert/classic_dark.png",
                480,
                560
            ),
            (
                "component/sg_interaction_dialog_prompt/classic_light.png",
                480,
                560
            ),
            (
                "component/sg_interaction_dialog_prompt/classic_dark.png",
                480,
                560
            ),
            (
                "component/sg_interaction_dialog_selection/classic_light.png",
                480,
                560
            ),
            (
                "component/sg_interaction_dialog_selection/classic_dark.png",
                480,
                560
            ),
        ])
    );
}

#[test]
fn schedule_header_no_date_covers_single_and_dual_pane_in_four_themes() {
    // 补缺件场景: 课表周视图不显示日期(KEY_SHOW_DATE=false)下的单栏/双栏 ×
    // 经典/液态玻璃明暗四主题, 共八张以内, 与既有课表头变体组同族不同变体。
    let all = targets::golden_targets();
    let no_date: BTreeSet<&str> = all
        .iter()
        .filter(|t| t.header_variant == "no_date")
        .map(|t| t.id)
        .collect();
    let mut expected = BTreeSet::new();
    for lname in ["single_pane", "dual_pane"] {
        for theme in [
            ThemeVariant::ClassicLight,
            ThemeVariant::ClassicDark,
            ThemeVariant::GlassLight,
            ThemeVariant::GlassDark,
        ] {
            expected.insert(leak(format!(
                "shell/schedule_header/no_date/{lname}/{}.png",
                theme.slug()
            )));
        }
    }
    assert_eq!(
        no_date, expected,
        "课表头无日期场景必须单栏/双栏 × 四主题齐全且无多余"
    );
    assert_eq!(no_date.len(), 8, "补缺件场景总数须 ≤ 8 张");
}

#[test]
fn schedule_header_no_date_frame_differs_from_show_date_counterpart() {
    // 课表网格日头日期开关改表头高度与文案(grid.rs day_head_height_dp/
    // grid_day_head_has_date), 新场景必须与对应的显示日期场景画面不同
    // (同 lname × 同 theme 的默认课表 tab 目标是显示日期的出厂态)。
    let all = targets::golden_targets();
    for no_date in all.iter().filter(|t| t.header_variant == "no_date") {
        let lname = if no_date.width >= 600 {
            "dual_pane"
        } else {
            "single_pane"
        };
        let show_date_id = format!("shell/{lname}/schedule/{}.png", no_date.theme.slug());
        let show_date = all
            .iter()
            .find(|t| t.id == show_date_id.as_str())
            .unwrap_or_else(|| panic!("show-date counterpart missing for {}", no_date.id));
        let mut nd = targets::compose_target_frame(no_date);
        let mut sd = targets::compose_target_frame(show_date);
        let dump = |f: &targets::ComposedFrame| format!("{:?}", f.primitives);
        let same = dump(&nd) == dump(&sd);
        nd.textures_delta.clear();
        sd.textures_delta.clear();
        assert!(
            !same,
            "{}: 不显示日期场景不得与显示日期场景逐图元相同",
            no_date.id
        );
    }
}
