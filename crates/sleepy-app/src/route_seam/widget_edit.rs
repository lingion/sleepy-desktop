//! WidgetEditScreen.kt:24–107。实例设置随悬浮窗生存，别名偏好由所有实例共享。
use std::collections::{BTreeMap, HashMap};

use chrono::{Datelike, NaiveDate};
use sleepy_app::host::float_runtime::FloatWidgetInstance;
use sleepy_app::render::dialog_actions::{
    show_dialog_actions, DialogActionChoice, DialogActionSpec,
};
use sleepy_app::render::dialog_shell::{
    dialog_body_label, dismiss_requested, themed_dialog, with_dialog_theme,
};
use sleepy_app::render::edit_paint::{show_color_picker, CourseEditAction};
use sleepy_app::render::strings::resolve_string_locale;
use sleepy_app::render::subpage_shell::content_horizontal_inset_dp;
use sleepy_app::screens::edit::color_picker::ColorPickerState;
use sleepy_app::screens::mine::settings::layout::{SettingsStyle, CARD_GAP_DP};
use sleepy_app::screens::widgets::edit::{
    add_custom_color_effects, appearance_store, build_edit_sections, build_edit_state,
    remove_custom_color_effects, scroll_confirm, EditAppearancePreview, EditPreviewData,
    EditReloadInputs, EditState, ScrollConfirmDecision, ScrollToggleDecision,
};
use sleepy_app::screens::widgets::settings::{self, BehaviorToggleKind};
use sleepy_app::screens::widgets::ui::{
    show_behavior_settings, show_edit_page, show_widget_delete_row, EditPaintAction,
};
use sleepy_app::theme::palette::WakeUpColorScheme;
use sleepy_app::widgets::appearance::format_rgb_hex;
use sleepy_app::widgets::cores::{compact_window, edit::display_binding, scroll};
use sleepy_app::widgets::geometry::compact_window_dates;
use sleepy_app::widgets::instance_data::{WidgetFormModels, WidgetWeekSource};
use sleepy_app::widgets::models::DayData;
use sleepy_app::widgets::today_nav::PrefValue;
use sleepy_app::widgets::wide_layout::{wide_settings_remove, wide_settings_write};
use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs};

use crate::{ShellApp, Subpage};

#[derive(Default)]
pub(crate) struct WidgetEdits {
    // 未编辑时沿用创建请求。显式选择默认课表后，None 必须覆盖创建时的绑定。
    pub(super) bindings: HashMap<i32, Option<i64>>,
    pub(crate) scroll: HashMap<String, bool>,
    pub(super) compact: HashMap<String, bool>,
    pub(super) wide: HashMap<String, String>,
    pub(super) appearance: BTreeMap<String, PrefValue>,
    active: Option<EditState>,
    pub(crate) confirming: bool,
    /// 自定义取色弹窗状态(:391-401 showColorPicker); 离开编辑页或换一个小组件时清掉。
    color_picker: Option<ColorPickerState>,
    /// 外观区预览数据缓存: 打开编辑页/绑定课表/别名改变时才重新装配一次,
    /// 不随外观滑杆/色块改动而重建(外观改动只在绘制时现织, 见 paint())。
    preview: Option<EditPreviewData>,
    /// 置位后下一次 paint() 重新装配一次 preview, 随即清掉; open()/BindTable/
    /// SetAlias 置位, 取代给 open/dispatch 都加 ui/ctx 参数的改法。
    preview_dirty: bool,
}

impl WidgetEdits {
    /// 让下一次编辑页绘制重新装配预览，不暴露缓存状态的写权限。
    pub(super) fn mark_preview_dirty(&mut self) {
        self.preview_dirty = true;
    }

    #[cfg(test)]
    pub(super) fn is_preview_dirty(&self) -> bool {
        self.preview_dirty
    }

    pub(crate) fn binding(&self, instance: &FloatWidgetInstance) -> Option<i64> {
        self.bindings
            .get(&instance.widget_id)
            .copied()
            .unwrap_or(instance.request.binding_table_id)
    }

    pub(crate) fn remove(&mut self, id: i32) {
        self.bindings.remove(&id);
        scroll::delete(&mut self.scroll, id);
        compact_window::delete(&mut self.compact, id);
        wide_settings_remove(&mut self.wide, id);
        appearance_store::remove(&mut self.appearance, id);
        if self
            .active
            .as_ref()
            .is_some_and(|state| state.widget_id == id)
        {
            self.active = None;
            self.confirming = false;
            self.color_picker = None;
            self.preview = None;
            self.preview_dirty = false;
        }
    }

    /// 返回时先关最上层弹窗: 取色弹窗, 其次滚动确认。
    pub(crate) fn cancel_confirmation(&mut self) -> bool {
        self.color_picker.take().is_some() || std::mem::take(&mut self.confirming)
    }

    pub(crate) fn apply_to_forms(
        &self,
        instance: &FloatWidgetInstance,
        source: &WidgetWeekSource,
        forms: &mut WidgetFormModels,
        today: NaiveDate,
        prefs: &AppPrefs<JsonFilePrefs>,
    ) {
        let id = instance.widget_id;
        let appearance = appearance_store::read(&self.appearance, id);
        forms.today.appearance = Some(appearance.clone());
        forms.two_day.appearance = Some(appearance.clone());
        forms.week.appearance = Some(appearance);
        if !compact_window::applies_to(Some(instance.request.receiver_name)) {
            forms.week.compact_window = forms.week.days.clone();
            return;
        }
        let first = compact_window::resolve(
            compact_window::read(&self.compact, id),
            prefs.is_compact_window_today_first(),
        );
        let mut is_grey = sleepy_app::host::float_runtime::day_grey_checker(source, prefs);
        forms.week.compact_window =
            compact_window_dates(today, first, source.resolved_today(today))
                .into_iter()
                .map(|date| {
                    let mut day = DayData::new(
                        date,
                        date.weekday().number_from_monday() as i32,
                        source.compact_courses_on(date),
                        source.table_for(date).time_json,
                    );
                    day.is_grey = is_grey(date);
                    day
                })
                .collect();
    }
}

pub(crate) fn open(app: &mut ShellApp, id: i32) {
    let Some(instance) = app
        .float_widgets
        .instances()
        .iter()
        .find(|i| i.widget_id == id)
    else {
        return;
    };
    let mut course_counts = HashMap::new();
    for course in app.repo.get_all_courses() {
        *course_counts.entry(course.table_id).or_default() += 1;
    }
    let edits = &mut app.widget_edits;
    edits.confirming = false;
    edits.color_picker = None;
    edits.preview_dirty = true;
    edits.active = Some(build_edit_state(&EditReloadInputs {
        widget_id: id,
        tables: app
            .repo
            .get_all_tables()
            .into_iter()
            .map(|t| (t.id, t.name))
            .collect(),
        course_counts,
        raw_binding: edits.binding(instance),
        prefs: AppPrefs::new(app.repo.prefs().store().clone()),
        scroll_raw: edits.scroll.clone(),
        compact_raw: edits.compact.clone(),
        wide_raw: edits.wide.clone(),
        appearance_raw: edits.appearance.clone(),
        receiver_class_name: Some(instance.request.receiver_name.to_owned()),
        configure_class_name: None,
    }));
    app.push_subpage(Subpage::WidgetEdit(id));
}

fn dispatch(app: &mut ShellApp, id: i32, action: EditPaintAction) {
    let edits = &mut app.widget_edits;
    let Some(state) = edits.active.as_mut().filter(|state| state.widget_id == id) else {
        return;
    };
    match action {
        EditPaintAction::BindTable(table) => {
            state.current_binding = display_binding(table);
            edits.bindings.insert(id, state.current_binding);
            edits.preview_dirty = true;
        }
        EditPaintAction::SetAlias(value) => {
            app.repo.prefs_mut().set_widget_use_alias(value);
            state.use_alias = value;
            edits.preview_dirty = true;
        }
        EditPaintAction::SetCompactTodayFirst(value) => {
            compact_window::write(&mut edits.compact, id, value);
            state.compact_today_first = value;
        }
        EditPaintAction::WideSettings(settings) => {
            // 宽网格方向由接收器决定，实例只存标签侧位。
            state.wide_grid_settings.label_side = settings.label_side;
            wide_settings_write(&mut edits.wide, id, state.wide_grid_settings);
        }
        EditPaintAction::SetAppearance(value) => {
            appearance_store::write(&mut edits.appearance, id, &value);
            state.appearance = appearance_store::read(&edits.appearance, id);
        }
        EditPaintAction::Scroll(ScrollToggleDecision::ShowConfirm) => {
            edits.confirming = true;
            return;
        }
        EditPaintAction::Scroll(ScrollToggleDecision::Write(value)) => {
            scroll::write(&mut edits.scroll, id, value);
            state.scroll_enabled = value;
        }
        EditPaintAction::OpenColorPicker => {
            // 无主题可用的兜底路径(直调 dispatch, 如测试): 取当前底色, 缺省交给
            // ColorPickerState::new 自身的解析失败回落(:63-69 → 0xFF6750A4)。
            // paint() 正常路径在调用本函数前已用 scheme.surface 截获同一动作,
            // 本分支不会在真实绘制帧里触发。
            let initial = state
                .appearance
                .background_color_hex
                .clone()
                .unwrap_or_default();
            edits.color_picker = Some(ColorPickerState::new(&initial));
            return;
        }
        EditPaintAction::RemoveCustomColor(hex) => {
            let Some(effects) = remove_custom_color_effects(state, &hex) else {
                return;
            };
            appearance_store::remove_custom_color(&mut edits.appearance, &hex);
            if effects.appearance_write {
                appearance_store::write(&mut edits.appearance, id, &effects.appearance);
            }
            state.custom_background_colors = effects.custom_colors;
            state.appearance = appearance_store::read(&edits.appearance, id);
        }
    }
    app.pipeline.request_widgets_refresh();
}

/// 外观区预览数据装配(WidgetWeekDataLoader + 各族 loadDataSync 单点消费,
/// 与悬浮小窗 paint_float_widgets 同一管线, 只是单实例、不开视口)。只在
/// 调用方判定 preview_dirty 时跑一次, 不随每帧重读库。宽网格两族
/// (WeekGridVertical/WeekGridHorizontal) 与其余族同一条装配路径,
/// 不再提前跳出: 画廊/悬浮小窗画宽网格读的周数据同一份, WideGrid
/// 分区用这里产出的 preview 画真实预览(状态判定见
/// screens::widgets::edit::wide_preview_status_for)。
fn rebuild_edit_preview(app: &mut ShellApp, scheme: &WakeUpColorScheme, dark: bool, id: i32) {
    let Some(state) = app
        .widget_edits
        .active
        .as_ref()
        .filter(|s| s.widget_id == id)
    else {
        app.widget_edits.preview = None;
        return;
    };
    let Some(family) = state
        .receiver_simple_name
        .as_deref()
        .and_then(sleepy_app::host::float_runtime::family_for_receiver)
    else {
        app.widget_edits.preview = None;
        return;
    };
    let Some(instance) = app
        .float_widgets
        .instances()
        .iter()
        .find(|i| i.widget_id == id)
        .cloned()
    else {
        app.widget_edits.preview = None;
        return;
    };
    let tables = app.repo.get_all_tables();
    let all_courses = app.repo.get_all_courses();
    let table = state
        .current_binding
        .and_then(|tid| tables.iter().find(|t| t.id == tid).cloned())
        .or_else(|| {
            sleepy_app::widgets::instance_data::select_current_table(
                &tables,
                &all_courses,
                app.repo.prefs().get_current_table_id(),
            )
            .cloned()
        });
    let now_dt = app.data_now();
    let today = now_dt.date();
    let now_min = Some(
        now_dt
            .time()
            .format("%H")
            .to_string()
            .parse::<i32>()
            .unwrap_or(0)
            * 60
            + now_dt
                .time()
                .format("%M")
                .to_string()
                .parse::<i32>()
                .unwrap_or(0),
    );
    let courses = table
        .as_ref()
        .map(|t| app.repo.get_courses(t.id))
        .unwrap_or_default();
    let enabled = sleepy_app::widgets::instance_data::nearest_busy_enabled_for_family(
        app.repo.prefs(),
        family,
    );
    let trigger = if app.repo.prefs().is_nearest_busy_day_empty_day_trigger() {
        sleepy_app::widgets::week_display::NearestBusyDayTrigger::EmptyDay
    } else {
        sleepy_app::widgets::week_display::NearestBusyDayTrigger::AfterClasses
    };
    let source = table.map(|t| {
        let transfers = app.repo.prefs_mut().get_holiday_transfers(t.id);
        let period_table = t.period_table_id.and_then(|pid| app.repo.get_period(pid));
        let t = t.hydrated_with(period_table.as_ref(), today);
        let display = sleepy_app::widgets::week_display::resolve(
            &t.start_date,
            t.max_week,
            now_dt,
            &courses,
            &t.time_json,
            enabled,
            &transfers,
            trigger,
        );
        WidgetWeekSource {
            table: t,
            courses: courses.clone(),
            display,
            transfers,
            period_table,
        }
    });
    let mut forms = sleepy_app::host::float_runtime::edit_preview_forms(
        source.as_ref(),
        family,
        now_dt,
        app.repo.prefs(),
        dark,
    );
    if let Some(source) = source.as_ref() {
        app.widget_edits
            .apply_to_forms(&instance, source, &mut forms, today, app.repo.prefs());
    } else {
        let appearance = appearance_store::read(&app.widget_edits.appearance, id);
        forms.today.appearance = Some(appearance.clone());
        forms.two_day.appearance = Some(appearance.clone());
        forms.week.appearance = Some(appearance);
    }

    let neutral = crate::course_neutral_argb(scheme);
    let colorless = app.repo.prefs().is_widget_colorless();
    let hue_map: HashMap<String, f32> = {
        let mut dao = sleepy_app::host::repo::SqlCourseColorDao::new(app.repo.connection());
        sleepy_app::theme::course_color::CourseColorDao::get_hue_map(
            &mut dao,
            sleepy_core::model::CourseColor::GLOBAL_TABLE_KEY,
        )
        .into_iter()
        .collect()
    };
    let mut group_rows: HashMap<String, Vec<sleepy_core::model::Course>> = HashMap::new();
    for course in &courses {
        group_rows
            .entry(course.group_id.clone())
            .or_default()
            .push(course.clone());
    }
    let mut cache = sleepy_app::theme::course_color::CourseColorCache::new();
    let mut colors: HashMap<i64, u32> = HashMap::new();
    for course in &courses {
        let rows = group_rows
            .get(&course.group_id)
            .map(|v| v.as_slice())
            .unwrap_or(&[]);
        let hue = hue_map.get(&course.group_id).copied();
        let color = sleepy_app::theme::course_color::pick_course_color_int_with_group_rows(
            course, rows, dark, neutral, colorless, hue, &mut cache,
        );
        colors.insert(course.id, color);
    }
    // WidgetAppearancePreview 的样例仅存于预览，固定颜色与安卓样例逐字一致。
    for course in forms
        .today
        .courses
        .iter()
        .chain(forms.two_day.days.iter().flat_map(|day| day.courses.iter()))
        .filter(|c| c.table_id == -1)
    {
        if let Ok(color) = u32::from_str_radix(course.color.trim_start_matches('#'), 16) {
            colors.insert(course.id, color);
        }
    }

    app.widget_edits.preview = Some(EditPreviewData {
        family,
        today: forms.today,
        two_day: forms.two_day,
        week: forms.week,
        resolved_today: today,
        now_min,
        colors,
        neutral,
    });
}

/// 行为开关落库; 小窗下一帧读到新值。
fn apply_behavior(app: &mut ShellApp, id: i32, kind: BehaviorToggleKind, value: bool) {
    let mut next = settings::read(&app.float_widget_settings, id);
    match kind {
        BehaviorToggleKind::AlwaysOnTop => next.always_on_top = value,
        BehaviorToggleKind::ClickThrough => next.click_through = value,
        BehaviorToggleKind::PositionLocked => next.position_locked = value,
    }
    settings::write(&mut app.float_widget_settings, id, &next);
}

/// 从编辑页删除小窗, 并退回上一页。
fn delete_widget(app: &mut ShellApp, id: i32) {
    app.remove_float_widget(id);
    app.close_subpage();
}

pub(crate) fn paint(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    settings_style: SettingsStyle,
    id: i32,
) {
    if app.subpages.last() != Some(&Subpage::WidgetEdit(id)) {
        app.widget_edits.color_picker = None;
        return;
    }
    let active_matches = app
        .widget_edits
        .active
        .as_ref()
        .is_some_and(|s| s.widget_id == id);
    if !active_matches {
        app.widget_edits.color_picker = None;
        app.close_subpage();
        return;
    }
    if app.widget_edits.preview_dirty {
        let dark = ui.ctx().global_style().visuals.dark_mode;
        rebuild_edit_preview(app, scheme, dark, id);
        app.widget_edits.preview_dirty = false;
    }
    let Some(state) = app
        .widget_edits
        .active
        .as_ref()
        .filter(|s| s.widget_id == id)
    else {
        app.widget_edits.color_picker = None;
        app.close_subpage();
        return;
    };
    let sections = build_edit_sections(state.receiver_simple_name.as_deref());
    let picker_fallback_hex = state.appearance.background_color_hex.clone();
    let preview_view = app.widget_edits.preview.as_ref().map(|p| {
        let (today, two_day, week) = p.with_appearance(&state.appearance);
        EditAppearancePreview {
            prefs: app.repo.prefs().store(),
            family: p.family,
            today,
            two_day,
            week,
            resolved_today: p.resolved_today,
            now_min: p.now_min,
            colors: p.colors.clone(),
            neutral: p.neutral,
        }
    });
    if let Some(action) = show_edit_page(
        ui,
        scheme,
        settings_style,
        state,
        &sections,
        preview_view.as_ref(),
    ) {
        if matches!(action, EditPaintAction::OpenColorPicker) {
            let initial = picker_fallback_hex.unwrap_or_else(|| {
                let s = scheme.surface;
                let argb = ((s.r() as u32) << 16) | ((s.g() as u32) << 8) | (s.b() as u32);
                format_rgb_hex(argb)
            });
            app.widget_edits.color_picker = Some(ColorPickerState::new(&initial));
        } else {
            dispatch(app, id, action);
        }
        ui.ctx().request_repaint();
    }
    // 桌面新增: 悬浮小窗行为开关与删除入口, 接在安卓各分区之后。
    let behavior = settings::read(&app.float_widget_settings, id);
    let gap = CARD_GAP_DP - ui.spacing().item_spacing.y;
    ui.add_space(gap);
    let (toggled, delete) = egui::Frame::new()
        .inner_margin(content_horizontal_inset_dp())
        .show(ui, |ui| {
            let toggled = show_behavior_settings(ui, scheme, settings_style, &behavior);
            ui.add_space(gap);
            (toggled, show_widget_delete_row(ui, scheme, settings_style))
        })
        .inner;
    if let Some((kind, value)) = toggled {
        apply_behavior(app, id, kind, value);
        ui.ctx().request_repaint();
    }
    if delete {
        delete_widget(app, id);
        ui.ctx().request_repaint();
        return;
    }
    if app.widget_edits.confirming {
        let locale = app.repo.prefs().get_language();
        let label = |key| resolve_string_locale(key, &locale);
        let theme = app.dialog_theme(ui.ctx());
        let (response, choice) = themed_dialog(
            ui.ctx(),
            scheme,
            theme,
            egui::Id::unique(("widget_scroll", id)),
            &label("widget_scroll_dialog_title"),
            |ui, _| {
                dialog_body_label(
                    ui,
                    theme.style,
                    &label("widget_scroll_dialog_body"),
                    scheme.on_surface_variant,
                );
            },
            |ui, width, ()| {
                show_dialog_actions(
                    ui,
                    scheme,
                    &DialogActionSpec {
                        dismiss: Some(&label("widget_scroll_dialog_cancel")),
                        third: None,
                        confirm: &label("widget_scroll_dialog_confirm"),
                        destructive: false,
                        third_destructive: false,
                    },
                    width,
                )
            },
        );
        if choice.is_some() || dismiss_requested(&response) {
            app.widget_edits.cancel_confirmation();
            let confirmed = choice == Some(DialogActionChoice::Confirm);
            if let ScrollConfirmDecision::Write(value) = scroll_confirm(confirmed) {
                dispatch(
                    app,
                    id,
                    EditPaintAction::Scroll(ScrollToggleDecision::Write(value)),
                );
            }
            ui.ctx().request_repaint();
        }
    }
    if let Some(mut picker) = app.widget_edits.color_picker.take() {
        let locale = app.repo.prefs().get_language();
        let title = resolve_string_locale("widget_background_color_custom", &locale);
        let ctx = ui.ctx().clone();
        let theme = app.dialog_theme(&ctx);
        let picked = with_dialog_theme(&ctx, theme, || {
            show_color_picker(ui, scheme, &mut picker, &title)
        });
        match picked {
            Some(CourseEditAction::PickerConfirm) => {
                let hex = picker.current_hex();
                if apply_custom_color_pick(app, id, &hex) {
                    app.pipeline.request_widgets_refresh();
                }
                ui.ctx().request_repaint();
            }
            Some(CourseEditAction::PickerCancel) => {
                ui.ctx().request_repaint();
            }
            _ => {
                app.widget_edits.color_picker = Some(picker);
            }
        }
    }
}

/// 取色确认落库(ColorPickerDialog.onConfirm → onAddCustomBackgroundColor):
/// add_custom_color_effects 早退(normalize 失败) → false, 否则列表+外观都写回。
fn apply_custom_color_pick(app: &mut ShellApp, id: i32, hex: &str) -> bool {
    let edits = &mut app.widget_edits;
    let Some(state) = edits.active.as_mut().filter(|s| s.widget_id == id) else {
        return false;
    };
    let Some(effects) = add_custom_color_effects(state, hex) else {
        return false;
    };
    appearance_store::add_custom_color(&mut edits.appearance, hex);
    appearance_store::write(&mut edits.appearance, id, &effects.appearance);
    state.custom_background_colors = effects.custom_colors;
    state.appearance = appearance_store::read(&edits.appearance, id);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::route_seam::widget_management;
    use sleepy_app::screens::widgets::create::build_create_request;
    use sleepy_app::screens::widgets::edit::EditSection;
    use sleepy_app::screens::widgets::management::ManagementAction;
    use sleepy_app::screens::widgets::settings::DesktopWidgetSettings;
    use sleepy_app::widgets::forms::all_widget_variants;
    use sleepy_app::widgets::geometry::WeekGridWideLabelSide;

    fn fixture(receiver: &str) -> (ShellApp, i32, i32) {
        let mut app = ShellApp::new(AppPrefs::new(JsonFilePrefs::in_memory()), None, None).unwrap();
        app.push_subpage(Subpage::WidgetManagement);
        let variant = all_widget_variants()
            .iter()
            .find(|v| v.receiver_name == receiver)
            .unwrap();
        let request = build_create_request(variant, Some(7)).unwrap();
        let first = app.float_widgets.register(request.clone());
        let second = app.float_widgets.register(request);
        (app, first, second)
    }

    #[test]
    fn management_opens_second_instance_and_returns_to_list() {
        let (mut app, first, second) = fixture("WeekListSmallWidgetReceiver");
        widget_management::dispatch(&mut app, ManagementAction::None);
        widget_management::dispatch(&mut app, ManagementAction::OpenEdit(-1));
        assert_eq!(app.subpages, [Subpage::WidgetManagement]);
        widget_management::dispatch(&mut app, ManagementAction::OpenGallery);
        assert_eq!(app.subpages.last(), Some(&Subpage::WidgetGallery));
        app.close_subpage();
        widget_management::dispatch(&mut app, ManagementAction::OpenEdit(second));
        assert_eq!(app.subpages.last(), Some(&Subpage::WidgetEdit(second)));
        let state = app.widget_edits.active.as_ref().unwrap();
        assert_eq!(state.widget_id, second);
        use EditSection::*;
        assert_eq!(
            build_edit_sections(state.receiver_simple_name.as_deref()),
            [Appearance, Schedule, Alias, Compact, Scroll]
        );
        let mut appearance = state.appearance.clone();
        appearance.opacity = 42;
        let before = app.pipeline.refresh_widgets_requests();
        dispatch(&mut app, first, EditPaintAction::BindTable(Some(9)));
        dispatch(&mut app, second, EditPaintAction::BindTable(None));
        dispatch(
            &mut app,
            second,
            EditPaintAction::SetCompactTodayFirst(false),
        );
        dispatch(&mut app, second, EditPaintAction::SetAppearance(appearance));
        dispatch(&mut app, second, EditPaintAction::SetAlias(true));
        assert_eq!(app.pipeline.refresh_widgets_requests(), before + 4);
        assert!(app.handle_subpage_esc());
        assert_eq!(app.subpages, [Subpage::WidgetManagement]);
        open(&mut app, first);
        let other = app.widget_edits.active.as_ref().unwrap();
        assert_eq!(other.current_binding, Some(7));
        assert!(other.compact_today_first && other.use_alias);
        assert_eq!(other.appearance.opacity, 100);
        app.close_subpage();
        open(&mut app, second);
        let restored = app.widget_edits.active.as_ref().unwrap();
        assert_eq!(restored.current_binding, None);
        assert!(!restored.compact_today_first);
        assert_eq!(restored.appearance.opacity, 42);
        dispatch(&mut app, second, EditPaintAction::BindTable(Some(11)));
        assert_eq!(
            app.widget_edits.binding(&app.float_widgets.instances()[1]),
            Some(11)
        );
    }

    #[test]
    fn escape_dismisses_scroll_confirmation_without_writing() {
        let (mut app, _, id) = fixture("TodayWidgetReceiver");
        open(&mut app, id);
        let before = app.pipeline.refresh_widgets_requests();
        dispatch(
            &mut app,
            id,
            EditPaintAction::Scroll(ScrollToggleDecision::ShowConfirm),
        );
        assert!(app.handle_subpage_esc());
        assert_eq!(app.subpages.last(), Some(&Subpage::WidgetEdit(id)));
        assert_eq!(app.pipeline.refresh_widgets_requests(), before);
        assert_eq!(scroll::read(&app.widget_edits.scroll, id), None);
        for value in [true, false] {
            dispatch(
                &mut app,
                id,
                EditPaintAction::Scroll(ScrollToggleDecision::Write(value)),
            );
            assert_eq!(scroll::read(&app.widget_edits.scroll, id), Some(value));
        }
        app.widget_edits.remove(id);
        assert!(app.widget_edits.active.is_none());
        assert_eq!(scroll::read(&app.widget_edits.scroll, id), None);
    }

    #[test]
    fn back_closes_color_picker_before_page() {
        let (mut app, first, _) = fixture("WeekListSmallWidgetReceiver");
        widget_management::dispatch(&mut app, ManagementAction::OpenEdit(first));
        app.widget_edits.color_picker = Some(ColorPickerState::new("#3366CC"));
        assert!(app.widget_edits.cancel_confirmation());
        assert!(app.widget_edits.color_picker.is_none());
        assert_eq!(app.subpages.last(), Some(&Subpage::WidgetEdit(first)));
        assert!(!app.widget_edits.cancel_confirmation());
    }

    #[test]
    fn wide_grid_restores_side_and_keeps_receiver_direction() {
        let (mut app, _, id) = fixture("WeekGridHorizontalWidgetProvider");
        open(&mut app, id);
        let state = app.widget_edits.active.as_ref().unwrap();
        use EditSection::*;
        assert_eq!(
            build_edit_sections(state.receiver_simple_name.as_deref()),
            [WideGrid, Appearance, Schedule, Alias]
        );
        let mut settings = state.wide_grid_settings;
        settings.label_side = WeekGridWideLabelSide::Right;
        dispatch(&mut app, id, EditPaintAction::WideSettings(settings));
        app.close_subpage();
        open(&mut app, id);
        assert_eq!(
            app.widget_edits.active.as_ref().unwrap().wide_grid_settings,
            settings
        );
        assert_eq!(
            resolve_string_locale(crate::subpage_title(Subpage::WidgetEdit(id)), "en"),
            "Edit Widget"
        );
    }

    /// 确认取色(onAddCustomBackgroundColor): 自定义色列表与外观底色都要写回,
    /// 重开该小组件编辑页后仍能读到。
    #[test]
    fn confirming_custom_color_writes_list_and_appearance() {
        let (mut app, _, id) = fixture("TodayWidgetReceiver");
        open(&mut app, id);
        let before = app.pipeline.refresh_widgets_requests();
        assert!(apply_custom_color_pick(&mut app, id, "#112233"));
        assert_eq!(app.pipeline.refresh_widgets_requests(), before);

        let state = app.widget_edits.active.as_ref().unwrap();
        assert_eq!(
            state.appearance.background_color_hex.as_deref(),
            Some("#112233")
        );
        assert!(state
            .custom_background_colors
            .iter()
            .any(|h| h.eq_ignore_ascii_case("#112233")));

        app.close_subpage();
        open(&mut app, id);
        let restored = app.widget_edits.active.as_ref().unwrap();
        assert_eq!(
            restored.appearance.background_color_hex.as_deref(),
            Some("#112233")
        );
        assert!(restored
            .custom_background_colors
            .iter()
            .any(|h| h.eq_ignore_ascii_case("#112233")));
    }

    /// 移除当前底色命中的自定义色: 底色清空、落库写回, 列表少一项。
    #[test]
    fn removing_current_custom_color_clears_background_and_shrinks_list() {
        let (mut app, _, id) = fixture("TodayWidgetReceiver");
        open(&mut app, id);
        assert!(apply_custom_color_pick(&mut app, id, "#112233"));
        let before_len = app
            .widget_edits
            .active
            .as_ref()
            .unwrap()
            .custom_background_colors
            .len();

        dispatch(
            &mut app,
            id,
            EditPaintAction::RemoveCustomColor("#112233".to_string()),
        );

        let state = app.widget_edits.active.as_ref().unwrap();
        assert_eq!(state.appearance.background_color_hex, None);
        assert_eq!(state.custom_background_colors.len(), before_len - 1);
        assert!(!state
            .custom_background_colors
            .iter()
            .any(|h| h.eq_ignore_ascii_case("#112233")));

        app.close_subpage();
        open(&mut app, id);
        let restored = app.widget_edits.active.as_ref().unwrap();
        assert_eq!(restored.appearance.background_color_hex, None);
        assert!(!restored
            .custom_background_colors
            .iter()
            .any(|h| h.eq_ignore_ascii_case("#112233")));
    }

    /// 两日空数据沿用安卓样例，课程和颜色都仅保留在预览中。
    #[test]
    fn rebuild_two_day_preview_keeps_samples_in_memory_with_sample_colors() {
        let (mut app, _, id) = fixture("TwoDaySmallWidgetReceiver");
        app.test_now = Some(
            NaiveDate::from_ymd_opt(2026, 9, 7)
                .unwrap()
                .and_hms_opt(10, 0, 0)
                .unwrap(),
        );
        app.repo.prefs_mut().set_language("en");
        open(&mut app, id);
        rebuild_edit_preview(
            &mut app,
            &sleepy_app::theme::palette::light_scheme(),
            false,
            id,
        );
        let preview = app.widget_edits.preview.as_ref().unwrap();
        assert_eq!(preview.two_day.days.len(), 2);
        assert_eq!(
            preview.two_day.days[0].courses[0].course_name,
            resolve_string_locale("widget_preview_sample_math", "en")
        );
        assert!(preview.two_day.days[1].courses.is_empty());
        assert_eq!(preview.colors.get(&-2), Some(&0xFF3D8BCD));
        assert!(app.repo.get_all_courses().is_empty());
        assert!(app.repo.get_all_tables().is_empty());
    }

    /// 宽网格两族(WeekGridVertical/WeekGridHorizontal)绑课表后与其余族
    /// 同一条装配路径走到底, 产出的 family/resolved_today 对得上。
    #[test]
    fn rebuild_edit_preview_builds_wide_grid_family() {
        let (mut app, _, id) = fixture("WeekGridVerticalWidgetProvider");
        open(&mut app, id);
        let table_id = app
            .repo
            .insert_table(sleepy_core::model::TimeTable {
                name: "甲".to_owned(),
                start_date: "2026-09-07".to_owned(),
                max_week: 20,
                nodes_per_day: 12,
                time_json: sleepy_core::time_table::DEFAULT_TIME_JSON.to_owned(),
                created_at: 100,
                ..sleepy_core::model::TimeTable::default()
            })
            .unwrap();
        dispatch(&mut app, id, EditPaintAction::BindTable(Some(table_id)));
        let scheme = sleepy_app::theme::palette::light_scheme();
        rebuild_edit_preview(&mut app, &scheme, false, id);
        let preview = app
            .widget_edits
            .preview
            .as_ref()
            .expect("宽网格族应产出预览");
        assert_eq!(
            preview.family,
            sleepy_app::widgets::forms::WidgetFamily::WeekGridVertical
        );
    }

    /// 无课表时使用仅编辑页存在的样例，绑定真实课表后仍从真实数据规则装配。
    #[test]
    fn rebuild_edit_preview_samples_without_table_then_rebuilds_on_binding() {
        let (mut app, _, id) = fixture("TodayWidgetReceiver");
        app.test_now = Some(
            NaiveDate::from_ymd_opt(2026, 9, 7)
                .unwrap()
                .and_hms_opt(10, 0, 0)
                .unwrap(),
        );
        open(&mut app, id);
        let scheme = sleepy_app::theme::palette::light_scheme();

        // 样例不落库，不创建虚假的用户课表。
        rebuild_edit_preview(&mut app, &scheme, false, id);
        let preview = app.widget_edits.preview.as_ref().unwrap();
        assert_eq!(
            preview
                .today
                .courses
                .iter()
                .map(|c| c.id)
                .collect::<Vec<_>>(),
            [-1, -2]
        );
        assert_eq!(preview.colors.get(&-1), Some(&0xFF6750A4));
        assert!(app.repo.get_all_courses().is_empty());
        assert!(app.repo.get_all_tables().is_empty());

        let table_id = app
            .repo
            .insert_table(sleepy_core::model::TimeTable {
                name: "甲".to_owned(),
                start_date: "2026-09-07".to_owned(),
                max_week: 20,
                nodes_per_day: 12,
                time_json: sleepy_core::time_table::DEFAULT_TIME_JSON.to_owned(),
                created_at: 100,
                ..sleepy_core::model::TimeTable::default()
            })
            .unwrap();
        dispatch(&mut app, id, EditPaintAction::BindTable(Some(table_id)));
        assert!(app.widget_edits.preview_dirty);
        rebuild_edit_preview(&mut app, &scheme, false, id);
        let preview = app.widget_edits.preview.as_ref().expect("已绑表应产出预览");
        assert_eq!(
            preview.family,
            sleepy_app::widgets::forms::WidgetFamily::Today
        );
        assert_eq!(preview.resolved_today, app.data_now().date());
    }

    #[test]
    fn compact_window_days_follow_weekend_grey() {
        let (mut app, _, id) = fixture("WeekListSmallWidgetReceiver");
        app.test_now = Some(
            NaiveDate::from_ymd_opt(2026, 9, 11)
                .unwrap()
                .and_hms_opt(10, 0, 0)
                .unwrap(),
        );
        open(&mut app, id);
        let scheme = sleepy_app::theme::palette::light_scheme();
        let table_id = app
            .repo
            .insert_table(sleepy_core::model::TimeTable {
                name: "甲".to_owned(),
                start_date: "2026-09-07".to_owned(),
                max_week: 20,
                nodes_per_day: 12,
                time_json: sleepy_core::time_table::DEFAULT_TIME_JSON.to_owned(),
                created_at: 100,
                ..sleepy_core::model::TimeTable::default()
            })
            .unwrap();
        dispatch(&mut app, id, EditPaintAction::BindTable(Some(table_id)));
        rebuild_edit_preview(&mut app, &scheme, false, id);
        let days = &app
            .widget_edits
            .preview
            .as_ref()
            .unwrap()
            .week
            .compact_window;
        assert!(days.iter().any(|day| day.is_grey));
        assert!(days.iter().all(|day| day.is_grey == (day.day_of_week >= 6)));
    }

    #[test]
    fn compact_window_previews_first_week_before_term() {
        let (mut app, _, id) = fixture("WeekListSmallWidgetReceiver");
        app.test_now = Some(
            NaiveDate::from_ymd_opt(2026, 8, 31)
                .unwrap()
                .and_hms_opt(10, 0, 0)
                .unwrap(),
        );
        open(&mut app, id);
        let scheme = sleepy_app::theme::palette::light_scheme();
        let table_id = app
            .repo
            .insert_table(sleepy_core::model::TimeTable {
                name: "甲".to_owned(),
                start_date: "2026-09-07".to_owned(),
                max_week: 20,
                nodes_per_day: 12,
                time_json: sleepy_core::time_table::DEFAULT_TIME_JSON.to_owned(),
                created_at: 100,
                ..sleepy_core::model::TimeTable::default()
            })
            .unwrap();
        sleepy_jw::pipeline::preview::ScheduleImportStore::insert_courses(
            &mut app.repo,
            &[sleepy_core::model::Course {
                table_id,
                course_name: "预习课".to_owned(),
                day: 1,
                start_node: 1,
                step: 2,
                start_week: 1,
                end_week: 16,
                ..Default::default()
            }],
        )
        .unwrap();
        dispatch(&mut app, id, EditPaintAction::BindTable(Some(table_id)));
        rebuild_edit_preview(&mut app, &scheme, false, id);
        let days = &app
            .widget_edits
            .preview
            .as_ref()
            .unwrap()
            .week
            .compact_window;
        let first = NaiveDate::from_ymd_opt(2026, 8, 31).unwrap();
        assert!(days.iter().any(|day| day.date == first), "窗口应含 8-31");
        for day in days {
            let names: Vec<&str> = day.courses.iter().map(|c| c.course_name.as_str()).collect();
            if day.date == first {
                assert_eq!(names, ["预习课"]);
            } else {
                assert!(names.is_empty(), "{}: {names:?}", day.date);
            }
        }
    }

    #[test]
    fn behavior_toggles_write_only_that_widget() {
        let (mut app, first, second) = fixture("TodayWidgetReceiver");
        apply_behavior(&mut app, first, BehaviorToggleKind::ClickThrough, true);
        apply_behavior(&mut app, first, BehaviorToggleKind::AlwaysOnTop, false);
        let written = settings::read(&app.float_widget_settings, first);
        assert!(!written.always_on_top);
        assert!(written.click_through);
        assert!(!written.position_locked);
        assert_eq!(
            settings::read(&app.float_widget_settings, second),
            DesktopWidgetSettings::default()
        );
    }

    #[test]
    fn deleting_from_edit_page_removes_widget_and_returns() {
        let (mut app, first, second) = fixture("TodayWidgetReceiver");
        open(&mut app, first);
        apply_behavior(&mut app, first, BehaviorToggleKind::PositionLocked, true);
        delete_widget(&mut app, first);
        let remaining = app.float_widgets.instances();
        assert_eq!(remaining.len(), 1);
        assert_eq!(remaining[0].widget_id, second);
        assert!(app.widget_edits.active.is_none());
        assert_eq!(app.subpages, [Subpage::WidgetManagement]);
        assert_eq!(
            settings::read(&app.float_widget_settings, first),
            DesktopWidgetSettings::default()
        );
    }
}
