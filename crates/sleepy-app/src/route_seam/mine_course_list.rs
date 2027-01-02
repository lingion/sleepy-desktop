//! B00 路由接缝预埋: `MineRoute::CourseList` 分支绘制体原样搬迁, 行为零变化。
use crate::ShellApp;
use sleepy_app::render::manage::show_course_list;
use sleepy_app::theme::palette::WakeUpColorScheme;
use sleepy_core::prefs::store::UiStyle;

pub(crate) fn paint(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    ui_style: UiStyle,
) {
    // 义务 11: 当前表课程分组(CourseListScreen groupBy 键首见序)。
    let groups =
        sleepy_app::screens::manage::courses::group_courses_for_list(app.pipeline.courses());
    show_course_list(ui, scheme, ui_style, &groups);
}
