//! AppearanceScreen / CustomThemeEditorScreen (b356e2349): theme cards and draft UI.
use super::{mine_separator_color, settings_section_title, styled_label, styled_wrapped_galley};
use crate::render::expandable_card::{
    accordion_effects_duration_ms, accordion_spring, card_corner_dp, CardStyle,
};
use crate::render::filled_text_field::{filled_text_field, FilledTextFieldOptions};
use crate::render::icons::{self, paint_icon, Icon};
use crate::render::strings::resolve_string;
use crate::screens::mine::settings::appearance::{theme_grid_rows, ThemeGridCell};
use crate::screens::mine::settings::layout::{group_corner_dp, SettingsStyle};
use crate::theme::custom::{
    surface_preview_hex, CustomSchemeDeriver, CustomTheme, ROLE_PRIMARY, ROLE_SECONDARY,
    ROLE_SEED_PRIMARY, ROLE_SURFACE, ROLE_TERTIARY,
};
use crate::theme::palette::{self, WakeUpColorScheme, CUSTOM_KEY_PREFIX};
use crate::theme::type_scale::{text_format, TypeToken};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GridAction {
    Apply(String),
    New,
    Edit(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorAction {
    Pick(&'static str),
    Random,
    Save,
    Delete,
}

/// 系统主题卡的单段文字排版, 超宽自动换行。
fn system_card_galley(
    ui: &egui::Ui,
    text: &str,
    token: TypeToken,
    color: egui::Color32,
    max_width: f32,
) -> std::sync::Arc<egui::Galley> {
    let mut format = text_format(token);
    format.color = color;
    let mut job = egui::text::LayoutJob::single_section(text.to_owned(), format);
    job.wrap.max_width = max_width;
    ui.painter().layout_job(job)
}

/// 系统主题卡(AppearanceScreen.kt SystemThemeCard): 左侧 56 方块内 AUTO_AWESOME 图标,
/// 右侧标题与说明, 选中时右端画勾。整卡可点, 返回这一帧是否被点击。
pub fn show_system_theme_card(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    selected: bool,
) -> bool {
    let title = resolve_string("theme_system");
    let description = resolve_string("theme_system_desc");
    let width = ui.available_width();
    let check_width = if selected { 40.0 } else { 0.0 };
    let text_max = (width - 32.0 - 56.0 - 16.0 - check_width).max(0.0);
    let title_galley = system_card_galley(
        ui,
        &title,
        TypeToken::TitleMedium,
        scheme.on_surface,
        text_max,
    );
    let description_galley = system_card_galley(
        ui,
        &description,
        TypeToken::BodySmall,
        scheme.on_surface_variant,
        text_max,
    );
    let title_height = title_galley.size().y;
    let text_height = title_height + 2.0 + description_galley.size().y;
    let height = 32.0 + 56.0f32.max(text_height);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, title.clone()));
    let corner = group_corner_dp(style);
    let fill = if selected {
        scheme.primary_container
    } else {
        scheme.surface_container
    };
    ui.painter().rect_filled(rect, corner, fill);
    let inner = rect.shrink(16.0);
    let block = egui::Rect::from_min_size(
        egui::pos2(inner.left(), inner.center().y - 28.0),
        egui::vec2(56.0, 56.0),
    );
    ui.painter()
        .rect_filled(block, corner, scheme.primary_container);
    paint_icon(
        ui.painter(),
        &icons::AUTO_AWESOME_OUTLINED,
        egui::Rect::from_center_size(block.center(), egui::vec2(28.0, 28.0)),
        scheme.on_primary_container,
    );
    let text_left = block.right() + 16.0;
    let text_top = inner.center().y - text_height / 2.0;
    ui.painter().galley(
        egui::pos2(text_left, text_top),
        title_galley,
        scheme.on_surface,
    );
    ui.painter().galley(
        egui::pos2(text_left, text_top + title_height + 2.0),
        description_galley,
        scheme.on_surface_variant,
    );
    if selected {
        paint_icon(
            ui.painter(),
            &icons::CHECK_OUTLINED,
            egui::Rect::from_center_size(
                egui::pos2(inner.right() - 12.0, inner.center().y),
                egui::vec2(24.0, 24.0),
            ),
            scheme.primary,
        );
    }
    response.clicked()
}

/// Two columns; presets, saved themes, then the unfilled new-theme cell.
pub fn show_grid(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    themes: &[CustomTheme],
    selected: &str,
    dark: bool,
) -> Option<GridAction> {
    let presets = palette::all();
    let keys: Vec<_> = presets.iter().map(|preset| preset.key).collect();
    let ids: Vec<_> = themes.iter().map(|theme| theme.id.as_str()).collect();
    let mut action = None;
    let width = ((ui.available_width() - 12.0) / 2.0).max(0.0);
    ui.spacing_mut().item_spacing.y = 12.0;
    for row in theme_grid_rows(&keys, &ids) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            for cell in row {
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(width, 112.0), egui::Sense::hover());
                match cell {
                    ThemeGridCell::Padding => {}
                    ThemeGridCell::NewTheme => {
                        let response = ui.interact(
                            rect,
                            egui::Id::unique("custom-theme-new"),
                            egui::Sense::click(),
                        );
                        response.widget_info(|| {
                            egui::WidgetInfo::labeled(
                                egui::Role::Button,
                                true,
                                resolve_string("theme_new"),
                            )
                        });
                        // Android: no card fill or visible label; 40dp dashed circle + 20dp plus.
                        let center = rect.center();
                        let color = scheme.on_surface;
                        for dash in 0..11 {
                            let start = dash as f32 * 11.0 / 19.25;
                            let points: Vec<_> = (0..=4)
                                .map(|step| {
                                    let angle = start + step as f32 / 4.0 * 6.0 / 19.25;
                                    center + egui::vec2(angle.cos(), angle.sin()) * 19.25
                                })
                                .collect();
                            ui.painter()
                                .add(egui::Shape::line(points, egui::Stroke::new(1.5, color)));
                        }
                        paint_icon(
                            ui.painter(),
                            &icons::ADD_OUTLINED,
                            egui::Rect::from_center_size(center, egui::vec2(20.0, 20.0)),
                            color,
                        );
                        if response.clicked() {
                            action = Some(GridAction::New);
                        }
                    }
                    ThemeGridCell::Preset(key) => {
                        let preset = presets
                            .iter()
                            .find(|preset| preset.key == key)
                            .expect("grid preset");
                        // 安卓 AppearanceScreen.kt:449: 深色界面的预设卡显示浅色色样, 浅色界面显示深色色样。
                        let colors = if dark { &preset.light } else { &preset.dark };
                        let name = resolve_string(&format!("theme_name_{key}"));
                        if theme_card(
                            ui,
                            rect,
                            scheme,
                            style,
                            ThemeCard {
                                key: &key,
                                name: &name,
                                colors,
                                selected: selected == key,
                                editable: false,
                            },
                        )
                        .0
                        {
                            action = Some(GridAction::Apply(key));
                        }
                    }
                    ThemeGridCell::Custom(id) => {
                        let theme = themes
                            .iter()
                            .find(|theme| theme.id == id)
                            .expect("grid custom theme");
                        let colors = CustomSchemeDeriver::derive(theme, dark);
                        let key = format!("{CUSTOM_KEY_PREFIX}{id}");
                        let name = if theme.name.trim().is_empty() {
                            resolve_string("theme_new")
                        } else {
                            theme.name.clone()
                        };
                        let (apply, edit) = theme_card(
                            ui,
                            rect,
                            scheme,
                            style,
                            ThemeCard {
                                key: &key,
                                name: &name,
                                colors: &colors,
                                selected: selected == key,
                                editable: true,
                            },
                        );
                        if edit {
                            action = Some(GridAction::Edit(id));
                        } else if apply {
                            action = Some(GridAction::Apply(key));
                        }
                    }
                }
            }
        });
    }
    action
}

struct ThemeCard<'a> {
    key: &'a str,
    name: &'a str,
    colors: &'a WakeUpColorScheme,
    selected: bool,
    editable: bool,
}

fn theme_card(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    card: ThemeCard<'_>,
) -> (bool, bool) {
    let ThemeCard {
        key,
        name,
        colors,
        selected,
        editable,
    } = card;
    let response = ui.interact(
        rect,
        egui::Id::unique(("theme-card", key)),
        egui::Sense::click(),
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    ui.painter().rect_filled(
        rect,
        group_corner_dp(style),
        if selected {
            scheme.primary_container
        } else {
            scheme.surface_container
        },
    );
    let content = rect.shrink(16.0);
    for (index, color) in [colors.primary, colors.secondary, colors.tertiary]
        .into_iter()
        .enumerate()
    {
        ui.painter().circle_filled(
            egui::pos2(
                content.left() + 14.0 + 32.0 * index as f32,
                content.top() + 24.0,
            ),
            14.0,
            color,
        );
    }
    let edit_clicked = if editable {
        let target = egui::Rect::from_min_size(
            egui::pos2(content.right() - 48.0, content.top()),
            egui::vec2(48.0, 48.0),
        );
        let edit = ui.interact(
            target,
            egui::Id::unique(("custom-theme-edit", key)),
            egui::Sense::click(),
        );
        edit.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::Role::Button,
                true,
                resolve_string("theme_custom_edit"),
            )
        });
        ui.painter()
            .circle_filled(target.center(), 18.0, scheme.surface_container_highest);
        paint_icon(
            ui.painter(),
            &icons::EDIT_OUTLINED,
            egui::Rect::from_center_size(target.center(), egui::vec2(18.0, 18.0)),
            scheme.on_surface_variant,
        );
        edit.clicked()
    } else {
        false
    };
    // User names are literal data, never resolve them as resource keys. Reserve the 20dp check slot.
    let mut format = text_format(TypeToken::TitleSmall);
    format.color = scheme.on_surface;
    let mut job = egui::text::LayoutJob::single_section(name.to_owned(), format);
    job.wrap.max_width = (content.width() - 28.0).max(0.0);
    job.wrap.max_rows = 1;
    let galley = ui.painter().layout_job(job);
    ui.painter().galley(
        egui::pos2(content.left(), content.top() + 60.0),
        galley,
        scheme.on_surface,
    );
    if selected {
        paint_icon(
            ui.painter(),
            &icons::CHECK_OUTLINED,
            egui::Rect::from_min_size(
                egui::pos2(content.right() - 20.0, content.top() + 60.0),
                egui::vec2(20.0, 20.0),
            ),
            scheme.primary,
        );
    }
    (response.clicked() && !edit_clicked, edit_clicked)
}

pub fn show_editor(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    draft: &mut CustomTheme,
    manual: &mut bool,
    editing: bool,
) -> Option<EditorAction> {
    let mut action = None;
    ui.spacing_mut().item_spacing.y = 12.0;
    filled_text_field(
        ui,
        scheme,
        &mut draft.name,
        FilledTextFieldOptions {
            label: Some(&resolve_string("theme_custom_name_label")),
            id_salt: Some("theme-name"),
            ..Default::default()
        },
    );
    settings_section_title(ui, scheme, style, "theme_editor_preview");
    draft_preview(ui, draft, scheme.background.r() < 128, style);
    let mut actions = |ui: &mut egui::Ui| {
        ui.spacing_mut().item_spacing.y = if style.is_glasmio() { 0.0 } else { 12.0 };
        for (index, (key, icon, kind)) in [
            (
                "theme_editor_from_seed",
                &icons::PALETTE_OUTLINED,
                EditorAction::Pick(ROLE_SEED_PRIMARY),
            ),
            (
                "theme_editor_random",
                &icons::AUTO_AWESOME_OUTLINED,
                EditorAction::Random,
            ),
            (
                "theme_editor_manual",
                &icons::TUNE_OUTLINED,
                EditorAction::Random,
            ),
        ]
        .into_iter()
        .enumerate()
        {
            if entry(
                ui,
                scheme,
                style,
                Entry {
                    key,
                    description: &format!("{key}_desc"),
                    icon: Some(icon),
                    swatch: None,
                    expanded: (index == 2).then_some(*manual),
                    separator: index > 0,
                },
            ) {
                if index == 2 {
                    *manual = !*manual;
                } else {
                    action = Some(kind);
                }
            }
        }
    };
    if style.is_glasmio() {
        group(ui, scheme, style, &mut actions);
    } else {
        actions(ui);
    }
    show_roles_body(ui, style, *manual, |ui| {
        let mut roles = |ui: &mut egui::Ui| {
            ui.spacing_mut().item_spacing.y = if style.is_glasmio() { 0.0 } else { 12.0 };
            for (index, (role, hex)) in [
                (ROLE_PRIMARY, draft.primary.clone()),
                (ROLE_SECONDARY, draft.secondary.clone()),
                (ROLE_TERTIARY, draft.tertiary.clone()),
                (
                    ROLE_SURFACE,
                    surface_preview_hex(draft.surface_hue, draft.surface_chroma),
                ),
            ]
            .into_iter()
            .enumerate()
            {
                let key = format!("theme_role_{role}");
                let color = CustomSchemeDeriver::parse_hex(&hex).unwrap_or(scheme.surface_variant);
                if entry(
                    ui,
                    scheme,
                    style,
                    Entry {
                        key: &key,
                        description: &format!("{key}_desc"),
                        icon: None,
                        swatch: Some(color),
                        expanded: None,
                        separator: index > 0,
                    },
                ) {
                    action = Some(EditorAction::Pick(role));
                }
            }
        };
        if style.is_glasmio() {
            group(ui, scheme, style, &mut roles);
        } else {
            roles(ui);
        }
    });
    if action_button(ui, scheme.primary, scheme.on_primary, style, "save") {
        action = Some(EditorAction::Save);
    }
    if editing
        && action_button(
            ui,
            scheme.error_container,
            scheme.on_error_container,
            style,
            "delete",
        )
    {
        action = Some(EditorAction::Delete);
    }
    action
}

#[derive(Clone)]
struct RoleMotion {
    spring: sleepy_glass::physics::SpringState,
    height: f32,
}

fn show_roles_body(
    ui: &mut egui::Ui,
    style: SettingsStyle,
    open: bool,
    content: impl FnOnce(&mut egui::Ui),
) {
    let id = ui.make_persistent_id("theme-roles");
    let card_style = CardStyle::resolve(style);
    let Some(params) = accordion_spring(card_style) else {
        let mut collapse =
            egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, false);
        collapse.set_open(open);
        collapse.show_body_unindented(ui, content);
        return;
    };
    let mut motion = ui
        .ctx()
        .data_mut(|data| data.get_temp::<RoleMotion>(id))
        .unwrap_or(RoleMotion {
            spring: sleepy_glass::physics::SpringState::new(0.0),
            height: 0.0,
        });
    let target = if open { 1.0 } else { 0.0 };
    let animate = ui.style().animation_time > 0.0;
    if !animate {
        motion.spring = sleepy_glass::physics::SpringState::new(target);
    } else {
        if motion.spring.target != target {
            let spring = sleepy_glass::physics::SpringDescription::with_damping_ratio(
                1.0,
                params.stiffness as f64,
                params.damping_ratio as f64,
            )
            .expect("accordion constants");
            motion.spring.spring_to(target, spring);
        }
        motion
            .spring
            .tick_delta(ui.input(|input| input.stable_dt) as f64);
    }
    let openness = motion.spring.value.clamp(0.0, 1.0);
    let alpha = if animate {
        ui.ctx().animate_bool_with_time(
            id.with("fade"),
            open,
            accordion_effects_duration_ms(card_style).unwrap_or(180) as f32 / 1000.0,
        )
    } else {
        target
    };
    if open || openness > 0.0 {
        let top = ui.cursor().min;
        let width = ui.available_width();
        let mut child = ui.new_child(egui::UiBuilder::new().id_salt(id).max_rect(
            egui::Rect::from_min_size(top, egui::vec2(width, f32::INFINITY)),
        ));
        let measured = motion.height > 0.0;
        let clip_height = if animate {
            motion.height * openness
        } else {
            f32::INFINITY
        };
        child.set_clip_rect(ui.clip_rect().intersect(egui::Rect::from_min_size(
            top,
            egui::vec2(width, clip_height),
        )));
        if !measured && animate {
            child.set_invisible();
        }
        child.multiply_opacity(alpha);
        content(&mut child);
        motion.height = child.min_size().y;
        ui.allocate_space(egui::vec2(width, motion.height * openness));
        if !measured {
            ui.ctx().request_repaint();
        }
    }
    if motion.spring.is_running {
        ui.ctx().request_repaint();
    }
    ui.ctx().data_mut(|data| data.insert_temp(id, motion));
}

fn group(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    content: impl FnOnce(&mut egui::Ui),
) {
    egui::Frame::new()
        .fill(scheme.surface_container)
        .corner_radius(group_corner_dp(style))
        .show(ui, content);
}

struct Entry<'a> {
    key: &'a str,
    description: &'a str,
    icon: Option<&'a Icon>,
    swatch: Option<egui::Color32>,
    expanded: Option<bool>,
    separator: bool,
}

fn entry(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    entry: Entry<'_>,
) -> bool {
    let Entry {
        key,
        description,
        icon,
        swatch,
        expanded,
        separator,
    } = entry;
    let glass = style.is_glasmio();
    let leading = if icon.is_some() {
        if glass {
            22.0
        } else {
            40.0
        }
    } else {
        0.0
    };
    let trailing = if swatch.is_some() {
        32.0
    } else if expanded.is_some() || glass {
        24.0
    } else {
        0.0
    };
    let text_width = (ui.available_width()
        - 32.0
        - leading
        - trailing
        - if leading > 0.0 { 12.0 } else { 0.0 }
        - if trailing > 0.0 { 12.0 } else { 0.0 })
    .max(0.0);
    let title = styled_wrapped_galley(
        ui,
        key,
        TypeToken::TitleSmall,
        scheme.on_surface,
        text_width,
    );
    let subtitle = styled_wrapped_galley(
        ui,
        description,
        TypeToken::BodySmall,
        scheme.on_surface_variant,
        text_width,
    );
    let pad_y = if swatch.is_some() { 10.0 } else { 16.0 };
    let height = (title.size().y + 4.0 + subtitle.size().y)
        .max(leading)
        .max(trailing)
        + pad_y * 2.0;
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), height),
        egui::Sense::hover(),
    );
    let response = ui.interact(
        rect,
        egui::Id::unique(("theme-entry", key)),
        egui::Sense::click(),
    );
    response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, resolve_string(key)));
    if !glass {
        ui.painter().rect_filled(
            rect,
            if swatch.is_some() {
                12
            } else {
                card_corner_dp(CardStyle::resolve(style)) as u8
            },
            scheme.surface_container,
        );
    } else if separator {
        ui.painter().line_segment(
            [
                rect.left_top() + egui::vec2(16.0, 0.0),
                rect.right_top() - egui::vec2(16.0, 0.0),
            ],
            egui::Stroke::new(
                1.0,
                mine_separator_color(scheme, style, scheme.background.r() < 128),
            ),
        );
    }
    let left = rect.left() + 16.0;
    if let Some(icon) = icon {
        paint_icon(
            ui.painter(),
            icon,
            egui::Rect::from_center_size(
                egui::pos2(left + leading / 2.0, rect.center().y),
                egui::Vec2::splat(if glass { 22.0 } else { 24.0 }),
            ),
            scheme.primary,
        );
    }
    let text_top = rect.center().y - (title.size().y + 4.0 + subtitle.size().y) / 2.0;
    let text_left = left + if leading > 0.0 { leading + 12.0 } else { 0.0 };
    let sub_y = text_top + title.size().y + 4.0;
    ui.painter()
        .galley(egui::pos2(text_left, text_top), title, scheme.on_surface);
    ui.painter().galley(
        egui::pos2(text_left, sub_y),
        subtitle,
        scheme.on_surface_variant,
    );
    let center = egui::pos2(rect.right() - 16.0 - trailing / 2.0, rect.center().y);
    if let Some(color) = swatch {
        ui.painter().circle_filled(center, 16.0, color);
    } else if trailing > 0.0 {
        let icon = match expanded {
            Some(true) => &icons::KEYBOARD_ARROW_UP_ROUNDED,
            Some(false) => &icons::KEYBOARD_ARROW_DOWN_ROUNDED,
            None => &icons::KEYBOARD_ARROW_RIGHT_ROUNDED,
        };
        paint_icon(
            ui.painter(),
            icon,
            egui::Rect::from_center_size(
                center,
                egui::Vec2::splat(if glass { 17.0 } else { 24.0 }),
            ),
            scheme.on_surface_variant,
        );
    }
    response.clicked()
}

pub fn action_button(
    ui: &mut egui::Ui,
    fill: egui::Color32,
    text_color: egui::Color32,
    style: SettingsStyle,
    key: &str,
) -> bool {
    let mut format = text_format(TypeToken::TitleMedium);
    format.color = text_color;
    let label = egui::text::LayoutJob::single_section(resolve_string(key), format);
    ui.add_sized(
        egui::vec2(ui.available_width(), 48.0),
        egui::Button::new(label)
            .fill(fill)
            .stroke(egui::Stroke::NONE)
            .corner_radius(if style.liquid_glass { 24 } else { 20 }),
    )
    .clicked()
}

fn draft_preview(ui: &mut egui::Ui, draft: &CustomTheme, dark: bool, style: SettingsStyle) {
    let colors = CustomSchemeDeriver::derive(draft, dark);
    egui::Frame::new()
        .fill(colors.surface)
        .corner_radius(card_corner_dp(CardStyle::resolve(style)) as u8)
        .show(ui, |ui| {
            egui::Frame::new()
                .fill(colors.surface_container)
                .inner_margin(egui::Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        let (rect, _) =
                            ui.allocate_exact_size(egui::Vec2::splat(10.0), egui::Sense::hover());
                        ui.painter()
                            .circle_filled(rect.center(), 5.0, colors.primary);
                        styled_label(
                            ui,
                            "theme_editor_preview",
                            TypeToken::LabelLarge,
                            colors.on_surface,
                        );
                    });
                });
            egui::Frame::new().inner_margin(12).show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 8.0;
                egui::Frame::new()
                    .fill(colors.primary)
                    .corner_radius(50)
                    .inner_margin(egui::Margin::symmetric(12, 4))
                    .show(ui, |ui| {
                        styled_label(
                            ui,
                            &resolve_string("schedule_week_prefix").replace("%1$d", "8"),
                            TypeToken::LabelMedium,
                            colors.on_primary,
                        );
                    });
                egui::Frame::new()
                    .fill(colors.secondary_container)
                    .corner_radius(12)
                    .inner_margin(10)
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        styled_label(
                            ui,
                            "theme_editor_preview_card_title",
                            TypeToken::TitleSmall,
                            colors.on_secondary_container,
                        );
                        ui.horizontal(|ui| {
                            egui::Frame::new()
                                .fill(colors.tertiary)
                                .corner_radius(50)
                                .inner_margin(egui::Margin::symmetric(8, 1))
                                .show(ui, |ui| {
                                    styled_label(
                                        ui,
                                        "1-2",
                                        TypeToken::LabelSmall,
                                        colors.on_tertiary,
                                    );
                                });
                            styled_label(
                                ui,
                                "theme_editor_preview_card_room",
                                TypeToken::BodySmall,
                                colors.on_secondary_container,
                            );
                        });
                    });
            });
        });
}
