//! 通用设置页契约 (screens-4 批, 单元 3)。
//! 安卓对照: GeneralSettingsInteractionTest.kt (撤回三态+自定义步数状态机),
//! SettingsNavigationStructureTest.java#generalOnlyContainsLanguagePerformanceAndEditing (行序与非本页键).
//! 基线证据: GeneralSettingsScreen.kt:47-53 (undoDepth/customDepth 初值),
//! :85-101 语言列表与重建闸, :104-124 性能分组高刷新, :126-163 编辑分组三段+TextField,
//! :92-94 setUndoDepth 双写 (AppPrefs.setUndoDepth + UndoManager.applyMaxDepth).

use sleepy_app::screens::mine::settings::general::{
    general_page_rows, GeneralPageRow, UndoMode, UndoState, LANGUAGE_OPTIONS,
};

#[test]
fn language_options_follow_baseline_list_order() {
    let codes: Vec<&str> = LANGUAGE_OPTIONS.iter().map(|o| o.0).collect();
    assert_eq!(codes, vec!["zh-CN", "zh-TW", "en", "ja", "es"]);
    let labels: Vec<&str> = LANGUAGE_OPTIONS.iter().map(|o| o.1).collect();
    assert_eq!(
        labels,
        vec!["简体中文", "繁體中文", "English", "日本語", "Español"]
    );
}

#[test]
fn page_row_order_is_language_then_performance_then_editing() {
    let rows: Vec<GeneralPageRow> = general_page_rows();
    let keys: Vec<&str> = rows.iter().map(|r| r.key).collect();
    assert_eq!(
        keys,
        vec![
            "settings_language",
            "settings_performance",
            "settings_high_refresh",
            "settings_editing",
            "settings_undo_depth",
            "settings_undo_mode",
            "settings_undo_field",
        ]
    );
    // 首行(语言)与分区首行(高刷新)无顶部分隔线。
    assert!(!rows[0].show_top_separator);
    assert!(!rows[2].show_top_separator);
}

#[test]
fn undo_mode_selected_follows_tri_state_depth() {
    for (depth, mode) in [
        (0, UndoMode::Off),
        (-1, UndoMode::Unlimited),
        (5, UndoMode::Limited),
        (1, UndoMode::Limited),
    ] {
        let state = UndoState::initial(depth);
        assert_eq!(state.selected_mode(), mode, "depth={depth}");
    }
}

#[test]
fn custom_depth_initial_is_depth_string_when_positive_else_five() {
    assert_eq!(UndoState::initial(7).custom_depth, "7");
    assert_eq!(UndoState::initial(0).custom_depth, "5");
    assert_eq!(UndoState::initial(-1).custom_depth, "5");
}

#[test]
fn selecting_off_persists_zero_and_hides_field() {
    let mut state = UndoState::initial(7);
    let transition = state.select_mode(UndoMode::Off);
    assert_eq!(transition.persist_depth, Some(0));
    assert_eq!(state.depth, 0);
    assert!(!state.field_visible());
}

#[test]
fn selecting_unlimited_persists_minus_one_and_hides_field() {
    let mut state = UndoState::initial(7);
    let transition = state.select_mode(UndoMode::Unlimited);
    assert_eq!(transition.persist_depth, Some(-1));
    assert!(!state.field_visible());
}

#[test]
fn selecting_limited_keeps_last_positive_custom_value() {
    // GeneralSettingsInteractionTest.modesPersistAndKeepTheLastPositiveLimit:
    // 7 → off → unlimited → limited 回到 7; 输入 12 后 off→limited 回到 12。
    let mut state = UndoState::initial(7);
    assert_eq!(state.select_mode(UndoMode::Off).persist_depth, Some(0));
    assert_eq!(
        state.select_mode(UndoMode::Unlimited).persist_depth,
        Some(-1)
    );
    let transition = state.select_mode(UndoMode::Limited);
    assert_eq!(transition.persist_depth, Some(7));
    assert_eq!(state.custom_depth, "7");
    assert_eq!(state.on_text_change("12").persist_depth, Some(12));
    assert_eq!(state.custom_depth, "12");
    assert_eq!(state.select_mode(UndoMode::Off).persist_depth, Some(0));
    assert_eq!(state.select_mode(UndoMode::Limited).persist_depth, Some(12));
}

#[test]
fn invalid_zero_does_not_persist_and_reentry_falls_back_to_five() {
    // GeneralSettingsInteractionTest.invalidLimitDoesNotPersistAndReenteringLimitedShowsItsActualValue。
    let mut state = UndoState::initial(7);
    assert_eq!(state.select_mode(UndoMode::Limited).persist_depth, Some(7));
    assert_eq!(state.on_text_change("0").persist_depth, None);
    assert_eq!(state.depth, 7, "0 不持久化");
    assert!(state.is_error());
    assert_eq!(state.custom_depth, "0");
    assert_eq!(state.select_mode(UndoMode::Off).persist_depth, Some(0));
    let transition = state.select_mode(UndoMode::Limited);
    assert_eq!(transition.persist_depth, Some(5));
    assert_eq!(state.custom_depth, "5");
    assert!(!state.is_error());
}

#[test]
fn text_filter_accepts_at_most_six_utf16_code_units_all_digits() {
    let mut state = UndoState::initial(7);
    assert_eq!(state.on_text_change("123456").persist_depth, Some(123_456));
    // 超过 6 个 UTF-16 码元: 整串拒收, 状态不变。
    let before = state.text().to_string();
    assert_eq!(state.on_text_change("1234567").persist_depth, None);
    assert_eq!(state.text(), before);
    assert_eq!(state.on_text_change("abc").persist_depth, None);
    // 全角数字 = BMP Nd (Kotlin Char.isDigit=true, JDK parseInt 经 Character.digit 接受):
    // 进文本框且持久化为 12。基线语义 1:1, 走 core grammar 单点。
    assert_eq!(state.on_text_change("１２").persist_depth, Some(12));
    assert_eq!(state.text(), "１２");
    // 代理对数字 (U+1D7CF 数学粗体) 按 UTF-16 码元逐个判 isDigit: 代理位非 Nd → 拒收。
    assert_eq!(state.on_text_change("𝟏𝟐").persist_depth, None);
    assert_eq!(state.text(), "１２");
}

#[test]
fn is_error_tracks_text_not_persisted_depth() {
    let mut state = UndoState::initial(7);
    assert!(!state.is_error());
    state.on_text_change("");
    assert!(state.is_error(), "空串 toIntOrNull=null 即错误态");
    assert_eq!(state.depth, 7);
    state.on_text_change("9");
    assert!(!state.is_error());
}

#[test]
fn field_visible_iff_depth_positive() {
    let mut state = UndoState::initial(7);
    assert!(state.field_visible());
    state.select_mode(UndoMode::Unlimited);
    assert!(!state.field_visible());
    state.select_mode(UndoMode::Off);
    assert!(!state.field_visible());
    state.select_mode(UndoMode::Limited);
    assert!(state.field_visible());
}
