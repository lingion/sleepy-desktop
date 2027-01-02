//! 托盘菜单文案 (五种语言, 语言码同 screens/mine/settings/general.rs 的 LANGUAGE_OPTIONS)。
//! 未知语言回落简体中文; 未知文案键返回空串。

/// 按语言码与文案键取托盘菜单文字。
pub fn tray_label(language_code: &str, key: &str) -> &'static str {
    match language_code {
        "zh-TW" => match key {
            "tray_toggle_window" => "顯示或隱藏視窗",
            "tray_today" => "今天的課",
            "tray_quit" => "結束",
            _ => "",
        },
        "en" => match key {
            "tray_toggle_window" => "Show or hide window",
            "tray_today" => "Today's classes",
            "tray_quit" => "Quit",
            _ => "",
        },
        "ja" => match key {
            "tray_toggle_window" => "ウィンドウを表示・非表示",
            "tray_today" => "今日の授業",
            "tray_quit" => "終了",
            _ => "",
        },
        "es" => match key {
            "tray_toggle_window" => "Mostrar u ocultar ventana",
            "tray_today" => "Clases de hoy",
            "tray_quit" => "Salir",
            _ => "",
        },
        _ => match key {
            "tray_toggle_window" => "显示或隐藏窗口",
            "tray_today" => "今天的课",
            "tray_quit" => "退出",
            _ => "",
        },
    }
}
