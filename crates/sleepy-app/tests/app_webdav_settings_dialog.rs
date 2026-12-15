//! app-closeout 义务 1: WebDAV 设置对话框会话态契约。
//! 基线 WebDavBackupControls.kt (冻结 b356e2349):
//! - :200-205 五个 remember 初值: serverUrl/username orEmpty,
//!   directory ?: "Sleepy", password 恒空串, passwordVisible=false,
//!   showForgetConfirmation=false;
//! - :319-331 confirm 构造 WebDavConfig(三字段原样) +
//!   passwordForTest/passwordToSave 三分支;
//! - :349-363 移除确认弹窗开合只动 showForgetConfirmation。

use sleepy_app::screens::mine::backup_form::{
    PasswordToSave, SavedWebDavSettings, WebDavConfigDraft, WebDavSettingsDialogState,
};

fn saved() -> SavedWebDavSettings {
    SavedWebDavSettings {
        server_url: "https://dav.example.test/remote".into(),
        directory: "Sleepy/backups".into(),
        username: "alice".into(),
        password: "stored-secret".into(),
        has_stored_password: true,
        password_needs_reentry: false,
    }
}

#[test]
fn android_settings_dialog_open_seeds_remember_defaults_from_initial() {
    let state = WebDavSettingsDialogState::open(Some(&saved()));
    assert_eq!("https://dav.example.test/remote", state.server_url);
    assert_eq!("Sleepy/backups", state.directory);
    assert_eq!("alice", state.username);
    assert_eq!("", state.password, ":203 password remember 无初值恒空串");
    assert!(!state.password_visible, ":204 passwordVisible=false");
    assert!(
        !state.show_forget_confirmation,
        ":205 showForgetConfirmation=false"
    );
}

#[test]
fn android_settings_dialog_open_unconfigured_defaults_directory_sleepy() {
    let state = WebDavSettingsDialogState::open(None);
    assert_eq!("", state.server_url);
    assert_eq!("Sleepy", state.directory, ":201 directory ?: \"Sleepy\"");
    assert_eq!("", state.username);
    assert_eq!("", state.password);
}

#[test]
fn android_settings_dialog_confirm_payload_keeps_stored_password_when_blank() {
    let initial = saved();
    let mut state = WebDavSettingsDialogState::open(Some(&initial));
    state.server_url = "https://new.example.test/dav".into();
    let (config, for_test, to_save) = state.confirm_payload(Some(&initial));
    assert_eq!(
        WebDavConfigDraft {
            server_url: "https://new.example.test/dav".into(),
            directory: "Sleepy/backups".into(),
            username: "alice".into(),
        },
        config,
        ":320 三字段原样构造"
    );
    assert_eq!("stored-secret", for_test, ":323 passwordForTest 取已存密码");
    assert_eq!(
        PasswordToSave::Keep,
        to_save,
        ":328 passwordToSave=null 保留"
    );
}

#[test]
fn android_settings_dialog_confirm_payload_typed_password_overrides() {
    let initial = saved();
    let mut state = WebDavSettingsDialogState::open(Some(&initial));
    state.password = "fresh".into();
    let (_, for_test, to_save) = state.confirm_payload(Some(&initial));
    assert_eq!("fresh", for_test, ":322");
    assert_eq!(PasswordToSave::Typed("fresh".into()), to_save, ":327");
}

#[test]
fn android_settings_dialog_confirm_payload_unconfigured_blank_clears() {
    let state = WebDavSettingsDialogState::open(None);
    let (_, for_test, to_save) = state.confirm_payload(None);
    assert_eq!("", for_test, ":324 else 空串");
    assert_eq!(PasswordToSave::Clear, to_save, ":329 else 空串清除");
}

#[test]
fn android_settings_dialog_forget_confirmation_is_independent_flag() {
    let initial = saved();
    let mut state = WebDavSettingsDialogState::open(Some(&initial));
    state.show_forget_confirmation = true;
    // :355-357 确认移除: 先关确认弹窗再 onForget; 对话框字段不受影响。
    state.show_forget_confirmation = false;
    let (config, _, _) = state.confirm_payload(Some(&initial));
    assert_eq!("https://dav.example.test/remote", config.server_url);
    assert!(!state.show_forget_confirmation);
}
