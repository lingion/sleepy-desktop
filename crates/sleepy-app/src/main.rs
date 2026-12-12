//! Sleepy desktop entry. Batch ui-shell-1 lands the adaptive shell
//! (phone/tablet decision per docs/DESIGN.md invariants); this is the
//! P0 build-path spike: eframe 0.38 + wgpu 30 window on macOS.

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
        Box::new(|_cc| Ok(Box::new(SpikeApp))),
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
    }
}