//! render-1 义务8: 壳层页面绘制面(今日页/课表页/管理 tab)与子页覆盖内容。
//! 只消费已锁模型与基线文案真源(strings.xml zh, 行号注明), 不做决策重写:
//! - 今日页 = screens/today/model 视图模型 + TodayCourseCard 字段序;
//! - 课表页 = screens/schedule/grid 已锁几何(槽位/餐带/行列宽/行高链);
//! - 管理 tab = 基线 ManagementPage.kt 结构与 strings.xml 文案;
//!   主题色一律取 WakeUpColorScheme 角色, 课程底色由宿主注入 color_of
//!   (course_color 取色层归 theme 批), 本层不复制取色算法。

use crate::render::strings::resolve_string;
use chrono::{Datelike, NaiveDateTime};
use egui::{Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use sleepy_core::model::{Course, TimeTable};
use sleepy_core::time_table::time_slots_for;

use crate::screens::schedule::grid::{
    col_gap_scaled_dp, column_width_dp, day_head_corner_dp, day_head_height_dp,
    detect_display_row_indexes, fit_row_height_dp, grid_padding_dp, meal_gap_extra_dp,
    row_gap_scaled_dp, select_visible_slots, GridGeometry,
};
use crate::screens::today::model::{
    course_card, current_day_name, empty_state, ongoing_course_ids, section_action, section_title,
    today_header, EmptyState, TodayViewModel,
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
        None => (
            MANAGE_NO_TABLE.to_string(),
            MANAGE_NO_TABLE_HINT.to_string(),
        ),
    }
}

/// 今日空态文案(EmptyToday, TodayScreen.kt:493-549)。
pub fn today_empty_message(state: EmptyState) -> (String, String) {
    let (title_key, hint_key) = match state {
        EmptyState::NoCourseToday => ("schedule_no_course_today", "today_no_course"),
        EmptyState::SemesterNotStarted => ("semester_not_started", "today_semester_out_hint"),
        EmptyState::SemesterEnded => ("semester_ended", "today_semester_out_hint"),
    };
    (resolve_string(title_key), resolve_string(hint_key))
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
                    // 头卡圆角容器(基线 TodayScreen.kt:378-386 TodayHeader):
                    // Column().clip(shapes.large).background(colors.surfaceContainer)
                    // .padding(16.dp), shapes.large = 16dp(Theme.kt:344)。桌面此前把
                    // 标题/日期/chip 直接画在页面背景上, 缺这层卡片容器, 本轮补上;
                    // 内部行距沿用外层 gap, 不改既有行内布局与间距契约。
                    let header_corner =
                        crate::theme::shape::corner_radius(crate::theme::shape::ShapeToken::Large);
                    egui::Frame::new()
                        .fill(scheme.surface_container)
                        .corner_radius(header_corner)
                        .inner_margin(egui::Margin::same(16))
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
                                    if nearest {
                                        scheme.primary
                                    } else {
                                        scheme.on_surface_variant
                                    },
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
                                            .add(
                                                egui::Button::new(
                                                    crate::screens::today::model::BACK_TO_TODAY,
                                                )
                                                .frame(false),
                                            )
                                            .clicked()
                                    {
                                        action = Some(TodayPageAction::BackToToday);
                                    }
                                    if header.show_jump_to_nearest
                                        && ui
                                            .add(
                                                egui::Button::new(
                                                    crate::screens::today::model::NEAREST_BUSY_DAY,
                                                )
                                                .frame(false),
                                            )
                                            .clicked()
                                    {
                                        action = Some(TodayPageAction::JumpToNearestBusyDay);
                                    }
                                });
                            });
                        });
                    if model.courses.is_empty() {
                        let (title, hint) = today_empty_message(empty_state(model));
                        egui::Frame::new()
                            .fill(scheme.surface_container)
                            .corner_radius(header_corner)
                            .inner_margin(egui::Margin::same(32))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.vertical_centered(|ui| {
                                    ui.spacing_mut().item_spacing.y = 12.0;
                                    let (icon_rect, _) =
                                        ui.allocate_exact_size(Vec2::splat(48.0), Sense::hover());
                                    crate::render::icons::paint_icon(
                                        ui.painter(),
                                        &crate::render::icons::SCHEDULE_OUTLINED,
                                        icon_rect,
                                        scheme.on_surface_variant,
                                    );
                                    token_label(
                                        ui,
                                        &title,
                                        crate::theme::type_scale::TypeToken::TitleMedium,
                                        scheme.on_surface,
                                        false,
                                    );
                                    token_label(
                                        ui,
                                        &hint,
                                        crate::theme::type_scale::TypeToken::BodyMedium,
                                        scheme.on_surface_variant,
                                        false,
                                    );
                                });
                            });
                        return;
                    }
                    // SectionHead(:150-152)。
                    ui.horizontal(|ui| {
                        label(ui, &section_title(model), 16.0, scheme.on_surface);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            label(
                                ui,
                                &section_action(model.courses.len()),
                                12.0,
                                scheme.on_surface_variant,
                            );
                        });
                    });
                    for row in &model.rows {
                        if row.lane_count <= 1 {
                            for course in &row.courses {
                                if let Some(clicked) = today_card(
                                    ui,
                                    scheme,
                                    course,
                                    model,
                                    &ongoing,
                                    palette_dark,
                                    &color_of,
                                ) {
                                    action = Some(TodayPageAction::OpenCourse(clicked));
                                }
                            }
                        } else {
                            // Row(Modifier.fillMaxWidth().height(IntrinsicSize.Min),
                            // Arrangement.spacedBy(laneGap = 6.dp))(TodayScreen.kt:169-173, 双栏右栏
                            // :314-321), 第二栏起先放 0.5dp 细竖线(:175-185, 右栏 :323-332), 每栏
                            // Modifier.weight(1f)(:187-188)。Row 没写 verticalAlignment, 取默认
                            // Alignment.Top, 各栏顶对齐行顶; 行高是 IntrinsicSize.Min, 即最高那栏的高,
                            // 竖线 fillMaxHeight 撑满整行。egui 的 horizontal 按放入那一刻的行高竖直
                            // 居中, 所以改用顶对齐的 horizontal_top; 竖线先只占 0.5 宽、0 高的位置,
                            // 等各栏排完、量出整行高再画。
                            ui.horizontal_top(|ui| {
                                // egui 横排默认项距是 8, 这里按 laneGap 设成 6, 并把每条竖线两侧的
                                // 两个间距和竖线宽一起扣掉: 各栏等宽, 合起来正好占满列宽, 卡片撑满
                                // 栏宽后不越出右内边距。
                                const LANE_GAP: f32 = 6.0;
                                const LANE_DIVIDER_WIDTH: f32 = 0.5;
                                // 栏内相邻两张卡的竖向间距, 用在下面每栏的子区里。
                                const LANE_CARD_GAP: f32 = 6.0;
                                ui.spacing_mut().item_spacing.x = LANE_GAP;
                                let dividers = row.lane_count as f32 - 1.0;
                                let lane_width = (ui.available_width()
                                    - dividers * (2.0 * LANE_GAP + LANE_DIVIDER_WIDTH))
                                    / row.lane_count as f32;
                                let mut divider_slots = Vec::new();
                                for lane in 0..row.lane_count {
                                    if lane > 0 {
                                        let (slot, _) = ui.allocate_exact_size(
                                            Vec2::new(LANE_DIVIDER_WIDTH, 0.0),
                                            Sense::hover(),
                                        );
                                        divider_slots.push(slot);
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
                                            // 每栏 Column(verticalArrangement = spacedBy(6.dp))
                                            // (:187-190, 双栏右栏 :334-337): 同一栏相邻两张卡
                                            // 隔 6。只改这一栏子区的项距, 冲突行与上下条目之间
                                            // 仍是外层的条间距。
                                            ui.spacing_mut().item_spacing.y = LANE_CARD_GAP;
                                            for course in courses {
                                                if let Some(clicked) = today_card(
                                                    ui,
                                                    scheme,
                                                    course,
                                                    model,
                                                    &ongoing,
                                                    palette_dark,
                                                    &color_of,
                                                ) {
                                                    action =
                                                        Some(TodayPageAction::OpenCourse(clicked));
                                                }
                                            }
                                        },
                                    );
                                }
                                // 各栏排完, 这一行的 min_rect 从行顶到最高那栏的底, 竖线照这个高画。
                                let row_rect = ui.min_rect();
                                for slot in divider_slots {
                                    ui.painter().rect_filled(
                                        egui::Rect::from_min_max(
                                            egui::pos2(slot.left(), row_rect.top()),
                                            egui::pos2(slot.right(), row_rect.bottom()),
                                        ),
                                        0.0,
                                        crate::render::theme::with_alpha(
                                            scheme.on_surface,
                                            crate::theme::mode::alpha::HAIRLINE,
                                        ),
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
        .show(ui, |ui| {
            label(ui, text, 11.0, scheme.on_secondary_container)
        });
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
            // 根 Row 是 Modifier.fillMaxWidth()(TodayScreen.kt:583-585), 卡宽永远
            // 等于所在列宽(单栏、双栏右栏与冲突分栏的栏), 不随课名长短收缩;
            // egui Frame 默认按内容收缩, 这里把内容最小宽设为可用宽。
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                ui.allocate_ui_with_layout(
                    Vec2::new(76.0, 0.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        token_label(ui, &card.node_text, TypeToken::TitleMedium, fg, true);
                        if let Some(time) = &card.time_text {
                            let mut format =
                                crate::theme::type_scale::text_format(TypeToken::LabelSmall);
                            format.color = fg_sub;
                            let mut job =
                                egui::text::LayoutJob::single_section(time.clone(), format);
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
    ui.interact(
        rect,
        ui.scope_id().with(("today_card", course.id)),
        Sense::click(),
    )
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
    /// 节次表头六项偏好: 键与出厂值见基线 AppPrefs.kt:153-158, 归一见同文件 getter(行号标在
    /// 各字段); 对齐方式以外的五项在 CourseTableView.kt:329-337 读取, 对齐方式在
    /// PeriodHeaderCellContent.kt:395 读取。
    /// 布局: "legacy" 或 "three_line"(AppPrefs.kt:941-946 归一)。
    pub header_layout: &'static str,
    /// 节次号样式: arabic、chinese、financial、circled、roman(AppPrefs.kt:954-955 不归一)。其余
    /// 原值记为 "", 与安卓一样按非 arabic 格式化: 节号写数字, 区间不加「节」。
    pub header_style: &'static str,
    /// 三行式悬挂量, 单位为时间宽, 钳在 [-1, 1](AppPrefs.kt:963-964)。
    pub header_hanging: f32,
    /// 单节写成「第X节」(AppPrefs.kt:971-972)。
    pub header_show_x: bool,
    /// 老式表头隐藏时间行(AppPrefs.kt:979-980)。
    pub header_hide_time: bool,
    /// 时间串对齐: "dash" 或 "center"(AppPrefs.kt:987-991 归一)。
    pub header_time_alignment: &'static str,
    /// 日头日期开关(AppPrefs.kt KEY_SHOW_DATE, 出厂值 true; CourseTableView.kt:156
    /// showDate): 开且锚日有效时日头星期名下加 M 补零两位的 "MM-dd"(DateUtils.shortDate
    /// :87-88), 并把日头高度从 52 改 56(:1835)。isToday 高亮不受本开关限制, 只要
    /// ScheduleDateContext::start_date 非空就生效(:1836-1842 runCatching isDateToday)。
    pub show_date: bool,
    /// 拖拽置灰目标(CourseTableView.kt:1310-1318/1763): 命中身份的那张
    /// 网格卡底色/文字一起乘 FLOAT_DRAG_DIM_ALPHA; 冲突簇已在宿主侧排除
    /// (route_seam/schedule_page.rs)。默认 None = 不置灰 —
    /// 小组件/截图目标/周视图等入口不设置本字段, 画面与现状逐像素相同。
    pub drag_dim: Option<crate::screens::schedule::float_drag::DragDimTarget>,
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
            // 节次表头六项取安卓出厂值(AppPrefs.kt:153-158)。
            header_layout: "legacy",
            header_style: "arabic",
            header_hanging: 0.0,
            header_show_x: false,
            header_hide_time: false,
            header_time_alignment: "dash",
            show_date: false,
            drag_dim: None,
        }
    }
}

/// 课卡样式决议(基线 CourseCard 入参, AppPrefs 决议归宿主注入):
/// sub_info = "room"/"teacher"/其余空; holiday_style = "strikethrough" 灰日画线。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ScheduleCardStyle {
    pub sub_info: String,
    pub holiday_style: String,
    /// 网格文字偏好(字号、行数、位置); 默认值与固定排版一致。
    pub card_text: sleepy_core::prefs::grid_text::GridCardTextSpec,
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
    /// 冲突叠层命中矩形(义务 13 接缝预留, 第 1 步只落数据不接手势; 旧入口
    /// (conflict=None)恒空, 不改变旧快照消费方行为)。
    pub conflict_hits: Vec<crate::render::conflict_paint::ConflictHit>,
}

fn period_header_time_width_dp(
    painter: &egui::Painter,
    slots: &[sleepy_core::time_table::TimeSlot],
    env: &SchedulePageEnv,
) -> f32 {
    crate::render::period_header_paint::column_width_dp(painter, slots, env, false)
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
    show_schedule_page_dated(
        ui,
        scheme,
        courses,
        time_json,
        visible_days,
        env,
        card_style,
        grey_days,
        dark,
        None,
        None,
        color_of,
    )
}

/// 日头锚日上下文(新增, 不改旧入口): 供日头画日期与 isToday 高亮消费
/// (CourseTableView.kt:1031-1035 dateStr 计算 + :1836-1842 isToday)。
/// start_date 留空即视为锚日无效, 日头退化为旧行为(无日期、不高亮今天)。
#[derive(Debug, Clone)]
pub struct ScheduleDateContext {
    pub start_date: String,
    pub current_week: i32,
    pub today: chrono::NaiveDate,
}

/// show_schedule_page 的带锚日版本(新函数, 旧入口 show_schedule_page 保留并原样转发
/// date_ctx=None, 行为不变, 避免改动公共签名引起的合并冲突)。
#[allow(clippy::too_many_arguments)]
pub fn show_schedule_page_dated(
    ui: &mut Ui,
    scheme: &crate::theme::palette::WakeUpColorScheme,
    courses: &[Course],
    time_json: Option<&str>,
    visible_days: &[i32],
    env: &SchedulePageEnv,
    card_style: &ScheduleCardStyle,
    grey_days: &[i32],
    dark: bool,
    date_ctx: Option<&ScheduleDateContext>,
    conflict: Option<&crate::render::conflict_paint::ConflictPaintConfig>,
    color_of: impl Fn(&Course) -> u32,
) -> Option<ScheduleGridSnapshot> {
    if visible_days.is_empty() {
        return None;
    }
    let grey_set: std::collections::HashSet<i32> = grey_days.iter().copied().collect();
    let json = time_json?;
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
    let time_w = period_header_time_width_dp(ui.painter(), &visible.slots, env);
    // 日头日期开关(CourseTableView.kt:1031 showDate && startDate.isNotBlank()):
    // 锚日有效才算"有日期", 决定日头统一高度 56/52(:1835)。
    let anchor_start_date = date_ctx
        .map(|c| c.start_date.trim())
        .filter(|s| !s.is_empty());
    let has_date = crate::screens::schedule::grid::grid_day_head_has_date(
        env.show_date,
        date_ctx.map(|c| c.start_date.as_str()).unwrap_or(""),
    );
    let head_h = day_head_height_dp(env.scale, has_date);
    let band = meal_gap_extra_dp(env.long_break_spacing, env.scale, env.font_scale);
    // 锚行按显示行映射(基线 CourseTableView.kt:382-393 renderSlots.indexOfLast
    // { it.nodeEnd == leftNode }): 检测按节次数组序给出配置行号, 显示行按节次号排序,
    // 数组乱序时两者对不上, 按锚节次在显示行里找。
    let displayed_node_ends: Vec<i32> = visible.slots.iter().map(|s| s.node_end).collect();
    let break_rows = detect_display_row_indexes(json, courses, &displayed_node_ends);
    let weights = vec![1.0_f32; visible.slots.len()];
    let geometry = GridGeometry::new(&weights, &break_rows);
    let width = ui.available_width() - 2.0 * pad;
    let height = ui.available_height() - 2.0 * pad;
    let day_w = column_width_dp(width, time_w, gap_w, visible_days.len());
    // 拟合行高只扣行间的带(基线 CourseTableView.kt:415-416 mealBandCount 只数
    // it + 1 < renderSlots.size 的锚): 锚在最后一个可见行之后时不放带, 也不占高度。
    let band_rows = break_rows
        .iter()
        .filter(|&&row| row + 1 < visible.slots.len())
        .count();
    let band_total = band * band_rows as f32;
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
    // 网格底色(基线 CourseTableView.kt:406 外层 Box、:1019 内层 Column 都是
    // background(surfaceContainerHigh)): 没有卡片与日头的地方, 包括长课间带, 露出这个颜色。
    // 圆角补齐(:395 gridBgShape = shapes.large = 16dp 固定值, 不随 scale/cornerRatio
    // 变化, 见 grid.rs::GRID_BG_CORNER_DP 注记): 背景按该圆角填充; 另设裁剪矩形
    // 挡住内容溢出容器边界(:404 .clip(gridBgShape) 的直角近似 — egui 画笔裁剪矩形
    // 不支持圆角裁剪, 只能按外框矩形裁, 四角仍是方角, 记此限制不再深挖)。
    painter.rect_filled(
        rect,
        crate::screens::schedule::grid::GRID_BG_CORNER_DP,
        scheme.surface_container_high,
    );
    // with_clip_rect 返回新 Painter(与调用方原裁剪区取交集), 后续本函数体内对
    // painter 的引用都走这个收窄后的拷贝(line 1035 SpannedCard 已有同款先例)。
    let painter = &painter.with_clip_rect(rect);
    let body_left = rect.left() + pad;
    let body_top = rect.top() + pad;

    // 日头(CourseTableView.kt:1031-1035 dateStr + :1826-1864 DayHeadCell)。
    let head_corner = day_head_corner_dp(env.scale, env.corner_ratio);
    for (index, dow) in visible_days.iter().enumerate() {
        let x = body_left + time_w + gap_w * (index as f32 + 1.0) + day_w * index as f32;
        let head_rect = Rect::from_min_size(egui::pos2(x, body_top), Vec2::new(day_w, head_h));
        // isToday(:1836-1842 runCatching dateOfWeek+isDateToday): 锚日非空才判, 不受
        // show_date 开关限制(安卓 showDate 只管 dateStr 文案, isToday 判定是独立分支)。
        let is_today = date_ctx
            .filter(|c| !c.start_date.trim().is_empty())
            .and_then(|c| {
                crate::widgets::week_display::date_of_week(&c.start_date, c.current_week, *dow)
                    .map(|d| sleepy_core::date_utils::is_date_today(d, c.today))
            })
            .unwrap_or(false);
        // dateStr(:1031-1035): showDate 且锚日合法时取 DateUtils.shortDate = "MM-dd"
        // (补零两位, 非 M月d日; 与 FullWeekView 的中文日期文案不同源)。
        let date_str = has_date
            .then(|| anchor_start_date.zip(date_ctx))
            .flatten()
            .and_then(|(start_date, c)| {
                crate::widgets::week_display::date_of_week(start_date, c.current_week, *dow)
                    .map(|d| format!("{:02}-{:02}", d.month(), d.day()))
            });
        let (bg, fg) = if is_today {
            (scheme.primary_container, scheme.on_primary_container)
        } else {
            // fg(:1826 DayHeadCell 非 isToday 分支取 colors.onSurface, 不是
            // onSurfaceVariant; 副文字另有独立档位, 见下方 sub_fg 计算)。
            (scheme.surface, scheme.on_surface)
        };
        // isGrey(CourseTableView.kt:1826 DayHeadCell fg/subFg): 灰日主/副文字统一
        // 降到 onSurfaceVariant + Alpha.inactive, 优先级高于 isToday; 非灰日副文字
        // 另有自己的档位(今天 onPrimaryContainer + highContent, 否则 onSurfaceVariant,
        // 与主文字 fg 口径不同, 不能直接复用 fg)。
        let is_grey_day = grey_set.contains(dow);
        let (fg, sub_fg) = if is_grey_day {
            let grey_fg = crate::render::theme::with_alpha(
                scheme.on_surface_variant,
                crate::theme::mode::alpha::INACTIVE,
            );
            (grey_fg, grey_fg)
        } else if is_today {
            (
                fg,
                crate::render::theme::with_alpha(
                    scheme.on_primary_container,
                    crate::theme::mode::alpha::HIGH_CONTENT,
                ),
            )
        } else {
            (fg, scheme.on_surface_variant)
        };
        painter.rect_filled(head_rect, head_corner, bg);
        if let Some(date_str) = &date_str {
            // 两行(:1843-1860 Column spacedBy(1dp)): 星期名 14sp SemiBold 在上,
            // 日期 10sp 在下, 行距各自折算, 不复用单行居中几何。
            let gap = 1.0 * env.scale;
            let name_size = 14.0 * env.scale;
            let date_size = 10.0 * env.scale;
            let total_h = name_size + gap + date_size;
            let top = head_rect.center().y - total_h / 2.0;
            painter.text(
                egui::pos2(head_rect.center().x, top),
                Align2::CENTER_TOP,
                current_day_name(*dow),
                FontId::proportional(name_size),
                fg,
            );
            painter.text(
                egui::pos2(head_rect.center().x, top + name_size + gap),
                Align2::CENTER_TOP,
                date_str,
                FontId::proportional(date_size),
                sub_fg,
            );
        } else {
            painter.text(
                head_rect.center(),
                Align2::CENTER_CENTER,
                current_day_name(*dow),
                // G07-023(CourseTableView.kt:1845-1853 labelLarge 14sp): 安卓两侧
                // (有/无日期)同取 14sp, labelLarge 不随 hasDate 变, 单行分支此前
                // 遗留 12sp 字号未跟两行分支同步。
                FontId::proportional(14.0 * env.scale),
                fg,
            );
        }
    }

    // 时间列 + 分隔线 + 课程卡。
    let cols_left = body_left + time_w + gap_w;
    let body_y0 = body_top + head_h + gap_h;
    let header_cards: Vec<_> = visible
        .slots
        .iter()
        .enumerate()
        .map(|(row_index, slot)| {
            let row_top = body_y0 + geometry.y_of_rows(row_index as f32, row_h, band);
            crate::render::period_header_paint::HeaderCard {
                slot,
                rect: Rect::from_min_size(
                    egui::pos2(body_left, row_top),
                    Vec2::new(time_w, (row_h - gap_h).max(0.0)),
                ),
            }
        })
        .collect();
    crate::render::period_header_paint::paint_column(painter, scheme, env, &header_cards, None);

    // 义务 13 接缝: 逐卡命中矩形(本地域, 供宿主长按浮起入口)。
    let mut card_hits: Vec<(Course, Rect)> = Vec::new();
    let mut conflict_hits: Vec<crate::render::conflict_paint::ConflictHit> = Vec::new();
    for (index, dow) in visible_days.iter().enumerate() {
        let col_x = cols_left + (day_w + gap_w) * index as f32;
        // 修复轮 P1-1: grid_day_lanes 是单日语义(merge_overlapping 不看 day),
        // 每列必须先过滤当日课程再调, 否则跨天同节次课被并簇错成半宽
        // (基线 CourseTableView.kt:2365-2394 按列冲突簇消费)。
        let day_courses: Vec<Course> = courses.iter().filter(|c| c.day == *dow).cloned().collect();
        if let Some(cfg) = conflict {
            // 第 1 步: 冲突课改叠层绘制, 不冲突课仍走普通单卡(占满列宽)。
            let ctx = crate::render::conflict_paint::ConflictColumnCtx {
                painter,
                scheme,
                env,
                card_style,
                geometry: &geometry,
                body_y0,
                row_h,
                gap_h,
                meal_gap_extra: band,
                col_x,
                col_w: day_w,
                palette_dark,
                is_grey: grey_set.contains(dow),
                slots: &visible.slots,
            };
            let paint = crate::render::conflict_paint::paint_day_conflicts(
                &ctx,
                &day_courses,
                json,
                cfg,
                &color_of,
            );
            // 修复轮: 不冲突的普通单卡矩形(不论是否退化)都登记进
            // snapshot.cards, 与旧 grid_day_lanes 分支同口径, 否则普通课
            // 全点不开也不能长按浮起。
            for (course, r) in paint.plain_cards {
                card_hits.push((course, r.translate(-rect.left_top().to_vec2())));
            }
            // 第 2 步: 手势层(main.rs feed_float_gestures)对前层/后层卡与普通
            // 单卡走同一套 snapshot.cards 长按浮起判型(安卓同一 onLongClick 回调);
            // 标记(Mark)不是真卡, 不进 cards, 只进 conflict_hits 供点击/长按分流。
            for hit in &paint.conflict_hits {
                if matches!(
                    hit.kind,
                    crate::render::conflict_paint::ConflictHitKind::FrontCard
                        | crate::render::conflict_paint::ConflictHitKind::BackCard
                ) {
                    card_hits.push((
                        hit.course.clone(),
                        hit.rect.translate(-rect.left_top().to_vec2()),
                    ));
                }
            }
            conflict_hits.extend(paint.conflict_hits.into_iter().map(|mut h| {
                h.rect = h.rect.translate(-rect.left_top().to_vec2());
                h
            }));
            continue;
        }
        let lanes = crate::screens::schedule::conflict::grid_day_lanes(&day_courses, Some(json));
        for lane in lanes {
            let start_idx = (lane.course.start_node - 1).max(0) as f32;
            let end_idx = start_idx + lane.course.step.max(1) as f32;
            let y0 = body_y0 + geometry.y_of_rows(start_idx, row_h, band);
            // 卡高走自然跨度(基线 CourseTableView.kt:1217-1219 contentSpanDpOf = naturalSpan 之差,
            // ConflictCard.kt:306-309 卡高 = 跨度 - gapH): 跨过的长课间空隙不算进卡高, 空白落在卡后。
            let y1 = y0
                + row_h * (geometry.natural_span(end_idx) - geometry.natural_span(start_idx))
                - gap_h;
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
                None,
            );
            card_hits.push((
                lane.course.clone(),
                card_rect.translate(-rect.left_top().to_vec2()),
            ));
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
        conflict_hits,
    })
}

/// 课卡绘制(基线 CourseTableView.kt:1738-1822):
/// fg = textColorOn(bg) 亮度自适应, 灰日 bg/fg 均 alpha inactive;
/// 圆角消费 course_card_corner_dp 单点; 内 padding sd(4f);
/// 课名 labelSmall SemiBold 10×scale lineHeight13×scale 居中 maxLines6 Ellipsis;
/// 有副信息: 课名上半区居中 + 副信息贴底 9×scale maxLines2 fg@highContent;
/// 灰日 holidayStyle=="strikethrough" → 删除线。
#[allow(clippy::too_many_arguments)]
/// conflict_paint(簇内课卡复用底色/置灰/拖拽置灰决议)可见性放宽为 crate 内公开。
pub(crate) fn paint_course_card(
    painter: &egui::Painter,
    scheme: &crate::theme::palette::WakeUpColorScheme,
    card_rect: Rect,
    course: &Course,
    base_argb: u32,
    env: &SchedulePageEnv,
    style: &ScheduleCardStyle,
    is_grey: bool,
    palette_dark: bool,
    fold_cut: Option<f32>,
) {
    // CourseTableView.kt:1738/1752-1753/2474-2476: fg 必须按原始不透明
    // 底色判亮度选字色, 灰日/拖拽置灰只降 fill(填充色)的透明度, 不然浅色
    // 课卡变淡后会被误判成深底而翻成白字。base_bg 永不降透明度, 只用于
    // 传给 paint_course_card_contents 算 fg; fill 才是 rect_filled 的填色。
    let base_bg = Color32::from_rgb(
        ((base_argb >> 16) & 0xFF) as u8,
        ((base_argb >> 8) & 0xFF) as u8,
        (base_argb & 0xFF) as u8,
    );
    // 灰日卡底 alpha inactive(基线 CourseTableView background(effectiveBg),
    // effectiveBg = bg.copy(alpha=inactive)); render-1 只降了文字 alpha,
    // 卡底漏降 — 义务 11 灰日接缝对齐补齐。
    let fill = if is_grey {
        crate::render::theme::with_alpha(base_bg, crate::theme::mode::alpha::INACTIVE)
    } else {
        base_bg
    };
    // 拖拽置灰(CourseTableView.kt:1310-1318/1763): 命中身份的原占位卡
    // 底色乘 FLOAT_DRAG_DIM_ALPHA; 浮卡自身(float_host::paint_float_card)
    // 不走这条路径, 恒全亮。
    let dimmed = env
        .drag_dim
        .as_ref()
        .is_some_and(|target| target.matches(course));
    let fill = if dimmed {
        crate::render::theme::multiply_alpha(
            fill,
            crate::screens::schedule::float_drag::FLOAT_DRAG_DIM_ALPHA,
        )
    } else {
        fill
    };
    let corner = crate::screens::schedule::grid::course_card_corner_dp(env.scale, env.corner_ratio);
    // 折角裁角(卡折角样式顶卡/拼条成员): 右上角沿折痕 (w-f,0)-(w,f) 真切掉,
    // 底色改用同一多边形填, 缺角处不再被卡底色覆盖(此前只叠一层翻片装饰色,
    // 缺角仍是卡色)。描边(叠层卡专属, 本函数从不描边)由调用方按同一多边形
    // 自行补, 单一真源见 fold_cut_polygon。无 fold_cut 时与此前完全一致。
    match fold_cut.filter(|f| *f > 0.0) {
        Some(cut) => {
            let poly = fold_cut_polygon(card_rect, corner, cut);
            painter.add(egui::Shape::convex_polygon(poly, fill, Stroke::NONE));
        }
        None => {
            painter.rect_filled(card_rect, corner, fill);
        }
    }
    paint_course_card_contents(
        painter,
        scheme,
        card_rect,
        course,
        base_bg,
        env,
        style,
        is_grey,
        palette_dark,
        dimmed,
    );
}

/// 圆心 center、半径 radius 的一段圆弧折线近似(角度制, 0 度指向 +x,
/// 顺时针为正, 与屏幕 y 向下的坐标系天然吻合)。每段圆弧至少 6 段折线
/// (折角/虚线圆角的公用取形精度下限), 供 fold_cut_polygon 与
/// render::conflict_paint 的虚线圆角轮廓共用。
pub(crate) fn arc_polyline(center: Pos2, radius: f32, from_deg: f32, to_deg: f32) -> Vec<Pos2> {
    const SEGMENTS: usize = 6;
    (0..=SEGMENTS)
        .map(|i| {
            let t = i as f32 / SEGMENTS as f32;
            let deg = from_deg + (to_deg - from_deg) * t;
            let rad = deg.to_radians();
            center + egui::vec2(radius * rad.cos(), radius * rad.sin())
        })
        .collect()
}

/// 二次贝塞尔折线近似(起点 p0、控制点 ctrl、终点 p1), 至少 6 段折线,
/// 供折角翻片内凹角(卡 :900-926)复用。
pub(crate) fn quad_bezier_polyline(p0: Pos2, ctrl: Pos2, p1: Pos2) -> Vec<Pos2> {
    const SEGMENTS: usize = 6;
    (0..=SEGMENTS)
        .map(|i| {
            let t = i as f32 / SEGMENTS as f32;
            let u = 1.0 - t;
            let x = u * u * p0.x + 2.0 * u * t * ctrl.x + t * t * p1.x;
            let y = u * u * p0.y + 2.0 * u * t * ctrl.y + t * t * p1.y;
            Pos2::new(x, y)
        })
        .collect()
}

/// 去掉相邻重复点(圆角半径为 0 时 `arc_polyline` 会在同一点上重复落子,
/// 或裁剪恰落在原有顶点上时产生贴脸重合点), 容差 1e-3。
fn dedup_adjacent_points(points: Vec<Pos2>) -> Vec<Pos2> {
    let mut out: Vec<Pos2> = Vec::with_capacity(points.len());
    for p in points {
        let too_close = out
            .last()
            .map(|last| (*last - p).length() <= 1e-3)
            .unwrap_or(false);
        if !too_close {
            out.push(p);
        }
    }
    // 首尾重合时也去重(闭合多边形不需要重复的首尾点)。
    if out.len() > 1 && (out[0] - out[out.len() - 1]).length() <= 1e-3 {
        out.pop();
    }
    out
}

/// 半平面有向距离: `score <= 0` 一侧保留。用于 Sutherland-Hodgman 凸裁剪
/// 单条边: 折痕所在直线 (right-f,top)-(right,top+f) 的隐式方程
/// `(x-(right-f)) - (y-top) = 0`, 保留该值 <=0 的一侧(主体), 裁掉右上角。
fn fold_line_score(p: Pos2, right: f32, top: f32, f: f32) -> f32 {
    (p.x - (right - f)) - (p.y - top)
}

/// Sutherland-Hodgman 单半平面裁剪: 保留 `score(p) <= 0` 的顶点, 跨越边界的
/// 边按线性插值求交点补上, 多边形须已闭合(首尾隐式相连, 不要求重复首尾点)。
fn clip_polygon_halfplane(points: &[Pos2], score: impl Fn(Pos2) -> f32) -> Vec<Pos2> {
    if points.is_empty() {
        return Vec::new();
    }
    let n = points.len();
    let mut out = Vec::with_capacity(n + 1);
    for i in 0..n {
        let curr = points[i];
        let prev = points[(i + n - 1) % n];
        let s_curr = score(curr);
        let s_prev = score(prev);
        let curr_in = s_curr <= 0.0;
        let prev_in = s_prev <= 0.0;
        if curr_in != prev_in {
            // 边跨越边界, 按两端有向距离线性插值求交点。
            let t = s_prev / (s_prev - s_curr);
            out.push(prev + (curr - prev) * t);
        }
        if curr_in {
            out.push(curr);
        }
    }
    out
}

/// 右上角真裁角的圆角矩形多边形(折角样式顶卡/拼条成员底色与描边单一
/// 几何真源, 对位安卓 FoldCutShape——ConflictCard.kt:154-178, 圆角矩形减去
/// 右上三角): 先按 `arc_polyline` 画出四角都带圆弧的完整圆角矩形(顺序
/// 左上→右上→右下→左下), 再用半平面(折痕直线 (right-f,top)-(right,top+f),
/// 保留主体一侧)做一次 Sutherland-Hodgman 凸裁剪, 跨界边补插值交点;
/// 不再是"圆角矩形 + 直切折线"的拼接近似——圆角大于裁角、或两者之和超过
/// 矩形宽度时也不会反折。corner 已限制到不超过矩形短边一半, cut 已限制到
/// 不超过矩形宽高, f 为 0 时裁剪是恒等变换, 直接返回完整圆角矩形。
pub(crate) fn fold_cut_polygon(rect: Rect, corner: f32, cut: f32) -> Vec<Pos2> {
    let r = corner
        .max(0.0)
        .min(rect.width() / 2.0)
        .min(rect.height() / 2.0);
    let f = cut.max(0.0).min(rect.width()).min(rect.height());
    let mut points = Vec::new();
    // 左上角弧: 从左边切点(180°)转到顶边切点(270°)。
    points.extend(arc_polyline(
        Pos2::new(rect.left() + r, rect.top() + r),
        r,
        180.0,
        270.0,
    ));
    // 右上角弧: 从顶边切点(270°)转到右边切点(360°)。
    points.extend(arc_polyline(
        Pos2::new(rect.right() - r, rect.top() + r),
        r,
        270.0,
        360.0,
    ));
    // 右下角弧: 从右边切点(0°)转到底边切点(90°)。
    points.extend(arc_polyline(
        Pos2::new(rect.right() - r, rect.bottom() - r),
        r,
        0.0,
        90.0,
    ));
    // 左下角弧: 从底边切点(90°)转到左边切点(180°)。
    points.extend(arc_polyline(
        Pos2::new(rect.left() + r, rect.bottom() - r),
        r,
        90.0,
        180.0,
    ));
    let points = dedup_adjacent_points(points);
    if f <= 0.0 {
        return points;
    }
    let right = rect.right();
    let top = rect.top();
    let clipped = clip_polygon_halfplane(&points, |p| fold_line_score(p, right, top, f));
    dedup_adjacent_points(clipped)
}

/// 卡内文字管线(CourseOverlayCard 文字段): 浮卡(FloatingOccurrenceCard
/// 复用 CourseOverlayCard)与网格卡共用单点。底色由调用方落形后传入
/// (浮卡灰日只降底 alpha, 文字基线走 effectiveFg 同网格 — 保持一致)。
/// dimmed 由调用方显式传入(不在本函数内按 env+course 重新判定): 浮卡
/// (float_host::paint_float_card)与网格卡共用本函数, 若在此处按身份重判,
/// 正在被拖拽的浮卡会与它自身的原占位身份同日同节次而被误置灰 —
/// 浮卡必须恒全亮(基线注释 "浮卡跟手恒全亮"), 故只能由网格调用方显式给值。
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
    dimmed: bool,
) {
    use crate::render::grid_card_text_layout::{line_left, sub_max_height, tops};
    use crate::render::theme::with_alpha;
    use crate::theme::course_color::text_color_on_color;
    use crate::theme::mode::alpha;

    let fg = text_color_on_color(bg, palette_dark, scheme.on_surface);
    let fg = if is_grey {
        with_alpha(fg, alpha::INACTIVE)
    } else {
        fg
    };
    // 拖拽置灰文字(:1763 graphicsLayer alpha 对整卡生效, 文字随底色同乘)。
    let fg = if dimmed {
        crate::render::theme::multiply_alpha(
            fg,
            crate::screens::schedule::float_drag::FLOAT_DRAG_DIM_ALPHA,
        )
    } else {
        fg
    };
    let strike = is_grey && style.holiday_style == "strikethrough";

    let inner = 4.0 * env.scale;
    let content = Rect::from_min_max(
        card_rect.left_top() + Vec2::splat(inner),
        card_rect.right_bottom() - Vec2::splat(inner),
    );
    if content.width() <= 0.0 || content.height() <= 0.0 {
        return;
    }
    // 卡内文字按卡片矩形裁剪(基线 CourseTableView.kt:1764 .clip(shape)): 放不下的行
    // (下面按高度整行截断后, 只在可用高度连一行都放不下、仍至少留 1 行时出现)只在卡内
    // 可见, 不画进相邻格子。with_clip_rect 与调用方原裁剪区取交集; 圆角按矩形近似, 不做
    // 圆角遮罩。
    let painter = &painter.with_clip_rect(card_rect);
    let name = crate::widgets::text::display_name(course, env.use_alias);
    let sub_text = match style.sub_info.as_str() {
        "room" => course.room.trim().to_string(),
        "teacher" => course.teacher.trim().to_string(),
        _ => String::new(),
    };
    let name_size = 10.0 * env.scale * style.card_text.name.scale;
    let name_line_h = 13.0 * env.scale * style.card_text.name.scale;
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

    // 行块宽取该段最宽行, 每行在块内按段的 x 对齐(line_left), 行保持左对齐排版, galley 原点即行左缘。
    let paint_lines =
        |lines: &[String], font: &FontId, color: Color32, line_h: f32, top: f32, x: f32| {
            let galleys: Vec<_> = lines
                .iter()
                .map(|line| {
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
                    painter.layout_job(job)
                })
                .collect();
            let ink_width = galleys.iter().map(|g| g.size().x).fold(0.0_f32, f32::max);
            let mut y = top;
            for galley in galleys {
                let left =
                    content.left() + line_left(content.width(), ink_width, galley.size().x, x);
                painter.galley(egui::pos2(left, y), galley, color);
                y += line_h;
            }
        };

    // 高度放不下时整行截断: 基线 CourseTableView.kt:1781-1782、:1804-1805 课名 maxLines = 6,
    // :1816-1817 副信息 maxLines = 2, 都配 TextOverflow.Ellipsis; Compose 首排高度超过可用
    // 高度时, 改按行底不超过可用高度的整行数重排, 至少 1 行, 末行省略号。行高恒定, 先算出
    // 放得下的行数再与 maxLines 取小, 一次断行即得同一结果; 课名与副信息同一口径。
    fn lines_fitting_height(line_h: f32, max_h: f32) -> usize {
        // 第 i 行行底 = (i + 1) x line_h; 容差 0.01, 恰好放满时不因浮点误差少算一行。
        (((max_h + 0.01) / line_h).floor() as usize).max(1)
    }

    let has_sub = !sub_text.is_empty();
    let sub_size = 9.0 * env.scale * style.card_text.sub.scale;
    let sub_line_h = 11.0 * env.scale * style.card_text.sub.scale;
    let sub_font = FontId::proportional(sub_size);
    let sub_color = with_alpha(fg, alpha::HIGH_CONTENT);
    // 副信息先排: 行数按卡高与副信息 maxLines 取小; 副信息贴卡底。
    let sub_lines: Vec<String> = if has_sub {
        let sub_cap = style.card_text.sub.max_lines.max(0) as usize;
        let sub_max = lines_fitting_height(
            sub_line_h,
            sub_max_height(
                content.height(),
                style.card_text.sub.max_lines,
                name_line_h,
                sub_line_h,
            ),
        )
        .min(sub_cap);
        let sub_measure = |t: &str| {
            painter
                .layout_no_wrap(t.to_string(), sub_font.clone(), sub_color)
                .size()
                .x
        };
        wrap_lines(sub_measure, &sub_text, content.width(), sub_max)
    } else {
        Vec::new()
    };
    let sub_h = sub_line_h * sub_lines.len() as f32;

    // 课名占副信息之上的剩余高度, 行数与 name.max_lines 取小。
    let avail = (content.height() - sub_h).max(0.0);
    let name_cap = style.card_text.name.max_lines.max(0) as usize;
    let name_max = lines_fitting_height(name_line_h, avail).min(name_cap);
    let name_lines = wrap_lines(measure, &name, content.width(), name_max);
    let name_h = name_line_h * name_lines.len() as f32;

    // 课名比可用高度还高时(至少留一行), 以剩余区域中心居中, 允许上下溢出; 否则按位置偏好排布。
    let (name_top, sub_top) = if name_h > avail {
        (
            content.top() + (avail - name_h) / 2.0,
            content.bottom() - sub_h,
        )
    } else {
        let placed = tops(
            content.height(),
            name_h,
            sub_h,
            style.card_text.name.y,
            if has_sub { style.card_text.sub.y } else { 1.0 },
        );
        (content.top() + placed.name, content.top() + placed.sub)
    };
    paint_lines(
        &name_lines,
        &name_font,
        fg,
        name_line_h,
        name_top,
        style.card_text.name.x,
    );
    paint_lines(
        &sub_lines,
        &sub_font,
        sub_color,
        sub_line_h,
        sub_top,
        style.card_text.sub.x,
    );
}

/// 按 measure 逐字符断行, 至多 max_lines 行; 末行放不下时省略号收尾(基线 maxLines + Ellipsis)。
fn wrap_lines(
    measure: impl Fn(&str) -> f32,
    text: &str,
    max_w: f32,
    max_lines: usize,
) -> Vec<String> {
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
}

// ==================== 管理 tab ====================

/// ManagementPage.kt:79-81 LazyColumn contentPadding 四边 16。底部另加的 navExtra
/// 由宿主布局层 dock_bottom_inset 预留, 与今日页 main.rs 传 nav_extra 0 同一折算。
const MANAGE_CONTENT_PADDING: i8 = 16;
/// ManagementPage.kt:82 LazyColumn verticalArrangement spacedBy(16)。
const MANAGE_ITEM_GAP: f32 = 16.0;
/// ManagementPage.kt:147 四张操作卡 Column(spacedBy(SleepyTheme.Spacing.sm)),
/// Theme.kt:411 Spacing.sm = 12。
const MANAGE_ACTION_GAP: f32 = 12.0;
/// 查看全部的按钮本体: GlassTextButton 非玻璃分支走 MaterialTextButton
/// (GlassButtons.kt:324-336), 内边距 ButtonDefaults.contentPaddingFor(MinHeight)
/// 即 Material3 小号按钮水平 16, 最小宽 ButtonDefaults.MinWidth 58。参照树不含
/// Material3 1.5.0-rc01 库源码, 这两个值取自该库的小号按钮规格。
const TEXT_BUTTON_H_PADDING: f32 = 16.0;
const TEXT_BUTTON_MIN_WIDTH: f32 = 58.0;
/// ManagementPage.kt:132 经典分支 padding(top 4, end 8).heightIn(min 48)。
const VIEW_ALL_TOP_PAD: f32 = 4.0;
const VIEW_ALL_END_PAD: f32 = 8.0;
const VIEW_ALL_MIN_HEIGHT: f32 = crate::theme::metrics::REGULAR_BUTTON_HEIGHT_DP;
/// ManagementPage.kt:129-130 液态玻璃分支 padding(top 8, end 8).heightIn(min 44), end 同经典;
/// :134 的按钮形状只管按下态, 桌面两种风格都不画按下态。这是无玻璃宿主时的样子: 查看全部是
/// GlassTextButton(:32 以别名 TextButton 引入), GlassButtons.kt:50 的 hasGlass() 要求液态玻璃
/// 且 LocalGlassHost 在场, 在场时走 :347-352 的 StandaloneGlassButton, 不走 MaterialTextButton。
const GLASS_VIEW_ALL_TOP_PAD: f32 = 8.0;
const GLASS_VIEW_ALL_MIN_HEIGHT: f32 = 44.0;

/// 字阶 token 文本格式(颜色已填)。semibold 为真时落 NotoSansSC-Medium 族:
/// 桌面只嵌 Regular、Medium、Bold 三档, 基线 FontWeight.SemiBold 一律走 Medium
/// (先例: 本文件 today_card 课名 titleMedium SemiBold)。
fn token_format(
    token: crate::theme::type_scale::TypeToken,
    color: Color32,
    semibold: bool,
) -> egui::TextFormat {
    let mut format = crate::theme::type_scale::text_format(token);
    format.color = color;
    if semibold {
        format.font_id.family = crate::theme::fonts::medium_family();
    }
    format
}

/// 按给定格式加一个可换行的文本 Label。
fn format_label(ui: &mut Ui, text: &str, format: egui::TextFormat) {
    ui.add(egui::Label::new(egui::text::LayoutJob::single_section(
        text.to_owned(),
        format,
    )));
}

/// 按给定格式与换行宽度排出 galley, 供先测量后放置的行内布局使用。
fn wrapped_galley(
    ui: &Ui,
    text: &str,
    format: egui::TextFormat,
    max_width: f32,
) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::single_section(text.to_owned(), format);
    job.wrap.max_width = max_width;
    ui.painter().layout_job(job)
}

/// 管理 tab 整页, 经典风格。保留这五个参数的签名, 只画经典的调用方照旧调它。
pub fn show_manage_tab(
    ui: &mut Ui,
    scheme: &crate::theme::palette::WakeUpColorScheme,
    table: Option<&TimeTable>,
    current_week: i32,
    course_count: usize,
) -> Option<ManageTabAction> {
    show_manage_tab_styled(
        ui,
        scheme,
        table,
        current_week,
        course_count,
        sleepy_core::prefs::store::UiStyle::Classic,
    )
}

/// 管理 tab 整页(ManagementPage.kt:52-176): 标题, 当前课表卡(含查看全部), 四张操作卡。
/// :66 isLiquidGlass 只看 LocalUiStyle 是否 LiquidGlass, 不看玻璃宿主; 五张卡的形状、
/// 查看全部的留白、操作卡的图标与分支都跟着它走。
pub fn show_manage_tab_styled(
    ui: &mut Ui,
    scheme: &crate::theme::palette::WakeUpColorScheme,
    table: Option<&TimeTable>,
    current_week: i32,
    course_count: usize,
    ui_style: sleepy_core::prefs::store::UiStyle,
) -> Option<ManageTabAction> {
    use crate::render::icons::{
        ADD_OUTLINED, ADD_ROUNDED, FILE_UPLOAD_OUTLINED, FILE_UPLOAD_ROUNDED, SCHEDULE_OUTLINED,
        SCHEDULE_ROUNDED, SHARE_OUTLINED, SHARE_ROUNDED,
    };
    use crate::theme::type_scale::TypeToken;
    let glass = ui_style == sleepy_core::prefs::store::UiStyle::LiquidGlass;
    let mut action = None;
    // :77-83 LazyColumn(fillMaxSize): 滚动容器加四边 contentPadding 16, 条目 spacedBy 16。
    egui::ScrollArea::vertical()
        .id_salt("manage_tab")
        .show(ui, |ui| {
            egui::Frame::new()
                .inner_margin(egui::Margin::same(MANAGE_CONTENT_PADDING))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = MANAGE_ITEM_GAP;
                    // :85-91 页首大标题 headlineMedium Bold, onBackground。
                    token_label(
                        ui,
                        MANAGE_TITLE,
                        TypeToken::HeadlineMedium,
                        scheme.on_background,
                        true,
                    );
                    if let Some(hit) = manage_current_table_card(
                        ui,
                        scheme,
                        table,
                        current_week,
                        course_count,
                        ui_style,
                    ) {
                        action = Some(hit);
                    }
                    // :146-173 四张操作卡; :149、:155、:161、:167 液态玻璃取 Rounded 图标,
                    // 经典取 Outlined。
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = MANAGE_ACTION_GAP;
                        for (outlined, rounded, title, sub, item) in [
                            (
                                &FILE_UPLOAD_OUTLINED,
                                &FILE_UPLOAD_ROUNDED,
                                MANAGE_ADD_TABLE,
                                MANAGE_ADD_TABLE_SUB,
                                ManageTabAction::AddTable,
                            ),
                            (
                                &ADD_OUTLINED,
                                &ADD_ROUNDED,
                                MANAGE_MANUAL_ADD,
                                MANAGE_MANUAL_ADD_SUB,
                                ManageTabAction::ManualAdd,
                            ),
                            (
                                &SCHEDULE_OUTLINED,
                                &SCHEDULE_ROUNDED,
                                MANAGE_PERIOD_TABLES,
                                MANAGE_PERIOD_TABLES_SUB,
                                ManageTabAction::PeriodTables,
                            ),
                            (
                                &SHARE_OUTLINED,
                                &SHARE_ROUNDED,
                                MANAGE_EXPORT,
                                MANAGE_EXPORT_SUB,
                                ManageTabAction::Export,
                            ),
                        ] {
                            let icon = if glass { rounded } else { outlined };
                            if manage_card(ui, scheme, icon, title, sub, ui_style) {
                                action = Some(item);
                            }
                        }
                    });
                });
        });
    action
}

/// 当前课表卡(ManagementPage.kt:92-143): fillMaxWidth 的 Row(verticalAlignment Top),
/// 左侧 weight(1f) 文字列(padding 16, spacedBy 8, 有表时可点), 右侧同一行是查看全部
/// TextButton(:129-133 液态玻璃 padding top 8、end 8, heightIn min 44; 经典 top 4、end 8,
/// heightIn min 48)。:96 卡形 cardShape 与课程卡同一取值(render::manage::course_card_corner)。
fn manage_current_table_card(
    ui: &mut Ui,
    scheme: &crate::theme::palette::WakeUpColorScheme,
    table: Option<&TimeTable>,
    current_week: i32,
    course_count: usize,
    ui_style: sleepy_core::prefs::store::UiStyle,
) -> Option<ManageTabAction> {
    use crate::theme::type_scale::TypeToken;
    let (title, detail) = manage_table_summary(table, current_week, course_count);
    let row_width = ui.available_width();
    let (top_pad, min_height) = if ui_style == sleepy_core::prefs::store::UiStyle::LiquidGlass {
        (GLASS_VIEW_ALL_TOP_PAD, GLASS_VIEW_ALL_MIN_HEIGHT)
    } else {
        (VIEW_ALL_TOP_PAD, VIEW_ALL_MIN_HEIGHT)
    };
    // :136-140 查看全部 labelMedium onSurfaceVariant; 按钮宽取最小宽与文字加两侧内边距的较大者。
    let view_all = ui
        .painter()
        .layout_job(egui::text::LayoutJob::single_section(
            resolve_string("manage_view_all_tables"),
            token_format(TypeToken::LabelMedium, scheme.on_surface_variant, false),
        ));
    let button_size = egui::vec2(
        (view_all.size().x + 2.0 * TEXT_BUTTON_H_PADDING).max(TEXT_BUTTON_MIN_WIDTH),
        min_height,
    );
    let column_width = (row_width - button_size.x - VIEW_ALL_END_PAD).max(0.0);
    let mut action = None;
    egui::Frame::new()
        .fill(scheme.surface_container)
        .corner_radius(crate::render::manage::course_card_corner(ui_style))
        .show(ui, |ui| {
            ui.set_min_width(row_width);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                let column = ui
                    .allocate_ui_with_layout(
                        egui::vec2(column_width, 0.0),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            egui::Frame::new()
                                .inner_margin(egui::Margin::same(16))
                                .show(ui, |ui| {
                                    ui.set_min_width(ui.available_width());
                                    ui.spacing_mut().item_spacing.y = 8.0;
                                    // :107-125 titleSmall SemiBold primary, titleLarge SemiBold
                                    // onSurface, bodySmall onSurfaceVariant。
                                    format_label(
                                        ui,
                                        MANAGE_CURRENT_TABLE,
                                        token_format(TypeToken::TitleSmall, scheme.primary, true),
                                    );
                                    format_label(
                                        ui,
                                        &title,
                                        token_format(
                                            TypeToken::TitleLarge,
                                            scheme.on_surface,
                                            true,
                                        ),
                                    );
                                    format_label(
                                        ui,
                                        &detail,
                                        token_format(
                                            TypeToken::BodySmall,
                                            scheme.on_surface_variant,
                                            false,
                                        ),
                                    );
                                });
                        },
                    )
                    .response;
                if table.is_some()
                    && ui
                        .interact(
                            column.rect,
                            ui.scope_id().with("current_table"),
                            Sense::click(),
                        )
                        .clicked()
                {
                    action = Some(ManageTabAction::EditCurrentTable);
                }
                let (slot, _) = ui.allocate_exact_size(
                    egui::vec2(button_size.x + VIEW_ALL_END_PAD, button_size.y + top_pad),
                    Sense::hover(),
                );
                let button =
                    Rect::from_min_size(egui::pos2(slot.left(), slot.top() + top_pad), button_size);
                let response = ui.interact(button, ui.scope_id().with("view_all"), Sense::click());
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::Role::Button,
                        true,
                        resolve_string("manage_view_all_tables"),
                    )
                });
                if response.is_pointer_button_down_on() {
                    ui.painter().rect_filled(
                        button,
                        button.height() * 0.5,
                        crate::render::theme::with_alpha(scheme.primary, 0.1),
                    );
                }
                if response.clicked() {
                    action = Some(ManageTabAction::AllTables);
                }
                ui.painter().galley(
                    button.center() - view_all.size() / 2.0,
                    view_all,
                    scheme.on_surface_variant,
                );
            });
        });
    action
}

/// 操作卡(ManagementPage.kt:178-231)。经典分支: fillMaxWidth 的 Row(padding 水平 16
/// 垂直 16, CenterVertically); 前导 44dp shapes.medium primaryContainer 盒内放 22dp
/// onPrimaryContainer 图标; 文字列 weight(1f).padding(start 14), titleSmall SemiBold,
/// Spacer 2, bodySmall。前导盒与文字块按测量后的行高统一垂直居中(Compose Row 语义)。
/// 液态玻璃分支: :191 heightIn(min 68) 排在 padding 之前, 管的是整卡高; :195 垂直 padding
/// 改为 14; :198-204 前导是 24dp、着色 primary 的裸图标, 没有底盒; 文字列同经典;
/// :221-228 文字列之后 Spacer 8 加 20dp 的 AutoMirrored.Filled.KeyboardArrowRight, 着色
/// onSurfaceVariant 透明度 0.55。前导、文字块、箭头同样按行高垂直居中。卡形见 :187。
fn manage_card(
    ui: &mut Ui,
    scheme: &crate::theme::palette::WakeUpColorScheme,
    icon: &crate::render::icons::Icon,
    title: &str,
    subtitle: &str,
    ui_style: sleepy_core::prefs::store::UiStyle,
) -> bool {
    use crate::render::icons::{paint_icon, KEYBOARD_ARROW_RIGHT_FILLED};
    use crate::theme::shape::{corner_radius, ShapeToken};
    use crate::theme::type_scale::TypeToken;
    const LEADING: f32 = 44.0;
    const ICON: f32 = 22.0;
    const GLASS_ICON: f32 = 24.0;
    const GLASS_MIN_HEIGHT: f32 = 68.0;
    const ARROW_GAP: f32 = 8.0;
    const ARROW: f32 = 20.0;
    const TEXT_START: f32 = 14.0;
    const TITLE_GAP: f32 = 2.0;
    let glass = ui_style == sleepy_core::prefs::store::UiStyle::LiquidGlass;
    let v_pad: i8 = if glass { 14 } else { 16 };
    let (leading_size, trailing_width) = if glass {
        (GLASS_ICON, ARROW_GAP + ARROW)
    } else {
        (LEADING, 0.0)
    };
    let response = egui::Frame::new()
        .fill(scheme.surface_container)
        .corner_radius(crate::render::manage::course_card_corner(ui_style))
        .inner_margin(egui::Margin::symmetric(16, v_pad))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            let width = ui.available_width();
            let text_width = (width - leading_size - TEXT_START - trailing_width).max(0.0);
            let title_galley = wrapped_galley(
                ui,
                title,
                token_format(TypeToken::TitleSmall, scheme.on_surface, true),
                text_width,
            );
            let sub_galley = wrapped_galley(
                ui,
                subtitle,
                token_format(TypeToken::BodySmall, scheme.on_surface_variant, false),
                text_width,
            );
            let title_height = title_galley.size().y;
            let text_height = title_height + TITLE_GAP + sub_galley.size().y;
            // 行高取子项最高者; 液态玻璃的 68 是整卡下限, 扣掉上下 padding 才是行高下限。
            let min_row = if glass {
                GLASS_MIN_HEIGHT - 2.0 * f32::from(v_pad)
            } else {
                0.0
            };
            let row_height = text_height.max(leading_size).max(min_row);
            let (row, _) = ui.allocate_exact_size(egui::vec2(width, row_height), Sense::hover());
            let leading = Rect::from_min_size(
                egui::pos2(row.left(), row.center().y - leading_size / 2.0),
                egui::vec2(leading_size, leading_size),
            );
            let painter = ui.painter();
            if glass {
                paint_icon(painter, icon, leading, scheme.primary);
                let arrow = Rect::from_min_size(
                    egui::pos2(row.right() - ARROW, row.center().y - ARROW / 2.0),
                    egui::vec2(ARROW, ARROW),
                );
                paint_icon(
                    painter,
                    &KEYBOARD_ARROW_RIGHT_FILLED,
                    arrow,
                    crate::render::theme::with_alpha(scheme.on_surface_variant, 0.55),
                );
            } else {
                painter.rect_filled(
                    leading,
                    corner_radius(ShapeToken::Medium),
                    scheme.primary_container,
                );
                paint_icon(
                    painter,
                    icon,
                    Rect::from_center_size(leading.center(), egui::vec2(ICON, ICON)),
                    scheme.on_primary_container,
                );
            }
            let text_left = leading.right() + TEXT_START;
            let text_top = row.center().y - text_height / 2.0;
            painter.galley(
                egui::pos2(text_left, text_top),
                title_galley,
                scheme.on_surface,
            );
            painter.galley(
                egui::pos2(text_left, text_top + title_height + TITLE_GAP),
                sub_galley,
                scheme.on_surface_variant,
            );
        })
        .response;
    ui.interact(
        response.rect,
        ui.scope_id().with(("manage_card", title)),
        Sense::click(),
    )
    .clicked()
}
// ==================== D4: 周视图(FullWeekView)渲染入口 ====================

/// D4 视图模式会话态(ScheduleScreen.kt:110-113 ViewMode, :404 when(viewMode))。
/// 基线是纯会话态: MainActivity 持有, 启动由 AppPrefs.getStartView 播种(:264),
/// 顶栏 Segmented 点击只改会话态不写 prefs(KEY_START_VIEW 注释: 手动切换不写入)。
pub fn view_mode_from_start_view(start_view: &str) -> crate::screens::schedule::topbar::ViewMode {
    use crate::screens::schedule::topbar::ViewMode;
    if start_view == "full" {
        ViewMode::Full
    } else {
        ViewMode::Cards
    }
}

/// 切换栏(ScheduleScreen.kt:335-347 → SegmentedSwitcher.kt:145-230):
/// show_view_switcher 关则整条不画, 选项恒 ViewMode.entries 序(Full → Cards)。
/// 外层水平 16 / 垂直 8(光学档 4); 结构 = 轨道 + 选中滑块 thumb + 两段文字:
/// - 经典: 槽高 44, 轨 surfaceContainer 圆角 14, 内缩 horizontal 4 / vertical 4,
///   thumb secondaryContainer 圆角 12 宽 = 内宽/count(SelectionColors.kt:15-20)。
/// - 玻璃(glassActive = UiStyle.LiquidGlass && glassHost): 轨 surfaceContainerHigh
///   胶囊(50%), horizontalInset 0 / verticalInset 2, thumb 胶囊内缩 lensInset 2,
///   visualHeight >= 32, occupiedHeight 光学档 32(ScheduleScreen.kt:344)。
///   玻璃滑动镜片、手势和逐字覆盖与经典弹簧共用此入口。
///   返回被点选的视图(宿主只改会话态)。
pub fn show_view_switcher(
    ui: &mut Ui,
    scheme: &crate::theme::palette::WakeUpColorScheme,
    selected: crate::screens::schedule::topbar::ViewMode,
    optical: bool,
) -> Option<crate::screens::schedule::topbar::ViewMode> {
    show_view_switcher_material(
        ui,
        scheme,
        selected,
        optical,
        optical.then_some(sleepy_glass::pipeline::decide::PipelineTier::Full),
    )
}

#[derive(Clone)]
struct ScheduleSegmentMotion {
    thumb: sleepy_glass::physics::SpringState,
    observed: usize,
    requested: usize,
    last_time: f64,
}

pub fn show_view_switcher_material(
    ui: &mut Ui,
    scheme: &crate::theme::palette::WakeUpColorScheme,
    selected: crate::screens::schedule::topbar::ViewMode,
    optical: bool,
    tier: Option<sleepy_glass::pipeline::decide::PipelineTier>,
) -> Option<crate::screens::schedule::topbar::ViewMode> {
    use crate::render::segmented as segment;
    use crate::screens::schedule::topbar::ViewMode;
    let saved_spacing_y = ui.spacing().item_spacing.y;
    ui.spacing_mut().item_spacing.y = 0.0;
    let options = [
        (ViewMode::Full, "view_full"),
        (ViewMode::Cards, "view_cards"),
    ];
    let selected_index = options
        .iter()
        .position(|(m, _)| *m == selected)
        .unwrap_or(0);
    let v_pad = if optical { 4.0 } else { 8.0 };
    let seat_h = if optical { 32.0 } else { 44.0 };
    let now = ui.input(|i| i.time);
    let motion_id = ui.scope_id().with("schedule-view-motion");
    let mut motion = ui
        .ctx()
        .data_mut(|d| d.get_temp::<ScheduleSegmentMotion>(motion_id))
        .unwrap_or_else(|| ScheduleSegmentMotion {
            thumb: sleepy_glass::physics::SpringState::new(selected_index as f32),
            observed: selected_index,
            requested: selected_index,
            last_time: now,
        });
    if motion.observed != selected_index {
        motion.observed = selected_index;
        motion.requested = selected_index;
    }
    let dt = (now - motion.last_time).max(0.0);
    motion.last_time = now;
    let spring = if optical {
        segment::glass_thumb_spring()
    } else {
        segment::sleepy_thumb_spring()
    };
    // Advance the old target before retargeting. The new spring starts exactly
    // at this frame's timestamp, not one previous frame delta earlier.
    motion.thumb.tick_delta(dt);
    if motion.thumb.target != selected_index as f32 {
        motion.thumb.spring_to(selected_index as f32, spring);
    }
    let mut picked = None;
    egui::Frame::new()
        .inner_margin(egui::Margin {
            left: 16,
            right: 16,
            top: v_pad as i8,
            bottom: v_pad as i8,
        })
        .show(ui, |ui| {
            let track_w = ui.available_width();
            let (track_rect, _) =
                ui.allocate_exact_size(Vec2::new(track_w, seat_h), Sense::hover());
            let track_fill = if optical {
                scheme.surface_container_high
            } else {
                scheme.surface_container
            };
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
            let track_response = ui.interact(
                track_rect,
                motion_id.with("schedule-view-track"),
                if optical {
                    Sense::click_and_drag()
                } else {
                    Sense::hover()
                },
            );
            if optical && (track_response.is_pointer_button_down_on() || track_response.clicked()) {
                if let Some(pos) = track_response.interact_pointer_pos() {
                    let index = ((pos.x - inner.left()) / pitch.max(1.0))
                        .floor()
                        .clamp(0.0, count - 1.0) as usize;
                    if index != motion.requested {
                        motion.requested = index;
                        picked = Some(options[index].0);
                    }
                    if track_response.dragged() {
                        motion.thumb.jump_to(
                            ((pos.x - inner.left()) / pitch.max(1.0) - 0.5).clamp(0.0, count - 1.0),
                        );
                    }
                }
            }
            let lens_inset = if optical { 2.0 } else { 0.0 };
            let thumb_w = (pitch - lens_inset * 2.0).max(0.0);
            let thumb_x = inner.min.x + motion.thumb.value * pitch + (pitch - thumb_w) / 2.0;
            let thumb_rect = Rect::from_min_size(
                egui::pos2(thumb_x, inner.min.y),
                Vec2::new(thumb_w, inner.height()),
            );
            let thumb_r = if optical {
                (thumb_rect.height() / 2.0) as u8
            } else {
                12
            };
            let lens_scene = (optical
                && (track_response.is_pointer_button_down_on() || motion.thumb.is_running))
                .then(|| {
                    crate::glass_host::dock_frame::scene_capture_shapes(
                        ui.ctx(),
                        &[ui.layer_id()],
                        thumb_rect.min,
                    )
                });
            ui.painter()
                .rect_filled(thumb_rect, thumb_r, scheme.secondary_container);
            if optical && (track_response.is_pointer_button_down_on() || motion.thumb.is_running) {
                let theme = crate::theme::mode::ThemeResolution {
                    scheme: *scheme,
                    dark: ui.visuals().dark_mode,
                    ui_style: sleepy_core::prefs::store::UiStyle::LiquidGlass,
                };
                if let Some(executor) =
                    crate::glass_host::seat_frame::SeatFrameExecutor::for_component(
                        ui.ctx().clone(),
                        thumb_rect,
                        &theme,
                        tier,
                        crate::glass_host::component::Backdrop::Host,
                        sleepy_glass::control::Component::Slider { lift: 1.0 },
                        [thumb_rect.height() / 2.0; 4],
                        true,
                        lens_scene.unwrap_or_default(),
                    )
                {
                    ui.painter().add(executor.into_shape());
                }
            }
            for (index, (mode, key)) in options.iter().enumerate() {
                let seg_rect = Rect::from_min_size(
                    egui::pos2(inner.min.x + index as f32 * pitch, inner.min.y),
                    Vec2::new(pitch, inner.height()),
                );
                let response = ui.interact(
                    seg_rect,
                    motion_id.with(("view_segment", index)),
                    if optical {
                        Sense::hover()
                    } else {
                        Sense::click()
                    },
                );
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::RadioButton, true, resolve_string(key))
                });
                if response.clicked() && index != motion.requested {
                    motion.requested = index;
                    picked = Some(*mode);
                }
                let is_selected = index == selected_index;
                let mut format = crate::theme::type_scale::text_format(
                    crate::theme::type_scale::TypeToken::LabelLarge,
                );
                // The embedded desktop font set has Medium and Bold, no 600 face.
                format.font_id.family = crate::theme::fonts::medium_family();
                format.color = if is_selected {
                    scheme.on_secondary_container
                } else {
                    scheme.on_surface_variant
                };
                let text = resolve_string(key);
                let galley = ui
                    .painter()
                    .layout_job(egui::text::LayoutJob::single_section(
                        text.clone(),
                        format.clone(),
                    ));
                let text_pos = egui::pos2(
                    seg_rect.center().x - galley.size().x / 2.0,
                    seg_rect.center().y - galley.size().y / 2.0,
                );
                let colors = segment::segment_char_colors(
                    &text,
                    text_pos.x,
                    &segment::char_rects_of(&galley),
                    thumb_rect,
                    is_selected,
                    &segment::SegmentColors::from_scheme(scheme),
                );
                let mut job = egui::text::LayoutJob::default();
                for (ch, color) in text.chars().zip(colors) {
                    let mut character = format.clone();
                    character.color = color;
                    job.append(&ch.to_string(), 0.0, character);
                }
                let galley = ui.painter().layout_job(job);
                ui.painter().galley(text_pos, galley, Color32::TRANSPARENT);
            }
        });
    if motion.thumb.is_running {
        ui.ctx().request_repaint();
    }
    ui.ctx().data_mut(|d| d.insert_temp(motion_id, motion));
    ui.spacing_mut().item_spacing.y = saved_spacing_y;
    picked
}

/// Full 周视图额外上下文(基线 FullWeekView 入参, ScheduleScreen.kt:404-424 装配):
/// displayMode/showDate/startDate/currentWeek/today 决定日头后缀与侧栏形态;
/// timeJsonByDay 供逐日水合作息(:379-395); holiday_style 决定灰日删除线;
/// nav_extra = Dock 悬浮底栏尾部留白(:1976)。
#[derive(Debug, Clone)]
pub struct WeekPageContext {
    pub display_mode: String,
    pub time_json_by_day: std::collections::HashMap<i32, String>,
    pub start_date: String,
    pub current_week: i32,
    pub today: chrono::NaiveDate,
    pub show_date: bool,
    pub holiday_style: String,
    pub dark: bool,
    pub nav_extra: f32,
}

impl Default for WeekPageContext {
    fn default() -> Self {
        Self {
            display_mode: "node".to_string(),
            time_json_by_day: std::collections::HashMap::new(),
            start_date: String::new(),
            current_week: 1,
            today: chrono::NaiveDate::from_ymd_opt(1970, 1, 1).unwrap(),
            show_date: false,
            holiday_style: String::new(),
            dark: false,
            nav_extra: 0.0,
        }
    }
}

/// 周视图交互出口: 轻点 → 详情(ScheduleScreen.kt:412 selectedCourse);
/// 长按 → 单次课编辑(:413-423 selectedOccurrence, occurrenceEditDirect=false)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WeekPageAction {
    OpenDetail(i64),
    EditOccurrence(i64),
}

/// 周视图文本排版参数(基线 SleepyTextStyle 各档 × scale 的逐值对位)。
#[derive(Clone, Copy)]
struct WeekTextStyle {
    size: f32,
    line: f32,
    bold: bool,
    color: Color32,
    strike: bool,
    max_rows: usize,
}

/// 按参数排版一段文本(不绘制), 供自然高度测量与绘制共用同一单点。
fn week_galley(
    ui: &Ui,
    text: &str,
    style: WeekTextStyle,
    wrap_width: f32,
) -> std::sync::Arc<egui::Galley> {
    let mut format = egui::TextFormat {
        font_id: FontId::new(
            style.size,
            if style.bold {
                crate::theme::fonts::bold_family()
            } else {
                crate::theme::fonts::medium_family()
            },
        ),
        color: style.color,
        line_height: Some(style.line),
        ..Default::default()
    };
    if style.strike {
        format.strikethrough = egui::Stroke::new(1.0, style.color);
    }
    ui.painter().layout_job(egui::text::LayoutJob {
        text: text.to_owned(),
        sections: vec![egui::text::LayoutSection::new(
            egui::text::ByteIndex(0)..egui::text::ByteIndex(text.len()),
            format,
        )],
        wrap: egui::text::TextWrapping {
            max_width: wrap_width.max(0.0),
            max_rows: style.max_rows,
            break_anywhere: false,
            overflow_character: Some('…'),
        },
        ..Default::default()
    })
}

/// 灰日文字/底色透明度(SleepyTheme.Alpha.inactive, :2320/:2334 等)。
fn week_grey_alpha(color: Color32, is_grey: bool) -> Color32 {
    if is_grey {
        crate::render::theme::with_alpha(color, crate::theme::mode::alpha::INACTIVE)
    } else {
        color
    }
}

/// G07-040 chip 换行退化判据(CourseTableView.kt:2098-2103 `layoutResult.lineCount > 1`
/// 的等价代换): 完整文案在不限宽度下的自然宽度一旦超出可用宽度(含 0.5px 抖动容差),
/// 判定为会换行, 调用方据此退化显示纯数字而非完整"共 N 门"文案。
fn chip_overflows(natural_width: f32, avail_width: f32) -> bool {
    natural_width > avail_width + 0.5
}

/// 日头文案(:2331): localizedDay + today_suffix + "·dateStr"。
fn week_day_header(day: i32, is_today: bool, date_str: Option<&str>) -> String {
    let mut text = current_day_name(day);
    if is_today {
        text.push_str(&resolve_string("today_suffix"));
    }
    if let Some(d) = date_str {
        text.push('·');
        text.push_str(d);
    }
    text
}

/// 空日文案(:2338): no_course_today.trimStart(' ', '·', '・')。
fn week_empty_day_text() -> String {
    resolve_string("no_course_today")
        .trim_start_matches([' ', '·', '・'])
        .to_string()
}

/// LessonRow 副信息(:2543-2549): teacher 非空白 + " · " + room 非空白。
fn week_row_meta(course: &Course) -> String {
    let mut meta = String::new();
    if !course.teacher.trim().is_empty() {
        meta.push_str(&course.teacher);
    }
    if !course.room.trim().is_empty() {
        if !meta.is_empty() {
            meta.push_str(" · ");
        }
        meta.push_str(&course.room);
    }
    meta
}

/// LessonRow 排版计划(CourseTableView.kt:2442-2562): 侧栏节次/时间 + 课名 + 副信息。
struct LessonRowPlan {
    height: f32,
    side: Option<(std::sync::Arc<egui::Galley>, f32)>,
    name: std::sync::Arc<egui::Galley>,
    meta: Option<std::sync::Arc<egui::Galley>>,
    pad: f32,
    gap: f32,
    corner: f32,
    bg: Color32,
}

/// 按 lane 实宽与全局缩放排一行课(只测量, 不绘制)。
#[allow(clippy::too_many_arguments)]
fn plan_lesson_row(
    ui: &Ui,
    scheme: &crate::theme::palette::WakeUpColorScheme,
    course: &Course,
    ctx: &WeekPageContext,
    time_json: &str,
    row_w: f32,
    scale: f32,
    corner_ratio: f32,
    lane_scale: f32,
    hide_side: bool,
    is_grey: bool,
    use_alias: bool,
    bg_argb: u32,
) -> LessonRowPlan {
    let eff = scale * lane_scale;
    let pad = 9.0 * eff;
    let gap = 8.0 * eff;
    let side_w = 42.0 * eff;
    let strike = is_grey && ctx.holiday_style == "strikethrough";
    let bg = crate::theme::palette::color_from_argb(bg_argb);
    let fg = crate::theme::course_color::text_color_on_color(bg, ctx.dark, scheme.on_surface);
    let fg = week_grey_alpha(fg, is_grey);
    let bg = week_grey_alpha(bg, is_grey);
    let content_w = (row_w - pad * 2.0 - if hide_side { 0.0 } else { side_w + gap }).max(0.0);

    // 侧栏(:2508-2521): time 模式且作息非空白 → "08:00-\n08:45"(连字符后折行);
    // 否则节次串(shortNodeString, maxLines=1)。极窄 lane 隐藏侧栏(:2440)。
    let side = if hide_side {
        None
    } else {
        let time_parts = if ctx.display_mode == "time" && !time_json.trim().is_empty() {
            sleepy_core::time_table::course_time_parts(
                course.start_node,
                course.step,
                time_json,
                course.own_time,
                &course.start_time,
                &course.end_time,
            )
        } else {
            None
        };
        let (text, max_rows) = match time_parts {
            Some((a, b)) => (format!("{a}-\n{b}"), 2),
            None => (crate::screens::today::model::short_node_string(course), 1),
        };
        let galley = week_galley(
            ui,
            &text,
            WeekTextStyle {
                size: 12.0 * eff,
                line: 16.0 * eff,
                bold: true,
                color: fg,
                strike,
                max_rows,
            },
            side_w,
        );
        Some((galley, side_w))
    };

    let name = week_galley(
        ui,
        &crate::screens::schedule::week::display_name(course, use_alias),
        WeekTextStyle {
            size: 12.0 * eff,
            line: 16.0 * eff,
            bold: true,
            color: fg,
            strike,
            max_rows: 2,
        },
        content_w,
    );
    let meta_text = week_row_meta(course);
    let meta = if !meta_text.is_empty() && !hide_side {
        Some(week_galley(
            ui,
            &meta_text,
            WeekTextStyle {
                size: 11.0 * eff,
                line: 14.0 * eff,
                bold: false,
                color: crate::render::theme::with_alpha(
                    fg,
                    crate::theme::mode::alpha::HIGH_CONTENT,
                ),
                strike,
                max_rows: 2,
            },
            content_w,
        ))
    } else {
        None
    };

    let content_h = name.size().y + meta.as_ref().map(|g| g.size().y).unwrap_or(0.0);
    let side_h = side.as_ref().map(|(g, _)| g.size().y).unwrap_or(0.0);
    LessonRowPlan {
        height: pad * 2.0 + content_h.max(side_h),
        side,
        name,
        meta,
        pad,
        gap,
        corner: 12.0 * eff * corner_ratio,
        bg,
    }
}

/// 绘制一行课并挂交互(轻点 → OpenDetail; 长按 400ms → EditOccurrence,
/// 判型与 QuickAddPressTracker 同源常量; 长按后早松不再发射轻点)。
fn paint_lesson_row(
    ui: &mut Ui,
    rect: Rect,
    plan: &LessonRowPlan,
    course_id: i64,
    action: &mut Option<WeekPageAction>,
) {
    ui.painter().rect_filled(rect, plan.corner, plan.bg);
    let mut x = rect.min.x + plan.pad;
    let y = rect.min.y + plan.pad;
    if let Some((galley, side_w)) = &plan.side {
        ui.painter()
            .galley(egui::pos2(x, y), galley.clone(), Color32::TRANSPARENT);
        x += side_w + plan.gap;
    }
    ui.painter()
        .galley(egui::pos2(x, y), plan.name.clone(), Color32::TRANSPARENT);
    if let Some(meta) = &plan.meta {
        ui.painter().galley(
            egui::pos2(x, y + plan.name.size().y),
            meta.clone(),
            Color32::TRANSPARENT,
        );
    }
    let id = ui.scope_id().with(("week_lesson_row", course_id));
    let response = ui.interact(rect, id, Sense::click());
    // 长按判型(桌面缝): press_start_time 计时 + 8dp slop(与
    // screens/schedule/mod.rs QuickAddPressTracker 同口径: 400ms/8dp),
    // 按满 400ms 发射 EditOccurrence 一次; 已发射后的早松不得再落轻点。
    let fired_key = ui.scope_id().with(("week_lesson_long_fired", course_id));
    let was_fired = ui.data(|d| d.get_temp::<bool>(fired_key) == Some(true));
    if response.is_pointer_button_down_on() {
        let now = ui.input(|i| i.time);
        let held_long = ui.input(|i| {
            i.pointer
                .press_start_time()
                .map(|t| now - t >= 0.4)
                .unwrap_or(false)
        });
        let within_slop = ui.input(|i| {
            i.pointer
                .total_drag_delta()
                .map(|d| d.length() <= 8.0)
                .unwrap_or(true)
        });
        if held_long && within_slop && !was_fired {
            ui.data_mut(|d| d.insert_temp(fired_key, true));
            *action = Some(WeekPageAction::EditOccurrence(course_id));
        }
        ui.ctx().request_repaint();
    } else if was_fired {
        // 松手帧消费 fired 标记(本帧 clicked() 可能为真, 必须抑制)。
        ui.data_mut(|d| d.remove::<bool>(fired_key));
    }
    if response.clicked() && !was_fired {
        *action = Some(WeekPageAction::OpenDetail(course_id));
    }
}

/// WeekStrip 单元(DaySummaryCell, CourseTableView.kt:2051-2148): 今日
/// primaryContainer 底否则 surfaceContainer, 课数 chip(surfaceVariant), 前 5 门课名。
#[allow(clippy::too_many_arguments)]
fn paint_day_summary_cell(
    ui: &mut Ui,
    scheme: &crate::theme::palette::WakeUpColorScheme,
    day: i32,
    courses: &[Course],
    is_today: bool,
    is_grey: bool,
    use_alias: bool,
    scale: f32,
    corner_ratio: f32,
    cell_w: f32,
    min_h: f32,
    action: &mut Option<WeekPageAction>,
) -> f32 {
    use crate::theme::type_scale::{font_size, line_height, TypeToken};
    let bg = if is_today {
        scheme.primary_container
    } else {
        scheme.surface_container
    };
    let fg = if is_grey {
        crate::render::theme::with_alpha(
            scheme.on_surface_variant,
            crate::theme::mode::alpha::INACTIVE,
        )
    } else if is_today {
        scheme.on_primary_container
    } else {
        scheme.on_surface
    };
    let pad_h = 6.0 * scale;
    let pad_v = 8.0 * scale;
    let inner_w = (cell_w - pad_h * 2.0).max(0.0);
    let corner = 12.0 * scale * corner_ratio;

    // 日期(DayLabel 档: Theme.kt SleepyTextStyle.dayLabel(), size 13sp/line 18sp)。
    let day_g = week_galley(
        ui,
        &current_day_name(day),
        WeekTextStyle {
            size: font_size(TypeToken::DayLabel) * scale,
            line: line_height(TypeToken::DayLabel) * scale,
            bold: false,
            color: fg,
            strike: false,
            max_rows: 1,
        },
        inner_w,
    );
    // chip: 课程数(空 → 占位 14dp 高), 10×scale sp SemiBold。
    let chip = if courses.is_empty() {
        None
    } else {
        let chip_fg = if is_grey {
            crate::render::theme::with_alpha(
                scheme.on_surface_variant,
                crate::theme::mode::alpha::INACTIVE,
            )
        } else {
            scheme.on_surface_variant
        };
        let full =
            resolve_string("course_count_format").replace("%1$d", &courses.len().to_string());
        let chip_avail_w = (inner_w - 14.0 * scale).max(0.0);
        // G07-040(CourseTableView.kt:2098-2103 lineCount>1 等价判据): 安卓用
        // TextMeasurer 测"完整文案 + chipPadding"在可用宽度内是否换行, 换行才退
        // 化纯数字。此前桌面直接测已按 max_rows=1 换行截断(省略号)的 galley 宽度,
        // 该宽度恒 ≤ 限宽, 判据几乎永不触发。改为先按不限宽度测自然宽度, 用自然
        // 宽度是否超出可用宽度等价代换"是否会换行"。
        let full_natural = week_galley(
            ui,
            &full,
            WeekTextStyle {
                size: 10.0 * scale,
                line: 14.0 * scale,
                bold: true,
                color: chip_fg,
                strike: false,
                max_rows: 1,
            },
            // 用一个远超实际列宽的有限值代替"不限宽", 避免排版层对无穷宽度的
            // 未定义行为, 同时保证 max_rows=1 下不会真的触发换行。
            100_000.0,
        );
        let g = if chip_overflows(full_natural.size().x, chip_avail_w) {
            week_galley(
                ui,
                &courses.len().to_string(),
                WeekTextStyle {
                    size: 10.0 * scale,
                    line: 14.0 * scale,
                    bold: true,
                    color: chip_fg,
                    strike: false,
                    max_rows: 1,
                },
                inner_w,
            )
        } else {
            full_natural
        };
        Some(g)
    };
    // mini-list: 前 5 门课名(9×scale sp), 今日 highContent onPrimaryContainer 否则 onSurfaceVariant。
    let mini_fg = if is_today {
        crate::render::theme::with_alpha(
            scheme.on_primary_container,
            crate::theme::mode::alpha::HIGH_CONTENT,
        )
    } else {
        scheme.on_surface_variant
    };
    let minis: Vec<(i64, std::sync::Arc<egui::Galley>)> = courses
        .iter()
        .take(5)
        .map(|c| {
            let g = week_galley(
                ui,
                &crate::screens::schedule::week::display_name(c, use_alias),
                WeekTextStyle {
                    size: 9.0 * scale,
                    line: 11.0 * scale,
                    bold: false,
                    color: mini_fg,
                    strike: false,
                    max_rows: 2,
                },
                inner_w,
            );
            (c.id, g)
        })
        .collect();

    // 自然高度: padV + dayLabel + 6 + (chip|14) + 4 + Σmini(2dp 间距) + padV。
    let mut content_h = day_g.size().y + 6.0 * scale;
    content_h += chip
        .as_ref()
        .map(|g| g.size().y + 4.0 * scale)
        .unwrap_or(14.0 * scale + 4.0 * scale);
    let mini_h: f32 = minis.iter().map(|(_, g)| g.size().y).sum::<f32>()
        + 2.0 * scale * minis.len().saturating_sub(1) as f32;
    content_h += mini_h;
    let natural = pad_v * 2.0 + content_h;
    let cell_h = natural.max(min_h);

    let (rect, _) = ui.allocate_exact_size(Vec2::new(cell_w, cell_h), Sense::hover());
    ui.painter().rect_filled(rect, corner, bg);
    let mut y = rect.min.y + pad_v;
    let cx = rect.center().x;
    ui.painter().galley(
        egui::pos2(cx - day_g.size().x / 2.0, y),
        day_g.clone(),
        Color32::TRANSPARENT,
    );
    y += day_g.size().y + 6.0 * scale;
    if let Some(g) = &chip {
        let chip_pad_h = 7.0 * scale;
        let chip_pad_v = 2.0 * scale;
        let chip_w = g.size().x + chip_pad_h * 2.0;
        let chip_rect = Rect::from_min_size(
            egui::pos2(cx - chip_w / 2.0, y),
            Vec2::new(chip_w, g.size().y + chip_pad_v * 2.0),
        );
        ui.painter()
            .rect_filled(chip_rect, chip_rect.height() / 2.0, scheme.surface_variant);
        ui.painter().galley(
            chip_rect.min + Vec2::new(chip_pad_h, chip_pad_v),
            g.clone(),
            Color32::TRANSPARENT,
        );
        y += chip_rect.height() + 4.0 * scale;
    } else {
        y += 14.0 * scale + 4.0 * scale;
    }
    for (cid, g) in &minis {
        let mr = Rect::from_min_size(
            egui::pos2(rect.min.x + pad_h, y),
            Vec2::new(inner_w, g.size().y),
        );
        ui.painter().galley(mr.min, g.clone(), Color32::TRANSPARENT);
        let resp = ui.interact(
            mr,
            ui.scope_id().with(("week_strip_mini", cid)),
            Sense::click(),
        );
        if resp.clicked() {
            *action = Some(WeekPageAction::OpenDetail(*cid));
        }
        y += g.size().y + 2.0 * scale;
    }
    cell_h
}

/// DetailDayCard(CourseTableView.kt:2300-2415): 日卡 = 头部(星期+今天+日期串)
/// + 空日文案 或 冲突分栏行(weekLaneRows)。空日 surfaceContainerLow / 有课 surface。
#[allow(clippy::too_many_arguments)]
fn paint_detail_day_card(
    ui: &mut Ui,
    scheme: &crate::theme::palette::WakeUpColorScheme,
    ctx: &WeekPageContext,
    day: i32,
    day_courses: &[Course],
    is_today: bool,
    is_grey: bool,
    date_str: Option<&str>,
    scale: f32,
    corner_ratio: f32,
    use_alias: bool,
    time_json: &str,
    color_of: &impl Fn(&Course) -> u32,
    action: &mut Option<WeekPageAction>,
) {
    let sd = |v: f32| v * scale;
    let pad = sd(10.0);
    let bg = if day_courses.is_empty() {
        scheme.surface_container_low
    } else {
        scheme.surface
    };
    let corner = sd(12.0) * corner_ratio;
    let full_w = ui.available_width();
    let inner_w = (full_w - pad * 2.0).max(0.0);

    // 头部(:2326-2335): titleSmall SemiBold, 灰日 inactive。
    let header_text = week_day_header(day, is_today, date_str);
    let header_fg = if is_grey {
        crate::render::theme::with_alpha(
            scheme.on_surface_variant,
            crate::theme::mode::alpha::INACTIVE,
        )
    } else {
        scheme.on_surface
    };
    let header = week_galley(
        ui,
        &header_text,
        WeekTextStyle {
            size: 14.0,
            line: 20.0,
            bold: true,
            color: header_fg,
            strike: false,
            max_rows: 1,
        },
        inner_w,
    );

    let mut natural = pad * 2.0 + header.size().y;
    // 空日文案(:2337-2342): no_course_today trimStart(' ','·','・'), 12×scale sp。
    let empty = if day_courses.is_empty() {
        let fg = if is_grey {
            crate::render::theme::with_alpha(
                scheme.on_surface_variant,
                crate::theme::mode::alpha::INACTIVE,
            )
        } else {
            scheme.on_surface_variant
        };
        Some(week_galley(
            ui,
            &week_empty_day_text(),
            WeekTextStyle {
                size: sd(12.0),
                line: sd(16.0),
                bold: false,
                color: fg,
                strike: false,
                max_rows: 2,
            },
            inner_w,
        ))
    } else {
        None
    };

    // 行分组(:2348-2358): ConflictLayoutEngine.weekLaneRows(时间域, 空白作息 → 节点域)。
    let rows = crate::widgets::lanes::week_lane_rows(
        day_courses,
        if time_json.trim().is_empty() {
            None
        } else {
            Some(time_json)
        },
    );
    let lane_gap = sd(6.0);
    let row_gap = sd(7.0);
    let stack_gap = sd(5.0);

    // 每行 = 若干 lane, 每 lane = (课程 id, 排版计划) 竖排堆叠。
    // 行高 = max(各 lane 堆叠总高)(Row IntrinsicSize.Min, :2377)。
    let mut row_lanes: Vec<Vec<Vec<(i64, LessonRowPlan)>>> = Vec::new();
    let mut row_heights: Vec<f32> = Vec::new();
    for row in &rows {
        let lane_count = row.lane_count.max(1);
        let lane_w = if lane_count == 1 {
            inner_w
        } else {
            ((inner_w - lane_gap * (lane_count - 1) as f32) / lane_count as f32).max(0.0)
        };
        let (lane_scale, hide_side) = if lane_count == 1 {
            (1.0, false)
        } else {
            (
                crate::screens::schedule::week::week_lane_font_scale(lane_w),
                crate::screens::schedule::week::week_lane_hide_side_label(lane_w),
            )
        };
        let mut lanes: Vec<Vec<(i64, LessonRowPlan)>> = Vec::new();
        for li in 0..lane_count {
            let lane_courses: Vec<&Course> = if lane_count == 1 {
                row.courses.iter().collect()
            } else {
                row.courses
                    .iter()
                    .filter(|c| row.lane_of.get(&c.id) == Some(&li))
                    .collect()
            };
            let mut stack = Vec::new();
            for c in lane_courses {
                let plan = plan_lesson_row(
                    ui,
                    scheme,
                    c,
                    ctx,
                    time_json,
                    lane_w,
                    scale,
                    corner_ratio,
                    lane_scale,
                    hide_side,
                    is_grey,
                    use_alias,
                    color_of(c),
                );
                stack.push((c.id, plan));
            }
            lanes.push(stack);
        }
        let h = lanes
            .iter()
            .map(|stack| {
                stack.iter().map(|(_, p)| p.height).sum::<f32>()
                    + stack_gap * stack.len().saturating_sub(1) as f32
            })
            .fold(0.0f32, f32::max);
        row_heights.push(h);
        row_lanes.push(lanes);
    }

    let body_h: f32 =
        row_heights.iter().sum::<f32>() + row_gap * row_heights.len().saturating_sub(1) as f32;
    if !day_courses.is_empty() {
        natural += sd(8.0) + body_h;
    } else if let Some(g) = &empty {
        natural += sd(8.0) + g.size().y;
    }

    let (rect, _) = ui.allocate_exact_size(Vec2::new(full_w, natural), Sense::hover());
    ui.painter().rect_filled(rect, corner, bg);
    let mut y = rect.min.y + pad;
    ui.painter().galley(
        egui::pos2(rect.min.x + pad, y),
        header.clone(),
        Color32::TRANSPARENT,
    );
    y += header.size().y + sd(8.0);
    if let Some(g) = &empty {
        ui.painter().galley(
            egui::pos2(rect.min.x + pad, y),
            g.clone(),
            Color32::TRANSPARENT,
        );
        return;
    }
    for (idx, lanes) in row_lanes.iter().enumerate() {
        let row_h = row_heights[idx];
        let lane_count = lanes.len();
        let lane_w = if lane_count == 1 {
            inner_w
        } else {
            ((inner_w - lane_gap * (lane_count - 1) as f32) / lane_count as f32).max(0.0)
        };
        let mut lane_x = rect.min.x + pad;
        for (li, stack) in lanes.iter().enumerate() {
            if li > 0 {
                // 栏间浅细竖线(:2378-2390): 0.5dp, onSurface×hairline, 高度随行。
                let dx = lane_x - lane_gap / 2.0;
                ui.painter().line_segment(
                    [egui::pos2(dx, y), egui::pos2(dx, y + row_h)],
                    egui::Stroke::new(
                        0.5,
                        crate::render::theme::with_alpha(
                            scheme.on_surface,
                            crate::theme::mode::alpha::HAIRLINE,
                        ),
                    ),
                );
            }
            let mut cy = y;
            for (cid, plan) in stack {
                paint_lesson_row(
                    ui,
                    Rect::from_min_size(egui::pos2(lane_x, cy), Vec2::new(lane_w, plan.height)),
                    plan,
                    *cid,
                    action,
                );
                cy += plan.height + stack_gap;
            }
            lane_x += lane_w + lane_gap;
        }
        y += row_h + row_gap;
    }
}

/// Full 周视图(CourseTableView.kt:1886-1978 FullWeekView):
/// WeekStrip(可见日逐日等高胶囊) + DetailPanel(单栏面板/两栏 DayColumn) + navExtra 尾部留白。
/// week_scale 缩放, 两栏/隐藏无课日/别名走 week.rs 冻结决策层; 日卡走冲突分栏 + LessonRow。
/// 返回交互出口(轻点开详情/长按开单次课编辑)。Cards 网格另由 show_schedule_page 承担。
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
    ctx: &WeekPageContext,
    color_of: impl Fn(&Course) -> u32,
) -> Option<WeekPageAction> {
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
    let base_time = time_json.unwrap_or("");
    // isToday(:2010-2013): startDate 非空白且 dateOfWeek(startDate, currentWeek, day) == todayDate。
    let is_today = |day: i32| -> bool {
        if ctx.start_date.trim().is_empty() {
            return false;
        }
        crate::widgets::week_display::date_of_week(&ctx.start_date, ctx.current_week, day)
            .map(|d| sleepy_core::date_utils::is_date_today(d, ctx.today))
            .unwrap_or(false)
    };
    // dayDate(:1924-1935): showDate 开且 startDate 合法 → M月d日。
    let day_date = |day: i32| -> Option<String> {
        if !ctx.show_date || ctx.start_date.trim().is_empty() || !(1..=7).contains(&day) {
            return None;
        }
        crate::widgets::week_display::date_of_week(&ctx.start_date, ctx.current_week, day)
            .map(|d| format!("{}月{}日", d.month(), d.day()))
    };
    let mut action = None;
    egui::ScrollArea::vertical().show(ui, |ui| {
        // WeekStrip(:1948-1963): padding(horizontal 16, vertical 6), 胶囊间距 6×scale,
        // 逐日等宽(weight 1f)等高(自然高最大者拉伸)。visibleDays.sorted() 不受 hideEmptyDays 过滤。
        {
            let mut strip_days: Vec<i32> = day_set.iter().copied().collect();
            strip_days.sort();
            let strip_gap = 6.0 * scale;
            egui::Frame::new()
                .inner_margin(egui::Margin {
                    left: 16,
                    right: 16,
                    top: 6,
                    bottom: 6,
                })
                .show(ui, |ui| {
                    let n = strip_days.len().max(1);
                    let cell_w =
                        ((ui.available_width() - strip_gap * (n - 1) as f32) / n as f32).max(0.0);
                    // 等高(:1996-2049): 两遍测量 — 第一遍宽松自然高, 第二遍全局 max 拉伸。
                    // 桌面等价: 先只测量(不绘制)取 max, 再以 max 作 min_h 绘制一遍。
                    let min_h = 132.0 * scale;
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = strip_gap;
                        for &day in &strip_days {
                            let day_courses = by_day.get(&day).map(|v| v.as_slice()).unwrap_or(&[]);
                            paint_day_summary_cell(
                                ui,
                                scheme,
                                day,
                                day_courses,
                                is_today(day),
                                grey.contains(&day),
                                use_alias,
                                scale,
                                corner_ratio,
                                cell_w,
                                min_h,
                                &mut action,
                            );
                        }
                    });
                });
        }
        // DetailPanel(:2145-2246): 两栏 = 外层 12 + DayColumn 10; 单栏 = 面板 12。
        let columns: Vec<Vec<i32>> =
            match wk::split_week_columns(&days, &by_day, two_column, two_column_mode) {
                Some((l, r)) => {
                    if r.is_empty() {
                        vec![l]
                    } else {
                        vec![l, r]
                    }
                }
                None => vec![days.clone()],
            };
        let two = columns.len() == 2;
        let outer_pad = if two { pad } else { 0.0 };
        let col_pad = if two {
            wk::week_column_padding_dp(scale)
        } else {
            pad
        };
        egui::Frame::new()
            .inner_margin(egui::Margin::same(outer_pad as i8))
            .show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    let col_w = (ui.available_width()
                        - gap * (columns.len().saturating_sub(1)) as f32)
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
                                                by_day
                                                    .get(&day)
                                                    .map(|v| v.as_slice())
                                                    .unwrap_or(&[]),
                                            );
                                            // timeJsonByDay[day] ?: timeJson(:2286-2288)。
                                            let tj = ctx
                                                .time_json_by_day
                                                .get(&day)
                                                .map(|s| s.as_str())
                                                .unwrap_or(base_time);
                                            paint_detail_day_card(
                                                ui,
                                                scheme,
                                                ctx,
                                                day,
                                                &day_courses,
                                                is_today(day),
                                                grey.contains(&day),
                                                day_date(day).as_deref(),
                                                scale,
                                                corner_ratio,
                                                use_alias,
                                                tj,
                                                &color_of,
                                                &mut action,
                                            );
                                        }
                                    });
                            },
                        );
                    }
                });
            });
        // navExtra(:1976): Dock 悬浮底栏滚动尾部留白。
        if ctx.nav_extra > 0.0 {
            ui.add_space(ctx.nav_extra);
        }
    });
    action
}

/// render_schedule_topbar 当帧点击判定; 调用方据此分派副作用(落盘/导航/弹层)。
#[derive(Debug, Clone, Copy, Default)]
pub struct ScheduleTopbarClicks {
    pub undo: bool,
    pub redo: bool,
    pub scale_keep: bool,
    pub switch_table: bool,
    pub add_course: bool,
    pub share: bool,
    pub prev_week: bool,
    pub next_week: bool,
    pub label: bool,
}

/// ScheduleWeekPager.kt:16 uses tween(300), whose default is FastOutSlowIn.
pub const WEEK_PAGE_SECONDS: f64 = 0.300;

/// Evaluate Compose's default cubic Bézier (0.4, 0, 0.2, 1).
pub fn week_page_fraction(fraction: f32) -> f32 {
    let x = fraction.clamp(0.0, 1.0);
    if x == 0.0 || x == 1.0 {
        return x;
    }
    let mut lo = 0.0;
    let mut hi = 1.0;
    for _ in 0..24 {
        let t = (lo + hi) * 0.5;
        let bx = 3.0 * (1.0 - t) * (1.0 - t) * t * 0.4 + 3.0 * (1.0 - t) * t * t * 0.2 + t * t * t;
        if bx < x {
            lo = t;
        } else {
            hi = t;
        }
    }
    let t = (lo + hi) * 0.5;
    3.0 * (1.0 - t) * t * t + t * t * t
}

/// The selected target can change repeatedly; dependent models use settled_week.
#[derive(Debug, Clone)]
pub struct WeekPager {
    pub settled_week: i32,
    pub target_week: i32,
    pub position: f32,
    from: f32,
    started_at: Option<f64>,
    drag_anchor: Option<(f32, f32)>,
    drag_rejected: bool,
}

impl WeekPager {
    pub fn new(week: i32) -> Self {
        Self {
            settled_week: week,
            target_week: week,
            position: week as f32,
            from: week as f32,
            started_at: None,
            drag_anchor: None,
            drag_rejected: false,
        }
    }

    pub fn settled(&self) -> Option<i32> {
        (self.started_at.is_none() && self.drag_anchor.is_none()).then_some(self.settled_week)
    }

    pub fn advance(&mut self, now: f64) {
        let Some(start) = self.started_at else {
            return;
        };
        let elapsed = (now - start).max(0.0);
        if elapsed + 1e-9 >= WEEK_PAGE_SECONDS {
            self.position = self.target_week as f32;
            self.settled_week = self.target_week;
            self.started_at = None;
        } else {
            let t = week_page_fraction((elapsed / WEEK_PAGE_SECONDS) as f32);
            self.position = self.from + (self.target_week as f32 - self.from) * t;
        }
    }

    pub fn request(&mut self, week: i32, max_week: i32, now: f64) -> bool {
        if !(1..=max_week).contains(&week) {
            return false;
        }
        self.advance(now);
        if self.target_week == week && self.started_at.is_some() {
            return false;
        }
        self.drag_anchor = None;
        self.target_week = week;
        self.from = self.position;
        self.started_at = (self.position != week as f32).then_some(now);
        if self.started_at.is_none() {
            self.settled_week = week;
        }
        true
    }

    pub fn begin_drag(&mut self, pointer_x: f32, now: f64) {
        self.advance(now);
        self.started_at = None;
        self.drag_anchor = Some((pointer_x, self.position));
    }

    pub fn drag_to(&mut self, pointer_x: f32, width: f32, max_week: i32) {
        if let Some((anchor, page)) = self.drag_anchor {
            self.position =
                (page + (anchor - pointer_x) / width.max(1.0)).clamp(1.0, max_week.max(1) as f32);
        }
    }

    pub fn end_drag(&mut self, max_week: i32, now: f64) {
        self.drag_anchor = None;
        self.request(self.position.round() as i32, max_week, now);
    }
}

/// Live pages and screenshot scenes share the same moving page painter.
/// Only a resting page accepts content input; horizontal swipes can interrupt motion.
pub fn show_week_pager(
    ui: &mut Ui,
    pager: &mut WeekPager,
    max_week: i32,
    can_swipe: bool,
    mut content: impl FnMut(&mut Ui, i32, bool),
) {
    let now = ui.input(|i| i.time);
    pager.advance(now);
    let viewport = ui.available_rect_before_wrap();
    let response = ui.interact(
        viewport,
        ui.scope_id().with("week-pager"),
        if can_swipe {
            Sense::drag()
        } else {
            Sense::hover()
        },
    );
    if can_swipe {
        if response.dragged() {
            if let Some(pos) = response.interact_pointer_pos() {
                if pager.drag_anchor.is_none() && !pager.drag_rejected {
                    if let Some(origin) = ui.input(|i| i.pointer.press_origin()) {
                        let delta = pos - origin;
                        if delta.length() >= 6.0 {
                            if delta.x.abs() > delta.y.abs() {
                                pager.begin_drag(origin.x, now);
                            } else {
                                pager.drag_rejected = true;
                            }
                        }
                    }
                }
                pager.drag_to(pos.x, viewport.width(), max_week);
            }
        }
        if pager.drag_anchor.is_some()
            && (response.drag_stopped() || !ui.input(|i| i.pointer.primary_down()))
        {
            pager.end_drag(max_week, now);
        }
    }
    if !can_swipe || !ui.input(|i| i.pointer.primary_down()) {
        pager.drag_rejected = false;
    }
    let interactive = pager.settled().is_some();
    if !interactive {
        ui.ctx().request_repaint();
    }
    let first = (pager.position.floor() as i32).clamp(1, max_week.max(1));
    let last = (pager.position.ceil() as i32).clamp(1, max_week.max(1));
    for week in first..=last {
        let offset = egui::vec2((week as f32 - pager.position) * viewport.width(), 0.0);
        ui.scope_builder(
            egui::UiBuilder::new()
                .id_salt(("week-page", week))
                .max_rect(viewport),
            |ui| {
                ui.with_visual_transform(
                    egui::emath::TSTransform::from_translation(offset),
                    |ui| {
                        ui.set_clip_rect(viewport.translate(-offset));
                        if !interactive {
                            crate::render::subpage_shell::freeze_page_input(ui);
                        }
                        content(ui, week, interactive);
                    },
                );
            },
        );
    }
    ui.allocate_rect(viewport, Sense::hover());
}

/// 课表顶栏(ScheduleScreen.kt:269-333 三槽 TopBar)绘制与命中判定核心体,
/// 从 ShellApp::paint_schedule_topbar 抽出的纯绘制面: 只读输入 + egui 交互,
/// 不碰 self/repo/pipeline — 真实应用与金像截图 harness 共用同一份画法
/// (golden 修复批: tests/golden/targets.rs 原先只调 show_schedule_page,
/// 顶栏与切换条缺席, 现在两边都经这个函数画出同一套顶栏)。
/// 返回值只是各控件当帧点击判定, 落盘/导航等副作用交给调用方在画完后分派
/// (与原函数末尾"回调分派"同一时序, 只是搬到了调用方)。
#[allow(clippy::too_many_arguments)]
pub fn render_schedule_topbar(
    ui: &mut Ui,
    scheme: &crate::theme::palette::WakeUpColorScheme,
    has_undo: bool,
    has_redo: bool,
    scale_uncommitted: bool,
    week: i32,
    actual_week: i32,
    week_label: &str,
    number_label: &str,
    week_description: &str,
    ui_style: sleepy_core::prefs::store::UiStyle,
    glass_tier: Option<sleepy_glass::pipeline::decide::PipelineTier>,
) -> ScheduleTopbarClicks {
    use crate::screens::schedule::topbar as tb;
    // 安卓此处是无间距的纵向排列，顶栏与切换条自身不追加控件间距，返回前恢复，不影响后面的内容。
    let saved_spacing_y = ui.spacing().item_spacing.y;
    ui.spacing_mut().item_spacing.y = 0.0;
    let week_label = week_label.to_string();
    let number_label = number_label.to_string();
    let week_description = week_description.to_string();
    // 控制器 Ruling(progress.md 1215 修订): 基线 historyVisibility.currentState||targetState
    // 是过渡 latch, AnimatedVisibility(enter=sleepyPopupEnter, exit=sleepyPopupExit,
    // SleepyMotion.kt:49-64) 在挂起/卸载间走 缩放0.8↔1 + 淡入淡出。桌面用
    // animate_bool_with_time 折算同一条淡入淡出进度(fraction), history_present 用
    // fraction>0 latch 宽度预算(退场动画期间仍占位), 点击响应则按 tb::history_capsule_interactive
    // 只看目标态, 退场途中(target=false 但 fraction 未归零)不响应。
    let history_target = has_undo || has_redo;
    let history_anim_id = ui.scope_id().with("schedule_history_visibility");
    let history_fraction = ui
        .ctx()
        .animate_bool_with_time(history_anim_id, history_target, 0.22);
    if history_fraction > 0.0 && history_fraction < 1.0 {
        ui.ctx().request_repaint();
    }
    let history = history_fraction > 0.0;
    let history_interactive = tb::history_capsule_interactive(history_target);
    // SleepyMotion.kt:49-64 sleepyPopupEnter/Exit: scaleIn/scaleOut 0.8↔1, alpha 跟同一进度。
    const HISTORY_POPUP_SCALE_START: f32 = 0.8;
    let history_visual_scale =
        HISTORY_POPUP_SCALE_START + (1.0 - HISTORY_POPUP_SCALE_START) * history_fraction;
    let history_alpha = history_fraction;
    let is_on_actual = week == actual_week;
    let _style = crate::glass_host::availability::glass_settings_style(
        ui_style == sleepy_core::prefs::store::UiStyle::LiquidGlass,
        glass_tier,
    );
    // P1-5: WeekNavButton 门径三分支单点(ScheduleScreen.kt:875-914,
    // 控制器裁决 6): 非 controls → 经典 32dp; glasmio(仅 UiStyle) → 36dp 实体;
    // 其余 → 36dp glassControl。tier=None/TintOnly 时落经典有底, 不落无底分支。
    let nav_form = crate::glass_host::availability::week_nav_form(
        ui_style == sleepy_core::prefs::store::UiStyle::LiquidGlass,
        glass_tier,
    );
    let optical = !matches!(
        nav_form,
        crate::glass_host::availability::WeekNavForm::Classic
    );
    let action = tb::action_size_dp(optical);
    // labelStyle = labelLarge.copy(SemiBold)(:683); egui 无 SemiBold 轴,
    // Medium 族折算(peek.rs:137 同型, 记档)。
    let label_format =
        crate::theme::type_scale::text_format(crate::theme::type_scale::TypeToken::LabelLarge);
    let label_size = label_format.font_id.size;
    let measurer = crate::render::measure::PainterMeasurer::new(
        ui.painter(),
        label_format.font_id.family.clone(),
    );
    let budget = crate::render::measure::toolbar_budget_from_texts(
        &measurer,
        action,
        &week_label,
        &number_label,
        label_size,
        label_size,
        history,
        scale_uncommitted,
    );
    let width = ui.available_width();
    let input = tb::ToolbarLayoutInput {
        width,
        center_full: budget.center_full,
        center_grouped: budget.center_grouped,
        start: budget.start,
        end: budget.end,
    };
    let decision = tb::decide_toolbar_layout(&input);
    let grouped = decision.mode == tb::WeekControlDensity::Grouped;
    let middle = if grouped {
        budget.center_grouped
    } else {
        budget.center_full
    };
    let left_w = tb::side_width_dp(&budget.start, &decision.side);
    let right_w = tb::side_width_dp(&budget.end, &decision.side);
    let fit_scale =
        tb::toolbar_fit_scale(width, decision.inset, decision.gap, middle, left_w, right_w);
    let scale = decision.side.scale * fit_scale;
    // 槽高: 经典座 48dp(:875), 光学座 36dp(:903); 容器 vertical 6dp(:703)。
    let slot_h = action.max(32.0);
    let bar_h = (slot_h * fit_scale).ceil() + 12.0;
    let bar_rect = ui.available_rect_before_wrap();
    let bar_rect = egui::Rect::from_min_size(bar_rect.min, egui::vec2(width, bar_h));
    ui.allocate_rect(bar_rect, egui::Sense::hover());
    if optical {
        ui.painter().rect_filled(bar_rect, 0.0, scheme.surface);
    }
    let painter = ui.painter().clone();
    let cy = bar_rect.center().y;
    // controlFill(GlassControlModifier.kt:294): LiquidGlass+host → 透明。
    let control_fill = if optical {
        egui::Color32::TRANSPARENT
    } else {
        scheme.surface_container_high
    };
    let mut undo_clicked = false;
    let mut redo_clicked = false;
    let mut prev_clicked = false;
    let mut label_clicked = false;
    let mut scale_keep_clicked = false;
    // WeekNavButton 折算(:867-914): 座 rect 点击域, 经典 32dp 圆底;
    // G10: glasmio 分支 36dp glassControl 圆形玻璃座接真(:903-914),
    // 光学管线复用 glass_control_seat 装配 + SeatFrameExecutor 场景捕获;
    // TintOnly 档(纯 CPU)由 tint_only_pane_shape 色块承担。
    let dark = ui.ctx().global_style().visuals.dark_mode;
    let seat_tier = glass_tier;
    let scheme_copy = *scheme;
    let toolbar_id = ui.scope_id();
    let week_nav = |painter: &egui::Painter,
                    ui: &mut egui::Ui,
                    center: egui::Pos2,
                    icon: &crate::render::icons::Icon,
                    tag: &str,
                    desc: Option<&str>,
                    seat_scale: f32|
     -> bool {
        let seat = action * seat_scale;
        let seat_rect = egui::Rect::from_center_size(center, egui::vec2(seat, seat));
        let id = toolbar_id.with(tag);
        let response = ui.interact(seat_rect, id, egui::Sense::click());
        if let Some(desc) = desc {
            response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, desc));
        }
        // P1-5: 三分支消费 week_nav_form 单点(Glasmio 与 GlassControl 同走
        // 光学座装配, GlassControl 兜底分支在 glasmio 恒真时不可达, 契约保留)。
        if matches!(
            nav_form,
            crate::glass_host::availability::WeekNavForm::Classic
        ) {
            painter.circle_filled(center, 16.0 * seat_scale, control_fill);
        } else if let Some(tier) = seat_tier {
            // 场景快照必须在座自身元素绘制前录(end_pass 清 graphics)。
            let scene = crate::glass_host::dock_frame::scene_capture_shapes(
                ui.ctx(),
                &[ui.layer_id()],
                seat_rect.min,
            );
            let executor = crate::glass_host::seat_frame::SeatFrameExecutor::new(
                ui.ctx().clone(),
                seat_rect,
                seat_scale,
                scheme_copy,
                dark,
                ui.ctx().pixels_per_point(),
                tier,
                scene,
            );
            painter.add(executor.into_shape());
        }
        let icon_side = 20.0 * seat_scale;
        let icon_rect = egui::Rect::from_center_size(center, egui::vec2(icon_side, icon_side));
        let tint = if optical {
            let lift = crate::render::subpage_shell::control_press_lift(ui, &response);
            crate::render::theme::with_alpha(
                scheme.on_surface_variant,
                crate::render::subpage_shell::glass_control_content_alpha(0.5, lift),
            )
        } else {
            scheme.on_surface_variant
        };
        crate::render::icons::paint_icon(painter, icon, icon_rect, tint);
        response.clicked()
    };
    // start 槽(:721-745): 切表按钮 + gap + 历史胶囊。
    let start_x =
        tb::toolbar_action_x(width, decision.inset, left_w, fit_scale, true, true) + bar_rect.min.x;
    let mut x = start_x;
    let switch_center = egui::pos2(x + action * scale / 2.0, cy);
    let switch_clicked = week_nav(
        &painter,
        ui,
        switch_center,
        &crate::render::icons::CALENDAR_MONTH_OUTLINED,
        "schedule_switch_table",
        Some(&resolve_string("schedule_switch_table")),
        scale,
    );
    x += action * scale;
    if history {
        let gap = decision.side.gap * decision.side.scale * fit_scale;
        x += gap;
        // UndoRedoCapsule(:947-1030): 32dp 两半 + 1x14dp 中缝 α0.6,
        // 整胶囊 controlFill 圆底; 各半按自身快照启用, 禁用图标 α0.38。
        // sleepyPopupEnter/Exit(SleepyMotion.kt:49-64): 进退场期间整组按 history_visual_scale
        // 缩放(0.8↔1)、按 history_alpha 淡入淡出; 中心点不变, 只缩尺寸。
        let half = 32.0 * scale * history_visual_scale;
        let capsule = egui::Rect::from_min_size(
            egui::pos2(x, cy - half / 2.0),
            egui::vec2(half * 2.0 + 1.0 * scale, half),
        );
        painter.rect_filled(
            capsule,
            half / 2.0,
            crate::render::theme::with_alpha(
                control_fill,
                control_fill.a() as f32 / 255.0 * history_alpha,
            ),
        );
        let undo_center = egui::pos2(x + half / 2.0, cy);
        let undo_rect = egui::Rect::from_center_size(undo_center, egui::vec2(half, half));
        let undo_response = ui.interact(
            undo_rect,
            ui.scope_id().with("schedule_undo"),
            if history_interactive {
                egui::Sense::click()
            } else {
                egui::Sense::hover()
            },
        );
        undo_response.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::Role::Button,
                has_undo,
                resolve_string("schedule_undo"),
            )
        });
        let undo_tint = crate::render::theme::with_alpha(
            scheme.on_surface_variant,
            (if has_undo { 1.0 } else { 0.38 }) * history_alpha,
        );
        crate::render::icons::paint_icon(
            &painter,
            &crate::render::icons::UNDO_OUTLINED,
            egui::Rect::from_center_size(undo_center, egui::vec2(20.0 * scale, 20.0 * scale)),
            undo_tint,
        );
        if history_interactive && has_undo && undo_response.clicked() {
            undo_clicked = true;
        }
        let divider = crate::render::theme::with_alpha(
            scheme.on_surface_variant,
            crate::theme::mode::alpha::INACTIVE * history_alpha,
        );
        painter.rect_filled(
            egui::Rect::from_min_size(
                egui::pos2(x + half, cy - 7.0 * scale),
                egui::vec2(1.0 * scale, 14.0 * scale),
            ),
            0.0,
            divider,
        );
        let redo_center = egui::pos2(x + half + 1.0 * scale + half / 2.0, cy);
        let redo_rect = egui::Rect::from_center_size(redo_center, egui::vec2(half, half));
        let redo_response = ui.interact(
            redo_rect,
            ui.scope_id().with("schedule_redo"),
            if history_interactive {
                egui::Sense::click()
            } else {
                egui::Sense::hover()
            },
        );
        redo_response.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::Role::Button,
                has_redo,
                resolve_string("schedule_redo"),
            )
        });
        let redo_tint = crate::render::theme::with_alpha(
            scheme.on_surface_variant,
            (if has_redo { 1.0 } else { 0.38 }) * history_alpha,
        );
        crate::render::icons::paint_icon(
            &painter,
            &crate::render::icons::REDO_OUTLINED,
            egui::Rect::from_center_size(redo_center, egui::vec2(20.0 * scale, 20.0 * scale)),
            redo_tint,
        );
        if history_interactive && has_redo && redo_response.clicked() {
            redo_clicked = true;
        }
        // The following Check owns the next slot, including during popup exit.
        // Reserve the same full capsule width as the toolbar budget.
        x += 65.0 * scale;
    }
    // scale_keep 钮(:736-744): 捏合未提交时追加在第 3 位, 图标 Check 无底。
    if scale_uncommitted {
        let gap = decision.side.gap * decision.side.scale * fit_scale;
        x += gap;
        let keep_center = egui::pos2(x + action * scale / 2.0, cy);
        scale_keep_clicked = week_nav(
            &painter,
            ui,
            keep_center,
            &crate::render::icons::CHECK_OUTLINED,
            "schedule_scale_keep",
            Some(&resolve_string("schedule_scale_keep")),
            scale,
        );
    }
    // center 槽(:746-829): 精确水平居中(ScheduleToolbarLayout.kt:88)。
    // 槽内控件固定 dp(WeekNavButton 默认 scale=1, GroupedWeekArrow 32dp),
    // 只有 placeWithLayer 的 fitScale 生效(:100-107), side.scale 不进来。
    let cscale = fit_scale;
    let center_x = tb::toolbar_center_x(width, middle, fit_scale) + bar_rect.min.x;
    let label_text = if grouped {
        number_label.clone()
    } else {
        week_label.clone()
    };
    let mut label_job_format = label_format.clone();
    label_job_format.color = if is_on_actual && !grouped {
        scheme.on_primary_container
    } else {
        scheme.primary
    };
    let label_galley = painter.layout_no_wrap(
        label_text.clone(),
        label_job_format.font_id.clone(),
        label_job_format.color,
    );
    let label_text_w = label_galley.size().x;
    let visible_label = tb::week_visible_label(decision.mode, week);
    let _ = visible_label;
    let mut cx = center_x;
    let center_rect = Rect::from_center_size(
        egui::pos2(center_x + middle * cscale * 0.5, cy),
        egui::vec2(middle * cscale, 32.0 * cscale),
    );
    let capsule_pressed = optical
        && grouped
        && ui.input(|i| {
            i.pointer.primary_down()
                && i.pointer
                    .interact_pos()
                    .is_some_and(|p| center_rect.contains(p))
        });
    let capsule_scale = if optical && grouped {
        crate::render::subpage_shell::schedule_capsule_scale(
            ui,
            ui.scope_id().with("week-capsule"),
            capsule_pressed,
        )
    } else {
        1.0
    };
    let transform = egui::emath::TSTransform {
        scaling: capsule_scale,
        translation: center_rect.center().to_vec2() * (1.0 - capsule_scale),
    };
    let next_clicked = ui
        .with_visual_transform(transform, |ui| {
            if optical && grouped {
                crate::render::subpage_shell::paint_chrome_material(
                    ui,
                    center_rect,
                    scheme,
                    glass_tier,
                    [center_rect.height() * 0.5; 4],
                );
            }
            if grouped {
                // GroupedWeekArrow(:917-931): 32dp 座 20dp 图标无底 + 1x14dp 分隔。
                let arrow = 32.0 * cscale;
                let prev_center = egui::pos2(cx + arrow / 2.0, cy);
                let prev_rect = egui::Rect::from_center_size(prev_center, egui::vec2(arrow, arrow));
                let prev_response = ui.interact(
                    prev_rect,
                    toolbar_id.with("schedule_prev_week_grouped"),
                    egui::Sense::click(),
                );
                crate::render::icons::paint_icon(
                    &painter,
                    &crate::render::icons::CHEVRON_LEFT_OUTLINED,
                    egui::Rect::from_center_size(
                        prev_center,
                        egui::vec2(20.0 * cscale, 20.0 * cscale),
                    ),
                    scheme.on_surface_variant,
                );
                prev_clicked = prev_response.clicked();
                cx += arrow;
                let divider = crate::render::theme::with_alpha(
                    scheme.on_surface_variant,
                    crate::theme::mode::alpha::INACTIVE,
                );
                painter.rect_filled(
                    egui::Rect::from_min_size(
                        egui::pos2(cx, cy - 7.0 * cscale),
                        egui::vec2(1.0 * cscale, 14.0 * cscale),
                    ),
                    0.0,
                    divider,
                );
                cx += 1.0 * cscale;
                // 数字标签(:788-790): groupedLabelWidth x 32dp 点击域。
                let gw = tb::grouped_label_width(label_text_w) * cscale;
                let label_rect = egui::Rect::from_min_size(
                    egui::pos2(cx, cy - 16.0 * cscale),
                    egui::vec2(gw, 32.0 * cscale),
                );
                let label_response = ui.interact(
                    label_rect,
                    toolbar_id.with("schedule_week_label"),
                    egui::Sense::click(),
                );
                label_response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Button, true, week_description.clone())
                });
                painter.galley(
                    label_rect.center() - label_galley.size() / 2.0,
                    label_galley.clone(),
                    label_job_format.color,
                );
                label_clicked = label_response.clicked();
                cx += gw;
                painter.rect_filled(
                    egui::Rect::from_min_size(
                        egui::pos2(cx, cy - 7.0 * cscale),
                        egui::vec2(1.0 * cscale, 14.0 * cscale),
                    ),
                    0.0,
                    divider,
                );
                cx += 1.0 * cscale;
                let next_center = egui::pos2(cx + arrow / 2.0, cy);
                let next_rect = egui::Rect::from_center_size(next_center, egui::vec2(arrow, arrow));
                let next_response = ui.interact(
                    next_rect,
                    toolbar_id.with("schedule_next_week_grouped"),
                    egui::Sense::click(),
                );
                crate::render::icons::paint_icon(
                    &painter,
                    &crate::render::icons::CHEVRON_RIGHT_OUTLINED,
                    egui::Rect::from_center_size(
                        next_center,
                        egui::vec2(20.0 * cscale, 20.0 * cscale),
                    ),
                    scheme.on_surface_variant,
                );
                next_response.clicked()
            } else {
                let gap = 8.0 * cscale;
                let prev_center = egui::pos2(cx + action * cscale / 2.0, cy);
                prev_clicked = week_nav(
                    &painter,
                    ui,
                    prev_center,
                    &crate::render::icons::CHEVRON_LEFT_OUTLINED,
                    "schedule_prev_week",
                    None,
                    cscale,
                );
                cx += action * cscale + gap;
                // Full 标签(:791-799): shapes.medium 12dp 圆角,
                // primaryContainer(实际周)/@0.6(其他), padding h14 v4。
                // ScheduleScreen.kt:756: labelMaxWidth = (maxWidth - actionSize*2 - gap*2).coerceAtLeast(0),
                // maxWidth = 中心槽实占宽度 middle*cscale; 按同一上限截断, 保证右侧次周箭头
                // 始终留在可用宽度内, 不被超长周文案挤出。
                let label_w_natural = label_text_w + 28.0 * cscale;
                let center_slot_w = middle * cscale;
                let label_max_w = tb::week_label_max_width(center_slot_w, action * cscale, gap);
                let label_w = label_w_natural.min(label_max_w);
                let label_h = label_galley.size().y + 8.0 * cscale;
                let label_rect = egui::Rect::from_min_size(
                    egui::pos2(cx, cy - label_h / 2.0),
                    egui::vec2(label_w, label_h),
                );
                let label_bg = if is_on_actual {
                    scheme.primary_container
                } else {
                    crate::render::theme::with_alpha(
                        scheme.primary_container,
                        crate::theme::mode::alpha::INACTIVE,
                    )
                };
                painter.rect_filled(
                    label_rect,
                    crate::theme::shape::corner_radius(crate::theme::shape::ShapeToken::Medium)
                        * cscale,
                    label_bg,
                );
                let label_response = ui.interact(
                    label_rect,
                    toolbar_id.with("schedule_week_label"),
                    egui::Sense::click(),
                );
                label_response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Button, true, week_description.clone())
                });
                painter.galley(
                    label_rect.center() - label_galley.size() / 2.0,
                    label_galley.clone(),
                    label_job_format.color,
                );
                label_clicked = label_response.clicked();
                cx += label_w + gap;
                let next_center = egui::pos2(cx + action * cscale / 2.0, cy);
                week_nav(
                    &painter,
                    ui,
                    next_center,
                    &crate::render::icons::CHEVRON_RIGHT_OUTLINED,
                    "schedule_next_week",
                    None,
                    cscale,
                )
            }
        })
        .inner;
    // end 槽(:838-852): 加课 + gap + 分享, 右缘锚放(:95-104 LTR)。
    let end_x = tb::toolbar_action_x(width, decision.inset, right_w, fit_scale, false, true)
        + bar_rect.min.x;
    let add_center = egui::pos2(end_x + action * scale / 2.0, cy);
    let add_clicked = week_nav(
        &painter,
        ui,
        add_center,
        &crate::render::icons::ADD_OUTLINED,
        "schedule_add_course",
        Some(&resolve_string("schedule_add_course")),
        scale,
    );
    let gap = decision.side.gap * decision.side.scale * fit_scale;
    let share_center = egui::pos2(end_x + action * scale + gap + action * scale / 2.0, cy);
    let share_clicked = week_nav(
        &painter,
        ui,
        share_center,
        &crate::render::icons::IOS_SHARE_OUTLINED,
        "schedule_share",
        Some(&resolve_string("schedule_share_table")),
        scale,
    );

    ui.spacing_mut().item_spacing.y = saved_spacing_y;
    ScheduleTopbarClicks {
        undo: undo_clicked,
        redo: redo_clicked,
        scale_keep: scale_keep_clicked,
        switch_table: switch_clicked,
        add_course: add_clicked,
        share: share_clicked,
        prev_week: prev_clicked,
        next_week: next_clicked,
        label: label_clicked,
    }
}

#[cfg(test)]
mod chip_overflow_tests {
    use super::chip_overflows;

    /// G07-040: 自然宽度未超出可用宽度(含容差)时不退化, 显示完整"共 N 门"文案。
    #[test]
    fn fits_within_available_width_does_not_overflow() {
        assert!(!chip_overflows(40.0, 60.0));
        // 恰好等于容差边界(+0.5)仍判定不换行。
        assert!(!chip_overflows(60.5, 60.0));
    }

    /// G07-040: 自然宽度超出可用宽度(含容差)时退化为纯数字, 等价安卓 lineCount>1。
    #[test]
    fn exceeds_available_width_overflows() {
        assert!(chip_overflows(60.51, 60.0));
        assert!(chip_overflows(120.0, 60.0));
    }
}

#[cfg(test)]
mod course_card_fg_tests {
    use super::*;
    use crate::screens::schedule::float_drag::DragDimTarget;
    use egui::{Pos2, Shape};

    const LIGHT_YELLOW_ARGB: u32 = 0xFFFF_F59D;

    fn light_course(id: i64) -> Course {
        Course {
            id,
            table_id: 1,
            course_name: "测试".to_owned(),
            day: 1,
            start_node: 1,
            step: 2,
            start_week: 1,
            end_week: 20,
            group_id: format!("g{id}"),
            ..Course::default()
        }
    }

    /// 渲一张卡, 收集画出的文字 fallback_color(painter.galley 的第三参,
    /// 对应 TextShape::fallback_color, 即我们传入的 fg/sub_color)。
    fn painted_text_colors(course: &Course, env: &SchedulePageEnv, is_grey: bool) -> Vec<Color32> {
        let scheme = crate::theme::palette::light_scheme();
        let style = ScheduleCardStyle::default();
        let ctx = egui::Context::default();
        crate::theme::fonts::install_fonts(&ctx);
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(200.0, 200.0))),
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            let card_rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(100.0, 60.0));
            paint_course_card(
                ui.painter(),
                &scheme,
                card_rect,
                course,
                LIGHT_YELLOW_ARGB,
                env,
                &style,
                is_grey,
                false,
                None,
            );
        });
        out.textures_delta.clear();
        out.shapes
            .iter()
            .filter_map(|s| match &s.shape {
                Shape::Text(t) => Some(t.fallback_color),
                _ => None,
            })
            .collect()
    }

    // CourseTableView.kt:1738/1752-1753: 灰日只降底透明度, fg 仍按原始
    // 不透明底色判亮度 — 浅色课卡(0xFFFFF59D)灰日下文字仍应是深色, 不是白字。
    #[test]
    fn grey_day_keeps_dark_text_for_light_course_color() {
        let course = light_course(1);
        let env = SchedulePageEnv::default();
        let colors = painted_text_colors(&course, &env, true);
        assert!(!colors.is_empty(), "应画出文字");
        assert!(
            colors.iter().all(|c| *c != Color32::WHITE),
            "浅色课卡灰日不应翻成白字: {colors:?}"
        );
    }

    // CourseTableView.kt:2474-2476: 拖拽置灰同理, fg 按原始不透明底色判亮度。
    #[test]
    fn drag_dimmed_keeps_dark_text_for_light_course_color() {
        let course = light_course(1);
        let env = SchedulePageEnv {
            drag_dim: Some(DragDimTarget {
                course_id: course.id,
                day: course.day,
                start_node: course.start_node,
                end_node: course.start_node + course.step.max(1) - 1,
            }),
            ..SchedulePageEnv::default()
        };
        let colors = painted_text_colors(&course, &env, false);
        assert!(!colors.is_empty(), "应画出文字");
        assert!(
            colors.iter().all(|c| *c != Color32::WHITE),
            "浅色课卡拖拽置灰不应翻成白字: {colors:?}"
        );
    }
}

#[cfg(test)]
mod multiply_alpha_tests {
    use egui::Color32;

    // multiply_alpha 必须等价 Color32::gamma_multiply, 不能先取 r()/g()/b()
    // (已预乘透明度的字节)再套 from_rgba_unmultiplied 重复相乘。
    #[test]
    fn multiply_alpha_matches_gamma_multiply_for_translucent_input() {
        let translucent = Color32::from_rgba_unmultiplied(0xFF, 0xF5, 0x9D, 0x60);
        let factor = 0.38_f32;
        assert_eq!(
            crate::render::theme::multiply_alpha(translucent, factor),
            translucent.gamma_multiply(factor)
        );
    }
}

#[cfg(test)]
mod fold_cut_polygon_tests {
    use super::fold_cut_polygon;
    use egui::{Pos2, Rect};

    fn rect() -> Rect {
        Rect::from_min_size(Pos2::new(10.0, 20.0), egui::vec2(120.0, 80.0))
    }

    fn has_point_near(points: &[Pos2], target: Pos2, eps: f32) -> bool {
        points.iter().any(|p| (*p - target).length() <= eps)
    }

    /// 凸性断言: 相邻边叉积应同号(容许 1e-3 判零), 供多条测试复用。
    fn assert_convex(points: &[Pos2]) {
        let n = points.len();
        assert!(n >= 3, "多边形应至少有三个顶点, 实际点集: {points:?}");
        let mut sign = 0.0_f32;
        for i in 0..n {
            let a = points[i];
            let b = points[(i + 1) % n];
            let c = points[(i + 2) % n];
            let ab = b - a;
            let bc = c - b;
            let cross = ab.x * bc.y - ab.y * bc.x;
            if cross.abs() <= 1e-3 {
                continue;
            }
            if sign == 0.0 {
                sign = cross.signum();
            } else {
                assert!(
                    cross.signum() == sign,
                    "顶点 {i} 处叉积符号应与其余顶点一致, 多边形应保持凸, 实际点集: {points:?}"
                );
            }
        }
    }

    /// 圆角小于裁角时, 折痕两端点 (right-f,top) 与 (right,top+f) 都应是
    /// 多边形上的真实顶点(来自跨界边的插值交点), 误差 0.01。
    #[test]
    fn fold_endpoints_are_on_polygon_when_corner_less_than_cut() {
        let rect = rect();
        let corner = 6.0;
        let cut = 20.0;
        let poly = fold_cut_polygon(rect, corner, cut);
        let p1 = Pos2::new(rect.right() - cut, rect.top());
        let p2 = Pos2::new(rect.right(), rect.top() + cut);
        assert!(
            has_point_near(&poly, p1, 0.01),
            "折痕起点 {p1:?} 应在多边形上, 实际点集: {poly:?}"
        );
        assert!(
            has_point_near(&poly, p2, 0.01),
            "折痕终点 {p2:?} 应在多边形上, 实际点集: {poly:?}"
        );
        assert_convex(&poly);
    }

    /// corner < cut 但数值更大的一组参数(修复前在此组参数下会反折, 不是
    /// 凸多边形; 修复后保持凸): 补这一条是因为 corner=6/cut=20 与
    /// corner=24/cut=6 这两组在修复前的旧算法下本就是凸的, 测不出提交
    /// 4357f49 修的问题。
    #[test]
    fn polygon_stays_convex_for_corner40_cut44() {
        let rect = rect();
        let corner = 40.0;
        let cut = 44.0;
        assert!(corner + cut <= rect.width());
        let poly = fold_cut_polygon(rect, corner, cut);
        assert_convex(&poly);
    }

    /// 圆角大于裁角时, 所有顶点都应满足折痕半平面(不反折), 且都落在原矩形内
    /// (裁剪只会削去角, 不会越出矩形边界)。
    #[test]
    fn all_points_satisfy_halfplane_and_stay_inside_rect_when_corner_exceeds_cut() {
        let rect = rect();
        let corner = 24.0;
        let cut = 6.0;
        let poly = fold_cut_polygon(rect, corner, cut);
        assert!(poly.len() > 4, "裁角多边形顶点数应远超矩形四角");
        let right = rect.right();
        let top = rect.top();
        for p in &poly {
            let score = (p.x - (right - cut)) - (p.y - top);
            assert!(
                score <= 1e-3,
                "顶点 {p:?} 应满足折痕半平面(score={score}), 不应反折"
            );
            assert!(
                rect.expand(0.01).contains(*p),
                "顶点 {p:?} 应落在原矩形内(容差 0.01)"
            );
        }
        assert_convex(&poly);
    }

    /// 圆角与裁角之和超过矩形宽度时, 多边形仍应保持凸(相邻边叉积同号,
    /// 容许 1e-3)。
    #[test]
    fn polygon_stays_convex_when_corner_plus_cut_exceeds_width() {
        let rect = rect();
        let corner = 70.0;
        let cut = 70.0;
        assert!(corner + cut > rect.width());
        let poly = fold_cut_polygon(rect, corner, cut);
        assert!(poly.len() >= 3, "退化输入也应产出至少三点的多边形");
        assert_convex(&poly);
    }
}

#[cfg(test)]
mod course_card_text_placement_tests {
    use crate::render::grid_card_text_layout::tops;
    use sleepy_core::prefs::grid_text::GridCardTextSpec;

    #[test]
    fn default_placement_centers_the_name_and_pins_the_sub_line_to_the_bottom() {
        let spec = GridCardTextSpec::default();
        for (height, name_h, sub_h) in [(60.0, 13.0, 11.0), (100.0, 26.0, 22.0), (60.0, 26.0, 22.0)]
        {
            let placed = tops(height, name_h, sub_h, spec.name.y, spec.sub.y);
            assert_eq!((height - name_h - sub_h) / 2.0, placed.name);
            assert_eq!(height - sub_h, placed.sub);
        }
    }

    #[test]
    fn default_placement_without_sub_line_centers_the_name() {
        let spec = GridCardTextSpec::default();
        let placed = tops(60.0, 26.0, 0.0, spec.name.y, 1.0);
        assert_eq!((60.0 - 26.0) / 2.0, placed.name);
    }
}
