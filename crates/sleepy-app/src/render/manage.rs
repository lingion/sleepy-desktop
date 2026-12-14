//! render-1 义务4: screens-3 管理页族绘制接线(courses/tables/periods/edit_table)。
//! 决策唯一真源 = screens/manage 已锁模型, 本文件只做像素折算与绘制。
//! 基线视觉证据(冻结 b356e2349):
//! - CourseListScreen.kt:78-122: 空态 bodyLarge onSurfaceVariant 居中;
//!   列表 pad start/end16 top+8 bottom+24, spacedBy 12;
//! - :95-135 课程组卡: clip(LiquidGlass FlClashGlassShape(26) : large 16),
//!   bg surfaceContainer, pad 16, spacedBy 8; 标题 titleMedium SemiBold
//!   ifBlank 课程详情; 共享师/室时组级 MetaRow; labelSmall "N个上课安排";
//!   行 gap shared?2:8, 非共享时每行下挂 start16 缩进师/室;
//! - :136-186 MetaRow: 图标 14dp onSurfaceVariant + 6dp + bodySmall onSurface;
//!   ArrangementRow: 图标 12dp + 4dp + "dayLabel · course_week_range";
//! - AllTablesScreen.kt:126-287: 卡片 clip 26/16, pad 14, 当前行 primaryContainer
//!   否则 surfaceContainer; 标题 titleSmall SemiBold maxLines2;
//!   副标题当前 "当前课表 · 第N周" / 其余 "开始日期: X"(bodySmall);
//!   配色配对 :186-190 当前 onPrimaryContainer / 副标题 alpha highContent(0.8),
//!   非当前 onSurface / onSurfaceVariant; 徽标当前 CheckCircle 否则 outlineVariant 方块;
//!   卡头宽度档位 :148-163: actionsWidth=GlassControlLayout.touchTarget(48)*3,
//!   minTitle = min(实测宽, titleStyle.fontSize*4);
//!   regularHeaderFits = maxWidth >= 24+12+minTitle+actions;
//!   markerSize = fits?24:20; titleGap = fits?12:8;
//!   actionsBelow = maxWidth < marker+gap+minTitle+actions;
//!   创建时间 :273-287 bodySmall pad(start=marker+gap, top=4), "导入于 X";
//! - PeriodTablesScreen.kt:136-176: 行 clip 26/16, bg surfaceContainer,
//!   pad cardInset 16; 标题 itemStyle Medium, 副标题 descriptionStyle onSurfaceVariant,
//!   trailing 编辑/复制图标间距 xs8;
//! - EditTableScreen 表单行序与文案归模型 edit_table.rs, 本层按字段画行。

use egui::Color32;
use sleepy_core::model::{Course, PeriodTable, TimeTable};
use sleepy_core::time_table::TimeSlotRow;
use sleepy_core::prefs::store::UiStyle;

use crate::screens::manage::courses::CourseGroup;
use crate::screens::manage::edit_table::{EditTableForm, SchedulePolicy};
use crate::screens::manage::periods::period_bound_subtitle;
use crate::screens::manage::tables::jw_update_entry_visible;
use crate::screens::today::model::{short_node_string, DAY_NAMES};
use crate::render::measure::TextMeasurer as _;
use crate::theme::mode::alpha;
use crate::theme::palette::WakeUpColorScheme;
use crate::theme::shape::{corner_radius, ShapeToken};
use crate::theme::type_scale::{text_format, TypeToken};

/// 课程/作息卡 LiquidGlass 形状 FlClashGlassShape(26f)。
pub const LIQUID_CARD_CORNER_DP: f32 = 26.0;
/// GlassControlLayout.touchTarget(GlassButtons.kt:62)。
pub const ACTION_TOUCH_TARGET_DP: f32 = 48.0;
/// AllTablesScreen 三个动作的目标宽之和。
pub const TABLE_ACTIONS_WIDTH_DP: f32 = ACTION_TOUCH_TARGET_DP * 3.0;
/// 列表内容内边距 16 / 卡片间距 12。
pub const LIST_INSET_DP: f32 = 16.0;
pub const LIST_GAP_DP: f32 = 12.0;
/// 课表卡内边距 14。
pub const TABLE_CARD_INSET_DP: f32 = 14.0;
/// 课程组卡内边距 16。
pub const GROUP_CARD_INSET_DP: f32 = 16.0;

/// group.name.ifBlank { course_detail_title }(CourseListScreen.kt:105)。
pub fn group_title_text(name: &str) -> String {
    if sleepy_core::format::kotlin_is_blank(name) {
        "课程详情".to_string() // strings.xml:266 course_detail_title
    } else {
        name.to_string()
    }
}

/// 课程组卡/作息行圆角: LiquidGlass 26, classic large 16。
pub fn course_card_corner(style: UiStyle) -> f32 {
    match style {
        UiStyle::LiquidGlass => LIQUID_CARD_CORNER_DP,
        UiStyle::Classic => corner_radius(ShapeToken::Large),
    }
}

/// 作息行同一形状单点(PeriodTablesScreen.kt:164-165)。
pub fn period_row_corner(style: UiStyle) -> f32 {
    course_card_corner(style)
}

/// dayLabel · course_week_range(CourseListScreen.kt:169-186)。
/// day 越界回退 day_short_1(基线 else 分支), week range 走 strings.xml:765。
pub fn arrangement_label(course: &Course) -> String {
    let index = if (1..=7).contains(&course.day) { (course.day - 1) as usize } else { 0 };
    format!(
        "{} · {} ({}-{}周)",
        DAY_NAMES[index],
        short_node_string(course),
        course.start_week,
        course.end_week
    )
}

/// 课表卡三段配色(AllTablesScreen.kt:145-190)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TableCardColors {
    pub background: Color32,
    pub title: Color32,
    pub subtitle: Color32,
    pub action_tint: Color32,
}

/// 当前行 primaryContainer 配对 onPrimaryContainer(副标题 highContent 0.8,动作同主色);
/// 非当前行 surfaceContainer 配对 onSurface / onSurfaceVariant。
pub fn table_card_colors(scheme: &WakeUpColorScheme, is_current: bool) -> TableCardColors {
    if is_current {
        let on = scheme.on_primary_container;
        let rgba = on.to_srgba_unmultiplied();
        let subtitle = Color32::from_rgba_unmultiplied(
            rgba[0],
            rgba[1],
            rgba[2],
            (alpha::HIGH_CONTENT * 255.0).round() as u8,
        );
        TableCardColors {
            background: scheme.primary_container,
            title: on,
            subtitle,
            action_tint: on,
        }
    } else {
        TableCardColors {
            background: scheme.surface_container,
            title: scheme.on_surface,
            subtitle: scheme.on_surface_variant,
            action_tint: scheme.on_surface_variant,
        }
    }
}

/// 卡头动作排布档(:148-163)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableActionsLayout {
    Inline,
    Below,
}

/// 卡头几何档位。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TableActions {
    pub marker_size: f32,
    pub title_gap: f32,
    pub layout: TableActionsLayout,
}

/// regularHeaderFits ? 24dp : 20dp(:158)。
pub fn table_marker_size(regular_header_fits: bool) -> f32 {
    if regular_header_fits { 24.0 } else { 20.0 }
}

/// minTitle = min(实测标题宽, titleStyle.fontSize * 4)(:152-156),
/// titleSmall 字号 14dp → 上限 56dp。
pub fn table_min_title_width(measured_width: f32, title_font_size: f32) -> f32 {
    measured_width.min(title_font_size * 4.0)
}

/// 卡头宽度档位决策(:157-163)。
pub fn table_actions_layout(max_width: f32, min_title_width: f32) -> TableActions {
    let regular_fits =
        max_width >= 24.0 + 12.0 + min_title_width + TABLE_ACTIONS_WIDTH_DP;
    let marker_size = table_marker_size(regular_fits);
    let title_gap = if regular_fits { 12.0 } else { 8.0 };
    let below = max_width < marker_size + title_gap + min_title_width + TABLE_ACTIONS_WIDTH_DP;
    TableActions {
        marker_size,
        title_gap,
        layout: if below { TableActionsLayout::Below } else { TableActionsLayout::Inline },
    }
}

/// IconButton 折算(AllTablesScreen.kt:209-255 / PeriodTablesScreen.kt:186-198):
/// 48dp 触控目标(GlassControlLayout.touchTarget)内居 20dp 图标; 仅图标无底色。
fn icon_action_button(
    ui: &mut egui::Ui,
    icon: &crate::render::icons::Icon,
    tint: Color32,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ACTION_TOUCH_TARGET_DP, ACTION_TOUCH_TARGET_DP),
        egui::Sense::click(),
    );
    let icon_rect = egui::Rect::from_center_size(rect.center(), egui::vec2(20.0, 20.0));
    crate::render::icons::paint_icon(ui.painter(), icon, icon_rect, tint);
    response
}

fn styled_label(ui: &mut egui::Ui, text: &str, token: TypeToken, color: Color32) {
    let mut format = text_format(token);
    format.color = color;
    let job = egui::text::LayoutJob::single_section(text.to_string(), format);
    ui.add(egui::Label::new(job));
}

/// MetaRow(CourseListScreen.kt:143-152): Icon 14dp tint onSurfaceVariant
/// + 6dp + bodySmall onSurface。图标实体由调用点给(teacher=Person :135,
/// room=LocationOn :138, 评审 P3-6 行号实测订正)。
fn paint_meta_row(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    icon: &crate::render::icons::Icon,
    text: &str,
) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let (icon_rect, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
        crate::render::icons::paint_icon(ui.painter(), icon, icon_rect, scheme.on_surface_variant);
        styled_label(ui, text, TypeToken::BodySmall, scheme.on_surface);
    });
}

/// TeacherAndRoom(CourseListScreen.kt:131-139): 非空白才画, trim 单点走 core。
fn paint_teacher_and_room(ui: &mut egui::Ui, scheme: &WakeUpColorScheme, row: &Course) {
    if !sleepy_core::format::kotlin_is_blank(&row.teacher) {
        paint_meta_row(
            ui,
            scheme,
            &crate::render::icons::PERSON_OUTLINED,
            sleepy_core::format::kotlin_trim(&row.teacher),
        );
    }
    if !sleepy_core::format::kotlin_is_blank(&row.room) {
        paint_meta_row(
            ui,
            scheme,
            &crate::render::icons::LOCATION_ON_OUTLINED,
            sleepy_core::format::kotlin_trim(&row.room),
        );
    }
}

/// 课程组卡(CourseListScreen.kt:95-135)。
fn paint_course_group_card(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: UiStyle,
    group: &CourseGroup,
) {
    egui::Frame::new()
        .fill(scheme.surface_container)
        .corner_radius(course_card_corner(style))
        .inner_margin(egui::Margin::same(GROUP_CARD_INSET_DP as i8))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            styled_label(ui, &group_title_text(&group.name), TypeToken::TitleMedium, scheme.on_surface);
            let shared = group.has_shared_teacher_and_room();
            if shared {
                if let Some(first) = group.rows.first() {
                    paint_teacher_and_room(ui, scheme, first);
                }
            }
            styled_label(
                ui,
                &format!("{}个上课安排", group.rows.len()), // course_list_arrangements
                TypeToken::LabelSmall,
                scheme.on_surface_variant,
            );
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = if shared { 2.0 } else { 8.0 };
                for row in &group.rows {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            // ArrangementRow(CourseListScreen.kt:180-186):
                            // Icons.Outlined.Class 12dp tint onSurfaceVariant。
                            let (icon_rect, _) =
                                ui.allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover());
                            crate::render::icons::paint_icon(
                                ui.painter(),
                                &crate::render::icons::CLASS_OUTLINED,
                                icon_rect,
                                scheme.on_surface_variant,
                            );
                            styled_label(
                                ui,
                                &arrangement_label(row),
                                TypeToken::BodySmall,
                                scheme.on_surface_variant,
                            );
                        });
                        if !shared {
                            ui.horizontal(|ui| {
                                ui.add_space(16.0);
                                ui.vertical(|ui| paint_teacher_and_room(ui, scheme, row));
                            });
                        }
                    });
                }
            });
        });
}

/// 课程清单页(CourseListScreen): 空态居中 bodyLarge onSurfaceVariant。
pub fn show_course_list(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: UiStyle,
    groups: &[CourseGroup],
) {
    if groups.is_empty() {
        ui.vertical_centered(|ui| {
            styled_label(ui, "当前课表还没有课程", TypeToken::BodyLarge, scheme.on_surface_variant);
        });
        return;
    }
    egui::Frame::new()
        .inner_margin(egui::Margin { left: 16, right: 16, top: 8, bottom: 24 })
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = LIST_GAP_DP;
            for group in groups {
                paint_course_group_card(ui, scheme, style, group);
            }
        });
}

/// 全部课表页帧动作(选表/复制/教务更新/编辑/新建)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TablesPageAction {
    Select(i64),
    Copy(i64),
    UpdateFromJw(i64),
    Edit(i64),
    CreateNew,
}

fn paint_table_marker(ui: &mut egui::Ui, scheme: &WakeUpColorScheme, is_current: bool, size: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
    if is_current {
        // AllTablesScreen.kt:162-168: Icons.Outlined.CheckCircle, tint primary, size=markerSize。
        crate::render::icons::paint_icon(
            ui.painter(),
            &crate::render::icons::CHECK_CIRCLE_OUTLINED,
            rect,
            scheme.primary,
        );
    } else {
        ui.painter()
            .rect_filled(rect, corner_radius(ShapeToken::Medium), scheme.outline_variant);
    }
}

/// 全部课表页一行(AllTablesScreen.kt:128-290)。
fn paint_table_row(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: UiStyle,
    table: &TimeTable,
    is_current: bool,
    current_week: i32,
    jw_entry: bool,
) -> Option<TablesPageAction> {
    let colors = table_card_colors(scheme, is_current);
    let mut action = None;
    let max_width = ui.available_width() - TABLE_CARD_INSET_DP * 2.0;
    let title_format = text_format(TypeToken::TitleSmall);
    let measured = {
        let painter = ui.painter().clone();
        crate::render::measure::PainterMeasurer::new(
            &painter,
            title_format.font_id.family.clone(),
        )
        .text_width(&table.name, title_format.font_id.size)
    };
    let min_title = table_min_title_width(measured, 14.0);
    let header = table_actions_layout(max_width, min_title);
    egui::Frame::new()
        .fill(colors.background)
        .corner_radius(course_card_corner(style))
        .inner_margin(egui::Margin::same(TABLE_CARD_INSET_DP as i8))
        .show(ui, |ui| {
            let identity = |ui: &mut egui::Ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = header.title_gap;
                    paint_table_marker(ui, scheme, is_current, header.marker_size);
                    ui.vertical(|ui| {
                        styled_label(ui, &table.name, TypeToken::TitleSmall, colors.title);
                        let subtitle = if is_current {
                            format!("当前课表 · 第{current_week}周") // current_table_week
                        } else {
                            format!("开始日期: {}", table.start_date) // table_start_date
                        };
                        styled_label(ui, &subtitle, TypeToken::BodySmall, colors.subtitle);
                    });
                });
            };
            // 动作序恒为 复制 → 教务更新 → 编辑(AllTablesScreen.kt:201-256)。
            // 图标基线实测: 复制 ContentCopy / 教务更新 Refresh / 编辑 Settings
            // (glasmio=Rounded :210/:237/:245, classic=Outlined :228/:240/:249,
            // 20dp); tint = isCurrent?onPrimaryContainer:onSurfaceVariant(:208)。
            // egui 命中后注册者优先: 行级 interact 最后注册会吞掉按钮点击,
            // Compose 语义是子 IconButton 先消费 → 按钮矩形登记, 行点击按几何分派。
            let action_tint = if is_current { scheme.on_primary_container } else { scheme.on_surface_variant };
            let glass = style == UiStyle::LiquidGlass;
            let mut button_hits: Vec<(TablesPageAction, egui::Rect)> = Vec::new();
            let paint_actions = |ui: &mut egui::Ui,
                                 action: &mut Option<TablesPageAction>,
                                 hits: &mut Vec<(TablesPageAction, egui::Rect)>| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let copy_icon = if glass {
                        &crate::render::icons::CONTENT_COPY_ROUNDED
                    } else {
                        &crate::render::icons::CONTENT_COPY_OUTLINED
                    };
                    let copy = icon_action_button(ui, copy_icon, action_tint);
                    hits.push((TablesPageAction::Copy(table.id), copy.rect));
                    if copy.clicked() {
                        *action = Some(TablesPageAction::Copy(table.id));
                    }
                    if jw_entry {
                        let refresh_icon = if glass {
                            &crate::render::icons::REFRESH_ROUNDED
                        } else {
                            &crate::render::icons::REFRESH_OUTLINED
                        };
                        let update = icon_action_button(ui, refresh_icon, action_tint);
                        hits.push((TablesPageAction::UpdateFromJw(table.id), update.rect));
                        if update.clicked() {
                            *action = Some(TablesPageAction::UpdateFromJw(table.id));
                        }
                    }
                    let settings_icon = if glass {
                        &crate::render::icons::SETTINGS_ROUNDED
                    } else {
                        &crate::render::icons::SETTINGS_OUTLINED
                    };
                    let edit = icon_action_button(ui, settings_icon, action_tint);
                    hits.push((TablesPageAction::Edit(table.id), edit.rect));
                    if edit.clicked() {
                        *action = Some(TablesPageAction::Edit(table.id));
                    }
                });
            };
            let row_rect = match header.layout {
                TableActionsLayout::Inline => ui
                    .horizontal(|ui| {
                        identity(ui);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.horizontal(|ui| paint_actions(ui, &mut action, &mut button_hits));
                        });
                    })
                    .response
                    .rect,
                TableActionsLayout::Below => ui
                    .vertical(|ui| {
                        ui.horizontal(|ui| identity(ui));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            paint_actions(ui, &mut action, &mut button_hits);
                        });
                    })
                    .response
                    .rect,
            };
            if table.created_at > 0 {
                // :273-287 "导入于 yyyy-MM-dd HH:mm:ss", pad start=marker+gap top4。
                let stamp = chrono::DateTime::from_timestamp_millis(table.created_at)
                    .map(|dt| {
                        chrono::DateTime::<chrono::Local>::from(dt)
                            .format("%Y-%m-%d %H:%M:%S")
                            .to_string()
                    })
                    .unwrap_or_default();
                ui.horizontal(|ui| {
                    ui.add_space(header.marker_size + header.title_gap);
                    styled_label(ui, &format!("导入于 {stamp}"), TypeToken::BodySmall, colors.subtitle);
                });
            }
            // 行级 interact 最后注册(压过文本 label 的 hover 感应, 行任意处可点);
            // 点击落点若命中按钮矩形则分派按钮动作, 对位 Compose 子组件先消费。
            let row = ui.interact(
                row_rect,
                ui.scope_id().with(("table_row", table.id)),
                egui::Sense::click(),
            );
            if action.is_none() && row.clicked() {
                let hit = row.interact_pointer_pos().and_then(|p| {
                    button_hits.iter().find(|(_, r)| r.contains(p)).map(|(a, _)| *a)
                });
                match hit {
                    Some(button_action) => action = Some(button_action),
                    None if !is_current => action = Some(TablesPageAction::Select(table.id)),
                    None => {}
                }
            }
        });
    action
}

/// 全部课表页(AllTablesScreen): 顶部否则由宿主壳绘制, 本函数画列表与新建按钮。
pub fn show_all_tables(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: UiStyle,
    tables: &[TimeTable],
    selected_id: i64,
    current_week: i32,
    catalog: &[sleepy_jw::catalog::School],
) -> Option<TablesPageAction> {
    let mut action = None;
    egui::Frame::new()
        .inner_margin(egui::Margin { left: 16, right: 16, top: 4, bottom: 16 })
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = LIST_GAP_DP;
            for table in tables {
                let is_current = table.id == selected_id;
                if let Some(picked) = paint_table_row(
                    ui,
                    scheme,
                    style,
                    table,
                    is_current,
                    current_week,
                    jw_update_entry_visible(table, catalog),
                ) {
                    action = Some(picked);
                }
            }
            let new_button = egui::Button::new("新建课表")
                .fill(scheme.surface_container)
                .corner_radius(corner_radius(ShapeToken::Large))
                .min_size(egui::vec2(ui.available_width(), 48.0));
            if ui.add(new_button).clicked() {
                action = Some(TablesPageAction::CreateNew);
            }
            ui.add_space(16.0);
        });
    action
}

/// 作息表页帧动作。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeriodsPageAction {
    Edit(i64),
    Copy(i64),
    CreateNew,
}

/// 作息表页(PeriodTablesScreen.kt:130-190)。
pub fn show_period_tables(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: UiStyle,
    periods: &[PeriodTable],
    tables: &[TimeTable],
) -> Option<PeriodsPageAction> {
    let mut action = None;
    egui::Frame::new()
        .inner_margin(egui::Margin { left: 16, right: 16, top: 16, bottom: 16 })
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = LIST_GAP_DP;
            for period in periods {
                egui::Frame::new()
                    .fill(scheme.surface_container)
                    .corner_radius(period_row_corner(style))
                    .inner_margin(egui::Margin::same(LIST_INSET_DP as i8))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                styled_label(ui, &period.name, TypeToken::BodyMedium, scheme.on_surface);
                                styled_label(
                                    ui,
                                    &period_bound_subtitle(period.id, tables),
                                    TypeToken::BodySmall,
                                    scheme.on_surface_variant,
                                );
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                // PeriodTablesScreen.kt:186-198: classic IconButton
                                // Outlined.Edit/ContentCopy 24dp 缺省, glasmio
                                // GlasmioIsolatedIconButton Rounded 20dp; 序 编辑→复制;
                                // tint onSurfaceVariant(两处一致)。
                                ui.spacing_mut().item_spacing.x = 8.0;
                                let glass = style == UiStyle::LiquidGlass;
                                let (edit_icon, copy_icon) = if glass {
                                    (&crate::render::icons::EDIT_ROUNDED, &crate::render::icons::CONTENT_COPY_ROUNDED)
                                } else {
                                    (&crate::render::icons::EDIT_OUTLINED, &crate::render::icons::CONTENT_COPY_OUTLINED)
                                };
                                let size = if glass { 20.0 } else { 24.0 };
                                let icon_button = |ui: &mut egui::Ui,
                                                   icon: &crate::render::icons::Icon| {
                                    let (rect, response) = ui.allocate_exact_size(
                                        egui::vec2(ACTION_TOUCH_TARGET_DP, ACTION_TOUCH_TARGET_DP),
                                        egui::Sense::click(),
                                    );
                                    let icon_rect = egui::Rect::from_center_size(
                                        rect.center(),
                                        egui::vec2(size, size),
                                    );
                                    crate::render::icons::paint_icon(
                                        ui.painter(),
                                        icon,
                                        icon_rect,
                                        scheme.on_surface_variant,
                                    );
                                    response
                                };
                                if icon_button(ui, edit_icon).clicked() {
                                    action = Some(PeriodsPageAction::Edit(period.id));
                                }
                                if icon_button(ui, copy_icon).clicked() {
                                    action = Some(PeriodsPageAction::Copy(period.id));
                                }
                            });
                        });
                    });
            }
            if ui
                .add(
                    egui::Button::new("新建作息表")
                        .fill(scheme.surface_container)
                        .min_size(egui::vec2(ui.available_width(), 48.0)),
                )
                .clicked()
            {
                action = Some(PeriodsPageAction::CreateNew);
            }
        });
    action
}

/// 编辑课表表单帧动作(保存/删除入口; 策略选择由 SchedulePolicy 单点回传)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditTableAction {
    Save,
    Delete,
    PolicySelected(SchedulePolicy),
}

/// 编辑课表页表单(EditTableScreen 消费面): 名称/开始日期/周数/节次行/策略组。
/// 草稿字段直接绑定 EditTableForm(模型持有), 本层只画控件与回传动作。
pub fn show_edit_table_form(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    form: &mut EditTableForm,
    pending_policy: SchedulePolicy,
    delete_visible: bool,
) -> Option<EditTableAction> {
    let mut action = None;
    egui::Frame::new()
        .inner_margin(egui::Margin::same(16))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 12.0;
            ui.label(crate::render::strings::resolve_string("edit_table_name"));
            ui.add(egui::TextEdit::singleline(&mut form.name));
            ui.label(crate::render::strings::resolve_string("edit_table_start_date"));
            ui.add(egui::TextEdit::singleline(&mut form.start_date));
            ui.label(crate::render::strings::resolve_string("edit_table_max_week"));
            ui.add(egui::TextEdit::singleline(&mut form.max_week_text));
            ui.separator();
            ui.label(crate::render::strings::resolve_string("time_slot_rows"));
            for (index, row) in form.rows.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    // P3-4: 节次列基线只读标签(TimeSlotEditor.kt:455
                    // course_node_format(index+1)), 死绑定 TextEdit 删除。
                    ui.label(
                        crate::render::strings::resolve_string("course_node_format")
                            .replacen("%1$s", &(index + 1).to_string(), 1),
                    );
                    ui.add(egui::TextEdit::singleline(&mut row.start));
                    ui.add(egui::TextEdit::singleline(&mut row.end));
                });
            }
            ui.separator();
            // 三选项策略组(ScheduleEditPolicyState): 决策只登记, 保存时由模型落库。
            for (policy, label) in [
                (SchedulePolicy::None, "edit_policy_none"),
                (SchedulePolicy::DetachCopy, "edit_policy_detach_copy"),
                (SchedulePolicy::CreateNew, "edit_policy_create_new"),
                (SchedulePolicy::Sync, "edit_policy_sync"),
            ] {
                if ui
                    .add(egui::RadioButton::new(
                        pending_policy == policy,
                        crate::render::strings::resolve_string(label),
                    ))
                    .clicked()
                {
                    action = Some(EditTableAction::PolicySelected(policy));
                }
            }
            if delete_visible && ui.add(egui::Button::new(crate::render::strings::resolve_string("edit_table_delete"))).clicked() {
                action = Some(EditTableAction::Delete);
            }
            if ui
                .add(
                    egui::Button::new("保存")
                        .fill(scheme.primary)
                        .corner_radius(corner_radius(ShapeToken::Large))
                        .min_size(egui::vec2(ui.available_width(), 48.0)),
                )
                .clicked()
            {
                action = Some(EditTableAction::Save);
            }
        });
    action
}

/// 节次行只读预览(周期预览弹窗 PeriodPreviewDisplay 消费)。
pub fn show_period_preview(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    display: &crate::screens::manage::periods::PeriodPreviewDisplay,
) {
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        styled_label(ui, &display.summary, TypeToken::BodyMedium, scheme.on_surface);
        for row in &display.rows {
            styled_label(ui, row, TypeToken::BodySmall, scheme.on_surface_variant);
        }
        if let Some(more) = &display.more {
            styled_label(ui, more, TypeToken::BodySmall, scheme.on_surface_variant);
        }
    });
}

/// 节次行模型(TimeSlotRow)在编辑页的展示文案: "node start-end"。
pub fn time_slot_row_label(row: &TimeSlotRow) -> String {
    format!("{} {} - {}", row.node, row.start, row.end)
}