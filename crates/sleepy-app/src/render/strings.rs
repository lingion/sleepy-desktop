//! render-1 修复轮 P2-4: 资源键到中文文案单点解析。
//! 真源 = 基线 android-v110-reference values-zh-rCN 各 strings 文件逐字;
//! 主真源缺席键按基线 Composable 实际显示文案或默认 values 中文定值
//! (settings_grid_show_separators/long_break_spacing 默认 values 即中文);
//! 桌面新增键标 desktop_new(widgets-2 报告 §7 四键 + 模型自造键)。
//! 别名层把桌面模型键映射到基线规范键, 文案只存一份。
//! 未知键原样返回(数据面课程名/表名不误伤); 已知键必出中文。

/// 桌面模型键 → 基线规范键(文案单点只在 TABLE 存一份)。
fn canonical(key: &str) -> &str {
    match key {
        "reminder_master" => "reminder_master_title",
        "reminder_before_class" | "reminder_before_class_toggle" => "reminder_before_class_title",
        "reminder_daily" | "reminder_daily_toggle" => "reminder_daily_title",
        "reminder_date_rules" | "reminder_date_rules_toggle" => "reminder_date_rules_title",
        "reminder_permissions" => "settings_reminder_permissions",
        "reminder_mode" => "reminder_mode_label",
        "reminder_fluid_test" => "reminder_fluid_test_button",
        "reminder_before_minutes" => "reminder_before_minutes_label",
        "reminder_class_dnd" => "reminder_class_dnd_title",
        "reminder_daily_today_toggle" => "reminder_daily_today_toggle_title",
        "reminder_daily_today_time" => "reminder_daily_time_label",
        "reminder_daily_today_preview" => "reminder_daily_preview",
        "reminder_tomorrow_toggle" => "reminder_tomorrow_toggle_title",
        "reminder_tomorrow_time" => "reminder_tomorrow_time_label",
        "backup_description" => "settings_migration_sub",
        "backup_local_create" => "settings_backup_create",
        "backup_local_restore" => "settings_backup_restore",
        "backup_webdav_card" => "webdav_section_title",
        "import_ai" => "import_ai_title",
        "import_existing" => "add_course_from_existing",
        "import_parse" => "import_preview",
        "import_missing_target" => "add_course_no_source",
        "edit_policy_detach_copy" => "schedule_conflict_option_detach_title",
        "edit_policy_create_new" => "schedule_conflict_option_create_title",
        // 基线模板带 %1$s(绑定作息表名), 名字填充归编辑批数据管线, 记档。
        "edit_policy_sync" => "schedule_conflict_option_sync_title",
        "time_slot_rows" => "edit_table_time_slots",
        "settings_undo_field" => "settings_undo_depth_label",
        "grid_scale" | "grid_scale_slider" => "settings_pill_scale",
        "week_scale" | "week_scale_slider" => "settings_pill_week_scale",
        "corner_ratio" | "corner_ratio_slider" => "settings_pill_corner",
        "conflict_stack_inset" => "settings_conflict_stack_inset",
        "conflict_rail_inset" => "settings_conflict_rail_inset",
        "conflict_fold_size" => "settings_conflict_fold_size",
        "after_classes" => "settings_nearest_busy_day_trigger_after_classes",
        "empty_day" => "settings_nearest_busy_day_trigger_empty_day",
        "widget_edit_wide_grid" => "widget_wide_grid_preview",
        "widget_wide_vertical" => "widget_wide_grid_vertical",
        "widget_wide_horizontal" => "widget_wide_grid_horizontal",
        "widget_wide_label_left" => "widget_wide_grid_left",
        "widget_wide_label_right" => "widget_wide_grid_right",
        "widget_edit_appearance" => "widget_appearance_section_title",
        "widget_appearance_reset" => "widget_reset_appearance",
        "widget_edit_schedule" => "widget_edit_section_schedule",
        "widget_edit_alias" => "widget_edit_section_alias",
        "widget_edit_compact_window" => "widget_edit_compact_title",
        "widget_edit_scroll" => "widget_edit_section_scroll",
        "widget_edit_scroll_enable" => "widget_edit_scroll_subtitle",
        "widget_manage_entry" => "widget_manage_title",
        other => other,
    }
}

thread_local! {
    /// 当前界面线程使用的语言标签; 用线程局部而非进程全局, 避免并行测试互相污染。
    static UI_LOCALE: std::cell::RefCell<String> = std::cell::RefCell::new("zh-CN".to_string());
}

/// 设置当前线程的界面语言。语言未变时不重复分配。
pub fn set_ui_locale(locale: &str) {
    UI_LOCALE.with(|cell| {
        let mut current = cell.borrow_mut();
        if current.as_str() != locale {
            *current = locale.to_string();
        }
    });
}

/// 读取当前线程的界面语言。
pub fn current_ui_locale() -> String {
    UI_LOCALE.with(|cell| cell.borrow().clone())
}

/// 键 → 当前界面线程语言对应文案单点。未知键原样返回。
pub fn resolve_string(key: &str) -> String {
    let locale = current_ui_locale();
    resolve_string_locale(key, &locale)
}

/// 当前界面语言的安卓位置参数模板。参数按安卓索引传入，不依赖各语言的出现顺序。
pub fn format_string(key: &str, args: &[&str]) -> String {
    format_string_locale(key, &current_ui_locale(), args)
}

/// 单遍扫描替换模板里的 `%N$s`/`%N$d` 位置占位符(安卓 `context.getString(res, *args)`
/// 的桌面落点)。只扫描 `resolve_string_locale(key, locale)` 取回的模板原文一遍、
/// 按占位符在模板中出现的顺序原样插入参数, 不对已经插入的参数内容再次扫描——
/// 课程名、教室名本身可能含 "%1$s" 这样的字样, 连续 `replace` 会把它当占位符
/// 二次替换, 这里改成单遍线性扫描规避(与 `screens::edit::validation::fmt` 同类
/// 用途, 但那个是连续 `replace`, 不满足这里"参数内容可能含占位符字样"的要求,
/// 故不复用)。
pub fn format_string_locale(key: &str, locale: &str, args: &[&str]) -> String {
    let template = resolve_string_locale(key, locale);
    let bytes = template.as_bytes();
    let mut out = String::with_capacity(template.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let mut j = i + 1;
            while j < bytes.len() && bytes[j].is_ascii_digit() {
                j += 1;
            }
            let has_index = j > i + 1;
            if has_index
                && j < bytes.len()
                && bytes[j] == b'$'
                && j + 1 < bytes.len()
                && (bytes[j + 1] == b's' || bytes[j + 1] == b'd')
            {
                if let Ok(n) = template[i + 1..j].parse::<usize>() {
                    if n >= 1 && n <= args.len() {
                        out.push_str(args[n - 1]);
                        i = j + 2;
                        continue;
                    }
                }
            }
        }
        // 普通字符按 UTF-8 字符边界前进(模板含中文), 不能按字节切。
        let ch_len = template[i..].chars().next().map_or(1, char::len_utf8);
        out.push_str(&template[i..i + ch_len]);
        i += ch_len;
    }
    out
}

/// 五张语言表由 tools/gen_strings.py 从安卓基线 res 全量生成, 见 strings_locales.rs。
/// 解析顺序: 别名层 canonical → 对应 locale 表 → 表缺席回落中文单点(禁裸键上屏)。
/// 未知键在任意 locale 原样返回(数据面课程名/表名不误伤)。
pub fn resolve_string_locale(key: &str, locale: &str) -> String {
    let file_text = match (key, ui_locale_tag(locale)) {
        ("desktop_export_file_exists", "en") => {
            Some("The file already exists. Choose another file name.")
        }
        ("desktop_export_file_exists", "es") => {
            Some("El archivo ya existe. Elige otro nombre de archivo.")
        }
        ("desktop_export_file_exists", "ja") => {
            Some("ファイルは既に存在します。別のファイル名を選んでください。")
        }
        ("desktop_export_file_exists", "zh-TW") => Some("檔案已存在，請選擇其他檔案名稱。"),
        ("desktop_export_file_exists", _) => Some("文件已存在，请选择其他文件名。"),
        ("desktop_export_absolute_path", "en") => Some("Enter a complete file path."),
        ("desktop_export_absolute_path", "es") => Some("Introduce una ruta de archivo completa."),
        ("desktop_export_absolute_path", "ja") => Some("完全なファイルパスを入力してください。"),
        ("desktop_export_absolute_path", "zh-TW") => Some("請輸入完整檔案路徑。"),
        ("desktop_export_absolute_path", _) => Some("请输入完整文件路径。"),
        ("desktop_save_to_file", "en") => Some("Save to file"),
        ("desktop_save_to_file", "es") => Some("Guardar en archivo"),
        ("desktop_save_to_file", "ja") => Some("ファイルに保存"),
        ("desktop_save_to_file", "zh-TW") => Some("儲存到檔案"),
        ("desktop_save_to_file", _) => Some("保存到文件"),
        ("desktop_diagnostic_file_filter", "en") => Some("Diagnostic package (ZIP)"),
        ("desktop_diagnostic_file_filter", "es") => Some("Paquete de diagnóstico (ZIP)"),
        ("desktop_diagnostic_file_filter", "ja") => Some("診断パッケージ（ZIP）"),
        ("desktop_diagnostic_file_filter", "zh-TW") => Some("排查包（ZIP）"),
        ("desktop_diagnostic_file_filter", _) => Some("排查包（ZIP）"),
        ("desktop_file_reveal", "en") => Some("Show in file manager"),
        ("desktop_file_reveal", "es") => Some("Mostrar en el gestor de archivos"),
        ("desktop_file_reveal", "ja") => Some("ファイルマネージャーで表示"),
        ("desktop_file_reveal", "zh-TW") => Some("在檔案管理員中顯示"),
        ("desktop_file_reveal", _) => Some("在文件管理器中显示"),
        ("desktop_file_reveal_failed", "en") => {
            Some("The file was saved, but its folder could not be opened. Open: %1$s")
        }
        ("desktop_file_reveal_failed", "es") => {
            Some("El archivo se guardó, pero no se pudo abrir su carpeta. Abre: %1$s")
        }
        ("desktop_file_reveal_failed", "ja") => {
            Some("ファイルは保存されましたが、フォルダーを開けませんでした。保存先：%1$s")
        }
        ("desktop_file_reveal_failed", "zh-TW") => {
            Some("檔案已儲存，但無法開啟所在資料夾。請開啟：%1$s")
        }
        ("desktop_file_reveal_failed", _) => Some("文件已保存，但无法打开所在文件夹。请打开：%1$s"),
        _ => None,
    };
    if let Some(text) = file_text {
        return text.to_owned();
    }
    if key == "desktop_backup_file_filter" {
        return match ui_locale_tag(locale) {
            "en" => "Sleepy backup",
            "es" => "Copia de seguridad de Sleepy",
            "ja" => "Sleepy バックアップ",
            "zh-TW" => "Sleepy 備份檔案",
            _ => "Sleepy 备份文件",
        }
        .to_owned();
    }
    // 桌面文件导出和日历分享共用的路径字段没有安卓资源键。
    if key == "desktop_save_path" {
        return match ui_locale_tag(locale) {
            "en" => "Save path",
            "es" => "Ruta de guardado",
            "ja" => "保存先",
            "zh-TW" => "儲存路徑",
            _ => "保存路径",
        }
        .to_owned();
    }
    // C09g 第 6 步: 导出页/分享面板"待写文件"卡片没有安卓资源键对位
    // (安卓直接走系统分享, 没有这个中间态卡片), 按桌面新增键口径补齐。
    if key == "desktop_export_generated_file" {
        return match ui_locale_tag(locale) {
            "en" => "Generated file: %1$s (%2$d bytes)",
            "es" => "Archivo generado: %1$s (%2$d bytes)",
            "ja" => "生成したファイル：%1$s（%2$d バイト）",
            "zh-TW" => "已生成檔案：%1$s（%2$d 位元組）",
            _ => "已生成文件：%1$s（%2$d 字节）",
        }
        .to_owned();
    }
    if key == "desktop_export_write_file" {
        return match ui_locale_tag(locale) {
            "en" => "Write file",
            "es" => "Escribir archivo",
            "ja" => "ファイルに書き込む",
            "zh-TW" => "寫入檔案",
            _ => "写入文件",
        }
        .to_owned();
    }
    // 桌面落盘用完整路径(用户可改), 与安卓 export_saved_to 的 %1$s=文件名
    // 语义不同, 另开一个桌面键。
    if key == "desktop_export_saved_to" {
        return match ui_locale_tag(locale) {
            "en" => "Saved to %1$s",
            "es" => "Guardado en %1$s",
            "ja" => "%1$s に保存しました",
            "zh-TW" => "已儲存到 %1$s",
            _ => "已保存到 %1$s",
        }
        .to_owned();
    }
    let key = canonical(key);
    let found = if locale.starts_with("en") {
        super::strings_locales::en_table(key)
    } else if locale.starts_with("es") {
        super::strings_locales::es_table(key)
    } else if locale.starts_with("ja") {
        super::strings_locales::ja_table(key)
    } else if is_traditional_chinese(locale) {
        super::strings_locales::zh_tw_table(key)
    } else {
        None
    };
    match found {
        Some(text) => text.to_string(),
        None => super::strings_locales::zh_table(key).to_string(),
    }
}

/// 偏好语言 → 规范标签(zh / en / es / ja / zh-TW); 其余一律 zh, 与 resolve_string_locale 分发同口径。
pub fn ui_locale_tag(locale: &str) -> &'static str {
    if locale.starts_with("en") {
        "en"
    } else if locale.starts_with("es") {
        "es"
    } else if locale.starts_with("ja") {
        "ja"
    } else if is_traditional_chinese(locale) {
        "zh-TW"
    } else {
        "zh"
    }
}

/// zh-TW / zh_TW / zh-Hant(-*) 都落到繁体表; zh-CN 与裸 zh 仍是简体。
fn is_traditional_chinese(locale: &str) -> bool {
    let l = locale.replace('_', "-").to_ascii_lowercase();
    l.starts_with("zh-tw") || l.starts_with("zh-hk") || l.starts_with("zh-hant")
}

// N3: 画廊标题决策唯一真源 = screens/widgets/gallery.rs 已锁单点
// collapsed_display_name(:375-378 base+多尺寸) / expanded_display_name(:431-433 base only)。
// render 层原 gallery_group_title 重写决策且放置错位, 已删除; 调用点直接消费已锁单点。

#[cfg(test)]
mod ui_locale_tests {
    use super::*;

    #[test]
    fn positional_formatting_keeps_android_order_and_never_reformats_arguments() {
        assert_eq!(
            format_string_locale("%2$s / %1$d / %2$s", "en", &["7", "%1$d"]),
            "%1$d / 7 / %1$d"
        );
        assert_eq!(
            format_string_locale("course_week_range", "en", &["%2$d", "1", "16"]),
            "%2$d (Week 1-16)"
        );
        assert_eq!(
            format_string_locale("course_week_range", "zh-CN", &["1-2节", "1", "16"]),
            "1-2节 (1-16周)"
        );
    }

    #[test]
    fn default_locale_is_zh_cn() {
        let text = resolve_string("reminder_master");
        assert_eq!(text, resolve_string_locale("reminder_master", "zh-CN"));
    }

    #[test]
    fn set_ui_locale_en_switches_resolve_string() {
        set_ui_locale("en");
        let text = resolve_string("reminder_master");
        assert_eq!(text, resolve_string_locale("reminder_master", "en"));
        set_ui_locale("zh-CN");
    }

    #[test]
    fn set_ui_locale_zh_tw_switches_resolve_string() {
        set_ui_locale("zh-TW");
        let text = resolve_string("reminder_master");
        assert_eq!(text, resolve_string_locale("reminder_master", "zh-TW"));
        set_ui_locale("zh-CN");
    }

    #[test]
    fn other_thread_is_not_affected() {
        set_ui_locale("en");
        let handle = std::thread::spawn(|| {
            // 新线程默认仍是 zh-CN, 不受主线程 set_ui_locale("en") 影响。
            assert_eq!(current_ui_locale(), "zh-CN");
            resolve_string("reminder_master")
        });
        let other_text = handle.join().unwrap();
        assert_eq!(
            other_text,
            resolve_string_locale("reminder_master", "zh-CN")
        );
        assert_eq!(current_ui_locale(), "en");
        set_ui_locale("zh-CN");
    }
}
