//! 课表提醒开关状态机契约 (screens-4 批, 单元 5a)。
//! 安卓对照: TableReminderViewModelTest.kt (6 用例),
//! TableReminderScreenAcknowledgementTest.kt (2 用例, 折叠为同步 ack 调用序),
//! TableReminderInlineCardTest.kt (默认收起/展开不塌陷/写入不折叠),
//! ReminderInlineScopeContractTest.java (卡片行序内嵌部分)。
//! 基线证据: TableReminderScreen.kt:70-109 (PendingWrite 协议),
//! :153-165 (TableReminderCard rememberSaveable false),
//! :169-260 (TableReminderContent: loading null 不等于 empty,
//! enabled = id !in pending, glasmio showTopSeparator = embeddedInGroup || index>0,
//! 失败 toast table_reminder_save_failed, onFailure 在身份判定之外无条件调用)。
//!
//! 协程折算: viewModelScope.launch + suspend writeEnabled 折叠为
//! set_enabled 返回 WriteHandle, 完成/失败/取消由调用方按真实时序回放;
//! 请求身份 = 单调序号, 等价 Kotlin `writes[id] === request` 引用相等。

use sleepy_app::screens::mine::settings::table_reminder::{
    table_reminder_view, TableReminderCardState, TableReminderState, TableRow,
};

fn off_row() -> TableRow {
    TableRow {
        id: 7,
        name: "Test".into(),
        reminder_enabled: false,
    }
}

fn on_row() -> TableRow {
    TableRow {
        id: 7,
        name: "Test".into(),
        reminder_enabled: true,
    }
}

#[test]
fn successful_write_cannot_clear_pending_before_this_ui_consumes_the_echo() {
    // TableReminderViewModelTest.successfulWriteCannotClearPendingBeforeThisUiConsumesTheEcho
    let mut state = TableReminderState::default();
    let handle = state.set_enabled(7, true).expect("first write accepted");
    assert_eq!(state.writes_log(), vec![(7, true)]);
    state.complete_success(handle);
    assert!(state.is_pending(7));
    // 三次 UI 观察仍是旧 Room 快照: 不释放。
    for _ in 0..3 {
        state.acknowledge_observed_tables(Some(&[off_row()]));
        assert!(state.is_pending(7));
    }
    // Flow 源换成新值但 UI 尚未 ack: 第二个订阅者不得抢跑确认。
    assert!(state.is_pending(7), "仅源变化不构成 UI ack");
    state.acknowledge_observed_tables(Some(&[on_row()]));
    assert!(!state.is_pending(7));
    assert_eq!(state.failure_count(), 0);
}

#[test]
fn ui_echo_before_writer_returns_still_waits_for_successful_completion() {
    // TableReminderViewModelTest.uiEchoBeforeWriterReturnsStillWaitsForSuccessfulCompletion
    let mut state = TableReminderState::default();
    let handle = state.set_enabled(7, true).unwrap();
    state.acknowledge_observed_tables(Some(&[on_row()]));
    assert!(state.is_pending(7), "returned=false 时回声不释放");
    state.complete_success(handle);
    assert!(state.is_pending(7), "写返回后仍要等本 UI 的下一次 ack");
    state.acknowledge_observed_tables(Some(&[on_row()]));
    assert!(!state.is_pending(7));
}

#[test]
fn failed_write_explicitly_releases_pending_and_reports_failure() {
    // TableReminderViewModelTest.failedWriteExplicitlyReleasesPendingWithoutAValueEcho
    let mut state = TableReminderState::default();
    let handle = state.set_enabled(7, true).unwrap();
    state.fail(handle);
    assert!(!state.is_pending(7));
    assert_eq!(state.failure_count(), 1);
}

#[test]
fn cancelled_write_releases_pending_without_reporting_a_save_failure() {
    // TableReminderViewModelTest.cancelledWriteReleasesPendingWithoutReportingASaveFailure
    let mut state = TableReminderState::default();
    let handle = state.set_enabled(7, true).unwrap();
    state.cancel(handle);
    assert!(!state.is_pending(7));
    assert_eq!(state.failure_count(), 0);
}

#[test]
fn deleted_row_releases_pending_and_late_completion_cannot_restore_it() {
    // TableReminderViewModelTest.deletedRowReleasesPendingAndLateCompletionCannotRestoreIt
    let mut state = TableReminderState::default();
    let handle = state.set_enabled(7, true).unwrap();
    state.acknowledge_observed_tables(Some(&[]));
    assert!(!state.is_pending(7));
    state.complete_success(handle);
    assert!(state.pending_ids().is_empty(), "迟到完成不得复活已删行事务");
}

#[test]
fn one_write_remains_the_limit_while_waiting_for_ui_acknowledgement() {
    // TableReminderViewModelTest.oneWriteRemainsTheLimitWhileWaitingForUiAcknowledgement
    let mut state = TableReminderState::default();
    let handle = state.set_enabled(7, true).unwrap();
    assert!(
        state.set_enabled(7, false).is_none(),
        "在飞期间第二次写被拒"
    );
    state.complete_success(handle);
    assert!(
        state.set_enabled(7, false).is_none(),
        "returned=true 等 ack 期间仍拒"
    );
    assert_eq!(state.writes_log(), vec![(7, true)]);
    assert!(state.is_pending(7));
}

#[test]
fn failure_after_deletion_still_reports_toast_baseline_quirk() {
    // 基线 catch(_: Exception) 里 onFailure() 在身份判定之外 (TableReminderScreen.kt:92-95):
    // 行已删、写迟到失败, pending 不动但 toast 照弹。缺陷保留。
    let mut state = TableReminderState::default();
    let handle = state.set_enabled(7, true).unwrap();
    state.acknowledge_observed_tables(Some(&[]));
    state.fail(handle);
    assert!(state.pending_ids().is_empty());
    assert_eq!(state.failure_count(), 1);
}

#[test]
fn acknowledge_with_null_or_empty_writes_is_a_noop() {
    // :100 observed==null || writes.isEmpty() 早退。
    let mut state = TableReminderState::default();
    let _handle = state.set_enabled(7, true).unwrap();
    state.acknowledge_observed_tables(None);
    assert!(state.is_pending(7), "loading(null) 不释放 pending");
    let empty = TableReminderState::default();
    assert!(empty.pending_ids().is_empty());
}

#[test]
fn inline_card_starts_collapsed_and_toggles_in_place() {
    // TableReminderInlineCardTest: rememberSaveable { mutableStateOf(false) }。
    let mut card = TableReminderCardState::default();
    assert!(!card.expanded);
    card.toggle();
    assert!(card.expanded);
    card.toggle();
    assert!(!card.expanded);
}

#[test]
fn row_enabled_is_id_not_in_pending_and_writes_do_not_collapse_the_card() {
    // TableReminderInlineCardTest.writesList [(7,true),(7,false)]:
    // 展开态下两次开关写入, 卡片保持展开。
    let mut card = TableReminderCardState::default();
    card.toggle();
    let mut state = TableReminderState::default();
    let tables = vec![off_row()];
    let h1 = state.set_enabled(7, true).unwrap();
    let view = table_reminder_view(true, Some(&tables), &state, true, true);
    assert!(!view.rows[0].enabled, "在飞行禁用");
    state.complete_success(h1);
    let on_tables = vec![on_row()];
    state.acknowledge_observed_tables(Some(&on_tables));
    let h2 = state.set_enabled(7, false).unwrap();
    state.complete_success(h2);
    state.acknowledge_observed_tables(Some(&tables));
    assert_eq!(state.writes_log(), vec![(7, true), (7, false)]);
    assert!(card.expanded, "写入不折叠卡片");
}

#[test]
fn glasmio_separator_is_embedded_in_group_or_index_positive() {
    // :243 showTopSeparator = embeddedInGroup || index > 0。
    let state = TableReminderState::default();
    let tables = vec![
        off_row(),
        TableRow {
            id: 8,
            name: "B".into(),
            reminder_enabled: true,
        },
    ];
    let embedded = table_reminder_view(true, Some(&tables), &state, true, true);
    assert!(embedded.rows[0].show_top_separator, "内嵌时首行也有分隔线");
    assert!(embedded.rows[1].show_top_separator);
    let standalone = table_reminder_view(true, Some(&tables), &state, false, true);
    assert!(!standalone.rows[0].show_top_separator);
    assert!(standalone.rows[1].show_top_separator);
    // classic 路径是独立卡片, 无分隔线概念。
    let classic = table_reminder_view(true, Some(&tables), &state, false, false);
    assert!(!classic.rows[0].show_top_separator);
    assert!(!classic.rows[1].show_top_separator);
}

#[test]
fn loading_null_is_not_empty_and_empty_list_shows_empty_text() {
    // :189 tables?.isEmpty() == true: null(加载中) 不显示空文案。
    let state = TableReminderState::default();
    let loading = table_reminder_view(true, None, &state, false, false);
    assert!(!loading.empty_visible);
    assert!(loading.rows.is_empty());
    let empty = table_reminder_view(true, Some(&[]), &state, false, false);
    assert!(empty.empty_visible);
}

#[test]
fn subtitle_key_follows_master_switch_in_both_styles() {
    // :184/:254 masterEnabled ? table_reminder_subtitle : table_reminder_master_off。
    let state = TableReminderState::default();
    for glasmio in [false, true] {
        let on = table_reminder_view(true, None, &state, false, glasmio);
        assert_eq!(on.subtitle_key, "table_reminder_subtitle");
        let off = table_reminder_view(false, None, &state, false, glasmio);
        assert_eq!(off.subtitle_key, "table_reminder_master_off");
    }
}
