//! B00 路由接缝预埋: `MineRoute::PeriodTables` 分支绘制体原样搬迁。
//! C09g 接线完: 列表帧动作(编辑/新建)接到 main.rs 的 PeriodEdit 子页入口。
//! 第 4 步新增: 复制(Copy(id))图标开命名弹窗, 与编辑页复制弹窗共用同一个
//! 完整弹窗入口 `render::period_edit::show_period_copy_dialog`。
use crate::{ShellApp, Subpage};
use sleepy_app::render::dialog_shell::{current_dialog_theme, with_dialog_theme, DialogTheme};
use sleepy_app::render::manage::{show_period_tables, PeriodsPageAction};
use sleepy_app::render::period_edit::{show_period_copy_dialog, PeriodEditAction};
use sleepy_app::render::theme::EguiOsTheme;
use sleepy_app::theme::mode::resolve_theme;
use sleepy_app::theme::palette::WakeUpColorScheme;
use sleepy_core::prefs::store::UiStyle;

pub(crate) fn paint(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    ui_style: UiStyle,
) {
    let periods = app.repo.get_all_period_tables();
    let tables = app.pipeline.tables().to_vec();
    let action = show_period_tables(ui, scheme, ui_style, &periods, &tables);
    match action {
        Some(PeriodsPageAction::Edit(id)) => app.open_period_edit(id),
        Some(PeriodsPageAction::CreateNew) => app.push_subpage(Subpage::CreatePeriodTable),
        Some(PeriodsPageAction::Copy(id)) => app.open_period_copy_dialog_from_list(id),
        None => {}
    }
    let ctx = ui.ctx().clone();
    let theme = current_dialog_theme(&ctx).unwrap_or_else(|| DialogTheme {
        style: if ui_style == UiStyle::LiquidGlass {
            sleepy_app::shell::nav::UiStyle::LiquidGlass
        } else {
            sleepy_app::shell::nav::UiStyle::Classic
        },
        dark: resolve_theme(app.repo.prefs(), &EguiOsTheme(ctx.system_theme())),
        tier: app.glass_tier,
    });
    with_dialog_theme(&ctx, theme, || {
        paint_copy_dialog_modal(app, ui, scheme, theme)
    });
}

/// 复制命名弹窗(PeriodTablesScreen.kt:228-250)。`period_copy_dialog` 非空
/// 才显示; 确认/取消走 main.rs 的
/// `confirm_period_copy_from_list`/`cancel_period_copy_from_list`。
fn paint_copy_dialog_modal(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    theme: DialogTheme,
) {
    let Some(dialog) = app.period_copy_dialog.clone() else {
        return;
    };
    let Some(source) = app.repo.get_period(dialog.source_id) else {
        // 弹窗打开期间源表被删(并发异常兜底): 不崩溃, 直接收起弹窗。
        app.period_copy_dialog = None;
        return;
    };
    let mut name = dialog.name;
    let tables = app.repo.get_all_tables();
    let periods = app.repo.get_all_period_tables();
    let action = show_period_copy_dialog(
        ui.ctx(),
        scheme,
        theme,
        egui::Id::unique("period_copy_dialog_list"),
        &mut name,
        &source,
        &tables,
        &periods,
    );
    if let Some(dialog) = app.period_copy_dialog.as_mut() {
        dialog.name = name;
    }
    match action {
        Some(PeriodEditAction::ConfirmCopy) => app.confirm_period_copy_from_list(),
        Some(PeriodEditAction::CancelCopy) => app.cancel_period_copy_from_list(),
        _ => {}
    }
}
