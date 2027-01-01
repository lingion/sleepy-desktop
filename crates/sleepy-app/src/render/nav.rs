//! 壳层导航绘制(render-1 义务2/8 + 资源批图标接线): 已锁 NavForm/
//! rail_items/ordered_tabs 的 egui 消费。色值消费 ThemeResolution.scheme
//! (30 角色色板, shell-2 已锁), 文案消费 tab_label(strings.xml 真源)。
//! 资源批: nav_item 24dp tab 图标(NavigationTabIcon, SleepyNavHost.kt:1034/1038,
//! MainActivity.kt:238-241 Outlined)与 combined_rail_item 22dp 双图标
//! (:1099/:1110)已接真源; 图标 tint 沿用各消费点原色决议。
//! 部件级动效按 NavIconParts.kt 和 NavIconMotion.kt 接入所有容器，
//! 静置时保持原图标路径，玻璃镜片内外圈复用同一帧字形。
//! 玻璃 Dock 光学 callback 由 glass_host 帧规划承载; TintOnly 纯 CPU
//! 色块走 plan::DockFallbackPaint 常量, 不复制导航决策。

use egui::{Align2, Color32, Pos2, Rect, Sense, Shadow, Stroke, StrokeKind, Ui, Vec2};
use sleepy_glass::pipeline::decide::PipelineTier;

use crate::glass_host::availability::glass_pipeline_available;
use crate::glass_host::plan::{CaptureRequest, CaptureRole, DrawTarget, PaneRequest};
use crate::host::dock_inset::DockOverlaySeam;
use crate::shell::layout::{rail_items, RailItem, DOCK_BOTTOM_FLOAT, DOCK_CAPSULE_HEIGHT};
use crate::shell::nav::NavForm;
use crate::shell::tabs::{ordered_tabs, Tab};
use crate::theme::mode::ThemeResolution;
use crate::theme::palette::WakeUpColorScheme;
use crate::theme::type_scale::{text_format, TypeToken};

#[path = "nav_motion.rs"]
pub mod motion;

/// 官方/玻璃贴底栏首帧高(SleepyNavHost.kt:918-922 80dp + 系统导航栏 insets;
/// 桌面无系统导航栏, insets=0)。
pub const ATTACHED_BAR_FALLBACK_DP: f32 = 80.0;

/// tab 标签(strings.xml tab_schedule/tab_today/tab_manage/tab_mine)。
pub fn tab_label(tab: Tab) -> &'static str {
    match tab {
        Tab::Schedule => "课表",
        Tab::Today => "今日",
        Tab::Manage => "课表管理",
        Tab::Mine => "我的",
    }
}

/// 按语言取 tab 标签: 基线 stringResource(tab.labelRes) 随 values-<locale> 变化。
pub fn tab_label_localized(tab: Tab, locale: &str) -> String {
    let key = match tab {
        Tab::Schedule => "tab_schedule",
        Tab::Today => "tab_today",
        Tab::Manage => "tab_manage",
        Tab::Mine => "tab_mine",
    };
    crate::render::strings::resolve_string_locale(key, locale)
}

/// 悬浮 Dock 首帧估算: 胶囊本体 + bottomFloat。玻璃 Dock 用自身 BAR_HEIGHT
/// (62), 禁与经典 Pill 64 合并(shell-1 坑位5, 两控件常量)。
pub fn floating_dock_estimate(nav_form: NavForm) -> f32 {
    let capsule = if nav_form == NavForm::GlassDock {
        sleepy_glass::physics::dock::BAR_HEIGHT
    } else {
        DOCK_CAPSULE_HEIGHT
    };
    capsule + DOCK_BOTTOM_FLOAT
}

/// 该形态是否 overlay 覆盖内容需要实测遮挡(SleepyNavHost.kt:888
/// onSizeChanged 整框高; 贴底玻璃栏 :948 onHeightChanged 同义)。
/// NavigationBar(Scaffold bottomBar)与 Rail 占位不遮挡, 不测量。
pub fn measures_overlay(nav_form: NavForm) -> bool {
    matches!(
        nav_form,
        NavForm::GlassDock | NavForm::PillNavigationBar | NavForm::GlassAttachedNavigationBar
    )
}

/// 玻璃 pane 帧请求: 捕获场景背景一层(Backdrop id=1), Dock pane 深度 0。
/// 捕获先行/漏层显式错误由 glass-3 plan_frame 单点保证。
/// TintOnly/管线缺失/经典形态返回 None(纯 CPU 色块或经典底栏)。
pub fn dock_glass_plan(
    nav_form: NavForm,
    tier: Option<PipelineTier>,
) -> Option<(CaptureRequest, PaneRequest)> {
    if !matches!(
        nav_form,
        NavForm::GlassDock | NavForm::GlassAttachedNavigationBar
    ) || !glass_pipeline_available(tier)
    {
        return None;
    }
    Some((
        CaptureRequest {
            id: 1,
            role: CaptureRole::Backdrop,
        },
        PaneRequest {
            id: 1,
            depth: 0.0,
            source: 1,
            target: DrawTarget::Screen,
        },
    ))
}

/// 当前 Dock 实测上报: overlay 形态写整框高, 其余写 0(回落已锁公式)。
pub fn report_dock_measurement(seam: &mut DockOverlaySeam, nav_form: NavForm, rect: Rect) {
    let value = if measures_overlay(nav_form) {
        rect.height()
    } else {
        0.0
    };
    seam.report_measured_overlay(value);
}

/// 导航绘制样式: 主题决议 + 管线档位(玻璃形态可用性)。
#[derive(Debug, Clone, Copy)]
pub struct NavStyle {
    pub scheme: WakeUpColorScheme,
    pub tier: Option<PipelineTier>,
    /// tab 文案语言的规范标签(zh / en / es / ja / zh-TW), 见 `ui_locale_tag`。
    pub locale: &'static str,
}

impl NavStyle {
    pub fn from_theme(theme: &ThemeResolution, tier: Option<PipelineTier>) -> Self {
        Self {
            scheme: theme.scheme,
            tier,
            locale: "zh",
        }
    }

    /// 按偏好语言(AppPrefs.language 原值)取 tab 文案, 未知语言回落中文。
    pub fn with_locale(mut self, locale: &str) -> Self {
        self.locale = crate::render::strings::ui_locale_tag(locale);
        self
    }
}

/// 经典悬浮 dock 常量(NavDockSpec: horizontalMargin/itemSeat/itemGap/innerPad)。
pub const DOCK_HORIZONTAL_MARGIN: f32 = 16.0;
pub const DOCK_ITEM_SEAT: f32 = 56.0;
pub const DOCK_ITEM_GAP: f32 = 4.0;
pub const DOCK_INNER_PAD: f32 = 8.0;

/// 经典悬浮 dock 胶囊矩形: 定宽 = 座位×n + 间距×(n-1) + 内边距×2, 在宿主 bar
/// 内水平居中, 高 DOCK_CAPSULE_HEIGHT, 底边悬于 bar 底之上 DOCK_BOTTOM_FLOAT。
/// 可用宽度不足时按左右各 horizontalMargin 收窄, 不越出 bar。
pub fn pill_dock_capsule(bar: Rect, count: usize) -> Rect {
    let n = count.max(1) as f32;
    let total = DOCK_ITEM_SEAT * n + DOCK_ITEM_GAP * (n - 1.0) + DOCK_INNER_PAD * 2.0;
    let available = (bar.width() - DOCK_HORIZONTAL_MARGIN * 2.0).max(0.0);
    let width = total.min(available);
    let bottom = bar.bottom() - DOCK_BOTTOM_FLOAT;
    Rect::from_min_max(
        Pos2::new(bar.center().x - width / 2.0, bottom - DOCK_CAPSULE_HEIGHT),
        Pos2::new(bar.center().x + width / 2.0, bottom),
    )
}

/// 胶囊底色: surfaceContainer.copy(alpha = 0.86)。
pub fn pill_dock_fill(surface_container: Color32) -> Color32 {
    let alpha = (0.86_f32 * 255.0).round() as u8;
    Color32::from_rgba_unmultiplied(
        surface_container.r(),
        surface_container.g(),
        surface_container.b(),
        alpha,
    )
}

/// 胶囊投影: shadow(elevation = 12.dp, ambient/spot 均为黑色)的近似,
/// 模糊半径取 12, 向下偏 4。
pub fn pill_dock_shadow() -> Shadow {
    Shadow {
        offset: [0, 4],
        blur: 12,
        spread: 0,
        color: Color32::from_black_alpha(72),
    }
}

/// 胶囊内各 tab 座位(56 x 胶囊高, 间距 4, 整排在胶囊内水平居中, 顶与胶囊顶对齐)。
pub fn pill_dock_seat_rects(capsule: Rect, count: usize) -> Vec<Rect> {
    let n = count as f32;
    let row = DOCK_ITEM_SEAT * n + DOCK_ITEM_GAP * (n - 1.0).max(0.0);
    let left = capsule.center().x - row / 2.0;
    (0..count)
        .map(|i| {
            let x = left + (DOCK_ITEM_SEAT + DOCK_ITEM_GAP) * i as f32;
            Rect::from_min_size(
                Pos2::new(x, capsule.top()),
                Vec2::new(DOCK_ITEM_SEAT, DOCK_CAPSULE_HEIGHT),
            )
        })
        .collect()
}

/// 选中 thumb: 与座位同宽 56、高 52, 自座位顶下 6 起, 完整罩住图标与文字。
pub fn pill_dock_thumb_rect(seat: Rect) -> Rect {
    Rect::from_min_size(
        Pos2::new(seat.left(), seat.top() + 6.0),
        Vec2::new(DOCK_ITEM_SEAT, 52.0),
    )
}

/// 座位内容几何: 24dp 图标 + 2dp 间距 + 约 14dp 高的标签, 整列在座位内垂直居中
/// (内容顶距座位顶 12)。返回 (图标矩形, 标签中心点)。
pub fn pill_dock_item_geometry(seat: Rect) -> (Rect, Pos2) {
    let icon = Rect::from_min_size(
        Pos2::new(seat.center().x - 12.0, seat.top() + 12.0),
        Vec2::splat(24.0),
    );
    let label = Pos2::new(seat.center().x, icon.bottom() + 2.0 + 7.0);
    (icon, label)
}

/// 经典悬浮 dock 的单个座位: 选中时先画 thumb(secondaryContainer, 全圆角),
/// 再画图标与 labelSmall 标签, 选中 onSecondaryContainer / 未选中 onSurfaceVariant;
/// 更新红点贴 24dp 图标右上角, primary 色。
fn pill_dock_item(
    ui: &mut Ui,
    seat: Rect,
    tab: Tab,
    selected: bool,
    update_dot: bool,
    style: &NavStyle,
    motion: &mut motion::IconFrame,
) -> bool {
    let response = ui.interact(seat, ui.scope_id().with(tab_label(tab)), Sense::click());
    let color = if selected {
        style.scheme.on_secondary_container
    } else {
        style.scheme.on_surface_variant
    };
    if selected {
        let thumb = pill_dock_thumb_rect(seat);
        ui.painter().rect_filled(
            thumb,
            thumb.width().min(thumb.height()) / 2.0,
            style.scheme.secondary_container,
        );
    }
    let (icon_rect, label_pos) = pill_dock_item_geometry(seat);
    paint_nav_icon(ui, tab, icon_rect, color, &response, motion);
    let mut format = text_format(TypeToken::LabelSmall);
    format.color = color;
    ui.painter().text(
        label_pos,
        Align2::CENTER_CENTER,
        tab_label_localized(tab, style.locale),
        format.font_id,
        color,
    );
    if update_dot {
        ui.painter().circle_filled(
            Pos2::new(icon_rect.right() - 3.5, icon_rect.top() + 3.5),
            3.5,
            style.scheme.primary,
        );
    }
    response.clicked()
}

/// tab 图标真源 MainActivity.kt:238-241(Outlined.CalendarMonth/Today/
/// Settings/Person; AutoMirrored 归并无涉)。桌面 LTR 直用原形。
/// 课表取 NavIconParts.kt 的静止部件几何(日期格带圆角), 见 CALENDAR_MONTH_TAB。
pub fn tab_icon(tab: Tab) -> &'static crate::render::icons::Icon {
    use crate::render::icons as ic;
    match tab {
        Tab::Schedule => &ic::CALENDAR_MONTH_TAB,
        Tab::Today => &ic::TODAY_OUTLINED,
        Tab::Manage => &ic::SETTINGS_OUTLINED,
        Tab::Mine => &ic::PERSON_OUTLINED,
    }
}

fn paint_nav_icon(
    ui: &Ui,
    tab: Tab,
    rect: Rect,
    color: Color32,
    response: &egui::Response,
    motion: &mut motion::IconFrame,
) {
    let phase = motion.observe(ui, tab, response.is_pointer_button_down_on());
    if let Some(shape) =
        motion::animated_icon_shape(tab, rect, color, phase, ui.ctx().pixels_per_point())
    {
        ui.painter().add(shape);
    } else {
        crate::render::icons::paint_icon(ui.painter(), tab_icon(tab), rect, color);
    }
}

fn nav_item(
    ui: &mut Ui,
    tab: Tab,
    selected: bool,
    update_dot: bool,
    style: &NavStyle,
    motion: &mut motion::IconFrame,
) -> bool {
    // 等价改写原式 available_width().min(96.0).max(56.0): 非 NaN 输入与 clamp(56.0, 96.0)
    // 逐值相同; NaN 输入时原式得 96.0 而 clamp 返回 NaN, 故单列 NaN 分支保持原结果。
    let available = ui.available_width();
    let width = if available.is_nan() {
        96.0
    } else {
        available.clamp(56.0, 96.0)
    };
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 56.0), Sense::click());
    let color = if selected {
        style.scheme.on_secondary_container
    } else {
        style.scheme.on_surface_variant
    };
    if selected {
        // NavigationBarItemDefaults.colors(indicatorColor = secondaryContainer)
        // (SleepyNavHost.kt:958/:977); M3 指示胶囊 64×32。
        let pill = Rect::from_center_size(
            Pos2::new(rect.center().x, rect.center().y - 8.0),
            Vec2::new(64.0, 32.0),
        );
        ui.painter()
            .rect_filled(pill, 16.0, style.scheme.secondary_container);
    }
    // NavigationTabIcon(:1030-1046): 24dp 图标居中于指示胶囊, label 在下。
    let icon_rect = Rect::from_center_size(
        Pos2::new(rect.center().x, rect.center().y - 8.0),
        Vec2::new(24.0, 24.0),
    );
    paint_nav_icon(ui, tab, icon_rect, color, &response, motion);
    let mut format = text_format(TypeToken::LabelMedium);
    format.color = color;
    ui.painter().text(
        Pos2::new(rect.center().x, rect.center().y + 16.0),
        Align2::CENTER_CENTER,
        tab_label_localized(tab, style.locale),
        format.font_id,
        color,
    );
    if update_dot {
        // NavPartIcon 更新红点(:1039-1044): 7dp primary 圆点贴 24dp 图标 Box TopEnd。
        ui.painter().circle_filled(
            Pos2::new(icon_rect.right() - 3.5, icon_rect.top() + 3.5),
            3.5,
            style.scheme.primary,
        );
    }
    response.clicked()
}

/// 悬浮/贴底底栏绘制, 返回本帧点击的 tab。rect 由宿主按已锁 inset 分配;
/// 宿主绘后调 report_dock_measurement 回写实测遮挡。
pub fn show_bottom_nav(
    ui: &mut Ui,
    rect: Rect,
    form: NavForm,
    selected: Tab,
    today_first: bool,
    update_notice_visible: bool,
    style: &NavStyle,
) -> Option<Tab> {
    let mut motion = motion::IconFrame::begin(ui, selected, form);
    let surface = style.scheme.surface_container;
    match form {
        NavForm::GlassDock | NavForm::GlassAttachedNavigationBar => {
            if glass_pipeline_available(style.tier) {
                // Full/BlurVibrancy: 光学 pane 由 glass_host callback 绘制,
                // 本层不铺底色(callback 采样背景)。GlassDock 自身载体/四层
                // callback 由 show_glass_dock 接线(下方); 贴底玻璃导航条无
                // 等价载体, 在此补单层背板 callback(scene 须在本栏自身元素
                // 绘制前录, 故贴在 match 分支里、nav_item 循环之前)。
                if form == NavForm::GlassAttachedNavigationBar {
                    let density = ui.ctx().pixels_per_point();
                    let dark = ui.visuals().dark_mode;
                    let tier = style.tier.expect("glass_pipeline_available gate");
                    let backing = glass_attached_nav_backing(rect, dark, density, tier);
                    let scene = crate::glass_host::dock_frame::scene_capture_shapes(
                        ui.ctx(),
                        &[ui.layer_id()],
                        backing.rect_dp.min,
                    );
                    let executor = crate::glass_host::seat_frame::AttachedNavBackingExecutor::new(
                        ui.ctx().clone(),
                        backing.rect_dp,
                        density,
                        tier,
                        backing.uniforms,
                        backing.fallback,
                        scene,
                    );
                    ui.painter().add(egui::epaint::Shape::Callback(
                        egui_wgpu::Callback::new_paint_callback(backing.rect_dp, executor),
                    ));
                }
            } else {
                // 管线失败降级同分支经典形态(nav.rs:52-60 已锁), 由
                // decide_nav_form 保证走不到这里; 保险铺承载色不黑屏。
                let radius = if form == NavForm::GlassDock {
                    31.0
                } else {
                    0.0
                };
                ui.painter().rect_filled(rect, radius, surface);
            }
        }
        NavForm::PillNavigationBar => {
            // DockNavigationBar: 定宽居中胶囊, 阴影 → 圆角裁剪 → 0.86 透明底色。
            let capsule = pill_dock_capsule(rect, ordered_tabs(today_first).len());
            let radius = DOCK_CAPSULE_HEIGHT / 2.0;
            ui.painter()
                .add(pill_dock_shadow().as_shape(capsule, radius));
            ui.painter()
                .rect_filled(capsule, radius, pill_dock_fill(surface));
        }
        NavForm::NavigationBar | NavForm::Rail => {
            ui.painter().rect_filled(rect, 0.0, surface);
        }
    }
    let mut clicked = None;
    let tabs = ordered_tabs(today_first);
    if matches!(form, NavForm::GlassDock) && glass_pipeline_available(style.tier) {
        // 玻璃 Dock 光学帧(义务5): 四层装配 + 执行器 callback; 命中/字形
        // 走 DestinationsRow 消费(:968-1060), 动力学静置快照(动画批接弹簧)。
        clicked = show_glass_dock(
            ui,
            rect,
            selected,
            today_first,
            update_notice_visible,
            style,
            &mut motion,
        );
    } else if form == NavForm::PillNavigationBar {
        let capsule = pill_dock_capsule(rect, tabs.len());
        let seats = pill_dock_seat_rects(capsule, tabs.len());
        for (tab, seat) in tabs.into_iter().zip(seats) {
            if pill_dock_item(
                ui,
                seat,
                tab,
                selected == tab,
                update_notice_visible && tab == Tab::Mine,
                style,
                &mut motion,
            ) {
                clicked = Some(tab);
            }
        }
    } else {
        let item_rect = rect;
        ui.scope_builder(egui::UiBuilder::new().max_rect(item_rect), |ui| {
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                let n = tabs.len() as f32;
                for tab in tabs {
                    let w = item_rect.width() / n;
                    ui.allocate_ui_with_layout(
                        Vec2::new(w, item_rect.height()),
                        egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
                        |ui| {
                            if nav_item(
                                ui,
                                tab,
                                selected == tab,
                                update_notice_visible && tab == Tab::Mine,
                                style,
                                &mut motion,
                            ) {
                                clicked = Some(tab);
                            }
                        },
                    );
                }
            });
        });
    }
    motion.finish(ui);
    clicked
}

/// 玻璃 Dock 载体矩形(bar rect 顶对齐, 86dp = 62 + 阴影房 12×2, :379/:387)。
/// 宿主 bar rect 高 74(62+bottomFloat), 载体独立取 86dp 覆盖到 bar 之下,
/// 与基线 Box 尺寸链一致; 光学捕获以载体为准。
pub fn glass_dock_carrier_rect(bar_rect: Rect) -> Rect {
    Rect::from_min_size(
        bar_rect.min,
        Vec2::new(bar_rect.width(), BAR_HEIGHT + DOCK_SHADOW_ROOM_DP * 2.0),
    )
}

/// 玻璃 Dock 装配；按压抬升与镜片位置由容器共享状态逐帧推进。
fn show_glass_dock(
    ui: &mut Ui,
    bar_rect: Rect,
    selected: Tab,
    today_first: bool,
    update_notice_visible: bool,
    style: &NavStyle,
    motion: &mut motion::IconFrame,
) -> Option<Tab> {
    let tabs = ordered_tabs(today_first);
    let carrier = glass_dock_carrier_rect(bar_rect);
    let position = tabs.iter().position(|t| *t == selected).unwrap_or(0) as f32;
    // 场景快照必须在 Dock 自身元素绘制前录(end_pass 清 graphics, prepare
    // 读不到本帧); 层序 = 当前层已绘内容(内容区 + 宿主背景)。
    let scene = crate::glass_host::dock_frame::scene_capture_shapes(
        ui.ctx(),
        &[ui.layer_id()],
        carrier.min,
    );
    // 沉底底盘(:594-616): lift<1 时选中指示由沉底色块承担。
    let platter_slot = ui.painter().add(egui::Shape::Noop);
    let resting_slot = ui.painter().add(egui::Shape::Noop);
    // DestinationsRow(:968-1060): padding(horizontal=layout.inset) + weight(1f)。
    let (_, layout) = dock_content_geometry(
        carrier.width() * ui.ctx().pixels_per_point(),
        ui.ctx().pixels_per_point(),
        tabs.len() as i32,
    );
    let row = Rect::from_min_max(
        Pos2::new(
            carrier.min.x + BAR_PADDING + layout.inset,
            carrier.min.y + DOCK_SHADOW_ROOM_DP + BAR_PADDING,
        ),
        Pos2::new(
            carrier.max.x - BAR_PADDING - layout.inset,
            carrier.min.y + DOCK_SHADOW_ROOM_DP + BAR_PADDING + BAR_HEIGHT - BAR_PADDING * 2.0,
        ),
    );
    let mut clicked = None;
    let mut pressed = None;
    let mut icons = Vec::with_capacity(tabs.len());
    let mut glyph_shapes: Vec<crate::glass_host::dock_frame::DockGlyph> = Vec::new();
    ui.scope_builder(egui::UiBuilder::new().max_rect(row), |ui| {
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let n = tabs.len() as f32;
            for (index, tab) in tabs.into_iter().enumerate() {
                let w = row.width() / n;
                ui.allocate_ui_with_layout(
                    Vec2::new(w, row.height()),
                    egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
                    |ui| {
                        let item = glass_dock_item(
                            ui,
                            tab,
                            update_notice_visible && tab == Tab::Mine,
                            style,
                            &mut glyph_shapes,
                        );
                        if item.response.clicked() {
                            clicked = Some(tab);
                        }
                        if item.response.is_pointer_button_down_on() {
                            pressed = Some(index as f32);
                        }
                        icons.push((index, tab, item));
                    },
                );
            }
        });
    });
    let selected_position = clicked
        .and_then(|tab| tabs.iter().position(|item| *item == tab))
        .map_or(position, |index| index as f32);
    let lens = motion::lens_frame(ui, selected_position, pressed);
    for (index, tab, item) in icons {
        // LiquidGlassNavigationBar.kt:205-211：按住期间仅镜片覆盖项缓转。
        let held = pressed.is_some() && (lens.position() - index as f32).abs() < 0.5;
        let phase = motion.observe(ui, tab, held);
        if let Some(shape) = motion::animated_icon_shape(
            tab,
            item.icon_rect,
            style.scheme.on_surface_variant,
            phase,
            ui.ctx().pixels_per_point(),
        ) {
            item.painter.set(item.icon_slot, shape.clone());
            glyph_shapes[item.glyph_index].shape = shape;
        }
    }
    let input = DockFrameInput {
        carrier_rect: carrier,
        density: ui.ctx().pixels_per_point(),
        count: tabs.len() as i32,
        position: lens.position(),
        lift: lens.lift(),
        jelly: 0.0,
        stretch_y: None,
        glow: LiquidGlassGlow::NONE,
        scheme: style.scheme,
        // 主界面通过 Ui::set_style 注入主题，Context 的全局主题可能不同。
        dark: ui.visuals().dark_mode,
        tier: style.tier.expect("glass_pipeline_available gate"),
    };
    let frame = assemble_dock_frame(&input);
    if let Some(rest) = resting_platter_paint(&input) {
        ui.painter().set(
            resting_slot,
            egui::epaint::RectShape::filled(rest.rect, rest.radius, rest.color),
        );
    }
    let glyphs = crate::glass_host::dock_frame::glyph_capture_shapes(&glyph_shapes, carrier.min);
    crate::glass_host::dock_frame::paint_dock_frame(
        ui.painter(),
        platter_slot,
        input,
        frame,
        scene,
        glyphs,
    );
    // egui-wgpu 0.38 只有 new_paint_callback 一个入口(lib.rs:33), 执行器
    // 搭载体矩形 paint callback 进场(prepare 做捕获/合成/platter pass,
    // paint 画 lens/lensContent — 排在字形之后, 层3/4 覆盖层2 同基线)。
    clicked
}

/// DestinationsRow 单项(:989-1058): 24dp 图标 + LABEL_GAP 2 + LABEL_SIZE 10sp
/// Medium 标签; tint=ordinaryTint(未选 onSurfaceVariant, 选中亦同 — 镜片
/// 内容承担选中着色); badge 7dp TopEnd primary。绘制同时录字形捕获。
struct GlassDockItem {
    response: egui::Response,
    painter: egui::Painter,
    icon_rect: Rect,
    icon_slot: egui::layers::ShapeIdx,
    glyph_index: usize,
}

fn glass_dock_item(
    ui: &mut Ui,
    tab: Tab,
    update_dot: bool,
    style: &NavStyle,
    glyphs: &mut Vec<crate::glass_host::dock_frame::DockGlyph>,
) -> GlassDockItem {
    let (rect, response) = ui.allocate_exact_size(ui.available_size(), Sense::click());
    let tint = style.scheme.on_surface_variant;
    let font = egui::FontId::proportional(dock::LABEL_SIZE);
    let galley = ui
        .painter()
        .layout_no_wrap(tab_label_localized(tab, style.locale), font, tint);
    // Column 垂直居中(:1001): 24dp 图标 + Spacer LABEL_GAP + 10sp 标签。
    let column_h = 24.0 + dock::LABEL_GAP + galley.size().y;
    let icon_top = rect.center().y - column_h / 2.0;
    let icon_rect = Rect::from_min_size(
        Pos2::new(rect.center().x - 12.0, icon_top),
        Vec2::new(24.0, 24.0),
    );
    let icon_shape = crate::render::icons::icon_shape(tab_icon(tab), icon_rect, tint);
    let icon_slot = ui.painter().add(icon_shape.clone());
    let glyph_index = glyphs.len();
    glyphs.push(crate::glass_host::dock_frame::DockGlyph {
        shape: icon_shape,
        clip_rect: rect,
    });
    let text_pos = Pos2::new(
        rect.center().x - galley.size().x / 2.0,
        icon_rect.bottom() + dock::LABEL_GAP,
    );
    let text_shape = egui::epaint::TextShape::new(text_pos, galley, tint);
    ui.painter().add(text_shape.clone());
    glyphs.push(crate::glass_host::dock_frame::DockGlyph {
        shape: text_shape.into(),
        clip_rect: rect,
    });
    if update_dot {
        let dot_center = Pos2::new(icon_rect.right() - 3.5, icon_rect.top() + 3.5);
        let dot = egui::epaint::CircleShape::filled(dot_center, 3.5, style.scheme.primary);
        ui.painter().add(dot);
        glyphs.push(crate::glass_host::dock_frame::DockGlyph {
            shape: dot.into(),
            clip_rect: rect,
        });
    }
    GlassDockItem {
        response,
        painter: ui.painter().clone(),
        icon_rect,
        icon_slot,
        glyph_index,
    }
}

/// P2-6: 合成跑道胶囊(CombinedRailItem, SleepyNavHost.kt:1055-1121)。
/// 外 padding(h8,v4); 内胶囊 width56 RoundedCornerShape(percent=50)
/// bg selected?primaryContainer:Transparent padding(vertical4);
/// 上下 Box28 各塞 Icon22(:1099 scheduleIcon / :1110 tabIcon), 中线
/// HorizontalDivider padding(h10) thickness0.5 onSurfaceVariant@hairline; 无 label。
/// 资源批: 22dp 真图标(上半 Tab.Schedule.icon, 下半从 tab 图标, MainActivity.kt:238-241)。
fn combined_rail_item(
    ui: &mut Ui,
    tab: Tab,
    selected: bool,
    update_dot: bool,
    style: &NavStyle,
    motion: &mut motion::IconFrame,
) -> bool {
    // 外形 72×72.5 = 8+56+8 / 4+64.5+4; 胶囊高 4+28+0.5+28+4=64.5。
    let (outer, response) = ui.allocate_exact_size(Vec2::new(72.0, 72.5), Sense::click());
    let capsule = outer.shrink2(Vec2::new(8.0, 4.0));
    let scheme = &style.scheme;
    let container = if selected {
        scheme.primary_container
    } else {
        Color32::TRANSPARENT
    };
    let icon_color = if selected {
        scheme.on_primary_container
    } else {
        scheme.on_surface_variant
    };
    let painter = ui.painter();
    // percent=50 圆角 = 短边一半(竖胶囊短边为宽 56 → 28)。
    painter.rect_filled(capsule, capsule.width() / 2.0, container);
    let top_box_center = Pos2::new(capsule.center().x, capsule.top() + 4.0 + 14.0);
    let bottom_box = Rect::from_center_size(
        Pos2::new(capsule.center().x, capsule.bottom() - 4.0 - 14.0),
        Vec2::new(28.0, 28.0),
    );
    // SleepyNavHost.kt:1099 上半课表图标不接 driver，下半才用 tabDriver。
    crate::render::icons::paint_icon(
        painter,
        tab_icon(Tab::Schedule),
        Rect::from_center_size(top_box_center, Vec2::splat(22.0)),
        icon_color,
    );
    paint_nav_icon(
        ui,
        tab,
        Rect::from_center_size(bottom_box.center(), Vec2::splat(22.0)),
        icon_color,
        &response,
        motion,
    );
    let mid_y = capsule.center().y;
    painter.line_segment(
        [
            Pos2::new(capsule.left() + 10.0, mid_y),
            Pos2::new(capsule.right() - 10.0, mid_y),
        ],
        Stroke::new(
            0.5,
            crate::render::theme::with_alpha(
                scheme.on_surface_variant,
                crate::theme::mode::alpha::HAIRLINE,
            ),
        ),
    );
    if update_dot {
        // 下半 Box28 TopEnd 7dp primary 圆点(:1113-1119)。
        painter.circle_filled(
            Pos2::new(bottom_box.right() - 3.5, bottom_box.top() + 3.5),
            3.5,
            scheme.primary,
        );
    }
    response.clicked()
}

/// 双栏面板内容画完后，用面板外的背景色盖住四角，等价于安卓的圆角裁剪。
pub fn cover_pane_corners(painter: &egui::Painter, pane: Rect, background: Color32) {
    painter
        .with_clip_rect(pane.intersect(painter.clip_rect()))
        .rect_stroke(
            pane,
            crate::shell::layout::CARD_CORNER_RADIUS,
            Stroke::new(8.0, background),
            StrokeKind::Outside,
        );
}

/// 双栏 Rail(:642/:1019): Today/Manage/Mine 恒序; 派生当前 tab 落合成
/// 跑道胶囊(选中), 其余普通项。点击回传 tab, 宿主 select。
pub fn show_rail(
    ui: &mut Ui,
    rect: Rect,
    current: Tab,
    update_notice_visible: bool,
    style: &NavStyle,
) -> Option<Tab> {
    let mut motion = motion::IconFrame::begin(ui, current, NavForm::Rail);
    ui.painter().rect_filled(rect, 0.0, style.scheme.surface);
    let mut clicked = None;
    let items = rail_items(current);
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
        ui.vertical_centered(|ui| {
            ui.add_space(24.0);
            for item in items {
                let tab = item.tab();
                let hit = match item {
                    RailItem::Combined { selected, .. } => combined_rail_item(
                        ui,
                        tab,
                        selected,
                        item.show_update_dot(update_notice_visible),
                        style,
                        &mut motion,
                    ),
                    RailItem::Plain { selected, .. } => nav_item(
                        ui,
                        tab,
                        selected,
                        item.show_update_dot(update_notice_visible),
                        style,
                        &mut motion,
                    ),
                };
                if hit {
                    clicked = Some(tab);
                }
                ui.add_space(12.0);
            }
        });
    });
    motion.finish(ui);
    clicked
}

/// TintOnly 玻璃 Dock 纯 CPU 背板(plan.rs DockFallbackPaint 常量直通,
/// NavigationBar:561-571)。Full/BlurVibrancy 不调本函数。
pub fn paint_tint_only_dock(painter: &egui::Painter, rect: Rect, dark: bool) {
    let paint = crate::glass_host::plan::DockFallbackPaint;
    let scheme = if dark {
        crate::theme::palette::dark_scheme()
    } else {
        crate::theme::palette::light_scheme()
    };
    let tint = scheme.surface_container;
    let alpha = paint.tint_alpha(dark);
    let fill = Color32::from_rgba_unmultiplied(
        tint.r(),
        tint.g(),
        tint.b(),
        (alpha * 255.0).round() as u8,
    );
    let b = paint.border_color(dark);
    let to_u8 = |c: f32| (c.clamp(0.0, 1.0) * 255.0).round() as u8;
    let border =
        Color32::from_rgba_unmultiplied(to_u8(b[0]), to_u8(b[1]), to_u8(b[2]), to_u8(b[3]));
    painter.rect_filled(rect, sleepy_glass::physics::dock::BAR_HEIGHT / 2.0, fill);
    painter.rect_stroke(
        rect,
        sleepy_glass::physics::dock::BAR_HEIGHT / 2.0,
        Stroke::new(paint.border_width_px(1.0), border),
        StrokeKind::Middle,
    );
}

// ---------------------------------------------------------------------
// 义务5: Dock 四层光学 pane 装配(LiquidGlassNavigationBar.kt 基线 b356e2349)。
// 纯逻辑装配, 不触 GPU; 执行器在 glass_host/dock_frame.rs。
// ---------------------------------------------------------------------

use sleepy_glass::contour::{
    kotlin_max_f32, kotlin_min_f32, DockPlatterShape, LiquidGlassCornerRadii,
};
use sleepy_glass::material::{
    Color as GlassColor, ColorScheme as GlassColorScheme, LiquidGlassGlow, LiquidGlassRim,
    LiquidGlassStyle,
};
use sleepy_glass::physics::dock::{self, DockLayout, BAR_HEIGHT, BAR_PADDING};
use sleepy_glass::pipeline::atlas::{self, HazeAtlas};
use sleepy_glass::pipeline::uniforms::{ContourInput, HeadInput};
use sleepy_glass::pipeline::wire::{
    fallback_uniform, haze_sampling_pair, FallbackInput, FallbackUniform,
};
use sleepy_glass::shader::GlassUniforms;
use sleepy_glass::shape::{Rect2, Size2};

use crate::glass_host::pipeline::assemble_full_pane_uniforms;
use crate::glass_host::plan::PlanError;

/// 阴影房 dp(:379 shadowRoomDp=12.dp); 载体高 = BAR_HEIGHT + 2×12 = 86dp。
pub const DOCK_SHADOW_ROOM_DP: f32 = 12.0;
/// lensContent 层深度(:857 层4, 在 lens 之上)。
pub const DOCK_LENS_CONTENT_DEPTH: f32 = 2.0;

/// 捕获 id 固定表(与 glass_host/dock_frame.rs 执行器共用)。
pub const DOCK_BACKDROP_ID: u32 = 1;
pub const DOCK_PLATTER_SOURCE_ID: u32 = 2;
pub const DOCK_PLATTER_ID: u32 = 3;
pub const DOCK_LENS_BACKDROP_ID: u32 = 4;
pub const DOCK_GLYPHS_ID: u32 = 5;
pub const DOCK_HAZE_ID: u32 = 6;
pub const DOCK_BLUR_TEMP_ID: u32 = 7;

/// tabViewDockLayout(:127-136)逐字。四 tab 用 SwiftUI TabView 参照的
/// 88.25pt 静止镜片下限; 其余 count 委托 FlClashDockPhysics.dockLayout。
/// max/min 走 kotlin_* 单点(NaN 传播 + ±0 取向), 禁 Rust f32::max/min。
pub fn tab_view_dock_layout(span: f32, count: i32) -> DockLayout {
    if count != 4 {
        return dock::dock_layout(span, count);
    }
    let measured_four_tab_lens_width = 88.25f32;
    let padding = BAR_PADDING;
    let natural_pitch = (span - padding * 2.0) / count as f32;
    let lens = kotlin_min_f32(
        kotlin_max_f32(measured_four_tab_lens_width, natural_pitch + padding * 2.0),
        span,
    );
    let pitch = (span - lens) / (count - 1) as f32;
    DockLayout {
        pitch,
        lens,
        inset: (lens - pitch) / 2.0,
    }
}

/// 排版计算(:245-248): spanDp=max(1f, barWidthPx/density − BAR_PADDING×2)。
/// 入参 bar_width_px 为物理 px。返回 (span_dp, layout)。
pub fn dock_content_geometry(bar_width_px: f32, density: f32, count: i32) -> (f32, DockLayout) {
    let span_dp = kotlin_max_f32(1.0, bar_width_px / density - BAR_PADDING * 2.0);
    (span_dp, tab_view_dock_layout(span_dp, count))
}

/// 一次 Dock 装配的输入(载体矩形逻辑点 + 动力学快照 + 主题/档位)。
#[derive(Debug, Clone)]
pub struct DockFrameInput {
    pub carrier_rect: Rect,
    pub density: f32,
    pub count: i32,
    pub position: f32,
    pub lift: f32,
    pub jelly: f32,
    pub stretch_y: Option<f32>,
    pub glow: LiquidGlassGlow,
    pub scheme: WakeUpColorScheme,
    pub dark: bool,
    pub tier: PipelineTier,
}

/// 单层 pane 的装配产物(Full uniforms + BlurVibrancy 回退面)。
#[derive(Debug, Clone, Copy)]
pub enum DockPaneSpec {
    Platter {
        uniforms: GlassUniforms,
        fallback: FallbackUniform,
    },
    Lens {
        uniforms: GlassUniforms,
        fallback: FallbackUniform,
    },
    LensContent {
        uniforms: GlassUniforms,
        fallback: FallbackUniform,
    },
}

/// 层身份(执行器/测试分辨用)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DockLayerKind {
    Platter,
    Lens,
    LensContent,
}

impl DockPaneSpec {
    pub fn kind(&self) -> DockLayerKind {
        match self {
            Self::Platter { .. } => DockLayerKind::Platter,
            Self::Lens { .. } => DockLayerKind::Lens,
            Self::LensContent { .. } => DockLayerKind::LensContent,
        }
    }

    pub fn uniforms(&self) -> &GlassUniforms {
        match self {
            Self::Platter { uniforms, .. }
            | Self::Lens { uniforms, .. }
            | Self::LensContent { uniforms, .. } => uniforms,
        }
    }

    pub fn fallback(&self) -> &FallbackUniform {
        match self {
            Self::Platter { fallback, .. }
            | Self::Lens { fallback, .. }
            | Self::LensContent { fallback, .. } => fallback,
        }
    }

    /// pane 帧请求。platter 源随 haze 在场与否切换(Effect.kt:92 haze>0
    /// 才建双图谱): Full 采 HAZE, 降级采 platter 域源裁剪。
    pub fn pane_request(&self) -> PaneRequest {
        match self {
            Self::Platter { uniforms, .. } => {
                let source = if uniforms.u_haze > 0.0 {
                    DOCK_HAZE_ID
                } else {
                    DOCK_PLATTER_SOURCE_ID
                };
                PaneRequest {
                    id: 1,
                    depth: 0.0,
                    source,
                    target: DrawTarget::Capture(DOCK_PLATTER_ID),
                }
            }
            Self::Lens { .. } => PaneRequest {
                id: 2,
                depth: 1.0,
                source: DOCK_LENS_BACKDROP_ID,
                target: DrawTarget::Screen,
            },
            Self::LensContent { .. } => PaneRequest {
                id: 3,
                depth: DOCK_LENS_CONTENT_DEPTH,
                source: DOCK_GLYPHS_ID,
                target: DrawTarget::Screen,
            },
        }
    }
}

/// 一帧四层装配产物。
#[derive(Debug, Clone)]
pub struct DockFrame {
    pub captures: Vec<CaptureRequest>,
    pub panes: Vec<PaneRequest>,
    pub specs: Vec<DockPaneSpec>,
    pub platter_atlas: Option<HazeAtlas>,
    pub layout: DockLayout,
    pub lens_rect: Rect2,
}

fn glass_color(c: Color32) -> GlassColor {
    // Color32 预乘存储; Compose Color 是直 alpha, 先解预乘再归一化。
    let [r, g, b, a] = c.to_srgba_unmultiplied();
    GlassColor {
        r: r as f32 / 255.0,
        g: g as f32 / 255.0,
        b: b as f32 / 255.0,
        a: a as f32 / 255.0,
    }
}

fn glass_scheme(scheme: &WakeUpColorScheme) -> GlassColorScheme {
    GlassColorScheme {
        surface_container_highest: glass_color(scheme.surface_container_highest),
    }
}

/// 捕获请求固定表。Full 七块(含 haze 双图谱+中间趟); 降级五块。
pub fn dock_capture_requests(tier: PipelineTier) -> Vec<CaptureRequest> {
    let mut v = vec![
        CaptureRequest {
            id: DOCK_BACKDROP_ID,
            role: CaptureRole::Backdrop,
        },
        CaptureRequest {
            id: DOCK_PLATTER_SOURCE_ID,
            role: CaptureRole::Backdrop,
        },
        CaptureRequest {
            id: DOCK_PLATTER_ID,
            role: CaptureRole::Backdrop,
        },
        CaptureRequest {
            id: DOCK_LENS_BACKDROP_ID,
            role: CaptureRole::LensBackdrop,
        },
        CaptureRequest {
            id: DOCK_GLYPHS_ID,
            role: CaptureRole::LensContent,
        },
    ];
    if tier == PipelineTier::Full {
        v.push(CaptureRequest {
            id: DOCK_HAZE_ID,
            role: CaptureRole::HazeSource,
        });
        v.push(CaptureRequest {
            id: DOCK_BLUR_TEMP_ID,
            role: CaptureRole::HazeSource,
        });
    }
    v
}

/// platter pill 材质的 haze 双图谱(仅 Full)。hazeBlurPx=style.hazeBlur×density
/// (Effect.kt:94 inputBlurPx=null 走半径单位), sampled=0, effectOrigin=(0,0)
/// (platter 域源裁剪自身即原点)。
pub fn platter_haze_atlas(input: &DockFrameInput) -> Option<HazeAtlas> {
    if input.tier != PipelineTier::Full {
        return None;
    }
    let style = LiquidGlassStyle::pill(&glass_scheme(&input.scheme), input.dark);
    let platter_px = [
        input.carrier_rect.width() * input.density,
        BAR_HEIGHT * input.density,
    ];
    Some(atlas::haze_atlas(
        platter_px,
        [0.0, 0.0],
        style.haze_blur as f32 * input.density,
        0.0,
        0.0,
    ))
}

/// lens 载体原点 px(:757-758): leftPx=(BAR_PADDING+inset+lensRect.left)×density,
/// topPx=(shadowRoom+BAR_PADDING+lensRect.top)×density。载体本地坐标。
pub fn lens_carrier_origin_px(input: &DockFrameInput, layout: DockLayout, r: Rect2) -> [f32; 2] {
    let d = input.density;
    [
        (BAR_PADDING + layout.inset + r.left) * d,
        (DOCK_SHADOW_ROOM_DP + BAR_PADDING + r.top) * d,
    ]
}

/// 沉底底盘绘制参数(:594-616)。lift<1 才画; 色=secondaryContainer
/// α×(1−lift)(SelectionColors.kt:16 selectedContainer=secondaryContainer)。
#[derive(Debug, Clone, Copy)]
pub struct RestingPlatterPaint {
    pub rect: Rect,
    pub radius: f32,
    pub color: Color32,
}

pub fn resting_platter_paint(input: &DockFrameInput) -> Option<RestingPlatterPaint> {
    if input.lift >= 1.0 {
        return None;
    }
    let d = input.density;
    let (_, layout) = dock_content_geometry(input.carrier_rect.width() * d, d, input.count);
    let r = dock::lens_rect(
        input.position,
        input.jelly,
        layout.pitch,
        layout.lens,
        BAR_HEIGHT - BAR_PADDING * 2.0,
        input.lift,
        input.stretch_y,
    );
    let rect = Rect::from_min_size(
        Pos2::new(
            input.carrier_rect.min.x + BAR_PADDING + (layout.inset + r.left),
            input.carrier_rect.min.y + DOCK_SHADOW_ROOM_DP + BAR_PADDING + r.top,
        ),
        Vec2::new(r.width(), r.height()),
    );
    let base = input.scheme.secondary_container;
    let alpha = base.a() as f32 / 255.0 * (1.0 - input.lift.clamp(0.0, 1.0));
    Some(RestingPlatterPaint {
        rect,
        radius: r.height() / 2.0,
        color: crate::render::theme::with_alpha(base, alpha),
    })
}

/// lens/lensContent 共用几何装配(:766-785 / :893-916)。style 已 scale(lift)。
fn lens_pane_uniforms(
    input: &DockFrameInput,
    layout: DockLayout,
    r: Rect2,
    style: &LiquidGlassStyle,
    glow: LiquidGlassGlow,
) -> (GlassUniforms, FallbackUniform) {
    let d = input.density;
    let carrier_px = [
        input.carrier_rect.width() * d,
        input.carrier_rect.height() * d,
    ];
    let origin = lens_carrier_origin_px(input, layout, r);
    let radius = r.height() / 2.0;
    let sampling = atlas::sampling(
        origin,
        d,
        Rect2::new(0.0, 0.0, carrier_px[0], carrier_px[1]),
    );
    let head = HeadInput {
        size_dp: [r.width(), r.height()],
        origin_px: origin,
        density: d,
        stretch: 1.0,
        atlas_size_px: carrier_px,
        sampling,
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
        glow,
        density: d,
        outline: None,
        dual_contours: None,
        goo: None,
        rim: None,
        exact_contours: None,
        cached_outline_profile: None,
        tolerance: 0.01,
    };
    let uniforms = assemble_full_pane_uniforms(&head, &contour, style);
    let fallback = fallback_uniform(
        &FallbackInput {
            origin_px: origin,
            density: d,
            sampling,
            atlas_size_px: carrier_px,
            pane_size_dp: [r.width(), r.height()],
            tint: [0.0; 4],
            corners_dp: [radius; 4],
            border: [0.0; 4],
        },
        input.tier,
    );
    (uniforms, fallback)
}

/// G10 单控件玻璃座装配(ScheduleScreen.kt:903-914 WeekNavButton glasmio 分支,
/// GlassControlModifier.kt regular 材质): 36dp×scale 圆形座, LiquidGlassStyle.regular
/// (深浅 tint 分叉), 光学管线复用 assemble_full_pane_uniforms + fallback_uniform 单点,
/// 无新造光学路径。origin/atlas 由调用方(场景捕获执行器)按载体供给。
pub struct GlassControlSeat {
    pub uniforms: GlassUniforms,
    pub fallback: FallbackUniform,
}

pub fn glass_control_seat(
    scheme: &WakeUpColorScheme,
    dark: bool,
    seat_scale: f32,
    density: f32,
    tier: PipelineTier,
) -> GlassControlSeat {
    let side = 36.0 * seat_scale;
    let radius = side / 2.0;
    let style = LiquidGlassStyle::regular(&glass_scheme(scheme), dark);
    // ⚠️-2(修复轮1): d 原硬编码 1.0, density!=1 时 atlas/采样域与捕获 RT
    // (dp×density, dock_frame.rs:66-67 同口径)不一致; 现随真实 density。
    let d = density;
    let origin = [0.0, 0.0];
    let atlas_size = [side * d, side * d];
    let sampling = atlas::sampling(
        origin,
        d,
        Rect2::new(0.0, 0.0, atlas_size[0], atlas_size[1]),
    );
    let head = HeadInput {
        size_dp: [side, side],
        origin_px: origin,
        density: d,
        stretch: 1.0,
        atlas_size_px: atlas_size,
        sampling,
        haze_sampling: None,
        held_frost_texel_px: 0.0,
        frost_radius_sampling: false,
        veil: [0.0; 4],
        corners_dp: [radius; 4],
        circular_corners: true,
    };
    let contour = ContourInput {
        size_dp: [side, side],
        corners: LiquidGlassCornerRadii::uniform(radius),
        glow: LiquidGlassGlow::NONE,
        density: d,
        outline: None,
        dual_contours: None,
        goo: None,
        rim: None,
        exact_contours: None,
        cached_outline_profile: None,
        tolerance: 0.01,
    };
    let uniforms = assemble_full_pane_uniforms(&head, &contour, &style);
    let tint = style.tint;
    let fallback = fallback_uniform(
        &FallbackInput {
            origin_px: origin,
            density: d,
            sampling,
            atlas_size_px: atlas_size,
            pane_size_dp: [side, side],
            tint: [tint.r, tint.g, tint.b, tint.a],
            corners_dp: [radius; 4],
            // GlassControlModifier regular: 0.5dp 发丝, hairline α 随材质(亮 0.25/暗 hairline_side 0.75)。
            border: [0.0, 0.0, 0.0, style.hairline_side_or_hairline() as f32],
        },
        tier,
    );
    GlassControlSeat { uniforms, fallback }
}

/// 贴底玻璃导航条光学背板装配(GlassAttachedNavigationBar.kt:28-52): 对位
/// Box(matchParentSize + padding(horizontal=8dp)).glassControl(shape=
/// NativeGlassSheetTopSectionShape, enabled=false, registerPane=false,
/// role=Sheet)。role=Sheet 材质(GlassControlModifier.kt:136/147): 深色沿用
/// LiquidGlassStyle.sheet(dark) 原值, 浅色覆写 blur=10.0; rim 恒为
/// LiquidGlassRim.sheet()(:147)。形状取 GlassOverlays.kt:413-420
/// NativeGlassSheetTopSectionShape(topStart/topEnd=36dp 承 NativeGlassSheetShape,
/// bottomStart/bottomEnd=0dp 裁平)。本控件不接手势(enabled=false)、不进全局
/// pane 登记表(registerPane=false), 只装配单层背板 uniforms, 光学管线仍是
/// assemble_full_pane_uniforms + fallback_uniform 单点(glass_control_seat 同式),
/// 不新造第二套。
pub const ATTACHED_NAV_BACKING_TOP_RADIUS_DP: f32 = 36.0;
pub const ATTACHED_NAV_BACKING_HORIZONTAL_INSET_DP: f32 = 8.0;

pub struct AttachedNavBacking {
    /// 背板实际矩形(= bar_rect 左右各收 8dp, 上下不收)。
    pub rect_dp: Rect,
    pub uniforms: GlassUniforms,
    pub fallback: FallbackUniform,
}

/// bar_rect: 宿主已按 inset 分配的贴底栏载体矩形(= show_bottom_nav 的 rect,
/// 与经典 NavigationBar modifier.fillMaxWidth() 同口径, 不含阴影房)。
pub fn glass_attached_nav_backing(
    bar_rect: Rect,
    dark: bool,
    density: f32,
    tier: PipelineTier,
) -> AttachedNavBacking {
    let rect = bar_rect.shrink2(Vec2::new(ATTACHED_NAV_BACKING_HORIZONTAL_INSET_DP, 0.0));
    let size_dp = [rect.width(), rect.height()];
    let base_style = LiquidGlassStyle::sheet(dark);
    let style = if dark {
        base_style
    } else {
        LiquidGlassStyle {
            blur: 10.0,
            ..base_style
        }
    };
    let rim = LiquidGlassRim::sheet();
    let d = density;
    let origin = [0.0, 0.0];
    let atlas_size = [size_dp[0] * d, size_dp[1] * d];
    let corners = LiquidGlassCornerRadii::from_dp([
        ATTACHED_NAV_BACKING_TOP_RADIUS_DP,
        ATTACHED_NAV_BACKING_TOP_RADIUS_DP,
        0.0,
        0.0,
    ]);
    let sampling = atlas::sampling(
        origin,
        d,
        Rect2::new(0.0, 0.0, atlas_size[0], atlas_size[1]),
    );
    let head = HeadInput {
        size_dp,
        origin_px: origin,
        density: d,
        stretch: 1.0,
        atlas_size_px: atlas_size,
        sampling,
        haze_sampling: None,
        held_frost_texel_px: 0.0,
        frost_radius_sampling: false,
        veil: [0.0; 4],
        corners_dp: corners.as_array(),
        circular_corners: false,
    };
    let contour = ContourInput {
        size_dp,
        corners,
        glow: LiquidGlassGlow::NONE,
        density: d,
        outline: None,
        dual_contours: None,
        goo: None,
        rim: Some(&rim),
        exact_contours: None,
        cached_outline_profile: None,
        tolerance: 0.01,
    };
    let uniforms = assemble_full_pane_uniforms(&head, &contour, &style);
    let tint = style.tint;
    let fallback = fallback_uniform(
        &FallbackInput {
            origin_px: origin,
            density: d,
            sampling,
            atlas_size_px: atlas_size,
            pane_size_dp: size_dp,
            tint: [tint.r, tint.g, tint.b, tint.a],
            corners_dp: corners.as_array(),
            // GlassControlModifier Sheet 角色不走 tinted 分支, 发丝按材质
            // hairline_side_or_hairline 单点(glass_control_seat 同式)。
            border: [0.0, 0.0, 0.0, style.hairline_side_or_hairline() as f32],
        },
        tier,
    );
    AttachedNavBacking {
        rect_dp: rect,
        uniforms,
        fallback,
    }
}

/// 四层装配单点。platter(pill/standard)→lens→lensContent, 深度 0/1/2。
pub fn assemble_dock_frame(input: &DockFrameInput) -> DockFrame {
    let d = input.density;
    let (span, layout) = dock_content_geometry(input.carrier_rect.width() * d, d, input.count);
    let _ = span;
    let r = dock::lens_rect(
        input.position,
        input.jelly,
        layout.pitch,
        layout.lens,
        BAR_HEIGHT - BAR_PADDING * 2.0,
        input.lift,
        input.stretch_y,
    );
    let scheme = glass_scheme(&input.scheme);
    let carrier_px = [
        input.carrier_rect.width() * d,
        input.carrier_rect.height() * d,
    ];
    let platter_px = [input.carrier_rect.width() * d, BAR_HEIGHT * d];
    let platter_origin = [0.0, DOCK_SHADOW_ROOM_DP * d];
    let platter_size_dp = [platter_px[0] / d, platter_px[1] / d];
    let platter_radius = platter_size_dp[1] / 2.0;

    // platter 层: Full 走 pill+haze 双图谱; 降级走 standard(pill)(haze→整片 blur)。
    let atlas = platter_haze_atlas(input);
    let base_style = LiquidGlassStyle::pill(&scheme, input.dark);
    let (platter_uniforms, platter_sampling, platter_atlas_size) = if let Some(atlas) = atlas {
        let (clear_s, haze_s) = haze_sampling_pair(&atlas, d);
        let mut shape = DockPlatterShape::new(0.01);
        let size_px = Size2::new(platter_px[0], platter_px[1]);
        let px_outline = shape
            .create_outline(size_px, d)
            .expect("platter Generic 分支")
            .clone();
        let exact = shape.exact_contours_for(&px_outline).expect("exact 描述符");
        let profile = shape.optical_profile(size_px, d).expect("正尺寸必有剖面");
        let head = HeadInput {
            size_dp: platter_size_dp,
            origin_px: platter_origin,
            density: d,
            stretch: 1.0,
            atlas_size_px: atlas.size_px,
            sampling: clear_s,
            haze_sampling: Some(haze_s),
            held_frost_texel_px: 0.0,
            frost_radius_sampling: false,
            veil: [0.0; 4],
            corners_dp: [platter_radius; 4],
            circular_corners: false,
        };
        let contour = ContourInput {
            size_dp: platter_size_dp,
            corners: LiquidGlassCornerRadii::uniform(platter_radius),
            glow: input.glow,
            density: d,
            outline: Some(&profile.path),
            dual_contours: None,
            goo: None,
            rim: None,
            exact_contours: Some(&exact),
            cached_outline_profile: Some(profile),
            tolerance: 0.01,
        };
        (
            assemble_full_pane_uniforms(&head, &contour, &base_style),
            clear_s,
            atlas.size_px,
        )
    } else {
        let style = LiquidGlassStyle::standard(base_style);
        let sampling = atlas::sampling(
            platter_origin,
            d,
            Rect2::new(0.0, 0.0, carrier_px[0], carrier_px[1]),
        );
        let head = HeadInput {
            size_dp: platter_size_dp,
            origin_px: platter_origin,
            density: d,
            stretch: 1.0,
            atlas_size_px: carrier_px,
            sampling,
            haze_sampling: None,
            held_frost_texel_px: 0.0,
            frost_radius_sampling: false,
            veil: [0.0; 4],
            corners_dp: [platter_radius; 4],
            circular_corners: false,
        };
        let contour = ContourInput {
            size_dp: platter_size_dp,
            corners: LiquidGlassCornerRadii::uniform(platter_radius),
            glow: input.glow,
            density: d,
            outline: None,
            dual_contours: None,
            goo: None,
            rim: None,
            exact_contours: None,
            cached_outline_profile: None,
            tolerance: 0.01,
        };
        (
            assemble_full_pane_uniforms(&head, &contour, &style),
            sampling,
            carrier_px,
        )
    };
    let sc = input.scheme.surface_container;
    let platter_fallback = fallback_uniform(
        &FallbackInput {
            origin_px: platter_origin,
            density: d,
            sampling: platter_sampling,
            atlas_size_px: platter_atlas_size,
            pane_size_dp: platter_size_dp,
            tint: [
                sc.r() as f32 / 255.0,
                sc.g() as f32 / 255.0,
                sc.b() as f32 / 255.0,
                sleepy_glass::fallback::dock_backing_alpha(input.dark),
            ],
            corners_dp: [platter_radius; 4],
            border: sleepy_glass::fallback::dock_border_color(input.dark),
        },
        input.tier,
    );

    let lens_style = LiquidGlassStyle::lens(&scheme, input.dark).scale(input.lift as f64);
    let (lens_u, lens_f) = lens_pane_uniforms(input, layout, r, &lens_style, input.glow);
    let content_style =
        LiquidGlassStyle::lens_content(&scheme, input.dark).scale(input.lift as f64);
    let (content_u, content_f) =
        lens_pane_uniforms(input, layout, r, &content_style, LiquidGlassGlow::NONE);

    let specs = vec![
        DockPaneSpec::Platter {
            uniforms: platter_uniforms,
            fallback: platter_fallback,
        },
        DockPaneSpec::Lens {
            uniforms: lens_u,
            fallback: lens_f,
        },
        DockPaneSpec::LensContent {
            uniforms: content_u,
            fallback: content_f,
        },
    ];
    let panes = specs.iter().map(|s| s.pane_request()).collect();
    DockFrame {
        captures: dock_capture_requests(input.tier),
        panes,
        specs,
        platter_atlas: atlas,
        layout,
        lens_rect: r,
    }
}

/// 玻璃 Dock 光学帧闸(dock_glass_plan 同闸): 经典形态/TintOnly/渲染器
/// 缺失返回 None; 否则装配四层。
pub fn dock_optical_frame(
    nav_form: NavForm,
    tier: Option<PipelineTier>,
    input: &DockFrameInput,
) -> Option<DockFrame> {
    if !matches!(
        nav_form,
        NavForm::GlassDock | NavForm::GlassAttachedNavigationBar
    ) || !glass_pipeline_available(tier)
    {
        return None;
    }
    Some(assemble_dock_frame(input))
}

/// plan_frame 漏层错误的执行层别名(与 glass_host::plan::PlanError 同一)。
pub type DockPlanError = PlanError;

#[cfg(test)]
mod pane_corner_tests {
    use super::*;

    #[test]
    fn cover_pane_corners_strokes_outside_pane_with_background() {
        let pane = Rect::from_min_size(Pos2::new(16.0, 24.0), Vec2::new(320.0, 480.0));
        let background = Color32::from_rgb(12, 34, 56);
        let ctx = egui::Context::default();
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0))),
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            cover_pane_corners(ui.painter(), pane, background);
        });
        output.textures_delta.clear();
        let mut rects = output
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(shape) => Some((clipped.clip_rect, shape)),
                _ => None,
            });
        let (clip_rect, shape) = rects.next().expect("cover_pane_corners must emit one rect");
        assert!(rects.next().is_none(), "exactly one rect shape");
        assert_eq!(shape.stroke.color, background);
        assert!(matches!(shape.stroke_kind, StrokeKind::Outside));
        assert_eq!(clip_rect, pane);
    }
}
