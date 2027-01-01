//! P05 截图只调用公开绘制入口；纹理与预热由 targets.rs 按帧顺序管理。
use sleepy_app::render::dialog_shell::DialogTheme;
use sleepy_app::render::import::{
    show_import_entry_page, show_jw_error_dialog_themed, show_staged_import_preview_dialog,
    ImportPreviewContent,
};
use sleepy_app::render::import_confirm::{
    show_new_table_confirm_dialog, show_pure_period_dialog, ImportConfirmationContent,
    ImportConfirmationState,
};
use sleepy_app::render::import_selection::show_import_selection;
use sleepy_app::render::strings::resolve_string;
use sleepy_app::screens::import::diag_progress::{DiagDumpProgress, DumpStage};
use sleepy_app::screens::import::entry::{EntryContext, ImportEntryState};
use sleepy_app::screens::import::preview_ui::PreviewDialogState;
use sleepy_app::shell::nav::UiStyle;
use sleepy_app::theme::palette::WakeUpColorScheme;
use sleepy_jw::pipeline::preview::ImportPreview;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ImportScene {
    PurePeriod,
    FileConfirm,
    JwConfirm,
    ConflictPreview,
    ConflictBusy,
    Selection,
    SelectionPartial,
    EntryCreate,
    EntryAdd,
    ErrorProgress,
}

impl ImportScene {
    pub const ALL: [Self; 10] = [
        Self::PurePeriod,
        Self::FileConfirm,
        Self::JwConfirm,
        Self::ConflictPreview,
        Self::ConflictBusy,
        Self::Selection,
        Self::SelectionPartial,
        Self::EntryCreate,
        Self::EntryAdd,
        Self::ErrorProgress,
    ];
    pub fn slug(self) -> &'static str {
        match self {
            Self::PurePeriod => "p05_pure_period",
            Self::FileConfirm => "p05_file_confirm",
            Self::JwConfirm => "p05_jw_confirm",
            Self::ConflictPreview => "p05_conflict_preview",
            Self::ConflictBusy => "p05_conflict_busy",
            Self::Selection => "p05_selection",
            Self::SelectionPartial => "p05_selection_partial",
            Self::EntryCreate => "p05_entry_create",
            Self::EntryAdd => "p05_entry_add",
            Self::ErrorProgress => "p05_error_progress",
        }
    }
    pub fn from_slug(slug: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|scene| scene.slug() == slug)
    }
}

fn preview() -> ImportPreview {
    let parsed = sleepy_core::format::schedule_parser::parse(r#"{"name":"秋季课表","startDate":"2026-09-07","courses":[{"name":"高等数学","teacher":"王老师","room":"教学楼 A101","day":1,"startNode":1,"step":2,"startWeek":1,"endWeek":16,"type":0},{"name":"高等数学","teacher":"王老师","room":"实验楼 B202","day":3,"startNode":1,"step":2,"startWeek":1,"endWeek":16,"type":0},{"name":"大学英语","teacher":" \t","room":"外语楼 C303","day":2,"startNode":1,"step":2,"startWeek":1,"endWeek":16,"type":0}],"tableInfo":{"timeList":[{"node":1,"startTime":"08:00","endTime":"08:45"},{"node":2,"startTime":"08:55","endTime":"09:40"}],"nodesPerDay":2}}"#, 1, "#FF6750A4").expect("P05 fixture");
    let existing = parsed.courses.iter().take(1).cloned().collect::<Vec<_>>();
    sleepy_jw::pipeline::preview::create_import_preview(
        parsed,
        1,
        "秋季课表",
        &existing,
        Vec::new(),
        "",
    )
}

pub fn paint(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: sleepy_core::prefs::store::UiStyle,
    scene: ImportScene,
) {
    let glass = style == sleepy_core::prefs::store::UiStyle::LiquidGlass;
    let theme = DialogTheme {
        style: if glass {
            UiStyle::LiquidGlass
        } else {
            UiStyle::Classic
        },
        dark: ui.visuals().dark_mode,
        tier: glass.then_some(sleepy_glass::pipeline::decide::PipelineTier::Full),
    };
    let ctx = ui.ctx().clone();
    let preview = preview();
    match scene {
        ImportScene::PurePeriod => {
            let _ =
                show_pure_period_dialog(&ctx, scheme, theme, &mut "秋季作息".into(), &[], false);
        }
        ImportScene::FileConfirm | ImportScene::JwConfirm => {
            let mut state =
                ImportConfirmationState::from_preview(&preview, scene == ImportScene::JwConfirm);
            let content = ImportConfirmationContent {
                preview: &preview,
                period_tables: &[],
                parser_warning: None,
                dated_calendar: false,
            };
            let _ = show_new_table_confirm_dialog(&ctx, scheme, theme, &content, &mut state, false);
        }
        ImportScene::ConflictPreview | ImportScene::ConflictBusy => {
            let content = ImportPreviewContent {
                preview: &preview,
                target_table_name: "秋季课表",
                parser_warning: None,
                has_export_hook: true,
            };
            let mut state = PreviewDialogState::new(1);
            state.set_applying(scene == ImportScene::ConflictBusy);
            let _ = show_staged_import_preview_dialog(&ctx, scheme, theme, &content, &mut state);
        }
        ImportScene::Selection | ImportScene::SelectionPartial => {
            let groups = sleepy_jw::pipeline::selection::group_courses_for_import_selection(
                &preview.parse_result.courses,
            );
            let mut selected: Vec<_> = groups.iter().map(|group| group.id.clone()).collect();
            if scene == ImportScene::SelectionPartial {
                selected.truncate(1);
            }
            let _ = show_import_selection(&ctx, scheme, theme, &groups, &mut selected);
        }
        ImportScene::EntryCreate | ImportScene::EntryAdd => {
            let adding = scene == ImportScene::EntryAdd;
            let mut state = ImportEntryState::new(EntryContext {
                adding_courses: adding,
                target_table_id: if adding { 1 } else { 0 },
                has_target_table: adding,
            });
            let _ = show_import_entry_page(
                ui,
                scheme,
                theme,
                &mut state,
                &mut String::new(),
                adding,
                true,
            );
        }
        ImportScene::ErrorProgress => {
            let _ = show_jw_error_dialog_themed(
                &ctx,
                scheme,
                theme,
                &resolve_string("jw_fetch_network"),
                Some(DiagDumpProgress {
                    stage: DumpStage::ZipAssembly,
                    steps_done: 7,
                }),
                "zh-CN",
            );
        }
    }
}
