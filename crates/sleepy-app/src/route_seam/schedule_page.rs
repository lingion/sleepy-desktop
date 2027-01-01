//! 课表页路由、空态和两种课表视图。
use crate::{styled_label, ShellApp};
use sleepy_app::render::pages::{show_schedule_page_dated, ScheduleDateContext};
use sleepy_app::render::strings::resolve_string;
use sleepy_app::screens::schedule::float_drag::CourseFloatState;
use sleepy_app::screens::schedule::float_drag::DragDimTarget;
use sleepy_app::screens::today::detail::{course_detail_with_saved, detail_time_string};
use sleepy_app::theme::course_color::pick_course_color_int;
use sleepy_app::theme::metrics::CTA_BUTTON_HEIGHT_DP;
use sleepy_app::theme::palette::WakeUpColorScheme;
use sleepy_app::theme::type_scale::{text_format, TypeToken};
use sleepy_core::model::Course;
use sleepy_core::model::TimeTable;
use sleepy_core::prefs::holiday::HolidayTransferEntry;
use sleepy_core::prefs::store::UiStyle;
use std::collections::HashMap;

#[derive(Clone)]
struct WeekPagerSession {
    key: (Option<i64>, String, i32),
    observed_week: i32,
    pager: sleepy_app::render::pages::WeekPager,
}

fn week_pager_session(app: &ShellApp, ctx: &egui::Context) -> WeekPagerSession {
    let week = app.pipeline.selected_week();
    let key = (
        app.pipeline.selected_table_id(),
        app.pipeline
            .current_table()
            .map(|t| t.start_date.clone())
            .unwrap_or_default(),
        app.pipeline.display_max_week(),
    );
    let existing =
        ctx.data_mut(|d| d.get_temp::<WeekPagerSession>(egui::Id::unique("schedule-week-pager")));
    if let Some(mut session) = existing.filter(|s| s.key == key) {
        if session.observed_week != week {
            session.observed_week = week;
            session.pager.request(week, key.2, ctx.input(|i| i.time));
        }
        session
    } else {
        WeekPagerSession {
            key,
            observed_week: week,
            pager: sleepy_app::render::pages::WeekPager::new(week),
        }
    }
}

fn store_week_pager(ctx: &egui::Context, session: WeekPagerSession) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique("schedule-week-pager"), session));
}

fn commit_settled_week(app: &mut ShellApp, session: &mut WeekPagerSession) {
    if let Some(week) = session.pager.settled() {
        if week != session.observed_week {
            app.apply_week_bump(week);
            session.observed_week = app.pipeline.selected_week();
        }
    }
}

/// 浮卡会话态以课表 id 为 key(ScheduleScreen.kt:185
/// remember(selectedTableId))登记等价: 首帧(key=None)不算改变,
/// 之后课表 id 变化即收层。换课表入口不止一处(顶栏切换、全部课表页、
/// main.rs 教务更新流程等), 故在 paint_schedule 绘制入口统一判断,
/// 不逐个入口补收层调用; 空课表页与 Full 周视图同样要登记本次课表 id。
pub(crate) fn sync_float_table_session(
    float_state: &mut CourseFloatState,
    key: &mut Option<Option<i64>>,
    table_id: Option<i64>,
) {
    if let Some(prev) = *key {
        if prev != table_id {
            float_state.dismiss();
        }
    }
    *key = Some(table_id);
}

/// ScheduleScreen.kt:180/186 LaunchedEffect(viewMode): 两方向切换
/// (卡片↔周视图)都收掉快加选区与浮卡; 点当前已选中的模式值不变不收。
pub(crate) fn apply_view_mode_change(
    app: &mut ShellApp,
    mode: sleepy_app::screens::schedule::topbar::ViewMode,
) {
    if mode != app.schedule_view_mode {
        app.schedule_view_mode = mode;
        app.quick_add_state.dismiss();
        app.float_state.dismiss();
    }
}

/// 义务 11 续: 详情弹层(课表页来源)输入快照(ScheduleScreen.kt:534-552
/// detailCourses remember keys 等价): 周次/课表 id 与起止日期和最大周数/
/// 课程列表/调休设置/当前有效时间表 JSON 任一项不同即视为需要重算。
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ScheduleDetailInputs {
    pub(crate) week: i32,
    pub(crate) table_id: i64,
    pub(crate) start_date: String,
    pub(crate) max_week: i32,
    pub(crate) courses: Vec<Course>,
    pub(crate) transfers: Vec<HolidayTransferEntry>,
    pub(crate) time_json: Option<String>,
}

/// 课表页来源详情弹层的当前输入快照; 当前课表取不到时返回 None, 调用方
/// 原样保留弹层不崩溃不清层。
pub(crate) fn capture_schedule_detail_inputs(app: &mut ShellApp) -> Option<ScheduleDetailInputs> {
    let table = app.pipeline.current_table()?.clone();
    let transfers = app.repo.prefs_mut().get_holiday_transfers(table.id);
    let time_json = app
        .pipeline
        .effective_current_table()
        .map(|t| t.time_json.clone());
    Some(ScheduleDetailInputs {
        week: app.schedule_week,
        table_id: table.id,
        start_date: table.start_date.clone(),
        max_week: table.max_week,
        courses: app.pipeline.courses().to_vec(),
        transfers,
        time_json,
    })
}

/// detailCourses 逐日投影重算(ScheduleScreen.kt:541-550 等价): 调休按
/// inputs.transfers, 周按 inputs.week, 课程池按 inputs.courses。
pub(crate) fn schedule_detail_courses(inputs: &ScheduleDetailInputs) -> Vec<Course> {
    let mut detail_courses = Vec::new();
    for day in 1..=7 {
        let date = sleepy_core::date_utils::date_of_week(&inputs.start_date, inputs.week, day);
        for mut c in sleepy_core::prefs::holiday::courses_for_date(
            date,
            &inputs.start_date,
            inputs.max_week,
            &inputs.courses,
            &inputs.transfers,
        ) {
            c.day = day;
            detail_courses.push(c);
        }
    }
    detail_courses
}

/// 义务 11 续: 详情弹层打开期间随数据变化重算(ScheduleScreen.kt:534-552);
/// 安卓切表不自动关闭详情弹层, 桌面同样不加。今日页来源
/// (detail_from_today)、弹层未打开、输入未变均不重算; 当前课表取不到时
/// 保持原样。重算只换弹层里的课程集合与由它得出的内容, 所选课程不变。
pub(crate) fn refresh_schedule_detail_if_stale(app: &mut ShellApp) {
    if app.detail_sheet.is_none() || app.detail_from_today {
        return;
    }
    let Some(course) = app.detail_course.clone() else {
        return;
    };
    let Some(inputs) = capture_schedule_detail_inputs(app) else {
        return;
    };
    if app.detail_schedule_inputs.as_ref() == Some(&inputs) {
        return;
    }
    let detail_courses = schedule_detail_courses(&inputs);
    let saved: HashMap<String, i64> = app
        .repo
        .prefs()
        .get_conflict_default_top()
        .iter()
        .map(|(k, v)| (k.clone(), *v))
        .collect();
    let time = detail_time_string(&course);
    app.detail_sheet = Some(course_detail_with_saved(
        &course,
        Some(time),
        &detail_courses,
        inputs.time_json.as_deref(),
        true,
        Some(&saved),
    ));
    app.detail_schedule_inputs = Some(inputs);
}

/// 拖拽置灰目标(CourseTableView.kt:1310-1318): 命中身份 + 当前周 = 起拖
/// 周; 冲突簇里的卡不变暗, 优先用 sleepy_core::conflict::find_clusters
/// 的结果(不另写算法)。courses 须与绘制同源(调用方传入 week_courses)。
pub(crate) fn schedule_drag_dim_target(
    float_state: &CourseFloatState,
    week: i32,
    courses: &[Course],
    time_json: Option<&str>,
) -> Option<DragDimTarget> {
    let target = DragDimTarget::from_float_state(float_state, week)?;
    let day_courses: Vec<Course> = courses
        .iter()
        .filter(|c| c.day == target.day)
        .cloned()
        .collect();
    let in_cluster = sleepy_core::conflict::find_clusters(&day_courses, time_json)
        .iter()
        .any(|cluster| cluster.courses.iter().any(|c| c.id == target.course_id));
    if in_cluster {
        None
    } else {
        Some(target)
    }
}

/// ScheduleScreen.kt:413-422: 长按拿到的是投影后的课(projected, day=显示
/// 星期); 用它的 id 去全部原始课程(pipeline.courses(), 非周投影)里找
/// original, 显示日期用 projected.day 算; 找不到原始课程返回 None。
pub(crate) fn resolve_long_press_occurrence(
    app: &mut ShellApp,
    week: i32,
    table: &TimeTable,
    projected: &Course,
) -> Option<sleepy_app::screens::edit::course_occurrence::CourseOccurrence> {
    let original = app
        .pipeline
        .courses()
        .iter()
        .find(|c| c.id == projected.id)?
        .clone();
    let display_date =
        sleepy_core::date_utils::date_of_week(&table.start_date, week, projected.day);
    let transfers = app.repo.prefs_mut().get_holiday_transfers(table.id);
    sleepy_app::screens::edit::course_occurrence::resolve(&original, display_date, &transfers)
}

pub(crate) fn paint_schedule(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    dark: bool,
    neutral: u32,
) {
    // ScheduleScreen.kt:185-186 floatState remember(selectedTableId) +
    // LaunchedEffect(viewMode) 等价之一: 换课表收浮卡, 覆盖空态/两种视图。
    sync_float_table_session(
        &mut app.float_state,
        &mut app.schedule_float_table_key,
        app.pipeline.selected_table_id(),
    );
    let mut pager = week_pager_session(app, ui.ctx());
    pager.pager.advance(ui.input(|i| i.time));
    commit_settled_week(app, &mut pager);
    let selected_week = app.pipeline.selected_week();
    app.float_state
        .sync_settled_week(selected_week, pager.pager.settled());
    store_week_pager(ui.ctx(), pager);
    // app-closeout 义务 8b: remember(selectedTableId, selectedWeek)
    // 键变重建选区态(ScheduleScreen.kt:168)，按选中周同步，不等翻页动画结束。
    sleepy_app::screens::schedule::sync_quick_add_session(
        &mut app.quick_add_state,
        &mut app.quick_add_key,
        app.pipeline.selected_table_id(),
        selected_week,
    );
    // ScheduleScreen.kt:218–266 按整表课程分流，选中周为空仍保留正常视图。
    if app.pipeline.tables().is_empty() || app.pipeline.courses().is_empty() {
        app.float_grid_effects.reset();
        app.schedule_snapshot = None;
        app.schedule_grid_rect = None;
        app.quick_add_state.dismiss();
        paint_empty_schedule(app, ui, scheme);
    } else {
        paint_populated_schedule(app, ui, scheme, dark, neutral);
    }
    let ui_style = app.repo.prefs().get_ui_style();
    app.paint_share_sheet(ui, scheme, ui_style, dark);
}

// ScheduleScreen.kt:1031–1156。无表卡片居中，有表无课卡片靠上。
fn paint_empty_schedule(app: &mut ShellApp, ui: &mut egui::Ui, scheme: &WakeUpColorScheme) {
    use sleepy_app::render::strings::resolve_string_locale;
    use sleepy_app::screens::mine::settings::layout::group_corner_dp;
    let locale = app.repo.prefs().get_language();
    let string = |key: &str| resolve_string_locale(key, &locale);
    let has_table = !app.pipeline.tables().is_empty();
    let (title, hint, primary, secondary) = if has_table {
        let name = app
            .pipeline
            .current_table()
            .map_or("", |table| table.name.as_str());
        (
            string("schedule_empty_name").replace("%1$s", name),
            string("schedule_empty_name_hint"),
            string("schedule_manual_first"),
            string("schedule_go_manage"),
        )
    } else {
        (
            string("schedule_empty"),
            string("schedule_empty_hint"),
            string("schedule_empty_import"),
            string("schedule_empty_create_table"),
        )
    };
    let style = app.repo.prefs().get_ui_style();
    let glass = style == UiStyle::LiquidGlass;
    let radius = group_corner_dp(app.settings_style(style));
    let margin = if has_table { 16.0 } else { 32.0 };
    let area = ui
        .available_rect_before_wrap()
        .shrink2(egui::vec2(margin, 12.0));
    let width = (area.width() - 48.0).max(1.0);
    let mut heading = text_format(TypeToken::TitleLarge);
    heading.font_id.family = sleepy_app::theme::fonts::medium_family();
    heading.color = scheme.on_surface;
    let mut body = text_format(TypeToken::BodyMedium);
    body.color = scheme.on_surface_variant;
    let labels = [(title, heading), (hint, body)].map(|(text, format)| {
        let mut job = egui::text::LayoutJob::single_section(text, format);
        job.wrap.max_width = width;
        ui.painter().layout_job(job)
    });
    let height = 48.0
        + 3.0 * 12.0
        + 2.0 * CTA_BUTTON_HEIGHT_DP
        + labels.iter().map(|label| label.size().y).sum::<f32>();
    let offset = if has_table {
        0.0
    } else {
        ((area.height() - height) / 2.0).max(0.0)
    };
    let card = egui::Rect::from_min_size(
        area.min + egui::vec2(0.0, offset),
        egui::vec2(area.width(), height),
    );
    ui.painter()
        .rect_filled(card, radius, scheme.surface_container);
    let mut y = card.top() + 24.0;
    for label in labels {
        let pos = egui::pos2(card.center().x - label.size().x / 2.0, y);
        y += label.size().y + 12.0;
        ui.painter().galley(pos, label, scheme.on_surface);
    }
    let mut button = |text, fill, color| {
        let mut format = text_format(TypeToken::LabelLarge);
        format.color = color;
        let rect = egui::Rect::from_min_size(
            egui::pos2(card.left() + 24.0, y),
            egui::vec2(width, CTA_BUTTON_HEIGHT_DP),
        );
        y += 68.0;
        ui.place(
            rect,
            egui::Button::new(egui::text::LayoutJob::single_section(text, format))
                .min_size(rect.size())
                .fill(fill)
                .stroke(egui::Stroke::NONE)
                .corner_radius(if glass { 28 } else { 16 }),
        )
        .clicked()
    };
    let first = button(primary, scheme.primary, scheme.on_primary);
    let second = button(
        secondary,
        scheme.secondary_container,
        scheme.on_secondary_container,
    );
    ui.advance_cursor_after_rect(card);
    if has_table && first {
        app.open_course_edit(None, None);
    } else if !has_table && second {
        app.create_table_and_edit();
    } else if first || second {
        app.host.session_mut().select(crate::Tab::Manage);
        app.push_import_entry(false);
    }
}

fn paint_populated_schedule(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    dark: bool,
    neutral: u32,
) {
    // G8: remember(selectedTableId) 会话态同步(切表两值重建为偏好值)须在
    // 顶栏绘制前建立(ScheduleScreen.kt:163-165), 否则换表第一帧顶栏仍用
    // 旧表比例; 周视图分支提前 return, 故不能留在它之后。
    app.row_scale_session.sync_table(
        app.pipeline.selected_table_id(),
        app.repo.prefs().get_grid_row_scale(),
    );
    app.paint_schedule_topbar(ui, scheme);
    // u11s: 失败 Toast 短条上屏(真实 Toast 平台面 CI, 与 backup_toast
    // 同款折算); 下一次成功操作不清除, 与安卓 Toast 自然超时语义记档。
    if let Some(msg) = &app.schedule_toast {
        styled_label(ui, msg, TypeToken::BodySmall, scheme.on_surface_variant);
    }
    // D4: 周视图/网格视图切换栏(ScheduleScreen.kt:335-347):
    // show_view_switcher 关则整条不画; 点击只改会话态(不写 prefs)。
    if app.repo.prefs().is_show_view_switcher() {
        let optical =
            app.glass_available && app.repo.prefs().get_ui_style() == UiStyle::LiquidGlass;
        if let Some(mode) = sleepy_app::render::pages::show_view_switcher_material(
            ui,
            scheme,
            app.schedule_view_mode,
            optical,
            app.glass_tier,
        ) {
            apply_view_mode_change(app, mode);
        }
    }
    let mut session = week_pager_session(app, ui.ctx());
    sleepy_app::render::pages::show_week_pager(
        ui,
        &mut session.pager,
        session.key.2,
        !app.float_state.dragging,
        |ui, week, interactive| {
            paint_schedule_week_content(app, ui, scheme, dark, neutral, week, interactive);
        },
    );
    commit_settled_week(app, &mut session);
    if session.pager.settled().is_none() && !app.float_state.dragging {
        app.schedule_snapshot = None;
    }
    store_week_pager(ui.ctx(), session);
}

#[allow(clippy::too_many_arguments)]
fn paint_schedule_week_content(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    dark: bool,
    neutral: u32,
    week: i32,
    interactive: bool,
) {
    if app.schedule_view_mode == sleepy_app::screens::schedule::topbar::ViewMode::Full {
        app.float_grid_effects.reset();
        if interactive {
            app.paint_full_week_page(ui, scheme, dark, neutral);
        } else {
            paint_full_week_at(app, ui, scheme, dark, neutral, week);
        }
        return;
    }
    let courses = app.pipeline.week_courses(&mut app.repo, week);
    // 义务 12: 登记课表外壳矩形供边缘预览条锚定(触发线锚可视表格外壳缘)。
    app.schedule_grid_rect = Some(ui.available_rect_before_wrap());
    let time_json = app.pipeline.effective_render_time_json();
    let visible_days: Vec<i32> = app
        .repo
        .prefs_mut()
        .get_visible_days()
        .into_iter()
        .collect();
    let grey_days: Vec<i32> = app
        .pipeline
        .week_grey_days(&mut app.repo, &mut app.holiday_pipeline, week)
        .into_iter()
        .collect();
    // G8: 捏合手势帧泵(设置开关关闭则手势不挂); 会话缩放同步已提前到
    // paint_schedule_topbar 之前(周视图分支提前 return 也要同步)。
    if interactive {
        app.pump_schedule_pinch(ui);
    }
    // 义务 15: 课表页与浮卡同源 prefs 实值 env。
    let mut env = sleepy_app::host::prefs_bridge::schedule_page_env(
        app.repo.prefs(),
        ui.ctx().pixels_per_point(),
        ui.ctx().zoom_factor(),
    );
    env.row_height_scale = app.row_scale_session.scale;
    // 拖拽置灰目标(CourseTableView.kt:1310-1318): 与网格同源的 courses/
    // time_json, 其他入口(小组件/截图/周视图)不设置本字段, 保持不变暗。
    env.drag_dim = schedule_drag_dim_target(&app.float_state, week, &courses, time_json.as_deref());
    // 取色预算表: 持久化 hue 单表读取(CourseColorDao.getHueMap 对位),
    // colorless prefs 消费; Fn 闭包不可携带 &mut cache, 先算后查。
    let hue_map: HashMap<String, f32> = {
        let mut dao = sleepy_app::host::repo::SqlCourseColorDao::new(app.repo.connection());
        sleepy_app::theme::course_color::CourseColorDao::get_hue_map(
            &mut dao,
            sleepy_core::model::CourseColor::GLOBAL_TABLE_KEY,
        )
        .into_iter()
        .collect()
    };
    let colorless = app.repo.prefs().is_course_colorless();
    let mut colors: HashMap<i64, u32> = HashMap::new();
    for course in &courses {
        let hue = hue_map.get(&course.group_id).copied();
        let color =
            pick_course_color_int(course, dark, neutral, colorless, hue, &mut app.color_cache);
        colors.insert(course.id, color);
    }
    let card_style = sleepy_app::host::schedule_pipeline::schedule_card_style(app.repo.prefs_mut());
    // 第 1 步接线: 冲突叠层配置(偏好决议 + 会话态), 每帧现装不缓存
    // (AppPrefs/ScheduleOverrideSession 均廉价克隆, 与 card_style 同频率重算)。
    let conflict_default_top: HashMap<String, i64> = app
        .repo
        .prefs()
        .get_conflict_default_top()
        .iter()
        .map(|(k, v)| (k.clone(), *v))
        .collect();
    let conflict_cfg = sleepy_app::render::conflict_paint::ConflictPaintConfig {
        style: app.repo.prefs().get_conflict_style(),
        stack_inset: app.repo.prefs_mut().get_conflict_stack_inset(),
        rail_inset: app.repo.prefs_mut().get_conflict_rail_inset(),
        fold_size: app.repo.prefs().get_conflict_fold_size(),
        session: app.schedule_override_session.clone(),
        default_top: conflict_default_top,
    };
    // 日头日期/isToday 锚日上下文(CourseTableView.kt:1031-1035、:1836-1842):
    // 与 FullWeekView 装配处(:4109-4112)同一来源 current_table().start_date。
    let date_ctx = {
        let start_date = app
            .pipeline
            .current_table()
            .map(|t| t.start_date.clone())
            .unwrap_or_default();
        ScheduleDateContext {
            start_date,
            current_week: week,
            today: app.data_now().date(),
        }
    };
    // 义务 13: 网格手势快照逐帧登记(空态早退 → None 清快照)。
    let grid_effects = app.float_grid_effects.frame(
        &app.float_state,
        app.pipeline.selected_table_id(),
        week,
        ui.input(|input| input.time),
    );
    let grid_capture = sleepy_app::glass_host::neutral_blur::GridBlurCapture::begin(ui);
    app.schedule_snapshot = show_schedule_page_dated(
        ui,
        scheme,
        &courses,
        time_json.as_deref(),
        &visible_days,
        &env,
        &card_style,
        &grey_days,
        dark,
        Some(&date_ctx),
        Some(&conflict_cfg),
        |course| colors.get(&course.id).copied().unwrap_or(neutral),
    );
    if app.schedule_snapshot.is_none() {
        app.schedule_grid_rect = None;
    }
    // 网格空态早退也收层(CourseTableView.kt:208-210 LaunchedEffect dismiss)。
    if interactive {
        if app.schedule_snapshot.is_none() {
            app.quick_add_state.dismiss();
        }
        app.register_quick_add_cell_semantics(ui);
        app.paint_quick_add_capsule(ui, scheme);
    }
    if app.schedule_snapshot.is_some() {
        grid_capture.paint(ui, grid_effects, scheme);
    } else {
        app.float_grid_effects.reset();
    }
}

//  B00 路由接缝预埋: `paint_full_week_page` 原样搬迁到本文件, 行为零变化。
/// D4 Full 周视图页(CourseTableView.kt FullWeekView → DetailPanel):
/// week.rs 冻结决策层消费, week_scale/two_column/hide_empty_days/use_alias
/// 全部 prefs 实值; 点击课程走既有详情单点(open_course_detail)。
pub(crate) fn paint_full_week_page(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    dark: bool,
    neutral: u32,
) {
    let week = app.schedule_week;
    paint_full_week_at(app, ui, scheme, dark, neutral, week);
}

fn paint_full_week_at(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    dark: bool,
    neutral: u32,
    week: i32,
) {
    let courses = app.pipeline.week_courses(&mut app.repo, week);
    let time_json = app.pipeline.effective_render_time_json();
    let visible_days: Vec<i32> = app
        .repo
        .prefs_mut()
        .get_visible_days()
        .into_iter()
        .collect();
    let grey_days: Vec<i32> = app
        .pipeline
        .week_grey_days(&mut app.repo, &mut app.holiday_pipeline, week)
        .into_iter()
        .collect();
    let hue_map: HashMap<String, f32> = {
        let mut dao = sleepy_app::host::repo::SqlCourseColorDao::new(app.repo.connection());
        sleepy_app::theme::course_color::CourseColorDao::get_hue_map(
            &mut dao,
            sleepy_core::model::CourseColor::GLOBAL_TABLE_KEY,
        )
        .into_iter()
        .collect()
    };
    let colorless = app.repo.prefs().is_course_colorless();
    // P1-1: LessonRow 取色带 groupRows(DetailDayCard :2352 groups =
    // 当日 courses.groupBy{groupId} → :2470 pickCourseColorComposeWithGroupRows),
    // 同名课程多地点 AUTO/CUSTOM 取色按同日同组行走 group 单点。
    let mut day_groups: HashMap<(i32, String), Vec<sleepy_core::model::Course>> = HashMap::new();
    for course in &courses {
        day_groups
            .entry((course.day, course.group_id.clone()))
            .or_default()
            .push(course.clone());
    }
    let mut colors: HashMap<i64, u32> = HashMap::new();
    for course in &courses {
        let hue = hue_map.get(&course.group_id).copied();
        let group_rows = day_groups
            .get(&(course.day, course.group_id.clone()))
            .map(|v| v.as_slice())
            .unwrap_or(&[]);
        let color = sleepy_app::theme::course_color::pick_course_color_int_with_group_rows(
            course,
            group_rows,
            dark,
            neutral,
            colorless,
            hue,
            &mut app.color_cache,
        );
        colors.insert(course.id, color);
    }
    // P1-1: FullWeekView 上下文装配(ScheduleScreen.kt:404-424)。
    // timeJsonByDay(:379-395): Full 视图逐日按实际日期水合作息, 解析失败回落当前水合表。
    let start_date = app
        .pipeline
        .current_table()
        .map(|t| t.start_date.clone())
        .unwrap_or_default();
    let mut time_json_by_day: HashMap<i32, String> = HashMap::new();
    if !start_date.trim().is_empty() {
        let fallback = time_json.clone().unwrap_or_default();
        for day in 1..=7 {
            let tj = sleepy_app::widgets::week_display::date_of_week(&start_date, week, day)
                .and_then(|date| app.pipeline.effective_table_for(date))
                .map(|t| sleepy_core::time_table::sanitize_time_json_for_display(&t.time_json))
                .unwrap_or_else(|| fallback.clone());
            time_json_by_day.insert(day, tj);
        }
    }
    let today = app.data_now().date();
    let prefs = app.repo.prefs_mut();
    let ctx = sleepy_app::render::pages::WeekPageContext {
        display_mode: prefs.get_display_mode(),
        time_json_by_day,
        start_date,
        current_week: week,
        today,
        show_date: prefs.is_show_date(),
        holiday_style: prefs.get_holiday_style(),
        dark,
        // navExtra 折算: Dock 余量由布局层 dock_bottom_inset 预留(D7 先例, 45ba807)。
        nav_extra: 0.0,
    };
    let action = sleepy_app::render::pages::show_week_page(
        ui,
        scheme,
        &courses,
        &visible_days,
        time_json.as_deref(),
        &grey_days,
        prefs.get_week_scale(),
        prefs.get_grid_corner_ratio(),
        prefs.is_week_two_column(),
        &prefs.get_week_two_column_mode(),
        prefs.is_week_hide_empty_days(),
        prefs.is_week_use_alias(),
        &ctx,
        |course| colors.get(&course.id).copied().unwrap_or(neutral),
    );
    match action {
        Some(sleepy_app::render::pages::WeekPageAction::OpenDetail(id)) => {
            if let Some(course) = courses.iter().find(|c| c.id == id) {
                app.open_course_detail(course);
            }
        }
        // 长按 → 单次课编辑(ScheduleScreen.kt:413-423 selectedOccurrence,
        // occurrenceEditDirect=false), 与浮卡入口同装配。
        Some(sleepy_app::render::pages::WeekPageAction::EditOccurrence(id)) => {
            if let (Some(projected), Some(table)) = (
                courses.iter().find(|c| c.id == id).cloned(),
                app.pipeline.effective_current_table().cloned(),
            ) {
                if let Some(occ) = resolve_long_press_occurrence(app, week, &table, &projected) {
                    app.occurrence_editor = Some(
                        sleepy_app::screens::edit::occurrence_editor::OccurrenceEditor::new(
                            occ, table, false,
                        ),
                    );
                }
            }
        }
        None => {}
    }
}

//  B00 路由接缝预埋: `paint_schedule_topbar` 原样搬迁到本文件, 行为零变化。
/// app-closeout 义务 6: 课表顶栏三槽真图标消费。
/// 决策单点全部消费 screens/schedule/topbar.rs(screens-1 冻结直译),
/// 度量走 render/measure.rs PainterMeasurer 注入, 本层只做绘制与回调:
/// - ScheduleToolbarLayout.kt:36-104 档位降级/fitScale/居中/左右锚放
/// - ScheduleScreen.kt:695-860 start(切表+历史胶囊)/center(周导航)/
///   end(加课+分享)三槽
/// - WeekNavButton :867-914 三分支(经典 48dp 座 32dp 圆 20dp 图标;
///   liquid+host 36dp glassControl 座; glasmio 36dp 玻璃桥面记档)
/// - UndoRedoCapsule :947-1030(32dp 两半+1x14dp 中缝, 禁用 α0.38)
///   桌面缺口记档: scaleUncommitted 行缩放会话态无对位(恒 false);
///   historyVisibility 过渡动画折算为瞬时挂载/卸载(无动画平台面)。
///   app-closeout 义务 8d contentDescription 逐点对位(ScheduleScreen.kt):
/// - :721 切表 schedule_switch_table → week_nav Some(label)
///   (paint_schedule_topbar 内 switch_center 调用已接);
/// - :740 scale_keep 随 scaleUncommitted 缺口一并无对位(恒 false 不可达,
///   语义键 schedule_scale_keep 待该会话态接真时随键接入);
/// - :770/:797 weekDescription → schedule_week_content_description 字段
///   逐帧登记 + label_response.widget_info(两布局分支已接, 义务 6);
/// - :835 加课 schedule_add_course / :841 分享 schedule_share_table →
///   week_nav Some(label)(义务 6 已接); undo/redo widget_info 已接;
/// - :626 表切换弹窗当前行 Check 图标 contentDescription=null(装饰性,
///   语义由行文案承载), 桌面无需额外节点, 1:1 不加标签;
/// - :888/:897/:913 WeekNavButton contentDescriptionRes=null 分支
///   (左右翻周箭头)基线即无标签, 桌面 week_nav None 同口径(禁发明)。
pub(crate) fn paint_schedule_topbar(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
) {
    use sleepy_app::screens::schedule::topbar as tb;
    let has_undo = app.repo.undo().has_snapshot();
    let has_redo = app.repo.undo().has_redo_snapshot();
    let scale_uncommitted = app.row_scale_session.uncommitted();
    let week = app.pipeline.selected_week();
    let max_week = app.pipeline.display_max_week();
    let start_date = app
        .pipeline
        .current_table()
        .map(|t| t.start_date.clone())
        .unwrap_or_default();
    let today = app.data_now().date();
    let actual_week = app
        .pipeline
        .week_display_context()
        .map(|c| c.actual_week)
        .unwrap_or_else(|| sleepy_core::date_utils::current_week(&start_date, today));
    let is_on_actual = week == actual_week;
    // semesterStatus 与 week_display.rs 同源单点(desktop/reminder,
    // WeekDisplayContext.semester_status 同一枚举), 禁第二份判型。
    let semester = app
        .pipeline
        .week_display_context()
        .map(|c| c.semester_status)
        .unwrap_or_else(|| {
            sleepy_app::desktop::reminder::semester_status(&start_date, max_week, today)
        });
    let status = match semester {
        sleepy_app::desktop::reminder::SemesterStatus::BeforeStart => {
            tb::SemesterStatus::BeforeStart
        }
        sleepy_app::desktop::reminder::SemesterStatus::AfterEnd => tb::SemesterStatus::AfterEnd,
        sleepy_app::desktop::reminder::SemesterStatus::InRange => tb::SemesterStatus::InRange,
    };
    let status_label = match status {
        tb::SemesterStatus::BeforeStart => Some(resolve_string("semester_not_started")),
        tb::SemesterStatus::AfterEnd => Some(resolve_string("semester_ended")),
        tb::SemesterStatus::InRange => None,
    };
    let week_label = resolve_string("schedule_current_week").replace("%1$d", &week.to_string());
    let number_label = tb::week_number_label(week);
    let week_description = tb::week_description(status, week, status_label.as_deref());
    app.schedule_week_content_description = Some(week_description.clone());
    let ui_style = app.repo.prefs().get_ui_style();
    let clicks = sleepy_app::render::pages::render_schedule_topbar(
        ui,
        scheme,
        has_undo,
        has_redo,
        scale_uncommitted,
        week,
        actual_week,
        &week_label,
        &number_label,
        &week_description,
        ui_style,
        app.glass_tier,
    );
    // 回调分派(基线 :269-333): 帧内先画后动, 避免借用冲突;
    // 绘制与命中判定已搬到 render::pages::render_schedule_topbar 共用体,
    // 这里只消费返回的 ScheduleTopbarClicks 分派副作用。
    if clicks.undo {
        app.handle_undo_click();
    }
    if clicks.redo {
        app.handle_redo_click();
    }
    if clicks.scale_keep {
        // onScaleCommit(:296-299): 落盘长期生效 + saved 追平。
        let committed = app.row_scale_session.commit();
        app.repo.prefs_mut().set_grid_row_scale(committed);
    }
    if clicks.switch_table {
        app.schedule_table_switcher = true;
    }
    if clicks.add_course {
        // MainActivity.kt:330-360 onManualAdd → navigator.openAddCourse()。
        app.open_course_edit(None, None);
    }
    if clicks.share {
        app.open_share_sheet();
    }
    if clicks.prev_week {
        app.apply_week_bump(week - 1);
        ui.ctx().request_repaint();
    }
    if clicks.next_week {
        app.apply_week_bump(week + 1);
        ui.ctx().request_repaint();
    }
    if clicks.label {
        match tb::week_label_click(is_on_actual) {
            tb::WeekLabelClick::OpenPicker => app.schedule_week_picker = true,
            tb::WeekLabelClick::JumpToActual => {
                app.apply_week_bump(actual_week);
                ui.ctx().request_repaint();
            }
        }
    }
    // 弹窗(:845-860): 周选择器/课表切换。第 3 步追加冲突徽标选课弹窗
    // (卡 showPicker, 与前两个弹窗同帧同批次, 画在网格之上)。
    app.paint_schedule_week_picker(ui, scheme);
    app.paint_schedule_table_switcher(ui, scheme);
    app.paint_conflict_picker(ui, scheme);
}

//  B00 路由接缝预埋: `paint_schedule_week_picker` 原样搬迁到本文件, 行为零变化。
/// ScheduleWeekPicker.kt:33-80: 44dp 圆 FlowRow 8dp 间距,
/// 选中 primary/onPrimary Bold 其余 surfaceContainerHigh/onSurface,
/// 标题 schedule_jump_week, cancel 关弹(:76-78)。
/// FlowRow 折行折算: 每行 floor((w+8)/(44+8)) 颗, 超 400dp 滚动域
/// 折算 ScrollArea(垂直)。
pub(crate) fn paint_schedule_week_picker(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
) {
    if !app.schedule_week_picker {
        return;
    }
    let max_week = app.pipeline.display_max_week();
    let current = app.pipeline.selected_week();
    let mut select: Option<i32> = None;
    let mut dismiss = false;
    egui::Area::new(egui::Id::unique("schedule_week_dialog"))
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .show(ui.ctx(), |ui| {
            egui::Frame::new()
                .fill(scheme.surface_container)
                .corner_radius(16.0)
                .inner_margin(egui::Margin::same(20))
                .show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 12.0;
                        styled_label(
                            ui,
                            &resolve_string("schedule_jump_week"),
                            TypeToken::TitleMedium,
                            scheme.on_surface,
                        );
                        let inner_w = 320.0f32.min(ui.available_width());
                        let per_row = (((inner_w + 8.0) / 52.0).floor() as i32).max(1);
                        egui::ScrollArea::vertical()
                            .max_height(400.0)
                            .show(ui, |ui| {
                                ui.spacing_mut().item_spacing = egui::vec2(8.0, 8.0);
                                let rows = (max_week + per_row - 1) / per_row;
                                for row in 0..rows {
                                    // 修复轮 P3-3: spacedBy(8.dp,
                                    // CenterHorizontally)(:48), 末行不满
                                    // 也居中: 按本行颗数补左缩进。
                                    let count = (max_week - row * per_row).min(per_row);
                                    let row_w =
                                        count as f32 * 44.0 + (count - 1).max(0) as f32 * 8.0;
                                    let full_w =
                                        per_row as f32 * 44.0 + (per_row - 1).max(0) as f32 * 8.0;
                                    ui.horizontal(|ui| {
                                        ui.add_space(((full_w - row_w) / 2.0).max(0.0));
                                        for col in 0..per_row {
                                            let week = row * per_row + col + 1;
                                            if week > max_week {
                                                break;
                                            }
                                            let selected = week == current;
                                            let (rect, response) = ui.allocate_exact_size(
                                                egui::vec2(44.0, 44.0),
                                                egui::Sense::click(),
                                            );
                                            ui.painter().circle_filled(
                                                rect.center(),
                                                22.0,
                                                if selected {
                                                    scheme.primary
                                                } else {
                                                    scheme.surface_container_high
                                                },
                                            );
                                            let mut format = text_format(TypeToken::LabelLarge);
                                            format.font_id.family = if selected {
                                                sleepy_app::theme::fonts::bold_family()
                                            } else {
                                                egui::FontFamily::Proportional
                                            };
                                            let color = if selected {
                                                scheme.on_primary
                                            } else {
                                                scheme.on_surface
                                            };
                                            let galley = ui.painter().layout_no_wrap(
                                                week.to_string(),
                                                format.font_id.clone(),
                                                color,
                                            );
                                            ui.painter().galley(
                                                rect.center() - galley.size() / 2.0,
                                                galley,
                                                color,
                                            );
                                            if response.clicked() {
                                                select = Some(week);
                                            }
                                        }
                                    });
                                }
                            });
                        if ui.button(resolve_string("cancel")).clicked() {
                            dismiss = true;
                        }
                    });
                });
        });
    if let Some(week) = select {
        // onSelectWeek → changeWeek + menuOpen=false(:851-856)。
        app.apply_week_bump(week);
        ui.ctx().request_repaint();
        app.schedule_week_picker = false;
    } else if dismiss {
        app.schedule_week_picker = false;
    }
}

//  B00 路由接缝预埋: `paint_schedule_table_switcher` 原样搬迁到本文件, 行为零变化。
/// TableSwitcherDialog(ScheduleScreen.kt:582-638): 标题
/// schedule_switch_table; 行 clip small 8dp, 当前行 primaryContainer/
/// onPrimaryContainer + Check 18dp primary, 其余 surfaceContainer/onSurface;
/// 行 padding v10 h8, 行距 4dp, bodyMedium Medium 字重;
/// onSelect → selectTable + 关弹(:325-328)。360dp 滚动域折算 ScrollArea。
pub(crate) fn paint_schedule_table_switcher(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
) {
    if !app.schedule_table_switcher {
        return;
    }
    let tables = app.pipeline.tables().to_vec();
    let selected_id = app.pipeline.selected_table_id();
    let mut select: Option<i64> = None;
    egui::Area::new(egui::Id::unique("schedule_table_dialog"))
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
        .show(ui.ctx(), |ui| {
            egui::Frame::new()
                .fill(scheme.surface_container)
                .corner_radius(16.0)
                .inner_margin(egui::Margin::same(20))
                .show(ui, |ui| {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 12.0;
                        styled_label(
                            ui,
                            &resolve_string("schedule_switch_table"),
                            TypeToken::TitleMedium,
                            scheme.on_surface,
                        );
                        egui::ScrollArea::vertical()
                            .max_height(360.0)
                            .show(ui, |ui| {
                                ui.spacing_mut().item_spacing.y = 4.0;
                                for table in &tables {
                                    let is_current = Some(table.id) == selected_id;
                                    let row_w = ui.available_width();
                                    let mut format = text_format(TypeToken::BodyMedium);
                                    format.font_id.family =
                                        sleepy_app::theme::fonts::medium_family();
                                    format.color = if is_current {
                                        scheme.on_primary_container
                                    } else {
                                        scheme.on_surface
                                    };
                                    let color = format.color;
                                    // 修复轮 P3-4: maxLines=2 + weight(1f)
                                    // (ScheduleScreen.kt:617-621): 名列宽 =
                                    // 行宽 - 左右 padding - 当前行 Check 座,
                                    // wrap.max_rows=2 + 省略号收尾(课卡 :615-619
                                    // 同款折算, 禁 layout_no_wrap 无限宽)。
                                    let check_seat = if is_current { 18.0 + 8.0 } else { 0.0 };
                                    let text_w = (row_w - 16.0 - check_seat).max(40.0);
                                    let mut job = egui::text::LayoutJob::single_section(
                                        table.name.clone(),
                                        format,
                                    );
                                    job.wrap.max_width = text_w;
                                    job.wrap.max_rows = 2;
                                    // Compose 对无空白长串按字形断行, 对位
                                    // break_anywhere(课卡名同语域)。
                                    job.wrap.break_anywhere = true;
                                    job.wrap.overflow_character = Some('…');
                                    let galley = ui.painter().layout_job(job);
                                    let row_h = galley.size().y.max(18.0) + 20.0;
                                    let (rect, response) = ui.allocate_exact_size(
                                        egui::vec2(row_w, row_h),
                                        egui::Sense::click(),
                                    );
                                    ui.painter().rect_filled(
                                        rect,
                                        sleepy_app::theme::shape::corner_radius(
                                            sleepy_app::theme::shape::ShapeToken::Small,
                                        ),
                                        if is_current {
                                            scheme.primary_container
                                        } else {
                                            scheme.surface_container
                                        },
                                    );
                                    let text_pos = egui::pos2(
                                        rect.min.x + 8.0,
                                        rect.center().y - galley.size().y / 2.0,
                                    );
                                    ui.painter().galley(text_pos, galley, color);
                                    if is_current {
                                        let check_rect = egui::Rect::from_center_size(
                                            egui::pos2(rect.max.x - 8.0 - 9.0, rect.center().y),
                                            egui::vec2(18.0, 18.0),
                                        );
                                        sleepy_app::render::icons::paint_icon(
                                            ui.painter(),
                                            &sleepy_app::render::icons::CHECK_OUTLINED,
                                            check_rect,
                                            scheme.primary,
                                        );
                                    }
                                    if response.clicked() {
                                        select = Some(table.id);
                                    }
                                }
                            });
                    });
                });
        });
    if let Some(id) = select {
        let now = app.data_now();
        app.pipeline.select_table(&mut app.repo, id, now);
        app.schedule_week = app.pipeline.selected_week();
        app.schedule_max_week = app.pipeline.display_max_week();
        app.schedule_table_switcher = false;
    }
}

//  B00 路由接缝预埋: `pump_schedule_pinch` 原样搬迁到本文件, 行为零变化。
/// G8 捏合手势帧泵: 仅 settings_grid_pinch_zoom 开启且两指起点落在网格内时挂手势,
/// 帧规约走 row_scale::PinchGesture(基线 pointerInput 局部变量组逐字段对位)。
/// 桌面网格无滚动容器(整页拟合, 基线 vericalScroll 不在本单元面), 基线锚点滚动补偿
/// target 在此无消费点; 消费标记保留供未来翻页手势竞争(基线 :1622-1632)。
pub(crate) fn pump_schedule_pinch(app: &mut ShellApp, ui: &egui::Ui) {
    if !app.repo.prefs().is_grid_pinch_zoom() {
        app.row_pinch.reset();
        return;
    }
    let Some(grid) = app.schedule_grid_rect else {
        app.row_pinch.reset();
        return;
    };
    let events = ui.input(|i| i.events.clone());
    for event in events {
        if let egui::Event::Touch { id, phase, pos, .. } = event {
            use egui::TouchPhase;
            match phase {
                TouchPhase::Start if grid.contains(pos) => app.row_pinch.ingest(
                    sleepy_app::screens::schedule::row_scale::TouchEvent::Start {
                        id: id.0,
                        x: pos.x,
                        y: pos.y,
                    },
                ),
                TouchPhase::Move => app.row_pinch.ingest(
                    sleepy_app::screens::schedule::row_scale::TouchEvent::Move {
                        id: id.0,
                        x: pos.x,
                        y: pos.y,
                    },
                ),
                TouchPhase::End | TouchPhase::Cancel => app
                    .row_pinch
                    .ingest(sleepy_app::screens::schedule::row_scale::TouchEvent::End { id: id.0 }),
                _ => {}
            }
        }
    }
    let Some(snapshot) = &app.schedule_snapshot else {
        return;
    };
    let outcome = app.row_pinch.update(
        snapshot.row_h,
        snapshot.base_row_h,
        app.repo.prefs().get_grid_scale(),
    );
    if let Some(next_row_dp) = outcome.row_dp {
        app.row_scale_session
            .set_from_row_height(next_row_dp, snapshot.base_row_h);
        ui.ctx().request_repaint();
    }
    let _ = outcome.consume;
}

//  B00 路由接缝预埋: `paint_quick_add_capsule` 原样搬迁到本文件, 行为零变化。
/// app-closeout 义务 8b: 加课胶囊绘制与确认(QuickAddCourse.kt:66-112 +
/// CourseTableView.kt:1330-1377)。几何锚 = 列节奏 x + yOfRows(start),
/// 高 = yOfRows(end)+rowH-gapH-yOfRows(start)。确认 = dismiss +
/// onQuickAdd(day, startNode, step) → onAddAt(currentTable.id,
/// page+1, ...) → InitialCourseSlot 简版表单。拉伸把手像素面归渲染批
/// (记档), 本批锁可达性与确认链。
pub(crate) fn paint_quick_add_capsule(
    app: &mut ShellApp,
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
) {
    let Some(sel) = app.quick_add_state.selection else {
        app.quick_add_capsule = None;
        return;
    };
    let Some(snapshot) = app.schedule_snapshot.clone() else {
        app.quick_add_capsule = None;
        return;
    };
    let Some(day_index) = snapshot.sorted_days.iter().position(|d| *d == sel.day) else {
        app.quick_add_capsule = None;
        return;
    };
    let (Some(&start_idx), Some(&end_idx)) = (
        snapshot.row_index_of.get(&sel.start_node),
        snapshot.row_index_of.get(&sel.end_node),
    ) else {
        app.quick_add_capsule = None;
        return;
    };
    // 修复轮 P2-3: 几何单源 = 快照 body_y0; env 仅供「+」字号缩放。
    let env = sleepy_app::host::prefs_bridge::schedule_page_env(
        app.repo.prefs(),
        ui.ctx().pixels_per_point(),
        ui.ctx().zoom_factor(),
    );
    let body_y0 = snapshot.body_y0;
    let y_start =
        snapshot
            .geometry
            .y_of_rows(start_idx as f32, snapshot.row_h, snapshot.meal_gap_extra);
    let y_end =
        snapshot
            .geometry
            .y_of_rows(end_idx as f32, snapshot.row_h, snapshot.meal_gap_extra)
            + snapshot.row_h
            - snapshot.gap_h;
    let rect = egui::Rect::from_min_size(
        egui::pos2(
            snapshot.origin.x
                + snapshot.time_w
                + snapshot.gap_w
                + (snapshot.col_w + snapshot.gap_w) * day_index as f32,
            snapshot.origin.y + body_y0 + y_start,
        ),
        egui::vec2(snapshot.col_w, y_end - y_start),
    );
    app.quick_add_capsule = Some(rect);
    let response = ui.interact(
        rect,
        ui.scope_id().with("quick_add_capsule"),
        egui::Sense::click(),
    );
    // app-closeout 义务 8d: contentDescription=label(QuickAddCourse.kt
    // :79 label=occurrence_quick_add(startNode,endNode), :90 semantics)。
    // 上下拉伸把手 contentDescription=occurrence_quick_add_start/end
    // (:96 handleLabel/:100 semantics): 把手像素+拖拽面归渲染批(8b 记档),
    // 语义随把手一并归该批,
    // 本批静默丢弃零容忍 — 键已在 strings.rs(:221-222/:857-858)。
    let label = resolve_string("occurrence_quick_add")
        .replace("%1$d", &sel.start_node.to_string())
        .replace("%2$d", &sel.end_node.to_string());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label.clone()));
    let painter = ui.painter();
    painter.rect_filled(
        rect,
        sleepy_app::theme::shape::corner_radius(sleepy_app::theme::shape::ShapeToken::Medium),
        scheme.primary_container,
    );
    // 修复轮 P3-5: isGlass = LiquidGlass 且玻璃宿主在场(QuickAddCourse
    // .kt:76-77/:89): 玻璃胶囊免 1dp primary 描边, 缺席仍描边;
    // 能力判定走 sheet_glass_present 同源单点。
    let is_glass =
        app.sheet_glass_present() && app.repo.prefs().get_ui_style() == UiStyle::LiquidGlass;
    if !is_glass {
        painter.rect_stroke(
            rect,
            sleepy_app::theme::shape::corner_radius(sleepy_app::theme::shape::ShapeToken::Medium),
            egui::Stroke::new(1.0, scheme.primary),
            egui::StrokeKind::Inside,
        );
    }
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        "+",
        egui::FontId::proportional(24.0 * env.scale),
        scheme.on_primary_container,
    );
    if response.clicked() {
        // onConfirm(:1374-1377): dismiss + onQuickAdd; ScheduleScreen.kt
        // :429 补 currentTable.id + page+1 → InitialCourseSlot。
        if let Some((day, node, step)) = app.quick_add_state.confirm() {
            if let Some(table) = app.pipeline.current_table() {
                let slot = sleepy_app::screens::edit::course_editor::InitialCourseSlot {
                    table_id: table.id,
                    week: app.schedule_week,
                    day,
                    node,
                    step,
                };
                app.open_course_edit(None, Some(slot));
            }
        }
    }
}

//  B00 路由接缝预埋: `quick_add_cell_at` 原样搬迁到本文件, 行为零变化。
/// app-closeout 义务 8b: 空格命中(本地 dp 域)。x 节奏与
/// float_lift_placement 同源(time_w+gap_w 起列); y = 快照 body_y0
/// (修复轮 P2-3: 绘制帧真实 env 算出的 pad+head_h+gap_h) + yOfRows,
/// 禁第二份 env(1.0,1.0) 重算(HiDPI pad 取整差即错位)。课程卡矩形
/// 命中 → None(卡上层消费, CourseTableView.kt:1135-1136);
/// 占位行 → None(:1133 !isPlaceholder 闸)。
pub(crate) fn quick_add_cell_at(
    app: &ShellApp,
    local: egui::Pos2,
    snapshot: &sleepy_app::render::pages::ScheduleGridSnapshot,
) -> Option<(i32, i32)> {
    if snapshot.cards.iter().any(|(_, r)| r.contains(local)) {
        return None;
    }
    let pitch = snapshot.col_w + snapshot.gap_w;
    let rel_x = local.x - snapshot.time_w - snapshot.gap_w;
    if rel_x < 0.0 {
        return None;
    }
    let day_index = (rel_x / pitch).floor() as usize;
    if day_index >= snapshot.sorted_days.len() {
        return None;
    }
    if rel_x - pitch * day_index as f32 > snapshot.col_w {
        return None;
    }
    let body_y0 = snapshot.body_y0;
    let time_json = app.pipeline.effective_render_time_json()?;
    let slots = sleepy_core::time_table::time_slots_for(&time_json);
    for (row_index, node) in snapshot.visible_nodes.iter().enumerate() {
        let row_top = body_y0
            + snapshot.geometry.y_of_rows(
                row_index as f32,
                snapshot.row_h,
                snapshot.meal_gap_extra,
            );
        let row_bottom = row_top + snapshot.row_h - snapshot.gap_h;
        if local.y >= row_top && local.y < row_bottom {
            let placeholder = slots
                .iter()
                .find(|s| s.node_start == *node)
                .map(|s| s.is_placeholder())
                .unwrap_or(true);
            if placeholder {
                return None;
            }
            return Some((snapshot.sorted_days[day_index], *node));
        }
    }
    None
}

//  B00 路由接缝预埋: `feed_quick_add_gestures` 原样搬迁到本文件, 行为零变化。
/// app-closeout 义务 8b: 空格子长按喂判型(CourseTableView.kt:1138-1140
/// floatAware onLongClick; 桌面 onOccurrenceMove 恒接 → floatAware 恒真,
/// B 契约轻点无动作)。浮卡激活期不喂(:1136 空档按下已被 ancestor 消费)。
pub(crate) fn feed_quick_add_gestures(app: &mut ShellApp, ui: &egui::Ui, now: f64) {
    if app.float_state.course.is_some() {
        return;
    }
    let Some(snapshot) = app.schedule_snapshot.clone() else {
        return;
    };
    let origin = snapshot.origin;
    // quick-add 指针事件采样: (本地坐标, pressed, 按下命中格)。
    type QuickAddSample = (egui::Pos2, bool, Option<(i32, i32)>);
    let samples: Vec<QuickAddSample> = ui.input(|i| {
        i.events
            .iter()
            .filter_map(|e| match e {
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    ..
                } => {
                    let local = *pos - origin.to_vec2();
                    let cell = if *pressed {
                        app.quick_add_cell_at(local, &snapshot)
                    } else {
                        None
                    };
                    Some((local, *pressed, cell))
                }
                egui::Event::PointerMoved(pos) => Some((*pos - origin.to_vec2(), true, None)),
                _ => None,
            })
            .collect()
    });
    for (pos, pressed, cell) in samples {
        if let Some(range) =
            app.quick_add_press
                .on_sample((pos.x, pos.y), now * 1000.0, pressed, cell)
        {
            app.quick_add_state.select(range);
        }
    }
    // 长按等待期逐帧续喂(帧粒度计时, 与浮卡宿主 PointerMoved 同口径):
    // 无事件帧也推进超时判定。
    if let Some(pos) = ui.input(|i| i.pointer.interact_pos()) {
        if ui.input(|i| i.pointer.primary_down()) {
            let local = pos - origin.to_vec2();
            if let Some(range) =
                app.quick_add_press
                    .on_sample((local.x, local.y), now * 1000.0, true, None)
            {
                app.quick_add_state.select(range);
            }
            ui.ctx().request_repaint();
        }
    }
}

//  B00 路由接缝预埋: `quick_add_outside_press` 原样搬迁到本文件, 行为零变化。
/// app-closeout 义务 8b: dismissQuickAddOnOutsidePress
/// (QuickAddCourse.kt:50-63): 选区存在时胶囊外按下 = dismiss +
/// 消费该按下(同一下不得再喂浮卡/起选区)。返回是否消费本帧手势。
pub(crate) fn quick_add_outside_press(app: &mut ShellApp, ui: &egui::Ui) -> bool {
    if app.quick_add_state.selection.is_none() {
        return false;
    }
    let down = ui.input(|i| {
        i.events.iter().find_map(|e| match e {
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                ..
            } => Some(*pos),
            _ => None,
        })
    });
    let Some(pos) = down else { return false };
    let inside = app
        .quick_add_capsule
        .map(|r| r.contains(pos))
        .unwrap_or(false);
    app.quick_add_state.outside_press(inside)
}

//  B00 路由接缝预埋: `register_quick_add_cell_semantics` 原样搬迁到本文件, 行为零变化。
/// app-closeout 义务 8d: 空格加课格 contentDescription 承载
/// (CourseTableView.kt:1131-1133 addLabel = occurrence_add_cell
/// (localizedDay, nodeStart), semantics 挂 Spacer 层 — 占格课卡另层
/// 消费点击, 语义节点仍逐格登记)。桌面点击/长按判型走
/// quick_add_press 单点(8b), 本函数只登记 hover 语义节点不吞点击;
/// 几何与 quick_add_cell_at 同口径(修复轮 P2-3: 直接消费快照
/// body_y0, 即绘制帧真实 env 算出的 pad+head_h+gap_h)。
/// testTag "add-course-$day-$node"(:1132) 对位 id 键。
pub(crate) fn register_quick_add_cell_semantics(app: &mut ShellApp, ui: &mut egui::Ui) {
    let Some(snapshot) = app.schedule_snapshot.clone() else {
        return;
    };
    let Some(time_json) = app.pipeline.effective_render_time_json() else {
        return;
    };
    let slots = sleepy_core::time_table::time_slots_for(&time_json);
    let body_y0 = snapshot.body_y0;
    let pitch = snapshot.col_w + snapshot.gap_w;
    for (row_index, node) in snapshot.visible_nodes.iter().enumerate() {
        let placeholder = slots
            .iter()
            .find(|s| s.node_start == *node)
            .map(|s| s.is_placeholder())
            .unwrap_or(true);
        if placeholder {
            continue;
        }
        let row_top = body_y0
            + snapshot.geometry.y_of_rows(
                row_index as f32,
                snapshot.row_h,
                snapshot.meal_gap_extra,
            );
        for (day_index, day) in snapshot.sorted_days.iter().enumerate() {
            let rect = egui::Rect::from_min_size(
                egui::pos2(
                    snapshot.origin.x + snapshot.time_w + snapshot.gap_w + pitch * day_index as f32,
                    snapshot.origin.y + row_top,
                ),
                egui::vec2(snapshot.col_w, snapshot.row_h - snapshot.gap_h),
            );
            let day_name = sleepy_app::screens::today::model::localized_day(
                *day,
                &sleepy_app::screens::today::model::DAY_NAMES,
            );
            let label = resolve_string("occurrence_add_cell")
                .replace("%1$s", &day_name)
                .replace("%2$d", &node.to_string());
            let response = ui.interact(
                rect,
                ui.scope_id().with(("add_course_cell", *day, *node)),
                egui::Sense::hover(),
            );
            response
                .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label.clone()));
        }
    }
}

//  B00 路由接缝预埋: `sync_schedule_session_lifecycle` 原样搬迁到本文件, 行为零变化。
/// 义务 3: remember 生命周期边沿(ScheduleScreen.kt:134-140) —
/// 课表页离开组合作用域(active→inactive)两 map 重置; 翻页/周切换
/// 不经过此边沿, 会话态存活。切表不清(键域裁定 :551-555)。
pub(crate) fn sync_schedule_session_lifecycle(app: &mut ShellApp, active: bool) {
    if app.schedule_session_active && !active {
        app.float_grid_effects.reset();
        app.schedule_override_session.reset();
        // app-closeout 义务 8b: 离开课表页 remember 作用域销毁,
        // 选区态一并重置(ScheduleScreen.kt:168 remember 生命周期)。
        app.quick_add_state.dismiss();
        app.quick_add_key = None;
        app.quick_add_capsule = None;
        // G8: 离开课表页手势会话一并重置(remember 作用域销毁)。
        app.row_pinch.reset();
    }
    app.schedule_session_active = active;
}

#[cfg(test)]
mod empty_schedule_golden {
    use super::*;
    use sleepy_app::theme::palette::{dark_scheme, light_scheme};
    use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs};

    // 二进制路由场景直接走 ShellApp，与库级 golden 的固定有课夹具隔离。
    #[test]
    fn schedule_empty_frames() {
        for (scene, has_table, dark) in [
            ("schedule/no_table/light", false, false),
            ("schedule/no_table/dark", false, true),
            ("schedule/no_courses/light", true, false),
            ("schedule/no_courses/dark", true, true),
        ] {
            let repo = sleepy_app::host::repo::Repo::new(
                sleepy_core::db::open_memory().unwrap(),
                AppPrefs::new(JsonFilePrefs::in_memory()),
                (|| 1_700_000_000_000) as fn() -> i64,
            );
            let mut app = ShellApp::with_repo(repo, None);
            if has_table {
                app.repo
                    .insert_table(sleepy_core::model::TimeTable {
                        name: "春季".into(),
                        start_date: "2026-09-07".into(),
                        ..Default::default()
                    })
                    .unwrap();
            }
            app.reload_data();
            let ctx = egui::Context::default();
            sleepy_app::theme::fonts::install_fonts(&ctx);
            let scheme = if dark { dark_scheme() } else { light_scheme() };
            ctx.set_visuals(sleepy_app::render::theme::scheme_to_visuals(&scheme, dark));
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(480.0, 800.0),
                )),
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                app.paint_schedule(ui, &scheme, dark, crate::course_neutral_argb(&scheme));
            });
            out.textures_delta.clear();
            let texts: Vec<_> = out
                .shapes
                .iter()
                .filter_map(|shape| match &shape.shape {
                    egui::Shape::Text(text) => Some(text.galley.job.text.as_str()),
                    _ => None,
                })
                .collect();
            let expected = if has_table {
                [
                    "「春季」还是空的",
                    "往这张课表里加课，或导入新的课表",
                    "手动添加课程",
                    "前往课表管理",
                ]
            } else {
                [
                    "还没有课表",
                    "前往「课表管理」导入，或手动创建第一张课表。",
                    "导入第一张课表",
                    "手动创建第一张课表",
                ]
            };
            assert_eq!(texts, expected, "{scene}");
            let card = out
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Rect(rect) if rect.fill == scheme.surface_container => {
                        Some(rect.rect)
                    }
                    _ => None,
                })
                .expect(scene);
            assert_eq!(card.left(), if has_table { 16.0 } else { 32.0 }, "{scene}");
            if has_table {
                assert_eq!(card.top(), 12.0, "{scene}");
            } else {
                assert_eq!(card.center().y, 400.0, "{scene}");
            }
            // 对齐 Theme.kt SleepyTheme.Buttons.ctaHeight=56dp: 空课表态两个主按钮
            // 的高度必须取自 CTA_BUTTON_HEIGHT_DP, 不再写死字面量。
            let primary_button = out
                .shapes
                .iter()
                .find_map(|shape| match &shape.shape {
                    egui::Shape::Rect(rect) if rect.fill == scheme.primary => Some(rect.rect),
                    _ => None,
                })
                .expect(scene);
            assert_eq!(primary_button.height(), CTA_BUTTON_HEIGHT_DP, "{scene}");
        }
    }
}

#[cfg(test)]
mod schedule_session_state_tests {
    use super::*;
    use sleepy_app::screens::schedule::topbar::ViewMode;
    use sleepy_app::screens::schedule::QuickAddRange;
    use sleepy_core::migration::database::{CourseDao, SqliteDaos};
    use sleepy_core::model::{Course, TimeTable};
    use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs};

    fn minimal_app() -> ShellApp {
        let repo = sleepy_app::host::repo::Repo::new(
            sleepy_core::db::open_memory().unwrap(),
            AppPrefs::new(JsonFilePrefs::in_memory()),
            (|| 1_700_000_000_000) as fn() -> i64,
        );
        ShellApp::with_repo(repo, None)
    }

    fn sample_course() -> sleepy_core::model::Course {
        sleepy_core::model::Course::default()
    }

    // 两张各有一节课的课表, 供行高比例换表同步测试复用(detail_app 同款最小夹具)。
    fn two_table_app() -> (ShellApp, i64, i64) {
        let repo = sleepy_app::host::repo::Repo::new(
            sleepy_core::db::open_memory().unwrap(),
            AppPrefs::new(JsonFilePrefs::in_memory()),
            (|| 1_700_000_000_000) as fn() -> i64,
        );
        let mut app = ShellApp::with_repo(repo, None);
        app.test_now = Some(
            chrono::NaiveDate::from_ymd_opt(2026, 9, 21)
                .unwrap()
                .and_hms_opt(10, 0, 0)
                .unwrap(),
        );
        let a_id = app
            .repo
            .insert_table(TimeTable {
                name: "甲".to_owned(),
                start_date: "2026-09-07".to_owned(),
                max_week: 20,
                nodes_per_day: 12,
                time_json: sleepy_core::time_table::DEFAULT_TIME_JSON.to_owned(),
                ..TimeTable::default()
            })
            .unwrap();
        let course_a = Course {
            table_id: a_id,
            course_name: "高数".to_owned(),
            day: 1,
            start_node: 1,
            step: 2,
            start_week: 1,
            end_week: 20,
            group_id: "g-a".to_owned(),
            ..Course::default()
        };
        CourseDao::insert(&mut SqliteDaos::new(app.repo.connection()), course_a);
        let b_id = app
            .repo
            .insert_table(TimeTable {
                name: "乙".to_owned(),
                start_date: "2026-09-07".to_owned(),
                max_week: 20,
                nodes_per_day: 12,
                time_json: sleepy_core::time_table::DEFAULT_TIME_JSON.to_owned(),
                ..TimeTable::default()
            })
            .unwrap();
        let course_b = Course {
            table_id: b_id,
            course_name: "大物".to_owned(),
            day: 1,
            start_node: 1,
            step: 2,
            start_week: 1,
            end_week: 20,
            group_id: "g-b".to_owned(),
            ..Course::default()
        };
        CourseDao::insert(&mut SqliteDaos::new(app.repo.connection()), course_b);
        app.reload_data();
        (app, a_id, b_id)
    }

    #[test]
    fn p07_pager_distinguishes_gesture_and_button_selection_and_resets_on_table_switch() {
        let (mut app, _, b_id) = two_table_app();
        app.apply_week_bump(3);
        let ctx = egui::Context::default();
        let gesture_started_at = ctx.input(|i| i.time);
        let mut session = week_pager_session(&app, &ctx);
        session
            .pager
            .request(4, app.pipeline.display_max_week(), gesture_started_at);
        session.pager.advance(gesture_started_at + 0.15);
        commit_settled_week(&mut app, &mut session);
        assert_eq!(app.pipeline.selected_week(), 3);
        assert_eq!(app.schedule_week, 3);
        session.pager.advance(gesture_started_at + 0.30);
        commit_settled_week(&mut app, &mut session);
        assert_eq!(app.pipeline.selected_week(), 4);
        assert_eq!(app.schedule_week, 4);
        store_week_pager(&ctx, session);

        app.apply_week_bump(5);
        assert_eq!(app.pipeline.selected_week(), 5);
        assert_eq!(app.schedule_week, 5);
        let button_started_at = ctx.input(|i| i.time);
        let mut session = week_pager_session(&app, &ctx);
        assert_eq!(session.pager.target_week, 5);
        assert_eq!(session.pager.settled(), None);
        assert!((session.pager.position - 4.0).abs() < 0.001);
        session.pager.advance(button_started_at + 0.30);
        assert_eq!(session.pager.settled(), Some(5));
        commit_settled_week(&mut app, &mut session);
        assert_eq!(app.pipeline.selected_week(), 5);
        assert_eq!(app.schedule_week, 5);
        store_week_pager(&ctx, session);

        let now = app.data_now();
        app.pipeline.select_table(&mut app.repo, b_id, now);
        let next = week_pager_session(&app, &ctx);
        assert_eq!(next.pager.settled(), Some(app.pipeline.selected_week()));
        assert_eq!(next.pager.target_week, app.pipeline.selected_week());
    }

    fn paint_once(app: &mut ShellApp, view_mode: ViewMode) {
        app.schedule_view_mode = view_mode;
        let ctx = egui::Context::default();
        sleepy_app::theme::fonts::install_fonts(&ctx);
        let scheme = sleepy_app::theme::palette::light_scheme();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(480.0, 800.0),
            )),
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            app.paint_schedule(ui, &scheme, false, crate::course_neutral_argb(&scheme));
        });
        out.textures_delta.clear();
    }

    // ScheduleScreen.kt:163-165: rowHeightScale/savedRowScale 以课表 id 为
    // key, 须在顶栏绘制前建立 — 换表第一帧结束时就要属于新课表(卡片视图)。
    #[test]
    fn row_scale_syncs_to_new_table_on_first_frame_cards_view() {
        let (mut app, a_id, b_id) = two_table_app();
        paint_once(&mut app, ViewMode::Cards);
        assert_eq!(app.row_scale_session.table_id, Some(a_id));
        let now = app.data_now();
        app.pipeline.select_table(&mut app.repo, b_id, now);
        paint_once(&mut app, ViewMode::Cards);
        assert_eq!(app.row_scale_session.table_id, Some(b_id));
    }

    // 周视图分支提前 return, 换表同步仍须在第一帧内完成。
    #[test]
    fn row_scale_syncs_to_new_table_on_first_frame_full_view() {
        let (mut app, a_id, b_id) = two_table_app();
        paint_once(&mut app, ViewMode::Full);
        assert_eq!(app.row_scale_session.table_id, Some(a_id));
        let now = app.data_now();
        app.pipeline.select_table(&mut app.repo, b_id, now);
        paint_once(&mut app, ViewMode::Full);
        assert_eq!(app.row_scale_session.table_id, Some(b_id));
    }

    // ScheduleScreen.kt:185 remember(selectedTableId): 首帧(key=None)无旧值
    // 可比, 不算改变, 不应收掉浮卡。
    #[test]
    fn float_table_session_first_paint_is_not_a_change() {
        let mut float_state = CourseFloatState {
            course: Some(sample_course()),
            ..Default::default()
        };
        let mut key: Option<Option<i64>> = None;
        sync_float_table_session(&mut float_state, &mut key, Some(1));
        assert!(float_state.course.is_some());
        assert_eq!(key, Some(Some(1)));
    }

    // 同一课表内换周(跨周拖动)不应收掉浮卡 — 浮卡 key 只认课表 id。
    #[test]
    fn float_table_session_same_table_across_weeks_keeps_float() {
        let mut float_state = CourseFloatState {
            course: Some(sample_course()),
            ..Default::default()
        };
        let mut key = Some(Some(1));
        sync_float_table_session(&mut float_state, &mut key, Some(1));
        assert!(float_state.course.is_some());
    }

    // 换课表(顶栏切换/全部课表页/main.rs 教务更新流程等任一入口殊途同归到
    // paint_schedule 绘制入口)应收掉浮卡。
    #[test]
    fn float_table_session_table_switch_dismisses_float() {
        let mut float_state = CourseFloatState {
            course: Some(sample_course()),
            ..Default::default()
        };
        let mut key = Some(Some(1));
        sync_float_table_session(&mut float_state, &mut key, Some(2));
        assert!(float_state.course.is_none());
        assert_eq!(key, Some(Some(2)));
    }

    // ScheduleScreen.kt:180/186 LaunchedEffect(viewMode): 卡片→周视图、
    // 周视图→卡片两个方向都要收掉快加选区与浮卡。
    #[test]
    fn view_mode_change_dismisses_both_in_either_direction() {
        for (from, to) in [
            (ViewMode::Cards, ViewMode::Full),
            (ViewMode::Full, ViewMode::Cards),
        ] {
            let (mut app, table_id, other_id) = two_table_app();
            app.repo.undo_mut().clear();
            let rows_before = app.repo.get_courses(table_id);
            let other_before = app.repo.get_courses(other_id);
            let table_before = app.repo.get_table(table_id);
            let notifications = app.repo.refresh_widgets_requests();
            app.schedule_view_mode = from;
            app.quick_add_state.select(QuickAddRange {
                day: 1,
                start_node: 0,
                end_node: 0,
            });
            app.float_state.course = Some(rows_before[0].clone());
            app.float_state.dragging = true;
            app.float_state.week = 3;
            app.float_state.origin_week = 3;
            app.float_state.origin_start_node = 1;
            app.float_state.origin_end_node = 2;
            app.float_state.start_node = 1;
            app.float_state.end_node = 4;
            apply_view_mode_change(&mut app, to);
            paint_once(&mut app, to);
            assert_eq!(app.schedule_view_mode, to, "{from:?}->{to:?}");
            assert!(
                app.quick_add_state.selection.is_none(),
                "{from:?}->{to:?} 应收掉快加选区"
            );
            assert!(
                app.float_state.course.is_none(),
                "{from:?}->{to:?} 应收掉浮卡"
            );
            assert!(!app.float_state.dragging);
            assert!(app.float_handler.is_none(), "切模式不得提交 pending 拉伸");
            assert_eq!(app.repo.get_courses(table_id), rows_before);
            assert_eq!(app.repo.get_courses(other_id), other_before);
            assert_eq!(app.repo.get_table(table_id), table_before);
            assert_eq!(app.repo.refresh_widgets_requests(), notifications);
            assert!(!app.repo.undo().has_snapshot());
            assert!(!app.repo.undo().has_redo_snapshot());
        }
    }

    // 点当前已选中的模式(新值等于旧值)不应清空任何会话态。
    #[test]
    fn view_mode_tap_on_current_mode_does_not_dismiss() {
        let mut app = minimal_app();
        app.schedule_view_mode = ViewMode::Cards;
        app.quick_add_state.select(QuickAddRange {
            day: 1,
            start_node: 0,
            end_node: 0,
        });
        app.float_state.course = Some(sample_course());
        apply_view_mode_change(&mut app, ViewMode::Cards);
        assert!(app.quick_add_state.selection.is_some());
        assert!(app.float_state.course.is_some());
    }

    fn week_only_course(id: i64, group: &str, start_week: i32, end_week: i32) -> Course {
        Course {
            id,
            table_id: 1,
            course_name: "高数".to_owned(),
            day: 1,
            start_node: 1,
            step: 2,
            start_week,
            end_week,
            group_id: group.to_owned(),
            ..Course::default()
        }
    }

    // ScheduleScreen.kt:541-550 投影语义: 课程只在生效周区间命中, 换周应
    // 让重算结果随之变化(此前周为空, 命中周非空)。
    #[test]
    fn schedule_detail_courses_changes_with_week() {
        let course = week_only_course(1, "g-a", 2, 2);
        let base = ScheduleDetailInputs {
            week: 1,
            table_id: 1,
            start_date: "2026-09-07".to_owned(),
            max_week: 20,
            courses: vec![course],
            transfers: Vec::new(),
            time_json: None,
        };
        assert!(
            schedule_detail_courses(&base).is_empty(),
            "第 1 周课程未生效, 应为空"
        );
        let mut week2 = base.clone();
        week2.week = 2;
        assert!(
            !schedule_detail_courses(&week2).is_empty(),
            "换到生效的第 2 周, 重算结果应变化"
        );
    }

    // 课程列表变化(多一门同周课)应让重算结果的条目数随之变化。
    #[test]
    fn schedule_detail_courses_changes_with_course_list() {
        let base = ScheduleDetailInputs {
            week: 1,
            table_id: 1,
            start_date: "2026-09-07".to_owned(),
            max_week: 20,
            courses: vec![week_only_course(1, "g-a", 1, 20)],
            transfers: Vec::new(),
            time_json: None,
        };
        let baseline_len = schedule_detail_courses(&base).len();
        let mut with_extra = base.clone();
        with_extra.courses.push(week_only_course(2, "g-b", 1, 20));
        assert!(
            schedule_detail_courses(&with_extra).len() > baseline_len,
            "课程列表变化应让重算结果随之变化"
        );
    }

    // 调休设置参与快照相等性判定: 仅调休不同即视为输入变化, 刷新逻辑才会
    // 据此触发重算(courses_for_date 本身的调休投影细节不在本步范围)。
    #[test]
    fn schedule_detail_inputs_equality_is_sensitive_to_transfers() {
        let courses = vec![week_only_course(1, "g-a", 1, 20)];
        let base = ScheduleDetailInputs {
            week: 1,
            table_id: 1,
            start_date: "2026-09-07".to_owned(),
            max_week: 20,
            courses,
            transfers: Vec::new(),
            time_json: None,
        };
        let mut with_transfer = base.clone();
        with_transfer.transfers = vec![HolidayTransferEntry {
            source_date: sleepy_core::date_utils::date_of_week(&base.start_date, base.week, 6),
            target_date: sleepy_core::date_utils::date_of_week(&base.start_date, base.week, 1),
            segment_id: "seg".to_owned(),
        }];
        assert_ne!(base, with_transfer, "调休设置变化应让输入快照判定为不同");
    }

    // 弹层打开期间输入未变时不重算: 直接在弹层内容上做标记, 原样输入下
    // 调用刷新, 标记应保留(未被重建覆盖)。
    #[test]
    fn refresh_schedule_detail_is_noop_when_inputs_unchanged() {
        let (mut app, a_id, _b_id) = two_table_app();
        let course_a = app
            .pipeline
            .courses()
            .iter()
            .find(|c| c.table_id == a_id)
            .cloned()
            .unwrap();
        app.open_course_detail(&course_a);
        let marker = "不应被覆盖的标记";
        app.detail_sheet.as_mut().unwrap().rows[0].value = marker.to_owned();
        refresh_schedule_detail_if_stale(&mut app);
        assert_eq!(
            app.detail_sheet.as_ref().unwrap().rows[0].value,
            marker,
            "输入未变不应重算, 标记应保留"
        );
    }

    // 课程列表变化(换表/加课等入口殊途同归到 pipeline.courses())时, 弹层
    // 内容应随之重算; 所选课程仍是原来点开的那一门。
    #[test]
    fn refresh_schedule_detail_rebuilds_when_course_list_changes() {
        let (mut app, a_id, _b_id) = two_table_app();
        let course_a = app
            .pipeline
            .courses()
            .iter()
            .find(|c| c.table_id == a_id)
            .cloned()
            .unwrap();
        app.open_course_detail(&course_a);
        assert!(
            app.detail_sheet.as_ref().unwrap().default_top.is_none(),
            "单课无冲突, 起始不应有置顶区"
        );
        let marker = "不应被覆盖的标记";
        app.detail_sheet.as_mut().unwrap().rows[0].value = marker.to_owned();
        let conflicting = sleepy_core::model::Course {
            table_id: a_id,
            course_name: "英语".to_owned(),
            day: course_a.day,
            start_node: course_a.start_node,
            step: course_a.step,
            start_week: course_a.start_week,
            end_week: course_a.end_week,
            group_id: "g-conflict".to_owned(),
            ..sleepy_core::model::Course::default()
        };
        CourseDao::insert(&mut SqliteDaos::new(app.repo.connection()), conflicting);
        app.reload_data();
        refresh_schedule_detail_if_stale(&mut app);
        assert_ne!(
            app.detail_sheet.as_ref().unwrap().rows[0].value,
            marker,
            "课程列表变化应触发重算"
        );
        assert!(
            app.detail_sheet.as_ref().unwrap().default_top.is_some(),
            "新增同槽课程后应出现置顶区, 证明重算用了新课程列表"
        );
        assert_eq!(
            app.detail_course.as_ref().map(|c| c.id),
            Some(course_a.id),
            "重算不应改变所选课程"
        );
    }

    // 今日页来源的详情弹层不受本步重算逻辑影响。
    #[test]
    fn refresh_schedule_detail_skips_today_sourced_sheet() {
        let (mut app, a_id, _b_id) = two_table_app();
        let course_a = app
            .pipeline
            .courses()
            .iter()
            .find(|c| c.table_id == a_id)
            .cloned()
            .unwrap();
        app.detail_course = Some(course_a.clone());
        app.detail_from_today = true;
        app.detail_sheet = Some(sleepy_app::screens::today::detail::course_detail(
            &course_a,
            None,
            std::slice::from_ref(&course_a),
            None,
            true,
        ));
        let marker = "今日页标记不应被动";
        app.detail_sheet.as_mut().unwrap().rows[0].value = marker.to_owned();
        refresh_schedule_detail_if_stale(&mut app);
        assert_eq!(
            app.detail_sheet.as_ref().unwrap().rows[0].value,
            marker,
            "今日页来源不应被课表页重算逻辑改动"
        );
        assert!(
            app.detail_schedule_inputs.is_none(),
            "今日页来源不应登记课表页输入快照"
        );
    }

    fn dragging_float_state(course: Course, week: i32) -> CourseFloatState {
        let mut state = CourseFloatState::default();
        state.lift(
            course,
            sleepy_app::screens::schedule::float_drag::FloatLift {
                day: 1,
                week,
                start_node: 1,
                end_node: 2,
                x: 0.0,
                y: 0.0,
                width: 40.0,
                height: 80.0,
                is_grey: false,
            },
        );
        state.dragging = true;
        state
    }

    // CourseTableView.kt:1310-1318: 拖动中且当前周等于起拖周时, 才有置灰
    // 目标, 且只认那一张原占位卡的身份。
    #[test]
    fn schedule_drag_dim_target_marks_the_dragged_card_in_origin_week() {
        let course = week_only_course(1, "g-a", 1, 20);
        let state = dragging_float_state(course.clone(), 1);
        let target = schedule_drag_dim_target(&state, 1, std::slice::from_ref(&course), None)
            .expect("拖拽中+起拖周应有置灰目标");
        assert!(target.matches(&course));
        assert!(!target.matches(&week_only_course(2, "g-b", 1, 20)));
    }

    // 没有拖动: 不置灰。
    #[test]
    fn schedule_drag_dim_target_none_when_not_dragging() {
        let course = week_only_course(1, "g-a", 1, 20);
        let mut state = dragging_float_state(course.clone(), 1);
        state.dragging = false;
        assert!(schedule_drag_dim_target(&state, 1, std::slice::from_ref(&course), None).is_none());
    }

    // 换到别的周(非起拖周): 不置灰。
    #[test]
    fn schedule_drag_dim_target_none_on_other_week() {
        let course = week_only_course(1, "g-a", 1, 20);
        let state = dragging_float_state(course.clone(), 1);
        assert!(schedule_drag_dim_target(&state, 2, std::slice::from_ref(&course), None).is_none());
    }

    // 冲突簇里的课不变暗(优先用 sleepy_core::conflict::find_clusters 的
    // 结果): 同日同时段两门课互相重叠, 即便正在拖的是其中一门也不置灰。
    #[test]
    fn schedule_drag_dim_target_none_when_course_in_conflict_cluster() {
        let course = week_only_course(1, "g-a", 1, 20);
        let overlapping = week_only_course(2, "g-b", 1, 20);
        let state = dragging_float_state(course.clone(), 1);
        let courses = vec![course, overlapping];
        assert!(schedule_drag_dim_target(&state, 1, &courses, None).is_none());
    }

    // ScheduleScreen.kt:413-422: 调休把周四(day=4)的课挪到周日后, 在周日
    // 那张卡(投影 day=7)上长按, 编辑器拿到的是原始课程(day=4)与投影后的
    // 显示日期(周日那天)。
    #[test]
    fn resolve_long_press_occurrence_uses_original_course_and_projected_date() {
        let repo = sleepy_app::host::repo::Repo::new(
            sleepy_core::db::open_memory().unwrap(),
            AppPrefs::new(JsonFilePrefs::in_memory()),
            (|| 1_700_000_000_000) as fn() -> i64,
        );
        let mut app = ShellApp::with_repo(repo, None);
        let table_id = app
            .repo
            .insert_table(TimeTable {
                name: "甲".to_owned(),
                start_date: "2026-09-07".to_owned(),
                max_week: 20,
                ..TimeTable::default()
            })
            .unwrap();
        let original = Course {
            table_id,
            course_name: "高数".to_owned(),
            day: 4,
            start_node: 1,
            step: 2,
            start_week: 1,
            end_week: 20,
            group_id: "g-a".to_owned(),
            ..Course::default()
        };
        let original_id = CourseDao::insert(
            &mut SqliteDaos::new(app.repo.connection()),
            original.clone(),
        );
        app.reload_data();
        let thursday = chrono::NaiveDate::from_ymd_opt(2026, 9, 24).unwrap();
        let sunday = chrono::NaiveDate::from_ymd_opt(2026, 9, 27).unwrap();
        app.repo.prefs_mut().set_holiday_transfers(
            table_id,
            vec![sleepy_core::prefs::holiday::HolidayTransferEntry {
                source_date: thursday,
                target_date: sunday,
                segment_id: "seg".to_owned(),
            }],
        );
        let table = app.pipeline.effective_current_table().cloned().unwrap();
        let projected = Course {
            day: 7,
            id: original_id,
            ..original.clone()
        };
        let occ = resolve_long_press_occurrence(&mut app, 3, &table, &projected)
            .expect("调休目标日有源课程, 应解析出 occurrence");
        assert_eq!(
            occ.course.day, 4,
            "编辑器里的原始课程星期应是 4, 不是投影后的 7"
        );
        assert_eq!(occ.display_date, sunday, "显示日期应是投影后的周日那天");
    }
}
