//! B00 路由接缝预埋: `Subpage::EditTable` 分支绘制体原样搬迁, 行为零变化。
//! parity100 批次 3/I: 新增调休入口行点击 → push `Subpage::TableHoliday`
//! (对位 `EditTableScreen.kt:360-366` `onOpenHoliday(table.id)`), 其余绘制体
//! 仍零变化。
use crate::{styled_label, ShellApp, Subpage};
use sleepy_app::render::dialog_shell::{with_dialog_theme, DialogTheme};
use sleepy_app::render::theme::EguiOsTheme;
use sleepy_app::screens::manage::edit_table::SchedulePolicy;
use sleepy_app::theme::mode::resolve_theme;
use sleepy_app::theme::palette::WakeUpColorScheme;
use sleepy_app::theme::type_scale::{text_format, TypeToken};
use sleepy_core::prefs::store::UiStyle;

pub(crate) fn paint(app: &mut ShellApp, ui: &mut egui::Ui, scheme: &WakeUpColorScheme) {
    // 课表已不存在(被别处删除)且非新建待确认态: 只画占位文字, 表单/弹窗全不画
    // (EditTableScreen.kt :102-116 table==null 分支; 安卓异步加载还有
    // EditorInitializingPage 占位, 桌面同步读库不需要)。
    let table_missing = app
        .edit_table_id
        .map(|id| app.repo.get_table(id).is_none())
        .unwrap_or(false);
    if table_missing && app.edit_pending_new.is_none() {
        egui::Frame::new()
            .inner_margin(egui::Margin::same(24))
            .show(ui, |ui| {
                let text = sleepy_app::render::strings::resolve_string("edit_table_not_found");
                let galley = ui
                    .painter()
                    .layout_job(egui::text::LayoutJob::single_section(
                        text.clone(),
                        text_format(TypeToken::BodyLarge),
                    ));
                // available_height 在竖向滚动区(main.rs paint_subpage)内是
                // 无穷大, 改用视口裁剪矩形算剩余可见高, 非有限值退回 0。
                let avail_h = ui.clip_rect().bottom() - ui.cursor().top();
                let avail_h = if avail_h.is_finite() { avail_h } else { 0.0 };
                ui.add_space(((avail_h - galley.size().y) * 0.5).max(0.0));
                styled_label(ui, &text, TypeToken::BodyLarge, scheme.on_background);
            });
        return;
    }
    // 修复轮 P3-6: 节次/自动配置变化即草稿变化(EditTableScreen
    // .kt:327/:339 onRowsChange/onSmartConfigChange →
    // editState.updateDraft), 旧策略当场失效, radio 本帧回
    // 未选; 只在输入与草稿不同喂(无变化重绘帧不得误清
    // selectPolicy 登记, 条件与 plan :256 同款)。
    if let Some(state) = app.edit_policy.as_mut() {
        let effective = sleepy_app::screens::manage::edit_table::effective_period_for_pending_bind(
            None,
            &app.repo.get_all_period_tables(),
            app.edit_pending_bind,
        )
        .cloned();
        if let Some(effective) = effective {
            let smart_config_json =
                sleepy_app::screens::manage::edit_table::encode_matching_smart_period_config(
                    &app.edit_form.rows,
                    app.edit_form.stored_config.as_ref(),
                );
            let input_draft = sleepy_core::model::PeriodTable {
                time_json: sleepy_core::time_table::build_time_json_from_rows(&app.edit_form.rows),
                smart_config_json,
                nodes_per_day: (app.edit_form.rows.len() as i32).max(1),
                ..effective
            };
            if Some(&input_draft) != state.draft() {
                state.update_draft(Some(input_draft));
            }
        }
    }
    // 义务 11: 策略选中态/错误文案接真; Save → 分流单点。
    let policy = app
        .edit_policy
        .as_ref()
        .map(|s| s.pending_policy())
        .unwrap_or(SchedulePolicy::None);
    // TimeSlotEditor 会话态接线(app-closeout 义务 2): 三 Tab +
    // 自动派生同步走带编辑器态入口; periodTableOptions 全表供选。
    let period_options: Vec<(i64, String, i32)> = app
        .repo
        .get_all_period_tables()
        .into_iter()
        .map(|p| (p.id, p.name, p.nodes_per_day))
        .collect();
    // app-closeout 义务 8a/8c: 删表可见入口(EditTableScreen.kt
    // :519-521 pendingNewTableId == null 才画删除键),
    // pendingNew 会话态由新建入口供值。
    let delete_visible = sleepy_app::screens::manage::tables::table_delete_entry_visible(
        app.edit_pending_new.is_some(),
    );
    let today = app.data_now().date();
    let glass = app.glass_available && app.repo.prefs().get_ui_style() == UiStyle::LiquidGlass;
    let dialog_ctx = ui.ctx().clone();
    let theme = DialogTheme {
        style: if glass {
            sleepy_app::shell::nav::UiStyle::LiquidGlass
        } else {
            sleepy_app::shell::nav::UiStyle::Classic
        },
        dark: resolve_theme(app.repo.prefs(), &EguiOsTheme(dialog_ctx.system_theme())),
        tier: app.glass_tier,
    };
    let action = with_dialog_theme(&dialog_ctx, theme, || {
        sleepy_app::render::manage::show_edit_table_form_with_editor(
            ui,
            scheme,
            &mut app.edit_form,
            policy,
            delete_visible,
            glass,
            app.edit_error.as_deref(),
            &mut app.edit_editor_state,
            &period_options,
            app.edit_pending_bind,
            today,
        )
    });
    // P2-2: SmartPeriodEditor 拒收 Toast(SmartPeriodEditor.kt:93
    // updateConfig 拒收即 Toast, 编辑页当场可见)— 独立
    // edit_toast 槽, 本页短条上屏; 不借道 schedule_toast
    // (课表页才绘制, 借道=编辑页不上屏+离页后迟显)。
    // 超时消失属 Toast 平台面, 与 schedule_toast 同款记档。
    if let Some(toast) = app.edit_editor_state.smart_toast.take() {
        app.edit_toast = Some(toast);
    }
    if let Some(msg) = &app.edit_toast {
        styled_label(ui, msg, TypeToken::BodySmall, scheme.on_surface_variant);
    }
    match action {
        Some(sleepy_app::render::manage::EditTableAction::Save) => app.handle_edit_table_save(),
        // 待执行提示条「修改」(PendingPolicyBanner.kt onClick): 重开三选项
        // 面板, 已选策略/草稿不清。
        Some(sleepy_app::render::manage::EditTableAction::ModifyPolicy) => {
            app.show_conflict_sheet = true;
        }
        // pendingBind 改选(EditTableScreen.kt:351-353): 只登记,
        // 保存时由 plan 单点分流(换绑确认/解绑/双写)。
        Some(sleepy_app::render::manage::EditTableAction::SelectPeriodBind(id)) => {
            app.edit_pending_bind = id;
        }
        // course-edit 批: 删除确认弹窗全链闭合(文案消费 tables 单点)。
        Some(sleepy_app::render::manage::EditTableAction::Delete) => {
            if let Some(tid) = app.edit_table_id {
                if sleepy_app::screens::manage::tables::table_delete_entry_visible(
                    app.edit_pending_new.is_some(),
                ) {
                    app.delete_table_confirm = Some(tid);
                }
            }
        }
        // 调休入口(EditTableScreen.kt:360-366 `onOpenHoliday(table.id)`):
        // 携带正在编辑的课表编号, 返回时按栈自然回到本页。
        Some(sleepy_app::render::manage::EditTableAction::OpenHoliday) => {
            if let Some(table_id) = app.edit_table_id {
                app.push_subpage(Subpage::TableHoliday(table_id));
            }
        }
        None => {}
    }
    with_dialog_theme(&dialog_ctx, theme, || {
        app.paint_delete_table_confirm(ui, scheme)
    });
    app.paint_conflict_sheet(ui, scheme);
    with_dialog_theme(&dialog_ctx, theme, || app.paint_rebind_dialog(ui, scheme));
}
