//! Period-header preferences write through the existing schedule environment bridge.
use crate::{ShellApp, Subpage};
use sleepy_app::host::prefs_bridge::schedule_page_env;
use sleepy_app::render::settings::header::{self, HeaderAction};
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::theme::palette::WakeUpColorScheme;

pub(crate) type PageState = header::HeaderState;

pub(crate) fn open(app: &mut ShellApp) {
    app.header_settings = Some(PageState::new(app.repo.prefs().get_period_header_hanging()));
    app.push_subpage(Subpage::HeaderSettings);
}

pub(crate) fn back(app: &mut ShellApp) {
    app.header_settings = None;
    app.close_subpage();
}

pub(crate) fn paint(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
) {
    if sleepy_app::render::subpage_shell::show_subpage_header_material(
        ui,
        scheme,
        style,
        "appearance_period_header",
        app.glass_tier,
    )
    .clicked()
    {
        back(app);
        return;
    }
    let env = schedule_page_env(
        app.repo.prefs(),
        ui.ctx().pixels_per_point(),
        ui.ctx().zoom_factor(),
    );
    let state = app
        .header_settings
        .get_or_insert_with(|| PageState::new(env.header_hanging));
    let actions = egui::ScrollArea::vertical()
        .id_salt("period-header-settings")
        .show(ui, |ui| {
            egui::Frame::new()
                .inner_margin(16)
                .show(ui, |ui| {
                    header::show_content(ui, scheme, style, &env, state)
                })
                .inner
        })
        .inner;
    if !actions.is_empty() {
        ui.ctx().request_repaint();
    }
    for action in actions {
        let prefs = app.repo.prefs_mut();
        match action {
            HeaderAction::Style(value) => prefs.set_period_header_style(value),
            HeaderAction::Layout(value) => prefs.set_period_header_layout(value),
            HeaderAction::ShowX(value) => prefs.set_period_header_show_x(value),
            HeaderAction::HideTime(value) => prefs.set_period_header_hide_time(value),
            HeaderAction::Hanging(value) => prefs.set_period_header_hanging(value),
            HeaderAction::Alignment(value) => prefs.set_period_header_time_alignment(value),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::route_seam::custom_theme_editor::tests::Harness;
    use sleepy_app::render::segmented::segment_response_id;
    use sleepy_app::render::settings::header::HEADER_STYLES;
    use sleepy_app::render::strings::{
        current_ui_locale, resolve_string, resolve_string_locale, set_ui_locale,
    };
    use sleepy_app::screens::mine::model::MineRoute;
    use sleepy_app::screens::schedule::header::header_label_text;
    use sleepy_app::screens::schedule::topbar::ViewMode;
    use sleepy_app::theme::fonts::install_fonts;
    use sleepy_app::theme::palette::light_scheme;
    use sleepy_core::model::TimeTable;
    use sleepy_core::prefs::store::JsonFilePrefs;

    fn grid_output(h: &mut Harness) -> egui::FullOutput {
        let ctx = egui::Context::default();
        install_fonts(&ctx);
        let scheme = light_scheme();
        h.app.schedule_view_mode = ViewMode::Cards;
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(900.0, 1600.0),
                )),
                ..Default::default()
            },
            |ui| {
                h.app
                    .paint_schedule(ui, &scheme, false, crate::course_neutral_argb(&scheme));
            },
        );
        output.textures_delta.clear();
        output
    }

    fn has(output: &egui::FullOutput, text: &str) -> bool {
        output.shapes.iter().any(
            |shape| matches!(&shape.shape, egui::Shape::Text(value) if value.galley.text() == text),
        )
    }

    fn text_rect(output: &egui::FullOutput, text: &str) -> egui::Rect {
        output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(value) if value.galley.text() == text => {
                    Some(egui::Rect::from_min_size(value.pos, value.galley.size()))
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing grid text {text:?}"))
    }

    fn install_table(h: &mut Harness) {
        use sleepy_core::migration::database::{CourseDao, SqliteDaos};
        h.app.test_now = Some(
            chrono::NaiveDate::from_ymd_opt(2026, 9, 21)
                .unwrap()
                .and_hms_opt(10, 0, 0)
                .unwrap(),
        );
        let id = h
            .app
            .repo
            .insert_table(TimeTable {
                name: "header sample".into(),
                start_date: "2026-09-07".into(),
                ..TimeTable::default()
            })
            .unwrap();
        h.app.repo.prefs_mut().set_current_table_id(id);
        CourseDao::insert(
            &mut SqliteDaos::new(h.app.repo.connection()),
            sleepy_core::model::Course {
                table_id: id,
                course_name: "header sample".into(),
                day: 1,
                start_node: 1,
                step: 2,
                start_week: 1,
                end_week: 20,
                group_id: "header-sample".into(),
                ..Default::default()
            },
        );
        h.app.reload_data();
    }

    fn choose(h: &mut Harness, title: &'static str, index: usize, label: &str) {
        let id = segment_response_id(title, index);
        if h.ctx.read_response(id).is_some() {
            h.click_id(id);
        } else {
            h.click_key(label);
        }
    }

    #[test]
    fn real_entry_changes_preview_and_live_grid_then_survives_back_reopen_and_restart() {
        let original = current_ui_locale();
        for locale in ["zh-CN", "en", "es", "ja", "zh-TW"] {
            set_ui_locale(locale);
            for style in [
                SettingsStyle::resolve(false, false),
                SettingsStyle::resolve(true, false),
                SettingsStyle::resolve(true, true),
            ] {
                let path = std::env::temp_dir()
                    .join(format!("sleepy-header-{}.json", uuid::Uuid::new_v4()));
                let mut h = Harness::new(
                    JsonFilePrefs::open(&path).unwrap(),
                    style,
                    MineRoute::ScheduleDisplay,
                );
                h.app.repo.prefs_mut().set_language(locale);
                install_table(&mut h);
                let original_grid = grid_output(&mut h);
                assert!(has(&original_grid, "1"));
                h.click_key("appearance_period_header");
                assert_eq!(h.app.subpages.last(), Some(&Subpage::HeaderSettings));
                assert!(h.contains(&resolve_string("appearance_period_header")));
                assert!(h.contains(&resolve_string("appearance_header_hide_time")));
                assert!(h.contains(&resolve_string("appearance_header_time_alignment")));
                assert!(h
                    .app
                    .header_settings
                    .as_ref()
                    .unwrap()
                    .slider_rect
                    .is_none());
                let rects: Vec<_> = HEADER_STYLES
                    .iter()
                    .map(|(key, _)| h.control(egui::Id::unique(("header-style", key))))
                    .collect();
                for pair in rects.windows(2) {
                    assert!(pair[1].top() >= pair[0].top());
                    if (pair[1].top() - pair[0].top()).abs() < 1.0 {
                        assert!(pair[1].left() > pair[0].left());
                    }
                }
                for (key, caption) in HEADER_STYLES {
                    assert!(h.contains(caption));
                    h.click_id(egui::Id::unique(("header-style", key)));
                    assert_eq!(h.app.repo.prefs().get_period_header_style(), key);
                    let selected = h.control(egui::Id::unique(("header-style", key)));
                    assert!(h.output.shapes.iter().any(|shape| matches!(&shape.shape, egui::Shape::Rect(rect) if rect.rect == selected && rect.fill == light_scheme().primary_container)));
                    assert!(has(
                        &grid_output(&mut h),
                        &header_label_text(1, 1, key, false)
                    ));
                }
                h.click_id(egui::Id::unique((
                    "header-toggle",
                    "appearance_header_show_x",
                )));
                assert!(h.app.repo.prefs().is_period_header_show_x());
                assert!(has(
                    &grid_output(&mut h),
                    &header_label_text(1, 1, "roman", true)
                ));
                choose(
                    &mut h,
                    "appearance_header_time_alignment",
                    1,
                    "appearance_header_alignment_center",
                );
                assert_eq!(
                    h.app.repo.prefs().get_period_header_time_alignment(),
                    "center"
                );
                let slot = sleepy_core::time_table::time_slots_for(
                    sleepy_core::time_table::DEFAULT_TIME_JSON,
                )
                .remove(0);
                let time = slot.time_string();
                let centered_grid = grid_output(&mut h);
                let label = header_label_text(1, 1, "roman", true);
                assert!(
                    (text_rect(&centered_grid, &time).center().x
                        - text_rect(&centered_grid, &label).center().x)
                        .abs()
                        < 1.5
                );
                h.click_id(egui::Id::unique((
                    "header-toggle",
                    "appearance_header_hide_time",
                )));
                assert!(h.app.repo.prefs().is_period_header_hide_time());
                assert!(!h.contains(&resolve_string("appearance_header_time_alignment")));
                assert!(!has(&grid_output(&mut h), &time));
                choose(
                    &mut h,
                    "appearance_header_layout",
                    1,
                    "appearance_layout_three_line",
                );
                assert_eq!(h.app.repo.prefs().get_period_header_layout(), "three_line");
                assert!(!h.contains(&resolve_string("appearance_header_hide_time")));
                assert!(!h.contains(&resolve_string("appearance_header_time_alignment")));
                assert!(has(&grid_output(&mut h), &slot.display_start));
                assert!(has(&grid_output(&mut h), &slot.display_end));
                let before_hanging = grid_output(&mut h);
                let before_offset = text_rect(&before_hanging, &label).center().x
                    - text_rect(&before_hanging, &slot.display_start).center().x;
                let slider = h.app.header_settings.as_ref().unwrap().slider_rect.unwrap();
                let pos = egui::pos2(slider.left() + slider.width() * 0.77, slider.center().y);
                h.pointer(pos, true);
                h.frame(vec![egui::Event::PointerMoved(pos)]);
                assert_eq!(
                    h.app.repo.prefs().get_period_header_hanging(),
                    0.0,
                    "drag must not persist"
                );
                assert!(h.app.header_settings.as_ref().unwrap().hanging > 0.0);
                h.pointer(pos, false);
                h.settle();
                let stored = h.app.repo.prefs().get_period_header_hanging();
                assert!(stored > 0.0);
                assert!((stored * 10.0 - (stored * 10.0).round()).abs() < 0.001);
                let after_hanging = grid_output(&mut h);
                let after_offset = text_rect(&after_hanging, &label).center().x
                    - text_rect(&after_hanging, &slot.display_start).center().x;
                assert!((after_offset - before_offset).abs() > 1.0);
                assert_eq!(h.app.header_settings.as_ref().unwrap().baseline, 0.0);
                let ghost_width = if style.is_glasmio() {
                    sleepy_glass::geometry::slider::THUMB_WIDTH
                } else {
                    sleepy_glass::geometry::slider::GHOST_HANDLE_WIDTH
                };
                let ghost_color = if style.is_glasmio() {
                    egui::Color32::WHITE.linear_multiply(0.4)
                } else {
                    light_scheme().primary.linear_multiply(0.4)
                };
                assert!(h.output.shapes.iter().any(|shape| matches!(&shape.shape, egui::Shape::Rect(rect) if (rect.rect.width() - ghost_width).abs() < 0.1 && (rect.rect.center().x - slider.center().x).abs() < 1.0 && rect.fill == ghost_color)));
                let before = schedule_page_env(h.app.repo.prefs(), 1.0, 1.0);
                h.click_id(
                    h.page_scope_id
                        .with(("settings-subpage-back", "appearance_period_header")),
                );
                assert_eq!(
                    h.app.subpages,
                    vec![Subpage::Mine(MineRoute::ScheduleDisplay)]
                );
                h.click_key("appearance_period_header");
                assert_eq!(h.app.header_settings.as_ref().unwrap().baseline, stored);
                assert_eq!(schedule_page_env(h.app.repo.prefs(), 1.0, 1.0), before);
                assert!(h.app.handle_subpage_esc());
                h.settle();
                h.app.persist_prefs_frame_end();
                let mut restarted = Harness::new(
                    JsonFilePrefs::open(&path).unwrap(),
                    style,
                    MineRoute::ScheduleDisplay,
                );
                restarted.app.repo.prefs_mut().set_language(locale);
                install_table(&mut restarted);
                assert_eq!(
                    schedule_page_env(restarted.app.repo.prefs(), 1.0, 1.0),
                    before
                );
                assert!(has(&grid_output(&mut restarted), &slot.display_start));
                restarted.click_key("appearance_period_header");
                assert_eq!(
                    restarted.app.header_settings.as_ref().unwrap().hanging,
                    stored
                );
                choose(
                    &mut restarted,
                    "appearance_header_layout",
                    0,
                    "appearance_layout_legacy",
                );
                assert!(restarted.contains(&resolve_string("appearance_header_hide_time")));
                assert!(!restarted.contains(&resolve_string("appearance_header_time_alignment")));
                restarted.click_id(egui::Id::unique((
                    "header-toggle",
                    "appearance_header_hide_time",
                )));
                assert!(restarted.contains(&resolve_string("appearance_header_time_alignment")));
                assert_eq!(
                    restarted
                        .app
                        .repo
                        .prefs()
                        .get_period_header_time_alignment(),
                    "center"
                );
                std::fs::remove_file(path).unwrap();
            }
        }
        set_ui_locale(&original);
    }

    #[test]
    fn header_strings_equal_the_pinned_android_resources() {
        let fixture: serde_json::Value = serde_json::from_str(include_str!(
            "../../tests/fixtures/header_settings_android_strings.json"
        ))
        .unwrap();
        for entry in fixture["strings"].as_array().unwrap() {
            assert_eq!(
                resolve_string_locale(
                    entry["key"].as_str().unwrap(),
                    entry["locale"].as_str().unwrap()
                ),
                entry["value"].as_str().unwrap()
            );
        }
    }
}
