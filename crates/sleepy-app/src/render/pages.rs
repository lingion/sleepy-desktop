//! render-1 义务8: 壳层页面绘制面(今日页/课表页/管理 tab)与子页覆盖内容。
//! 只消费已锁模型与基线文案真源(strings.xml zh, 行号注明), 不做决策重写:
//! - 今日页 = screens/today/model 视图模型 + TodayCourseCard 字段序;
//! - 课表页 = screens/schedule/grid 已锁几何(槽位/餐带/行列宽/行高链);
//! - 管理 tab = 基线 ManagementPage.kt 结构与 strings.xml 文案;
//! 主题色一律取 WakeUpColorScheme 角色, 课程底色由宿主注入 color_of
//! (course_color 取色层归 theme 批), 本层不复制取色算法。

use chrono::NaiveDateTime;
use egui::{Align2, Color32, FontId, Rect, Sense, Ui, Vec2};
use crate::render::strings::resolve_string;
use sleepy_core::model::{Course, TimeTable};
use sleepy_core::time_table::{course_time_string, time_slots_for};

use crate::screens::schedule::grid::{
    col_gap_scaled_dp, column_width_dp, day_head_corner_dp, day_head_height_dp,
    detect_meal_breaks, fit_row_height_dp, grid_padding_dp, meal_gap_extra_dp,
    min_time_width_dp, row_gap_scaled_dp, select_visible_slots, GridGeometry,
};
use crate::screens::today::model::{
    course_card, empty_state, ongoing_course_ids, section_action, section_title,
    semester_status_label, today_header, EmptyState, TodayViewModel, DAY_NAMES,
};

// ---- 管理 tab 文案(strings.xml zh, 行号按基线 values-zh-rCN/strings.xml) ----
/// :37 manage_title。
pub const MANAGE_TITLE: &str = "课表管理";
/// :57 manage_current_table。
pub const MANAGE_CURRENT_TABLE: &str = "当前课表";
/// :1122 manage_no_table。
pub const MANAGE_NO_TABLE: &str = "暂无课表";
/// :1123 manage_no_table_hint。
pub const MANAGE_NO_TABLE_HINT: &str = "点击下方“添加课表”导入或创建课表";
/// :71 manage_view_all_tables。
pub const MANAGE_VIEW_ALL: &str = "查看全部";
/// :70 table_info 格式。
pub const TABLE_INFO_FORMAT: &str = "开始日期: {}  |  第{}周  |  {}个上课安排";
/// :1118/:1119 添加课表。
pub const MANAGE_ADD_TABLE: &str = "添加课表";
pub const MANAGE_ADD_TABLE_SUB: &str = "导入课表或创建空白课表";
/// :68/:69 添加课程。
pub const MANAGE_MANUAL_ADD: &str = "添加课程";
pub const MANAGE_MANUAL_ADD_SUB: &str = "从课表导入或手动添加课程";
/// :1120/:1121 作息表管理。
pub const MANAGE_PERIOD_TABLES: &str = "作息表管理";
pub const MANAGE_PERIOD_TABLES_SUB: &str = "添加、修改或删除作息表";
/// :66/:67 备份与导出。
pub const MANAGE_EXPORT: &str = "备份与导出";
pub const MANAGE_EXPORT_SUB: &str = "导出课表/作息表";
/// :563 today_no_course。
pub const TODAY_NO_COURSE: &str = "今日无课程";
/// :857 today_semester_out_hint。
pub const TODAY_SEMESTER_OUT_HINT: &str = "学期范围外，课程仅供参考";

/// 管理 tab 帧动作(子页路由归宿主)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ManageTabAction {
    AddTable,
    ManualAdd,
    PeriodTables,
    Export,
    AllTables,
    EditCurrentTable,
}

/// 当前课表卡文案(基线 ManagementPage.kt:98-127):
/// 有表 → 表名 + table_info; 无表 → manage_no_table + hint。
pub fn manage_table_summary(
    table: Option<&TimeTable>,
    current_week: i32,
    course_count: usize,
) -> (String, String) {
    match table {
        Some(table) => (
            table.name.clone(),
            TABLE_INFO_FORMAT
                .replacen("{}", &table.start_date, 1)
                .replacen("{}", &current_week.to_string(), 1)
                .replacen("{}", &course_count.to_string(), 1),
        ),
        None => (MANAGE_NO_TABLE.to_string(), MANAGE_NO_TABLE_HINT.to_string()),
    }
}

/// 今日空态文案(EmptyToday, TodayScreen.kt:505-535 + strings.xml)。
pub fn today_empty_message(state: EmptyState) -> (&'static str, Option<&'static str>) {
    match state {
        EmptyState::NoCourseToday => (TODAY_NO_COURSE, None),
        EmptyState::SemesterNotStarted => {
            (semester_status_label(crate::desktop::reminder::SemesterStatus::BeforeStart),
             Some(TODAY_SEMESTER_OUT_HINT))
        }
        EmptyState::SemesterEnded => {
            (semester_status_label(crate::desktop::reminder::SemesterStatus::AfterEnd),
             Some(TODAY_SEMESTER_OUT_HINT))
        }
    }
}

fn label(ui: &mut Ui, text: &str, size: f32, color: Color32) {
    ui.label(egui::RichText::new(text).size(size).color(color));
}

/// 字阶 token 文本(修复轮 P2-3): 尺寸/行高走 TypeToken 单点,
/// bold=true 切 NotoSansSC-Bold(基线 fontWeight Bold), 其余走 token 字重族。
fn token_label(
    ui: &mut Ui,
    text: &str,
    token: crate::theme::type_scale::TypeToken,
    color: Color32,
    bold: bool,
) {
    let mut format = crate::theme::type_scale::text_format(token);
    format.color = color;
    if bold {
        format.font_id.family = crate::theme::fonts::bold_family();
    }
    ui.add(egui::Label::new(egui::text::LayoutJob::single_section(
        text.to_owned(),
        format,
    )));
}

fn day_name(dow: i32) -> String {
    if dow >= 1 && (dow as usize) <= DAY_NAMES.len() {
        DAY_NAMES[(dow - 1) as usize].to_string()
    } else {
        String::new()
    }
}

// ==================== 今日页 ====================

/// 今日页帧动作(详情弹层/归位跳转归宿主)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TodayPageAction {
    BackToToday,
    JumpToNearestBusyDay,
    OpenCourse(i64),
}

/// D7 容器模式(修复批 B2 单元 11): 基线单栏 tab = TodayScreen(:115-122)
/// 四边 16 + 底部导航余量 + 条间距 16; 双栏右半 = CompactTodayPane(:271-276)
/// 水平 16 垂直 12 + 条间距 12。nav_extra: 基线 LazyColumn 满屏滚动尾部
/// 留 Dock 高; 桌面单栏布局层已按 dock_bottom_inset 预留内容区高度
/// (paint_single reserved), 等效折算注入 0, 余量语义不双重扣。
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TodayContainer {
    FullPage { nav_extra: f32 },
    Compact,
}

impl TodayContainer {
    /// (水平, 垂直, 底部加额, 条间距) 四元组 — 契约锁两布局边距。
    pub fn layout_metrics(&self) -> (f32, f32, f32, f32) {
        match self {
            Self::FullPage { nav_extra } => (16.0, 16.0, *nav_extra, 16.0),
            Self::Compact => (16.0, 12.0, 0.0, 12.0),
        }
    }
}

/// 今日页整页绘制(header → 空态/分段头 → 卡片), 容器参数按布局注入(D7)。
/// N1: dark 随主题(基线 TodayScreen.kt:576 isPaletteDark(palette) 探针),
/// 与 paint_course_card 的 dark 分支同构。
pub fn show_today_page(
    ui: &mut Ui,
    scheme: &crate::theme::palette::WakeUpColorScheme,
    model: &TodayViewModel,
    now: NaiveDateTime,
    dark: bool,
    container: TodayContainer,
    color_of: impl Fn(&Course) -> u32,
) -> Option<TodayPageAction> {
    let header = today_header(model);
    let ongoing = ongoing_course_ids(model, now);
    // isPaletteDark 读 CoursePalette.primary 亮度, 浅/暗色板单点在 theme::palette。
    let palette_dark = crate::theme::course_color::is_palette_dark(if dark {
        crate::theme::palette::dark_course_palette_primary()
    } else {
        crate::theme::palette::light_course_palette_primary()
    });
    let mut action = None;
    let (h_pad, v_pad, bottom_extra, gap) = container.layout_metrics();
    egui::ScrollArea::vertical().show(ui, |ui| {
        egui::Frame::new()
            .inner_margin(egui::Margin {
                left: h_pad as i8,
                right: h_pad as i8,
                top: v_pad as i8,
                bottom: (v_pad + bottom_extra).round() as i8,
            })
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = gap;
                    // 修复轮 P2-3: TodayHeader 逐字对基线 TodayScreen.kt:394-455:
                    // 顶行"今天/最近有课日横幅" labelMedium 12, nearest 时 primary;
                    // 日期行 date_long_format headlineMedium 28 onSurface +
                    // 星期 titleMedium 16 onSurfaceVariant 同行基线对齐(:443-455)。
                    let nearest = model.showing_nearest_busy_day;
                    token_label(
                        ui,
                        &header.title,
                        crate::theme::type_scale::TypeToken::LabelMedium,
                        if nearest { scheme.primary } else { scheme.on_surface_variant },
                        false,
                    );
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        token_label(
                            ui,
                            &header.date_text,
                            crate::theme::type_scale::TypeToken::HeadlineMedium,
                            scheme.on_surface,
                            false,
                        );
                        if !header.day_name.is_empty() {
                            token_label(
                                ui,
                                &header.day_name,
                                crate::theme::type_scale::TypeToken::TitleMedium,
                                scheme.on_surface_variant,
                                false,
                            );
                        }
                    });
                    ui.horizontal(|ui| {
                        chip(ui, scheme, &header.week_chip);
                        chip(ui, scheme, &header.count_chip);
                        if header.show_back_to_today
                            && ui
                                .add(egui::Button::new(crate::screens::today::model::BACK_TO_TODAY).frame(false))
                                .clicked()
                        {
                            action = Some(TodayPageAction::BackToToday);
                        }
                        if header.show_jump_to_nearest
                            && ui
                                .add(egui::Button::new(
                                    crate::screens::today::model::NEAREST_BUSY_DAY,
                                ).frame(false))
                                .clicked()
                        {
                            action = Some(TodayPageAction::JumpToNearestBusyDay);
                        }
                    });
                    if model.courses.is_empty() {
                        let (title, hint) = today_empty_message(empty_state(model));
                        ui.vertical_centered(|ui| {
                            label(ui, title, 16.0, scheme.on_surface_variant);
                            if let Some(hint) = hint {
                                label(ui, hint, 12.0, scheme.on_surface_variant);
                            }
                        });
                        return;
                    }
                    // SectionHead(:150-152)。
                    ui.horizontal(|ui| {
                        label(ui, section_title(model), 16.0, scheme.on_surface);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            label(ui, &section_action(model.courses.len()), 12.0, scheme.on_surface_variant);
                        });
                    });
                    for row in &model.rows {
                        if row.lane_count <= 1 {
                            for course in &row.courses {
                                if let Some(clicked) = today_card(ui, scheme, course, model, &ongoing, palette_dark, &color_of) {
                                    action = Some(TodayPageAction::OpenCourse(clicked));
                                }
                            }
                        } else {
                            ui.horizontal(|ui| {
                                let lane_width =
                                    (ui.available_width() - 6.0 * (row.lane_count as f32 - 1.0))
                                        / row.lane_count as f32;
                                for lane in 0..row.lane_count {
                                    if lane > 0 {
                                        let (rect, _) = ui.allocate_exact_size(
                                            Vec2::new(0.5, ui.available_height().max(1.0)),
                                            Sense::hover(),
                                        );
                                        ui.painter().rect_filled(
                                            rect,
                                            0.0,
                                            crate::render::theme::with_alpha(
                                                scheme.on_surface,
                                                crate::theme::mode::alpha::HAIRLINE,
                                            ),
                                        );
                                    }
                                    let courses: Vec<&Course> = row
                                        .courses
                                        .iter()
                                        .filter(|c| row.lane_of.get(&c.id) == Some(&(lane as i32)))
                                        .collect();
                                    ui.allocate_ui_with_layout(
                                        Vec2::new(lane_width, 0.0),
                                        egui::Layout::top_down(egui::Align::Min),
                                        |ui| {
                                            for course in courses {
                                                if let Some(clicked) = today_card(
                                                    ui, scheme, course, model, &ongoing, palette_dark, &color_of,
                                                ) {
                                                    action = Some(TodayPageAction::OpenCourse(clicked));
                                                }
                                            }
                                        },
                                    );
                                }
                            });
                        }
                    }
                });
            });
    });
    action
}

fn chip(ui: &mut Ui, scheme: &crate::theme::palette::WakeUpColorScheme, text: &str) {
    egui::Frame::new()
        .fill(scheme.secondary_container)
        .corner_radius(8.0)
        .inner_margin(egui::Margin::symmetric(8, 2))
        .show(ui, |ui| label(ui, text, 11.0, scheme.on_secondary_container));
}

/// TodayCourseCard(:577-635): 左时间槽 76dp + 右课程名/教师教室; 进行中加主色描边。
fn today_card(
    ui: &mut Ui,
    scheme: &crate::theme::palette::WakeUpColorScheme,
    course: &Course,
    model: &TodayViewModel,
    ongoing: &[i64],
    palette_dark: bool,
    color_of: &impl Fn(&Course) -> u32,
) -> Option<i64> {
    // 修复轮 P2-3: TodayCourseCard 逐字对基线 TodayScreen.kt:570-640:
    // bg 全不透明 background(bg)(无小组件 alpha); fg = textColorOn(bg);
    // shape = shapes.large; pad 12; 时间槽 76dp;
    // 节次 titleMedium Bold fg; 时间 labelSmall fg@highContent 单行不换行;
    // 课名 titleMedium SemiBold fg maxLines2; meta bodySmall fg@highContent。
    use crate::render::theme::with_alpha;
    use crate::theme::mode::alpha;
    use crate::theme::type_scale::TypeToken;

    let card = course_card(course, model.time_json.as_deref());
    let argb = color_of(course);
    let fill = Color32::from_rgb(
        ((argb >> 16) & 0xFF) as u8,
        ((argb >> 8) & 0xFF) as u8,
        (argb & 0xFF) as u8,
    );
    // N1: palette_dark 由 show_today_page 按主题分支传入(基线 TodayScreen.kt:576
    // isPaletteDark(palette) 随主题), 禁恒 light 探针 — 暗色+浅自定义课色切 BLACK。
    let fg = crate::theme::course_color::text_color_on_color(fill, palette_dark, scheme.on_surface);
    let fg_sub = with_alpha(fg, alpha::HIGH_CONTENT);
    let corner = crate::theme::shape::corner_radius(crate::theme::shape::ShapeToken::Large);
    let response = egui::Frame::new()
        .fill(fill)
        .corner_radius(corner)
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                ui.allocate_ui_with_layout(
                    Vec2::new(76.0, 0.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        token_label(ui, &card.node_text, TypeToken::TitleMedium, fg, true);
                        if let Some(time) = &card.time_text {
                            let mut format = crate::theme::type_scale::text_format(TypeToken::LabelSmall);
                            format.color = fg_sub;
                            let mut job = egui::text::LayoutJob::single_section(time.clone(), format);
                            job.wrap.max_width = f32::INFINITY; // maxLines1 softWrap=false
                            ui.add(egui::Label::new(job));
                        }
                    },
                );
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    let mut format = crate::theme::type_scale::text_format(TypeToken::TitleMedium);
                    format.color = fg;
                    format.font_id.family = crate::theme::fonts::medium_family();
                    // 义务 18: maxLines2 真两行换行 + 省略号收尾(基线 :615-619
                    // Compose Text softWrap=true + Ellipsis)。egui 对位 =
                    // wrap.max_width 有限 + max_rows=2 + overflow_character;
                    // 禁 truncate()(单行截断)。断行字形级差异归 CI 金像标定。
                    let mut job = egui::text::LayoutJob::single_section(card.name.clone(), format);
                    job.wrap.max_width = ui.available_width();
                    job.wrap.max_rows = 2;
                    job.wrap.overflow_character = Some('…');
                    ui.add(egui::Label::new(job).wrap());
                    if let Some(meta) = &card.meta_text {
                        token_label(ui, meta, TypeToken::BodySmall, fg_sub, false);
                    }
                });
            });
        })
        .response;
    let rect = response.rect;
    if ongoing.contains(&course.id) {
        ui.painter().rect_stroke(
            rect,
            corner,
            egui::Stroke::new(2.0, scheme.primary),
            egui::StrokeKind::Inside,
        );
    }
    ui.interact(rect, ui.scope_id().with(("today_card", course.id)), Sense::click())
        .clicked()
        .then_some(course.id)
}

// ==================== 课表页(双栏左半/单栏课表 tab) ====================

/// 课表页绘制参数(dp 域; 缩放档归宿主注入, 本层只折算)。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SchedulePageEnv {
    pub scale: f32,
    pub density: f32,
    pub font_scale: f32,
    pub corner_ratio: f32,
    pub long_break_spacing: bool,
    pub use_alias: bool,
    /// G8: 行高会话缩放(ScheduleScreen.kt:163 rowHeightScale), 1.0 = 无捏合改动。
    pub row_height_scale: f32,
}

impl Default for SchedulePageEnv {
    fn default() -> Self {
        Self {
            scale: 1.0,
            density: 1.0,
            font_scale: 1.0,
            corner_ratio: 1.0,
            long_break_spacing: true,
            use_alias: true,
            row_height_scale: 1.0,
        }
    }
}

/// 课卡样式决议(基线 CourseCard 入参, AppPrefs 决议归宿主注入):
/// sub_info = "room"/"teacher"/其余空; holiday_style = "strikethrough" 灰日画线。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduleCardStyle {
    pub sub_info: String,
    pub holiday_style: String,
}

impl Default for ScheduleCardStyle {
    fn default() -> Self {
        Self { sub_info: String::new(), holiday_style: String::new() }
    }
}

/// host-runtime 义务 13 接缝: 课表网格手势快照(宿主长按/拖拽/贴边判定
/// 的几何注入)。坐标域 = 网格本地逻辑点(=dp 对位), origin 为网格体
/// 左上角在窗口逻辑坐标的位置(宿主换算指针/落形平移用)。
/// cards 为逐卡命中矩形(本地域), is_grey 透传 lift 参数。
#[derive(Debug, Clone)]
pub struct ScheduleGridSnapshot {
    pub origin: egui::Pos2,
    /// P2-3: 网格体首行顶(相对 origin)= pad+head_h+gap_h, 由绘制帧真实
    /// env(grid_scale + pixels_per_point 取整)算出; 命中/语义/胶囊一律
    /// 消费本字段, 禁第二份 env(1.0,1.0) 重算(HiDPI pad 取整差即错位)。
    pub body_y0: f32,
    pub time_w: f32,
    pub gap_w: f32,
    pub col_w: f32,
    pub max_width: f32,
    pub sorted_days: Vec<i32>,
    pub visible_nodes: Vec<i32>,
    pub row_index_of: std::collections::HashMap<i32, usize>,
    pub geometry: GridGeometry,
    pub row_h: f32,
    /// G8: 未乘会话缩放的行高基座(捏合缩放的 baseRowHeight 对位, :424-439)。
    pub base_row_h: f32,
    pub meal_gap_extra: f32,
    pub gap_h: f32,
    /// host-runtime 义务 11 接缝微调: 基线灰显逐日(ScheduleScreen
    /// greyDays → isGrey = course.day in greyDays), 单 bool 无法表达;
    /// 快照携带灰日集合供浮起 lift 逐卡判灰。
    pub grey_days: Vec<i32>,
    pub cards: Vec<(Course, Rect)>,
}

/// 周网格页(基线 CourseTableView 几何消费): 表头日名 + 时间列 + 课程卡。
/// visible_days 为空时不画任何天列(无课表态)。
/// 返回手势快照(义务 13 接缝微调, 空态早退返回 None, 原调用方忽略返回值不受影响)。
#[allow(clippy::too_many_arguments)]
pub fn show_schedule_page(
    ui: &mut Ui,
    scheme: &crate::theme::palette::WakeUpColorScheme,
    courses: &[Course],
    time_json: Option<&str>,
    visible_days: &[i32],
    env: &SchedulePageEnv,
    card_style: &ScheduleCardStyle,
    grey_days: &[i32],
    dark: bool,
    color_of: impl Fn(&Course) -> u32,
) -> Option<ScheduleGridSnapshot> {
    if visible_days.is_empty() {
        return None;
    }
    let grey_set: std::collections::HashSet<i32> = grey_days.iter().copied().collect();
    let Some(json) = time_json else { return None };
    let all_slots = time_slots_for(json);
    if all_slots.is_empty() {
        return None;
    }
    let day_set: std::collections::HashSet<i32> = visible_days.iter().copied().collect();
    let visible = select_visible_slots(
        courses,
        &all_slots,
        &day_set,
        Some(json),
        true,
        crate::screens::schedule::grid::evening_start(),
    );
    if visible.slots.is_empty() {
        return None;
    }
    // isPaletteDark 读 CoursePalette.primary 亮度(基线 :226-230 注释:
    // 勿用 scheme.primary), 浅/暗色板单点在 theme::palette。
    let palette_dark = crate::theme::course_color::is_palette_dark(if dark {
        crate::theme::palette::dark_course_palette_primary()
    } else {
        crate::theme::palette::light_course_palette_primary()
    });
    let pad = grid_padding_dp(env.scale, env.density);
    let gap_h = row_gap_scaled_dp(env.scale);
    let gap_w = col_gap_scaled_dp(env.scale);
    let time_w = min_time_width_dp(env.scale);
    let head_h = day_head_height_dp(env.scale, false);
    let band = meal_gap_extra_dp(env.long_break_spacing, env.scale, env.font_scale);
    let meal_breaks = detect_meal_breaks(json, courses);
    let break_rows: std::collections::HashSet<usize> =
        meal_breaks.iter().map(|b| b.after_row_index).collect();
    let weights = vec![1.0_f32; visible.slots.len()];
    let geometry = GridGeometry::new(&weights, &break_rows);
    let width = ui.available_width() - 2.0 * pad;
    let height = ui.available_height() - 2.0 * pad;
    let day_w = column_width_dp(width, time_w, gap_w, visible_days.len());
    let band_total = band * break_rows.len() as f32;
    let avail = crate::screens::schedule::grid::available_grid_height_dp(
        height,
        head_h + gap_h,
        gap_h,
        0.0,
        band_total,
    );
    // G8: 基线 CourseTableView.kt:424-439 rowHeightDp = manualRowHeightDp(base, rowHeightScale,
    // 36×safeScale, 96×safeScale); base 仍取 fit(桌面现行基座), 会话缩放由宿主注入。
    let base_row_h = fit_row_height_dp(avail, Some(&weights), visible.slots.len(), env.scale);
    let row_h = crate::screens::schedule::row_scale::scaled_row_height_dp(
        base_row_h,
        env.row_height_scale,
        env.scale,
    );
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), height), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, 0.0, scheme.surface);
    let body_left = rect.left() + pad;
    let body_top = rect.top() + pad;

    // 日头(CourseTableView.kt:1835-1838)。
    let head_corner = day_head_corner_dp(env.scale, env.corner_ratio);
    for (index, dow) in visible_days.iter().enumerate() {
        let x = body_left + time_w + gap_w * (index as f32 + 1.0) + day_w * index as f32;
        let head_rect = Rect::from_min_size(
            egui::pos2(x, body_top),
            Vec2::new(day_w, head_h),
        );
        painter.rect_filled(head_rect, head_corner, scheme.surface_container);
        painter.text(
            head_rect.center(),
            Align2::CENTER_CENTER,
            day_name(*dow),
            FontId::proportional(12.0 * env.scale),
            scheme.on_surface_variant,
        );
    }

    // 时间列 + 分隔线 + 课程卡。
    let cols_left = body_left + time_w + gap_w;
    let body_y0 = body_top + head_h + gap_h;
    let mut row_y = body_y0;
    for (row_index, slot) in visible.slots.iter().enumerate() {
        let y_next = row_y + row_h * weights[row_index]
            + geometry.gap_after_row(row_index, gap_h, band)
            - gap_h;
        painter.text(
            egui::pos2(body_left, row_y + 2.0),
            Align2::LEFT_TOP,
            &slot.display_start,
            FontId::proportional(11.0 * env.scale),
            scheme.on_surface_variant,
        );
        if break_rows.contains(&row_index) {
            let band_rect = Rect::from_min_max(
                egui::pos2(cols_left, y_next + gap_h),
                egui::pos2(cols_left + day_w * visible_days.len() as f32
                    + gap_w * (visible_days.len() as f32 - 1.0), y_next + gap_h + band),
            );
            painter.rect_filled(
                band_rect,
                0.0,
                crate::render::theme::with_alpha(scheme.surface_container_high, 0.6),
            );
        }
        row_y = y_next + gap_h;
    }

    // 义务 13 接缝: 逐卡命中矩形(本地域, 供宿主长按浮起入口)。
    let mut card_hits: Vec<(Course, Rect)> = Vec::new();
    for (index, dow) in visible_days.iter().enumerate() {
        let col_x = cols_left + (day_w + gap_w) * index as f32;
        // 修复轮 P1-1: grid_day_lanes 是单日语义(merge_overlapping 不看 day),
        // 每列必须先过滤当日课程再调, 否则跨天同节次课被并簇错成半宽
        // (基线 CourseTableView.kt:2365-2394 按列冲突簇消费)。
        let day_courses: Vec<Course> = courses
            .iter()
            .filter(|c| c.day == *dow)
            .cloned()
            .collect();
        let lanes = crate::screens::schedule::conflict::grid_day_lanes(&day_courses, Some(json));
        for lane in lanes {
            let start_idx = (lane.course.start_node - 1).max(0) as f32;
            let end_idx = start_idx + lane.course.step.max(1) as f32;
            let y0 = body_y0 + geometry.y_of_rows(start_idx, row_h, band);
            let y1 = body_y0 + geometry.y_of_rows(end_idx, row_h, band) - gap_h;
            let x0 = col_x + lane.lane_start_fraction * day_w;
            // 修复轮 P2-2: 外 padding sd(2f) + 卡高由节次几何决定(基线 :1760-1768,
            // y0+8 魔数删除)。
            let outer = 2.0 * env.scale;
            let card_rect = Rect::from_min_max(
                egui::pos2(x0 + outer, y0 + outer),
                egui::pos2(x0 + lane.lane_width_fraction * day_w - outer, y1 - outer),
            );
            paint_course_card(
                painter,
                scheme,
                card_rect,
                &lane.course,
                color_of(&lane.course),
                env,
                card_style,
                grey_set.contains(&lane.course.day),
                palette_dark,
            );
            card_hits.push((lane.course.clone(), card_rect.translate(-rect.left_top().to_vec2())));
        }
    }
    let visible_nodes: Vec<i32> = visible.slots.iter().map(|s| s.node_start).collect();
    let row_index_of: std::collections::HashMap<i32, usize> = visible_nodes
        .iter()
        .enumerate()
        .map(|(i, n)| (*n, i))
        .collect();
    Some(ScheduleGridSnapshot {
        origin: rect.left_top(),
        body_y0: pad + head_h + gap_h,
        time_w: pad + time_w,
        gap_w,
        col_w: day_w,
        max_width: pad + time_w + gap_w + (day_w + gap_w) * visible_days.len() as f32 - gap_w + pad,
        sorted_days: visible_days.to_vec(),
        visible_nodes,
        row_index_of,
        geometry: geometry.clone(),
        row_h,
        base_row_h,
        meal_gap_extra: band,
        gap_h,
        grey_days: grey_days.to_vec(),
        cards: card_hits,
    })
}

/// 课卡绘制(基线 CourseTableView.kt:1738-1822):
/// fg = textColorOn(bg) 亮度自适应, 灰日 bg/fg 均 alpha inactive;
/// 圆角消费 course_card_corner_dp 单点; 内 padding sd(4f);
/// 课名 labelSmall SemiBold 10×scale lineHeight13×scale 居中 maxLines6 Ellipsis;
/// 有副信息: 课名上半区居中 + 副信息贴底 9×scale maxLines2 fg@highContent;
/// 灰日 holidayStyle=="strikethrough" → 删除线。
#[allow(clippy::too_many_arguments)]
fn paint_course_card(
    painter: &egui::Painter,
    scheme: &crate::theme::palette::WakeUpColorScheme,
    card_rect: Rect,
    course: &Course,
    base_argb: u32,
    env: &SchedulePageEnv,
    style: &ScheduleCardStyle,
    is_grey: bool,
    palette_dark: bool,
) {
    let bg = Color32::from_rgb(
        ((base_argb >> 16) & 0xFF) as u8,
        ((base_argb >> 8) & 0xFF) as u8,
        (base_argb & 0xFF) as u8,
    );
    // 灰日卡底 alpha inactive(基线 CourseTableView background(effectiveBg),
    // effectiveBg = bg.copy(alpha=inactive)); render-1 只降了文字 alpha,
    // 卡底漏降 — 义务 11 灰日接缝对齐补齐。
    let bg = if is_grey {
        crate::render::theme::with_alpha(bg, crate::theme::mode::alpha::INACTIVE)
    } else {
        bg
    };
    let corner = crate::screens::schedule::grid::course_card_corner_dp(env.scale, env.corner_ratio);
    painter.rect_filled(card_rect, corner, bg);
    paint_course_card_contents(painter, scheme, card_rect, course, bg, env, style, is_grey, palette_dark);
}

/// 卡内文字管线(CourseOverlayCard 文字段): 浮卡(FloatingOccurrenceCard
/// 复用 CourseOverlayCard)与网格卡共用单点。底色由调用方落形后传入
/// (浮卡灰日只降底 alpha, 文字基线走 effectiveFg 同网格 — 保持一致)。
#[allow(clippy::too_many_arguments)]
pub fn paint_course_card_contents(
    painter: &egui::Painter,
    scheme: &crate::theme::palette::WakeUpColorScheme,
    card_rect: Rect,
    course: &Course,
    bg: Color32,
    env: &SchedulePageEnv,
    style: &ScheduleCardStyle,
    is_grey: bool,
    palette_dark: bool,
) {
    use crate::render::theme::with_alpha;
    use crate::theme::course_color::text_color_on_color;
    use crate::theme::mode::alpha;

    let fg = text_color_on_color(bg, palette_dark, scheme.on_surface);
    let fg = if is_grey { with_alpha(fg, alpha::INACTIVE) } else { fg };
    let strike = is_grey && style.holiday_style == "strikethrough";

    let inner = 4.0 * env.scale;
    let content = Rect::from_min_max(
        card_rect.left_top() + Vec2::splat(inner),
        card_rect.right_bottom() - Vec2::splat(inner),
    );
    if content.width() <= 0.0 || content.height() <= 0.0 {
        return;
    }
    let name = crate::widgets::text::display_name(course, env.use_alias);
    let sub_text = match style.sub_info.as_str() {
        "room" => course.room.trim().to_string(),
        "teacher" => course.teacher.trim().to_string(),
        _ => String::new(),
    };
    let name_size = 10.0 * env.scale;
    let name_line_h = 13.0 * env.scale;
    let name_font = FontId::new(name_size, crate::theme::fonts::medium_family());
    let strike_stroke = strike.then(|| egui::Stroke::new(name_size / 20.0, fg));

    // maxLines6 逐行换行 + 末行省略号(基线 maxLines=6 Ellipsis):
    // 用真实测量断行(ellipsize_by 单点做末行收尾), 不做字符数截断。
    let measure = |t: &str| {
        painter
            .layout_no_wrap(t.to_string(), name_font.clone(), fg)
            .size()
            .x
    };
    let wrap_lines = |text: &str, max_w: f32, max_lines: usize| -> Vec<String> {
        let mut lines: Vec<String> = Vec::new();
        let mut rest = text;
        while !rest.is_empty() && lines.len() < max_lines {
            let mut fit = 0usize;
            for (i, ch) in rest.char_indices() {
                if measure(&rest[..i + ch.len_utf8()]) > max_w {
                    break;
                }
                fit = i + ch.len_utf8();
            }
            if fit == 0 {
                // 一个字符都放不下: 裸省略号(基线同口径)。
                lines.push(crate::widgets::text::ellipsize_by(&measure, rest, max_w));
                return lines;
            }
            if fit >= rest.len() {
                lines.push(rest.to_string());
                return lines;
            }
            if lines.len() + 1 == max_lines {
                lines.push(crate::widgets::text::ellipsize_by(&measure, rest, max_w));
                return lines;
            }
            lines.push(rest[..fit].to_string());
            rest = &rest[fit..];
        }
        lines
    };

    let paint_lines = |lines: &[String], font: &FontId, color: Color32, line_h: f32, center: egui::Pos2| {
        let total_h = line_h * lines.len() as f32;
        let mut y = center.y - total_h / 2.0;
        for line in lines {
            let mut format = egui::TextFormat {
                font_id: font.clone(),
                color,
                ..Default::default()
            };
            format.line_height = Some(line_h);
            if let Some(stroke) = strike_stroke {
                format.strikethrough = stroke;
            }
            let mut job = egui::text::LayoutJob::single_section(line.clone(), format);
            job.wrap.max_width = f32::INFINITY;
            job.halign = egui::Align::Center;
            let galley = painter.layout_job(job);
            painter.galley(
                egui::pos2(center.x - galley.size().x / 2.0, y),
                galley,
                color,
            );
            y += line_h;
        }
    };

    if sub_text.is_empty() {
        let lines = wrap_lines(&name, content.width(), 6);
        paint_lines(&lines, &name_font, fg, name_line_h, content.center());
    } else {
        // 副信息贴卡底 maxLines2, 课名在剩余上半区居中(基线 Column SpaceBetween)。
        let sub_size = 9.0 * env.scale;
        let sub_line_h = 11.0 * env.scale;
        let sub_font = FontId::proportional(sub_size);
        let sub_color = with_alpha(fg, alpha::HIGH_CONTENT);
        let sub_measure = |t: &str| {
            painter
                .layout_no_wrap(t.to_string(), sub_font.clone(), sub_color)
                .size()
                .x
        };
        let sub_lines: Vec<String> = {
            let mut lines = Vec::new();
            let mut rest = sub_text.as_str();
            while !rest.is_empty() && lines.len() < 2 {
                let mut fit = 0usize;
                for (i, ch) in rest.char_indices() {
                    if sub_measure(&rest[..i + ch.len_utf8()]) > content.width() {
                        break;
                    }
                    fit = i + ch.len_utf8();
                }
                if fit == 0 || (fit < rest.len() && lines.len() + 1 == 2) {
                    lines.push(crate::widgets::text::ellipsize_by(&sub_measure, rest, content.width()));
                    break;
                }
                lines.push(rest[..fit].to_string());
                rest = &rest[fit..];
            }
            lines
        };
        let sub_h = sub_line_h * sub_lines.len() as f32;
        let name_area = Rect::from_min_max(
            content.left_top(),
            egui::pos2(content.right(), (content.bottom() - sub_h).max(content.top())),
        );
        let lines = wrap_lines(&name, name_area.width(), 6);
        paint_lines(&lines, &name_font, fg, name_line_h, name_area.center());
        let sub_center = egui::pos2(
            content.center().x,
            content.bottom() - sub_h / 2.0,
        );
        paint_lines(&sub_lines, &sub_font, sub_color, sub_line_h, sub_center);
    }
}

// ==================== 管理 tab ====================

/// 管理 tab 整页(ManagementPage.kt:53-180): 标题 → 当前课表卡 → 四张操作卡。
pub fn show_manage_tab(
    ui: &mut Ui,
    scheme: &crate::theme::palette::WakeUpColorScheme,
    table: Option<&TimeTable>,
    current_week: i32,
    course_count: usize,
) -> Option<ManageTabAction> {
    let mut action = None;
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 16.0;
        label(ui, MANAGE_TITLE, 24.0, scheme.on_background);
        let (title, detail) = manage_table_summary(table, current_week, course_count);
        let response = egui::Frame::new()
            .fill(scheme.surface_container)
            .corner_radius(16.0)
            .inner_margin(egui::Margin::same(16))
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 8.0;
                    label(ui, MANAGE_CURRENT_TABLE, 12.0, scheme.primary);
                    label(ui, &title, 20.0, scheme.on_surface);
                    label(ui, &detail, 11.0, scheme.on_surface_variant);
                });
            })
            .response;
        if table.is_some()
            && ui
                .interact(response.rect, ui.scope_id().with("current_table"), Sense::click())
                .clicked()
        {
            action = Some(ManageTabAction::EditCurrentTable);
        }
        let mut view_all = false;
        egui::Frame::new()
            .fill(scheme.surface_container)
            .corner_radius(16.0)
            .inner_margin(egui::Margin::symmetric(16, 8))
            .show(ui, |ui| {
                view_all = ui
                    .add(egui::Button::new(MANAGE_VIEW_ALL).frame(false))
                    .clicked();
            });
        if view_all {
            action = Some(ManageTabAction::AllTables);
        }
        for (label_text, sub, item) in [
            (MANAGE_ADD_TABLE, MANAGE_ADD_TABLE_SUB, ManageTabAction::AddTable),
            (MANAGE_MANUAL_ADD, MANAGE_MANUAL_ADD_SUB, ManageTabAction::ManualAdd),
            (MANAGE_PERIOD_TABLES, MANAGE_PERIOD_TABLES_SUB, ManageTabAction::PeriodTables),
            (MANAGE_EXPORT, MANAGE_EXPORT_SUB, ManageTabAction::Export),
        ] {
            if manage_card(ui, scheme, label_text, sub) {
                action = Some(item);
            }
        }
    });
    action
}

fn manage_card(
    ui: &mut Ui,
    scheme: &crate::theme::palette::WakeUpColorScheme,
    title: &str,
    subtitle: &str,
) -> bool {
    let response = egui::Frame::new()
        .fill(scheme.surface_container)
        .corner_radius(16.0)
        .inner_margin(egui::Margin { left: 16, right: 16, top: 16, bottom: 16 })
        .show(ui, |ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                label(ui, title, 15.0, scheme.on_surface);
                label(ui, subtitle, 11.0, scheme.on_surface_variant);
            });
        })
        .response;
    ui.interact(response.rect, ui.scope_id().with(("manage_card", title)), Sense::click())
        .clicked()
}
// ==================== D4: 周视图(FullWeekView)渲染入口 ====================

/// D4 视图模式会话态(ScheduleScreen.kt:110-113 ViewMode, :404 when(viewMode))。
/// 基线是纯会话态: MainActivity 持有, 启动由 AppPrefs.getStartView 播种(:264),
/// 顶栏 Segmented 点击只改会话态不写 prefs(KEY_START_VIEW 注释: 手动切换不写入)。
pub fn view_mode_from_start_view(start_view: &str) -> crate::screens::schedule::topbar::ViewMode {
    use crate::screens::schedule::topbar::ViewMode;
    if start_view == "full" { ViewMode::Full } else { ViewMode::Cards }
}

/// 切换栏(ScheduleScreen.kt:335-347 → SegmentedSwitcher.kt:145-230):
/// show_view_switcher 关则整条不画, 选项恒 ViewMode.entries 序(Full → Cards)。
/// 外层水平 16 / 垂直 8(光学档 4); 结构 = 轨道 + 选中滑块 thumb + 两段文字:
/// - 经典: 槽高 44, 轨 surfaceContainer 圆角 14, 内缩 horizontal 4 / vertical 4,
///   thumb secondaryContainer 圆角 12 宽 = 内宽/count(SelectionColors.kt:15-20)。
/// - 玻璃(glassActive = UiStyle.LiquidGlass && glassHost): 轨 surfaceContainerHigh
///   胶囊(50%), horizontalInset 0 / verticalInset 2, thumb 胶囊内缩 lensInset 2,
///   visualHeight >= 32, occupiedHeight 光学档 32(ScheduleScreen.kt:344)。
/// 玻璃 lens 折射/拖拽动效为平台面(既有玻璃档折算先例), 本结构层锁轨道/thumb/字色。
/// 返回被点选的视图(宿主只改会话态)。
pub fn show_view_switcher(
    ui: &mut Ui,
    scheme: &crate::theme::palette::WakeUpColorScheme,
    selected: crate::screens::schedule::topbar::ViewMode,
    optical: bool,
) -> Option<crate::screens::schedule::topbar::ViewMode> {
    use crate::screens::schedule::topbar::ViewMode;
    let options = [(ViewMode::Full, "view_full"), (ViewMode::Cards, "view_cards")];
    let selected_index = options.iter().position(|(m, _)| *m == selected).unwrap_or(0);
    let v_pad = if optical { 4.0 } else { 8.0 };
    let seat_h = if optical { 32.0 } else { 44.0 };
    let mut picked = None;
    egui::Frame::new()
        .inner_margin(egui::Margin { left: 16, right: 16, top: v_pad as i8, bottom: v_pad as i8 })
        .show(ui, |ui| {
            let track_w = ui.available_width();
            let (track_rect, _) = ui.allocate_exact_size(Vec2::new(track_w, seat_h), Sense::hover());
            let track_fill = if optical { scheme.surface_container_high } else { scheme.surface_container };
            let track_r = if optical { (seat_h / 2.0) as u8 } else { 14 };
            ui.painter().rect_filled(track_rect, track_r, track_fill);
            let h_inset = if optical { 0.0 } else { 4.0 };
            let v_inset = if optical { 2.0 } else { 4.0 };
            let inner = Rect::from_min_max(
                track_rect.min + Vec2::new(h_inset, v_inset),
                track_rect.max - Vec2::new(h_inset, v_inset),
            );
            let count = options.len() as f32;
            let pitch = inner.width() / count;
            let lens_inset = if optical { 2.0 } else { 0.0 };
            let thumb_w = (pitch - lens_inset * 2.0).max(0.0);
            let thumb_x = inner.min.x + selected_index as f32 * pitch + (pitch - thumb_w) / 2.0;
            let thumb_rect = Rect::from_min_size(
                egui::pos2(thumb_x, inner.min.y),
                Vec2::new(thumb_w, inner.height()),
            );
            let thumb_r = if optical { (thumb_rect.height() / 2.0) as u8 } else { 12 };
            ui.painter().rect_filled(thumb_rect, thumb_r, scheme.secondary_container);
            for (index, (mode, key)) in options.iter().enumerate() {
                let seg_rect = Rect::from_min_size(
                    egui::pos2(inner.min.x + index as f32 * pitch, inner.min.y),
                    Vec2::new(pitch, inner.height()),
                );
                let response = ui.interact(seg_rect, ui.id().with(("view_segment", index)), Sense::click());
                if response.clicked() && index != selected_index {
                    picked = Some(*mode);
                }
                let is_selected = index == selected_index;
                let mut format = crate::theme::type_scale::text_format(
                    crate::theme::type_scale::TypeToken::LabelLarge,
                );
                format.font_id.family = if is_selected {
                    crate::theme::fonts::bold_family()
                } else {
                    crate::theme::fonts::medium_family()
                };
                format.color = if is_selected {
                    scheme.on_secondary_container
                } else {
                    scheme.on_surface_variant
                };
                let galley = ui.painter().layout_job(egui::text::LayoutJob::single_section(
                    resolve_string(key),
                    format,
                ));
                let text_pos = egui::pos2(
                    seg_rect.center().x - galley.size().x / 2.0,
                    seg_rect.center().y - galley.size().y / 2.0,
                );
                ui.painter().galley(text_pos, galley, Color32::TRANSPARENT);
            }
        });
    picked
}

/// Full 周视图(CourseTableView.kt:1886-1978 FullWeekView → DetailPanel):
/// 按天分组竖排, week_scale 缩放, 两栏/隐藏无课日/别名走 week.rs 已冻结决策层。
/// 返回被点击课程 id(宿主开详情)。Cards 网格另由 show_schedule_page 承担。
#[allow(clippy::too_many_arguments)]
pub fn show_week_page(
    ui: &mut Ui,
    scheme: &crate::theme::palette::WakeUpColorScheme,
    courses: &[Course],
    visible_days: &[i32],
    time_json: Option<&str>,
    grey_days: &[i32],
    scale: f32,
    corner_ratio: f32,
    two_column: bool,
    two_column_mode: &str,
    hide_empty_days: bool,
    use_alias: bool,
    color_of: impl Fn(&Course) -> u32,
) -> Option<i64> {
    use crate::screens::schedule::week as wk;
    let mut by_day: std::collections::HashMap<i32, Vec<Course>> = std::collections::HashMap::new();
    for c in courses {
        by_day.entry(c.day).or_default().push(c.clone());
    }
    let day_set: std::collections::HashSet<i32> = visible_days.iter().copied().collect();
    let days = wk::week_display_days(&day_set, &by_day, hide_empty_days);
    let grey: std::collections::HashSet<i32> = grey_days.iter().copied().collect();
    let pad = wk::week_panel_padding_dp(scale);
    let gap = wk::week_panel_gap_dp(scale);
    let corner = wk::week_panel_corner_dp(scale, corner_ratio);
    let mut clicked = None;
    egui::ScrollArea::vertical().show(ui, |ui| {
        let columns: Vec<Vec<i32>> = match wk::split_week_columns(&days, &by_day, two_column, two_column_mode) {
            Some((l, r)) => if r.is_empty() { vec![l] } else { vec![l, r] },
            None => vec![days.clone()],
        };
        // 基线 DetailPanel: 两栏 = 外层 Row .padding(sd(12f))(:2193) + 每栏
        // DayColumn .padding(sd(10f))(:2276); 单栏 = 面板自身 .padding(sd(12f))
        // (:2225) 无外层。P2-1: 栏内 10 走 week_column_padding_dp 单点(f1d71e9)。
        let two = columns.len() == 2;
        let outer_pad = if two { pad } else { 0.0 };
        let col_pad = if two { wk::week_column_padding_dp(scale) } else { pad };
        egui::Frame::new()
            .inner_margin(egui::Margin::same(outer_pad as i8))
            .show(ui, |ui| {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            let col_w = (ui.available_width() - gap * (columns.len().saturating_sub(1)) as f32)
                / columns.len() as f32;
            for column in columns {
                ui.allocate_ui_with_layout(
                    Vec2::new(col_w, 0.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        egui::Frame::new()
                            .fill(scheme.surface_container_high)
                            .corner_radius(corner)
                            .inner_margin(egui::Margin::same(col_pad as i8))
                            .show(ui, |ui| {
                                ui.spacing_mut().item_spacing.y = gap;
                                for day in column {
                                    let day_courses = wk::day_courses_sorted(
                                        by_day.get(&day).map(|v| v.as_slice()).unwrap_or(&[]),
                                    );
                                    let header = day_name(day);
                                    token_label(
                                        ui,
                                        &header,
                                        crate::theme::type_scale::TypeToken::TitleSmall,
                                        scheme.on_surface,
                                        false,
                                    );
                                    for course in day_courses {
                                        let name = crate::widgets::text::display_name(&course, use_alias);
                                        let time = course_time_string(
                                            course.start_node,
                                            course.step,
                                            time_json.unwrap_or(""),
                                            course.own_time,
                                            &course.start_time,
                                            &course.end_time,
                                        ).unwrap_or_default();
                                        let argb = color_of(&course);
                                        // ARGB → Color32 与 paint_course_card 同款位拆(既有单点式)。
                                        let fill = Color32::from_rgb(
                                            ((argb >> 16) & 0xFF) as u8,
                                            ((argb >> 8) & 0xFF) as u8,
                                            (argb & 0xFF) as u8,
                                        );
                                        let fill = if grey.contains(&day) {
                                            crate::render::theme::with_alpha(fill, crate::theme::mode::alpha::INACTIVE)
                                        } else {
                                            fill
                                        };
                                        let label = if time.is_empty() {
                                            name.clone()
                                        } else {
                                            format!("{name} · {time}")
                                        };
                                        let response = ui.add(
                                            egui::Button::new(egui::RichText::new(label).color(scheme.on_surface))
                                                .fill(fill)
                                                .min_size(Vec2::new(ui.available_width(), 0.0)),
                                        );
                                        if response.clicked() {
                                            clicked = Some(course.id);
                                        }
                                    }
                                }
                            });
                    },
                );
            }
        });
            });
    });
    clicked
}
