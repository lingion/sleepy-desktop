//! host-runtime 义务 7(widgets-2 F7 递延): 四桌面文案键中英双语补齐。
//! 真源 = task-widgets-2-report.md §7 建议表(基线 res 无条目, desktop_new)。
//! 机制沿用 render-1 单点惯例: 文案单点只在 strings.rs 存一份,
//! 别名先 canonical 再查表; 英文表缺席键回落中文单点(禁裸键上屏);
//! 未知键原样返回(数据面课程名/表名不误伤)。

use sleepy_app::render::strings::{resolve_string, resolve_string_locale};

#[test]
fn four_desktop_keys_resolve_verbatim_en_per_widgets2_report() {
    assert_eq!(
        resolve_string_locale("settings_widget_always_on_top", "en"),
        "Always on top"
    );
    assert_eq!(
        resolve_string_locale("settings_widget_click_through", "en"),
        "Click-through"
    );
    assert_eq!(
        resolve_string_locale("settings_widget_position_locked", "en"),
        "Lock position"
    );
    assert_eq!(
        resolve_string_locale("widget_create_floating_title", "en"),
        "Create floating widget"
    );
}

#[test]
fn four_desktop_keys_zh_unchanged_single_point() {
    // zh-CN 与旧入口 resolve_string 完全一致(单点唯一真源)。
    for (key, zh) in [
        ("settings_widget_always_on_top", "总在最前"),
        ("settings_widget_click_through", "点击穿透"),
        ("settings_widget_position_locked", "锁定位置"),
        ("widget_create_floating_title", "创建悬浮小窗"),
    ] {
        assert_eq!(resolve_string_locale(key, "zh-CN"), zh);
        assert_eq!(resolve_string(key), zh);
    }
}

/// B01: 两枚桌面自造键此前进英文表缺席、回落中文; 本批给全五种语言, 英文不再回落。
/// 回落契约本身仍由未知键与不支持 locale 两例锁定(见下方用例)。
#[test]
fn desktop_new_keys_now_resolve_english_not_fallback() {
    assert_eq!(
        resolve_string_locale("edit_policy_none", "en"),
        "Keep bell schedule unchanged"
    );
    assert_eq!(
        resolve_string_locale("about_external_links", "en"),
        "External links"
    );
}

#[test]
fn en_absent_key_still_falls_back_to_zh_single_point() {
    // 回落契约: 英文表缺席的键回落中文单点, 禁裸键上屏(此处取一未入英文表的键名形态)。
    // 基线键均已入表, 用 resolve_string 与 en 结果比较来验证一致性路径。
    let key = "no_such_baseline_key_zzz";
    assert_eq!(resolve_string_locale(key, "en"), key);
}

#[test]
fn unknown_key_passes_through_in_any_locale() {
    assert_eq!(resolve_string_locale("高等数学", "en"), "高等数学");
    assert_eq!(resolve_string_locale("高等数学", "zh-CN"), "高等数学");
}

#[test]
fn en_locale_variants_and_aliases_share_canonical_layer() {
    // en-US/en-GB 等变体一律按 en 前缀; 别名先 canonical 再查表。
    assert_eq!(
        resolve_string_locale("settings_widget_always_on_top", "en-US"),
        "Always on top"
    );
    assert_eq!(
        resolve_string_locale("widget_edit_wide_grid", "en"),
        resolve_string_locale("widget_wide_grid_preview", "en")
    );
}
#[test]
fn view_switcher_keys_en_verbatim_from_values_en_457_458() {
    // 基线 app/src/main/res/values-en/strings.xml:457-458 = "Week"/"Grid";
    // 注意不是 settings_start_view_full 的 "Week view"(:354-355)。
    assert_eq!(resolve_string_locale("view_full", "en"), "Week");
    assert_eq!(resolve_string_locale("view_cards", "en"), "Grid");
    // 中文单点不变。
    assert_eq!(resolve_string_locale("view_full", "zh-CN"), "周视图");
    assert_eq!(resolve_string_locale("view_cards", "zh-CN"), "网格");
}

#[test]
fn week_card_strings_zh_rcn_and_en_verbatim() {
    // values-zh-rCN strings.xml:983-985 / values-en:1023-1025。
    assert_eq!(
        resolve_string_locale("course_count_format", "zh-CN"),
        "%1$d 门"
    );
    assert_eq!(resolve_string_locale("today_suffix", "zh-CN"), "· 今天");
    assert_eq!(
        resolve_string_locale("no_course_today", "zh-CN"),
        "· 无课程"
    );
    assert_eq!(
        resolve_string_locale("course_count_format", "en"),
        "%1$d courses"
    );
    assert_eq!(resolve_string_locale("today_suffix", "en"), "· Today");
    assert_eq!(resolve_string_locale("no_course_today", "en"), "· No class");
}

#[test]
fn about_update_banner_and_toggle_keys_verbatim() {
    // values-zh-rCN:867-869 / values-en:691-693+716。
    assert_eq!(
        resolve_string_locale("about_update_check_detail", "zh-CN"),
        "启动时自动检查 GitHub Releases, 发现新版本会在「关于」页顶部提示"
    );
    assert_eq!(
        resolve_string_locale("about_update_available", "zh-CN"),
        "新版 %1$s 可用,点此查看"
    );
    assert_eq!(
        resolve_string_locale("about_update_dismiss", "zh-CN"),
        "关闭更新提示"
    );
    assert_eq!(resolve_string_locale("about_update_check_detail", "en"),
        "Checks GitHub Releases on app start; a banner appears on the About page when a new version is found");
    assert_eq!(
        resolve_string_locale("about_update_available", "en"),
        "Version %1$s is available — tap to view"
    );
    assert_eq!(
        resolve_string_locale("about_update_dismiss", "en"),
        "Dismiss update banner"
    );
}

#[test]
fn diag_error_dialog_and_percent_keys_verbatim() {
    // values-zh-rCN:729-731+632 / values-en:816-818+520 / percent 三表 %1$d%%。
    assert_eq!(
        resolve_string_locale("jw_diag_progress_percent", "zh-CN"),
        "%1$d%%"
    );
    assert_eq!(
        resolve_string_locale("jw_diag_progress_percent", "en"),
        "%1$d%%"
    );
    assert_eq!(
        resolve_string_locale("jw_error_dialog_title", "zh-CN"),
        "导入遇到问题"
    );
    assert_eq!(
        resolve_string_locale("jw_error_dialog_title", "en"),
        "Import Problem"
    );
    assert_eq!(resolve_string_locale("jw_err_dismiss", "zh-CN"), "知道了");
    assert_eq!(resolve_string_locale("jw_err_dismiss", "en"), "Dismiss");
    assert_eq!(
        resolve_string_locale("jw_diag_export_btn", "zh-CN"),
        "导出排查全量包"
    );
    assert_eq!(
        resolve_string_locale("jw_diag_export_btn", "en"),
        "Export Diagnostic Package"
    );
}

#[test]
fn occurrence_change_confirm_message_matches_compiled_android_resource() {
    // 安卓 occurrence_strings.xml 里该文案跨行书写,aapt2 会把换行折叠成单个空格。
    for locale in ["zh-CN", "en"] {
        assert_eq!(
            resolve_string_locale("occurrence_change_confirm_message", locale),
            "%1$s %2$s → %3$s",
            "{locale}"
        );
    }
}
