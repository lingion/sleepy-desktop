//! render-1 修复轮 P2-4: 资源键到中文文案单点解析。
//! 真源 = 基线 values-zh-rCN 各 strings 文件逐字; 主真源缺席键按
//! 基线 Composable 实际显示文案或默认 values 中文定值;
//! 桌面新增键(desktop_new)按 widgets-2 报告 §7 建议文案。
//! 禁裸键上屏: 全部绘制消费点必须经本单点。

use sleepy_app::render::strings::resolve_string;

#[path = "support/widget_gallery.rs"]
mod widget_gallery_fixture;

#[test]
fn settings_family_resolves_verbatim_zh() {
    assert_eq!(resolve_string("settings_language"), "语言 / Language");
    assert_eq!(resolve_string("settings_high_refresh"), "高刷新率");
    assert_eq!(resolve_string("settings_undo_depth"), "撤回保留步数");
    assert_eq!(resolve_string("settings_undo_mode"), "保留方式");
    assert_eq!(resolve_string("settings_undo_off"), "关闭");
    assert_eq!(resolve_string("settings_undo_limited"), "指定步数");
    assert_eq!(resolve_string("settings_undo_unlimited"), "无限");
    assert_eq!(resolve_string("settings_performance"), "性能");
    assert_eq!(resolve_string("settings_editing"), "编辑操作");
    assert_eq!(resolve_string("theme_appearance"), "外观");
    assert_eq!(resolve_string("appearance_section_theme"), "主题色彩");
    assert_eq!(resolve_string("appearance_section_dock_theme"), "界面风格");
    assert_eq!(
        resolve_string("appearance_section_course_color"),
        "课程配色"
    );
    assert_eq!(resolve_string("settings_appearance_navigation"), "底部导航");
    assert_eq!(resolve_string("settings_grid_sub_info"), "网格卡片副信息");
    assert_eq!(resolve_string("settings_holiday_style"), "灰显样式");
    assert_eq!(
        resolve_string("settings_table_reminder_scope"),
        "需要提醒的课表"
    );
    assert_eq!(
        resolve_string("settings_reminder_permissions_attention"),
        "提醒权限需要处理"
    );
    assert_eq!(resolve_string("settings_visible_days"), "显示星期");
    assert_eq!(
        resolve_string("settings_week_two_column_balance"),
        "按课程数平衡"
    );
}

#[test]
fn manage_import_edit_family_resolves_verbatim_zh() {
    assert_eq!(resolve_string("edit_table_name"), "课表名称");
    assert_eq!(resolve_string("edit_table_start_date"), "学期开始日期");
    assert_eq!(resolve_string("edit_table_max_week"), "总周数");
    assert_eq!(resolve_string("edit_table_delete"), "删除课表");
    assert_eq!(resolve_string("time_slot_rows"), "作息表");
    assert_eq!(resolve_string("import_jw"), "教务直连");
    assert_eq!(resolve_string("import_paste"), "粘贴课表文本");
    assert_eq!(resolve_string("import_file"), "从文件导入");
    assert_eq!(resolve_string("import_ai"), "AI 截图转换");
    assert_eq!(resolve_string("import_existing"), "从现有课表");
    assert_eq!(resolve_string("import_parse"), "预览导入");
    assert_eq!(
        resolve_string("import_missing_target"),
        "没有其他可用课表，请先添加课表"
    );
    assert_eq!(resolve_string("edit_policy_detach_copy"), "只改本课表作息");
    assert_eq!(
        resolve_string("edit_policy_create_new"),
        "新建独立作息表并绑定"
    );
}

#[test]
fn backup_about_reminder_family_resolves_verbatim_zh() {
    assert_eq!(
        resolve_string("backup_description"),
        "打包全部课表、作息、偏好与小组件配置为 .sleepybackup 文件，可在新设备上恢复"
    );
    assert_eq!(resolve_string("backup_local_create"), "创建完整备份");
    assert_eq!(resolve_string("backup_local_restore"), "从备份恢复");
    assert_eq!(resolve_string("backup_webdav_card"), "WebDAV 备份");
    assert_eq!(
        resolve_string("about_version_detail"),
        "版本 %1$s（构建 %2$d）"
    );
    assert_eq!(resolve_string("about_update_check"), "自动检查更新");
    assert_eq!(resolve_string("about_source"), "开源地址");
    assert_eq!(resolve_string("about_license_title"), "开源声明");
    assert_eq!(resolve_string("about_privacy"), "隐私政策");
    assert_eq!(resolve_string("about_author"), "作者");
    assert_eq!(resolve_string("about_update"), "获取更新");
    assert_eq!(resolve_string("about_qq_title"), "QQ 交流群");
    assert_eq!(resolve_string("about_feedback"), "反馈与建议");
    assert_eq!(resolve_string("reminder_master"), "开启提醒");
    assert_eq!(resolve_string("reminder_before_class"), "每节课前提醒");
    assert_eq!(resolve_string("reminder_daily"), "每日提醒");
    assert_eq!(resolve_string("reminder_date_rules"), "按日期设置提醒");
    assert_eq!(resolve_string("reminder_permissions"), "权限与后台运行");
    assert_eq!(resolve_string("reminder_mode"), "提醒形态");
    assert_eq!(resolve_string("reminder_fluid_test"), "流体云测试");
    assert_eq!(resolve_string("reminder_before_minutes"), "提前");
    assert_eq!(resolve_string("reminder_class_dnd"), "上课自动勿扰");
    assert_eq!(resolve_string("reminder_daily_today_toggle"), "今日摘要");
    assert_eq!(resolve_string("reminder_daily_today_time"), "今日摘要时间");
    assert_eq!(resolve_string("reminder_tomorrow_toggle"), "明日预告");
    assert_eq!(resolve_string("reminder_tomorrow_time"), "明日预告时间");
}

#[test]
fn widget_family_resolves_verbatim_zh_and_desktop_new() {
    assert_eq!(resolve_string("today_today"), "今天");
    assert_eq!(resolve_string("today_nav_back_to_today"), "回到今天");
    assert_eq!(
        resolve_string("schedule_nearest_busy_day"),
        "最近有课的一天"
    );
    assert_eq!(
        resolve_string("widget_manage_title"),
        "添加或管理桌面小组件"
    );
    assert_eq!(
        resolve_string("widget_manage_entry"),
        "添加或管理桌面小组件"
    );
    assert_eq!(resolve_string("widget_gallery_title"), "添加小组件");
    // N2: 五大档标签逐字对 values-zh-rCN(:3/7/8/9/11), 无「· 大」后缀;
    // 尺寸区分归画廊 collapsed_display_name, 禁给键加后缀。
    assert_eq!(resolve_string("widget_today_label"), "今日课程");
    assert_eq!(resolve_string("widget_twoday_label"), "最近两天");
    assert_eq!(resolve_string("widget_week_grid_label"), "本周课表（网格）");
    assert_eq!(resolve_string("widget_week_list_label"), "本周课表（列表）");
    assert_eq!(
        resolve_string("widget_week_view_label"),
        "本周课表（周视图）"
    );
    assert_eq!(
        resolve_string("widget_week_grid_vertical_label"),
        "本周课表（竖向七天）· 4×2"
    );
    assert_eq!(
        resolve_string("widget_edit_default_label"),
        "默认（跟随当前课表）"
    );
    assert_eq!(resolve_string("widget_edit_alias"), "课程名显示");
    assert_eq!(resolve_string("widget_edit_schedule"), "呈现的课表");
    assert_eq!(resolve_string("widget_edit_scroll"), "滚动方式");
    assert_eq!(resolve_string("widget_edit_compact_window"), "三天窗口");
    assert_eq!(resolve_string("widget_edit_appearance"), "小组件外观");
    assert_eq!(resolve_string("widget_appearance_reset"), "恢复默认外观");
    assert_eq!(resolve_string("widget_wide_vertical"), "竖向七天，逐节推进");
    assert_eq!(
        resolve_string("widget_wide_horizontal"),
        "横向三天，逐日推进"
    );
    assert_eq!(resolve_string("widget_wide_label_left"), "星期标签放左侧");
    assert_eq!(resolve_string("widget_wide_label_right"), "星期标签放右侧");
    assert_eq!(
        resolve_string("widget_wide_grid_empty"),
        "当前预览日期内没有课程"
    );
    // widgets-2 §7 四键 desktop_new 建议文案。
    assert_eq!(resolve_string("settings_widget_always_on_top"), "总在最前");
    assert_eq!(resolve_string("settings_widget_click_through"), "点击穿透");
    assert_eq!(
        resolve_string("settings_widget_position_locked"),
        "锁定位置"
    );
    assert_eq!(
        resolve_string("widget_create_floating_title"),
        "创建悬浮小窗"
    );
}

#[test]
fn version_detail_format_fills_two_slots_in_order() {
    let out = resolve_string("about_version_detail")
        .replacen("%1$s", "1.1.0", 1)
        .replacen("%2$d", "10100", 1);
    assert_eq!(out, "版本 1.1.0（构建 10100）");
}

#[test]
fn gallery_titles_consume_locked_single_points_semantics() {
    // N3(基线 WidgetGalleryScreen.kt:375-378/:431-433): 标题决策唯一真源 =
    // screens/widgets/gallery.rs 已锁单点。展开组头 = 仅基名(无后缀);
    // 折叠卡 = 基名 +（多尺寸）后缀(多尺寸组)。render 层禁重写决策。
    use sleepy_app::screens::widgets::gallery::{collapsed_display_name, expanded_display_name};
    let groups = sleepy_app::widgets::gallery::build_groups();
    for group in &groups {
        let full = resolve_string(group.primary_variant.display_name_res);
        let expanded = expanded_display_name(group, &full);
        assert!(!expanded.contains('_'), "组头不得裸键上屏: {expanded}");
        assert!(!expanded.contains(" · "), "展开组头应取基名: {expanded}");
        assert!(
            !expanded.contains("（多尺寸）"),
            "展开组头无后缀(基线 :431-433): {expanded}"
        );
        let suffix_format = resolve_string("widget_multi_size_suffix");
        let collapsed = collapsed_display_name(group, &full, &suffix_format);
        assert!(!collapsed.contains('_'), "折叠卡不得裸键上屏: {collapsed}");
        assert!(!collapsed.contains(" · "), "折叠卡应取基名: {collapsed}");
        if group.is_multi_size {
            assert!(
                collapsed.ends_with("（多尺寸）"),
                "多尺寸折叠卡带后缀(基线 :375-378): {collapsed}"
            );
            assert_eq!(collapsed, format!("{expanded}（多尺寸）"));
        } else {
            assert_eq!(collapsed, expanded, "单尺寸折叠卡无后缀");
        }
    }
}

#[test]
fn collapsed_display_name_follows_suffix_format_argument() {
    // collapsed_display_name 不再写死中文括号, 后缀文案完全来自调用方传入的
    // 格式串(widget_multi_size_suffix, %1$s 占位基名); 换一种语言的格式串
    // 就应该换一种语言的后缀, 不随本函数本身变化。
    use sleepy_app::screens::widgets::gallery::collapsed_display_name;
    let groups = sleepy_app::widgets::gallery::build_groups();
    let multi = groups
        .iter()
        .find(|g| g.is_multi_size)
        .expect("基线数据应至少有一个多尺寸组");
    let single = widget_gallery_fixture::single_size_group(multi.clone());
    let multi_full = resolve_string(multi.primary_variant.display_name_res);
    let single_full = resolve_string(single.primary_variant.display_name_res);
    let multi_base =
        sleepy_app::screens::widgets::gallery::expanded_display_name(multi, &multi_full);
    let single_base =
        sleepy_app::screens::widgets::gallery::expanded_display_name(&single, &single_full);
    let en_format = "%1$s (Multi-size)";
    assert_eq!(
        collapsed_display_name(multi, &multi_full, en_format),
        format!("{multi_base} (Multi-size)"),
        "多尺寸组应按传入格式串拼出后缀"
    );
    assert_eq!(
        collapsed_display_name(&single, &single_full, en_format),
        single_base,
        "单尺寸组不消费格式串, 只出基名"
    );
}

#[test]
fn unknown_key_falls_back_to_itself_but_known_never_leaks() {
    // 未知键原样返回(数据面文本不误伤); 已知键必须出中文。
    assert_eq!(resolve_string("高等数学"), "高等数学");
    for key in [
        "settings_language",
        "settings_undo_mode",
        "backup_description",
        "import_parse",
        "edit_policy_sync",
        "time_slot_rows",
        "reminder_master",
        "widget_edit_wide_grid",
        "widget_wide_vertical",
        "settings_widget_always_on_top",
    ] {
        let out = resolve_string(key);
        assert_ne!(out, key, "已知键 {key} 不得透传");
        assert!(
            out.chars().any(|c| c > '\u{4E00}'),
            "已知键 {key} 应出中文: {out}"
        );
    }
}
