//! B00 路由接缝预埋: `paint_split` 原样搬迁到本文件, 行为零变化。
use crate::route_seam::schedule_page::refresh_schedule_detail_if_stale;
use crate::{course_neutral_argb, ShellApp, RAIL_WIDTH_DP};
use sleepy_app::render::nav::{
    cover_pane_corners, report_dock_measurement, show_bottom_nav, show_rail, NavStyle,
    ATTACHED_BAR_FALLBACK_DP,
};
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::shell::layout::{
    split_geometry, split_panes, CARD_CORNER_RADIUS, DOCK_BOTTOM_FLOAT, DOCK_CAPSULE_HEIGHT,
    GUTTER_WIDTH, HALF_SPACING, OUTER_PADDING_HORIZONTAL, OUTER_PADDING_VERTICAL,
};
use sleepy_app::shell::nav::NavForm;
use sleepy_app::shell::tabs::Tab;
use sleepy_app::theme::palette::WakeUpColorScheme;
use sleepy_core::prefs::store::UiStyle;

/// 底栏总高 (含悬浮 bottomFloat / 贴底 80dp)。
fn nav_bar_height(nav_form: NavForm) -> f32 {
    match nav_form {
        NavForm::Rail => 0.0,
        NavForm::NavigationBar | NavForm::GlassAttachedNavigationBar => ATTACHED_BAR_FALLBACK_DP,
        NavForm::GlassDock => sleepy_glass::physics::dock::BAR_HEIGHT + DOCK_BOTTOM_FLOAT,
        NavForm::PillNavigationBar => DOCK_CAPSULE_HEIGHT + DOCK_BOTTOM_FLOAT,
    }
}

/// 双栏 (基线 :663-825): Rail + 外层 padding 16/12 + 两半等分 + 沟槽 12。
/// 左半课表永久固定, 右半按派生 tab 映射今日/管理/我的。
pub(crate) fn paint_split(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    nav_style: &NavStyle,
    settings_style: SettingsStyle,
    ui_style: UiStyle,
    dark: bool,
) {
    let full = ui.max_rect();
    let rail_rect = egui::Rect::from_min_size(full.min, egui::vec2(RAIL_WIDTH_DP, full.height()));
    if let Some(tab) = show_rail(
        ui,
        rail_rect,
        app.host.session().selected(),
        // D6: Rail 我的项更新红点真值。
        app.update_notice.visible(),
        nav_style,
    ) {
        app.host.session_mut().select(tab);
    }
    // 基线 :777 content Row width = 窗口宽 - Rail 宽; locked split_geometry
    // 原样复用, 入参换成剩余宽 (决策层 is_split 仍按窗口尺寸判)。
    let content_area =
        egui::Rect::from_min_max(egui::pos2(full.min.x + RAIL_WIDTH_DP, full.min.y), full.max);
    let geometry = split_geometry(content_area.width(), content_area.height());
    let panes = split_panes(app.host.session().selected());
    let origin = egui::pos2(
        content_area.min.x + OUTER_PADDING_HORIZONTAL,
        content_area.min.y + OUTER_PADDING_VERTICAL,
    );
    let left = egui::Rect::from_min_size(
        origin,
        egui::vec2(geometry.half_width, geometry.content_height),
    );
    let gutter = egui::Rect::from_min_size(
        egui::pos2(left.max.x + HALF_SPACING, origin.y),
        egui::vec2(GUTTER_WIDTH, geometry.content_height),
    );
    let right = egui::Rect::from_min_size(
        egui::pos2(gutter.max.x + HALF_SPACING, origin.y),
        egui::vec2(geometry.half_width, geometry.content_height),
    );
    ui.painter()
        .rect_filled(left, CARD_CORNER_RADIUS, scheme.surface_container_low);
    ui.painter().rect_filled(gutter, 0.0, scheme.background);
    ui.painter()
        .rect_filled(right, CARD_CORNER_RADIUS, scheme.surface_container_low);

    let neutral = course_neutral_argb(scheme);
    app.paint_pane(
        ui,
        left,
        panes.left,
        scheme,
        settings_style,
        ui_style,
        dark,
        neutral,
        true,
    );
    app.paint_pane(
        ui,
        right,
        panes.right,
        scheme,
        settings_style,
        ui_style,
        dark,
        neutral,
        true,
    );
    cover_pane_corners(ui.painter(), left, scheme.background);
    cover_pane_corners(ui.painter(), right, scheme.background);
    refresh_schedule_detail_if_stale(app);
    app.paint_detail_sheet(ui, scheme, ui_style, dark);
}

//  B00 路由接缝预埋: `paint_single` 原样搬迁到本文件, 行为零变化。
/// 单栏 (基线 :825-1000): 内容区预留底栏高度, 底栏按 NavForm 绘制并回写实测。
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_single(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    nav_style: &NavStyle,
    settings_style: SettingsStyle,
    ui_style: UiStyle,
    dark: bool,
    nav_form: NavForm,
    inset: f32,
) {
    let full = ui.max_rect();
    let bar_height = nav_bar_height(nav_form);
    // 内容区预留量 = 决策注入的 dock_bottom_inset (实测>0 用实测,
    // 首帧 76 估算, 不变量 8); 底栏绘制体高仍按形态常量。
    let reserved = inset.max(bar_height);
    let content_height = (full.height() - reserved).max(0.0);
    let content = egui::Rect::from_min_size(full.min, egui::vec2(full.width(), content_height));
    let neutral = course_neutral_argb(scheme);
    app.paint_pane(
        ui,
        content,
        app.host.session().selected(),
        scheme,
        settings_style,
        ui_style,
        dark,
        neutral,
        false,
    );
    // 底栏: 悬浮形态胶囊高 + 12dp bottomFloat; 贴底形态 80dp 回落栏体。
    let bar_rect = egui::Rect::from_min_size(
        egui::pos2(full.min.x, full.min.y + content_height),
        egui::vec2(full.width(), bar_height),
    );
    if let Some(tab) = show_bottom_nav(
        ui,
        bar_rect,
        nav_form,
        app.host.session().selected(),
        app.host.session().today_first(),
        // D6: 底栏我的项更新红点真值。
        app.update_notice.visible(),
        nav_style,
    ) {
        app.host.session_mut().select(tab);
        app.subpages.clear();
    }
    report_dock_measurement(&mut app.dock_seam, nav_form, bar_rect);
    refresh_schedule_detail_if_stale(app);
    app.paint_detail_sheet(ui, scheme, ui_style, dark);
}

//  B00 路由接缝预埋: `paint_pane` 原样搬迁到本文件, 行为零变化。
/// 单个 tab 绘制面 (双栏 pane / 单栏内容区共用)。
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_pane(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    rect: egui::Rect,
    tab: Tab,
    scheme: &WakeUpColorScheme,
    settings_style: SettingsStyle,
    ui_style: UiStyle,
    dark: bool,
    neutral: u32,
    compact: bool,
) {
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
        ui.set_clip_rect(rect);
        // Stable pane slots keep the left schedule still when the right tab changes.
        let slot = ui
            .scope_id()
            .with(("tab-content", compact, compact && tab == Tab::Schedule));
        sleepy_app::render::subpage_shell::show_tab_content(
            ui,
            slot,
            egui::Id::unique(tab),
            scheme.background,
            |ui| match tab {
                Tab::Schedule => app.paint_schedule(ui, scheme, dark, neutral),
                Tab::Today => {
                    // D7: 单栏 = TodayScreen 整页容器(四边 16/间距 16), 双栏 = CompactTodayPane。
                    let container = if compact {
                        sleepy_app::render::pages::TodayContainer::Compact
                    } else {
                        // 底部导航余量: 布局层 paint_single 已按 dock_bottom_inset
                        // 预留内容区高度(基线满屏滚动尾部留白的等效折算), 注入 0 不双重扣。
                        sleepy_app::render::pages::TodayContainer::FullPage { nav_extra: 0.0 }
                    };
                    app.paint_today(ui, scheme, dark, neutral, container)
                }
                Tab::Manage => app.paint_manage(ui, scheme, ui_style),
                Tab::Mine => app.paint_mine(ui, scheme, settings_style, ui_style),
            },
        );
    });
}
