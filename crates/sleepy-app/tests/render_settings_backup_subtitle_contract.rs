//! 备份页本地动作行副标题契约: 安卓 BackupScreen.kt 的创建与恢复两行各带副标题
//! (settings_migration_export_sub / settings_migration_import_sub), 副标题位于标题之下;
//! 纯 CPU 无头 egui Context 单帧。

use egui::epaint::ClippedShape;
use egui::{pos2, vec2, Context, RawInput, Rect, Shape};
use sleepy_app::render::settings::show_backup_page;
use sleepy_app::render::strings::resolve_string;
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::theme::fonts::install_fonts;
use sleepy_app::theme::palette::light_scheme;

const CLASSIC: SettingsStyle = SettingsStyle::resolve(false, false);

const ROWS: [(&str, &str); 2] = [
    ("backup_local_create", "settings_migration_export_sub"),
    ("backup_local_restore", "settings_migration_import_sub"),
];

fn render_page() -> Vec<ClippedShape> {
    let scheme = light_scheme();
    let pane = Rect::from_min_size(pos2(0.0, 0.0), vec2(412.0, 900.0));
    let ctx = Context::default();
    install_fonts(&ctx);
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(1280.0, 1600.0))),
        ..Default::default()
    };
    let mut output = ctx.run_ui(input, |ui| {
        ui.scope_builder(egui::UiBuilder::new().max_rect(pane), |ui| {
            ui.set_clip_rect(pane);
            let _ = show_backup_page(ui, &scheme, CLASSIC, false, false);
        });
    });
    output.textures_delta.clear();
    output.shapes
}

fn text_rect(shapes: &[ClippedShape], text: &str) -> Option<Rect> {
    shapes.iter().find_map(|c| match &c.shape {
        Shape::Text(t) if t.galley.job.text == text => {
            Some(t.galley.rect.translate(t.pos.to_vec2()))
        }
        _ => None,
    })
}

#[test]
fn backup_subtitle_strings_resolve_verbatim() {
    assert_eq!(
        resolve_string("settings_migration_export_sub"),
        "生成 .sleepybackup 备份文件"
    );
    assert_eq!(
        resolve_string("settings_migration_import_sub"),
        "选择 .sleepybackup 文件恢复"
    );
}

#[test]
fn backup_local_rows_carry_their_subtitle_below_the_title() {
    let shapes = render_page();
    let mut misses = Vec::new();
    for (title_key, sub_key) in ROWS {
        let title = text_rect(&shapes, &resolve_string(title_key));
        let sub = text_rect(&shapes, &resolve_string(sub_key));
        match (title, sub) {
            (Some(t), Some(s)) => {
                if s.min.y < t.max.y - 0.5 {
                    misses.push(format!(
                        "{title_key}: 副标题应在标题之下, 标题 {t:?}, 副标题 {s:?}"
                    ));
                }
            }
            (None, _) => misses.push(format!("{title_key}: 缺标题")),
            (_, None) => misses.push(format!("{title_key}: 缺副标题 {sub_key}")),
        }
    }
    assert!(misses.is_empty(), "{misses:#?}");
}
