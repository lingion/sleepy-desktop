//! 固定文案必须随界面语言上屏；不改课程名称等用户数据。

use egui::{Context, RawInput, Rect, Shape};
use sleepy_app::render::settings::show_appearance_sections;
use sleepy_app::render::sheets::show_course_detail_sheet;
use sleepy_app::render::strings::{current_ui_locale, set_ui_locale};
use sleepy_app::screens::mine::settings::appearance::theme_mode_options;
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::screens::today::detail::course_detail;
use sleepy_app::theme::fonts::install_fonts;
use sleepy_app::theme::palette::light_scheme;
use sleepy_core::model::Course;
use sleepy_core::prefs::store::UiStyle;

struct RestoreLocale(String);

impl Drop for RestoreLocale {
    fn drop(&mut self) {
        set_ui_locale(&self.0);
    }
}

fn with_locale(locale: &str, run: impl FnOnce()) {
    // UI_LOCALE 已是线程局部；守卫还保证断言失败时恢复当前测试线程的原值。
    let _restore = RestoreLocale(current_ui_locale());
    set_ui_locale(locale);
    run();
}

fn painted_text(mut paint: impl FnMut(&mut egui::Ui)) -> Vec<String> {
    fn collect(shape: &Shape, texts: &mut Vec<String>) {
        match shape {
            Shape::Text(text) => texts.push(text.galley.job.text.clone()),
            Shape::Vec(shapes) => shapes.iter().for_each(|shape| collect(shape, texts)),
            _ => {}
        }
    }
    let ctx = Context::default();
    install_fonts(&ctx);
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(900.0, 900.0),
        )),
        ..Default::default()
    };
    let mut warm = ctx.run_ui(input.clone(), |ui| paint(ui));
    warm.textures_delta.clear();
    let mut output = ctx.run_ui(input, |ui| paint(ui));
    output.textures_delta.clear();
    let mut texts = Vec::new();
    for clipped in &output.shapes {
        collect(&clipped.shape, &mut texts);
    }
    texts
}

#[test]
fn appearance_theme_modes_paint_english_and_original_chinese() {
    let cases = [
        ("深浅色跟随系统", "Auto (light/dark)"),
        ("浅色", "Light"),
        ("深色", "Dark"),
    ];
    for locale in ["zh-CN", "en", "zh-CN"] {
        with_locale(locale, || {
            let scheme = light_scheme();
            let texts = painted_text(|ui| {
                show_appearance_sections(
                    ui,
                    &scheme,
                    SettingsStyle::resolve(false, false),
                    |ui, key| {
                        if key == "appearance_section_theme" {
                            for (mode, label) in theme_mode_options() {
                                let _ = ui.selectable_label(mode == "system", label);
                            }
                        }
                    },
                );
            });
            for (zh, en) in cases {
                let (expected, other) = if locale == "en" { (en, zh) } else { (zh, en) };
                assert!(
                    texts.iter().any(|text| text == expected),
                    "{locale}: {texts:?}"
                );
                assert!(
                    !texts.iter().any(|text| text == other),
                    "{locale}: {texts:?}"
                );
            }
        });
    }
}

#[test]
fn course_detail_fields_paint_english_and_original_chinese() {
    let cases = [
        ("课程详情", "Course Details"),
        ("课程", "Course"),
        ("老师", "Teacher"),
        ("地点", "Room"),
        ("时间", "Time"),
        ("备注", "Note"),
    ];
    let course = Course {
        teacher: "张老师".into(),
        room: "A101".into(),
        note: "带书".into(),
        start_node: 1,
        step: 2,
        start_week: 1,
        end_week: 16,
        ..Course::default()
    };
    for locale in ["zh-CN", "en", "zh-CN"] {
        with_locale(locale, || {
            let sheet = course_detail(&course, None, &[], None, false);
            let scheme = light_scheme();
            let texts = painted_text(|ui| {
                let _ = show_course_detail_sheet(ui, &scheme, UiStyle::Classic, false, &sheet);
            });
            for (zh, en) in cases {
                let (expected, other) = if locale == "en" { (en, zh) } else { (zh, en) };
                assert!(
                    texts.iter().any(|text| text == expected),
                    "{locale}: {texts:?}"
                );
                assert!(
                    !texts.iter().any(|text| text == other),
                    "{locale}: {texts:?}"
                );
            }
            for user_value in ["张老师", "A101", "带书"] {
                assert!(
                    texts.iter().any(|text| text == user_value),
                    "{locale}: {texts:?}"
                );
            }
        });
    }
}
