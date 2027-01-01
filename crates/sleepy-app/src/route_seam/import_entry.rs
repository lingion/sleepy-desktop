//! B00 路由接缝预埋: `paint_import_entry` 原样搬迁到本文件, 行为零变化。
use crate::ShellApp;
use sleepy_app::render::import::show_import_entry;
use sleepy_app::render::strings::resolve_string;
use sleepy_app::screens::import::entry::{EntryContext, ImportEntryState};
use sleepy_app::theme::palette::WakeUpColorScheme;

pub(crate) fn paint_import_entry(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    ui_style: sleepy_app::shell::nav::UiStyle,
    dark: bool,
) {
    // P2-4 (c): 帧首推进排查包作业; 多 pass 帧只在首 pass 推进, 防同帧
    // 连跳两相导致宣布帧不上屏。
    if ui.ctx().current_pass_index() == 0 {
        app.pump_diag_dump();
        // 义务 8c(续五): 选择窗口后台结果帧泵(与诊断包同口径, 多 pass 帧
        // 只在首 pass 推进)。
        app.pump_import_file_pick();
    }
    let adding = app.import_adding_courses;
    if app.import_state.is_none() {
        // 义务 8c(续三): 防御性对齐 begin_import_session 的真实目标表态,
        // 避免 import_state 在非正常路径被重建时, target_table_id/
        // has_target_table 恒 0/false 导致加课模式 can_import 判假、
        // 各行不可点(正常流程 begin_import_session 总先于本函数设置
        // import_state, 这里只是兜底, 不改变既有正常路径行为)。
        let target = app.import_target_table_id;
        let has_target = target > 0 && app.repo.get_table(target).is_some();
        app.import_state = Some(ImportEntryState::new(EntryContext {
            adding_courses: adding,
            target_table_id: target,
            has_target_table: has_target,
        }));
    }
    let mut action = None;
    if let Some(state) = app.import_state.as_mut() {
        let text = &mut app.import_text;
        // P2-4 (a): 教务 Activity 路错误归 Activity 级弹窗, 入口页不内联。
        let inline_error = !app.import_from_jw_activity;
        let ui_style = app.repo.prefs().get_ui_style();
        action = show_import_entry(ui, scheme, state, text, adding, inline_error, ui_style);
    }
    // host-runtime 义务 1: ParseText → isLoading → buildImportPreview →
    // acceptPreview(基线 ImportSheet.kt:456-468)。同步折算: reqwest
    // blocking 在 UI 帧内执行(桌面单线程宿主, 真实网络延迟归 CI 冒烟)。
    if action == Some(sleepy_app::render::import::EntryPaintAction::ParseText) {
        let target = app.import_target_table_id;
        if let Some(state) = app.import_state.as_mut() {
            state.set_loading(true);
        }
        let transport = app.import_transport.clone();
        let outcome =
            sleepy_app::screens::import::preview_chain::build_import_preview_live_optional(
                &app.import_text,
                target,
                transport.as_ref().map(|transport| {
                    transport as &dyn sleepy_app::desktop::wakeup_client::WakeUpTransport
                }),
            );
        app.dispatch_preview_outcome(outcome, target);
        if let Some(state) = app.import_state.as_mut() {
            state.set_loading(false);
        }
    }
    if action == Some(sleepy_app::render::import::EntryPaintAction::TogglePaste) {
        if let Some(state) = app.import_state.as_mut() {
            state.toggle_paste();
        }
    }
    // u13-draft: 支持格式卡行尾信息按钮(FormatRow onDetail) —— 本步只存选中
    // 格式, 不画详情弹窗(详情弹窗归后续批次)。
    if let Some(sleepy_app::render::import::EntryPaintAction::FormatDetail(format)) = action {
        app.import_format_detail = Some(format);
    }
    // app-closeout 义务 8c: 手动入口行(ImportSheet.kt:502-508)消费。
    // 加课模式 = 手动添加课程(SleepyNavHost.kt:263 openAddCourse);
    // 新建模式 = 新建空白课表(:237/:307 onCreateNewTable →
    // createTableAndEdit)。其余行(JwDirect/File/ExistingTables)
    // 平台面归各自批, 本批只接 Manual。
    if action
        == Some(sleepy_app::render::import::EntryPaintAction::Row(
            sleepy_app::screens::import::entry::EntryKind::Manual,
        ))
    {
        if adding {
            app.open_course_edit(None, None);
        } else {
            app.create_table_and_edit();
        }
    }
    // C05a: import_jw 行(:415-424) → 选校页(SchoolSelectScreen 对位),
    // 选中学校后在 route_seam::school_select 回填 import_text/import_school
    // 并自己 pop 回本页, 复用既有 ParseText 链路, 本处只负责开页。
    if action
        == Some(sleepy_app::render::import::EntryPaintAction::Row(
            sleepy_app::screens::import::entry::EntryKind::JwDirect,
        ))
    {
        app.push_subpage(crate::Subpage::SchoolSelect);
    }
    // app-closeout 义务 8c(续四): ExistingTables 行(ImportSheet.kt:400-406)
    // 消费 —— 打开"从现有课表加课"弹窗, 选表/空列表/失败分支归弹窗自身。
    if action
        == Some(sleepy_app::render::import::EntryPaintAction::Row(
            sleepy_app::screens::import::entry::EntryKind::ExistingTables,
        ))
    {
        app.open_existing_tables_dialog();
    }
    // app-closeout 义务 8c(续六): File 行(ImportSheet.kt:512-520)消费 ——
    // 后台线程打开系统选择文件窗口, 结果走帧泵 pump_import_file_pick。
    if action
        == Some(sleepy_app::render::import::EntryPaintAction::Row(
            sleepy_app::screens::import::entry::EntryKind::File,
        ))
    {
        app.open_import_file_picker(ui.ctx());
    }
    // app-closeout 义务 8c(续): AiPrompt 行(ImportSheet.kt:484-497,1090-1094)
    // 消费 —— 把 AI 转换提示词写入系统剪贴板, 复用既有 import_toast 短条
    // 提示通道(main.rs::show_import_message), 不新增提示机制。
    if action
        == Some(sleepy_app::render::import::EntryPaintAction::Row(
            sleepy_app::screens::import::entry::EntryKind::AiPrompt,
        ))
    {
        let locale = app.repo.prefs().get_language();
        ui.ctx()
            .copy_text(sleepy_app::render::import::ai_prompt_text(&locale));
        app.show_import_message(resolve_string("import_ai_copied"));
    }
    // u13-draft 续: 支持格式卡信息按钮打开的格式详情弹窗(FormatDetailDialog
    // ImportSheet.kt:1195-1385), 组合序在入口行点选之后、其余导入预览弹窗
    // 之前(格式详情不依赖解析结果, 可随时在入口页打开/关闭)。
    app.paint_format_help_dialog(ui, scheme);
    // u11r: 预览三路弹窗 + 勾选界面(基线 :598-764 分支序)。
    app.paint_import_dialogs(ui, scheme, ui_style, dark);
    // P2-4 (a): Activity 级错误弹窗(JwImportActivity.kt:1476-1557), 组合序
    // 在各弹窗之后(:1476 位于报告弹窗之后), 仅教务 Activity 路挂载。
    if app.import_from_jw_activity {
        app.paint_jw_error_dialog(ui, scheme);
    }
    // P2-4 (c): 作业在途时持续请求重绘, 宣布帧与执行帧无输入也会到来。
    if app
        .pending_diag_dump
        .as_ref()
        .is_some_and(|job| job.phase.pending())
    {
        ui.ctx().request_repaint();
    }
}
