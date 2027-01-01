//! B00 路由接缝预埋: `paint_course_edit` 原样搬迁到本文件, 行为零变化。
use crate::ShellApp;
use sleepy_app::theme::palette::WakeUpColorScheme;
use sleepy_core::prefs::store::UiStyle;

/// course-edit 批: AddCourseScreen 绘制消费(决策全部走 screens/edit 模型)。
pub(crate) fn paint_course_edit(app: &mut ShellApp, ui: &mut egui::Ui, scheme: &WakeUpColorScheme) {
    let Some(mut editor) = app.course_editor.take() else {
        return;
    };
    let courses = app.pipeline.courses().to_vec();
    let can_save = editor.can_save(&courses);
    let same_name = editor.same_name_course(&courses).is_some();
    let summary = app
        .pipeline
        .effective_current_table()
        .map(|t| editor.schedule_summary(t))
        .unwrap_or_default();
    let base_time_json = app
        .pipeline
        .effective_render_time_json()
        .unwrap_or_else(|| sleepy_core::time_table::DEFAULT_TIME_JSON.to_string());
    let max_week = app
        .pipeline
        .current_table()
        .map(|t| t.max_week)
        .unwrap_or(30)
        .clamp(1, 30);
    let glass = app.repo.prefs().get_ui_style() == UiStyle::LiquidGlass;
    let ctx = ui.ctx().clone();
    let dialog_theme = sleepy_app::render::dialog_shell::DialogTheme {
        style: if glass {
            sleepy_app::shell::nav::UiStyle::LiquidGlass
        } else {
            sleepy_app::shell::nav::UiStyle::Classic
        },
        dark: sleepy_app::theme::mode::resolve_theme(
            app.repo.prefs(),
            &sleepy_app::render::theme::EguiOsTheme(ctx.system_theme()),
        ),
        tier: app.glass_tier,
    };
    let (actions, dialog_action) =
        sleepy_app::render::dialog_shell::with_dialog_theme(&ctx, dialog_theme, || {
            let actions = sleepy_app::render::edit_paint::show_course_editor(
                ui,
                scheme,
                &mut editor,
                can_save,
                same_name,
                &summary,
                &base_time_json,
                max_week,
                glass,
            );
            if let Some(err) = editor.save_error.clone() {
                if sleepy_app::render::edit_paint::show_save_error_dialog(ui, scheme, &err) {
                    editor.save_error = None;
                }
            }
            // 保存管线对话框(destinations/冲突/删除确认)。
            let dialog_action = editor
                .dialogs
                .question
                .clone()
                .and_then(|q| sleepy_app::render::edit_paint::show_save_dialog(ui, scheme, &q));
            (actions, dialog_action)
        });
    app.course_editor = Some(editor);
    if let Some(a) = dialog_action {
        app.handle_course_edit_action(a);
    }
    for action in actions {
        app.handle_course_edit_action(action);
    }
}
