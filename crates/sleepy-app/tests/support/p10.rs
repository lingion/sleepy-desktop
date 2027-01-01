/// These headless tests inspect shapes and responses without a texture renderer.
/// egui 0.38 requires explicit disposal of the unsubmitted texture deltas.
pub fn run_ui(
    ctx: &egui::Context,
    input: egui::RawInput,
    body: impl FnMut(&mut egui::Ui),
) -> egui::FullOutput {
    let mut output = ctx.run_ui(input, body);
    output.textures_delta.clear();
    output
}
