//! B00 路由接缝预埋: `paint_today` 原样搬迁到本文件, 行为零变化。
use crate::ShellApp;
use sleepy_app::desktop::reminder::Clock;
use sleepy_app::render::pages::{show_today_page, TodayPageAction};
use sleepy_app::screens::today::detail::detail_time_string;
use sleepy_app::theme::course_color::pick_course_color_int;
use sleepy_app::theme::palette::WakeUpColorScheme;
use std::collections::HashMap;

/// Consume an absolute-date click on the UI thread; native callbacks only enqueue.
pub(crate) fn poll_notification_click(app: &mut ShellApp, ctx: &egui::Context) {
    use sleepy_app::desktop::platform::notify::take_agenda_notification_date;
    use sleepy_app::shell::tabs::Tab;
    if let Some(date) = take_agenda_notification_date(ctx) {
        app.notification_agenda_date = Some(date);
        app.subpages.clear();
        app.host.session_mut().pop_subpage();
        app.host.session_mut().select(Tab::Today);
        app.detail_sheet = None;
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
    } else if app.host.session().selected() != Tab::Today {
        app.notification_agenda_date = None;
    }
}

pub(crate) fn paint_today(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    dark: bool,
    neutral: u32,
    container: sleepy_app::render::pages::TodayContainer,
) {
    if app.notification_agenda_date.is_some()
        && ui
            .button(sleepy_app::render::strings::resolve_string(
                "today_back_to_today",
            ))
            .clicked()
    {
        app.notification_agenda_date = None;
        app.today_override = true;
    }
    let model = app.today_model();
    let mut colors: HashMap<i64, u32> = HashMap::new();
    for course in &model.courses {
        let color = pick_course_color_int(course, dark, neutral, false, None, &mut app.color_cache);
        colors.insert(course.id, color);
    }
    let now = app.production_clock.now_local();
    // N1: dark 随主题传入, 今日页 palette 探针与课表页同构。
    let action = show_today_page(ui, scheme, &model, now, dark, container, |course| {
        colors.get(&course.id).copied().unwrap_or(neutral)
    });
    match action {
        Some(TodayPageAction::BackToToday) => {
            app.notification_agenda_date = None;
            app.today_override = true;
        }
        Some(TodayPageAction::JumpToNearestBusyDay) => {
            app.notification_agenda_date = None;
            app.today_override = false;
        }
        Some(TodayPageAction::OpenCourse(id)) => {
            if let Some(course) = model.courses.iter().find(|c| c.id == id) {
                // 今日页详情(TodayScreen.kt:209-218): allCourses=
                // todayCourses, timeJson=renderTj, onEdit 非空;
                // 置顶区勾选态仍读 prefs flow(:184)。P2-1: 不传
                // onDefaultTopChanged → radio 纯持久化单写
                // (CourseDetailSheet.kt:218-222 null 分支),
                // 来源登记 detail_from_today, 分发点分路。
                let time = detail_time_string(course);
                let saved: HashMap<String, i64> = app
                    .repo
                    .prefs()
                    .get_conflict_default_top()
                    .iter()
                    .map(|(k, v)| (k.clone(), *v))
                    .collect();
                app.detail_course = Some(course.clone());
                app.detail_from_today = true;
                app.detail_sheet = Some(
                    sleepy_app::screens::today::detail::course_detail_with_saved(
                        course,
                        Some(time),
                        &model.courses,
                        model.time_json.as_deref(),
                        true,
                        Some(&saved),
                    ),
                );
            }
        }
        None => {}
    }
}
