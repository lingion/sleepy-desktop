//! Sleepy desktop entry. Batch ui-shell-1 lands the adaptive shell
//! (phone/tablet decision per docs/DESIGN.md invariants); this is the
//! P0 build-path spike: eframe 0.38 + wgpu 30 window on macOS.
//!
//! task app-font (P0-2): NotoSansSC fonts are installed in the creation
//! closure (cc.egui_ctx); the spike renders M3-tokenized Chinese samples
//! for the visual-verification batch. No new window behavior.

use sleepy_app::shell::layout::{
    dock_bottom_inset, effective_right_tab, is_split, split_geometry, CARD_CORNER_RADIUS,
    GUTTER_WIDTH, HALF_SPACING, OUTER_PADDING_HORIZONTAL, OUTER_PADDING_VERTICAL,
};
use sleepy_app::shell::tabs::Tab;
use sleepy_app::theme::fonts::install_fonts;
use sleepy_app::theme::type_scale::{text_format, TypeToken};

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
            Ok(Box::new(SpikeApp))
        }),
    )
}

struct SpikeApp;

impl eframe::App for SpikeApp {
    // eframe 0.38 契约: App::ui(&mut egui::Ui, &mut Frame)(epi.rs:197),
    // 旧 update(&Context) 签名已废;宿主已提供中央面板 Ui。
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        ui.heading("Sleepy Desktop");
        ui.label(format!(
            "parity baseline: {}",
            sleepy_core::ANDROID_BASELINE
        ));
        // shell-1 最小占位接线: 真实判定函数逐帧重判 (无缓存滞后),
        // 双栏画两半占位框+派生文本, 单栏画占位框+Dock 遮挡余量文本。
        let size = ui.available_size();
        let split = is_split(size.x, size.y);
        let current_tab = Tab::Schedule; // spike 固定课表 tab, 会话态接线归 screens 批
        if split {
            let g = split_geometry(size.x, size.y);
            ui.label(format!(
                "tablet split {}x{} half={}dp",
                size.x, size.y, g.half_width
            ));
            ui.horizontal(|ui| {
                let rounding = egui::CornerRadius::same(CARD_CORNER_RADIUS as u8);
                let (left, _) = ui.allocate_exact_size(
                    egui::vec2(g.half_width, g.content_height),
                    egui::Sense::hover(),
                );
                ui.painter().rect_stroke(
                    left,
                    rounding,
                    egui::Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color),
                    egui::StrokeKind::Inside,
                );
                ui.painter().text(
                    left.center(),
                    egui::Align2::CENTER_CENTER,
                    "课表 (左半恒固定)",
                    egui::FontId::proportional(14.0),
                    ui.visuals().text_color(),
                );
                ui.add_space(2.0 * HALF_SPACING + GUTTER_WIDTH);
                let (right, _) = ui.allocate_exact_size(
                    egui::vec2(g.half_width, g.content_height),
                    egui::Sense::hover(),
                );
                ui.painter().rect_stroke(
                    right,
                    rounding,
                    egui::Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color),
                    egui::StrokeKind::Inside,
                );
                ui.painter().text(
                    right.center(),
                    egui::Align2::CENTER_CENTER,
                    format!("右半: {:?}", effective_right_tab(current_tab)),
                    egui::FontId::proportional(14.0),
                    ui.visuals().text_color(),
                );
            });
            ui.label(format!(
                "padding {OUTER_PADDING_HORIZONTAL}/{OUTER_PADDING_VERTICAL} \
                 间距 {HALF_SPACING} 沟槽 {GUTTER_WIDTH}"
            ));
        } else {
            ui.label("phone single column");
            ui.label(format!(
                "Dock 遮挡余量 (首帧估算): {}dp",
                dock_bottom_inset(0.0)
            ));
        }

        // M3 字阶样例: headlineSmall 标题 + bodyMedium 中文/竖排标点行,
        // 供目视批次截图对字(本机禁跑 GUI,目视归 CI)。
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
