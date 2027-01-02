//! screens-5 入口分支契约: AddTableScreen/ImportSheet.kt:131-827。
//! 对位 2026-10-26 定令后的行序 (加课模式: existing → jw → paste → ai → manual → file)。

use sleepy_app::screens::import::entry::{
    can_import, manual_entry_label, preview_route, EntryContext, EntryKind, EntryRow,
    ImportEntryState, ImportError, PreviewRoute, FILE_PICKER_MIMES,
};

#[test]
fn adding_courses_row_order_locks_baseline_399_to_520() {
    let state = ImportEntryState::new(EntryContext {
        adding_courses: true,
        target_table_id: 7,
        has_target_table: true,
    });
    let kinds: Vec<EntryKind> = state.rows().iter().map(|r| r.kind).collect();
    assert_eq!(
        kinds,
        vec![
            EntryKind::ExistingTables,
            EntryKind::JwDirect,
            EntryKind::PasteText,
            EntryKind::AiPrompt,
            EntryKind::Manual,
            EntryKind::File,
        ]
    );
    let tags: Vec<&str> = state.rows().iter().map(|r| r.dbg_tag).collect();
    assert_eq!(
        tags,
        vec![
            "import_existing",
            "import_jw",
            "import_paste",
            "import_ai",
            "import_manual",
            "import_file",
        ]
    );
}

#[test]
fn new_table_mode_drops_existing_row_and_manual_label_changes() {
    let adding = ImportEntryState::new(EntryContext {
        adding_courses: true,
        target_table_id: 7,
        has_target_table: true,
    });
    let creating = ImportEntryState::new(EntryContext {
        adding_courses: false,
        target_table_id: 0,
        has_target_table: false,
    });
    assert!(!creating
        .rows()
        .iter()
        .any(|r| r.kind == EntryKind::ExistingTables));
    assert_eq!(manual_entry_label(true), "手动添加课程");
    assert_eq!(manual_entry_label(false), "新建空白课表");
    assert_eq!(adding.rows().len(), creating.rows().len() + 1);
}

#[test]
fn can_import_false_while_loading_or_target_table_missing() {
    assert!(can_import(false, false, 0, false));
    assert!(can_import(false, true, 3, true));
    assert!(!can_import(true, false, 0, false));
    assert!(!can_import(false, true, 3, false));
    let blocked = ImportEntryState::new(EntryContext {
        adding_courses: true,
        target_table_id: 3,
        has_target_table: false,
    });
    assert!(blocked.rows().iter().all(|r| !r.enabled));
    assert!(blocked.shows_missing_target_hint());
}

#[test]
fn paste_row_expands_and_parse_button_requires_non_blank_text() {
    let mut state = ImportEntryState::new(EntryContext {
        adding_courses: false,
        target_table_id: 0,
        has_target_table: false,
    });
    assert!(!state.text_expanded());
    state.toggle_paste();
    assert!(state.text_expanded());
    assert!(!state.parse_enabled());
    state.set_input_text("   ".to_string());
    assert!(!state.parse_enabled());
    state.set_input_text("#sleepy-v1\n".to_string());
    assert!(state.parse_enabled());
    state.set_loading(true);
    assert!(!state.parse_enabled());
    assert!(!state.rows().iter().any(|r| r.enabled));
}

#[test]
fn file_picker_mime_array_is_byte_exact_to_baseline_518() {
    assert_eq!(
        FILE_PICKER_MIMES,
        [
            "application/json",
            "text/plain",
            "text/csv",
            "text/html",
            "*/*",
        ]
    );
}

#[test]
fn adding_mode_empty_courses_yields_content_empty_error() {
    let mut state = ImportEntryState::new(EntryContext {
        adding_courses: true,
        target_table_id: 9,
        has_target_table: true,
    });
    let outcome = state.accept_preview(0, true);
    assert_eq!(outcome, PreviewRoute::Rejected(ImportError::ContentEmpty));
    assert_eq!(state.error_message(), Some("内容为空"));
    assert!(!state.has_preview());
}

#[test]
fn adding_mode_routes_to_selection_then_commits_filtered_preview() {
    let mut state = ImportEntryState::new(EntryContext {
        adding_courses: true,
        target_table_id: 9,
        has_target_table: true,
    });
    assert_eq!(
        state.accept_preview(5, true),
        PreviewRoute::Selection { course_count: 5 }
    );
    assert!(state.pending_selection());
    // 勾选为空 → 未选择任何课程, 保持无预览(基线 :756-759)。
    assert_eq!(
        state.confirm_selection(0),
        PreviewRoute::Rejected(ImportError::SelectionEmpty)
    );
    assert!(!state.pending_selection());
    assert_eq!(state.error_message(), Some("未选择任何课程"));
    let mut state = ImportEntryState::new(EntryContext {
        adding_courses: true,
        target_table_id: 9,
        has_target_table: true,
    });
    state.accept_preview(5, true);
    assert_eq!(state.confirm_selection(3), PreviewRoute::ConflictDialog);
    assert!(!state.pending_selection());
    assert!(state.has_preview());
}

#[test]
fn new_table_mode_pure_period_routes_to_naming_dialog() {
    let mut state = ImportEntryState::new(EntryContext {
        adding_courses: false,
        target_table_id: 0,
        has_target_table: false,
    });
    assert_eq!(
        state.accept_preview(0, true),
        PreviewRoute::PurePeriodDialog
    );
    assert!(state.has_preview());
}

#[test]
fn new_table_mode_with_courses_routes_to_confirm_dialog() {
    let mut state = ImportEntryState::new(EntryContext {
        adding_courses: false,
        target_table_id: 0,
        has_target_table: false,
    });
    assert_eq!(
        state.accept_preview(4, false),
        PreviewRoute::NewTableConfirmDialog
    );
}

#[test]
fn parse_failure_maps_import_failed_and_read_failure_maps_read_failed() {
    assert_eq!(
        ImportError::ImportFailed.message("格式不符"),
        "导入失败：格式不符"
    );
    assert_eq!(ImportError::ReadFailed.message("io"), "读取失败: io");
    assert_eq!(ImportError::TooLarge.message(""), "文件超过 5 MB，无法导入");
    assert_eq!(ImportError::ContentEmpty.message(""), "内容为空");
}

#[test]
fn loading_blocks_dismiss_and_apply_matches_is_loading_guards() {
    let mut state = ImportEntryState::new(EntryContext {
        adding_courses: false,
        target_table_id: 0,
        has_target_table: false,
    });
    state.accept_preview(2, false);
    state.set_loading(true);
    assert!(!state.dismiss_allowed());
    assert!(!state.apply_allowed());
    state.set_loading(false);
    assert!(state.dismiss_allowed());
    assert!(state.apply_allowed());
}

#[test]
fn row_count_is_five_for_new_table_and_six_for_adding() {
    let new_table = ImportEntryState::new(EntryContext {
        adding_courses: false,
        target_table_id: 0,
        has_target_table: false,
    });
    assert_eq!(new_table.rows().len(), 5);
    // 入口行序不变量: paste 恒在 jw 之后、ai 之前; manual 恒在 ai 之后、file 之前。
    let tags: Vec<EntryKind> = new_table.rows().iter().map(|r: &EntryRow| r.kind).collect();
    let pos = |k: EntryKind| tags.iter().position(|x| *x == k).unwrap();
    assert!(pos(EntryKind::JwDirect) < pos(EntryKind::PasteText));
    assert!(pos(EntryKind::PasteText) < pos(EntryKind::AiPrompt));
    assert!(pos(EntryKind::AiPrompt) < pos(EntryKind::Manual));
    assert!(pos(EntryKind::Manual) < pos(EntryKind::File));
    // preview_route 自由函数与状态机同规。
    assert_eq!(
        preview_route(false, 0, true),
        PreviewRoute::PurePeriodDialog
    );
    assert_eq!(
        preview_route(true, 0, true),
        PreviewRoute::Rejected(ImportError::ContentEmpty)
    );
}
