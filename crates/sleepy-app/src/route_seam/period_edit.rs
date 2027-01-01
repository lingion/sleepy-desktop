//! C09g 接线完: `Subpage::PeriodEdit` 绘制体。进入(编辑/新建)、退出(返回键/
//! Esc)、表找不到兜底在 main.rs(open_period_edit / create_period_table_and_edit /
//! handle_period_edit_back)。第 3 步: 节次编辑(直接走
//! render::period_edit::draw_period_edit_page 内部复用的 show_time_slot_editor,
//! 本文件不用再单独处理 RowsChanged)、保存前预览弹窗、删除确认弹窗。
//! 第 4 步新增: 右上角复制图标(与分享图标同行, PeriodTableEditScreen.kt
//! 顶栏 actions 对位) + 复制命名弹窗。三个弹窗(保存预览/删除确认/复制命名)
//! 都用 `egui::Modal` 包裹(遮罩/居中/宽度 ≤560, 公共小工具挪到
//! `route_seam::dialog_shell`, 复制命名框与列表页
//! `route_seam::mine_period_tables` 共用同一个绘制函数
//! `render::period_edit::draw_period_copy_dialog`), 挡板点击与 Esc 等价取消
//! (Esc 优先级已在 main.rs::dismiss_period_edit_dialog_on_back 排在
//! handle_subpage_esc 之前, 不会连带退出整页)。
//! 第 5 步新增: 分享图标改为页内两项面板(PeriodTableShareSheet.kt 对位),
//! 不再跳 `Subpage::Export` 整页。面板内容绘制(两行+待导出卡片)在
//! `render::period_edit::draw_period_share_sheet`(金像截图批次迁出, lib 层
//! 才能被 `tests/golden` 外部调用), 复用 `route_seam::export` 既有的
//! `period_table_export_payload`/`write_pending_export_file`/
//! `pending_path_is_auto`/`refreshed_pending_path`, 本文件不重写生成器或
//! 写入通道; 面板不自动关闭(点行只生成待导出内容), Esc/挡板点击与
//! 保存/删除/复制三弹窗同一优先级, 只关面板不退出整页
//! (`main.rs::dismiss_period_edit_dialog_on_back`)。
use crate::ShellApp;
use sleepy_app::render::period_edit::{
    draw_period_copy_dialog, draw_period_delete_dialog, draw_period_edit_page,
    draw_period_preview_dialog, PendingShareExport, PeriodEditAction,
};
use sleepy_app::render::sheet_shell;
use sleepy_app::render::strings::{resolve_string, resolve_string_locale};
use sleepy_app::render::theme::EguiOsTheme;
use sleepy_app::theme::mode::resolve_theme;
use sleepy_app::theme::palette::WakeUpColorScheme;
use sleepy_core::prefs::store::UiStyle;

use super::dialog_shell::{content_width, frame};

pub(crate) fn paint(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    ui_style: UiStyle,
) {
    let lang = app.repo.prefs().get_language();
    let mut request_save = false;
    let mut request_delete = false;
    let mut request_copy = false;
    {
        let Some(state) = app.period_edit.as_mut() else {
            // PeriodTableEditScreen.kt:87-112: 非新建场景表找不到 → 提示
            // 文案, 不崩溃(新建场景走管理页落库再进页, 本层恒有表, 这里
            // 只兜底异常)。
            ui.label(resolve_string_locale("edit_table_not_found", &lang));
            return;
        };
        let actions = draw_period_edit_page(ui, scheme, ui_style, state);
        for action in actions {
            match action {
                PeriodEditAction::NameChanged(name) => state.form.name = name,
                PeriodEditAction::ToggleTimeSlots => {
                    state.time_slots_expanded = !state.time_slots_expanded;
                }
                PeriodEditAction::RequestSave => request_save = true,
                PeriodEditAction::RequestDelete => request_delete = true,
                PeriodEditAction::RequestCopy => request_copy = true,
                // 节次区改行已由 show_time_slot_editor 直接写回 state.form,
                // 这里不会再收到 RowsChanged; 保存/删除/复制确认在下方弹窗
                // 专属处理; 分享/Back 不在这里接(分享是整页跳转, Back 是
                // 返回键链路, 都不经过这个动作列表)。
                PeriodEditAction::RowsChanged(rows) => state.form.rows = rows,
                PeriodEditAction::Back
                | PeriodEditAction::ConfirmSave
                | PeriodEditAction::CancelSave
                | PeriodEditAction::ConfirmDelete
                | PeriodEditAction::CancelDelete
                | PeriodEditAction::ConfirmCopy
                | PeriodEditAction::CancelCopy
                | PeriodEditAction::Share => {}
            }
        }
    }
    if request_save {
        app.period_edit_request_save();
    }
    if request_delete {
        app.period_edit_request_delete();
    }
    if request_copy {
        app.period_edit_request_copy();
    }
    paint_save_preview_modal(app, ui, scheme);
    paint_delete_confirm_modal(app, ui, scheme);
    paint_copy_dialog_modal(app, ui, scheme);
    paint_share_sheet_modal(app, ui, scheme);
}

/// 子页标题行右侧两个图标按钮(PeriodTableEditScreen.kt 顶栏 actions:
/// 分享→复制, 本函数由 `main.rs::paint_subpage` 在标题后调用)。
pub(crate) fn paint_header_actions(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
) {
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        let copy_response = icon_button(
            ui,
            &sleepy_app::render::icons::CONTENT_COPY_OUTLINED,
            scheme.on_background,
        );
        let copy_label = resolve_string("period_table_copy");
        copy_response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Button, true, copy_label.clone())
        });
        if copy_response.clicked() {
            app.period_edit_request_copy();
        }
        let share_response = icon_button(
            ui,
            &sleepy_app::render::icons::SHARE_OUTLINED,
            scheme.on_background,
        );
        let share_label = resolve_string("period_table_share_sheet_title");
        share_response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Button, true, share_label.clone())
        });
        if share_response.clicked() {
            // 第 5 步: 页内弹面板(PeriodTableShareSheet 对位), 不再跳
            // `Subpage::Export` 整页。
            app.period_edit_request_share();
        }
    });
}

fn icon_button(
    ui: &mut egui::Ui,
    icon: &sleepy_app::render::icons::Icon,
    tint: egui::Color32,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(48.0, 48.0), egui::Sense::click());
    let icon_rect = egui::Rect::from_center_size(rect.center(), egui::vec2(20.0, 20.0));
    sleepy_app::render::icons::paint_icon(ui.painter(), icon, icon_rect, tint);
    response
}

/// 保存前预览弹窗(:366-436)。`pending` 双槽都非空才显示, 确认/取消通过
/// main.rs 的 `period_edit_confirm_save`/`period_edit_cancel_save` 落库或清槽;
/// 挡板点击与 Esc 未命中按钮时一律按 `should_close()` 归为取消。
fn paint_save_preview_modal(app: &mut ShellApp, ui: &mut egui::Ui, scheme: &WakeUpColorScheme) {
    let Some(state) = app.period_edit.as_ref() else {
        return;
    };
    let (period_id, preview) = match (&state.pending.table, &state.pending.preview) {
        (Some(_), Some(preview)) => (state.table.id, preview.clone()),
        _ => return,
    };
    let bound_count = app
        .repo
        .get_all_tables()
        .iter()
        .filter(|t| t.period_table_id == Some(period_id))
        .count();
    let width = content_width(ui);
    let modal = egui::Modal::new(egui::Id::unique("period_edit_save_preview"))
        .frame(frame(scheme))
        .show(ui.ctx(), |ui| {
            ui.set_width(width);
            draw_period_preview_dialog(ui, scheme, bound_count, &preview)
        });
    match modal.inner {
        Some(PeriodEditAction::ConfirmSave) => app.period_edit_confirm_save(),
        Some(PeriodEditAction::CancelSave) => app.period_edit_cancel_save(),
        _ => {
            if modal.should_close() {
                app.period_edit_cancel_save();
            }
        }
    }
}

/// 删除确认弹窗(:439-478)。`show_delete_confirm` 为真才显示; 确认走
/// `period_edit_confirm_delete`(带绑定删除, 共享作息先冻结进各绑定课表),
/// 取消/挡板/Esc 走 `period_edit_cancel_delete`。
fn paint_delete_confirm_modal(app: &mut ShellApp, ui: &mut egui::Ui, scheme: &WakeUpColorScheme) {
    let Some(state) = app.period_edit.as_ref() else {
        return;
    };
    if !state.show_delete_confirm {
        return;
    }
    let table = state.table.clone();
    let unsaved_new = state.unsaved_new;
    let tables = app.repo.get_all_tables();
    let width = content_width(ui);
    let modal = egui::Modal::new(egui::Id::unique("period_edit_delete_confirm"))
        .frame(frame(scheme))
        .show(ui.ctx(), |ui| {
            ui.set_width(width);
            draw_period_delete_dialog(ui, &table, &tables, unsaved_new)
        });
    match modal.inner {
        Some(PeriodEditAction::ConfirmDelete) => app.period_edit_confirm_delete(),
        Some(PeriodEditAction::CancelDelete) => app.period_edit_cancel_delete(),
        _ => {
            if modal.should_close() {
                app.period_edit_cancel_delete();
            }
        }
    }
}

/// 复制命名弹窗(编辑页右上角复制图标入口, :488-513)。`show_copy_dialog`
/// 为真才显示; 名字编辑直接在弹窗闭包内写 `state.copy_name`(避免再绕一圈
/// action), 确认/取消走 main.rs 的 `period_edit_confirm_copy`/
/// `period_edit_cancel_copy`。
fn paint_copy_dialog_modal(app: &mut ShellApp, ui: &mut egui::Ui, scheme: &WakeUpColorScheme) {
    let Some(state) = app.period_edit.as_ref() else {
        return;
    };
    if !state.show_copy_dialog {
        return;
    }
    let source = state.table.clone();
    let mut name = state.copy_name.clone();
    let tables = app.repo.get_all_tables();
    let periods = app.repo.get_all_period_tables();
    let width = content_width(ui);
    let modal = egui::Modal::new(egui::Id::unique("period_edit_copy_dialog"))
        .frame(frame(scheme))
        .show(ui.ctx(), |ui| {
            ui.set_width(width);
            draw_period_copy_dialog(ui, scheme, &mut name, &source, &tables, &periods)
        });
    if let Some(state) = app.period_edit.as_mut() {
        state.copy_name = name;
    }
    match modal.inner {
        Some(PeriodEditAction::ConfirmCopy) => app.period_edit_confirm_copy(),
        Some(PeriodEditAction::CancelCopy) => app.period_edit_cancel_copy(),
        _ => {
            if modal.should_close() {
                app.period_edit_cancel_copy();
            }
        }
    }
}

/// 分享面板(PeriodTableShareSheet.kt 对位, C09g 第 5 步; 本步改底部面板
/// 外壳, 安卓原型就是底部面板不是居中弹窗)。`show_share_sheet` 为真才
/// 显示; 两行与落盘复用 `super::export` 既有函数, 不重写生成器/写入通道。
/// 面板不自动关闭(生成待导出内容后仍停留), 挡板点击/Esc 走 `dismissed`
/// 关闭面板(main.rs::dismiss_period_edit_dialog_on_back 同一优先级, 不退出
/// 整个编辑页, 该函数直接翻状态位, 与外壳实现无关)。面板内容绘制
/// (`draw_period_share_sheet`)与 `ShareSheetAction` 在 `render::period_edit`
/// (金像截图批次, lib 层才能被 tests/golden 外部调用), 本文件只负责外壳
/// 包裹与写盘/仓库副作用。
fn paint_share_sheet_modal(app: &mut ShellApp, ui: &mut egui::Ui, scheme: &WakeUpColorScheme) {
    let Some(state) = app.period_edit.as_ref() else {
        return;
    };
    if !state.show_share_sheet {
        return;
    }
    let table = state.table.clone();
    let pending = state.share_pending.clone();
    let mut pending_path = state.share_pending_path.clone();
    let status = state.share_status.clone();
    let style = app.repo.prefs().get_ui_style();
    let glass_present = app.sheet_glass_present();
    // 本面板宿主(period_edit 子页)未把逐帧 dark 往下传, 按
    // main.rs::paint_conflict_sheet(sheet_glass_present 同类先例)同口径
    // 现取 OS 深浅。
    let dark = resolve_theme(app.repo.prefs(), &EguiOsTheme(ui.ctx().system_theme()));
    let mut action = None;
    let shell = sheet_shell::show_bottom_sheet_with_material(
        ui.ctx(),
        scheme,
        style,
        dark,
        app.glass_tier,
        egui::Id::unique("period_edit_share_sheet"),
        |ui| {
            action = sleepy_app::render::period_edit::draw_period_share_sheet(
                ui,
                scheme,
                style,
                glass_present,
                &pending,
                &mut pending_path,
                &status,
            );
        },
    );
    if let Some(state) = app.period_edit.as_mut() {
        state.share_pending_path = pending_path;
    }
    match action {
        Some(sleepy_app::render::period_edit::ShareSheetAction::Generate(entry)) => {
            let now_local = app.data_now();
            let stamp = sleepy_app::screens::today::share::share_stamp(now_local);
            let (file_name, content) =
                super::export::period_table_export_payload(entry, &table, &stamp);
            if let Some(state) = app.period_edit.as_mut() {
                // C09g 第 6/7 步: 先生成 .sleepy 再生成 json 时, 路径框要么
                // 还是上次自动填的值(整段换成新默认路径, 这次的新值记成新的
                // "自动填"基线), 要么已被手改(保留目录只换文件名, 不能把
                // 手改的目录也记成"自动", 否则下次换条目又跳回默认目录)
                // ——与导出整页共用同一条判断, 不重复一份。
                let was_auto = super::export::pending_path_is_auto(
                    &state.share_pending_path,
                    &state.share_pending_path_auto,
                );
                let next = super::export::refreshed_pending_path(
                    &state.share_pending_path,
                    &state.share_pending_path_auto,
                    &file_name,
                );
                state.share_pending_path = next.clone();
                if was_auto {
                    state.share_pending_path_auto = next;
                }
                state.share_pending = Some(PendingShareExport { file_name, content });
            }
        }
        Some(sleepy_app::render::period_edit::ShareSheetAction::Write) => {
            let Some(state) = app.period_edit.as_mut() else {
                return;
            };
            let Some(pending) = state.share_pending.clone() else {
                return;
            };
            match super::export::write_pending_export_file(
                &state.share_pending_path,
                &pending.content,
            ) {
                super::export::PendingExportWriteOutcome::Saved(msg) => {
                    state.share_status = Some(msg);
                    state.share_pending = None;
                    state.share_pending_path.clear();
                    state.share_pending_path_auto.clear();
                }
                super::export::PendingExportWriteOutcome::Failed(msg) => {
                    state.share_status = Some(msg);
                }
            }
        }
        Some(sleepy_app::render::period_edit::ShareSheetAction::CancelPending) => {
            if let Some(state) = app.period_edit.as_mut() {
                // 用户取消保存时不提示(不设置 share_status)。
                state.share_pending = None;
                state.share_pending_path.clear();
                state.share_pending_path_auto.clear();
            }
        }
        None => {
            if shell.dismissed {
                if let Some(state) = app.period_edit.as_mut() {
                    state.show_share_sheet = false;
                }
            }
        }
    }
}
