//! render-1 义务8: 壳层页面绘制面(今日页/课表页/管理 tab)与子页覆盖内容。
//! 只消费已锁模型与基线文案真源(strings.xml zh, 行号注明), 不做决策重写:
//! - 今日页 = screens/today/model 视图模型 + TodayCourseCard 字段序;
//! - 课表页 = screens/schedule/grid 已锁几何(槽位/餐带/行列宽/行高链);
//! - 管理 tab = 基线 ManagementPage.kt 结构与 strings.xml 文案;
//! 主题色一律取 WakeUpColorScheme 角色, 课程底色由宿主注入 color_of
//! (course_color 取色层归 theme 批), 本层不复制取色算法。

use chrono::NaiveDateTime;
use egui::{Align2, Color32, FontId, Rect, Sense, Ui, Vec2};
use sleepy_core::model::{Course, TimeTable};
use sleepy_core::time_table::time_slots_for;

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

/// 今日页整页绘制(CompactTodayPane 结构: header → 空态/分段头 → 卡片)。
pub fn show_today_page(
    ui: &mut Ui,
    scheme: &crate::theme::palette::WakeUpColorScheme,
    model: &TodayViewModel,
    now: NaiveDateTime,
    color_of: impl Fn(&Course) -> u32,
) -> Option<TodayPageAction> {
    let header = today_header(model);
    let ongoing = ongoing_course_ids(model, now);
    let mut action = None;
    egui::ScrollArea::vertical().show(ui, |ui| {
        egui::Frame::new()
            .inner_margin(egui::Margin { left: 16, right: 16, top: 12, bottom: 12 })
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 12.0;
                    // TodayHeader: 标题 headlineMedium + 日期/星期 + 周次与课数 chip。
                    label(ui, &header.title, 24.0, scheme.on_background);
                    let mut line = header.date_text.clone();
                    if !header.day_name.is_empty() {
                        line = format!("{line} · {}", header.day_name);
                    }
                    label(ui, &line, 12.0, scheme.on_surface_variant);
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
                                if let Some(clicked) = today_card(ui, scheme, course, model, &ongoing, &color_of) {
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
                                                    ui, scheme, course, model, &ongoing, &color_of,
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
    color_of: &impl Fn(&Course) -> u32,
) -> Option<i64> {
    let card = course_card(course, model.time_json.as_deref());
    let argb = color_of(course);
    let fill = Color32::from_rgba_unmultiplied(
        ((argb >> 16) & 0xFF) as u8,
        ((argb >> 8) & 0xFF) as u8,
        (argb & 0xFF) as u8,
        crate::widgets::grid_card::card_alpha(false, false) as u8,
    );
    let response = egui::Frame::new()
        .fill(fill)
        .corner_radius(16.0)
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.allocate_ui_with_layout(
                    Vec2::new(76.0, 0.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        label(ui, &card.node_text, 15.0, scheme.on_surface);
                        if let Some(time) = &card.time_text {
                            label(ui, time, 10.0, scheme.on_surface_variant);
                        }
                    },
                );
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    label(ui, &card.name, 15.0, scheme.on_surface);
                    if let Some(meta) = &card.meta_text {
                        label(ui, meta, 11.0, scheme.on_surface_variant);
                    }
                });
            });
        })
        .response;
    let rect = response.rect;
    if ongoing.contains(&course.id) {
        ui.painter().rect_stroke(
            rect,
            16.0,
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
        }
    }
}

/// 周网格页(基线 CourseTableView 几何消费): 表头日名 + 时间列 + 课程卡。
/// visible_days 为空时不画任何天列(无课表态)。
pub fn show_schedule_page(
    ui: &mut Ui,
    scheme: &crate::theme::palette::WakeUpColorScheme,
    courses: &[Course],
    time_json: Option<&str>,
    visible_days: &[i32],
    env: &SchedulePageEnv,
    color_of: impl Fn(&Course) -> u32,
) {
    if visible_days.is_empty() {
        return;
    }
    let Some(json) = time_json else { return };
    let all_slots = time_slots_for(json);
    if all_slots.is_empty() {
        return;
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
        return;
    }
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
    let row_h = fit_row_height_dp(avail, Some(&weights), visible.slots.len(), env.scale);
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
            let card_rect = Rect::from_min_max(
                egui::pos2(x0, y0),
                egui::pos2(x0 + lane.lane_width_fraction * day_w, y1.max(y0 + 8.0)),
            );
            let argb = color_of(&lane.course);
            let fill = Color32::from_rgba_unmultiplied(
                ((argb >> 16) & 0xFF) as u8,
                ((argb >> 8) & 0xFF) as u8,
                (argb & 0xFF) as u8,
                crate::widgets::grid_card::card_alpha(false, false) as u8,
            );
            painter.rect_filled(card_rect, 12.0 * env.scale * env.corner_ratio, fill);
            let name = crate::widgets::text::display_name(&lane.course, env.use_alias);
            let chars = ((card_rect.width() / (12.0 * env.scale)).floor() as usize).max(1);
            let line1: String = name.chars().take(chars).collect();
            painter.text(
                card_rect.left_top() + Vec2::new(4.0, 4.0),
                Align2::LEFT_TOP,
                line1,
                FontId::proportional(12.0 * env.scale),
                scheme.on_surface,
            );
        }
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