//! 壳层导航绘制(render-1 义务2/8 + 资源批图标接线): 已锁 NavForm/
//! rail_items/ordered_tabs 的 egui 消费。色值消费 ThemeResolution.scheme
//! (30 角色色板, shell-2 已锁), 文案消费 tab_label(strings.xml 真源)。
//! 资源批: nav_item 24dp tab 图标(NavigationTabIcon, SleepyNavHost.kt:1034/1038,
//! MainActivity.kt:238-241 Outlined)与 combined_rail_item 22dp 双图标
//! (:1099/:1110)已接真源; 图标 tint 沿用各消费点原色决议。
//! 部件级动效(NavIconParts.kt pageFlip/hop/gear/jelly 拆分件 + driver)依赖
//! 在飞动画面, 本批只落静态 fallback 图标, motion 归动画批记档。
//! 玻璃 Dock 光学 callback 由 glass_host 帧规划承载; TintOnly 纯 CPU
//! 色块走 plan::DockFallbackPaint 常量, 不复制导航决策。

use egui::{Align2, Color32, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};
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

/// 官方/玻璃贴底栏首帧高(SleepyNavHost.kt:918-922 80dp + 系统导航栏 insets;
/// 桌面无系统导航栏, insets=0)。
pub const ATTACHED_BAR_FALLBACK_DP: f32 = 80.0;

/// tab 标签(strings.xml tab_schedule/tab_today/tab_manage/tab_mine)。
pub fn tab_label(tab: Tab) -> &'static str {
    match tab {
        Tab::Schedule => "课表",
        Tab::Today => "今日",
        Tab::Manage => "管理",
        Tab::Mine => "我的",
    }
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
    if !matches!(nav_form, NavForm::GlassDock | NavForm::GlassAttachedNavigationBar)
        || !glass_pipeline_available(tier)
    {
        return None;
    }
    Some((
        CaptureRequest { id: 1, role: CaptureRole::Backdrop },
        PaneRequest { id: 1, depth: 0.0, source: 1, target: DrawTarget::Screen },
    ))
}

/// 当前 Dock 实测上报: overlay 形态写整框高, 其余写 0(回落已锁公式)。
pub fn report_dock_measurement(seam: &mut DockOverlaySeam, nav_form: NavForm, rect: Rect) {
    let value = if measures_overlay(nav_form) { rect.height() } else { 0.0 };
    seam.report_measured_overlay(value);
}

/// 导航绘制样式: 主题决议 + 管线档位(玻璃形态可用性)。
#[derive(Debug, Clone, Copy)]
pub struct NavStyle {
    pub scheme: WakeUpColorScheme,
    pub tier: Option<PipelineTier>,
}

impl NavStyle {
    pub fn from_theme(theme: &ThemeResolution, tier: Option<PipelineTier>) -> Self {
        Self { scheme: theme.scheme, tier }
    }
}

/// tab 图标真源 MainActivity.kt:238-241(Outlined.CalendarMonth/Today/
/// Settings/Person; AutoMirrored 归并无涉)。桌面 LTR 直用原形。
pub fn tab_icon(tab: Tab) -> &'static crate::render::icons::Icon {
    use crate::render::icons as ic;
    match tab {
        Tab::Schedule => &ic::CALENDAR_MONTH_OUTLINED,
        Tab::Today => &ic::TODAY_OUTLINED,
        Tab::Manage => &ic::SETTINGS_OUTLINED,
        Tab::Mine => &ic::PERSON_OUTLINED,
    }
}

fn nav_item(ui: &mut Ui, tab: Tab, selected: bool, update_dot: bool, style: &NavStyle) -> bool {
    let width = ui.available_width().min(96.0).max(56.0);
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
        ui.painter().rect_filled(pill, 16.0, style.scheme.secondary_container);
    }
    // NavigationTabIcon(:1030-1046): 24dp 图标居中于指示胶囊, label 在下。
    let icon_rect = Rect::from_center_size(
        Pos2::new(rect.center().x, rect.center().y - 8.0),
        Vec2::new(24.0, 24.0),
    );
    crate::render::icons::paint_icon(ui.painter(), tab_icon(tab), icon_rect, color);
    let mut format = text_format(TypeToken::LabelMedium);
    format.color = color;
    ui.painter().text(
        Pos2::new(rect.center().x, rect.center().y + 16.0),
        Align2::CENTER_CENTER,
        tab_label(tab),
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
    let surface = style.scheme.surface_container;
    match form {
        NavForm::GlassDock | NavForm::GlassAttachedNavigationBar => {
            if glass_pipeline_available(style.tier) {
                // Full/BlurVibrancy: 光学 pane 由 glass_host callback 绘制,
                // 本层不铺底色(callback 采样背景)。
            } else {
                // 管线失败降级同分支经典形态(nav.rs:52-60 已锁), 由
                // decide_nav_form 保证走不到这里; 保险铺承载色不黑屏。
                let radius = if form == NavForm::GlassDock { 31.0 } else { 0.0 };
                ui.painter().rect_filled(rect, radius, surface);
            }
        }
        NavForm::PillNavigationBar => {
            // PillNavigationBar dock=true: 水平 16 + bottomFloat 12 内缩胶囊
            // (GlasmioChromeBridge.kt:206-208 同型)。
            ui.painter().rect_filled(
                rect.shrink2(Vec2::new(16.0, 0.0)).translate(Vec2::new(0.0, -DOCK_BOTTOM_FLOAT)),
                DOCK_CAPSULE_HEIGHT / 2.0,
                surface,
            );
        }
        NavForm::NavigationBar | NavForm::Rail => {
            ui.painter().rect_filled(rect, 0.0, surface);
        }
    }
    let mut clicked = None;
    let tabs = ordered_tabs(today_first);
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            let n = tabs.len() as f32;
            for tab in tabs {
                let w = rect.width() / n;
                ui.allocate_ui_with_layout(
                    Vec2::new(w, rect.height()),
                    egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
                    |ui| {
                        if nav_item(ui, tab, selected == tab, update_notice_visible && tab == Tab::Mine, style) {
                            clicked = Some(tab);
                        }
                    },
                );
            }
        });
    });
    clicked
}

/// P2-6: 合成跑道胶囊(CombinedRailItem, SleepyNavHost.kt:1055-1121)。
/// 外 padding(h8,v4); 内胶囊 width56 RoundedCornerShape(percent=50)
/// bg selected?primaryContainer:Transparent padding(vertical4);
/// 上下 Box28 各塞 Icon22(:1099 scheduleIcon / :1110 tabIcon), 中线
/// HorizontalDivider padding(h10) thickness0.5 onSurfaceVariant@hairline; 无 label。
/// 资源批: 22dp 真图标(上半 Tab.Schedule.icon, 下半从 tab 图标, MainActivity.kt:238-241)。
fn combined_rail_item(ui: &mut Ui, tab: Tab, selected: bool, update_dot: bool, style: &NavStyle) -> bool {
    // 外形 72×72.5 = 8+56+8 / 4+64.5+4; 胶囊高 4+28+0.5+28+4=64.5。
    let (outer, response) = ui.allocate_exact_size(Vec2::new(72.0, 72.5), Sense::click());
    let capsule = outer.shrink2(Vec2::new(8.0, 4.0));
    let scheme = &style.scheme;
    let container = if selected { scheme.primary_container } else { Color32::TRANSPARENT };
    let icon_color = if selected { scheme.on_primary_container } else { scheme.on_surface_variant };
    let painter = ui.painter();
    // percent=50 圆角 = 短边一半(竖胶囊短边为宽 56 → 28)。
    painter.rect_filled(capsule, capsule.width() / 2.0, container);
    let top_box_center = Pos2::new(capsule.center().x, capsule.top() + 4.0 + 14.0);
    let bottom_box = Rect::from_center_size(
        Pos2::new(capsule.center().x, capsule.bottom() - 4.0 - 14.0),
        Vec2::new(28.0, 28.0),
    );
    for (center, icon) in [
        (top_box_center, tab_icon(Tab::Schedule)),
        (bottom_box.center(), tab_icon(tab)),
    ] {
        let slot = Rect::from_center_size(center, Vec2::new(22.0, 22.0));
        crate::render::icons::paint_icon(painter, icon, slot, icon_color);
    }
    let mid_y = capsule.center().y;
    painter.line_segment(
        [
            Pos2::new(capsule.left() + 10.0, mid_y),
            Pos2::new(capsule.right() - 10.0, mid_y),
        ],
        Stroke::new(
            0.5,
            crate::render::theme::with_alpha(scheme.on_surface_variant, crate::theme::mode::alpha::HAIRLINE),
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

/// 双栏 Rail(:642/:1019): Today/Manage/Mine 恒序; 派生当前 tab 落合成
/// 跑道胶囊(选中), 其余普通项。点击回传 tab, 宿主 select。
pub fn show_rail(
    ui: &mut Ui,
    rect: Rect,
    current: Tab,
    update_notice_visible: bool,
    style: &NavStyle,
) -> Option<Tab> {
    ui.painter().rect_filled(rect, 0.0, style.scheme.surface);
    let mut clicked = None;
    let items = rail_items(current);
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
        ui.vertical_centered(|ui| {
            ui.add_space(24.0);
            for item in items {
                let tab = item.tab();
                let hit = match item {
                    RailItem::Combined { selected, .. } => {
                        combined_rail_item(ui, tab, selected, item.show_update_dot(update_notice_visible), style)
                    }
                    RailItem::Plain { selected, .. } => {
                        nav_item(ui, tab, selected, item.show_update_dot(update_notice_visible), style)
                    }
                };
                if hit {
                    clicked = Some(tab);
                }
                ui.add_space(12.0);
            }
        });
    });
    clicked
}

/// TintOnly 玻璃 Dock 纯 CPU 背板(plan.rs DockFallbackPaint 常量直通,
/// NavigationBar:561-571)。Full/BlurVibrancy 不调本函数。
pub fn paint_tint_only_dock(painter: &egui::Painter, rect: Rect, dark: bool) {
    let paint = crate::glass_host::plan::DockFallbackPaint;
    let scheme = if dark { crate::theme::palette::dark_scheme() } else { crate::theme::palette::light_scheme() };
    let tint = scheme.surface_container;
    let alpha = paint.tint_alpha(dark);
    let fill = Color32::from_rgba_unmultiplied(
        tint.r(), tint.g(), tint.b(), (alpha * 255.0).round() as u8,
    );
    let b = paint.border_color(dark);
    let to_u8 = |c: f32| (c.clamp(0.0, 1.0) * 255.0).round() as u8;
    let border = Color32::from_rgba_unmultiplied(to_u8(b[0]), to_u8(b[1]), to_u8(b[2]), to_u8(b[3]));
    painter.rect_filled(rect, sleepy_glass::physics::dock::BAR_HEIGHT / 2.0, fill);
    painter.rect_stroke(
        rect,
        sleepy_glass::physics::dock::BAR_HEIGHT / 2.0,
        Stroke::new(paint.border_width_px(1.0), border),
        StrokeKind::Middle,
    );
}
