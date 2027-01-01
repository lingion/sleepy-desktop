//! 星期只在展示时解析；同一模型和 egui 上下文经历中文、英文、中文切换。

use egui::{Context, RawInput, Rect, Shape};
use sleepy_app::render::strings::{current_ui_locale, set_ui_locale};
use sleepy_app::screens::today::model::{
    current_day_name, current_day_names, current_short_day_name,
};
use sleepy_app::theme::{fonts::install_fonts, palette::light_scheme};
use sleepy_core::model::Course;
use sleepy_core::prefs::store::UiStyle;

struct RestoreLocale(String);
impl Drop for RestoreLocale {
    fn drop(&mut self) {
        set_ui_locale(&self.0);
    }
}

fn assert_painted_roundtrip(
    zh: &[&str],
    en: &[&str],
    keys: &[&str],
    mut paint: impl FnMut(&mut egui::Ui),
) {
    fn collect(shape: &Shape, texts: &mut Vec<String>) {
        match shape {
            Shape::Text(text) => texts.push(text.galley.job.text.clone()),
            Shape::Vec(shapes) => shapes.iter().for_each(|shape| collect(shape, texts)),
            _ => {}
        }
    }
    // UI_LOCALE 是线程局部；守卫还保证 panic 时恢复本线程原值。
    let _restore = RestoreLocale(current_ui_locale());
    let ctx = Context::default();
    install_fonts(&ctx);
    ctx.all_styles_mut(|style| style.animation_time = 0.0);
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1000.0, 2400.0),
        )),
        ..Default::default()
    };
    let mut original = None;
    for locale in ["zh-CN", "en", "zh-CN"] {
        set_ui_locale(locale);
        let mut warm = ctx.run_ui(input.clone(), |ui| paint(ui));
        warm.textures_delta.clear();
        let mut output = ctx.run_ui(input.clone(), |ui| paint(ui));
        output.textures_delta.clear();
        let mut texts = Vec::new();
        for clipped in &output.shapes {
            collect(&clipped.shape, &mut texts);
        }
        let joined = texts.concat();
        for &expected in if locale == "en" { en } else { zh } {
            assert!(joined.contains(expected), "missing {expected}: {texts:?}");
        }
        for &key in keys {
            assert!(!joined.contains(key), "resource key {key}: {texts:?}");
        }
        if locale != "en" {
            if let Some(first) = &original {
                assert_eq!(&texts, first);
            } else {
                original = Some(texts);
            }
        }
    }
}

#[test]
fn array_and_short_weekdays_follow_current_language() {
    let zh = ["周一", "周二", "周三", "周四", "周五", "周六", "周日"];
    let en = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
    assert_painted_roundtrip(&zh, &en, &["day_names", "day_short_"], |ui| {
        let names = current_day_names();
        for day in 1..=7 {
            assert_eq!(current_day_name(day), names[(day - 1) as usize]);
            ui.label(current_day_name(day));
            ui.label(current_short_day_name(day));
        }
        for invalid in [i32::MIN, 0, 8, i32::MAX] {
            assert_eq!(current_day_name(invalid), "");
            assert_eq!(current_short_day_name(invalid), current_short_day_name(1));
        }
    });
}

#[test]
fn management_arrangements_paint_android_short_weekdays() {
    use sleepy_app::render::manage::{arrangement_label, show_course_list};
    use sleepy_app::screens::manage::courses::CourseGroup;
    let row = Course {
        day: 3,
        start_node: 1,
        step: 2,
        start_week: 1,
        end_week: 16,
        ..Default::default()
    };
    let groups = [CourseGroup {
        name: "User course".into(),
        rows: vec![row.clone()],
    }];
    assert_painted_roundtrip(
        &["三 · 1-2节 (1-16周)"],
        &["W · 1-2 (Week 1-16)"],
        &["day_short_", "course_week_range", "course_period_range"],
        |ui| {
            show_course_list(ui, &light_scheme(), UiStyle::Classic, &groups);
            let mut invalid = row.clone();
            invalid.day = 0;
            assert!(arrangement_label(&invalid).starts_with(&current_short_day_name(1)));
        },
    );
    assert_eq!(groups[0].rows[0], row, "界面语言不改课程数据");
}
