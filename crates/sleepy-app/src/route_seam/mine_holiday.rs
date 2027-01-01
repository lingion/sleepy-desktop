//! parity100 批次 4: `MineRoute::Holiday` 真实页首段——年份翻页卡
//! (G10-058, `HolidaySettingsScreen.kt:264-301`) 与数据源卡
//! (G10-059, `:303-347`、`:524-556`)。此前原样挪用
//! `holiday_rows(true)`（显示设置页灰显三行), 子页标题与内容不符
//! (G10-057 的证据之一)。
//!
//! 调休说明卡/映射卡/日期管理组/维护组(`:352-877`)属同一 `G10-057`
//! 但分属 G10-060 起的后续条目, 本批(4/D)不实现, 留白不画(不做比安卓多
//! 的行为), 待后续批次按台账顺序补齐——映射卡已于 E 批接入, 日期管理组
//! 已于 F 批(plan_HOLIDAY_DATA.md)接入, 维护组已于 G 批接入, 编辑弹窗(H)与
//! 两个占位路由入口的收敛接线(I)仍留白待后续批次。
//!
//! parity100 批次 D(plan_HOLIDAY_DATA.md): 数据源卡与年份翻页卡改接
//! `ShellApp::holiday_pipeline`(`host::holiday_fetch_pipeline::
//! HolidayFetchPipeline`)真实数据——`get_year_entries` 对位
//! `HolidayManager.getYearEntries`(内存→磁盘→后台网络); 刷新按钮调
//! `refresh_year_entries` 对位 `refreshYearEntries`; 加载中/失败/已加载
//! 三态落点见 `screens::mine::settings::holiday::holiday_data_source_ui_state`
//! (对位 `HolidaySettingsScreen.load`:218-226)。桌面无协程挂起点, 后台
//! 线程结果经 `drain_results` 逐帧回收(由 `ShellApp::update` 每帧调用
//! 一次, 本文件不重复调用), 数据可见性因此滞后一帧, 不改变落槽语义
//! (见 `holiday_fetch_pipeline.rs` 文件头说明)。
use std::collections::HashSet;

use chrono::Datelike;

use crate::ShellApp;
use sleepy_app::render::strings::resolve_string_locale;
use sleepy_app::screens::mine::settings::holiday::active_table_name;
use sleepy_app::screens::mine::settings::holiday::{
    build_transfer_card, compute_holiday_dates, compute_workday_dates, data_source_action,
    data_source_line, holiday_data_source_ui_state, maintenance_visible, orphan_entries,
    restore_range, transfer_group_key, year_next_enabled, year_prev_enabled, DataSourceLine,
    DataSourceUiState, ExpansionState, MAX_YEAR, MIN_YEAR, SOURCE_ACTION_TOUCH_TARGET_DP,
};
use sleepy_app::screens::mine::settings::holiday::{save_range, EditingTarget};
use sleepy_app::screens::mine::settings::holiday_date_management::paint_date_management_group;
use sleepy_app::screens::mine::settings::holiday_edit_dialog::{
    paint_holiday_edit_dialog, DialogAction,
};
use sleepy_app::screens::mine::settings::holiday_maintenance::paint_maintenance_group;
use sleepy_app::screens::mine::settings::holiday_transfer_card::paint_transfer_card;
use sleepy_app::screens::mine::settings::layout::{group_corner_dp, SettingsStyle, CARD_GAP_DP};
use sleepy_app::theme::palette::WakeUpColorScheme;
use sleepy_core::prefs::holiday::TYPE_PUBLIC_HOLIDAY;

fn year_id(ui: &egui::Ui, page_key: Option<i64>) -> egui::Id {
    ui.scope_id().with(("holiday_settings_year", page_key))
}

/// 页面当前显示课表 id 的暂存位: 仅本页自己的状态, 换表下拉只改这里,
/// 不改全局 `pipeline.selected_table_id()`。以 `page_key`(打开时携带的
/// `initial_table_id`)为 salt, 因此换一张课表重新打开本页
/// (`page_key` 不同)时自然落到一个全新的 key, 不会残留上一次打开时
/// 页内切换留下的状态。
fn active_table_state_id(ui: &egui::Ui, page_key: Option<i64>) -> egui::Id {
    ui.scope_id()
        .with(("holiday_settings_active_table", page_key))
}

/// 映射卡展开集 id (:144-147 `remember(year, activeTableId)`): 换年/换表
/// 重置, 本批(E)起首次消费 `holiday::ExpansionState`。
fn transfer_expansion_id(ui: &egui::Ui, year: i32, active_table_id: Option<i64>) -> egui::Id {
    ui.scope_id()
        .with(("holiday_settings_transfer_expansion", year, active_table_id))
}

/// 批次F起: 日期管理组行点击/新增按钮产出的编辑目标暂存位; H 批起由本文件
/// 接棒每帧调用 `paint_holiday_edit_dialog` 消费并处理 Save/Delete/Cancel。
fn editing_target_id(ui: &egui::Ui, page_key: Option<i64>) -> egui::Id {
    ui.scope_id()
        .with(("holiday_settings_editing_target", page_key))
}

/// 卡片外框 (SettingsLayout.groupShape)。
fn card_frame(scheme: &WakeUpColorScheme, settings_style: SettingsStyle) -> egui::Frame {
    egui::Frame::new()
        .fill(scheme.surface_container)
        .corner_radius(egui::CornerRadius::same(
            group_corner_dp(settings_style) as u8
        ))
}

/// 年份翻页卡 (:264-301): 居中 Row, 两侧翻页按钮按 MIN_YEAR/MAX_YEAR 禁用。
fn paint_year_pager(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    settings_style: SettingsStyle,
    string: &impl Fn(&str) -> String,
    year: &mut i32,
) {
    card_frame(scheme, settings_style)
        .inner_margin(egui::Margin::symmetric(8, 4))
        .show(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.horizontal(|ui| {
                    let prev = ui.add_enabled(
                        year_prev_enabled(*year),
                        egui::Button::new("‹").frame(false),
                    );
                    let prev_clicked = prev.clicked();
                    prev.on_hover_text(string("holiday_year_prev"));
                    if prev_clicked {
                        *year -= 1;
                    }
                    ui.add_space(16.0);
                    ui.label(
                        egui::RichText::new(year.to_string())
                            .strong()
                            .color(scheme.on_surface),
                    );
                    ui.add_space(16.0);
                    let next = ui.add_enabled(
                        year_next_enabled(*year),
                        egui::Button::new("›").frame(false),
                    );
                    let next_clicked = next.clicked();
                    next.on_hover_text(string("holiday_year_next"));
                    if next_clicked {
                        *year += 1;
                    }
                });
            });
        });
    *year = (*year).clamp(MIN_YEAR, MAX_YEAR);
}

/// 数据源卡 (:303-347, :524-556): 标题+标签同行+刷新动作, 失败/空行二选一。
fn paint_data_source_card(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    settings_style: SettingsStyle,
    string: &impl Fn(&str) -> String,
    state: DataSourceUiState,
) -> bool {
    let mut refresh_clicked = false;
    card_frame(scheme, settings_style)
        .inner_margin(egui::Margin::symmetric(16, 6))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    egui::RichText::new(string("holiday_data_source"))
                        .strong()
                        .color(scheme.on_surface),
                );
                ui.add_space(10.0);
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(string("holiday_source_label"))
                            .small()
                            .color(scheme.on_surface_variant),
                    )
                    .truncate(),
                );
                let action = data_source_action(matches!(state, DataSourceUiState::Loading));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.set_min_size(egui::vec2(
                        SOURCE_ACTION_TOUCH_TARGET_DP,
                        SOURCE_ACTION_TOUCH_TARGET_DP,
                    ));
                    if action.is_loading {
                        ui.add(egui::Spinner::new().size(20.0));
                    } else {
                        // 刷新字形字面量(无网络键, 非文案表字符): HolidayDataSourceAction
                        // 对应 Icons.Rounded.Refresh, 此处用等宽符号占位绘制。
                        let refresh =
                            ui.add_enabled(action.clickable, egui::Button::new("⟳").frame(false));
                        if refresh.clicked() {
                            refresh_clicked = true;
                        }
                    }
                });
            });
            match data_source_line(state) {
                DataSourceLine::Failed => {
                    ui.add_space(4.0);
                    ui.colored_label(scheme.error, string("holiday_data_failed"));
                    ui.add_space(6.0);
                }
                DataSourceLine::Empty => {
                    ui.add_space(4.0);
                    ui.colored_label(scheme.on_surface_variant, string("holiday_data_empty"));
                    ui.add_space(6.0);
                }
                DataSourceLine::None => {}
            }
        });
    refresh_clicked
}

/// 调休说明卡 (:352-391): 标题 + 副标题(按是否有活跃课表二选一) + 正文 +
/// 课表切换下拉(仅 activeTableId!=null && tables.size>1 时出现, :379)。
/// `active_table_id` 是本页自己当前显示的课表(不是全局选中课表); 下拉
/// 选中只把新值返回给调用方落到页面自己的暂存位, 不改全局选中课表。
fn paint_makeup_info_card(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    settings_style: SettingsStyle,
    string: &impl Fn(&str) -> String,
    tables: &[(i64, String)],
    active_table_id: Option<i64>,
) -> Option<i64> {
    let show_dropdown = active_table_id.is_some() && tables.len() > 1;
    let subtitle_key = if active_table_id.is_none() {
        "holiday_makeup_no_table"
    } else {
        "holiday_makeup_subtitle"
    };
    let mut select: Option<i64> = None;
    card_frame(scheme, settings_style)
        .inner_margin(egui::Margin::same(16))
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                ui.label(
                    egui::RichText::new(string("holiday_makeup_title"))
                        .strong()
                        .color(scheme.on_surface),
                );
                ui.colored_label(scheme.on_surface_variant, string(subtitle_key));
                ui.label(
                    egui::RichText::new(string("holiday_mapping_explanation"))
                        .color(scheme.on_surface),
                );
                if show_dropdown {
                    ui.add_space(4.0);
                    let current = active_table_name(tables, active_table_id);
                    egui::ComboBox::from_id_salt("holiday_table_switch")
                        .selected_text(current.unwrap_or_default())
                        .show_ui(ui, |ui| {
                            for (id, name) in tables {
                                let chosen = active_table_id == Some(*id);
                                if ui.selectable_label(chosen, name).clicked() {
                                    select = Some(*id);
                                }
                            }
                        });
                }
            });
        });
    select
}

pub(crate) fn paint(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    settings_style: SettingsStyle,
    initial_table_id: Option<i64>,
) {
    sleepy_app::render::settings::with_settings_page_insets(
        ui,
        sleepy_app::render::settings::HOLIDAY_PAGE_MARGIN,
        |ui| {
            paint_content(app, ui, scheme, settings_style, initial_table_id);
        },
    );
}

fn paint_content(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    settings_style: SettingsStyle,
    initial_table_id: Option<i64>,
) {
    let locale = app.repo.prefs().get_language();
    let string = |key: &str| resolve_string_locale(key, &locale);
    let default_year = app.data_now().date().year();
    let year_id = year_id(ui, initial_table_id);
    let mut year = ui
        .ctx()
        .data(|d| d.get_temp::<i32>(year_id))
        .unwrap_or(default_year)
        .clamp(MIN_YEAR, MAX_YEAR);

    // 批次D: 年份翻页改变 `year` 后, 本函数每帧都会再调一次
    // `get_year_entries(year)`——命中内存直接回, 否则按需发起一次后台
    // 取数(对位 Android `LaunchedEffect(year)` 换年触发 `load(year)`,
    // 桌面无协程挂起点改用"每帧按当前 year 请求, 管线内部去重"等价形状)。
    let entries = app
        .holiday_pipeline
        .get_year_entries(app.repo.prefs_mut(), year);
    let is_loading = app.holiday_pipeline.is_year_loading(year);
    let fetch_failed = app.holiday_pipeline.is_year_fetch_failed(year);
    let state = holiday_data_source_ui_state(is_loading, entries.is_empty(), fetch_failed);

    let mut refresh_clicked = false;
    ui.vertical(|ui| {
        paint_year_pager(ui, scheme, settings_style, &string, &mut year);
        ui.add_space(CARD_GAP_DP);
        refresh_clicked = paint_data_source_card(ui, scheme, settings_style, &string, state);
    });
    if refresh_clicked {
        // refreshYearEntries(:249-262) 对位: 强制旁路缓存重新拉取。
        app.holiday_pipeline
            .refresh_year_entries(app.repo.prefs_mut(), year);
    }

    ui.add_space(CARD_GAP_DP);
    let table_state_id = active_table_state_id(ui, initial_table_id);
    let global_active_table_id = app.pipeline.selected_table_id();
    let mut active_table_id = ui
        .ctx()
        .data(|d| d.get_temp::<Option<i64>>(table_state_id))
        .unwrap_or_else(|| initial_table_id.or(global_active_table_id));
    let tables: Vec<(i64, String)> = app
        .pipeline
        .tables()
        .iter()
        .map(|t| (t.id, t.name.clone()))
        .collect();
    if let Some(picked) = paint_makeup_info_card(
        ui,
        scheme,
        settings_style,
        &string,
        &tables,
        active_table_id,
    ) {
        // 页内切换课表 (:118 `initialTableId ?: tableId` 消费点之一): 只改
        // 本页自己的暂存位, 不调 `pipeline.select_table`, 不改全局选中课表。
        active_table_id = Some(picked);
    }

    // parity100 批次E/F(plan_HOLIDAY_DATA.md): 放假日段映射卡 (:386-411 起卡,
    // :634-708 HolidayTransferCard) 与日期管理组 (:413-455)。`merged` 就地重
    // 合并(覆盖+本年网络条目, 不重新走网络), 对位 :395 注释行为。两者共用同一
    // `expandedGroups` 展开集(:144-147 换年/换表重置), 不以 holidaySegments
    // 是否为空为条件——安卓 :413 的日期管理组是 `merged != null` 下的平级块,
    // 与 :398 的 `if (holidaySegments.isNotEmpty())` 互不嵌套。
    let overrides = app.repo.prefs_mut().get_holiday_ranges();
    let user_range_ids: HashSet<String> = overrides.iter().map(|r| r.id.clone()).collect();
    let merged = sleepy_core::prefs::holiday::merge_segments(&entries, &overrides);
    let holiday_segments: Vec<_> = merged
        .active
        .iter()
        .filter(|seg| seg.kind == TYPE_PUBLIC_HOLIDAY)
        .collect();
    let expansion_id = transfer_expansion_id(ui, year, active_table_id);
    let mut expansion = ui
        .ctx()
        .data(|d| d.get_temp::<ExpansionState>(expansion_id))
        .unwrap_or_default();
    if !holiday_segments.is_empty() {
        let workday_dates = compute_workday_dates(&merged.active);
        let transfers = app.pipeline.transfers().to_vec();
        let mut pick: Option<(String, chrono::NaiveDate, Option<chrono::NaiveDate>)> = None;
        let dialog_theme = sleepy_app::render::dialog_shell::DialogTheme {
            style: sleepy_app::host::prefs_bridge::to_shell_ui_style(
                app.repo.prefs().get_ui_style(),
            ),
            dark: ui.ctx().global_style().visuals.dark_mode,
            tier: app.glass_tier,
        };
        let dialog_ctx = ui.ctx().clone();
        for seg in &holiday_segments {
            let group_key = transfer_group_key(seg, &user_range_ids);
            let card = build_transfer_card(seg, &transfers);
            ui.add_space(CARD_GAP_DP);
            sleepy_app::render::dialog_shell::with_dialog_theme(&dialog_ctx, dialog_theme, || {
                paint_transfer_card(
                    ui,
                    scheme,
                    settings_style,
                    &string,
                    &mut expansion,
                    &group_key,
                    &card,
                    &workday_dates,
                    |source_date, target_date| {
                        pick = Some((seg.id.clone(), source_date, target_date));
                    },
                );
            });
        }
        if let (Some(table_id), Some((segment_id, source_date, target_date))) =
            (active_table_id, pick)
        {
            app.repo.prefs_mut().update_holiday_transfer(
                table_id,
                source_date,
                target_date,
                &segment_id,
            );
            app.pipeline.refresh_transfers(app.repo.prefs_mut());
            // ScheduleViewModel.refreshTransfer 改完调休后重算本周与显示周
            // (手动选过周时保留, refresh_week_display 内部已有此规则)。
            app.refresh_week_display();
        }
    }

    // parity100 批次F: 日期管理组 (:413-455)。绘制始终接入, 点击行/新增按钮
    // 产出的 `EditingTarget` 本批先落到临时态(`editing_target_id`), 弹窗绘制
    // 留给 H 批(`holiday_edit_dialog.rs`)接棒消费, 本批不画弹窗(不做比安卓
    // 多的行为)。
    ui.add_space(CARD_GAP_DP);
    let editing = paint_date_management_group(
        ui,
        scheme,
        settings_style,
        &string,
        &mut expansion,
        year,
        &merged.active,
        &user_range_ids,
    );
    let editing_id = editing_target_id(ui, initial_table_id);
    if let Some(target) = editing {
        // `Option<EditingTarget>` 作为 temp 存值类型(而非裸 `EditingTarget`):
        // `HolidayRange` 含 `NaiveDate` 无 `Default`, 借 `Option<T>: Default`
        // (恒 `None`)满足下方 `remove_temp` 的 `Default` 约束, 不新增占位
        // `Default` 实现。
        ui.ctx()
            .data_mut(|d| d.insert_temp::<Option<EditingTarget>>(editing_id, Some(target)));
    }

    // parity100 批次H(plan_HOLIDAY_DATA.md, 台账 G10-064): 编辑/新增弹窗
    // (:932-1013)——只要暂存位有编辑目标, 每帧绘制弹窗; onSave/onDelete/
    // onDismiss(:944-955)落地到 `save_range`/`delete_range`/置空暂存位,
    // 与年份翻页卡/数据源卡同一帧内一并绘制(弹窗以独立 egui::Window 叠加,
    // 不受本函数内布局顺序影响)。
    if let Some(stored) = ui
        .ctx()
        .data(|d| d.get_temp::<Option<EditingTarget>>(editing_id))
        .flatten()
    {
        // ui_style/dark/glass_tier 取法同 main.rs 里已接入 dialog_shell 的
        // jw_catalog_notice 等调用: ui_style 来自 prefs, glass_tier 来自
        // ShellApp::glass_tier; dark 本函数签名未带这个参数(只收
        // `app: &mut ShellApp`), 用 egui 当前帧的全局样式反推, 同
        // main.rs:6508 既有写法同一口径。
        let ui_style =
            sleepy_app::host::prefs_bridge::to_shell_ui_style(app.repo.prefs().get_ui_style());
        let dark = ui.ctx().global_style().visuals.dark_mode;
        let glass_tier = app.glass_tier;
        let action = paint_holiday_edit_dialog(
            ui.ctx(),
            scheme,
            settings_style,
            ui_style,
            dark,
            glass_tier,
            &string,
            &stored,
        );
        match action {
            Some(DialogAction::Save(range)) => {
                let next = save_range(&overrides, range);
                app.repo.prefs_mut().set_holiday_ranges(next);
                ui.ctx()
                    .data_mut(|d| d.remove_temp::<Option<EditingTarget>>(editing_id));
            }
            Some(DialogAction::Delete(range)) => {
                let next =
                    sleepy_app::screens::mine::settings::holiday::delete_range(&overrides, &range);
                app.repo.prefs_mut().set_holiday_ranges(next);
                ui.ctx()
                    .data_mut(|d| d.remove_temp::<Option<EditingTarget>>(editing_id));
            }
            Some(DialogAction::Cancel) => {
                ui.ctx()
                    .data_mut(|d| d.remove_temp::<Option<EditingTarget>>(editing_id));
            }
            None => {}
        }
    }

    // parity100 批次G(plan_HOLIDAY_DATA.md): 维护组(:466-521)——失效映射
    // (孤儿)卡 + 已删除段恢复卡, 整组仅在两者至少一个非空时出现 (:473)。
    // `year_holiday_dates` 对位 android `yearDates`(:461-463, 从本年生效
    // `PUBLIC_HOLIDAY` 段逐日展开)。清除映射复用批次D已接通的
    // `update_holiday_transfer`(target_date=None); 恢复复用已就绪的纯函数
    // `restore_range`(移除该 id 覆盖, 含 REMOVED, 使网络段回归 `merged.active`)。
    let year_holiday_dates = compute_holiday_dates(&merged.active);
    let transfers_for_orphan = app.pipeline.transfers().to_vec();
    let orphans = orphan_entries(&transfers_for_orphan, &year_holiday_dates);
    if maintenance_visible(!orphans.is_empty(), !merged.removed.is_empty()) {
        ui.add_space(CARD_GAP_DP);
        let actions = paint_maintenance_group(
            ui,
            scheme,
            settings_style,
            &string,
            &mut expansion,
            &orphans,
            &merged.removed,
        );
        if let (Some(table_id), Some(source_date)) = (active_table_id, actions.clear_orphan) {
            // saveTransfer(source, null, "orphan") (:761)。
            app.repo
                .prefs_mut()
                .update_holiday_transfer(table_id, source_date, None, "orphan");
            app.pipeline.refresh_transfers(app.repo.prefs_mut());
            // ScheduleViewModel.refreshTransfer 改完调休后重算本周与显示周
            // (手动选过周时保留, refresh_week_display 内部已有此规则)。
            app.refresh_week_display();
        }
        if let Some(range) = actions.restore {
            let next = restore_range(&overrides, &range);
            app.repo.prefs_mut().set_holiday_ranges(next);
        }
    }

    ui.ctx()
        .data_mut(|d| d.insert_temp(expansion_id, expansion));
    ui.ctx().data_mut(|d| d.insert_temp(year_id, year));
    ui.ctx()
        .data_mut(|d| d.insert_temp(table_state_id, active_table_id));
}
