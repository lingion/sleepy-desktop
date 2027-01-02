//! Display settings controls consume the frozen Android models and typed preferences.
use crate::ShellApp;
use sleepy_app::screens::mine::settings::display::{
    common_rows, grid_rows, week_rows, CommonRowKind,
};
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::theme::palette::WakeUpColorScheme;

pub(crate) fn paint(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    settings_style: SettingsStyle,
) {
    prepare_sliders(app, ui);
    use sleepy_app::render::settings::show_settings_footer;
    use sleepy_app::render::strings::resolve_string;
    use sleepy_app::theme::type_scale::TypeToken;
    let rows = common_rows(app.repo.prefs().is_nearest_busy_day());
    let nearest_start = rows
        .iter()
        .position(|row| row.key == "settings_nearest_busy_day")
        .expect("settings_nearest_busy_day 行必然存在");
    let (head, nearest_rows) = rows.split_at(nearest_start);
    for row in head {
        if row.key == "settings_visible_days" {
            let id = ui.scope_id().with("display_days_expanded");
            let mut expanded = ui
                .ctx()
                .data(|d| {
                    d.get_temp::<sleepy_app::render::expandable_card::ExpandableCardState>(id)
                })
                .unwrap_or_default();
            let mut days = app.repo.prefs_mut().get_visible_days();
            if sleepy_app::render::settings::show_display_days_card(
                ui,
                scheme,
                settings_style,
                &mut expanded,
                &mut days,
            ) {
                app.repo.prefs_mut().set_visible_days(&days);
                app.repo
                    .prefs()
                    .store()
                    .persist()
                    .expect("prefs persist failed");
                app.pipeline.request_widgets_refresh();
            }
            ui.ctx().data_mut(|d| d.insert_temp(id, expanded));
        } else if matches!(row.kind, CommonRowKind::Toggle) {
            sleepy_app::render::settings::show_display_group(ui, scheme, settings_style, |ui| {
                app.paint_common_rows(ui, scheme, settings_style, std::slice::from_ref(row));
            });
        } else if matches!(row.kind, CommonRowKind::StartViewCard) {
            paint_start_view_card(app, ui, scheme, settings_style);
        } else if matches!(row.kind, CommonRowKind::DisplayModeCard) {
            paint_display_mode_card(app, ui, scheme, settings_style);
        } else {
            app.paint_common_rows(ui, scheme, settings_style, std::slice::from_ref(row));
        }
    }
    sleepy_app::render::settings::show_display_group(ui, scheme, settings_style, |ui| {
        for row in nearest_rows {
            if matches!(row.kind, CommonRowKind::TriggerSegmented) {
                paint_nearest_trigger(app, ui, scheme, settings_style);
            } else {
                app.paint_common_rows(ui, scheme, settings_style, std::slice::from_ref(row));
            }
        }
    });
    show_settings_footer(ui, scheme, settings_style, "settings_display_shared_footer");
    sleepy_app::render::settings::show_display_group(ui, scheme, settings_style, |ui| {
        for row in week_rows(app.repo.prefs().is_week_two_column()) {
            app.paint_display_row(ui, scheme, settings_style, &row);
        }
    });
    sleepy_app::render::settings::show_display_group(ui, scheme, settings_style, |ui| {
        let rows = grid_rows(app.repo.prefs().is_grid_auto_hide_empty_evening());
        for row in rows {
            if row.key == "settings_grid_sub_info" {
                egui::Frame::new()
                    .inner_margin(egui::Margin::symmetric(0, 12))
                    .show(ui, |ui| {
                        crate::styled_label(
                            ui,
                            &resolve_string("settings_grid_sub_info"),
                            TypeToken::BodyMedium,
                            scheme.on_surface,
                        );
                    });
            }
            app.paint_display_row(ui, scheme, settings_style, &row);
        }
    });
    // ScheduleDisplayScreen.kt:220: after grid display, before conflict/holiday settings.
    let open_header = egui::Frame::new()
        .fill(scheme.surface_container)
        .corner_radius(sleepy_app::render::expandable_card::card_corner_dp(
            sleepy_app::render::expandable_card::CardStyle::resolve(settings_style),
        ) as u8)
        .show(ui, |ui| {
            sleepy_app::render::settings::show_settings_row(
                ui,
                scheme,
                settings_style,
                "appearance_period_header",
                None,
                true,
                false,
                false,
                false,
            )
        })
        .inner;
    if open_header {
        super::header_settings::open(app);
    }
    sleepy_app::render::settings::show_display_group(ui, scheme, settings_style, |ui| {
        use sleepy_app::render::segmented::{show_segmented, SegmentOption};
        use sleepy_app::screens::mine::settings::display::{
            display_content_sliders, DisplaySection, CONFLICT_STYLE_OPTIONS,
        };
        let selected = app.repo.prefs().get_conflict_style();
        show_settings_footer(ui, scheme, settings_style, "settings_conflict_style");
        let options: Vec<_> = CONFLICT_STYLE_OPTIONS
            .iter()
            .map(|(value, label)| SegmentOption::new((*value).to_owned(), *label))
            .collect();
        if let Some(value) = show_segmented(
            ui,
            scheme,
            settings_style.is_glasmio(),
            "display_conflict_style",
            &options,
            &selected,
        ) {
            app.repo.prefs_mut().set_conflict_style(&value);
            app.repo
                .prefs()
                .store()
                .persist()
                .expect("prefs persist failed");
        }
        let selected = app.repo.prefs().get_conflict_style();
        for config in display_content_sliders(DisplaySection::Conflict, &selected) {
            paint_slider(app, ui, scheme, settings_style, config.key);
        }
    });
    sleepy_app::render::settings::show_display_group(ui, scheme, settings_style, |ui| {
        use sleepy_app::screens::mine::settings::display::holiday_rows;
        let weekend = app.repo.prefs().is_holiday_grey_weekend();
        for row in holiday_rows(weekend) {
            if row.key == "settings_holiday_style" {
                show_settings_footer(ui, scheme, settings_style, row.key);
            }
            app.paint_display_row(ui, scheme, settings_style, &row);
        }
    });
}

const START_VIEW_OPTIONS: [(&str, &str); 3] = [
    ("full", "settings_start_view_full"),
    ("cards", "settings_start_view_cards"),
    ("today", "tab_today"),
];
const DISPLAY_MODE_OPTIONS: [(&str, &str); 2] = [
    ("node", "settings_display_node"),
    ("time", "settings_display_time"),
];

pub(crate) fn paint_start_view_card(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    settings_style: SettingsStyle,
) {
    use sleepy_app::render::settings::header::choice_card_with_subtitle;
    use sleepy_app::screens::mine::settings::display::selected_start_view;
    let index = selected_start_view(&app.repo.prefs().get_start_view());
    let picked = choice_card_with_subtitle(
        ui,
        scheme,
        settings_style,
        "settings_appearance_default_view",
        Some("settings_appearance_default_view_sub"),
        &START_VIEW_OPTIONS,
        START_VIEW_OPTIONS[index].0,
    );
    if let Some(value) = picked {
        app.repo.prefs_mut().set_start_view(value);
        app.repo
            .prefs()
            .store()
            .persist()
            .expect("prefs persist failed");
    }
}

pub(crate) fn paint_display_mode_card(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    settings_style: SettingsStyle,
) {
    use sleepy_app::render::settings::header::choice_card_with_subtitle;
    let selected = if app.repo.prefs().get_display_mode() == "node" {
        "node"
    } else {
        "time"
    };
    let picked = choice_card_with_subtitle(
        ui,
        scheme,
        settings_style,
        "settings_display_mode",
        Some("settings_appearance_time_scope"),
        &DISPLAY_MODE_OPTIONS,
        selected,
    );
    if let Some(value) = picked {
        app.repo.prefs_mut().set_display_mode(value);
        app.repo
            .prefs()
            .store()
            .persist()
            .expect("prefs persist failed");
        app.pipeline.request_widgets_refresh();
    }
}

fn paint_group_divider(ui: &mut egui::Ui, scheme: &WakeUpColorScheme) {
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
    ui.painter()
        .rect_filled(rect, 0.0, scheme.outline_variant.gamma_multiply(0.5));
}

fn paint_nearest_trigger(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    settings_style: SettingsStyle,
) {
    use sleepy_app::render::segmented::{show_segmented, SegmentOption};
    use sleepy_app::render::strings::resolve_string;
    use sleepy_app::screens::mine::settings::display::normalized_nearest_trigger;
    use sleepy_app::theme::type_scale::TypeToken;
    paint_group_divider(ui, scheme);
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 8.0;
        crate::styled_label(
            ui,
            &resolve_string("settings_nearest_busy_day_trigger"),
            TypeToken::BodyMedium,
            scheme.on_surface,
        );
        let options: Vec<SegmentOption<String>> = vec![
            SegmentOption::new(
                "after_classes".to_owned(),
                resolve_string("settings_nearest_busy_day_trigger_after_classes"),
            ),
            SegmentOption::new(
                "empty_day".to_owned(),
                resolve_string("settings_nearest_busy_day_trigger_empty_day"),
            ),
        ];
        let selected =
            normalized_nearest_trigger(&app.repo.prefs().get_nearest_busy_day_trigger_raw())
                .to_owned();
        if let Some(value) = show_segmented(
            ui,
            scheme,
            settings_style.is_glasmio(),
            "display_nearest_trigger",
            &options,
            &selected,
        ) {
            app.repo.prefs_mut().set_nearest_busy_day_trigger(&value);
            app.repo
                .prefs()
                .store()
                .persist()
                .expect("prefs persist failed");
            app.pipeline.request_widgets_refresh();
        }
        crate::styled_label(
            ui,
            &resolve_string("settings_nearest_busy_day_trigger_sub"),
            TypeToken::BodySmall,
            scheme.on_surface_variant,
        );
    });
    paint_group_divider(ui, scheme);
}

#[derive(Clone)]
struct SliderSession {
    frame: u64,
    states: Vec<sleepy_app::screens::mine::settings::display::DisplaySliderState>,
}

fn slider_session_id() -> egui::Id {
    egui::Id::unique("schedule_display_sliders")
}

fn prepare_sliders(app: &mut ShellApp, ui: &egui::Ui) {
    use sleepy_app::screens::mine::settings::display::{
        read_slider, slider_config, DisplaySliderState,
    };
    let frame = ui.ctx().cumulative_frame_nr();
    let mut session = ui
        .ctx()
        .data(|d| d.get_temp::<SliderSession>(slider_session_id()));
    if session
        .as_ref()
        .is_none_or(|s| frame.saturating_sub(s.frame) > 1)
    {
        let states = [
            "grid_scale",
            "week_scale",
            "corner_ratio",
            "conflict_stack_inset",
            "conflict_rail_inset",
            "conflict_fold_size",
        ]
        .into_iter()
        .map(|key| {
            DisplaySliderState::enter(
                read_slider(app.repo.prefs_mut(), key).unwrap(),
                slider_config(key).unwrap(),
            )
        })
        .collect();
        session = Some(SliderSession { frame, states });
    }
    let mut session = session.unwrap();
    session.frame = frame;
    ui.ctx()
        .data_mut(|d| d.insert_temp(slider_session_id(), session));
}

pub(crate) fn paint_slider(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    row_key: &str,
) {
    use sleepy_app::screens::mine::settings::display::{slider_config, write_slider};
    let Some(config) = slider_config(row_key) else {
        return;
    };
    prepare_sliders(app, ui);
    let mut session = ui
        .ctx()
        .data(|d| d.get_temp::<SliderSession>(slider_session_id()))
        .unwrap();
    let state = session
        .states
        .iter_mut()
        .find(|s| s.config.key == config.key)
        .unwrap();
    let result =
        sleepy_app::render::settings::value_slider::show(ui, scheme, state, style.is_glasmio());
    if result.finished {
        write_slider(app.repo.prefs_mut(), config.key, state.value);
        app.repo
            .prefs()
            .store()
            .persist()
            .expect("prefs persist failed");
    }
    app.display_sliders
        .insert(config.key.to_owned(), state.value);
    ui.ctx()
        .data_mut(|d| d.insert_temp(slider_session_id(), session));
}
