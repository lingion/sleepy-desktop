use sleepy_app::render::strings::{resolve_string_locale, set_ui_locale};
use sleepy_app::screens::import::entry::{EntryContext, ImportEntryState, ImportError};
use sleepy_app::screens::import::preview_chain::{
    build_import_preview_live_optional, PreviewOutcome,
};

#[test]
fn g05_128_external_offline_text_parses_without_a_network_client() {
    let outcome = build_import_preview_live_optional(
        r#"{"name":"Offline","courses":[{"name":"Math","day":1,"startNode":1,"step":1,"startWeek":1,"endWeek":16,"type":0}]}"#,
        42,
        None,
    );
    let PreviewOutcome::Parsed(parsed) = outcome else {
        panic!("offline import must not depend on client initialization");
    };
    assert_eq!(parsed.table_name, "Offline");
    assert_eq!(parsed.courses.len(), 1);
    assert_eq!(parsed.courses[0].table_id, 42);
}

#[test]
fn g05_128_external_share_code_reports_a_visible_error_in_every_locale() {
    for locale in ["zh-CN", "en", "es", "ja", "zh-TW"] {
        set_ui_locale(locale);
        let outcome = build_import_preview_live_optional("abcdefgh12345678", 0, None);
        let PreviewOutcome::Rejected { error, detail } = outcome else {
            panic!("share code needs a client");
        };
        assert_eq!(error, ImportError::ReadFailed);
        assert_eq!(detail, resolve_string_locale("jw_fetch_network", locale));
        assert_ne!(detail, "jw_fetch_network");
        let mut state = ImportEntryState::new(EntryContext {
            adding_courses: false,
            target_table_id: 0,
            has_target_table: false,
        });
        state.report_error(error, &detail);
        assert!(state
            .error_message()
            .is_some_and(|message| message.contains(&detail)));
    }
    set_ui_locale("zh-CN");
}
