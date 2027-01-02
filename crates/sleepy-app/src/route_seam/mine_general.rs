//! B00 路由接缝预埋: `MineRoute::General` 分支绘制体原样搬迁, 行为零变化。
//! 后续 C11a 落地时只改本文件, 不再触碰 main.rs。
//!
//! V09(M-156/I18N-07) 落地: 语言行接 B05 下拉选择器(render::choice_menu),
//! 选中项回传后写穿 `set_language`(GeneralSettingsScreen.kt:73-84
//! `AppPrefs.setLanguage` 对位); 桌面无 `Activity.recreate()`, 下一帧
//! 从 `app.repo.prefs().get_language()` 重新读值即生效, 重开进程后同样
//! 从磁盘偏好重读, 保持选择(验收点一)。
use crate::ShellApp;
use sleepy_app::render::settings::show_general_page;
use sleepy_app::screens::mine::settings::layout::SettingsStyle;
use sleepy_app::theme::palette::WakeUpColorScheme;

pub(crate) fn paint(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    settings_style: SettingsStyle,
) {
    let language_code = app.repo.prefs().get_language();
    let high_refresh_before = app.general_high_refresh;
    let outcome = show_general_page(
        ui,
        scheme,
        settings_style,
        &language_code,
        &mut app.general_language_menu,
        &mut app.general_high_refresh,
        &mut app.general_undo_state,
    );
    if let Some(selected) = outcome.selected_language {
        app.repo.prefs_mut().set_language(selected);
    }
    // GeneralSettingsScreen.kt:101-103 SettingToggleRow.onCheckedChange 双写:
    // AppPrefs.setHighRefresh + HighRefreshRate.apply(桌面无 Activity 刷新率
    // 接口, 窗口实际刷新率由系统/合成器决定, 本层只落盘偏好, 记档于 PR 说明)。
    if app.general_high_refresh != high_refresh_before {
        app.repo
            .prefs_mut()
            .set_high_refresh(app.general_high_refresh);
    }
    // GeneralSettingsScreen.kt:51-55 setUndoDepth 双写: AppPrefs.setUndoDepth +
    // UndoManager.applyMaxDepth, 接缝消费方(本文件)落地写穿偏好并同步正在使用
    // 的撤回管理器, 立刻生效(不需要重开应用)。
    if let Some(depth) = outcome.undo_persist_depth {
        app.repo.prefs_mut().set_undo_depth(depth);
        app.repo.undo_mut().apply_max_depth(depth);
    }
}
