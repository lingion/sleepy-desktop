//! 义务5: Dock 四层光学 pane 装配契约(纯 CPU, 不触 GPU)。
//! 真源: LiquidGlassNavigationBar.kt(基线 b356e2349)
//!   :127-136 tabViewDockLayout(四 tab 88.25 校准) / :379 阴影房 12dp
//!   :180 lensBackdrop=combine(backdrop, platterBackdrop)
//!   :262-270 paintedLensRect / :530-616 platter 层 / :620-664 外部字形层
//!   :664-855 lens 层 / :857-953 lensContent 层。
//! 本机禁 GPU 实跑; 验证=编码指令序列/RT 尺寸/uniforms 装配值契约锁,
//! 真渲染归 CI xvfb+llvmpipe(desktop-2 矩阵)。
//!
//! 桌面 RT 域约定(执行器时序报告同文): backdrop/platter/lensBackdrop/
//! glyphs 四块 RT 同在载体域(756×172px, 62+12×2 dp × density);
//! platter 光学 pass 以 LoadOp::Load 叠在已捕获的 bg/border/沉底之上,
//! origin_px=platter 在载体 RT 内的 px 原点(0,24), clear 槽 (0,0) 恰对
//! platter 左上, 采样像素与基线 paneOrigin=sourceOriginPx 路径逐像素一致。

use sleepy_app::glass_host::dock_frame::{
    execute_dock_steps, glyph_capture_shapes, paint_dock_frame, pane_for_target,
    plan_dock_capture_ids, DockCommand, DockGlyph,
};
use sleepy_app::glass_host::plan::{plan_frame, CaptureRole, DrawTarget, PlanError, Step};
use sleepy_app::render::nav::{
    assemble_dock_frame, dock_capture_requests, dock_content_geometry, dock_optical_frame,
    lens_carrier_origin_px, resting_platter_paint, tab_view_dock_layout, DockFrameInput,
    DockLayerKind, DockPaneSpec, DOCK_BACKDROP_ID, DOCK_BLUR_TEMP_ID, DOCK_GLYPHS_ID, DOCK_HAZE_ID,
    DOCK_LENS_BACKDROP_ID, DOCK_LENS_CONTENT_DEPTH, DOCK_PLATTER_ID, DOCK_PLATTER_SOURCE_ID,
    DOCK_SHADOW_ROOM_DP,
};
use sleepy_app::shell::nav::NavForm;
use sleepy_app::shell::tabs::Tab;
use sleepy_app::theme::palette::{dark_scheme, light_scheme};
use sleepy_glass::contour::{DockPlatterShape, LiquidGlassCornerRadii};
use sleepy_glass::material::{ColorScheme, LiquidGlassGlow, LiquidGlassStyle};
use sleepy_glass::physics::dock::{self, BAR_HEIGHT, BAR_PADDING};
use sleepy_glass::pipeline::decide::PipelineTier;
use sleepy_glass::pipeline::frame::rt_spec;
use sleepy_glass::pipeline::uniforms::{ContourInput, HeadInput};
use sleepy_glass::pipeline::wire::uniform_bytes;
use sleepy_glass::shape::{Rect2, Size2};

// 固定装配输入: Dock 载体 x∈[21,399](EDGE_MARGIN 21), y∈[706,792]
// (62+12×2 阴影房=86dp), density 2, 四 tab, position=1, lift=1。
fn sample_input() -> DockFrameInput {
    DockFrameInput {
        carrier_rect: egui::Rect::from_min_size(egui::pos2(21.0, 706.0), egui::vec2(378.0, 86.0)),
        density: 2.0,
        count: 4,
        position: 1.0,
        lift: 1.0,
        jelly: 0.0,
        stretch_y: None,
        glow: LiquidGlassGlow::NONE,
        scheme: light_scheme(),
        dark: false,
        tier: PipelineTier::Full,
    }
}

fn sample_glyphs() -> Vec<DockGlyph> {
    let rect = egui::Rect::from_min_size(egui::pos2(21.0, 706.0), egui::vec2(378.0, 86.0));
    vec![DockGlyph {
        shape: egui::epaint::RectShape::new(
            rect,
            0.0,
            egui::Color32::from_gray(40),
            egui::Stroke::NONE,
            egui::epaint::StrokeKind::Middle,
        )
        .into(),
        clip_rect: rect,
    }]
}

fn glass_scheme() -> ColorScheme {
    ColorScheme {
        surface_container_highest: sleepy_glass::material::Color::from_argb(0xFFE6E0E9),
    }
}

// tabViewDockLayout :127-136 逐字: span=333(iOS 26.5 TabView 375pt 持有者
// 扣 EDGE_MARGIN×2)时自然座位 81.25+8=89.25 已过 88.25 下限, 走自然生长
// 路径(公式为准, :117 注释的 88.25pt 是静止参照不是 333 处的公式值);
// 下限恰在 span=329 咬合(80.25×4+8)。
#[test]
fn android_tab_view_dock_layout_calibrated_333_span() {
    let layout = tab_view_dock_layout(333.0, 4);
    assert_eq!(layout.lens, 89.25);
    let pitch = (333.0f32 - 89.25) / 3.0;
    assert_eq!(layout.pitch, pitch);
    assert_eq!(layout.inset, (89.25 - pitch) / 2.0);
    // 88.25 校准常数在自然座位恰等宽处咬合。
    let bite = tab_view_dock_layout(329.0, 4);
    assert_eq!(bite.lens, 88.25);
}

// 更窄 span: 自然 pitch+padding×2 < 88.25 时 lens 仍托底 88.25(:132 max)。
#[test]
fn android_tab_view_dock_layout_four_tab_floor_88_25() {
    let layout = tab_view_dock_layout(200.0, 4);
    assert_eq!(layout.lens, 88.25);
    let pitch = (200.0f32 - 88.25) / 3.0;
    assert_eq!(layout.pitch, pitch);
    assert_eq!(layout.inset, (88.25 - pitch) / 2.0);
}

// 更宽 span: 自然座位宽过 88.25 时 lens 随 pitch+padding×2 生长(:132)。
#[test]
fn android_tab_view_dock_layout_four_tab_natural_growth() {
    let layout = tab_view_dock_layout(500.0, 4);
    let natural_pitch = (500.0f32 - BAR_PADDING * 2.0) / 4.0;
    let lens = natural_pitch + BAR_PADDING * 2.0;
    assert!(lens > 88.25);
    assert_eq!(layout.lens, lens);
    assert_eq!(layout.pitch, natural_pitch);
    assert_eq!(layout.inset, (lens - natural_pitch) / 2.0);
}

// coerceAtMost(span)(:132): span 小于 88.25 时 lens 封顶到 span。
#[test]
fn android_tab_view_dock_layout_lens_coerced_to_span() {
    let layout = tab_view_dock_layout(60.0, 4);
    assert_eq!(layout.lens, 60.0);
    let pitch = (60.0f32 - 60.0) / 3.0;
    assert_eq!(layout.pitch, pitch);
    assert_eq!(layout.inset, (60.0 - pitch) / 2.0);
}

// count != 4 一律委托 FlClashDockPhysics.dockLayout(:128), 禁复制其策略。
#[test]
fn android_tab_view_dock_layout_other_counts_delegate() {
    for count in [2, 3, 5] {
        let span = 300.0;
        assert_eq!(
            tab_view_dock_layout(span, count),
            dock::dock_layout(span, count)
        );
    }
}

// Java Math.max NaN 传播(:132): kotlin_max 单点, Rust f32::max 会吞 NaN。
#[test]
fn android_tab_view_dock_layout_nan_propagates() {
    let layout = tab_view_dock_layout(f32::NAN, 4);
    assert!(layout.lens.is_nan());
    assert!(layout.pitch.is_nan());
    assert!(layout.inset.is_nan());
}

// :245-248 spanDp=max(1f, barWidthPx/density − BAR_PADDING×2), 入参物理 px。
#[test]
fn android_dock_content_geometry_clamps_span_to_one() {
    let (span, layout) = dock_content_geometry(4.0, 2.0, 4);
    assert_eq!(span, 1.0);
    assert_eq!(layout, tab_view_dock_layout(1.0, 4));
}

// 378dp 载体 → span 370, 四 tab 自然生长路径; paintedLensRect(:262-270)
// lift=1/jelly=0: growth=16, lensW=layout.lens+16, left=(pos+0.5)p−lensW/2,
// 高 54+16=70, top=(54−70)/2=−8。
#[test]
fn android_dock_content_geometry_378_bar_and_painted_lens() {
    let (span, layout) = dock_content_geometry(378.0, 1.0, 4);
    assert_eq!(span, 370.0);
    assert_eq!(layout, tab_view_dock_layout(370.0, 4));
    let r = dock::lens_rect(
        1.0,
        0.0,
        layout.pitch,
        layout.lens,
        BAR_HEIGHT - BAR_PADDING * 2.0,
        1.0,
        None,
    );
    let lens_w = layout.lens + 16.0;
    assert_eq!(r.width(), lens_w);
    assert_eq!(r.height(), 70.0);
    assert_eq!(r.left, 1.5 * layout.pitch - lens_w / 2.0);
    assert_eq!(r.top, -8.0);
}

// 捕获 id/role 固定表(Full 档七块): 载体域场景/platter 域源裁剪/platter
// 层输出/lensBackdrop 合成/字形/haze 双图谱/中间趟。
#[test]
fn android_dock_capture_roles_fixed() {
    let captures = dock_capture_requests(PipelineTier::Full);
    let expect = [
        (DOCK_BACKDROP_ID, CaptureRole::Backdrop),
        (DOCK_PLATTER_SOURCE_ID, CaptureRole::Backdrop),
        (DOCK_PLATTER_ID, CaptureRole::Backdrop),
        (DOCK_LENS_BACKDROP_ID, CaptureRole::LensBackdrop),
        (DOCK_GLYPHS_ID, CaptureRole::LensContent),
        (DOCK_HAZE_ID, CaptureRole::HazeSource),
        (DOCK_BLUR_TEMP_ID, CaptureRole::HazeSource),
    ];
    assert_eq!(captures.len(), expect.len());
    for (c, (id, role)) in captures.iter().zip(expect) {
        assert_eq!(c.id, id);
        assert_eq!(c.role, role);
    }
}

fn kind_of(spec: &DockPaneSpec) -> DockLayerKind {
    match spec {
        DockPaneSpec::Platter { .. } => DockLayerKind::Platter,
        DockPaneSpec::Lens { .. } => DockLayerKind::Lens,
        DockPaneSpec::LensContent { .. } => DockLayerKind::LensContent,
    }
}

// 四层 plan_frame 契约: 全部捕获先行(插入序), pane 深度升序
// platter(0)→lens(1)→lensContent(2); platter 写 Capture(DOCK_PLATTER_ID)
// 供 lensBackdrop 合成, lens/lensContent 落主屏。
#[test]
fn android_dock_four_layer_plan_step_order() {
    let input = sample_input();
    let frame = assemble_dock_frame(&input);
    let steps = plan_frame(&frame.captures, &frame.panes).expect("四层规划必须过 plan_frame");
    let captures = &frame.captures;
    let panes = &frame.panes;
    let mut expected: Vec<Step> = (0..captures.len()).map(Step::Capture).collect();
    let mut order: Vec<usize> = (0..panes.len()).collect();
    order.sort_by(|a, b| panes[*a].depth.partial_cmp(&panes[*b].depth).unwrap());
    expected.extend(order.iter().map(|i| Step::Pane(*i)));
    assert_eq!(steps, expected);
    assert_eq!(panes.len(), 3);
    assert_eq!(kind_of(&frame.specs[0]), DockLayerKind::Platter);
    assert_eq!(kind_of(&frame.specs[1]), DockLayerKind::Lens);
    assert_eq!(kind_of(&frame.specs[2]), DockLayerKind::LensContent);
    assert_eq!(frame.specs[0].pane_request().source, DOCK_HAZE_ID);
    assert_eq!(
        frame.specs[0].pane_request().target,
        DrawTarget::Capture(DOCK_PLATTER_ID)
    );
    assert_eq!(frame.specs[1].pane_request().source, DOCK_LENS_BACKDROP_ID);
    assert_eq!(frame.specs[1].pane_request().target, DrawTarget::Screen);
    assert_eq!(frame.specs[2].pane_request().source, DOCK_GLYPHS_ID);
    assert_eq!(frame.specs[2].pane_request().target, DrawTarget::Screen);
    assert_eq!(frame.specs[2].pane_request().depth, DOCK_LENS_CONTENT_DEPTH);
    assert!(frame.specs[0].pane_request().depth < frame.specs[1].pane_request().depth);
    assert!(frame.specs[1].pane_request().depth < DOCK_LENS_CONTENT_DEPTH);
}

// 漏层显式错误(plan.rs 同一不变量): 去掉 platter 输出 capture → MissingCapture。
#[test]
fn android_dock_plan_missing_capture_is_explicit() {
    let frame = assemble_dock_frame(&sample_input());
    let trimmed: Vec<_> = frame
        .captures
        .iter()
        .copied()
        .filter(|c| c.id != DOCK_PLATTER_ID)
        .collect();
    assert_eq!(
        plan_frame(&trimmed, &frame.panes),
        Err(PlanError::MissingCapture(DOCK_PLATTER_ID))
    );
}

// 经典形态/TintOnly/渲染器缺失一律 None(dock_glass_plan 同闸)。
#[test]
fn android_dock_frame_gated_by_form_and_tier() {
    let input = sample_input();
    assert!(dock_optical_frame(NavForm::GlassDock, Some(PipelineTier::Full), &input).is_some());
    assert!(dock_optical_frame(
        NavForm::GlassAttachedNavigationBar,
        Some(PipelineTier::BlurVibrancy),
        &input
    )
    .is_some());
    assert!(dock_optical_frame(NavForm::GlassDock, Some(PipelineTier::TintOnly), &input).is_none());
    assert!(dock_optical_frame(NavForm::GlassDock, None, &input).is_none());
    assert!(
        dock_optical_frame(NavForm::PillNavigationBar, Some(PipelineTier::Full), &input).is_none()
    );
    assert!(dock_optical_frame(NavForm::Rail, Some(PipelineTier::Full), &input).is_none());
}

// RT 尺寸表: 载体域四块 756×172px(:379 shadowRoomDp=12, 62+24=86dp);
// platter 源裁剪 756×124px; haze 双图谱与中间趟走 haze_atlas 单点。
// mip=1/sample=1 全表。
#[test]
fn android_dock_rt_sizes_follow_baseline_domains() {
    let input = sample_input();
    let frame = assemble_dock_frame(&input);
    let sizes = plan_dock_capture_ids(&input);
    let by_id = |id: u32| sizes.iter().find(|(i, _)| *i == id).unwrap().1;
    assert_eq!(by_id(DOCK_BACKDROP_ID), [756.0, 172.0]);
    assert_eq!(by_id(DOCK_PLATTER_SOURCE_ID), [756.0, 124.0]);
    assert_eq!(by_id(DOCK_PLATTER_ID), [756.0, 172.0]);
    assert_eq!(by_id(DOCK_LENS_BACKDROP_ID), [756.0, 172.0]);
    assert_eq!(by_id(DOCK_GLYPHS_ID), [756.0, 172.0]);
    let atlas = frame.platter_atlas.expect("pill haze>0 必有双图谱");
    assert_eq!(by_id(DOCK_HAZE_ID), atlas.size_px);
    assert_eq!(
        by_id(DOCK_BLUR_TEMP_ID),
        [
            atlas.clear_bounds_px.width(),
            atlas.clear_bounds_px.height()
        ]
    );
    for (_, size) in &sizes {
        let spec = rt_spec(sleepy_glass::pipeline::frame::RtKind::Backdrop, *size);
        assert_eq!(spec.mip_level_count, 1);
        assert_eq!(spec.sample_count, 1);
        assert_eq!(spec.width, size[0].ceil() as u32);
        assert_eq!(spec.height, size[1].ceil() as u32);
    }
}

// lens 原点(:757-758): leftPx=(BAR_PADDING+inset+lensRect.left)×density,
// topPx=(shadowRoom 12+BAR_PADDING+lensRect.top)×density。
#[test]
fn android_lens_carrier_origin_matches_baseline_formula() {
    let input = sample_input();
    let (span, layout) = dock_content_geometry(756.0, 2.0, 4);
    assert_eq!(span, 370.0);
    let r = dock::lens_rect(1.0, 0.0, layout.pitch, layout.lens, 54.0, 1.0, None);
    let origin = lens_carrier_origin_px(&input, layout, r);
    let left = (BAR_PADDING + layout.inset + r.left) * 2.0;
    let top = (DOCK_SHADOW_ROOM_DP + BAR_PADDING + r.top) * 2.0;
    assert_eq!(origin, [left, top]);
}

// platter uniforms(:575-586 drawPlainBackdrop + Effect.kt:92-167):
// pill 材质, haze 双图谱路径。桌面 platter pass 以 LoadOp::Load 叠在
// 载体域 platter RT 的 (0,24)px, origin_px=(0,24); clear 槽零原点采样
// 与基线 paneOrigin=sourceOriginPx 路径逐像素一致(域约定见文件头)。
#[test]
fn android_platter_uniforms_match_baseline_assembly() {
    let input = sample_input();
    let frame = assemble_dock_frame(&input);
    let atlas = frame.platter_atlas.unwrap();
    // hazeAtlas 单点: sizePx=756×124, hazeBlurPx=15.6×2=31.2, sampled=0,
    // effectOrigin=(0,0)(platter 域源裁剪自身即原点)。
    let expect_atlas =
        sleepy_glass::pipeline::atlas::haze_atlas([756.0, 124.0], [0.0, 0.0], 31.2, 0.0, 0.0);
    assert_eq!(atlas, expect_atlas);
    let (clear_s, haze_s) = sleepy_glass::pipeline::wire::haze_sampling_pair(&atlas, 2.0);
    let style = LiquidGlassStyle::pill(&glass_scheme(), false);
    let mut shape = DockPlatterShape::new(0.01);
    let size_px = Size2::new(756.0, 124.0);
    // exactContoursFor 只认保留条目的 px 路径(Clone 保 id); outline 喂
    // opticalProfile.path 的 dp 路径(Clone 保 id, matchingProfile 命中)。
    let px = shape
        .create_outline(size_px, 2.0)
        .expect("Generic 分支")
        .clone();
    let exact = shape.exact_contours_for(&px).expect("exact 描述符");
    let profile = shape.optical_profile(size_px, 2.0).expect("正尺寸必有剖面");
    let outline = profile.path.clone();
    let head = HeadInput {
        size_dp: [378.0, 62.0],
        origin_px: [0.0, 24.0],
        density: 2.0,
        stretch: 1.0,
        atlas_size_px: atlas.size_px,
        sampling: clear_s,
        haze_sampling: Some(haze_s),
        held_frost_texel_px: 0.0,
        frost_radius_sampling: false,
        veil: [0.0; 4],
        corners_dp: [31.0; 4],
        circular_corners: false,
    };
    let contour = ContourInput {
        size_dp: [378.0, 62.0],
        corners: LiquidGlassCornerRadii::uniform(31.0),
        glow: LiquidGlassGlow::NONE,
        density: 2.0,
        outline: Some(&outline),
        dual_contours: None,
        goo: None,
        rim: None,
        exact_contours: Some(&exact),
        cached_outline_profile: Some(profile),
        tolerance: 0.01,
    };
    let manual =
        sleepy_app::glass_host::pipeline::assemble_full_pane_uniforms(&head, &contour, &style);
    let DockPaneSpec::Platter { uniforms, fallback } = &frame.specs[0] else {
        panic!("specs[0] 必须是 platter")
    };
    assert_eq!(uniform_bytes(uniforms), uniform_bytes(&manual));
    assert_eq!(uniforms.u_size, atlas.size_px);
    assert_eq!(uniforms.u_haze, 0.72);
    // pill 未覆写 bevel → 构造器默认 20.0(LiquidGlassStyle.kt:153); blur=0(:449)。
    assert_eq!(uniforms.u_shape[2], 20.0);
    assert_eq!(uniforms.u_shape[3], 0.0);
    assert_eq!(uniforms.u_corners, [31.0; 4]);
    assert_eq!(uniforms.u_frame, [-0.0, -12.0, 0.5, 0.5]);
    // BlurVibrancy 回退面: tint=surfaceContainer α.88, 1dp 边框 0x1F000000。
    assert_eq!(fallback.tint[3], 0.88);
    assert_eq!(
        fallback.border,
        sleepy_glass::fallback::dock_border_color(false)
    );
    assert_eq!(fallback.corners, [31.0; 4]);
}

// lens uniforms(:766-785): lens 材质 scale(lift), stretch=1, atlasSize=
// 载体 756×172px, sampling=载体整域, glow=touchGlow, 四角=高/2 圆弧开关开。
#[test]
fn android_lens_uniforms_match_baseline_build() {
    let input = sample_input();
    let frame = assemble_dock_frame(&input);
    let (_, layout) = dock_content_geometry(756.0, 2.0, 4);
    let r = dock::lens_rect(1.0, 0.0, layout.pitch, layout.lens, 54.0, 1.0, None);
    let origin = lens_carrier_origin_px(&input, layout, r);
    let style = LiquidGlassStyle::lens(&glass_scheme(), false).scale(1.0);
    let radius = r.height() / 2.0;
    let head = HeadInput {
        size_dp: [r.width(), r.height()],
        origin_px: origin,
        density: 2.0,
        stretch: 1.0,
        atlas_size_px: [756.0, 172.0],
        sampling: sleepy_glass::pipeline::atlas::sampling(
            origin,
            2.0,
            Rect2::new(0.0, 0.0, 756.0, 172.0),
        ),
        haze_sampling: None,
        held_frost_texel_px: 0.0,
        frost_radius_sampling: false,
        veil: [0.0; 4],
        corners_dp: [radius; 4],
        circular_corners: true,
    };
    let contour = ContourInput {
        size_dp: [r.width(), r.height()],
        corners: LiquidGlassCornerRadii::uniform(radius),
        glow: input.glow,
        density: 2.0,
        outline: None,
        dual_contours: None,
        goo: None,
        rim: None,
        exact_contours: None,
        cached_outline_profile: None,
        tolerance: 0.01,
    };
    let manual =
        sleepy_app::glass_host::pipeline::assemble_full_pane_uniforms(&head, &contour, &style);
    let DockPaneSpec::Lens { uniforms, .. } = &frame.specs[1] else {
        panic!("specs[1] 必须是 lens")
    };
    assert_eq!(uniform_bytes(uniforms), uniform_bytes(&manual));
    assert_eq!(uniforms.u_size, [756.0, 172.0]);
    assert_eq!(uniforms.u_corners, [35.0; 4]);
    assert_eq!(uniforms.u_circular_corners, 1.0);
    assert_eq!(uniforms.u_haze, 0.0);
    assert_eq!(
        uniforms.u_haze_sample,
        sleepy_glass::pipeline::uniforms::NO_HAZE_SAMPLE
    );
    assert_eq!(uniforms.u_optics[0], -4.3);
}

// lensContent uniforms(:893-916): lensContent 材质 scale(lift), glow 恒
// LiquidGlassGlow.None(:913), 其余几何与 lens 同式。
#[test]
fn android_lens_content_uniforms_force_glow_none() {
    let mut input = sample_input();
    input.glow = LiquidGlassGlow {
        center: (30.0, 20.0),
        reach: 28.0,
        strength: 0.06,
        wash: 0.7,
    };
    let frame = assemble_dock_frame(&input);
    let (_, layout) = dock_content_geometry(756.0, 2.0, 4);
    let r = dock::lens_rect(1.0, 0.0, layout.pitch, layout.lens, 54.0, 1.0, None);
    let origin = lens_carrier_origin_px(&input, layout, r);
    let style = LiquidGlassStyle::lens_content(&glass_scheme(), false).scale(1.0);
    let radius = r.height() / 2.0;
    let head = HeadInput {
        size_dp: [r.width(), r.height()],
        origin_px: origin,
        density: 2.0,
        stretch: 1.0,
        atlas_size_px: [756.0, 172.0],
        sampling: sleepy_glass::pipeline::atlas::sampling(
            origin,
            2.0,
            Rect2::new(0.0, 0.0, 756.0, 172.0),
        ),
        haze_sampling: None,
        held_frost_texel_px: 0.0,
        frost_radius_sampling: false,
        veil: [0.0; 4],
        corners_dp: [radius; 4],
        circular_corners: true,
    };
    let contour = ContourInput {
        size_dp: [r.width(), r.height()],
        corners: LiquidGlassCornerRadii::uniform(radius),
        glow: LiquidGlassGlow::NONE,
        density: 2.0,
        outline: None,
        dual_contours: None,
        goo: None,
        rim: None,
        exact_contours: None,
        cached_outline_profile: None,
        tolerance: 0.01,
    };
    let manual =
        sleepy_app::glass_host::pipeline::assemble_full_pane_uniforms(&head, &contour, &style);
    let DockPaneSpec::LensContent { uniforms, .. } = &frame.specs[2] else {
        panic!("specs[2] 必须是 lensContent")
    };
    assert_eq!(uniform_bytes(uniforms), uniform_bytes(&manual));
    assert_eq!(uniforms.u_optics[0], 14.0);
    let DockPaneSpec::Lens {
        uniforms: lens_u, ..
    } = &frame.specs[1]
    else {
        unreachable!()
    };
    assert_eq!(lens_u.u_optics[0], -4.3);
}

// scale(lift) 强度渐变(:766/:895): lift=0.5 时 lens 折射减半, 深度剖面
// (bevel/rimWidth)保持; 装配走同一 style.scale 单点。
#[test]
fn android_lens_scale_follows_lift() {
    let mut input = sample_input();
    input.lift = 0.5;
    let frame = assemble_dock_frame(&input);
    let DockPaneSpec::Lens { uniforms, .. } = &frame.specs[1] else {
        unreachable!()
    };
    assert_eq!(uniforms.u_optics[0], -4.3 * 0.5);
    assert_eq!(uniforms.u_shape[2], 5.5);
}

// 暗色 pill(:433-443): 饱和 1.925; 回退面 tint α.72 + White α.12 边框。
#[test]
fn android_platter_dark_material_and_fallback() {
    let mut input = sample_input();
    input.dark = true;
    input.scheme = dark_scheme();
    let frame = assemble_dock_frame(&input);
    let DockPaneSpec::Platter { uniforms, fallback } = &frame.specs[0] else {
        unreachable!()
    };
    assert_eq!(uniforms.u_optics[1], 1.925);
    assert_eq!(fallback.tint[3], 0.72);
    assert_eq!(
        fallback.border,
        sleepy_glass::fallback::dock_border_color(true)
    );
}

// BlurVibrancy 档: 同一四层结构, platter 走 standard(style) 单点
// (Effect.kt:61-74 haze→整片 blur), 无 haze 双图谱, platter 直接采
// platter 域源裁剪并写载体域 platter 层。
#[test]
fn android_blur_vibrancy_tier_keeps_four_layers() {
    let mut input = sample_input();
    input.tier = PipelineTier::BlurVibrancy;
    let frame = assemble_dock_frame(&input);
    assert_eq!(frame.specs.len(), 3);
    assert!(frame.platter_atlas.is_none(), "降级档无 haze 双图谱");
    assert_eq!(frame.specs[0].pane_request().source, DOCK_PLATTER_SOURCE_ID);
    assert_eq!(
        frame.specs[0].pane_request().target,
        DrawTarget::Capture(DOCK_PLATTER_ID)
    );
    let DockPaneSpec::Platter { fallback, .. } = &frame.specs[0] else {
        unreachable!()
    };
    assert_eq!(fallback.params[0], 1.0, "BlurVibrancy blurEnabled=1");
    let captures = dock_capture_requests(PipelineTier::BlurVibrancy);
    assert!(!captures
        .iter()
        .any(|c| c.id == DOCK_HAZE_ID || c.id == DOCK_BLUR_TEMP_ID));
}

// 沉底底盘(:594-616): lift<1 才画, 位置在 platter padding 内
// (leftPx=(inset+lensRect.left)×density, 无阴影房偏移), 色=
// secondaryContainer α×(1−lift); lift≥1 不画。
#[test]
fn android_resting_platter_paint_gates_and_fades() {
    let mut input = sample_input();
    input.lift = 1.0;
    assert!(resting_platter_paint(&input).is_none());
    input.lift = 0.25;
    let paint = resting_platter_paint(&input).expect("lift<1 必画沉底");
    let (_, layout) = dock_content_geometry(756.0, 2.0, 4);
    let r = dock::lens_rect(1.0, 0.0, layout.pitch, layout.lens, 54.0, 0.25, None);
    let left = layout.inset + r.left;
    let top = r.top;
    assert_eq!(paint.rect.min.x, 21.0 + BAR_PADDING + left);
    assert_eq!(
        paint.rect.min.y,
        706.0 + DOCK_SHADOW_ROOM_DP + BAR_PADDING + top
    );
    assert_eq!(paint.rect.width(), r.width());
    assert_eq!(paint.radius, r.height() / 2.0);
    let base = light_scheme().secondary_container;
    // Color32 预乘存储; Compose copy(alpha) 对位直 alpha 通道比较。
    let straight = paint.color.to_srgba_unmultiplied();
    assert_eq!(straight[0], base.r());
    let expect_a = (base.a() as f32 / 255.0 * (1.0 - 0.25) * 255.0).round() as u8;
    assert_eq!(straight[3], expect_a);
}

// 执行器编码指令序列(Full, lift=1): 七捕获先行 → haze copy+两趟高斯 →
// platter 光学 pass(Load 叠 bg) → lensBackdrop copy+blit → lens →
// lensContent; 每 pass draw(0..3,0..1)。viewport/scissor 同锁。
#[test]
fn android_executor_encodes_baseline_command_sequence() {
    let input = sample_input();
    let frame = assemble_dock_frame(&input);
    let steps = plan_frame(&frame.captures, &frame.panes).unwrap();
    let sizes = plan_dock_capture_ids(&input);
    let atlas = frame.platter_atlas.unwrap();
    let log = execute_dock_steps(&input, &frame, &steps, &sizes);
    // 场景捕获只录 egui 内容四块(haze/中间趟是纯 GPU 合成目标, 不录场景)。
    let mut expected: Vec<DockCommand> = [
        DOCK_BACKDROP_ID,
        DOCK_PLATTER_SOURCE_ID,
        DOCK_PLATTER_ID,
        DOCK_GLYPHS_ID,
    ]
    .iter()
    .map(|id| DockCommand::RenderCapture { id: *id })
    .collect();
    expected.push(DockCommand::CopyTexture {
        from: DOCK_PLATTER_SOURCE_ID,
        to: DOCK_HAZE_ID,
    });
    // 旧图谱路径 radius 单位 → HWUI sigma 换算单点(Effect.kt:270 createBlurEffect)。
    let sigma = sleepy_glass::fallback::android_blur_radius_to_sigma(atlas.remaining_blur_px);
    expected.push(DockCommand::BlurPass {
        from: DOCK_HAZE_ID,
        to: DOCK_BLUR_TEMP_ID,
        horizontal: true,
        sigma_px: sigma,
    });
    expected.push(DockCommand::BlurPass {
        from: DOCK_BLUR_TEMP_ID,
        to: DOCK_HAZE_ID,
        horizontal: false,
        sigma_px: sigma,
    });
    // platter pass: 载体 RT 内 (0,24,756,124), Load 叠已捕获 bg/border/沉底。
    expected.push(DockCommand::GlassPass {
        source: DOCK_HAZE_ID,
        target: DrawTarget::Capture(DOCK_PLATTER_ID),
        viewport_px: [0.0, 24.0, 756.0, 124.0],
        scissor_px: [0, 24, 756, 124],
    });
    // 层1 主屏可见面(:575 drawPlainBackdrop 在自身 bg 之上): 同 uniforms
    // 画屏幕 platter 域(42,1436,756,124), 不受 lift 闸。
    expected.push(DockCommand::GlassPass {
        source: DOCK_HAZE_ID,
        target: DrawTarget::Screen,
        viewport_px: [42.0, 1436.0, 756.0, 124.0],
        scissor_px: [42, 1436, 756, 124],
    });
    expected.push(DockCommand::CopyTexture {
        from: DOCK_BACKDROP_ID,
        to: DOCK_LENS_BACKDROP_ID,
    });
    expected.push(DockCommand::BlitOver {
        from: DOCK_PLATTER_ID,
        to: DOCK_LENS_BACKDROP_ID,
    });
    // lens/lensContent: viewport=载体屏幕 px(42,1412,756,172),
    // scissor=lens 屏幕 px(215,1428,229,140)。
    let lens_vp = [42.0, 1412.0, 756.0, 172.0];
    let lens_sc = [215, 1428, 229, 140];
    expected.push(DockCommand::GlassPass {
        source: DOCK_LENS_BACKDROP_ID,
        target: DrawTarget::Screen,
        viewport_px: lens_vp,
        scissor_px: lens_sc,
    });
    expected.push(DockCommand::GlassPass {
        source: DOCK_GLYPHS_ID,
        target: DrawTarget::Screen,
        viewport_px: lens_vp,
        scissor_px: lens_sc,
    });
    assert_eq!(log, expected);
}

// lift≤0.001(:751/:893 闸): lens/lensContent 光学 pass 不编码,
// platter 与合成仍在(沉底底盘承担选中指示)。
#[test]
fn android_executor_rest_lift_skips_lens_passes() {
    let mut input = sample_input();
    input.lift = 0.0;
    let frame = assemble_dock_frame(&input);
    let steps = plan_frame(&frame.captures, &frame.panes).unwrap();
    let sizes = plan_dock_capture_ids(&input);
    let log = execute_dock_steps(&input, &frame, &steps, &sizes);
    // 静置: lens/lensContent 主屏 pass 不编码, platter 可见面仍在(:575 恒画)。
    let screen_passes: Vec<_> = log
        .iter()
        .filter(|c| {
            matches!(
                c,
                DockCommand::GlassPass {
                    target: DrawTarget::Screen,
                    ..
                }
            )
        })
        .collect();
    assert_eq!(screen_passes.len(), 1);
    assert!(matches!(
        screen_passes[0],
        DockCommand::GlassPass {
            source: DOCK_HAZE_ID,
            viewport_px: [42.0, 1436.0, 756.0, 124.0],
            ..
        }
    ));
    assert!(log.iter().any(|c| matches!(
        c,
        DockCommand::GlassPass {
            target: DrawTarget::Capture(_),
            ..
        }
    )));
}

// σ≤0 haze 恒等(wire.haze_blur_pass_pair None): 两趟高斯不编码, copy 仍在。
#[test]
fn android_executor_skips_blur_when_sigma_zero() {
    let input = sample_input();
    let mut frame = assemble_dock_frame(&input);
    let mut atlas = frame.platter_atlas.unwrap();
    atlas.remaining_blur_px = 0.0;
    frame.platter_atlas = Some(atlas);
    let steps = plan_frame(&frame.captures, &frame.panes).unwrap();
    let sizes = plan_dock_capture_ids(&input);
    let log = execute_dock_steps(&input, &frame, &steps, &sizes);
    assert!(log.contains(&DockCommand::CopyTexture {
        from: DOCK_PLATTER_SOURCE_ID,
        to: DOCK_HAZE_ID
    }));
    assert!(!log
        .iter()
        .any(|c| matches!(c, DockCommand::BlurPass { .. })));
}

// TintOnly 误入执行器: 无 GPU 光学/高斯 pass(纯 CPU 档不装光学)。
#[test]
fn android_executor_tint_only_encodes_no_glass_pass() {
    let mut input = sample_input();
    input.tier = PipelineTier::TintOnly;
    let frame = assemble_dock_frame(&input);
    let steps = plan_frame(&frame.captures, &frame.panes).unwrap();
    let sizes = plan_dock_capture_ids(&input);
    let log = execute_dock_steps(&input, &frame, &steps, &sizes);
    assert!(!log.iter().any(|c| matches!(
        c,
        DockCommand::GlassPass { .. } | DockCommand::BlurPass { .. }
    )));
}

// 缺失 RT 显式报错(plan.rs 不变量执行层): sizes 少一块 → panic。
#[test]
fn android_executor_missing_rt_is_explicit() {
    let input = sample_input();
    let frame = assemble_dock_frame(&input);
    let steps = plan_frame(&frame.captures, &frame.panes).unwrap();
    let sizes: Vec<_> = plan_dock_capture_ids(&input)
        .into_iter()
        .filter(|(id, _)| *id != DOCK_GLYPHS_ID)
        .collect();
    let result = std::panic::catch_unwind(|| execute_dock_steps(&input, &frame, &steps, &sizes));
    assert!(result.is_err(), "漏 RT 必须显式 panic 不静默");
}

// 字形捕获域平移: 载体窗口坐标 → RT 本地(减载体原点), clip 同步平移。
#[test]
fn android_glyph_capture_shapes_translate_to_carrier_local() {
    let input = sample_input();
    let glyphs = sample_glyphs();
    let shapes = glyph_capture_shapes(&glyphs, input.carrier_rect.min);
    assert_eq!(shapes.len(), 1);
    let egui::epaint::Shape::Rect(r) = &shapes[0].shape else {
        panic!("矩形须保持")
    };
    assert_eq!(r.rect.min, egui::pos2(0.0, 0.0));
    assert_eq!(shapes[0].clip_rect.min, egui::pos2(0.0, 0.0));
}

// 四 tab 顺序恒等 ordered_tabs(:970 DestinationsRow 按 items 序);
// 装配消费 count=4 的布局路径, lens 宽随 paintedLensRect。
#[test]
fn android_dock_frame_consumes_four_tabs() {
    let tabs = sleepy_app::shell::tabs::ordered_tabs(false);
    assert_eq!(tabs.len(), 4);
    assert_eq!(tabs[0], Tab::Schedule);
    let input = sample_input();
    let frame = assemble_dock_frame(&input);
    let (_, layout) = dock_content_geometry(
        input.carrier_rect.width() * input.density,
        input.density,
        tabs.len() as i32,
    );
    let DockPaneSpec::Lens { uniforms, .. } = &frame.specs[1] else {
        unreachable!()
    };
    let r = dock::lens_rect(
        input.position,
        0.0,
        layout.pitch,
        layout.lens,
        54.0,
        input.lift,
        None,
    );
    assert_eq!(uniforms.u_shape[0], r.width());
}

// 修复轮1 P1-1: prepare 的 GlassPass 臂原按 (source,target) 严格反查 pane,
// 而 execute_dock_steps 为层1 主屏可见面额外发射 GlassPass{source=platter源,
// target=Screen}(panes 里 platter 的 target 是 Capture) — 严格反查必
// panic("glass pass belongs to a planned pane"), 生产 GlassDock 首帧即炸。
// 本锁: 四档组合(Full/BlurVibrancy × lift 1/0)日志里每条 GlassPass 都必须
// 经生产映射单点 resolve_glass_pass_pane 解析到 pane(prepare 同函数)。
#[test]
fn android_prepare_pass_mapping_covers_every_logged_pass() {
    for (tier, lift) in [
        (PipelineTier::Full, 1.0),
        (PipelineTier::Full, 0.0),
        (PipelineTier::BlurVibrancy, 1.0),
        (PipelineTier::BlurVibrancy, 0.0),
    ] {
        let mut input = sample_input();
        input.tier = tier;
        input.lift = lift;
        let frame = assemble_dock_frame(&input);
        let steps = plan_frame(&frame.captures, &frame.panes).unwrap();
        let sizes = plan_dock_capture_ids(&input);
        let log = execute_dock_steps(&input, &frame, &steps, &sizes);
        for cmd in &log {
            if let DockCommand::GlassPass { source, target, .. } = *cmd {
                let idx = sleepy_app::glass_host::dock_frame::resolve_glass_pass_pane(
                    &frame.panes,
                    source,
                    target,
                );
                assert!(
                    idx.is_some(),
                    "tier={tier:?} lift={lift} GlassPass{{source:{source}, target:{target:?}}} 映射无命中, prepare 必 panic"
                );
            }
        }
    }
}

// P1-1 语义锁: 主屏可见面回退命中 platter pane(spec 同材质), 严格命中
// 优先不回退; 未知 source 的 Screen pass 不静默错配(仍 None → prepare
// 显式 panic 不变量保留)。
#[test]
fn android_prepare_pass_mapping_fallback_semantics() {
    let input = sample_input();
    let frame = assemble_dock_frame(&input);
    let platter_source = frame.panes[0].source;
    assert_eq!(
        platter_source, DOCK_HAZE_ID,
        "Full 档 platter 采 haze 双图谱"
    );
    // 层1 主屏可见面: (HAZE, Screen) 严格无命中, 回退到 platter pane。
    let idx = sleepy_app::glass_host::dock_frame::resolve_glass_pass_pane(
        &frame.panes,
        platter_source,
        DrawTarget::Screen,
    );
    assert_eq!(idx, Some(0));
    assert_eq!(frame.specs[idx.unwrap()].kind(), DockLayerKind::Platter);
    // 严格命中优先: lens 的 (LENS_BACKDROP, Screen) 命中自身 pane 不回退。
    let lens_idx = sleepy_app::glass_host::dock_frame::resolve_glass_pass_pane(
        &frame.panes,
        DOCK_LENS_BACKDROP_ID,
        DrawTarget::Screen,
    );
    assert_eq!(lens_idx, Some(1));
    assert_eq!(frame.specs[lens_idx.unwrap()].kind(), DockLayerKind::Lens);
    // Capture 目标不回退: (HAZE, Capture(GLYPHS)) 无命中即 None。
    assert_eq!(
        sleepy_app::glass_host::dock_frame::resolve_glass_pass_pane(
            &frame.panes,
            platter_source,
            DrawTarget::Capture(DOCK_GLYPHS_ID),
        ),
        None
    );
    // 未知 source 的 Screen pass: None(prepare 显式 panic 不变量保留)。
    assert_eq!(
        sleepy_app::glass_host::dock_frame::resolve_glass_pass_pane(
            &frame.panes,
            999,
            DrawTarget::Screen,
        ),
        None
    );
    // 降级档: platter 采源裁剪, (PLATTER_SOURCE, Screen) 同样回退命中。
    let mut blur_input = sample_input();
    blur_input.tier = PipelineTier::BlurVibrancy;
    let blur_frame = assemble_dock_frame(&blur_input);
    assert_eq!(blur_frame.panes[0].source, DOCK_PLATTER_SOURCE_ID);
    let blur_idx = sleepy_app::glass_host::dock_frame::resolve_glass_pass_pane(
        &blur_frame.panes,
        DOCK_PLATTER_SOURCE_ID,
        DrawTarget::Screen,
    );
    assert_eq!(blur_idx, Some(0));
    assert_eq!(
        blur_frame.specs[blur_idx.unwrap()].kind(),
        DockLayerKind::Platter
    );
}

fn frame_origins(spec: &DockPaneSpec) -> ([f32; 4], [f32; 4]) {
    match spec {
        DockPaneSpec::Platter { uniforms, fallback }
        | DockPaneSpec::Lens { uniforms, fallback }
        | DockPaneSpec::LensContent { uniforms, fallback } => (uniforms.u_frame, fallback.frame),
    }
}

#[test]
fn screen_passes_subtract_carrier_origin() {
    let input = sample_input();
    let frame = assemble_dock_frame(&input);
    let origin = input.carrier_rect.min;
    for spec in &frame.specs {
        let (before_uniform, before_fallback) = frame_origins(spec);
        let (uniform, fallback) = frame_origins(&pane_for_target(spec, DrawTarget::Screen, origin));
        assert!((before_uniform[0] - uniform[0] - 21.0).abs() < 1e-4);
        assert!((before_uniform[1] - uniform[1] - 706.0).abs() < 1e-4);
        assert_eq!(uniform[2], before_uniform[2]);
        assert_eq!(uniform[3], before_uniform[3]);
        assert!((before_fallback[0] - fallback[0] - 21.0).abs() < 1e-4);
        assert!((before_fallback[1] - fallback[1] - 706.0).abs() < 1e-4);
        assert_eq!(fallback[2], before_fallback[2]);
        assert_eq!(fallback[3], before_fallback[3]);
        let (captured_uniform, captured_fallback) = frame_origins(&pane_for_target(
            spec,
            DrawTarget::Capture(DOCK_PLATTER_ID),
            origin,
        ));
        assert_eq!(captured_uniform, before_uniform);
        assert_eq!(captured_fallback, before_fallback);
    }
}

#[test]
fn platter_paints_below_glyphs_and_lens_above() {
    for lift in [0.0f32, 1.0] {
        let ctx = egui::Context::default();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            let mut input = sample_input();
            input.lift = lift;
            let frame = assemble_dock_frame(&input);
            let platter_slot = ui.painter().add(egui::Shape::Noop);
            ui.painter().text(
                egui::pos2(0.0, 0.0),
                egui::Align2::LEFT_TOP,
                "glyph",
                egui::FontId::proportional(12.0),
                egui::Color32::BLACK,
            );
            paint_dock_frame(
                ui.painter(),
                platter_slot,
                input,
                frame,
                Vec::new(),
                Vec::new(),
            );
        });
        output.textures_delta.clear();
        let text_index = output
            .shapes
            .iter()
            .position(|clipped| matches!(clipped.shape, egui::Shape::Text(_)))
            .expect("glyph text painted");
        let callbacks: Vec<usize> = output
            .shapes
            .iter()
            .enumerate()
            .filter(|(_, clipped)| matches!(clipped.shape, egui::Shape::Callback(_)))
            .map(|(index, _)| index)
            .collect();
        assert_eq!(callbacks.len(), 2);
        assert!(callbacks[0] < text_index);
        assert!(callbacks[callbacks.len() - 1] > text_index);
    }
}
