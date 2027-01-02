//! D5 悬浮小窗运行面(修复批 B2 单元 9): 生产侧消费 float_shell 命令与
//! render/widgets_paint.rs 五形态绘制。基线锚: DESIGN.md:135-141 用户裁决 6
//! (复刻成桌面悬浮小窗, 几何/滚动/紧凑窗契约 1:1) + WidgetProvider 各族
//! onCreate 管线。本层只做「实例集 → eframe 视口 → 五形态帧」接线,
//! 不新造任何窗口行为: 无边框/置顶/穿透/尺寸命令全部走 float_shell 单点。
//! 本机禁开窗口: 视口真实行为归 CI 冒烟; 纯 CPU 探针锁帧组装分发。

use egui::{ViewportBuilder, ViewportCommand};

use crate::desktop::window_memory::WindowGeometry;
use crate::screens::widgets::create::CreateRequest;
use crate::theme::palette::WakeUpColorScheme;
use crate::widgets::forms::WidgetFamily;
use crate::widgets::models::{TwoDayData, WeekData, WidgetData};

/// 编辑页数据适配。真实课程仍来自实例的同一份周源；样例只在预览模型中存在。
/// WidgetAppearancePreview.kt:79-88：今日强制查询最近忙日，但今天有课时仍优先今天。
pub fn edit_preview_forms(
    source: Option<&crate::widgets::instance_data::WidgetWeekSource>,
    family: WidgetFamily,
    now: chrono::NaiveDateTime,
    prefs: &sleepy_core::prefs::store::AppPrefs<sleepy_core::prefs::store::JsonFilePrefs>,
    dark: bool,
) -> crate::widgets::instance_data::WidgetFormModels {
    use crate::widgets::instance_data::{assemble_widget_forms, WidgetFormModels};
    let today = now.date();
    let mut forms = source.map_or_else(
        || WidgetFormModels {
            today: WidgetData::new(
                today,
                Vec::new(),
                sleepy_core::time_table::DEFAULT_TIME_JSON.to_owned(),
                false,
            ),
            two_day: TwoDayData::new(Vec::new(), false),
            week: WeekData::new(Vec::new(), false),
        },
        |source| assemble_widget_forms(source, now),
    );
    apply_prefs_to_forms(&mut forms, source, prefs, dark);

    if matches!(
        family,
        WidgetFamily::Today | WidgetFamily::TodaySmall | WidgetFamily::TodayWide
    ) {
        forms.today = if let Some(source) = source {
            let forced = preview_nearest_source(source, now, prefs);
            let date = if !source.courses_on(today, false).is_empty() {
                today
            } else if !source
                .courses_on(forced.display.target_date, false)
                .is_empty()
            {
                forced.display.target_date
            } else {
                today
            };
            // loadToday 的强制开关只用于选日期。loadDataForDate 的状态仍取正常源。
            let mut data = WidgetData::new(
                date,
                source.courses_on(date, false),
                source.table_for(date).time_json,
                true,
            );
            data.is_dark = dark;
            data.theme_key = prefs.get_theme_key();
            data.is_today = date == today;
            data.is_grey = preview_day_is_grey(source, date, prefs);
            data.semester_status = crate::desktop::reminder::semester_status(
                &source.table.start_date,
                source.table.max_week,
                crate::desktop::reminder::course_date_for_date(date, &source.transfers)
                    .unwrap_or(date),
            );
            data.week_display_status =
                crate::widgets::week_display::status_for_selected_date(&source.display, date);
            data.nearest_busy_target_date = (source.display.target_date != today
                && source.display.status
                    == crate::widgets::models::WeekDisplayStatus::NearestBusyDay
                && !source
                    .courses_on(source.display.target_date, false)
                    .is_empty())
            .then_some(source.display.target_date);
            if data.courses.is_empty() {
                let mut sample = sample_today_preview(today, &prefs.get_language());
                sample.is_dark = data.is_dark;
                sample.theme_key = data.theme_key;
                sample
            } else {
                data
            }
        } else {
            // 安卓无源时直接 todaySample，沿用默认主题及浅色，而非用户课表。
            sample_today_preview(today, &prefs.get_language())
        };
    }
    // WidgetAppearancePreview.kt:91-112：先保留正常双日结果；两列全空才强制重试。
    if matches!(
        family,
        WidgetFamily::TwoDay | WidgetFamily::TwoDaySmall | WidgetFamily::TwoDayWide
    ) {
        if let Some(source) = source {
            for day in &mut forms.two_day.days {
                day.is_grey = preview_day_is_grey(source, day.date, prefs);
            }
        }
        if forms.two_day.days.iter().all(|day| day.courses.is_empty()) {
            let forced = source.map(|source| preview_nearest_source(source, now, prefs));
            if let Some(forced) = forced.filter(|source| {
                source.display.status == crate::widgets::models::WeekDisplayStatus::NearestBusyDay
                    && !source
                        .courses_on(source.display.target_date, false)
                        .is_empty()
            }) {
                // 复用最近两个忙日与逐日作息装配。仅替换安卓 copy 指定的字段，
                // 正常装载器的深浅色、主题和 weekDisplayStatus 必须保留。
                forms.two_day.days = assemble_widget_forms(&forced, now).two_day.days;
                forms.two_day.has_table = true;
                forms.two_day.semester_status = crate::desktop::reminder::SemesterStatus::InRange;
            } else {
                use crate::widgets::models::DayData;
                use chrono::Datelike as _;
                let sample = sample_today_preview(today, &prefs.get_language());
                let tomorrow = today + chrono::Duration::days(1);
                let theme_key = forms.two_day.theme_key.clone();
                forms.two_day = TwoDayData::new(
                    vec![
                        DayData::new(
                            today,
                            today.weekday().number_from_monday() as i32,
                            sample.courses,
                            sample.time_json,
                        ),
                        DayData::new(
                            tomorrow,
                            tomorrow.weekday().number_from_monday() as i32,
                            Vec::new(),
                            sleepy_core::time_table::DEFAULT_TIME_JSON.to_owned(),
                        ),
                    ],
                    true,
                );
                forms.two_day.theme_key = theme_key;
            }
        }
    }
    forms
}

/// 逐日节假日置灰判定(HolidayManager.shouldGrey)。自定义区间只取一次, 网络条目按年只读一次。
pub fn day_grey_checker<'a>(
    source: &'a crate::widgets::instance_data::WidgetWeekSource,
    prefs: &'a sleepy_core::prefs::store::AppPrefs<sleepy_core::prefs::store::JsonFilePrefs>,
) -> impl FnMut(chrono::NaiveDate) -> bool + 'a {
    use chrono::Datelike as _;
    let mut snapshot = sleepy_core::prefs::store::AppPrefs::new(prefs.store().clone());
    let ranges = snapshot.get_holiday_ranges();
    let mut entries_by_year = std::collections::BTreeMap::new();
    move |date| {
        let entries = entries_by_year.entry(date.year()).or_insert_with(|| {
            crate::host::holiday_cache::disk_cache(prefs, date.year()).unwrap_or_default()
        });
        sleepy_core::holiday_manager::should_grey_pure(
            date,
            entries,
            &ranges,
            prefs.is_holiday_grey_holiday(),
            prefs.is_holiday_grey_weekend(),
            prefs.is_holiday_ignore_workday(),
            Some(source.table.id),
            &source.transfers,
        )
    }
}

/// 小窗与编辑页预览共用: 把深浅色、主题键、显示日期、可见天数和逐日置灰写进三族数据
/// (WeekGridWidgetProvider.kt:1038-1086 及各族 loadData)。没有课表时不算置灰。
pub fn apply_prefs_to_forms(
    forms: &mut crate::widgets::instance_data::WidgetFormModels,
    source: Option<&crate::widgets::instance_data::WidgetWeekSource>,
    prefs: &sleepy_core::prefs::store::AppPrefs<sleepy_core::prefs::store::JsonFilePrefs>,
    dark: bool,
) {
    forms.today.is_dark = dark;
    forms.two_day.is_dark = dark;
    forms.week.is_dark = dark;
    let theme_key = prefs.get_theme_key();
    forms.today.theme_key = theme_key.clone();
    forms.two_day.theme_key = theme_key.clone();
    forms.week.theme_key = theme_key;
    forms.week.show_date = prefs.is_show_date();
    let mut snapshot = sleepy_core::prefs::store::AppPrefs::new(prefs.store().clone());
    forms.week.visible_days = snapshot.get_visible_days().into_iter().collect();
    if let Some(source) = source {
        let mut is_grey = day_grey_checker(source, prefs);
        forms.today.is_grey = is_grey(forms.today.date);
        for day in forms.two_day.days.iter_mut().chain(&mut forms.week.days) {
            day.is_grey = is_grey(day.date);
        }
    }
}

fn preview_day_is_grey(
    source: &crate::widgets::instance_data::WidgetWeekSource,
    date: chrono::NaiveDate,
    prefs: &sleepy_core::prefs::store::AppPrefs<sleepy_core::prefs::store::JsonFilePrefs>,
) -> bool {
    day_grey_checker(source, prefs)(date)
}

fn preview_nearest_source(
    source: &crate::widgets::instance_data::WidgetWeekSource,
    now: chrono::NaiveDateTime,
    prefs: &sleepy_core::prefs::store::AppPrefs<sleepy_core::prefs::store::JsonFilePrefs>,
) -> crate::widgets::instance_data::WidgetWeekSource {
    let trigger = if prefs.is_nearest_busy_day_empty_day_trigger() {
        crate::widgets::week_display::NearestBusyDayTrigger::EmptyDay
    } else {
        crate::widgets::week_display::NearestBusyDayTrigger::AfterClasses
    };
    crate::widgets::instance_data::WidgetWeekSource {
        display: crate::widgets::week_display::resolve(
            &source.table.start_date,
            source.table.max_week,
            now,
            &source.courses,
            &source.table.time_json,
            true,
            &source.transfers,
            trigger,
        ),
        table: source.table.clone(),
        courses: source.courses.clone(),
        transfers: source.transfers.clone(),
        period_table: source.period_table.clone(),
    }
}

fn sample_today_preview(today: chrono::NaiveDate, locale: &str) -> WidgetData {
    use crate::render::strings::resolve_string_locale;
    use chrono::Datelike as _;
    let courses = [
        (
            -1,
            "preview-1",
            "widget_preview_sample_math",
            "widget_preview_sample_math_room",
            1,
            "#FF6750A4",
        ),
        (
            -2,
            "preview-2",
            "widget_preview_sample_english",
            "widget_preview_sample_english_room",
            3,
            "#FF3D8BCD",
        ),
    ]
    .into_iter()
    .map(
        |(id, group, name, room, node, color)| sleepy_core::model::Course {
            id,
            group_id: group.to_owned(),
            table_id: -1,
            course_name: resolve_string_locale(name, locale),
            room: resolve_string_locale(room, locale),
            day: today.weekday().number_from_monday() as i32,
            start_node: node,
            step: 2,
            start_week: 1,
            end_week: 16,
            color: color.to_owned(),
            ..Default::default()
        },
    )
    .collect();
    WidgetData::new(
        today,
        courses,
        sleepy_core::time_table::DEFAULT_TIME_JSON.to_owned(),
        true,
    )
}

/// 单个已创建实例: 稳定 widget_id + 创建请求(尺寸/设置/绑定)。
#[derive(Debug, Clone)]
pub struct FloatWidgetInstance {
    pub widget_id: i32,
    pub request: CreateRequest,
}

/// 位置跟踪状态: 最近一次看到的位置、它开始静止的时刻、是否还没保存。
#[derive(Debug, Clone, Copy)]
struct TrackedPosition {
    pos: egui::Pos2,
    since: f64,
    dirty: bool,
}

/// 位置跟踪结果: 无变化 / 刚移动过, 等它静止 / 已静止, 该保存了。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PositionState {
    Idle,
    Moving,
    Settled,
}

/// 位置静止多久(秒)才保存, 避免拖动途中每帧写偏好。
pub const POSITION_SETTLE_SECONDS: f64 = 0.3;

/// 宿主实例集: 画廊「创建」→ 注册; 管理页/关闭 → 移除。
#[derive(Debug, Default)]
pub struct FloatWidgetRuntime {
    instances: Vec<FloatWidgetInstance>,
    next_id: i32,
    placed: std::collections::HashMap<i32, WindowGeometry>,
    tracked: std::collections::HashMap<i32, TrackedPosition>,
}

impl FloatWidgetRuntime {
    pub fn new() -> Self {
        Self {
            instances: Vec::new(),
            next_id: 1,
            placed: Default::default(),
            tracked: Default::default(),
        }
    }

    /// onCreate 注册: 分配实例 id(Android appWidgetId 单调分配对位)。
    pub fn register(&mut self, request: CreateRequest) -> i32 {
        let widget_id = self.next_id;
        self.next_id += 1;
        self.instances
            .push(FloatWidgetInstance { widget_id, request });
        widget_id
    }

    /// 启动时按保存的编号放回实例; 编号不合法或已存在则忽略。之后新建的编号接在最大编号后面。
    pub fn restore(&mut self, widget_id: i32, request: CreateRequest) {
        if widget_id < 1 || self.instances.iter().any(|i| i.widget_id == widget_id) {
            return;
        }
        self.instances
            .push(FloatWidgetInstance { widget_id, request });
        self.next_id = self.next_id.max(widget_id.saturating_add(1));
    }

    pub fn instances(&self) -> &[FloatWidgetInstance] {
        &self.instances
    }

    pub fn remove(&mut self, widget_id: i32) -> bool {
        let before = self.instances.len();
        self.instances.retain(|i| i.widget_id != widget_id);
        self.placed.remove(&widget_id);
        self.tracked.remove(&widget_id);
        before != self.instances.len()
    }

    /// 实例首帧的窗口几何, 之后固定不变。egui 每帧把视口参数与上一帧比较, 变了就发移动命令;
    /// 若把拖动中保存的位置逐帧回填, 窗口会被拉回旧位置。
    pub fn initial_geometry(
        &mut self,
        widget_id: i32,
        restore: impl FnOnce() -> WindowGeometry,
    ) -> WindowGeometry {
        *self.placed.entry(widget_id).or_insert_with(restore)
    }

    /// 逐帧报告窗口当前位置。首次只登记; 移动后静止满 POSITION_SETTLE_SECONDS 返回一次 Settled。
    pub fn track_position(&mut self, widget_id: i32, pos: egui::Pos2, now: f64) -> PositionState {
        let Some(tracked) = self.tracked.get_mut(&widget_id) else {
            self.tracked.insert(
                widget_id,
                TrackedPosition {
                    pos,
                    since: now,
                    dirty: false,
                },
            );
            return PositionState::Idle;
        };
        if tracked.pos.distance(pos) > 0.5 {
            *tracked = TrackedPosition {
                pos,
                since: now,
                dirty: true,
            };
            return PositionState::Moving;
        }
        if !tracked.dirty {
            return PositionState::Idle;
        }
        if now - tracked.since < POSITION_SETTLE_SECONDS {
            return PositionState::Moving;
        }
        tracked.dirty = false;
        PositionState::Settled
    }
}

/// 无边框小窗的拖动区: 整窗底层, 须在绘制内容之前调用, 让内容里的按钮先拿到点击。
/// 锁定位置或点击穿透时不响应(settings::drag_enabled)。
pub fn float_drag_area(
    ui: &mut egui::Ui,
    widget_id: i32,
    settings: &crate::screens::widgets::settings::DesktopWidgetSettings,
) {
    if !crate::screens::widgets::settings::drag_enabled(settings) {
        return;
    }
    let response = ui.interact(
        ui.max_rect(),
        egui::Id::unique(("float-widget-drag", widget_id)),
        egui::Sense::drag(),
    );
    if response.drag_started_by(egui::PointerButton::Primary) {
        ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
    }
}

/// 视口构建: 逐条消费 float_shell 命令(唯一真源), 不另写窗口参数。
pub fn viewport_builder(
    request: &CreateRequest,
    density: f32,
    geometry: WindowGeometry,
) -> ViewportBuilder {
    let mut builder = ViewportBuilder::default()
        .with_decorations(!request.borderless)
        .with_inner_size(egui::vec2(
            request.width_dp * density,
            request.height_dp * density,
        ))
        .with_window_level(if request.settings.always_on_top {
            egui::WindowLevel::AlwaysOnTop
        } else {
            egui::WindowLevel::Normal
        })
        .with_mouse_passthrough(request.settings.click_through);
    if let (Some(x), Some(y)) = (geometry.x, geometry.y) {
        builder = builder.with_position(egui::pos2(x, y));
    }
    builder
}

/// 创建帧的初始命令(与 float_shell 单点逐条同源; 视口首帧回放)。
pub fn initial_commands(
    request: &CreateRequest,
    density: f32,
    geometry: WindowGeometry,
) -> Vec<ViewportCommand> {
    crate::host::float_shell::create_widget_viewport_commands(request, density, geometry)
}

/// receiver 类名 → WidgetFamily(forms.rs 15 变体注册表逐字对位)。
pub fn family_for_receiver(receiver: &str) -> Option<WidgetFamily> {
    Some(match receiver {
        "TodayWidgetReceiver" => WidgetFamily::Today,
        "TodaySmallWidgetReceiver" => WidgetFamily::TodaySmall,
        "TodayWideWidgetReceiver" => WidgetFamily::TodayWide,
        "TwoDayWidgetReceiver" => WidgetFamily::TwoDay,
        "TwoDaySmallWidgetReceiver" => WidgetFamily::TwoDaySmall,
        "TwoDayWideWidgetReceiver" => WidgetFamily::TwoDayWide,
        "WeekListWidgetReceiver" => WidgetFamily::WeekList,
        "WeekListSmallWidgetReceiver" => WidgetFamily::WeekListSmall,
        "WeekListWideWidgetReceiver" => WidgetFamily::WeekListWide,
        "WeekViewWidgetReceiver" => WidgetFamily::WeekView,
        "WeekViewSmallWidgetReceiver" => WidgetFamily::WeekViewSmall,
        "WeekGridWidgetProvider" => WidgetFamily::WeekGrid,
        "WeekGridSmallWidgetProvider" => WidgetFamily::WeekGridSmall,
        "WeekGridVerticalWidgetProvider" => WidgetFamily::WeekGridVertical,
        "WeekGridHorizontalWidgetProvider" => WidgetFamily::WeekGridHorizontal,
        _ => return None,
    })
}

/// 固定策略的绘制入口, 供预览与截图使用; 真实小窗走 paint_widget_form_with_policy。
#[allow(clippy::too_many_arguments)]
pub fn paint_widget_form(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    prefs: &dyn sleepy_core::prefs::store::PrefsStore,
    family: WidgetFamily,
    today_data: &WidgetData,
    two_day: &TwoDayData,
    week: &WeekData,
    today: chrono::NaiveDate,
    now_min: Option<i32>,
    w: f32,
    h: f32,
    color_of: impl Fn(&sleepy_core::model::Course) -> u32,
) {
    paint_widget_form_with_policy(
        ui,
        scheme,
        prefs,
        family,
        today_data,
        two_day,
        week,
        today,
        now_min,
        w,
        h,
        crate::widgets::forms::WidgetScrollPolicy::Fixed,
        color_of,
    );
}

/// 五形态绘制分发(widgets_paint 生产消费单点): 按 family 选绘制入口。
/// 数据由宿主按实例装配后传入, 本层不读存储。偏好也由调用方传入, 宿主传应用真实偏好: custom: 主题键
/// 要从偏好里的 CustomThemeStore 取主题, 取不到才退回默认预设(安卓 WidgetContent.kt:101-136), 本层若
/// 另起内存空偏好, 自定义主题就一律退回默认预设。测试传内存空偏好。
/// policy 由宿主按实例滚动开关决议后传入; 周网格族恒静止。
#[allow(clippy::too_many_arguments)]
pub fn paint_widget_form_with_policy(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    prefs: &dyn sleepy_core::prefs::store::PrefsStore,
    family: WidgetFamily,
    today_data: &WidgetData,
    two_day: &TwoDayData,
    week: &WeekData,
    today: chrono::NaiveDate,
    now_min: Option<i32>,
    w: f32,
    h: f32,
    policy: crate::widgets::forms::WidgetScrollPolicy,
    color_of: impl Fn(&sleepy_core::model::Course) -> u32,
) {
    use crate::render::widgets_paint::*;
    use sleepy_core::prefs::keys::{
        KEY_HOLIDAY_STYLE, KEY_PERIOD_HEADER_HIDE_TIME, KEY_SHOW_DATE, KEY_WIDGET_USE_ALIAS,
    };
    // 安卓各小组件绘制时现读 AppPrefs(WeekGridWidgetProvider.kt:240/:675/:762)。
    let use_alias = prefs.get_bool(KEY_WIDGET_USE_ALIAS, false);
    let hide_time = prefs.get_bool(KEY_PERIOD_HEADER_HIDE_TIME, false);
    let holiday_style = prefs.get_string(KEY_HOLIDAY_STYLE, "grey");
    // 今日表头右侧日期(WidgetBitmapRenderers.kt:403)。
    let show_date = prefs.get_bool(KEY_SHOW_DATE, true);
    let painter = ui.painter().clone();
    let measure = move |text: &str| -> f32 {
        painter
            .layout_no_wrap(
                text.to_string(),
                egui::FontId::new(11.0, egui::FontFamily::Proportional),
                egui::Color32::WHITE,
            )
            .size()
            .x
    };
    match family {
        WidgetFamily::WeekGridSmall => {
            let mut data = crate::widgets::geometry::week_grid_minimum_today_data(week, today);
            data.appearance = week.appearance.clone();
            show_today_widget(
                ui,
                scheme,
                prefs,
                &data,
                WidgetFamily::TodaySmall,
                h,
                now_min,
                show_date,
                false,
                true,
                policy,
                use_alias,
                &measure,
                &color_of,
            );
        }
        WidgetFamily::Today | WidgetFamily::TodaySmall | WidgetFamily::TodayWide => {
            show_today_widget(
                ui, scheme, prefs, today_data, family, h, now_min, show_date, false, true, policy,
                use_alias, &measure, &color_of,
            );
        }
        WidgetFamily::TwoDay | WidgetFamily::TwoDaySmall | WidgetFamily::TwoDayWide => {
            show_two_day_widget(
                ui,
                scheme,
                prefs,
                two_day,
                family,
                h,
                now_min,
                today,
                crate::widgets::fixed_window::FOOTER_H_DP,
                policy,
                use_alias,
                &measure,
                &color_of,
            );
        }
        WidgetFamily::WeekList | WidgetFamily::WeekListSmall | WidgetFamily::WeekListWide => {
            show_week_list_widget(
                ui, scheme, prefs, week, family, h, 0.0, policy, use_alias, today, &measure,
                &color_of,
            );
        }
        WidgetFamily::WeekView | WidgetFamily::WeekViewSmall => {
            show_week_view_widget(ui, scheme, prefs, week, family, today, h, policy, use_alias);
        }
        WidgetFamily::WeekGrid
        | WidgetFamily::WeekGridVertical
        | WidgetFamily::WeekGridHorizontal => {
            // 网格族恒静止; 与金像目标同款紧凑网格单点(宽档 wide 渲染器
            // 的 WideShellEnv 主题参数装配归后续外观批, 记档不发明)。
            let _ = w;
            let max_node = week_grid_max_node(week);
            let break_rows = week_grid_break_rows(prefs, week, max_node);
            let break_count = break_rows
                .iter()
                .filter(|row| (0..max_node - 1).contains(*row))
                .count() as i32;
            show_week_grid_compact_widget(
                ui,
                week,
                today,
                w,
                h,
                1.0,
                1.0,
                max_node,
                hide_time,
                use_alias,
                false,
                &holiday_style,
                &break_rows,
                break_count,
                scheme,
                prefs,
                color_of,
            );
        }
    }
}

/// WidgetAppearancePreview.kt:70-73：小号周网格用160×160今日卡片。
/// 其余外观预览保留既有尺寸，宽网格仍由专用分区承载。
pub fn edit_preview_logical_size(family: WidgetFamily) -> (f32, f32) {
    if family == WidgetFamily::WeekGridSmall {
        (160.0, 160.0)
    } else {
        (280.0, 120.0)
    }
}
