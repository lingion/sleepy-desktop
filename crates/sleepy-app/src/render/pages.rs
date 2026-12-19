//! render-1 义务8: 壳层页面绘制面(今日页/课表页/管理 tab)与子页覆盖内容。
//! 只消费已锁模型与基线文案真源(strings.xml zh, 行号注明), 不做决策重写:
//! - 今日页 = screens/today/model 视图模型 + TodayCourseCard 字段序;
//! - 课表页 = screens/schedule/grid 已锁几何(槽位/餐带/行列宽/行高链);
//! - 管理 tab = 基线 ManagementPage.kt 结构与 strings.xml 文案;
//!   主题色一律取 WakeUpColorScheme 角色, 课程底色由宿主注入 color_of
//!   (course_color 取色层归 theme 批), 本层不复制取色算法。

use crate::render::strings::resolve_string;
use chrono::{Datelike, NaiveDateTime};
use egui::{Align2, Color32, FontId, Rect, Sense, Ui, Vec2};
use sleepy_core::model::{Course, TimeTable};
use sleepy_core::time_table::time_slots_for;

use crate::screens::schedule::grid::{
    col_gap_scaled_dp, column_width_dp, day_head_corner_dp, day_head_height_dp,
    detect_display_row_indexes, fit_row_height_dp, grid_padding_dp, meal_gap_extra_dp,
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
        None => (
            MANAGE_NO_TABLE.to_string(),
            MANAGE_NO_TABLE_HINT.to_string(),
        ),
    }
}

/// 今日空态文案(EmptyToday, TodayScreen.kt:505-535 + strings.xml)。
pub fn today_empty_message(state: EmptyState) -> (&'static str, Option<&'static str>) {
    match state {
        EmptyState::NoCourseToday => (TODAY_NO_COURSE, None),
        EmptyState::SemesterNotStarted => (
            semester_status_label(crate::desktop::reminder::SemesterStatus::BeforeStart),
            Some(TODAY_SEMESTER_OUT_HINT),
        ),
        EmptyState::SemesterEnded => (
            semester_status_label(crate::desktop::reminder::SemesterStatus::AfterEnd),
            Some(TODAY_SEMESTER_OUT_HINT),
        ),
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
                                    egui::Button::new(crate::screens::today::model::BACK_TO_TODAY)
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
        }
    }
}

/// 课卡样式决议(基线 CourseCard 入参, AppPrefs 决议归宿主注入):
/// sub_info = "room"/"teacher"/其余空; holiday_style = "strikethrough" 灰日画线。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScheduleCardStyle {
    pub sub_info: String,
    pub holiday_style: String,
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

/// 时间列宽(基线 CourseTableView.kt:343-374 timeW): three_line 走 threeLineWidthDp(全部行,
/// 悬挂量), 其余走 legacyTimeWidthDp(不传 centerTime, 对齐方式不改列宽; 隐藏时间时取全部行的
/// 最长标签, 否则取非占位行的 dash 轴列宽), 都不小于 46 x scale。行取网格实际画出的行(安卓
/// renderSlots)。墨迹宽按基准字号实测(PeriodHeaderCellContent.kt:31-40: 时间 11 x scale, 标签
/// 12 x scale SemiBold, 桌面对应 medium_family); 安卓 measure().size 是整数 px, 这里同样换成
/// 设备像素后向上取整。字号与课程块文字一样按点取, 不另乘 font_scale。
fn period_header_time_width_dp(
    painter: &egui::Painter,
    slots: &[sleepy_core::time_table::TimeSlot],
    env: &SchedulePageEnv,
) -> f32 {
    use crate::render::measure::{PainterMeasurer, TextMeasurer};
    use crate::screens::schedule::header::{
        header_label_text, legacy_time_width_dp, three_line_width_dp, LegacyDashRowInk,
        PeriodHeaderMetrics, BASE_LABEL_SP, BASE_TIME_SP, MAX_LABEL_SP,
    };
    let time_m = PainterMeasurer::new(painter, egui::FontFamily::Proportional);
    let label_m = PainterMeasurer::new(painter, crate::theme::fonts::medium_family());
    let time_size = BASE_TIME_SP * env.scale;
    let label_size = BASE_LABEL_SP * env.scale;
    let time_px = |text: &str| (time_m.text_width(text, time_size) * env.density).ceil();
    let label_px = |slot: &sleepy_core::time_table::TimeSlot| {
        let text = header_label_text(
            slot.node_start,
            slot.node_end,
            env.header_style,
            env.header_show_x,
        );
        (label_m.text_width(&text, label_size) * env.density).ceil()
    };
    let width = if env.header_layout == "three_line" {
        let rows: Vec<PeriodHeaderMetrics> = slots
            .iter()
            .map(|slot| PeriodHeaderMetrics {
                start_width: time_px(&slot.display_start),
                end_width: time_px(&slot.display_end),
                label_width: label_px(slot),
                show_x: env.header_show_x && slot.node_start == slot.node_end,
            })
            .collect();
        // threeLineWidthDp 的 targetLabelSp 默认 16, 即自适应标签字号上限。
        three_line_width_dp(
            &rows,
            env.header_hanging,
            MAX_LABEL_SP,
            env.scale,
            env.density,
        )
    } else {
        let rows: Vec<LegacyDashRowInk> = slots
            .iter()
            .filter(|slot| !slot.is_placeholder())
            .map(|slot| LegacyDashRowInk {
                label_px: label_px(slot),
                time_left_px: time_px(&slot.display_start),
                dash_px: time_px("-"),
                time_right_px: time_px(&slot.display_end),
                label_height_px: 0.0,
                time_height_px: 0.0,
            })
            .collect();
        let label_widths: Vec<f32> = slots.iter().map(label_px).collect();
        legacy_time_width_dp(
            &label_widths,
            &rows,
            env.scale,
            env.density,
            env.header_hide_time,
            false,
        )
    };
    width.max(min_time_width_dp(env.scale))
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
    let head_h = day_head_height_dp(env.scale, false);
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
    // 圆角仍为 0, 安卓 :395 gridBgShape(shapes.large)的圆角没有跟进。
    painter.rect_filled(rect, 0.0, scheme.surface_container_high);
    let body_left = rect.left() + pad;
    let body_top = rect.top() + pad;

    // 日头(CourseTableView.kt:1835-1838)。
    let head_corner = day_head_corner_dp(env.scale, env.corner_ratio);
    for (index, dow) in visible_days.iter().enumerate() {
        let x = body_left + time_w + gap_w * (index as f32 + 1.0) + day_w * index as f32;
        let head_rect = Rect::from_min_size(egui::pos2(x, body_top), Vec2::new(day_w, head_h));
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
    for (row_index, slot) in visible.slots.iter().enumerate() {
        // 标签行顶取课程卡同一套行坐标(基线 CourseTableView.kt:1099 offset(y = yOfRows(i))):
        // 不另设游标逐行累加, 否则每行比卡片网格多走 gapH, 越往下偏得越多。
        let row_top = body_y0 + geometry.y_of_rows(row_index as f32, row_h, band);
        painter.text(
            egui::pos2(body_left, row_top + 2.0),
            Align2::LEFT_TOP,
            &slot.display_start,
            FontId::proportional(11.0 * env.scale),
            scheme.on_surface_variant,
        );
        // 长课间带不画任何东西(基线 CourseTableView.kt:1057 起只在 showSeparators 打开时给竖线
        // 断段、画带上缘横线, 没有对带区的填充; 桌面没有分隔线), 带里露出网格底色。
    }

    // 义务 13 接缝: 逐卡命中矩形(本地域, 供宿主长按浮起入口)。
    let mut card_hits: Vec<(Course, Rect)> = Vec::new();
    for (index, dow) in visible_days.iter().enumerate() {
        let col_x = cols_left + (day_w + gap_w) * index as f32;
        // 修复轮 P1-1: grid_day_lanes 是单日语义(merge_overlapping 不看 day),
        // 每列必须先过滤当日课程再调, 否则跨天同节次课被并簇错成半宽
        // (基线 CourseTableView.kt:2365-2394 按列冲突簇消费)。
        let day_courses: Vec<Course> = courses.iter().filter(|c| c.day == *dow).cloned().collect();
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
    paint_course_card_contents(
        painter,
        scheme,
        card_rect,
        course,
        bg,
        env,
        style,
        is_grey,
        palette_dark,
    );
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
    let fg = if is_grey {
        with_alpha(fg, alpha::INACTIVE)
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
                lines.push(crate::widgets::text::ellipsize_by(measure, rest, max_w));
                return lines;
            }
            if fit >= rest.len() {
                lines.push(rest.to_string());
                return lines;
            }
            if lines.len() + 1 == max_lines {
                lines.push(crate::widgets::text::ellipsize_by(measure, rest, max_w));
                return lines;
            }
            lines.push(rest[..fit].to_string());
            rest = &rest[fit..];
        }
        lines
    };

    let paint_lines =
        |lines: &[String], font: &FontId, color: Color32, line_h: f32, center: egui::Pos2| {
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
                // 居中只做一次(基线 textAlign = Center: 无副信息课名 CourseTableView.kt:1780,
                // 有副信息课名 :1803 与副信息 :1818; 三处都经这个 paint_lines):
                // 行保持左对齐排版(galley 原点在行左缘), 落笔点减半个行宽。
                // 再设 halign Center 会让 epaint 把行摆成以原点为中心, 叠加后左移半个行宽。
                let galley = painter.layout_job(job);
                painter.galley(
                    egui::pos2(center.x - galley.size().x / 2.0, y),
                    galley,
                    color,
                );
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
    if sub_text.is_empty() {
        let max_lines = lines_fitting_height(name_line_h, content.height()).min(6);
        let lines = wrap_lines(&name, content.width(), max_lines);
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
        let sub_max = lines_fitting_height(sub_line_h, content.height()).min(2);
        let sub_lines: Vec<String> = {
            let mut lines = Vec::new();
            let mut rest = sub_text.as_str();
            while !rest.is_empty() && lines.len() < sub_max {
                let mut fit = 0usize;
                for (i, ch) in rest.char_indices() {
                    if sub_measure(&rest[..i + ch.len_utf8()]) > content.width() {
                        break;
                    }
                    fit = i + ch.len_utf8();
                }
                if fit == 0 || (fit < rest.len() && lines.len() + 1 == sub_max) {
                    lines.push(crate::widgets::text::ellipsize_by(
                        sub_measure,
                        rest,
                        content.width(),
                    ));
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
            egui::pos2(
                content.right(),
                (content.bottom() - sub_h).max(content.top()),
            ),
        );
        let max_lines = lines_fitting_height(name_line_h, name_area.height()).min(6);
        let lines = wrap_lines(&name, name_area.width(), max_lines);
        paint_lines(&lines, &name_font, fg, name_line_h, name_area.center());
        let sub_center = egui::pos2(content.center().x, content.bottom() - sub_h / 2.0);
        paint_lines(&sub_lines, &sub_font, sub_color, sub_line_h, sub_center);
    }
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
const VIEW_ALL_MIN_HEIGHT: f32 = 48.0;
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
            MANAGE_VIEW_ALL.to_owned(),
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
                if ui
                    .interact(button, ui.scope_id().with("view_all"), Sense::click())
                    .clicked()
                {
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
///   玻璃 lens 折射/拖拽动效为平台面(既有玻璃档折算先例), 本结构层锁轨道/thumb/字色。
///   返回被点选的视图(宿主只改会话态)。
pub fn show_view_switcher(
    ui: &mut Ui,
    scheme: &crate::theme::palette::WakeUpColorScheme,
    selected: crate::screens::schedule::topbar::ViewMode,
    optical: bool,
) -> Option<crate::screens::schedule::topbar::ViewMode> {
    use crate::screens::schedule::topbar::ViewMode;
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
            let lens_inset = if optical { 2.0 } else { 0.0 };
            let thumb_w = (pitch - lens_inset * 2.0).max(0.0);
            let thumb_x = inner.min.x + selected_index as f32 * pitch + (pitch - thumb_w) / 2.0;
            let thumb_rect = Rect::from_min_size(
                egui::pos2(thumb_x, inner.min.y),
                Vec2::new(thumb_w, inner.height()),
            );
            let thumb_r = if optical {
                (thumb_rect.height() / 2.0) as u8
            } else {
                12
            };
            ui.painter()
                .rect_filled(thumb_rect, thumb_r, scheme.secondary_container);
            for (index, (mode, key)) in options.iter().enumerate() {
                let seg_rect = Rect::from_min_size(
                    egui::pos2(inner.min.x + index as f32 * pitch, inner.min.y),
                    Vec2::new(pitch, inner.height()),
                );
                let response = ui.interact(
                    seg_rect,
                    ui.scope_id().with(("view_segment", index)),
                    Sense::click(),
                );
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
                let galley = ui
                    .painter()
                    .layout_job(egui::text::LayoutJob::single_section(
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

/// 日头文案(:2331): localizedDay + today_suffix + "·dateStr"。
fn week_day_header(day: i32, is_today: bool, date_str: Option<&str>) -> String {
    let mut text = day_name(day);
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

    // 日期(13×scale sp, dayLabel)。
    let day_g = week_galley(
        ui,
        &day_name(day),
        WeekTextStyle {
            size: 13.0 * scale,
            line: 18.0 * scale,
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
        let g = week_galley(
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
            (inner_w - 14.0 * scale).max(0.0),
        );
        // 换行退化纯数字(:2107-2111): 宽度不足换行 → 只显数字。
        let g = if g.size().x > (inner_w - 14.0 * scale).max(0.0) + 0.5 {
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
            g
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
