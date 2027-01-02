//! Fullscreen draft editor opened from the appearance grid. Nothing writes until Save.
use crate::{ShellApp, Subpage};
use sleepy_app::render::dialog_actions::{
    show_dialog_actions, DialogActionChoice, DialogActionSpec,
};
use sleepy_app::render::dialog_shell::{
    dialog_body_label, dismiss_requested, themed_dialog, with_dialog_theme,
};
use sleepy_app::render::edit_paint::{show_color_picker_with_id, CourseEditAction};
use sleepy_app::render::settings::custom_theme::{self, EditorAction, GridAction};
use sleepy_app::render::strings::resolve_string;
use sleepy_app::screens::edit::color_picker::ColorPickerState;
use sleepy_app::screens::mine::settings::appearance::{editor_deleted_key, editor_saved_key};
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::theme::custom::{
    apply_picker_confirm, default_draft, random_draft, save_draft, surface_preview_hex,
    CustomTheme, CustomThemeStore, EditorRng, ROLE_PRIMARY, ROLE_SECONDARY, ROLE_SURFACE,
    ROLE_TERTIARY,
};
use sleepy_app::theme::palette::WakeUpColorScheme;
use sleepy_core::prefs::keys::COURSE_COLOR_MODE_FOLLOW_THEME;

pub(crate) struct PageState {
    session_id: egui::Id,
    draft: CustomTheme,
    editing: bool,
    manual: bool,
    picker: Option<(&'static str, ColorPickerState)>,
    delete_confirm: bool,
}

pub(crate) fn dispatch_grid(app: &mut ShellApp, action: GridAction) {
    match action {
        GridAction::Apply(key) => {
            let previous = app.repo.prefs().get_theme_key();
            app.repo.prefs_mut().set_theme_key(&key);
            if previous != key {
                recalc_hues_if_following_theme(app);
            }
            app.pipeline.request_widgets_refresh();
        }
        GridAction::New => open(app, None),
        GridAction::Edit(id) => {
            if let Some(theme) = CustomThemeStore::get_by_id(app.repo.prefs().store(), &id) {
                open(app, Some(theme));
            }
        }
    }
}

/// 主题主色变化后, 跟随主题档要整体重排课程色相 (AppearanceScreen.kt:161-163)。
fn recalc_hues_if_following_theme(app: &mut ShellApp) {
    if app.repo.prefs().get_course_color_mode() == COURSE_COLOR_MODE_FOLLOW_THEME {
        app.repo.recalc_all_course_hues();
    }
}

fn open(app: &mut ShellApp, editing: Option<CustomTheme>) {
    let is_editing = editing.is_some();
    let draft = editing.unwrap_or_else(|| {
        let next = CustomThemeStore::get_all(app.repo.prefs().store()).len() as i32 + 1;
        let mut draft = default_draft(next, app.data_now().and_utc().timestamp_millis());
        draft.name = resolve_string("theme_custom_default_name").replace("%1$d", &next.to_string());
        draft
    });
    app.custom_theme_editor = Some(PageState {
        session_id: egui::Id::unique(uuid::Uuid::new_v4()),
        draft,
        editing: is_editing,
        manual: false,
        picker: None,
        delete_confirm: false,
    });
    app.push_subpage(Subpage::CustomThemeEditor);
}

pub(crate) fn title_key(app: &ShellApp) -> &'static str {
    if app
        .custom_theme_editor
        .as_ref()
        .is_some_and(|state| state.editing)
    {
        "theme_custom_edit"
    } else {
        "theme_new"
    }
}

/// The topmost dialog consumes Back before the draft editor.
pub(crate) fn back(app: &mut ShellApp) {
    if let Some(state) = app.custom_theme_editor.as_mut() {
        if state.delete_confirm {
            state.delete_confirm = false;
            return;
        }
        if state.picker.take().is_some() {
            return;
        }
    }
    app.custom_theme_editor = None;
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
        title_key(app),
        app.glass_tier,
    )
    .clicked()
    {
        back(app);
        return;
    }
    let Some(state) = app.custom_theme_editor.as_mut() else {
        return;
    };
    let action = egui::ScrollArea::vertical()
        .id_salt("custom-theme-editor")
        .show(ui, |ui| {
            egui::Frame::new()
                .inner_margin(16)
                .show(ui, |ui| {
                    ui.push_id(state.session_id, |ui| {
                        custom_theme::show_editor(
                            ui,
                            scheme,
                            style,
                            &mut state.draft,
                            &mut state.manual,
                            state.editing,
                        )
                    })
                    .inner
                })
                .inner
        })
        .inner;
    if let Some(action) = action {
        match action {
            EditorAction::Pick(role) => {
                let hex = match role {
                    ROLE_PRIMARY => state.draft.primary.clone(),
                    ROLE_SECONDARY => state.draft.secondary.clone(),
                    ROLE_TERTIARY => state.draft.tertiary.clone(),
                    ROLE_SURFACE => {
                        surface_preview_hex(state.draft.surface_hue, state.draft.surface_chroma)
                    }
                    _ => state.draft.primary.clone(),
                };
                state.picker = Some((role, ColorPickerState::new(&hex)));
            }
            EditorAction::Random => state.draft = random_draft(&state.draft, &mut RandomSource),
            EditorAction::Delete => state.delete_confirm = true,
            EditorAction::Save => {
                let saved = save_draft(&state.draft, &|| uuid::Uuid::new_v4().to_string());
                let key = editor_saved_key(&saved.id);
                CustomThemeStore::save(app.repo.prefs_mut().store_mut(), saved);
                app.repo.prefs_mut().set_theme_key(&key);
                recalc_hues_if_following_theme(app);
                app.custom_theme_editor = None;
                app.close_subpage();
                return;
            }
        }
        ui.ctx().request_repaint();
    }
    paint_dialog(app, ui, scheme);
}

fn paint_dialog(app: &mut ShellApp, ui: &mut egui::Ui, scheme: &WakeUpColorScheme) {
    let theme = app.dialog_theme(ui.ctx());
    let Some(state) = app.custom_theme_editor.as_mut() else {
        return;
    };
    if let Some((role, picker)) = state.picker.as_mut() {
        let picker_id = state.session_id.with(("custom-theme-picker", *role));
        let ctx = ui.ctx().clone();
        let action = with_dialog_theme(&ctx, theme, || {
            show_color_picker_with_id(
                ui,
                scheme,
                picker,
                &resolve_string("course_color"),
                picker_id,
            )
        });
        match action {
            Some(CourseEditAction::PickerConfirm) => {
                state.draft = apply_picker_confirm(&state.draft, role, &picker.current_hex());
                state.picker = None;
            }
            Some(CourseEditAction::PickerCancel) => state.picker = None,
            _ => {}
        }
    } else if state.delete_confirm {
        let (response, choice) = themed_dialog(
            ui.ctx(),
            scheme,
            theme,
            state.session_id.with("custom-theme-delete"),
            &resolve_string("theme_editor_delete_confirm"),
            |ui, _| {
                dialog_body_label(
                    ui,
                    theme.style,
                    &resolve_string("theme_editor_delete_confirm_body"),
                    scheme.on_surface_variant,
                );
            },
            |ui, width, ()| {
                show_dialog_actions(
                    ui,
                    scheme,
                    &DialogActionSpec {
                        dismiss: Some(&resolve_string("cancel")),
                        third: None,
                        confirm: &resolve_string("delete"),
                        destructive: true,
                        third_destructive: false,
                    },
                    width,
                )
            },
        );
        if choice == Some(DialogActionChoice::Confirm) {
            let id = state.draft.id.clone();
            let fallback = editor_deleted_key(&app.repo.prefs().get_theme_key(), &id);
            CustomThemeStore::delete(app.repo.prefs_mut().store_mut(), &id);
            if let Some(key) = fallback {
                app.repo.prefs_mut().set_theme_key(key);
                recalc_hues_if_following_theme(app);
            }
            app.custom_theme_editor = None;
            app.close_subpage();
        } else if choice.is_some() || dismiss_requested(&response) {
            state.delete_confirm = false;
        }
    }
}

/// UUID's first six bytes precede its version/variant fields and supply uniform random bits.
struct RandomSource;
impl EditorRng for RandomSource {
    fn next_float(&mut self) -> f32 {
        let random = uuid::Uuid::new_v4();
        let bytes = random.as_bytes();
        let bits = u32::from_be_bytes([0, bytes[0], bytes[1], bytes[2]]);
        bits as f32 / 16_777_216.0
    }
    fn next_double(&mut self) -> f64 {
        let random = uuid::Uuid::new_v4();
        let bytes = random.as_bytes();
        let bits = u64::from_be_bytes([
            0, 0, bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5],
        ]);
        bits as f64 / 281_474_976_710_656.0
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use sleepy_app::host::repo::Repo;
    use sleepy_app::render::strings::{current_ui_locale, resolve_string_locale, set_ui_locale};
    use sleepy_app::screens::mine::model::MineRoute;
    use sleepy_app::theme::custom::CustomSchemeDeriver;
    use sleepy_app::theme::fonts::install_fonts;
    use sleepy_app::theme::mode::resolve_theme_scheme;
    use sleepy_app::theme::palette::KEY_DEFAULT;
    use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs, UiStyle};
    use sleepy_glass::pipeline::decide::PipelineTier;

    pub(crate) struct Harness {
        pub(crate) app: ShellApp,
        pub(crate) ctx: egui::Context,
        pub(crate) style: SettingsStyle,
        pub(crate) output: egui::FullOutput,
        pub(crate) page_scope_id: egui::Id,
        time: f64,
    }

    impl Harness {
        pub(crate) fn new(prefs: JsonFilePrefs, style: SettingsStyle, route: MineRoute) -> Self {
            let repo: Repo<JsonFilePrefs, fn() -> i64> = Repo::new(
                sleepy_core::db::open_memory().unwrap(),
                AppPrefs::new(prefs),
                || 1_700_000_000_000,
            );
            let mut app = ShellApp::with_repo(repo, None);
            app.push_subpage(Subpage::Mine(route));
            let ctx = egui::Context::default();
            install_fonts(&ctx);
            ctx.all_styles_mut(|style| style.animation_time = 0.0);
            let mut harness = Self {
                app,
                ctx,
                style,
                output: Default::default(),
                page_scope_id: egui::Id::NULL,
                time: 0.0,
            };
            harness.settle();
            harness
        }

        pub(crate) fn frame(&mut self, events: Vec<egui::Event>) {
            self.time += 0.25;
            let pane = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(412.0, 2400.0));
            let page = *self.app.subpages.last().unwrap();
            let colors = resolve_theme_scheme(self.app.repo.prefs(), false).scheme;
            let ui_style = sleepy_app::host::prefs_bridge::to_shell_ui_style(
                self.app.repo.prefs().get_ui_style(),
            );
            self.output = self.ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(pane),
                    time: Some(self.time),
                    events,
                    ..Default::default()
                },
                |ui| {
                    ui.scope_builder(egui::UiBuilder::new().max_rect(pane), |ui| {
                        ui.set_clip_rect(pane);
                        self.page_scope_id = ui.scope_id();
                        self.app
                            .paint_subpage(ui, page, &colors, self.style, ui_style, false);
                    });
                },
            );
            self.output.textures_delta.clear();
        }

        // Popups have an invisible sizing pass; locate controls only after stable frames.
        pub(crate) fn settle(&mut self) {
            for _ in 0..4 {
                self.frame(vec![]);
            }
        }

        pub(crate) fn rect(&self, text: &str) -> egui::Rect {
            self.output
                .shapes
                .iter()
                .rev()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Text(value) if value.galley.text() == text => {
                        Some(egui::Rect::from_min_size(value.pos, value.galley.size()))
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("missing painted text {text:?}"))
        }

        pub(crate) fn contains(&self, text: &str) -> bool {
            self.output.shapes.iter().any(|shape| matches!(&shape.shape, egui::Shape::Text(value) if value.galley.text() == text))
        }

        pub(crate) fn control(&self, id: egui::Id) -> egui::Rect {
            self.ctx
                .read_response(id)
                .expect("painted control response")
                .interact_rect
        }

        pub(crate) fn pointer(&mut self, pos: egui::Pos2, pressed: bool) {
            self.frame(vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                },
            ]);
        }

        pub(crate) fn click(&mut self, pos: egui::Pos2) {
            self.pointer(pos, true);
            self.pointer(pos, false);
            self.settle();
        }

        pub(crate) fn click_key(&mut self, key: &str) {
            self.click(self.rect(&resolve_string(key)).center());
        }
        pub(crate) fn click_id(&mut self, id: egui::Id) {
            self.click(self.control(id).center());
        }

        fn rename(&mut self, name: &str) {
            let old = self
                .app
                .custom_theme_editor
                .as_ref()
                .unwrap()
                .draft
                .name
                .clone();
            self.click(self.rect(&old).center());
            self.frame(vec![
                egui::Event::Key {
                    key: egui::Key::A,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers {
                        command: true,
                        ctrl: true,
                        ..Default::default()
                    },
                },
                egui::Event::Text(name.to_owned()),
            ]);
            self.settle();
            assert_eq!(
                self.app.custom_theme_editor.as_ref().unwrap().draft.name,
                name
            );
        }

        fn picker_confirm(&mut self) {
            let state = self.app.custom_theme_editor.as_ref().unwrap();
            let role = state.picker.as_ref().unwrap().0;
            let picker_id = state.session_id.with(("custom-theme-picker", role));
            let hue = self.control(picker_id.with("color-picker-hue"));
            self.click(egui::pos2(hue.left() + hue.width() * 0.35, hue.center().y));
            self.click_key("ok");
            assert!(self
                .app
                .custom_theme_editor
                .as_ref()
                .unwrap()
                .picker
                .is_none());
        }
    }

    #[test]
    fn appearance_entries_save_apply_reopen_discard_and_confirm_delete_in_both_styles() {
        let original = current_ui_locale();
        for locale in ["zh-CN", "en", "es", "ja", "zh-TW"] {
            set_ui_locale(locale);
            for style in [
                SettingsStyle::resolve(false, false),
                SettingsStyle::resolve(true, false),
                SettingsStyle::resolve(true, true),
            ] {
                let path = std::env::temp_dir()
                    .join(format!("sleepy-theme-{}.json", uuid::Uuid::new_v4()));
                let mut h = Harness::new(
                    JsonFilePrefs::open(&path).unwrap(),
                    style,
                    MineRoute::Appearance,
                );
                h.app.repo.prefs_mut().set_language(locale);
                let original_scheme = resolve_theme_scheme(h.app.repo.prefs(), false).scheme;
                h.click_id(egui::Id::unique("custom-theme-new"));
                assert_eq!(h.app.subpages.last(), Some(&Subpage::CustomThemeEditor));
                assert!(h.contains(&resolve_string("theme_new")));
                h.rename("theme_new"); // User data that happens to match a resource key stays literal.
                h.click_key("theme_editor_random");
                assert!(CustomThemeStore::get_all(h.app.repo.prefs().store()).is_empty());
                h.click_key("theme_editor_from_seed");
                h.picker_confirm();
                h.click_key("theme_editor_manual");
                for key in [
                    "theme_role_primary",
                    "theme_role_secondary",
                    "theme_role_tertiary",
                    "theme_role_surface",
                ] {
                    assert!(h.contains(&resolve_string(key)));
                    h.click_key(key);
                    h.picker_confirm();
                }
                let expected = h.app.custom_theme_editor.as_ref().unwrap().draft.clone();
                let expected_scheme = CustomSchemeDeriver::derive(&expected, false);
                assert!(h.output.shapes.iter().any(|shape| matches!(&shape.shape, egui::Shape::Circle(circle) if circle.fill == expected_scheme.primary)));
                h.click_key("save");
                assert_eq!(h.app.subpages, vec![Subpage::Mine(MineRoute::Appearance)]);
                let saved = CustomThemeStore::get_all(h.app.repo.prefs().store())
                    .pop()
                    .unwrap();
                assert!(!saved.id.is_empty());
                let mut expected = expected;
                expected.id = saved.id.clone();
                assert_eq!(saved, expected);
                let key = editor_saved_key(&saved.id);
                assert_eq!(h.app.repo.prefs().get_theme_key(), key);
                assert_eq!(
                    resolve_theme_scheme(h.app.repo.prefs(), false).scheme,
                    expected_scheme
                );
                assert_ne!(original_scheme, expected_scheme);
                assert!(h.contains("theme_new"));
                h.app.persist_prefs_frame_end();
                let reopened = JsonFilePrefs::open(&path).unwrap();
                assert_eq!(
                    CustomThemeStore::get_by_id(&reopened, &saved.id),
                    Some(saved.clone())
                );
                let mut restarted = Harness::new(reopened, style, MineRoute::Appearance);
                restarted.app.repo.prefs_mut().set_language(locale);
                assert_eq!(
                    resolve_theme_scheme(restarted.app.repo.prefs(), false).scheme,
                    expected_scheme
                );
                let edit_id = egui::Id::unique(("custom-theme-edit", key.as_str()));
                restarted.click_id(edit_id);
                assert_eq!(
                    restarted.app.custom_theme_editor.as_ref().unwrap().draft,
                    saved
                );
                restarted.rename("Discard this");
                restarted.click_key("theme_editor_random");
                restarted.click_id(
                    restarted
                        .page_scope_id
                        .with(("settings-subpage-back", "theme_custom_edit")),
                );
                assert_eq!(
                    CustomThemeStore::get_by_id(restarted.app.repo.prefs().store(), &saved.id),
                    Some(saved.clone())
                );
                restarted.click_id(edit_id);
                assert_eq!(
                    restarted.app.custom_theme_editor.as_ref().unwrap().draft,
                    saved
                );
                restarted.click_key("theme_editor_from_seed");
                assert!(restarted.app.handle_subpage_esc());
                restarted.settle();
                assert_eq!(
                    restarted.app.subpages.last(),
                    Some(&Subpage::CustomThemeEditor)
                );
                assert!(restarted
                    .app
                    .custom_theme_editor
                    .as_ref()
                    .unwrap()
                    .picker
                    .is_none());
                restarted.click_key("delete");
                assert!(restarted.contains(&resolve_string("theme_editor_delete_confirm")));
                assert!(restarted.app.handle_subpage_esc());
                restarted.settle();
                assert!(
                    !restarted
                        .app
                        .custom_theme_editor
                        .as_ref()
                        .unwrap()
                        .delete_confirm
                );
                restarted.click_key("delete");
                restarted.click_key("cancel");
                assert!(
                    CustomThemeStore::get_by_id(restarted.app.repo.prefs().store(), &saved.id)
                        .is_some()
                );
                restarted.click_key("delete");
                restarted.click_key("delete"); // Last painted label is the modal action.
                assert_eq!(restarted.app.repo.prefs().get_theme_key(), KEY_DEFAULT);
                assert!(CustomThemeStore::get_all(restarted.app.repo.prefs().store()).is_empty());
                assert_eq!(
                    restarted.app.subpages,
                    vec![Subpage::Mine(MineRoute::Appearance)]
                );
                restarted.app.persist_prefs_frame_end();
                assert!(CustomThemeStore::get_all(&JsonFilePrefs::open(&path).unwrap()).is_empty());
                std::fs::remove_file(path).unwrap();
            }
        }
        set_ui_locale(&original);
    }

    #[test]
    fn new_draft_back_discards_and_noncurrent_theme_delete_preserves_selection() {
        let mut h = Harness::new(
            JsonFilePrefs::in_memory(),
            SettingsStyle::resolve(false, false),
            MineRoute::Appearance,
        );
        h.click_id(egui::Id::unique("custom-theme-new"));
        h.click_key("theme_editor_random");
        assert!(h.app.handle_subpage_esc());
        h.settle();
        assert!(CustomThemeStore::get_all(h.app.repo.prefs().store()).is_empty());
        h.click_id(egui::Id::unique("custom-theme-new"));
        h.click_key("save");
        let saved = CustomThemeStore::get_all(h.app.repo.prefs().store())
            .pop()
            .unwrap();
        h.click_id(egui::Id::unique(("theme-card", "ocean")));
        h.click_id(egui::Id::unique((
            "custom-theme-edit",
            editor_saved_key(&saved.id).as_str(),
        )));
        assert_eq!(h.app.repo.prefs().get_theme_key(), "ocean"); // Edit must not also apply.
        h.click_key("delete");
        h.click_key("delete");
        assert_eq!(h.app.repo.prefs().get_theme_key(), "ocean");
    }

    #[test]
    fn theme_strings_equal_the_pinned_android_xml() {
        let fixture: serde_json::Value = serde_json::from_str(include_str!(
            "../../tests/fixtures/custom_theme_android_strings.json"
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

    fn callbacks(shape: &egui::Shape) -> usize {
        match shape {
            egui::Shape::Vec(children) => children.iter().map(callbacks).sum(),
            egui::Shape::Callback(_) => 1,
            _ => 0,
        }
    }

    #[test]
    fn delete_confirm_uses_glass_panel_in_glass_style() {
        let mut h = Harness::new(
            JsonFilePrefs::in_memory(),
            SettingsStyle::resolve(false, false),
            MineRoute::Appearance,
        );
        h.click_id(egui::Id::unique("custom-theme-new"));
        h.click_key("save");
        let saved = CustomThemeStore::get_all(h.app.repo.prefs().store())
            .pop()
            .unwrap();
        h.click_id(egui::Id::unique(("theme-card", "ocean")));
        h.click_id(egui::Id::unique((
            "custom-theme-edit",
            editor_saved_key(&saved.id).as_str(),
        )));
        h.app.repo.prefs_mut().set_ui_style(UiStyle::LiquidGlass);
        h.app.glass_available = true;
        h.app.glass_tier = Some(PipelineTier::Full);
        h.settle();
        let before: usize = h
            .output
            .shapes
            .iter()
            .map(|shape| callbacks(&shape.shape))
            .sum();
        h.app.custom_theme_editor.as_mut().unwrap().delete_confirm = true;
        h.settle();
        let after: usize = h
            .output
            .shapes
            .iter()
            .map(|shape| callbacks(&shape.shape))
            .sum();
        assert!(after > before);
        assert!(h.contains(&resolve_string("theme_editor_delete_confirm_body")));
    }

    #[test]
    fn color_picker_uses_glass_panel_in_glass_style() {
        let mut h = Harness::new(
            JsonFilePrefs::in_memory(),
            SettingsStyle::resolve(false, false),
            MineRoute::Appearance,
        );
        h.click_id(egui::Id::unique("custom-theme-new"));
        h.click_key("save");
        let saved = CustomThemeStore::get_all(h.app.repo.prefs().store())
            .pop()
            .unwrap();
        h.click_id(egui::Id::unique(("theme-card", "ocean")));
        h.click_id(egui::Id::unique((
            "custom-theme-edit",
            editor_saved_key(&saved.id).as_str(),
        )));
        h.app.repo.prefs_mut().set_ui_style(UiStyle::LiquidGlass);
        h.app.glass_available = true;
        h.app.glass_tier = Some(PipelineTier::Full);
        h.settle();
        let before: usize = h
            .output
            .shapes
            .iter()
            .map(|shape| callbacks(&shape.shape))
            .sum();
        h.app.custom_theme_editor.as_mut().unwrap().picker =
            Some((ROLE_PRIMARY, ColorPickerState::new("#3366CC")));
        h.settle();
        let after: usize = h
            .output
            .shapes
            .iter()
            .map(|shape| callbacks(&shape.shape))
            .sum();
        assert!(after > before);
        assert!(h.contains(&resolve_string("course_color")));
        h.click_key("cancel");
        assert!(h.app.custom_theme_editor.as_ref().unwrap().picker.is_none());
    }
}
