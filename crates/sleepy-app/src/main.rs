//! Sleepy desktop entry. Batch ui-shell-1 lands the adaptive shell
//! (phone/tablet decision per docs/DESIGN.md invariants); this is the
//! P0 build-path spike: eframe 0.38 + wgpu 30 window on macOS.
//!
//! task app-font (P0-2): NotoSansSC fonts are installed in the creation
//! closure (cc.egui_ctx); the spike renders M3-tokenized Chinese samples
//! for the visual-verification batch. No new window behavior.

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
        let size = ui.available_size();
        let tablet = size.x >= 600.0 && size.x >= size.y;
        ui.label(if tablet { "tablet split" } else { "phone" });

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
