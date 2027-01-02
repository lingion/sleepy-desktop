//! P09 overlay fixtures. The parent harness owns stable-frame warmup and keeps
//! all texture deltas. These fixtures call production renderers and never edit
//! reference PNGs.
use egui::{Id, Ui};
use sleepy_app::render::dialog_shell::{with_dialog_theme, DialogTheme};
use sleepy_app::render::strings::resolve_string;
use sleepy_app::shell::nav::UiStyle as ShellStyle;
use sleepy_app::theme::palette::WakeUpColorScheme;
use sleepy_core::prefs::store::UiStyle;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DialogScene {
    Save,
    SaveError,
    DeleteCourse,
    Candidate,
    NewSlot,
    EditSlot,
    SlotTime,
    Date,
    Time,
    ActionsPressed,
    ActionsReleased,
    ActionsLong,
    PeriodPreview,
    PeriodDelete,
    PeriodCopy,
    UpdateNarrow,
    UpdateDownloadFailed,
    GroupColor,
    DeleteTable,
    Duration,
    RangeHeld,
    OccurrenceMenu,
    OccurrenceForm,
    OccurrenceCustom,
}

impl DialogScene {
    pub const ALL: [Self; 24] = [
        Self::Save,
        Self::SaveError,
        Self::DeleteCourse,
        Self::Candidate,
        Self::NewSlot,
        Self::EditSlot,
        Self::SlotTime,
        Self::Date,
        Self::Time,
        Self::ActionsPressed,
        Self::ActionsReleased,
        Self::ActionsLong,
        Self::PeriodPreview,
        Self::PeriodDelete,
        Self::PeriodCopy,
        Self::UpdateNarrow,
        Self::UpdateDownloadFailed,
        Self::GroupColor,
        Self::DeleteTable,
        Self::Duration,
        Self::RangeHeld,
        Self::OccurrenceMenu,
        Self::OccurrenceForm,
        Self::OccurrenceCustom,
    ];
    pub fn slug(self) -> &'static str {
        match self {
            Self::Save => "p09_save",
            Self::SaveError => "p09_save_error",
            Self::DeleteCourse => "p09_delete_course",
            Self::Candidate => "p09_candidate",
            Self::NewSlot => "p09_new_slot",
            Self::EditSlot => "p09_edit_slot",
            Self::SlotTime => "p09_slot_time",
            Self::Date => "p09_date",
            Self::Time => "p09_time",
            Self::ActionsPressed => "p09_actions_pressed",
            Self::ActionsReleased => "p09_actions_released",
            Self::ActionsLong => "p09_actions_long",
            Self::PeriodPreview => "p09_period_preview",
            Self::PeriodDelete => "p09_period_delete",
            Self::PeriodCopy => "p09_period_copy",
            Self::UpdateNarrow => "p09_update_narrow",
            Self::UpdateDownloadFailed => "p09_update_download_failed",
            Self::GroupColor => "p09_group_color",
            Self::DeleteTable => "p09_delete_table",
            Self::Duration => "p09_duration",
            Self::RangeHeld => "p09_range_held",
            Self::OccurrenceMenu => "p09_occurrence_menu",
            Self::OccurrenceForm => "p09_occurrence_form",
            Self::OccurrenceCustom => "p09_occurrence_custom",
        }
    }
    pub fn from_slug(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|scene| scene.slug() == id)
    }
    pub fn has_pointer(self) -> bool {
        matches!(
            self,
            Self::ActionsPressed | Self::ActionsReleased | Self::RangeHeld | Self::SlotTime
        )
    }
}

pub fn pointer_position(output: &egui::FullOutput, scene: DialogScene, glass: bool) -> egui::Pos2 {
    if scene == DialogScene::RangeHeld {
        return output
            .shapes
            .iter()
            .find_map(|entry| match &entry.shape {
                egui::Shape::Rect(rect)
                    if (!glass || rect.fill == egui::Color32::WHITE)
                        && (rect.rect.width() - if glass { 27.75 } else { 4.0 }).abs() < 0.5
                        && (rect.rect.height() - if glass { 18.0 } else { 44.0 }).abs() < 0.5 =>
                {
                    Some(rect.rect.center())
                }
                _ => None,
            })
            .expect("range fixture has a resting thumb");
    }
    let label = if scene == DialogScene::SlotTime {
        "07:00".to_string()
    } else {
        resolve_string("ok")
    };
    output
        .shapes
        .iter()
        .find_map(|entry| match &entry.shape {
            egui::Shape::Text(text) if text.galley.job.text == label => {
                Some(text.pos + text.galley.size() / 2.0)
            }
            _ => None,
        })
        .expect("action fixture has an OK button")
}

pub fn paint(ui: &mut Ui, scheme: &WakeUpColorScheme, style: UiStyle, scene: DialogScene) {
    let ctx = ui.ctx().clone();
    let glass = style == UiStyle::LiquidGlass;
    let theme = DialogTheme {
        style: if glass {
            ShellStyle::LiquidGlass
        } else {
            ShellStyle::Classic
        },
        dark: ui.visuals().dark_mode,
        tier: glass.then_some(sleepy_glass::pipeline::decide::PipelineTier::Full),
    };
    with_dialog_theme(&ctx, theme, || {
        use sleepy_app::render::{
            date_time_pickers as date, edit_paint as edit, period_edit as period,
            time_picker as time,
        };
        use DialogScene::*;
        match scene {
            Save => {
                let question = sleepy_app::screens::edit::save_dialogs::Question {
                    title: resolve_string("save"),
                    message: resolve_string("course_basic_info_sub"),
                    choices: vec![resolve_string("action_confirm")],
                    destructive: false,
                };
                edit::show_save_dialog(ui, scheme, &question);
            }
            SaveError => {
                edit::show_save_error_dialog(ui, scheme, &resolve_string("error_unknown"));
            }
            DeleteTable => {
                edit::show_delete_table_confirm(
                    ui,
                    scheme,
                    &resolve_string("edit_table_delete_confirm"),
                );
            }
            Date => {
                let mut state = date::DatePickerState::new(super::golden_date());
                if glass {
                    date::show_glass_date_picker(
                        &ctx,
                        scheme,
                        &mut state,
                        theme,
                        Id::unique("p09_date"),
                        &|_| true,
                    );
                } else {
                    // render/manage.rs 的开始日期弹窗由日期组件自己画容器。
                    egui::Modal::new(Id::unique("p09_date"))
                        .frame(egui::Frame::NONE)
                        .show(&ctx, |ui| {
                            ui.set_width(date::PANEL_MIN_W_DP);
                            date::paint_date_dialog(ui, scheme, &mut state, style, false, &|_| {
                                true
                            });
                        });
                }
            }
            Time => {
                let mut state = time::TimePickerState::new(10, 30);
                if glass {
                    time::show_glass_time_picker(
                        &ctx,
                        scheme,
                        &mut state,
                        theme,
                        Id::unique("p09_time"),
                    );
                } else {
                    let mut value = state.confirm_text();
                    sleepy_app::render::time_picker_field::time_dialog_for_field(
                        ui,
                        scheme,
                        Id::unique("p09_time"),
                        &mut value,
                        true,
                    );
                }
            }
            ActionsPressed | ActionsReleased | ActionsLong => {
                use sleepy_app::render::dialog_actions::{show_dialog_actions, DialogActionSpec};
                let confirm = if scene == ActionsLong {
                    resolve_string("period_table_preview_confirm")
                } else {
                    resolve_string("ok")
                };
                sleepy_app::render::dialog_shell::themed_dialog(
                    &ctx,
                    scheme,
                    theme,
                    Id::unique("p09_actions"),
                    &resolve_string("save"),
                    |ui, _| {
                        sleepy_app::render::dialog_shell::dialog_body_label(
                            ui,
                            theme.style,
                            &resolve_string("course_basic_info_sub"),
                            scheme.on_surface_variant,
                        );
                    },
                    |ui, width, ()| {
                        show_dialog_actions(
                            ui,
                            scheme,
                            &DialogActionSpec {
                                dismiss: Some(&resolve_string("cancel")),
                                third: (scene == ActionsLong)
                                    .then_some(resolve_string("conflict_detail_go_back"))
                                    .as_deref(),
                                confirm: &confirm,
                                destructive: false,
                                third_destructive: false,
                            },
                            width,
                        );
                    },
                );
            }
            PeriodPreview | PeriodDelete | PeriodCopy => {
                let fixture = super::period_page_fixture();
                let source = &fixture.periods[1];
                let preview = sleepy_core::time_table::preview_period_table_change(
                    sleepy_core::time_table::DEFAULT_TIME_JSON,
                    &source.time_json,
                    &fixture.courses,
                );
                let mut name = "copy".to_string();
                match scene {
                    PeriodPreview => {
                        period::show_period_preview_dialog(
                            &ctx,
                            scheme,
                            theme,
                            Id::unique("p09_period"),
                            1,
                            &preview,
                        );
                    }
                    PeriodDelete => {
                        period::show_period_delete_dialog(
                            &ctx,
                            scheme,
                            theme,
                            Id::unique("p09_period"),
                            source,
                            &fixture.tables,
                            false,
                        );
                    }
                    _ => {
                        period::show_period_copy_dialog(
                            &ctx,
                            scheme,
                            theme,
                            Id::unique("p09_period"),
                            &mut name,
                            source,
                            &fixture.tables,
                            &fixture.periods,
                        );
                    }
                }
            }
            UpdateNarrow | UpdateDownloadFailed => {
                use sleepy_app::screens::mine::about::UpdateUiState;
                let state = if scene == UpdateDownloadFailed {
                    UpdateUiState::Failed {
                        message: resolve_string("error_unknown"),
                        version: "9.9.9".into(),
                        changelog: String::new(),
                        url: "https://example.invalid/release".into(),
                        is_check_failure: false,
                    }
                } else {
                    UpdateUiState::UpdateAvailable {
                        version: "9.9.9".into(),
                        changelog: resolve_string("about_update_detail"),
                        url: "https://example.invalid/release".into(),
                    }
                };
                sleepy_app::render::update_dialog::paint_update_dialog(&ctx, scheme, &state);
            }
            OccurrenceMenu | OccurrenceForm | OccurrenceCustom => {
                use sleepy_app::screens::edit::course_occurrence::CourseOccurrence;
                use sleepy_app::screens::edit::occurrence_editor::OccurrenceEditor;
                let day = chrono::NaiveDate::from_ymd_opt(2026, 9, 21).expect("fixture date");
                let occurrence = CourseOccurrence {
                    course: sleepy_core::model::Course {
                        id: 7,
                        table_id: 1,
                        group_id: "math".into(),
                        course_name: "高等数学".into(),
                        room: "教学楼 A101".into(),
                        day: 1,
                        start_node: 1,
                        step: 2,
                        start_week: 1,
                        end_week: 16,
                        ..Default::default()
                    },
                    source_date: day,
                    display_date: day,
                };
                let table = sleepy_core::model::TimeTable {
                    id: 1,
                    start_date: "2026-09-07".into(),
                    max_week: 16,
                    time_json: sleepy_core::time_table::DEFAULT_TIME_JSON.into(),
                    ..Default::default()
                };
                let mut editor = OccurrenceEditor::new(occurrence, table, scene != OccurrenceMenu);
                if scene == OccurrenceCustom {
                    editor.set_custom(true);
                    editor.error = Some(resolve_string("error_unknown"));
                }
                edit::show_occurrence_editor(ui, scheme, &mut editor, glass);
            }
            DeleteCourse | Candidate | NewSlot | EditSlot | SlotTime | GroupColor | Duration
            | RangeHeld => {
                let mut editor = sleepy_app::screens::edit::course_editor::CourseEditor::new(
                    None, None, None, 12,
                );
                match scene {
                    DeleteCourse => editor.delete_confirm = true,
                    Candidate => editor.edge_pick_target = Some(editor.blocks[0].id),
                    NewSlot => {
                        let edge = sleepy_core::time_table::edge_candidates(
                            sleepy_core::time_table::DEFAULT_TIME_JSON,
                        )
                        .into_iter()
                        .find(|edge| !edge.exists)
                        .expect("new edge fixture");
                        editor.new_slot_target = Some((editor.blocks[0].id, edge));
                    }
                    EditSlot | SlotTime => {
                        editor.slot_edit_target = Some((0, "07:00".into(), "07:45".into()))
                    }
                    GroupColor => editor.pending_group_color_hex = Some("#336699".into()),
                    Duration => {
                        editor.show_full_editor = true;
                        let block = &mut editor.blocks[0];
                        block.expanded = true;
                        block.is_irregular_time = true;
                        block.irregular_options_expanded = true;
                        block.start_time = "08:00".into();
                        sleepy_app::screens::edit::course_editor::set_irregular_duration(
                            block, "90",
                        );
                    }
                    RangeHeld => {
                        editor.show_full_editor = true;
                        editor.start_week = 2;
                        editor.end_week = 12;
                    }
                    _ => {}
                }
                egui::ScrollArea::vertical()
                    .id_salt("p09_editor_scroll")
                    .vertical_scroll_offset(if scene == Duration { 500.0 } else { 0.0 })
                    .show(ui, |ui| {
                        edit::show_course_editor(
                            ui,
                            scheme,
                            &mut editor,
                            false,
                            false,
                            "",
                            sleepy_core::time_table::DEFAULT_TIME_JSON,
                            16,
                            glass,
                        );
                    });
            }
        }
    });
}
