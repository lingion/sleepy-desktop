//! 固定文案必须随界面语言上屏；不改课程名称等用户数据。

use egui::{Context, RawInput, Rect, Shape};
use sleepy_app::render::settings::show_appearance_sections;
use sleepy_app::render::sheets::show_course_detail_sheet;
use sleepy_app::render::strings::{current_ui_locale, resolve_string, set_ui_locale};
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
            egui::vec2(900.0, 2400.0),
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

fn assert_no_chinese(texts: &[String], user_values: &[&str]) {
    for text in texts {
        let mut ui_text = text.clone();
        for value in user_values {
            ui_text = ui_text.replace(value, "");
        }
        assert!(
            !ui_text
                .chars()
                .any(|ch| matches!(ch, '\u{3400}'..='\u{9fff}' | '\u{f900}'..='\u{faff}')),
            "English UI contains Chinese: {text:?}"
        );
    }
}

fn assert_locale_roundtrip(
    user_values: &[&str],
    chinese: &[&str],
    mut paint: impl FnMut(&mut egui::Ui),
) {
    let mut original = None;
    for locale in ["zh-CN", "en", "zh-CN"] {
        with_locale(locale, || {
            let texts = painted_text(&mut paint);
            assert!(!texts.is_empty());
            if locale == "en" {
                assert_no_chinese(&texts, user_values);
            } else {
                for expected in chinese {
                    assert!(
                        texts.iter().any(|text| text == expected),
                        "missing {expected}: {texts:?}"
                    );
                }
                if let Some(original) = &original {
                    assert_eq!(&texts, original);
                } else {
                    original = Some(texts);
                }
            }
        });
    }
}

#[test]
fn mine_page_keeps_resource_keys_until_paint() {
    use sleepy_app::render::settings::show_mine_page;
    use sleepy_app::screens::mine::model::{build_mine_view_model, MineInput};
    let view = build_mine_view_model(&MineInput {
        liquid_glass: true,
        start_view: "full".into(),
        language: "en".into(),
        reminder_enabled: true,
        update_notice_visible: true,
        ..MineInput::default()
    });
    for style in [
        SettingsStyle::resolve(false, false),
        SettingsStyle::resolve(true, false),
        SettingsStyle::resolve(true, true),
    ] {
        assert_locale_roundtrip(
            &[],
            &[
                "我的",
                "管理你的课表与设置",
                "液态玻璃",
                "周视图",
                "已开启",
                "有新版本",
            ],
            |ui| {
                let _ = show_mine_page(ui, &light_scheme(), style, &view);
            },
        );
    }
}

#[test]
fn backup_page_errors_and_remote_metadata_follow_locale() {
    use sleepy_app::render::settings::show_backup_page;
    use sleepy_app::screens::mine::backup_form::*;
    assert_locale_roundtrip(
        &[],
        &[
            "服务器：https://example.test",
            "服务器返回错误（HTTP 503）。",
            "修改时间：未知 · 大小：1.0 KB",
            "导入完成：2 张课表、3 门课程",
        ],
        |ui| {
            let _ = show_backup_page(
                ui,
                &light_scheme(),
                SettingsStyle::resolve(false, false),
                false,
                false,
            );
            for kind in [
                WebDavFailureKind::InvalidConfiguration,
                WebDavFailureKind::HttpsRequired,
                WebDavFailureKind::Authentication,
                WebDavFailureKind::Forbidden,
                WebDavFailureKind::HttpStatus,
                WebDavFailureKind::FileTooLarge,
                WebDavFailureKind::InvalidResponse,
                WebDavFailureKind::Network,
            ] {
                ui.label(webdav_error_message(kind, Some(503)));
            }
            for settings in [
                None,
                Some(SavedWebDavSettings {
                    server_url: "https://example.test".into(),
                    directory: "Sleepy".into(),
                    username: "user".into(),
                    password: String::new(),
                    has_stored_password: false,
                    password_needs_reentry: false,
                }),
            ] {
                for row in webdav_card_rows(settings.as_ref(), false) {
                    if let WebDavCardRow::Title { subtitle } = row {
                        ui.label(subtitle);
                    }
                }
            }
            ui.label(import_done_toast(2, 3));
            ui.label(upload_confirm_target("https://example.test", "Sleepy"));
            for row in remote_dialog_view(
                &[RemoteBackup {
                    file_name: "backup.sleepybackup".into(),
                    last_modified: String::new(),
                    size_bytes: 1024,
                }],
                false,
            )
            .rows
            {
                ui.label(row.detail);
            }
        },
    );
}

#[test]
fn table_creation_and_delete_messages_follow_android_locale() {
    use chrono::NaiveDate;
    use sleepy_app::screens::manage::tables::{new_table_draft, table_delete_message};
    use sleepy_core::model::TimeTable;
    assert_locale_roundtrip(
        &[],
        &[
            "默认1",
            "默认2",
            "确定要删除课表「Term A」吗？此操作不可撤销。",
            "确定要删除课表「Term A」吗？共 2 门课程将一并删除，此操作不可撤销。",
        ],
        |ui| {
            let date = NaiveDate::from_ymd_opt(2027, 1, 1).unwrap();
            let first = new_table_draft(&[], date);
            ui.label(&first.name);
            let existing = TimeTable {
                name: first.name,
                ..TimeTable::default()
            };
            ui.label(new_table_draft(&[existing], date).name);
            let table = TimeTable {
                name: "Term A".into(),
                ..TimeTable::default()
            };
            ui.label(table_delete_message(&table, 0));
            ui.label(table_delete_message(&table, 2));
        },
    );
    // 名称只在创建时取资源；已经保存的名称属于用户数据。
    with_locale("en", || {
        let draft = new_table_draft(&[], NaiveDate::from_ymd_opt(2027, 1, 1).unwrap());
        with_locale("zh-CN", || {
            assert_eq!(draft.name, "Default 1");
        });
    });
}

#[test]
fn period_page_preview_delete_and_initial_name_follow_locale() {
    use sleepy_app::render::manage::{show_period_preview, show_period_tables};
    use sleepy_app::screens::manage::periods::*;
    use sleepy_core::model::{PeriodTable, TimeTable};
    use sleepy_core::time_table::{
        build_time_json_from_rows, preview_period_table_change, TimeSlotRow,
    };
    let periods = [PeriodTable {
        id: 9,
        name: "Bell A".into(),
        ..PeriodTable::default()
    }];
    let tables = [TimeTable {
        period_table_id: Some(9),
        ..TimeTable::default()
    }];
    let old = build_time_json_from_rows(&[TimeSlotRow {
        node: 1,
        start: "08:00".into(),
        end: "08:45".into(),
        edge_class: None,
    }]);
    let new = build_time_json_from_rows(&[TimeSlotRow {
        node: 1,
        start: "07:00".into(),
        end: "07:45".into(),
        edge_class: None,
    }]);
    let courses = (1..=10)
        .map(|id| Course {
            id,
            start_node: 1,
            step: 1,
            course_name: format!("Course {id}"),
            ..Course::default()
        })
        .collect::<Vec<_>>();
    let preview = preview_period_table_change(&old, &new, &courses);
    assert_locale_roundtrip(
        &[],
        &[
            "已绑定 1 张课表",
            "新建作息表",
            "将影响 1 张课表：10 门课时间变化，0 门不变",
            "…和其他 2 门课",
            "确定要删除作息表「Bell A」吗？",
        ],
        |ui| {
            let _ = show_period_tables(ui, &light_scheme(), UiStyle::Classic, &periods, &tables);
            ui.label(new_period_editor_draft().name);
            let display = period_preview_display(1, &preview);
            show_period_preview(ui, &light_scheme(), &display);
            let delete = period_delete_dialog(&periods[0], &tables, false).unwrap();
            ui.label(delete.body);
            ui.label(delete.bound_hint.unwrap());
        },
    );
}

#[test]
fn today_page_header_and_course_formats_follow_locale() {
    use chrono::NaiveDate;
    use sleepy_app::render::pages::{show_today_page, TodayContainer};
    use sleepy_app::screens::today::model::*;
    use sleepy_core::model::TimeTable;
    let date = NaiveDate::from_ymd_opt(2026, 9, 7).unwrap();
    let input = TodayInput {
        today: date,
        current_table: Some(TimeTable {
            start_date: "2026-09-07".into(),
            max_week: 16,
            ..TimeTable::default()
        }),
        courses: vec![Course {
            course_name: "Physics".into(),
            day: 1,
            start_node: 1,
            step: 2,
            start_week: 1,
            end_week: 16,
            ..Course::default()
        }],
        ..TodayInput::default()
    };
    let model = build_today_view_model(&input);
    assert_eq!(model.courses.len(), 1);
    assert_locale_roundtrip(
        &[],
        &["今天", "9月7日", "周一", "第 1 周", "1 节课程", "1-2节"],
        |ui| {
            let _ = show_today_page(
                ui,
                &light_scheme(),
                &model,
                date.and_hms_opt(0, 0, 0).unwrap(),
                false,
                TodayContainer::FullPage { nav_extra: 0.0 },
                |_| 0xff778899,
            );
            ui.label(section_action(1));
            ui.label(period_conflict_banner("08:00"));
        },
    );
    with_locale("en", || {
        let mut nearest = model.clone();
        nearest.showing_nearest_busy_day = true;
        let header = today_header(&nearest);
        assert_no_chinese(
            &[
                header.title,
                header.date_text,
                header.day_name,
                header.week_chip,
                header.count_chip,
            ],
            &[],
        );
    });
}

#[test]
fn display_models_resolve_at_paint_after_switching_locale() {
    use sleepy_app::screens::mine::settings::display::{
        display_content_sliders, grid_rows, holiday_rows, DisplayRowKind, DisplaySection,
        CONFLICT_STYLE_OPTIONS,
    };
    // 这些配置模拟进页时保留的状态，语言切换过程中不重建。
    let rows = [grid_rows(true), holiday_rows(true)].concat();
    let sliders = ["stack", "fold", "rail"]
        .into_iter()
        .flat_map(|style| display_content_sliders(DisplaySection::All, style))
        .collect::<Vec<_>>();
    let original_labels = [
        "叠层偏移",
        "折角揭示",
        "侧边竖轨",
        "网格视图缩放",
        "周视图缩放",
        "卡片圆角",
        "叠层偏移量",
        "折角幅度",
        "右缘让宽",
        "教室",
        "教师",
        "无",
        "灰色",
        "灰色加删除线",
    ];
    let mut original_frame = None;
    for locale in ["zh-CN", "en", "zh-CN"] {
        with_locale(locale, || {
            let texts = painted_text(|ui| {
                for (_, label_key) in CONFLICT_STYLE_OPTIONS {
                    ui.label(resolve_string(label_key));
                }
                for slider in &sliders {
                    ui.label(resolve_string(slider.label));
                }
                for row in &rows {
                    ui.label(resolve_string(row.key));
                    if let DisplayRowKind::Segmented { options } = &row.kind {
                        // 宿主 paint_display_row 同样在绘制分段时解析键。
                        for (_, label_key) in options {
                            let _ = ui.selectable_label(false, resolve_string(label_key));
                        }
                    }
                }
            });
            if locale == "en" {
                assert_no_chinese(&texts, &[]);
                assert!(texts
                    .iter()
                    .any(|text| text == &resolve_string("settings_grid_sub_teacher")));
            } else {
                for label in original_labels {
                    assert!(
                        texts.iter().any(|text| text == label),
                        "missing {label}: {texts:?}"
                    );
                }
                if let Some(original) = &original_frame {
                    assert_eq!(&texts, original);
                } else {
                    original_frame = Some(texts);
                }
            }
        });
    }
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
fn appearance_remaining_options_resolve_when_repainting() {
    use sleepy_app::screens::mine::settings::appearance::{
        course_color_options, dock_theme_options,
    };
    let docks = dock_theme_options();
    let colors = course_color_options();
    let mut original = None;
    for locale in ["zh-CN", "en", "zh-CN"] {
        with_locale(locale, || {
            let texts = painted_text(|ui| {
                show_appearance_sections(
                    ui,
                    &light_scheme(),
                    SettingsStyle::resolve(false, false),
                    |ui, key| {
                        if key == "appearance_section_dock_theme" {
                            for dock in &docks {
                                ui.label(resolve_string(dock.label));
                                if let Some(badge) = dock.badge {
                                    ui.label(resolve_string(badge));
                                }
                            }
                        }
                        if key == "appearance_section_course_color" {
                            for (_, label_key) in &colors {
                                ui.label(resolve_string(label_key));
                            }
                        }
                    },
                );
            });
            if locale == "en" {
                assert_no_chinese(&texts, &[]);
            } else {
                for label in [
                    "液态玻璃",
                    "实验",
                    "统一底色",
                    "不跟随主题",
                    "跟随主题",
                    "自定义",
                ] {
                    assert!(texts.iter().any(|text| text == label), "{texts:?}");
                }
                if let Some(original) = &original {
                    assert_eq!(&texts, original);
                } else {
                    original = Some(texts);
                }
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
            let sheet = course_detail(
                &course,
                Some(sleepy_app::screens::today::detail::detail_time_string(
                    &course,
                )),
                &[],
                None,
                false,
            );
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
            if locale == "en" {
                assert_no_chinese(&texts, &["张老师", "A101", "带书"]);
            }
            let expected_week = if locale == "en" {
                "1-2 (Week 1-16)"
            } else {
                "1-2节 (1-16周)"
            };
            let expected_nodes = if locale == "en" {
                "Period 1-2"
            } else {
                "第1-2节"
            };
            for expected in [expected_week, expected_nodes] {
                assert!(texts.iter().any(|text| text == expected), "{texts:?}");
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

#[test]
fn daily_agenda_labels_and_fallback_rows_follow_locale() {
    use sleepy_app::desktop::agenda::{DailyAgendaItem, DailyScheduleEntry};
    use sleepy_app::screens::today::model::*;
    let item = DailyAgendaItem {
        sources: vec![DailyScheduleEntry {
            table: sleepy_core::model::TimeTable {
                name: " ".into(),
                ..Default::default()
            },
            course: Course {
                course_name: "用户课程".into(),
                ..Default::default()
            },
            start_time: None,
        }],
        end_time: None,
    };
    assert_locale_roundtrip(
        &["用户课程"],
        &[
            "每日议程",
            "暂时无法加载议程，请重试",
            "重试",
            "加载中…",
            "当天没有需要提醒的课程",
            "时间待定",
            "未命名课表",
            "未知教室",
            "1 次课程 · 1 张课表",
        ],
        |ui| {
            for key in [
                AGENDA_TITLE,
                AGENDA_LOAD_ERROR,
                AGENDA_RETRY,
                AGENDA_LOADING,
                AGENDA_EMPTY,
            ] {
                ui.label(resolve_string(key));
            }
            ui.label(agenda_count_text(1, 1));
            let row = agenda_item_row(&item);
            for value in [
                row.time_text,
                row.course_name,
                row.room_text,
                row.source_text,
            ] {
                ui.label(value);
            }
        },
    );
}

#[test]
fn reminder_options_retained_across_language_switch() {
    use sleepy_app::render::settings::{show_reminder_page, BeforeClassState};
    use sleepy_app::screens::mine::settings::reminder::*;
    let modes = mode_options();
    let fields = FLUID_FIELD_OPTIONS;
    let mut gates = ReminderGatesSnapshot {
        master_enabled: true,
        before_class_enabled: true,
        fluid_enabled: true,
        daily_enabled: false,
        date_rules_enabled: false,
        class_dnd_enabled: false,
    };
    let mut before =
        BeforeClassState::new(10, "room".into(), "reminder_before_class_preview".into());
    let mut choices = DateRuleChoices {
        public_holiday: true,
        transfer_holiday: true,
        makeup_workday: true,
        ordinary_weekend: true,
    };
    let mut daily = DailyReminderChoices {
        today_enabled: false,
        tomorrow_enabled: false,
        today_time: "07:00".into(),
        tomorrow_time: "22:00".into(),
    };
    let reliability = desktop_reliability_snapshot();
    assert_locale_roundtrip(
        &[],
        &[
            "横幅",
            "流体云",
            "课程名称",
            "上课时间",
            "上课地点",
            "倒计时",
        ],
        |ui| {
            let _ = show_reminder_page(
                ui,
                &light_scheme(),
                SettingsStyle::resolve(false, false),
                &mut gates,
                false,
                &mut choices,
                &mut before,
                &mut daily,
                "reminder_daily_today_preview",
                "reminder_tomorrow_preview",
                &reliability,
            );
            for (_, key) in modes.iter().chain(fields.iter()) {
                ui.label(resolve_string(key));
            }
            ui.label(resolve_string(fluid_primary_label("unknown")));
        },
    );
}

#[test]
fn holiday_transfer_dropdown_and_orphans_use_localized_weekdays() {
    use chrono::NaiveDate;
    use sleepy_app::screens::mine::settings::holiday::{build_orphan_rows, dropdown_candidates};
    let monday = NaiveDate::from_ymd_opt(2026, 9, 7).unwrap();
    let transfer = sleepy_core::prefs::holiday::HolidayTransferEntry {
        source_date: monday,
        target_date: monday,
        segment_id: String::new(),
    };
    assert_locale_roundtrip(
        &[],
        &["9/7 (周一)", "无", "其他日期…", "9/7 → 9/7 (周一)"],
        |ui| {
            for option in dropdown_candidates(&[monday]) {
                ui.label(option.label);
            }
            for row in build_orphan_rows(std::slice::from_ref(&transfer)) {
                ui.label(row.text);
            }
        },
    );
}

#[test]
fn two_day_widget_titles_repaint_in_current_language() {
    use sleepy_app::render::widgets_paint::{show_two_day_widget, two_day_column_title};
    use sleepy_app::widgets::forms::{WidgetFamily, WidgetScrollPolicy};
    use sleepy_app::widgets::models::{DayData, TwoDayData};
    let today = chrono::NaiveDate::from_ymd_opt(2026, 9, 7).unwrap();
    let tomorrow = today.succ_opt().unwrap();
    let data = TwoDayData::new(
        vec![
            DayData::new(today, 1, vec![], String::new()),
            DayData::new(tomorrow, 2, vec![], String::new()),
        ],
        true,
    );
    let prefs = sleepy_core::prefs::store::JsonFilePrefs::in_memory();
    assert_locale_roundtrip(&[], &["今天", "明天", "周三"], |ui| {
        ui.allocate_ui(egui::vec2(500.0, 200.0), |ui| {
            show_two_day_widget(
                ui,
                &light_scheme(),
                &prefs,
                &data,
                WidgetFamily::TwoDay,
                200.0,
                None,
                today,
                24.0,
                WidgetScrollPolicy::Fixed,
                false,
                &|text| text.len() as f32 * 7.0,
                &|_| 0xff7c4dff,
            );
        });
        ui.label(two_day_column_title(tomorrow.succ_opt().unwrap(), 3, today));
    });
}

#[test]
fn retained_theme_presets_resolve_names_when_painted() {
    let presets = sleepy_app::theme::palette::all();
    assert_locale_roundtrip(
        &[],
        &["淡紫", "春绿", "海蓝", "蜜桃粉", "石板灰"],
        |ui| {
            for preset in &presets {
                ui.label(resolve_string(preset.name));
            }
        },
    );
}

#[test]
fn custom_theme_initial_name_uses_creation_locale_and_saved_name_is_data() {
    use sleepy_app::theme::custom::{default_draft, save_draft};
    assert_locale_roundtrip(&[], &["主题 3"], |ui| {
        ui.label(default_draft(3, 0).name);
    });
    let mut saved = None;
    with_locale("en", || {
        saved = Some(save_draft(&default_draft(3, 0), &|| "id".into()));
    });
    with_locale("zh-CN", || {
        assert_eq!(saved.as_ref().unwrap().name, "Theme 3");
    });
}

fn notification_samples(locale: &str) -> Vec<sleepy_app::desktop::notify::DesktopNotification> {
    use sleepy_app::desktop::agenda::{DailyAgenda, DailyAgendaItem, DailyScheduleEntry};
    use sleepy_app::desktop::notify::before_class_notification;
    use sleepy_app::desktop::reminder::AlarmExtras;
    use sleepy_app::desktop::reminder_runtime::dispatch::{decide_content, DispatchTrigger};
    use sleepy_core::model::TimeTable;
    use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs};
    let date = chrono::NaiveDate::from_ymd_opt(2026, 9, 7).unwrap();
    let table = TimeTable {
        id: 1,
        name: " ".into(),
        reminder_enabled: true,
        ..Default::default()
    };
    let mut prefs = AppPrefs::new(JsonFilePrefs::in_memory());
    prefs.set_language(locale);
    prefs.set_reminder_enabled(true);
    prefs.set_before_class_enabled(true);
    prefs.set_before_class_mode("banner");
    prefs.set_daily_reminder_enabled(true);
    prefs.set_today_reminder_enabled(true);
    prefs.set_tomorrow_reminder_enabled(true);
    let extras = AlarmExtras {
        course_name: "用户课程".into(),
        room: String::new(),
        teacher: String::new(),
        start_time: String::new(),
        end_time: String::new(),
        start_node: 1,
        notify_epoch: 0,
        class_epoch: 0,
        table_id: 1,
        reminder_date: "2026-09-07".into(),
    };
    let mut result =
        vec![
            before_class_notification(&prefs, &extras, Some(&table), Some(1), true, None, date)
                .unwrap(),
        ];
    for count in [0, 9] {
        for offset in [0, 1, 3] {
            let agenda = DailyAgenda {
                date: date + chrono::Duration::days(offset),
                items: (0..count)
                    .map(|_| DailyAgendaItem {
                        sources: vec![DailyScheduleEntry {
                            table: table.clone(),
                            course: Course {
                                course_name: "用户课程".into(),
                                ..Default::default()
                            },
                            start_time: None,
                        }],
                        end_time: None,
                    })
                    .collect(),
                source_tables: vec![
                    table.clone(),
                    TimeTable {
                        id: 2,
                        name: String::new(),
                        ..Default::default()
                    },
                ],
            };
            result.push(
                decide_content(
                    &prefs,
                    &DispatchTrigger::Daily {
                        is_tomorrow: offset == 1,
                        agenda: &agenda,
                        enabled_table_count: 2,
                        active_table_count: 1,
                        notification_date: date,
                    },
                )
                .unwrap(),
            );
        }
    }
    result
}

#[test]
fn notification_payloads_and_painted_text_follow_selected_language() {
    assert_locale_roundtrip(
        &["用户课程"],
        &[
            "时间待定 开始 · 未知教室",
            "今天没有课",
            "明天没有课",
            "2026-09-10 没有课",
            "好好休息，享受一天！",
            "今天有 9 次课",
            "明天有 9 次课",
            "2026-09-10 · 9 次课",
        ],
        |ui| {
            for notification in notification_samples(&current_ui_locale()) {
                ui.label(notification.title);
                ui.label(notification.body);
                ui.label(notification.expanded);
            }
        },
    );
}

#[test]
fn notification_worker_uses_preferences_instead_of_its_default_locale() {
    std::thread::spawn(|| {
        set_ui_locale("zh-CN");
        for notification in notification_samples("en") {
            assert_no_chinese(
                &[notification.title, notification.body, notification.expanded],
                &["用户课程"],
            );
        }
    })
    .join()
    .unwrap();
}
