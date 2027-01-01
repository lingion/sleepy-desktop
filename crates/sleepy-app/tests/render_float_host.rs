//! render-1 修复轮 P2-8: 归位动画宿主循环契约。
//! 三件套(ReturnAnimationScope / return_animation_admits / evaluate_bezier)
//! 接进宿主帧循环: 凭据翻新取消旧作用域, 逐帧写回前必过 admits,
//! 插值走 FLOAT_PAGE_EASING 贝塞尔(非线性), 播完 complete 落回原位。
//! 真实手势输入平台面归 host-runtime(修复报告记档)。

use sleepy_app::render::float_host::{FloatReturnHost, RETURN_ANIM_SECONDS};
use sleepy_app::screens::schedule::float_drag::{CourseFloatState, FloatLift};
use sleepy_core::model::Course;

fn lifted_state() -> CourseFloatState {
    let mut state = CourseFloatState::default();
    state.lift(
        Course {
            id: 7,
            course_name: "高等数学".to_owned(),
            ..Course::default()
        },
        FloatLift {
            day: 1,
            week: 3,
            start_node: 1,
            end_node: 2,
            x: 10.0,
            y: 20.0,
            width: 80.0,
            height: 40.0,
            is_grey: false,
        },
    );
    state
}

#[test]
fn float_actions_delete_is_clickable_and_keeps_popup_press_out_of_outside_dismiss() {
    use sleepy_app::host::float_gestures::{FloatGestureHost, PointerSample};
    use sleepy_app::render::float_host::{show_float_actions, FloatAction};
    use sleepy_app::render::strings::resolve_string;
    for stacked in [false, true] {
        let ctx = egui::Context::default();
        sleepy_app::theme::fonts::install_fonts(&ctx);
        let mut state = lifted_state();
        let origin = egui::pos2(110.0, 70.0);
        let input = |time, events| egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(800.0, 600.0),
            )),
            time: Some(time),
            events,
            ..Default::default()
        };
        let mut positions = Vec::new();
        let mut recorded = egui::FullOutput::default();
        for time in [0.0, 0.01] {
            recorded.append(ctx.run_ui(input(time, vec![]), |ui| {
                assert_eq!(show_float_actions(ui, &mut state, origin, stacked), None);
            }));
            if time > 0.0 {
                positions = ["occurrence_adjust", "occurrence_delete"]
                    .iter()
                    .map(|key| {
                        recorded
                            .shapes
                            .iter()
                            .find_map(|s| match &s.shape {
                                egui::Shape::Text(text)
                                    if text.galley.job.text == resolve_string(key) =>
                                {
                                    Some(text.pos + text.galley.size() / 2.0)
                                }
                                _ => None,
                            })
                            .expect("菜单文案必须可见")
                    })
                    .collect();
            }
        }
        let [adjust, delete] = positions.as_slice() else {
            unreachable!()
        };
        if stacked {
            assert!(adjust.y < delete.y, "末列先调整后删除竖排");
        } else {
            assert!(adjust.x < delete.x, "其余列先调整后删除横排");
        }
        let local = *delete - origin.to_vec2();
        assert!(state.popup_bounds().unwrap().contains(local.x, local.y));
        // 命中范围由菜单真实测量产生, 手势判空与绘制同一坐标域。
        let days = [1, 2, 3, 4, 5, 6, 7];
        let nodes = [1, 2];
        let rows = [(1, 0), (2, 1)].into();
        let geometry =
            sleepy_app::screens::schedule::grid::GridGeometry::new(&[1.0; 2], &Default::default());
        let grid = sleepy_app::screens::schedule::float_drag::FloatGridContext {
            time_w: 0.0,
            gap_w: 0.0,
            col_w: 80.0,
            anchor_root_left_px: 0.0,
            max_width: 560.0,
            density: 1.0,
            sorted_days: &days,
            visible_nodes: &nodes,
            row_index_of: &rows,
            geometry: &geometry,
            row_h: 56.0,
            meal_gap_extra: 0.0,
            gap_h: 4.0,
        };
        let effects = FloatGestureHost::new().on_pointer(
            &mut state,
            &grid,
            20,
            PointerSample {
                pos: local,
                time_ms: 20.0,
                pressed: true,
                hit: None,
            },
        );
        assert!(effects.is_empty());
        assert!(state.course.is_some());
        for (time, pressed) in [(0.02, true), (0.03, false)] {
            let mut action = None;
            recorded.append(ctx.run_ui(
                input(
                    time,
                    vec![
                        egui::Event::PointerMoved(*delete),
                        egui::Event::PointerButton {
                            pos: *delete,
                            button: egui::PointerButton::Primary,
                            pressed,
                            modifiers: egui::Modifiers::NONE,
                        },
                    ],
                ),
                |ui| {
                    action = show_float_actions(ui, &mut state, origin, stacked);
                },
            ));
            assert_eq!(
                action,
                if pressed {
                    None
                } else {
                    Some(FloatAction::Delete)
                }
            );
        }
        recorded.textures_delta.clear();
    }
}

fn action_appearance(
    glass: bool,
    dark: bool,
    tier: Option<sleepy_glass::pipeline::decide::PipelineTier>,
    scale: f32,
) -> sleepy_app::render::float_host::FloatActionAppearance {
    sleepy_app::render::float_host::FloatActionAppearance {
        theme: sleepy_app::theme::mode::ThemeResolution {
            scheme: if dark {
                sleepy_app::theme::palette::dark_scheme()
            } else {
                sleepy_app::theme::palette::light_scheme()
            },
            dark,
            ui_style: if glass {
                sleepy_core::prefs::store::UiStyle::LiquidGlass
            } else {
                sleepy_core::prefs::store::UiStyle::Classic
            },
        },
        tier,
        scale,
    }
}

fn action_input(time: f64, events: Vec<egui::Event>) -> egui::RawInput {
    egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(800.0, 600.0),
        )),
        time: Some(time),
        events,
        ..Default::default()
    }
}

fn action_frame(
    ctx: &egui::Context,
    state: &mut CourseFloatState,
    appearance: &sleepy_app::render::float_host::FloatActionAppearance,
    stacked: bool,
    input: egui::RawInput,
) -> (
    egui::FullOutput,
    Option<sleepy_app::render::float_host::FloatAction>,
) {
    let mut action = None;
    let output = ctx.run_ui(input, |ui| {
        ui.painter()
            .rect_filled(ui.max_rect(), 0, egui::Color32::BLUE);
        action = sleepy_app::render::float_host::show_float_actions_with_material(
            ui,
            state,
            egui::pos2(220.0, 180.0),
            stacked,
            appearance,
        );
    });
    (output, action)
}

fn settled_actions(
    ctx: &egui::Context,
    state: &mut CourseFloatState,
    appearance: &sleepy_app::render::float_host::FloatActionAppearance,
    stacked: bool,
) -> egui::FullOutput {
    let mut output = egui::FullOutput::default();
    for time in [0.0, 1.0, 2.0] {
        output.append(action_frame(ctx, state, appearance, stacked, action_input(time, vec![])).0);
    }
    output
}

#[test]
fn float_capsules_use_shared_material_only_with_glass_theme_and_capability() {
    use sleepy_glass::pipeline::decide::PipelineTier;
    for dark in [false, true] {
        for stacked in [false, true] {
            for (glass, tier, callbacks) in [
                (false, Some(PipelineTier::Full), 0),
                (true, None, 0),
                (true, Some(PipelineTier::TintOnly), 0),
                (true, Some(PipelineTier::Full), if stacked { 2 } else { 1 }),
                (
                    true,
                    Some(PipelineTier::BlurVibrancy),
                    if stacked { 2 } else { 1 },
                ),
            ] {
                let ctx = egui::Context::default();
                sleepy_app::theme::fonts::install_fonts(&ctx);
                let appearance = action_appearance(glass, dark, tier, 1.0);
                let mut output = settled_actions(&ctx, &mut lifted_state(), &appearance, stacked);
                let actual = output
                    .shapes
                    .iter()
                    .filter(|shape| matches!(shape.shape, egui::Shape::Callback(_)))
                    .count();
                let has_solid = output.shapes.iter().any(|shape| matches!(&shape.shape, egui::Shape::Rect(r) if r.fill == appearance.theme.scheme.surface_container_high && r.blur_width == 0.0));
                let initialized = output
                    .textures_delta
                    .set
                    .values()
                    .flatten()
                    .any(|delta| delta.pos.is_none());
                output.textures_delta.clear();
                assert_eq!(
                    actual, callbacks,
                    "glass={glass}, dark={dark}, tier={tier:?}, stacked={stacked}"
                );
                assert!(initialized, "保留首帧创建的字体图集");
                assert_eq!(has_solid, !glass || tier.is_none());
            }
        }
    }
}

#[test]
fn float_capsules_match_label_padding_divider_and_separate_edge_hits() {
    for stacked in [false, true] {
        let ctx = egui::Context::default();
        sleepy_app::theme::fonts::install_fonts(&ctx);
        let appearance = action_appearance(false, false, None, 1.5);
        let mut state = lifted_state();
        let mut output = settled_actions(&ctx, &mut state, &appearance, stacked);
        let labels: Vec<_> = output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::Text(text)
                    if ["occurrence_adjust", "occurrence_delete"]
                        .iter()
                        .any(|key| {
                            text.galley.job.text == sleepy_app::render::strings::resolve_string(key)
                        }) =>
                {
                    Some(text)
                }
                _ => None,
            })
            .collect();
        assert_eq!(labels.len(), 2);
        for (index, label) in labels.iter().enumerate() {
            let format = &label.galley.job.sections[0].format;
            assert_eq!(format.font_id.size, 18.0);
            assert_eq!(
                format.font_id.family,
                sleepy_app::theme::fonts::bold_family()
            );
            assert_eq!(format.line_height, Some(20.0));
            assert_eq!(
                format.color,
                if index == 0 {
                    appearance.theme.scheme.primary
                } else {
                    appearance.theme.scheme.error
                }
            );
        }
        let dividers = output.shapes.iter().filter(|shape| matches!(&shape.shape, egui::Shape::Rect(r) if r.rect.size() == egui::vec2(1.0, 20.0) && r.fill == appearance.theme.scheme.outline_variant)).count();
        assert_eq!(dividers, usize::from(!stacked));
        if stacked {
            assert!(state.popup_row_bounds.is_none());
            let edit = state.popup_edit_bounds.unwrap();
            let delete = state.popup_delete_bounds.unwrap();
            assert!(edit.bottom < state.y && delete.top > state.y + state.height);
            assert!((edit.right - edit.left - labels[0].galley.size().x - 42.0).abs() < 0.01);
            assert!((edit.bottom - edit.top - labels[0].galley.size().y - 24.0).abs() < 0.01);
            assert!(
                !state.popup_bounds_list().iter().any(|bounds| bounds
                    .contains(state.x + state.width / 2.0, state.y + state.height / 2.0)),
                "两枚胶囊之间的卡体不能被登记成菜单热区"
            );
        } else {
            assert!(state.popup_edit_bounds.is_none() && state.popup_delete_bounds.is_none());
            let row = state.popup_row_bounds.unwrap();
            let expected_width = labels
                .iter()
                .map(|label| label.galley.size().x + 42.0)
                .sum::<f32>()
                + 1.0;
            assert!((row.right - row.left - expected_width).abs() < 0.01);
        }
        output.textures_delta.clear();
    }
}

#[test]
fn float_capsule_padding_dispatches_both_existing_actions() {
    use sleepy_app::render::float_host::FloatAction;
    for glass in [false, true] {
        for stacked in [false, true] {
            for (key, expected) in [
                ("occurrence_adjust", FloatAction::Adjust),
                ("occurrence_delete", FloatAction::Delete),
            ] {
                let ctx = egui::Context::default();
                sleepy_app::theme::fonts::install_fonts(&ctx);
                let appearance = action_appearance(
                    glass,
                    false,
                    Some(sleepy_glass::pipeline::decide::PipelineTier::Full),
                    1.0,
                );
                let mut state = lifted_state();
                let mut output = settled_actions(&ctx, &mut state, &appearance, stacked);
                let target = output
                    .shapes
                    .iter()
                    .find_map(|shape| match &shape.shape {
                        egui::Shape::Text(text)
                            if text.galley.job.text
                                == sleepy_app::render::strings::resolve_string(key) =>
                        {
                            Some(text.pos + egui::vec2(-7.0, text.galley.size().y / 2.0))
                        }
                        _ => None,
                    })
                    .expect("可见的操作文字");
                for (time, pressed) in [(3.0, true), (3.05, false)] {
                    let (frame, action) = action_frame(
                        &ctx,
                        &mut state,
                        &appearance,
                        stacked,
                        action_input(
                            time,
                            vec![
                                egui::Event::PointerMoved(target),
                                egui::Event::PointerButton {
                                    pos: target,
                                    button: egui::PointerButton::Primary,
                                    pressed,
                                    modifiers: egui::Modifiers::NONE,
                                },
                            ],
                        ),
                    );
                    output.append(frame);
                    assert_eq!(action, if pressed { None } else { Some(expected) });
                }
                state.dragging = true;
                output.append(
                    action_frame(
                        &ctx,
                        &mut state,
                        &appearance,
                        stacked,
                        action_input(5.0, vec![]),
                    )
                    .0,
                );
                assert!(
                    state.popup_bounds_list().is_empty(),
                    "拖拽后清掉所有菜单热区"
                );
                output.textures_delta.clear();
            }
        }
    }
}

#[test]
fn spring_then_frames_interpolate_with_bezier_and_complete_at_origin() {
    let mut state = lifted_state();
    let mut host = FloatReturnHost::new();
    // 拖离原位后松手: springFloatBack 唤醒归位。
    state.x = 110.0;
    state.y = 220.0;
    state.height = 60.0;
    state.spring_float_back();
    // 首帧 dt=0: 作用域建立, 起点快照, 位置不动。
    host.advance(&mut state, 0.0);
    assert!(host.scope().active_launch().is_some(), "凭据应建立作用域");
    assert_eq!(state.x, 110.0);
    // 半程: 贝塞尔(0.1,0.1,0,1) 前快后慢, eased(0.5)≈0.895 > 线性 0.5。
    host.advance(&mut state, RETURN_ANIM_SECONDS / 2.0);
    let progress = (110.0 - state.x) / (110.0 - 10.0);
    assert!(
        progress > 0.6,
        "半程应走贝塞尔前快段, 实际线性进度 {progress}"
    );
    assert!(state.x > 10.0, "半程不得越过原位: {}", state.x);
    // 播完: complete 落回原位并关闭作用域。
    host.advance(&mut state, RETURN_ANIM_SECONDS);
    assert_eq!(state.x, 10.0);
    assert_eq!(state.y, 20.0);
    assert_eq!(state.height, 40.0);
    assert!(host.scope().active_launch().is_none(), "播完作用域应关闭");
}

#[test]
fn relift_cancels_inflight_return_scope() {
    let mut state = lifted_state();
    let mut host = FloatReturnHost::new();
    state.x = 110.0;
    state.spring_float_back();
    host.advance(&mut state, RETURN_ANIM_SECONDS / 4.0);
    let old = *host.scope().active_launch().expect("在途凭据");
    // 归位中同 id 重 lift: returnTick 归零 + 代次翻新 → 旧作用域取消。
    let course = state.course.clone().unwrap();
    state.lift(
        course,
        FloatLift {
            day: 1,
            week: 3,
            start_node: 1,
            end_node: 2,
            x: 30.0,
            y: 50.0,
            width: 80.0,
            height: 40.0,
            is_grey: false,
        },
    );
    host.advance(&mut state, RETURN_ANIM_SECONDS / 4.0);
    assert!(
        host.scope().active_launch().is_none(),
        "重 lift 应取消旧作用域"
    );
    assert_eq!(state.x, 30.0, "取消后不得再写回旧插值");
    // 旧凭据直接写回必被拒。
    assert!(!host
        .scope_mut()
        .try_write_frame(&mut state, &old, 999.0, 999.0, 999.0));
}

#[test]
fn tick_collision_1_0_1_old_credential_still_rejected() {
    let mut state = lifted_state();
    let mut host = FloatReturnHost::new();
    state.spring_float_back(); // tick 1, gen 1
    host.advance(&mut state, 0.0);
    let old = *host.scope().active_launch().expect("tick1 凭据");
    assert_eq!(old.return_tick, 1);
    // lift 归零 tick(1→0), 再 spring(0→1): tick 数值回到 1, 代次已翻新。
    let course = state.course.clone().unwrap();
    state.lift(
        course,
        FloatLift {
            day: 1,
            week: 3,
            start_node: 1,
            end_node: 2,
            x: 10.0,
            y: 20.0,
            width: 80.0,
            height: 40.0,
            is_grey: false,
        },
    );
    state.spring_float_back(); // tick 1, gen 3
    host.advance(&mut state, 0.0);
    let new = *host.scope().active_launch().expect("新凭据");
    assert_eq!(new.return_tick, 1);
    assert_ne!(new.generation, old.generation);
    // 旧凭据(tick 同值)写回必拒: 仅比 tick 会在 1→0→1 碰撞时误放行。
    let before = (state.x, state.y);
    assert!(!host
        .scope_mut()
        .try_write_frame(&mut state, &old, 500.0, 500.0, 500.0));
    assert_eq!((state.x, state.y), before);
}

#[test]
fn dragging_frames_are_dropped_silently() {
    let mut state = lifted_state();
    let mut host = FloatReturnHost::new();
    state.x = 110.0;
    state.spring_float_back();
    host.advance(&mut state, 0.0);
    // 归位中重新拖拽: admits 门闩拒写, 位置保持拖拽值。
    state.dragging = true;
    state.x = 150.0;
    host.advance(&mut state, RETURN_ANIM_SECONDS / 2.0);
    assert_eq!(state.x, 150.0, "拖拽中帧必被静默丢弃");
    // 松手(非拖拽)后动画继续写回。
    state.dragging = false;
    host.advance(&mut state, RETURN_ANIM_SECONDS);
    assert_eq!(state.x, 10.0, "播完仍应落回原位");
}

#[test]
fn idle_host_without_lift_is_noop() {
    let mut state = CourseFloatState::default();
    let mut host = FloatReturnHost::new();
    host.advance(&mut state, 1.0);
    assert!(host.scope().active_launch().is_none());
    assert_eq!(state.x, 0.0);
}
// ==================== 浮卡卡体绘制(N4: CourseOverlayCard 对位) ====================

/// 录制浮卡矩形(圆角, 底色)。
fn record_card(
    state: &CourseFloatState,
    scale: f32,
    corner_ratio: f32,
    argb: u32,
) -> (egui::CornerRadius, egui::Color32) {
    use egui::{Context, RawInput, Shape};
    use sleepy_app::theme::fonts::install_fonts;
    let ctx = Context::default();
    install_fonts(&ctx);
    let input = RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(800.0, 600.0),
        )),
        ..Default::default()
    };
    let env = sleepy_app::render::pages::SchedulePageEnv {
        scale,
        corner_ratio,
        ..Default::default()
    };
    let scheme = sleepy_app::theme::palette::light_scheme();
    let style = sleepy_app::render::pages::ScheduleCardStyle::default();
    let mut output = ctx.run_ui(input, |ui| {
        sleepy_app::render::float_host::paint_float_card(
            ui,
            state,
            &env,
            &scheme,
            &style,
            false,
            |_| argb,
        );
    });
    output.textures_delta.clear();
    output
        .shapes
        .iter()
        .filter_map(|c| match &c.shape {
            // 义务 12 后卡体前先落阴影(同矩形 blur>0), 卡体取无 blur 矩形。
            Shape::Rect(r) if (r.rect.width() - 80.0).abs() < 0.5 && r.blur_width == 0.0 => {
                Some((r.corner_radius, r.fill))
            }
            _ => None,
        })
        .next()
        .expect("浮卡矩形应被绘制")
}

#[test]
fn float_card_corner_follows_scale_not_peek_progress_even_on_edge_drag() {
    // N4(基线 FloatOccurrence.kt:487/CourseTableView.kt:1739): 拖拽浮卡 =
    // CourseOverlayCard, 圆角恒 course_card_corner_dp(12*scale*cornerRatio),
    // 与 peek_progress/edge_dir 无关。scale=2.0 progress=0.3 定向破
    // progress 当 scale 的 conflating(16*0.3=4.8 是发明值);
    // peek 0/16 取侧(16*scale=32)属 FloatEdgePeek 预览条, 禁 graft 到卡体。
    let mut state = lifted_state();
    state.dragging = true;
    state.edge_dir = -1;
    state.peek_progress = 0.3;
    let (corner, _) = record_card(&state, 2.0, 1.0, 0xFF303F9F);
    assert_eq!(
        corner.nw, 24,
        "卡体圆角 12*scale=24, 非 16*progress=4.8: {corner:?}"
    );
    assert_eq!(corner.ne, 24, "卡体四角同值, 无 peek 取侧: {corner:?}");
    assert_eq!(corner.se, 24);
    assert_eq!(corner.sw, 24);
    // progress 推到 1.0 圆角恒定(基线 progress 只驱动预览条 alpha/shrink)。
    state.peek_progress = 1.0;
    let (corner_full, _) = record_card(&state, 2.0, 1.0, 0xFF303F9F);
    assert_eq!(corner_full, corner, "圆角禁随拖拽进度变化");
    // cornerRatio 消费单点: 0.5 → 12。
    let (corner_half, _) = record_card(&state, 2.0, 0.5, 0xFF303F9F);
    assert_eq!(
        corner_half.nw, 12,
        "12*scale*cornerRatio=12: {corner_half:?}"
    );
}

#[test]
fn float_card_body_paints_course_color_not_surface_gray() {
    // N4: 卡体底 = pick 课色(CourseOverlayCard bg=pickCourseColor),
    // 禁 surface_container_high 灰底发明。
    use sleepy_app::theme::palette::light_scheme;
    let state = lifted_state();
    let (_, fill) = record_card(&state, 1.0, 1.0, 0xFF303F9F);
    assert_eq!(
        fill,
        egui::Color32::from_rgb(0x30, 0x3F, 0x9F),
        "卡体底应为课色"
    );
    assert_ne!(fill, light_scheme().surface_container_high, "禁灰底");
}

#[test]
fn float_card_paint_idle_uses_course_card_corner() {
    // 非拖拽同构: 圆角仍走 course_card_corner_dp 单点(scale=1 ratio=1 → 12),
    // 非 16dp 硬编码。
    let state = lifted_state();
    let (corner, _) = record_card(&state, 1.0, 1.0, 0xFF303F9F);
    assert_eq!(corner.nw, 12);
    assert_eq!(corner.ne, 12);
    assert_eq!(corner.se, 12);
    assert_eq!(corner.sw, 12);
}

#[test]
fn peek_corner_single_point_scale_slot_semantics_for_deferred_preview_bar() {
    // N4 记档锁: peek 0/16 取侧属 FloatEdgePeek 预览条(EdgePeek.kt:91-95,
    // 圆角恒 16*scale, progress 只驱动 alpha/shrink)。预览条绘制本批递延
    // (host-runtime/后续绘制批), 此锁保证未来接线时 scale 槽语义不被
    // progress 污染: scale=2.0 → 32, 而非 progress=0.3 → 4.8。
    let c = sleepy_app::render::peek::peek_corner_radii(-1, 2.0);
    assert_eq!(c.top_right, 32.0, "16*scale=32");
    assert_eq!(c.bottom_right, 32.0);
    assert_eq!(c.top_left, 0.0, "左 peek 外缘直角");
    assert_eq!(c.bottom_left, 0.0);
}

// ==================== 浮起遮罩绘制(G07-059 批次 2 接线) ====================

/// 录制 paint_float_scrim 的输出图元(如有)。
fn record_scrim(state: &CourseFloatState, current_week: i32) -> egui::FullOutput {
    use egui::{Context, RawInput};
    use sleepy_app::theme::fonts::install_fonts;
    let ctx = Context::default();
    install_fonts(&ctx);
    let input = RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(800.0, 600.0),
        )),
        ..Default::default()
    };
    let scheme = sleepy_app::theme::palette::light_scheme();
    let grid_rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(300.0, 200.0));
    let mut output = ctx.run_ui(input, |ui| {
        sleepy_app::render::float_host::paint_float_scrim(
            ui.painter(),
            grid_rect,
            state,
            current_week,
            &scheme,
        );
    });
    output.textures_delta.clear();
    output
}

fn scrim_rect(out: &egui::FullOutput) -> Option<egui::epaint::RectShape> {
    out.shapes.iter().find_map(|c| match &c.shape {
        egui::Shape::Rect(r) if (r.rect.width() - 300.0).abs() < 0.5 => Some(r.clone()),
        _ => None,
    })
}

#[test]
fn scrim_painted_when_active_idle_same_week() {
    let state = lifted_state();
    let out = record_scrim(&state, state.week);
    let rect = scrim_rect(&out).expect("活跃且未拖拽同周应画遮罩矩形");
    assert_eq!(rect.rect.width(), 300.0);
    assert_eq!(rect.rect.height(), 200.0);
    assert_eq!(rect.corner_radius.nw, 16, "圆角复用 GRID_BG_CORNER_DP=16");
    // scrim_alpha_for(31) 固定 API31+ 分支 0.12 → 0.12*255 四舍五入 = 31。
    assert_eq!(rect.fill.a(), 31);
    let scheme = sleepy_app::theme::palette::light_scheme();
    assert_eq!(
        (rect.fill.r(), rect.fill.g(), rect.fill.b()),
        (scheme.scrim.r(), scheme.scrim.g(), scheme.scrim.b()),
        "遮罩色取 scheme.scrim"
    );
}

#[test]
fn scrim_not_painted_while_dragging() {
    let mut state = lifted_state();
    state.dragging = true;
    let out = record_scrim(&state, state.week);
    assert!(scrim_rect(&out).is_none(), "拖拽中不应画遮罩");
}

#[test]
fn scrim_not_painted_on_other_week_page() {
    let state = lifted_state();
    let out = record_scrim(&state, state.week + 1);
    assert!(scrim_rect(&out).is_none(), "非同周宿主页不应画遮罩");
}

#[test]
fn scrim_not_painted_when_not_active() {
    let state = CourseFloatState::default();
    let out = record_scrim(&state, state.week);
    assert!(scrim_rect(&out).is_none(), "未浮起不应画遮罩");
}
