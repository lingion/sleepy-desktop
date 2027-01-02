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
        let short = if current_ui_locale() == "en" {
            ["M", "T", "W", "T", "F", "S", "S"]
        } else {
            ["一", "二", "三", "四", "五", "六", "日"]
        };
        for day in 1..=7 {
            assert_eq!(current_day_name(day), names[(day - 1) as usize]);
            assert_eq!(current_short_day_name(day), short[(day - 1) as usize]);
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

fn edit_fixture() -> (
    sleepy_app::host::repo::Repo<
        sleepy_core::prefs::store::JsonFilePrefs,
        impl Fn() -> i64 + Clone,
    >,
    sleepy_core::model::TimeTable,
    Course,
) {
    use sleepy_app::host::repo::Repo;
    use sleepy_core::migration::database::{CourseDao, SqliteDaos};
    use sleepy_core::model::TimeTable;
    use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs};
    let mut repo = Repo::new(
        sleepy_core::db::open_memory().unwrap(),
        AppPrefs::new(JsonFilePrefs::in_memory()),
        || 1_760_000_000_000,
    );
    let table = TimeTable {
        id: 1,
        start_date: "2026-09-07".into(),
        max_week: 1,
        ..Default::default()
    };
    assert_eq!(repo.insert_table(table.clone()).unwrap(), 1);
    let stored = Course {
        id: 1,
        table_id: 1,
        group_id: "stored".into(),
        course_name: "Stored".into(),
        day: 3,
        start_node: 1,
        step: 2,
        start_week: 1,
        end_week: 1,
        ..Default::default()
    };
    CourseDao::insert_keep_id(&mut SqliteDaos::new(repo.connection()), stored.clone());
    (repo, table, stored)
}

#[test]
fn course_editor_summary_and_conflict_dialog_use_array_weekdays() {
    use sleepy_app::render::edit_paint::show_save_dialog;
    use sleepy_app::screens::edit::course_editor::{CourseEditor, InitialCourseSlot};
    let (mut repo, table, stored) = edit_fixture();
    let mut editor = CourseEditor::new(
        None,
        Some(InitialCourseSlot {
            table_id: 1,
            week: 1,
            day: 3,
            node: 1,
            step: 2,
        }),
        None,
        12,
    );
    editor.course_name = "Draft".into();
    assert_painted_roundtrip(
        &["2026-09-09 · 周三 · 第1-2节", "周三"],
        &["2026-09-09 · Wed · Period 1-2", "Wed"],
        &["day_names", "course_node_format", "conflict_detail_"],
        |ui| {
            ui.label(editor.schedule_summary(&table));
            // 每种语言重新发起审批，检查真正交给对话框的冲突消息。
            let mut pending = CourseEditor::new(None, editor.initial_slot, None, 12);
            pending.course_name = editor.course_name.clone();
            pending.perform_save(
                &mut repo,
                Some(1),
                Some(&table),
                "draft",
                None,
                chrono::NaiveDate::from_ymd_opt(2026, 9, 9).unwrap(),
            );
            let question = pending
                .dialogs
                .question
                .as_ref()
                .expect("conflict approval");
            assert!(question.message.contains(&current_day_name(3)));
            let _ = show_save_dialog(ui, &light_scheme(), question);
            assert_eq!(
                repo.get_courses(1),
                vec![stored.clone()],
                "审批前不改数据库"
            );
        },
    );
}

#[test]
fn occurrence_editor_conflict_dialog_uses_array_weekdays() {
    use sleepy_app::render::edit_paint::show_save_dialog;
    use sleepy_app::screens::edit::{
        course_occurrence::resolve, occurrence_editor::OccurrenceEditor,
    };
    use sleepy_core::migration::database::{CourseDao, SqliteDaos};
    let (mut repo, table, stored) = edit_fixture();
    CourseDao::insert_keep_id(
        &mut SqliteDaos::new(repo.connection()),
        Course {
            id: 2,
            group_id: "blocker".into(),
            course_name: "Blocker".into(),
            ..stored.clone()
        },
    );
    let before = repo.get_courses(1);
    let date = chrono::NaiveDate::from_ymd_opt(2026, 9, 9).unwrap();
    let occurrence = resolve(&stored, date, &[]).unwrap();
    assert_painted_roundtrip(
        &["周三"],
        &["Wed"],
        &["day_names", "conflict_detail_"],
        |ui| {
            let mut editor = OccurrenceEditor::new(occurrence.clone(), table.clone(), true);
            editor.save(&mut repo, false);
            let question = editor.dialogs.question.as_ref().expect("conflict approval");
            assert!(question.message.contains(&current_day_name(3)));
            let _ = show_save_dialog(ui, &light_scheme(), question);
            assert_eq!(repo.get_courses(1), before, "审批前不改数据库");
        },
    );
}

#[test]
fn today_compact_grid_and_wide_grid_paint_current_weekdays() {
    use sleepy_app::render::wide_shell::WideShellEnv;
    use sleepy_app::render::widgets_paint::{
        show_today_widget, show_week_grid_compact_widget, show_week_grid_wide_widget,
    };
    use sleepy_app::widgets::forms::{WidgetFamily, WidgetScrollPolicy};
    use sleepy_app::widgets::geometry::{WeekGridWideMode, WeekGridWideSettings};
    use sleepy_app::widgets::models::{DayData, WeekData, WidgetData};
    use sleepy_core::prefs::store::JsonFilePrefs;
    use sleepy_core::time_table::DEFAULT_TIME_JSON;
    let date = chrono::NaiveDate::from_ymd_opt(2026, 9, 9).unwrap();
    let row = Course {
        course_name: "User course".into(),
        day: 3,
        start_node: 1,
        step: 2,
        start_week: 1,
        end_week: 1,
        ..Default::default()
    };
    let today = WidgetData::new(date, vec![row.clone()], DEFAULT_TIME_JSON.into(), true);
    let mut week = WeekData::new(
        vec![DayData::new(date, 3, vec![row], DEFAULT_TIME_JSON.into())],
        true,
    );
    week.visible_days = vec![3];
    let prefs = JsonFilePrefs::in_memory();
    for scene in 0..3 {
        assert_painted_roundtrip(&["周三"], &["Wed"], &["day_names", "day_short_"], |ui| {
            match scene {
                0 => {
                    let _ = show_today_widget(
                        ui,
                        &light_scheme(),
                        &prefs,
                        &today,
                        WidgetFamily::Today,
                        250.0,
                        Some(480),
                        true,
                        false,
                        true,
                        WidgetScrollPolicy::Fixed,
                        false,
                        &|text| text.chars().count() as f32 * 10.0,
                        &|_| 0xFF6750A4,
                    );
                }
                1 => show_week_grid_compact_widget(
                    ui,
                    &week,
                    date,
                    700.0,
                    500.0,
                    1.0,
                    1.0,
                    2,
                    false,
                    false,
                    false,
                    "grey",
                    &Default::default(),
                    0,
                    &light_scheme(),
                    &prefs,
                    |_| 0xFF6750A4,
                ),
                _ => show_week_grid_wide_widget(
                    ui,
                    &week,
                    date.and_hms_opt(8, 0, 0).unwrap(),
                    WeekGridWideSettings {
                        mode: WeekGridWideMode::Horizontal,
                        ..Default::default()
                    },
                    1.0,
                    false,
                    &WideShellEnv {
                        density: 1.0,
                        vertical: false,
                        label_left: true,
                        has_table: true,
                        bg: 0xFFFFFFFF,
                        on_surface: 0xFF000000,
                        on_surface_variant: 0xFF333333,
                        separator: 0xFFCCCCCC,
                        show_separators: false,
                        holiday_style: "grey",
                        colorless: false,
                    },
                    "",
                    |_| 0xFF6750A4,
                ),
            }
        });
    }
}

#[test]
fn holiday_mapping_card_repaints_source_and_target_weekdays() {
    use sleepy_app::render::strings::resolve_string;
    use sleepy_app::screens::mine::settings::{
        holiday::{ExpansionState, TransferCard, TransferCardRow},
        holiday_transfer_card::paint_transfer_card,
        layout::SettingsStyle,
    };
    let source = chrono::NaiveDate::from_ymd_opt(2026, 9, 9).unwrap();
    let target = chrono::NaiveDate::from_ymd_opt(2026, 9, 12).unwrap();
    let card = TransferCard {
        title: "User holiday".into(),
        subtitle: "9/9".into(),
        rows: vec![TransferCardRow {
            date: source,
            target_date: Some(target),
        }],
    };
    for glass in [false, true] {
        let mut expansion = ExpansionState::default();
        expansion.toggle("transfer");
        assert_painted_roundtrip(
            &["9/9 (周三)", "9/12 (周六)"],
            &["9/9 (Wed)", "9/12 (Sat)"],
            &[
                "day_names",
                "holiday_makeup_unset",
                "holiday_transfer_pick_other",
            ],
            |ui| {
                paint_transfer_card(
                    ui,
                    &light_scheme(),
                    SettingsStyle::resolve(glass, glass),
                    &resolve_string,
                    &mut expansion,
                    "transfer",
                    &card,
                    &[target],
                    |_, _| panic!("语言切换不写调休映射"),
                )
            },
        );
    }
    assert_eq!(card.rows[0].date, source);
    assert_eq!(card.rows[0].target_date, Some(target));
}

#[test]
fn segmented_labels_and_badges_resolve_before_measurement_and_paint() {
    use sleepy_app::render::segmented::{show_segmented_at, SegmentOption};
    use sleepy_app::screens::mine::settings::appearance::dock_theme_options;
    // 第二批留下的模型在切语言前创建；标签与 badge 都直接传资源键。
    let options: Vec<_> = dock_theme_options()
        .into_iter()
        .map(|option| match option.badge {
            Some(badge) => SegmentOption::with_badge(option.key, option.label, badge),
            None => SegmentOption::new(option.key, option.label),
        })
        .collect();
    for glass in [false, true] {
        assert_painted_roundtrip(
            &[
                "Material Design",
                "液态玻璃",
                "实验",
                "User_label",
                "User_badge",
            ],
            &[
                "Material Design",
                "Liquid Glass",
                "Experimental",
                "User_label",
                "User_badge",
            ],
            &["dock_theme_"],
            |ui| {
                let _ = show_segmented_at(
                    ui,
                    &light_scheme(),
                    glass,
                    "dock",
                    &options,
                    &"classic",
                    900.0,
                    None,
                    None,
                );
                let literal = [SegmentOption::with_badge(0, "User_label", "User_badge")];
                let _ = show_segmented_at(
                    ui,
                    &light_scheme(),
                    glass,
                    "literal",
                    &literal,
                    &0,
                    900.0,
                    None,
                    None,
                );
            },
        );
    }
    assert_eq!(options[1].label, "dock_theme_liquid_glass");
    assert_eq!(options[1].badge.as_deref(), Some("dock_theme_experimental"));
}
