//! Sleepy desktop entry。shell-3 交付 6: spike 占位框退役,
//! 换真实 shell 布局调用 (host::wiring 纯决策 + egui 渲染接线)。
//! 判定输入 = 窗口逻辑尺寸 (ctx.viewport_rect), 不是面板 available_size。
//! 渲染正确性归 CI 金像轨 (desktop-2 矩阵); 本机验证 = cargo check
//! (禁跑 GUI/GPU, 固件缺陷)。字阶中文样例保留供目视批次对字。

use sleepy_app::host::boot_clock::{BootClock, SystemBootClock};
use sleepy_app::host::dock_inset::DockOverlaySeam;
use sleepy_app::host::prefs_bridge::HostPrefsSnapshot;
use sleepy_app::host::session::ShellHostState;
use sleepy_app::host::window::window_logical_size;
use sleepy_app::host::wiring::{decide_shell_frame, handle_esc, EscOutcome, ShellFrameDecision};
use sleepy_app::shell::layout::{
    split_panes, CARD_CORNER_RADIUS, GUTTER_WIDTH, HALF_SPACING, OUTER_PADDING_HORIZONTAL,
    OUTER_PADDING_VERTICAL,
};
use sleepy_app::shell::tabs::Tab;
use sleepy_app::theme::fonts::install_fonts;
use sleepy_app::theme::type_scale::{text_format, TypeToken};
use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs};

/// prefs 落盘路径由 app 层注入 (core 不定路径)。TODO(桌面平台壳批):
/// 换 app 数据目录统一配方; 当前工作目录 sleepy_prefs.json。
const PREFS_FILE: &str = "sleepy_prefs.json";

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([420.0, 800.0])
            .with_title("Sleepy"),
        ..Default::default()
    };
    eframe::run_native(
        "Sleepy",
        options,
        Box::new(|cc| {
            install_fonts(&cc.egui_ctx);
            // 启动快照: typed getter 崩溃语义单点; 打开失败回纯内存默认 (不崩启动)。
            let store = JsonFilePrefs::open(PREFS_FILE).unwrap_or_else(|_| JsonFilePrefs::in_memory());
            let prefs = AppPrefs::new(store);
            Ok(Box::new(ShellApp::new(prefs)))
        }),
    )
}

struct ShellApp {
    host: ShellHostState,
    snapshot: HostPrefsSnapshot,
    dock_seam: DockOverlaySeam,
    clock: SystemBootClock,
    /// 玻璃管线可用性接缝: glass_host 管线初始化接线归渲染批,
    /// 初始化前按不可用降级 (nav.rs 管线失败不黑屏语义)。
    glass_available: bool,
}

impl ShellApp {
    fn new(prefs: AppPrefs<JsonFilePrefs>) -> Self {
        let snapshot = HostPrefsSnapshot::read(&prefs);
        let host = ShellHostState::new(&snapshot.start_view);
        Self {
            host,
            snapshot,
            dock_seam: DockOverlaySeam::new(),
            clock: SystemBootClock,
            glass_available: false,
        }
    }
}

impl eframe::App for ShellApp {
    // eframe 0.38 契约: App::ui(&mut egui::Ui, &mut Frame)(epi.rs:197)。
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // Esc = 一次 back (对位安卓返回; 鼠标侧键接线归输入批)。
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            match handle_esc(&mut self.host, self.clock.now_ms()) {
                EscOutcome::Exit => ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close),
                EscOutcome::PoppedSubpage | EscOutcome::ReturnedHome(_) | EscOutcome::PressAgainToExit => {}
            }
        }

        // 判定输入 = 窗口逻辑矩形 (交付 3), 逐帧重判无缓存。
        let size = window_logical_size(ui.ctx().viewport_rect());
        let decision = decide_shell_frame(
            size.width,
            size.height,
            self.host.session(),
            self.snapshot.nav_dock,
            self.snapshot.ui_style,
            self.glass_available,
            self.dock_seam.measured_overlay(),
        );
        match decision {
            ShellFrameDecision::Subpage => {
                // 子页真实屏幕归 screens 批; 壳层只保证全屏覆盖语义。
                ui.label("子页 (screens 批接线)");
            }
            ShellFrameDecision::Main { split, geometry, nav_form, dock_bottom_inset } => {
                if let Some(g) = geometry.filter(|_| split) {
                    render_split(ui, g, self.host.session().selected());
                } else {
                    render_single(ui, nav_form, dock_bottom_inset, self.host.session().selected());
                }
            }
        }

        // M3 字阶样例: 供目视批次截图对字 (本机禁跑 GUI, 目视归 CI)。
        let mut title = text_format(TypeToken::HeadlineSmall);
        title.color = ui.visuals().text_color();
        ui.label(egui::text::LayoutJob::single_section("课表".to_owned(), title));
        let mut body = text_format(TypeToken::BodyMedium);
        body.color = ui.visuals().text_color();
        ui.label(egui::text::LayoutJob::single_section(
            "今日课程︙高等数学，线性代数︰教室 A101。".to_owned(),
            body,
        ));
    }
}

/// 双栏渲染接线: 外层 padding 16/12 + 两半等分 + 沟槽 12 + spacedBy 16。
/// 真实左右半屏幕内容归 screens 批, 此处按已锁几何画占位卡框。
fn render_split(ui: &mut egui::Ui, g: sleepy_app::shell::layout::SplitGeometry, current: Tab) {
    let panes = split_panes(current);
    let rounding = egui::CornerRadius::same(CARD_CORNER_RADIUS as u8);
    let stroke = egui::Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color);
    ui.add_space(OUTER_PADDING_VERTICAL);
    ui.horizontal(|ui| {
        ui.add_space(OUTER_PADDING_HORIZONTAL);
        for (i, tab) in [panes.left, panes.right].into_iter().enumerate() {
            if i == 1 {
                ui.add_space(HALF_SPACING + GUTTER_WIDTH + HALF_SPACING);
            }
            let (rect, _) = ui.allocate_exact_size(
                egui::vec2(g.half_width, g.content_height),
                egui::Sense::hover(),
            );
            ui.painter().rect_stroke(rect, rounding, stroke, egui::StrokeKind::Inside);
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                format!("{tab:?}"),
                egui::FontId::proportional(14.0),
                ui.visuals().text_color(),
            );
        }
    });
    ui.add_space(OUTER_PADDING_VERTICAL);
}

/// 单栏渲染接线: 内容区预留 Dock 遮挡余量 (实测>0 用实测, 否则 76 估算)。
fn render_single(ui: &mut egui::Ui, nav_form: sleepy_app::shell::nav::NavForm, inset: f32, current: Tab) {
    let content_height = (ui.available_size().y - inset).max(0.0);
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_size().x, content_height),
        egui::Sense::hover(),
    );
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        format!("{current:?} ({nav_form:?})"),
        egui::FontId::proportional(14.0),
        ui.visuals().text_color(),
    );
    ui.add_space(inset);
}
