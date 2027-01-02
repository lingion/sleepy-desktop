//! render-1 新增组件: 子页通用外壳样式(SleepySubpageScaffold.kt 全文件)。
//!
//! 基线证据(冻结 b356e2349):
//! - SleepySubpageScaffold.kt:32-35 文档注释: 统一 TopAppBar 颜色、pinned 滚动行为
//!   + nestedScroll 接线、以及跨主题 44/48dp 返回键人体工学;
//! - :62-87 navigationIcon: glasmioChromeEnabled() 为真走
//!   GlasmioIsolatedIconButton(Rounded.ArrowBack), 否则走
//!   GlassIconButton(Outlined.ArrowBack)。glasmioChromeEnabled() 判据
//!   (GlasmioChromeBridge.kt:93-94) = API>=31 && LocalUiStyle==LiquidGlass,
//!   不要求 glass host 存在(与 SettingsStyle.is_glasmio 的 "LiquidGlass && host"
//!   不同); 桌面把 API 门槛折算为 "只要 LiquidGlass 即进 glasmio chrome 分支",
//!   与 week_nav_form(G10 控制器裁决 6) 同一口径。glasmio 分支=44dp 触控靶,
//!   其余(classic)=48dp(GlassIconButton 默认触控靶 GlassControlLayout.touchTarget,
//!   GlassButtons.kt:62, 与 AccordionControls.kt:117 GlassIconButton.size(48.dp) 同族);
//! - :95-101 TopAppBarDefaults.topAppBarColors: containerColor=background,
//!   scrolledContainerColor=surfaceContainer, title/nav/action 均 onBackground;
//! - M-130(MASTER_LEDGER.md:159, MAB-15/MBK-02 合并): 现状偏差三点
//!   ①返回键为带底框普通按钮(应为无框 48/44dp 图标按钮)
//!   ②内容滚动区无左右 16 内边距(应补齐, 对齐 SettingsLayout.pageInset)
//!   ③标题文案未走文案表(应走 render::strings::resolve_string)。
//!
//! 固定顶栏、课程编辑外壳和页面过渡共用此入口。主标签过渡已经由
//! route_seam/nav_shell 消费；main.rs 的子页分派与外壳接线由集成包完成。
//! 所有材质经 SeatFrameExecutor::into_shape()，截图直接消费这些绘制函数。

use crate::render::icons::{paint_icon, ARROW_BACK_OUTLINED, ARROW_BACK_ROUNDED};
use crate::render::strings::resolve_string;
use crate::screens::mine::settings::layout::SettingsStyle;
use crate::theme::palette::WakeUpColorScheme;
use crate::theme::type_scale::{text_format, TypeToken};

/// SleepyMotion.kt:40 and TabPage.kt:31-50. All lengths are logical dp.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PagePose {
    pub scale: f32,
    pub translation_y: f32,
    pub alpha: f32,
    pub running: bool,
}

impl PagePose {
    pub const REST: Self = Self {
        scale: 1.0,
        translation_y: 0.0,
        alpha: 1.0,
        running: false,
    };

    pub fn transform(self, rect: egui::Rect) -> egui::emath::TSTransform {
        egui::emath::TSTransform::from_translation(
            rect.center().to_vec2() * (1.0 - self.scale) + egui::vec2(0.0, self.translation_y),
        ) * egui::emath::TSTransform::from_scaling(self.scale)
    }
}

fn fast_spatial_progress(elapsed: f64) -> (f32, bool) {
    // MaterialTheme.motionScheme.fastSpatialSpec(), expressive token family.
    let spring = sleepy_glass::physics::SpringDescription::with_damping_ratio(1.0, 800.0, 0.6)
        .expect("constant spatial spring");
    let simulation = sleepy_glass::physics::SpringSimulation::new(spring, 0.0, 1.0, 0.0);
    let elapsed = elapsed.max(0.0);
    if simulation.is_done(elapsed) {
        (1.0, false)
    } else {
        (simulation.x(elapsed) as f32, true)
    }
}

pub fn page_enter_pose(elapsed: f64, rise: bool) -> PagePose {
    let (progress, running) = fast_spatial_progress(elapsed);
    PagePose {
        scale: 0.97 + 0.03 * progress,
        translation_y: if rise { 8.0 * (1.0 - progress) } else { 0.0 },
        alpha: 1.0,
        running,
    }
}

/// SleepyMotion.kt:79-86. Push and pop use this same outgoing specification.
pub fn page_exit_pose(elapsed: f64, from_scale: f32) -> PagePose {
    let (progress, spatial_running) = fast_spatial_progress(elapsed);
    let spring = sleepy_glass::physics::SpringDescription::with_damping_ratio(1.0, 3800.0, 1.0)
        .expect("constant fast effects spring");
    let fade = sleepy_glass::physics::SpringSimulation::new(spring, 1.0, 0.0, 0.0);
    let elapsed = elapsed.max(0.0);
    let effects_running = !fade.is_done(elapsed);
    PagePose {
        scale: from_scale + (0.97 - from_scale) * progress,
        translation_y: 0.0,
        alpha: if effects_running {
            fade.x(elapsed) as f32
        } else {
            0.0
        }
        .clamp(0.0, 1.0),
        running: spatial_running || effects_running,
    }
}

#[derive(Clone)]
struct PageSnapshot {
    shapes: Vec<egui::epaint::ClippedShape>,
    // A previous page may drop its image handle immediately after navigation.
    // Retain managed textures until its outgoing snapshot has finished fading.
    _textures: Vec<egui::TextureHandle>,
}

fn snapshot_page(
    ctx: &egui::Context,
    layer: egui::LayerId,
    start: usize,
    inverse: egui::emath::TSTransform,
) -> PageSnapshot {
    fn texture_ids(shape: &egui::Shape, ids: &mut Vec<egui::TextureId>) {
        if let egui::Shape::Vec(shapes) = shape {
            for shape in shapes {
                texture_ids(shape, ids);
            }
        } else {
            let id = shape.texture_id();
            if matches!(id, egui::TextureId::Managed(_)) && !ids.contains(&id) {
                ids.push(id);
            }
        }
    }
    let shapes: Vec<_> = ctx.graphics(|g| {
        g.get(layer).map_or_else(Vec::new, |list| {
            list.all_entries()
                .skip(start)
                .cloned()
                .map(|mut entry| {
                    entry.transform(inverse);
                    entry
                })
                .collect()
        })
    });
    let mut ids = Vec::new();
    for entry in &shapes {
        texture_ids(&entry.shape, &mut ids);
    }
    let manager = ctx.tex_manager();
    let textures = ids
        .into_iter()
        .filter_map(|id| {
            let mut lock = manager.write();
            if lock.meta(id).is_some() {
                lock.retain(id);
                drop(lock);
                Some(egui::TextureHandle::new(manager.clone(), id))
            } else {
                None
            }
        })
        .collect();
    PageSnapshot {
        shapes,
        _textures: textures,
    }
}

#[derive(Clone)]
struct SubpageEntryState {
    target: egui::Id,
    started_at: Option<f64>,
    last_pose: PagePose,
    last: Option<PageSnapshot>,
    outgoing: Option<(PageSnapshot, f32)>,
}

pub struct PageContentResponse<R> {
    pub inner: R,
    pub response: egui::Response,
    pub pose: PagePose,
}

/// Moving content cannot accept clicks at its old logical coordinates. Restore
/// the painter alpha after disabling input so the entering page stays opaque.
pub fn freeze_page_input(ui: &mut egui::Ui) {
    let opacity = ui.painter().opacity();
    ui.disable();
    ui.set_opacity(opacity);
}

/// Wrap the complete main/subpage dispatch on every frame with one stable slot.
/// A route instance key (including stack depth) changes on either push or pop.
/// Only the incoming closure executes; outgoing pages are inert paint snapshots.
/// A rapid new route discards the older outgoing snapshot and starts opaque.
///
/// egui cannot modulate custom GPU callback alpha. Ordinary text/meshes fade here;
/// whole-page glass callback compositing still needs GPU verification/integration.
pub fn show_subpage_transition<R>(
    ui: &mut egui::Ui,
    slot: egui::Id,
    target: egui::Id,
    background: egui::Color32,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> PageContentResponse<R> {
    let now = ui.input(|i| i.time);
    let state_id = slot.with("subpage-entry");
    let mut state = ui
        .ctx()
        .data_mut(|d| d.get_temp::<SubpageEntryState>(state_id))
        .unwrap_or(SubpageEntryState {
            target,
            started_at: None,
            last_pose: PagePose::REST,
            last: None,
            outgoing: None,
        });
    if target != state.target {
        state.outgoing = state.last.take().map(|page| (page, state.last_pose.scale));
        state.target = target;
        state.started_at = Some(now);
    }
    if ui.style().animation_time == 0.0 {
        state.started_at = None;
        state.outgoing = None;
    }
    let rect = ui.max_rect();
    ui.painter().rect_filled(rect, 0.0, background);
    let elapsed = state.started_at.map_or(0.0, |at| now - at);
    let incoming_pose = state
        .started_at
        .map_or(PagePose::REST, |_| page_enter_pose(elapsed, false));
    let mut running = incoming_pose.running;
    if let Some((page, from_scale)) = &state.outgoing {
        let outgoing_pose = page_exit_pose(elapsed, *from_scale);
        running |= outgoing_pose.running;
        let mut painter = ui.painter().clone();
        painter.set_opacity(outgoing_pose.alpha);
        for entry in &page.shapes {
            let mut entry = entry.clone();
            entry.transform(outgoing_pose.transform(rect));
            let index = painter
                .with_clip_rect(entry.clip_rect)
                .add(entry.shape.clone());
            ui.ctx().graphics_mut(|g| {
                g.entry(ui.layer_id()).mutate_shape(index, |shape| {
                    shape.transform_after_tessellation = entry.transform_after_tessellation;
                })
            });
        }
    }
    let start = ui
        .ctx()
        .graphics(|g| g.get(ui.layer_id()).map_or(0, |list| list.next_idx().0));
    let response = ui.scope_builder(
        egui::UiBuilder::new()
            .id_salt((slot, target))
            .max_rect(rect),
        |ui| {
            ui.with_visual_transform(incoming_pose.transform(rect), |ui| {
                ui.set_clip_rect(incoming_pose.transform(rect).inverse().mul_rect(rect));
                if incoming_pose.running {
                    freeze_page_input(ui);
                }
                ui.painter().rect_filled(rect, 0.0, background);
                add_contents(ui)
            })
            .inner
        },
    );
    state.last = Some(snapshot_page(
        ui.ctx(),
        ui.layer_id(),
        start,
        incoming_pose.transform(rect).inverse(),
    ));
    state.last_pose = incoming_pose;
    if running {
        ui.ctx().request_repaint();
    } else {
        state.started_at = None;
        state.outgoing = None;
    }
    ui.ctx().data_mut(|d| d.insert_temp(state_id, state));
    PageContentResponse {
        inner: response.inner,
        response: response.response,
        pose: incoming_pose,
    }
}

#[derive(Clone)]
struct TabEntryState {
    selected: egui::Id,
    started_at: Option<f64>,
}

/// The first page is at rest. Each subsequent key starts one new tree, never
/// recomposing an outgoing tab. The stable slot id must not contain the tab key.
pub fn show_tab_content<R>(
    ui: &mut egui::Ui,
    slot: egui::Id,
    selected: egui::Id,
    background: egui::Color32,
    add_contents: impl FnOnce(&mut egui::Ui) -> R,
) -> PageContentResponse<R> {
    let now = ui.input(|i| i.time);
    let state_id = slot.with("tab-entry");
    let mut state = ui
        .ctx()
        .data_mut(|d| d.get_temp::<TabEntryState>(state_id))
        .unwrap_or(TabEntryState {
            selected,
            started_at: None,
        });
    if state.selected != selected {
        state.selected = selected;
        state.started_at = Some(now);
    }
    let pose = if ui.style().animation_time == 0.0 {
        PagePose::REST
    } else {
        state
            .started_at
            .map_or(PagePose::REST, |at| page_enter_pose(now - at, true))
    };
    if pose.running {
        ui.ctx().request_repaint();
    } else {
        state.started_at = None;
    }
    ui.ctx().data_mut(|d| d.insert_temp(state_id, state));
    let rect = ui.max_rect();
    ui.painter().rect_filled(rect, 0.0, background);
    let response = ui.scope_builder(
        egui::UiBuilder::new()
            .id_salt((slot, selected))
            .max_rect(rect),
        |ui| {
            ui.with_visual_transform(pose.transform(rect), |ui| {
                ui.set_clip_rect(pose.transform(rect).inverse().mul_rect(rect));
                if pose.running {
                    freeze_page_input(ui);
                }
                ui.painter().rect_filled(rect, 0.0, background);
                add_contents(ui)
            })
            .inner
        },
    );
    PageContentResponse {
        inner: response.inner,
        response: response.response,
        pose,
    }
}

#[derive(Clone)]
struct TimedSpring {
    value: sleepy_glass::physics::SpringState,
    time: f64,
}

pub fn chrome_spring(
    ui: &egui::Ui,
    id: egui::Id,
    initial: f32,
    target: f32,
    description: sleepy_glass::physics::SpringDescription,
) -> f32 {
    let now = ui.input(|i| i.time);
    let mut motion = ui
        .ctx()
        .data_mut(|d| d.get_temp::<TimedSpring>(id))
        .unwrap_or_else(|| TimedSpring {
            value: sleepy_glass::physics::SpringState::new(initial),
            time: now,
        });
    motion.value.tick_delta((now - motion.time).max(0.0));
    motion.time = now;
    if motion.value.target != target {
        motion.value.spring_to(target, description);
    }
    if ui.style().animation_time == 0.0 {
        motion.value.jump_to(target);
    }
    if motion.value.is_running {
        ui.ctx().request_repaint();
    }
    let value = motion.value.value;
    ui.ctx().data_mut(|d| d.insert_temp(id, motion));
    value
}

pub fn control_press_lift(ui: &egui::Ui, response: &egui::Response) -> f32 {
    chrome_spring(
        ui,
        response.id.with("foreground-lift"),
        0.0,
        if response.is_pointer_button_down_on() {
            1.0
        } else {
            0.0
        },
        sleepy_glass::physics::springs::lift(),
    )
    .clamp(0.0, 1.0)
}

/// GlassControlModifier.kt:289-290, applied only to the content after the material.
pub fn glass_control_content_alpha(held_alpha: f32, lift: f32) -> f32 {
    (1.0 + (held_alpha.clamp(0.0, 1.0) - 1.0) * lift.clamp(0.0, 1.0)).clamp(0.0, 1.0)
}

/// GlasmioChromeBridge.kt:513-518, grouped panes share one press spring.
pub fn schedule_capsule_scale(ui: &egui::Ui, id: egui::Id, pressed: bool) -> f32 {
    chrome_spring(
        ui,
        id.with("capsule-scale"),
        1.0,
        if pressed { 1.08 } else { 1.0 },
        crate::render::jw_glass_motion_host::lift_spring_description(),
    )
}

pub fn paint_chrome_material(
    ui: &egui::Ui,
    rect: egui::Rect,
    scheme: &WakeUpColorScheme,
    tier: Option<sleepy_glass::pipeline::decide::PipelineTier>,
    corners: [f32; 4],
) {
    if let Some(executor) = chrome_material_executor(ui, rect, scheme, tier, corners) {
        ui.painter().add(executor.into_shape());
    }
}

fn chrome_material_executor(
    ui: &egui::Ui,
    rect: egui::Rect,
    scheme: &WakeUpColorScheme,
    tier: Option<sleepy_glass::pipeline::decide::PipelineTier>,
    corners: [f32; 4],
) -> Option<crate::glass_host::seat_frame::SeatFrameExecutor> {
    let theme = crate::theme::mode::ThemeResolution {
        scheme: *scheme,
        dark: ui.visuals().dark_mode,
        ui_style: sleepy_core::prefs::store::UiStyle::LiquidGlass,
    };
    let scene =
        crate::glass_host::dock_frame::scene_capture_shapes(ui.ctx(), &[ui.layer_id()], rect.min);
    crate::glass_host::seat_frame::SeatFrameExecutor::for_component(
        ui.ctx().clone(),
        rect,
        &theme,
        tier,
        crate::glass_host::component::Backdrop::Host,
        sleepy_glass::control::Component::Control(Default::default()),
        corners,
        false,
        scene,
    )
}

/// GlassTopAppBar.kt:69-93. Scroll overlap is a state input, not a theme change.
pub fn topbar_backing_target(
    scheme: &WakeUpColorScheme,
    glass: bool,
    dark: bool,
    offset: f32,
) -> egui::Color32 {
    let overlapped = offset > 0.01;
    if glass {
        if overlapped {
            crate::render::theme::with_alpha(
                scheme.surface_container,
                if dark { 0.72 } else { 0.65 },
            )
        } else {
            egui::Color32::TRANSPARENT
        }
    } else if overlapped {
        scheme.surface_container
    } else {
        scheme.background
    }
}

#[derive(Clone)]
pub struct TopbarColorMotion {
    from: egui::Color32,
    target: egui::Color32,
    progress: sleepy_glass::physics::SpringState,
    time: f64,
}

impl TopbarColorMotion {
    pub fn new(color: egui::Color32, now: f64) -> Self {
        Self {
            from: color,
            target: color,
            progress: sleepy_glass::physics::SpringState::new(1.0),
            time: now,
        }
    }

    pub fn sample(&mut self, target: egui::Color32, now: f64) -> egui::Color32 {
        self.progress.tick_delta((now - self.time).max(0.0));
        self.time = now;
        let current =
            crate::render::segmented::lerp_color(self.from, self.target, self.progress.value);
        if target != self.target {
            self.from = current;
            self.target = target;
            self.progress.jump_to(0.0);
            // MotionScheme.expressive defaultEffectsSpec: critical damping, k=1600.
            self.progress.spring_to(
                1.0,
                sleepy_glass::physics::SpringDescription::with_damping_ratio(1.0, 1600.0, 1.0)
                    .expect("constant effects spring"),
            );
        }
        crate::render::segmented::lerp_color(self.from, self.target, self.progress.value)
    }
}

pub fn paint_topbar_backing(
    ui: &egui::Ui,
    rect: egui::Rect,
    scheme: &WakeUpColorScheme,
    glass: bool,
    offset: f32,
) {
    let target = topbar_backing_target(scheme, glass, ui.visuals().dark_mode, offset);
    let id = ui.scope_id().with("topbar-backing-color");
    let now = ui.input(|i| i.time);
    let mut motion = ui
        .ctx()
        .data_mut(|d| d.get_temp::<TopbarColorMotion>(id))
        .unwrap_or_else(|| TopbarColorMotion::new(target, now));
    let color = if ui.style().animation_time == 0.0 {
        target
    } else {
        motion.sample(target, now)
    };
    if motion.progress.is_running {
        ui.ctx().request_repaint();
    }
    ui.ctx().data_mut(|d| d.insert_temp(id, motion));
    if glass {
        ui.painter().add(topbar_fade_mesh(rect, color));
    } else {
        ui.painter().rect_filled(rect, 0.0, color);
    }
}

/// GlassTopAppBar.kt:102-112: vertical stops at 0, .72 and 1.
pub fn topbar_fade_mesh(rect: egui::Rect, color: egui::Color32) -> egui::Mesh {
    let mut mesh = egui::Mesh::default();
    for (fraction, alpha) in [(0.0, 1.0), (0.72, 0.78), (1.0, 0.0)] {
        // 传入颜色已半透明（预乘分量），只能整体再乘，不能重新预乘。
        let color = crate::render::theme::multiply_alpha(color, alpha);
        let y = rect.top() + rect.height() * fraction;
        for x in [rect.left(), rect.right()] {
            mesh.vertices.push(egui::epaint::Vertex {
                pos: egui::pos2(x, y),
                uv: egui::epaint::WHITE_UV,
                color,
            });
        }
    }
    mesh.indices
        .extend_from_slice(&[0, 1, 2, 1, 3, 2, 2, 3, 4, 3, 5, 4]);
    mesh
}

/// 固定标题栏子页的可选参数。默认值与 show_pinned_subpage 原行为一致。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PinnedSubpageOptions {
    /// 正文左右留白（dp）。
    pub content_inset: i8,
    /// 标题栏右侧为动作按钮预留的宽度（dp）。
    pub trailing_width: f32,
}

impl Default for PinnedSubpageOptions {
    fn default() -> Self {
        Self {
            content_inset: content_horizontal_inset_dp() as i8,
            trailing_width: 0.0,
        }
    }
}

pub struct PinnedSubpageResponse<R> {
    pub back: egui::Response,
    pub inner: R,
    pub scroll_offset: f32,
    pub header_rect: egui::Rect,
}

pub fn course_editor_title_key(full_editor: bool, editing: bool) -> &'static str {
    if !full_editor {
        "occurrence_add_title"
    } else if editing {
        "edit_course"
    } else {
        "create_course"
    }
}

pub fn show_course_editor_scaffold<R>(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    tier: Option<sleepy_glass::pipeline::decide::PipelineTier>,
    full_editor: bool,
    editing: bool,
    content: impl FnOnce(&mut egui::Ui) -> R,
) -> PinnedSubpageResponse<R> {
    show_pinned_subpage(
        ui,
        scheme,
        style,
        course_editor_title_key(full_editor, editing),
        tier,
        egui::Id::unique("course-editor-scaffold"),
        content,
    )
}

/// A fixed top bar consumes the actual body ScrollArea offset. P00 calls this
/// around paint_subpage_body after moving the former inline header out of it.
pub fn show_pinned_subpage<R>(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    title_key: &str,
    tier: Option<sleepy_glass::pipeline::decide::PipelineTier>,
    id: egui::Id,
    content: impl FnOnce(&mut egui::Ui) -> R,
) -> PinnedSubpageResponse<R> {
    show_pinned_subpage_with(
        ui,
        scheme,
        style,
        title_key,
        tier,
        id,
        PinnedSubpageOptions::default(),
        content,
    )
}

pub fn show_pinned_subpage_with<R>(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    title_key: &str,
    tier: Option<sleepy_glass::pipeline::decide::PipelineTier>,
    id: egui::Id,
    options: PinnedSubpageOptions,
    content: impl FnOnce(&mut egui::Ui) -> R,
) -> PinnedSubpageResponse<R> {
    let full = ui.available_rect_before_wrap();
    let header_rect =
        egui::Rect::from_min_size(full.min, egui::vec2(full.width(), TOP_APP_BAR_HEIGHT_DP));
    let glass = style.is_glasmio() && tier.is_some();
    let body_rect = if glass {
        full
    } else {
        egui::Rect::from_min_max(egui::pos2(full.left(), header_rect.bottom()), full.max)
    };
    let body = ui
        .scope_builder(
            egui::UiBuilder::new()
                .id_salt(id.with("body"))
                .max_rect(body_rect),
            |ui| {
                ui.set_clip_rect(body_rect);
                // 横向占满正文，内容较窄时空白处也能滚动。
                egui::ScrollArea::vertical()
                    .id_salt(id)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        egui::Frame::new()
                            .inner_margin(egui::Margin::symmetric(options.content_inset, 0))
                            .show(ui, |ui| {
                                if glass {
                                    ui.add_space(TOP_APP_BAR_HEIGHT_DP);
                                }
                                content(ui)
                            })
                            .inner
                    })
            },
        )
        .inner;
    let back = ui
        .scope_builder(
            egui::UiBuilder::new()
                .id_salt(id.with("header"))
                .max_rect(header_rect),
            |ui| {
                ui.set_clip_rect(header_rect);
                show_subpage_header_with_trailing(
                    ui,
                    scheme,
                    style,
                    title_key,
                    tier,
                    body.state.clamped_offset().y,
                    options.trailing_width,
                )
            },
        )
        .inner;
    PinnedSubpageResponse {
        back,
        inner: body.inner,
        scroll_offset: body.state.clamped_offset().y,
        header_rect,
    }
}

/// 返回键铬样式。Glasmio 走 GlasmioIsolatedIconButton(iOS 44pt 人体工学),
/// 其余走 GlassIconButton(Material 48dp 触控靶)(SleepySubpageScaffold.kt:72-86)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackButtonChrome {
    GlasmioIsolated,
    GlassIconButton,
}

impl BackButtonChrome {
    /// 触控靶最小边长(dp)。文档注释「44/48dp back button ergonomics」
    /// 的两个数值分别对应本枚举两个分支。
    pub const fn touch_target_dp(self) -> f32 {
        match self {
            BackButtonChrome::GlasmioIsolated => 44.0,
            BackButtonChrome::GlassIconButton => 48.0,
        }
    }
}

/// glasmioChromeEnabled() 判据(GlasmioChromeBridge.kt:93-94): API>=31 &&
/// LocalUiStyle.current == UiStyle.LiquidGlass, 不要求 glass host 存在。
/// 桌面以 LiquidGlass 为唯一开关(API 门槛折算掉, 与 week_nav_form 同口径);
/// SettingsStyle.is_glasmio() 的 "LiquidGlass && host" 是设置页行口径, 不用于此处。
pub fn resolve_back_button_chrome(style: SettingsStyle) -> BackButtonChrome {
    if style.liquid_glass {
        BackButtonChrome::GlasmioIsolated
    } else {
        BackButtonChrome::GlassIconButton
    }
}

/// 子页内容区左右内边距(dp)。M-130 现状缺失项, 目标值对齐
/// SettingsLayout.pageInset=16(Theme.kt:412)。
pub const fn content_horizontal_inset_dp() -> f32 {
    16.0
}

/// TopAppBar 配色角色(:95-101)。容器色在滚动前后切换,
/// 标题/返回/操作图标三者统一走 onBackground, 不随滚动变化。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TopAppBarColorRoles {
    pub container: ColorRole,
    pub scrolled_container: ColorRole,
    pub title: ColorRole,
    pub navigation_icon: ColorRole,
    pub action_icon: ColorRole,
}

/// 语义色角色(与具体 WakeUpColorScheme 取色点解耦, 由调用方按角色取值)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorRole {
    Background,
    SurfaceContainer,
    OnBackground,
}

/// 子页 TopAppBar 配色角色表(:95-101), 跨三种容器形态恒定不变
/// (颜色角色不随 classic/LiquidGlass/glasmio 切换, 只有取色结果会变)。
pub const fn top_app_bar_color_roles() -> TopAppBarColorRoles {
    TopAppBarColorRoles {
        container: ColorRole::Background,
        scrolled_container: ColorRole::SurfaceContainer,
        title: ColorRole::OnBackground,
        navigation_icon: ColorRole::OnBackground,
        action_icon: ColorRole::OnBackground,
    }
}

/// 标题文案单点: 走 render::strings::resolve_string, 不接受调用方传入裸文案
/// (M-130 现状③的修复点)。key 未知时 resolve_string 原样回落, 调用方不必
/// 额外兜底。
pub fn subpage_title(key: &str) -> String {
    single_line(&resolve_string(key))
}

/// maxLines=1 + TextOverflow.Ellipsis 的前置决策(:65-69): 多行文案先折叠到
/// 第一行, 真正的省略号绘制仍由 painter 按测得宽度处理, 本函数只锁"取第一行"
/// 这一步决策, 不做像素级省略号。
fn single_line(text: &str) -> String {
    text.lines().next().unwrap_or("").to_string()
}

/// Material3 TopAppBar 默认展开高 64dp(TopAppBarDefaults.TopAppBarExpandedHeight)。
const TOP_APP_BAR_HEIGHT_DP: f32 = 64.0;
/// 导航图标与内容区之间的水平留白: 顶部栏导航图标槽 16 左右(M3 规范)。
const NAV_ICON_LEADING_PAD_DP: f32 = 4.0;
/// 导航图标到标题的间距(M3 规范 16)。
const NAV_TITLE_GAP_DP: f32 = 16.0;

/// 子页外壳的真实绘制入口(SleepySubpageScaffold.kt:32-105)。
/// 布局要点(逐条对安卓):
/// - Scaffold 容器色 background(:61-64);
/// - TopAppBar 64dp 高、容器色 background、标题/导航/操作 onBackground(:95-101);
/// - navigationIcon: glasmioChromeEnabled() 为真走 GlasmioIsolatedIconButton(44dp 热区),
///   否则走 GlassIconButton(48dp 热区); 本函数画 ARROW_BACK_ROUNDED / ARROW_BACK_OUTLINED;
/// - 标题: 单行、TitleLarge, onBackground(:65-69 maxLines=1 + Ellipsis);
/// - 内容区: 左右 16 内边距(SettingsLayout.pageInset)。
///
/// 子页与 golden 共用此标题栏绘制；调用者必须传入实际材质档位。
pub fn show_subpage_header_material(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    title: &str,
    tier: Option<sleepy_glass::pipeline::decide::PipelineTier>,
) -> egui::Response {
    show_subpage_header_scrolled(ui, scheme, style, title, tier, 0.0)
}

pub fn show_subpage_header_scrolled(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    title: &str,
    tier: Option<sleepy_glass::pipeline::decide::PipelineTier>,
    scroll_offset: f32,
) -> egui::Response {
    show_subpage_header_with_trailing(ui, scheme, style, title, tier, scroll_offset, 0.0)
}

fn show_subpage_header_with_trailing(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    title: &str,
    tier: Option<sleepy_glass::pipeline::decide::PipelineTier>,
    scroll_offset: f32,
    trailing_width: f32,
) -> egui::Response {
    let bar_h = TOP_APP_BAR_HEIGHT_DP;
    // 标题栏要吃掉点击，正文滚到玻璃标题栏下面时不能被点到；安卓 TopAppBar 的 Surface 同样拦截点击。
    let (bar_rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), bar_h), egui::Sense::CLICK);
    // 顶部栏容器色 background(:95)。
    paint_topbar_backing(
        ui,
        bar_rect,
        scheme,
        style.is_glasmio() && tier.is_some(),
        scroll_offset,
    );
    let chrome = resolve_back_button_chrome(style);
    let chrome_dp = chrome.touch_target_dp();
    let back_center = egui::pos2(
        bar_rect.min.x + NAV_ICON_LEADING_PAD_DP + chrome_dp * 0.5,
        bar_rect.center().y,
    );
    let back_icon_dp = if style.is_glasmio() && tier.is_some() {
        20.0
    } else {
        24.0
    };
    let back_rect =
        egui::Rect::from_center_size(back_center, egui::vec2(back_icon_dp, back_icon_dp));
    let response = ui.interact(
        egui::Rect::from_center_size(back_center, egui::Vec2::splat(chrome_dp)),
        ui.make_persistent_id(("settings-subpage-back", title)),
        egui::Sense::click(),
    );
    let back_tint = if style.is_glasmio() && tier.is_some() {
        let seat = egui::Rect::from_center_size(back_center, egui::Vec2::splat(44.0));
        paint_chrome_material(ui, seat, scheme, tier, [22.0; 4]);
        crate::render::theme::with_alpha(
            scheme.on_surface_variant,
            glass_control_content_alpha(0.5, control_press_lift(ui, &response)),
        )
    } else {
        scheme.on_background
    };
    let back_icon: &'static crate::render::icons::Icon =
        if matches!(chrome, BackButtonChrome::GlasmioIsolated) {
            // GlasmioIsolatedIconButton(Rounded.ArrowBack)。
            &ARROW_BACK_ROUNDED
        } else {
            // GlassIconButton(Outlined.ArrowBack)。
            &ARROW_BACK_OUTLINED
        };
    paint_icon(ui.painter(), back_icon, back_rect, back_tint);
    // 标题: 单行, TitleLarge, onBackground(:65-69)。
    let title_text = subpage_title(title);
    let title_x = back_center.x + chrome_dp * 0.5 + NAV_TITLE_GAP_DP;
    let title_width =
        (bar_rect.right() - title_x - content_horizontal_inset_dp() - trailing_width).max(0.0);
    let title_galley = ui.painter().layout_job({
        let mut fmt = text_format(TypeToken::TitleLarge);
        fmt.color = scheme.on_background;
        let mut job = egui::text::LayoutJob::single_section(title_text, fmt);
        job.wrap = egui::text::TextWrapping {
            max_width: title_width,
            max_rows: 1,
            break_anywhere: false,
            overflow_character: Some('…'),
        };
        job
    });
    let title_y = bar_rect.center().y - title_galley.size().y * 0.5;
    ui.painter().galley(
        egui::pos2(title_x, title_y),
        title_galley,
        scheme.on_background,
    );
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Button, true, resolve_string("back"))
    });
    response
}

/// Existing golden shell and live pages share exactly the same header painter.
pub fn paint_subpage_shell(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    title: &str,
    tier: Option<sleepy_glass::pipeline::decide::PipelineTier>,
) {
    let _ = show_subpage_header_material(ui, scheme, style, title, tier);
    let available = ui.available_rect_before_wrap();
    let content = available.shrink2(egui::vec2(content_horizontal_inset_dp(), 0.0));
    ui.allocate_rect(content, egui::Sense::hover());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subpage_chrome_executor_keeps_explicit_fallback_tiers() {
        use sleepy_glass::pipeline::decide::PipelineTier;
        fn has_callback(shape: &egui::Shape) -> bool {
            match shape {
                egui::Shape::Callback(_) => true,
                egui::Shape::Vec(shapes) => shapes.iter().any(has_callback),
                _ => false,
            }
        }
        let ctx = egui::Context::default();
        for tier in [PipelineTier::BlurVibrancy, PipelineTier::TintOnly] {
            let mut actual = None;
            let mut callback = false;
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                let executor = chrome_material_executor(
                    ui,
                    egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(300.0, 64.0)),
                    &crate::theme::palette::light_scheme(),
                    Some(tier),
                    [0.0; 4],
                )
                .expect("explicit supported tier creates a material");
                actual = Some(executor.tier);
                callback = has_callback(&executor.into_shape());
            });
            output.textures_delta.clear();
            assert_eq!(actual, Some(tier));
            assert_ne!(actual, Some(PipelineTier::Full));
            assert_eq!(callback, tier == PipelineTier::BlurVibrancy);
        }
    }

    fn style(liquid_glass: bool, glass_host_present: bool) -> SettingsStyle {
        SettingsStyle::resolve(liquid_glass, glass_host_present)
    }

    #[test]
    fn back_button_chrome_resolution() {
        assert_eq!(
            resolve_back_button_chrome(style(false, false)),
            BackButtonChrome::GlassIconButton
        );
        assert_eq!(
            resolve_back_button_chrome(style(false, true)),
            BackButtonChrome::GlassIconButton
        );
        // glasmioChromeEnabled() 只看 UiStyle==LiquidGlass, 不看 host 是否存在。
        assert_eq!(
            resolve_back_button_chrome(style(true, false)),
            BackButtonChrome::GlasmioIsolated
        );
        assert_eq!(
            resolve_back_button_chrome(style(true, true)),
            BackButtonChrome::GlasmioIsolated
        );
    }

    #[test]
    fn touch_targets_are_44_and_48() {
        assert_eq!(BackButtonChrome::GlasmioIsolated.touch_target_dp(), 44.0);
        assert_eq!(BackButtonChrome::GlassIconButton.touch_target_dp(), 48.0);
    }

    #[test]
    fn content_inset_is_16dp() {
        assert_eq!(content_horizontal_inset_dp(), 16.0);
    }

    #[test]
    fn color_roles_are_fixed() {
        let roles = top_app_bar_color_roles();
        assert_eq!(roles.container, ColorRole::Background);
        assert_eq!(roles.scrolled_container, ColorRole::SurfaceContainer);
        assert_eq!(roles.title, ColorRole::OnBackground);
        assert_eq!(roles.navigation_icon, ColorRole::OnBackground);
        assert_eq!(roles.action_icon, ColorRole::OnBackground);
    }

    #[test]
    fn title_resolves_through_string_table() {
        // 未知键原样回落(resolve_string 单点口径), 不应 panic 也不应吞键。
        let resolved = subpage_title("__not_a_real_key__");
        assert_eq!(resolved, "__not_a_real_key__");
    }

    #[test]
    fn title_collapses_to_first_line() {
        assert_eq!(single_line("第一行\n第二行"), "第一行");
        assert_eq!(single_line("独立一行"), "独立一行");
        assert_eq!(single_line(""), "");
    }

    fn flatten_test_shapes(shape: &egui::Shape, out: &mut Vec<egui::Shape>) {
        match shape {
            egui::Shape::Vec(children) => children
                .iter()
                .for_each(|child| flatten_test_shapes(child, out)),
            other => out.push(other.clone()),
        }
    }

    fn title_extent(output: &egui::FullOutput, text: &str) -> Option<(f32, f32)> {
        let mut flat = Vec::new();
        for clipped in &output.shapes {
            flatten_test_shapes(&clipped.shape, &mut flat);
        }
        flat.iter().find_map(|shape| match shape {
            egui::Shape::Text(title) if title.galley.job.text == text => {
                let width = title.galley.size().x;
                Some((title.pos.x + width, width))
            }
            _ => None,
        })
    }

    #[test]
    fn trailing_width_shortens_title() {
        const TITLE: &str =
            "A very long unknown subpage title that must shorten when trailing actions reserve width";
        let scheme = crate::theme::palette::light_scheme();
        let style = SettingsStyle::resolve(false, false);
        let measure = |trailing: f32| {
            let ctx = egui::Context::default();
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(412.0, 800.0),
                )),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                let _ = show_subpage_header_with_trailing(
                    ui, &scheme, style, TITLE, None, 0.0, trailing,
                );
            });
            output.textures_delta.clear();
            title_extent(&output, TITLE).expect("title galley is painted")
        };
        let (right_plain, width_plain) = measure(0.0);
        let (right_trailing, width_trailing) = measure(104.0);
        assert!(
            right_trailing <= 412.0 - 16.0 - 104.0,
            "title right edge {right_trailing} must stay inside the trailing reserve"
        );
        assert!(
            width_plain > width_trailing,
            "title without trailing width ({width_plain}) must be wider than with it ({width_trailing})"
        );
        assert!(right_plain > right_trailing);
    }

    struct GlassHeaderProbe {
        scroll_offset: f32,
        header_rect: egui::Rect,
        button_rect: egui::Rect,
        clicked: bool,
    }

    impl GlassHeaderProbe {
        fn new() -> Self {
            Self {
                scroll_offset: 0.0,
                header_rect: egui::Rect::NOTHING,
                button_rect: egui::Rect::NOTHING,
                clicked: false,
            }
        }
    }

    fn paint_glass_header_probe(
        ui: &mut egui::Ui,
        scheme: &WakeUpColorScheme,
        probe: &mut GlassHeaderProbe,
    ) {
        let pinned = show_pinned_subpage_with(
            ui,
            scheme,
            SettingsStyle::resolve(true, true),
            "glass header click probe",
            Some(sleepy_glass::pipeline::decide::PipelineTier::TintOnly),
            egui::Id::unique("glass-header-click"),
            PinnedSubpageOptions::default(),
            |ui| {
                let button = ui.add_sized([300.0, 40.0], egui::Button::new("按钮"));
                ui.add_space(2000.0);
                button
            },
        );
        probe.scroll_offset = pinned.scroll_offset;
        probe.header_rect = pinned.header_rect;
        probe.button_rect = pinned.inner.rect;
        probe.clicked |= pinned.inner.clicked();
    }

    fn glass_probe_input(time: f64, predicted_dt: f32, events: Vec<egui::Event>) -> egui::RawInput {
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(412.0, 800.0),
            )),
            time: Some(time),
            predicted_dt,
            events,
            ..Default::default()
        }
    }

    fn run_glass_header_frame(
        ctx: &egui::Context,
        scheme: &WakeUpColorScheme,
        input: egui::RawInput,
        probe: &mut GlassHeaderProbe,
    ) {
        let mut output = ctx.run_ui(input, |ui| paint_glass_header_probe(ui, scheme, probe));
        output.textures_delta.clear();
    }

    #[test]
    fn glass_header_blocks_clicks_on_scrolled_content() {
        let scheme = crate::theme::palette::light_scheme();
        let ctx = egui::Context::default();
        let mut probe = GlassHeaderProbe::new();
        let mut time = 0.0_f64;
        for _ in 0..3 {
            time += 0.1;
            run_glass_header_frame(
                &ctx,
                &scheme,
                glass_probe_input(time, 0.1, Vec::new()),
                &mut probe,
            );
        }
        let wheel = egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -60.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: Default::default(),
        };
        time += 0.1;
        run_glass_header_frame(
            &ctx,
            &scheme,
            glass_probe_input(
                time,
                0.1,
                vec![egui::Event::PointerMoved(egui::pos2(200.0, 400.0)), wheel],
            ),
            &mut probe,
        );
        for _ in 0..12 {
            time += 0.1;
            run_glass_header_frame(
                &ctx,
                &scheme,
                glass_probe_input(time, 0.1, Vec::new()),
                &mut probe,
            );
        }
        assert!(
            probe.scroll_offset > 40.0,
            "body should scroll under the header, got {}",
            probe.scroll_offset
        );
        let center = probe.button_rect.center();
        assert!(
            probe.header_rect.contains(center),
            "button centre {center:?} must sit under the pinned header {:?}",
            probe.header_rect
        );
        assert!(center.x > 80.0, "button centre must clear the back button");
        let press = egui::Event::PointerButton {
            pos: center,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: Default::default(),
        };
        let release = egui::Event::PointerButton {
            pos: center,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: Default::default(),
        };
        time += 0.1;
        run_glass_header_frame(
            &ctx,
            &scheme,
            glass_probe_input(time, 0.1, vec![egui::Event::PointerMoved(center), press]),
            &mut probe,
        );
        time += 0.1;
        run_glass_header_frame(
            &ctx,
            &scheme,
            glass_probe_input(time, 0.1, vec![release]),
            &mut probe,
        );
        for _ in 0..3 {
            time += 0.1;
            run_glass_header_frame(
                &ctx,
                &scheme,
                glass_probe_input(time, 0.1, Vec::new()),
                &mut probe,
            );
        }
        assert!(
            !probe.clicked,
            "a click on the pinned header must not reach scrolled content"
        );
    }
}
