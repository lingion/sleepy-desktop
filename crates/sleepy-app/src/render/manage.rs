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
use sleepy_core::prefs::store::UiStyle;
use sleepy_core::time_table::{
    append_empty_row, find_conflict_for_slot, remove_and_renumber, update_manual_row_time,
    ManualEditorRow, TimeSlotRow,
};
use sleepy_jw::pipeline::smart_config::{
    resolve_auto_period_config, BreakOption, DurationOption, SmartPeriodConfig,
    SmartPeriodValidationError, MAX_PERIODS_PER_DAY,
};

use crate::render::measure::TextMeasurer as _;
use crate::screens::manage::courses::CourseGroup;
use crate::screens::manage::edit_table::{
    assignment_cards_per_row, auto_derive_sync, break_display_label, duration_display_label,
    number_field_input, remap_assignments_after_deletion, smart_editor_update_config,
    EditTableForm, SchedulePolicy, TimeSlotEditorMode, TimeSlotEditorSession,
    TimeSlotEditorUiState,
};
use crate::screens::manage::periods::period_bound_subtitle;
use crate::screens::manage::tables::jw_update_entry_visible;
use crate::screens::today::model::{short_node_string, DAY_NAMES};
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
    let index = if (1..=7).contains(&course.day) {
        (course.day - 1) as usize
    } else {
        0
    };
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
    if regular_header_fits {
        24.0
    } else {
        20.0
    }
}

/// minTitle = min(实测标题宽, titleStyle.fontSize * 4)(:152-156),
/// titleSmall 字号 14dp → 上限 56dp。
pub fn table_min_title_width(measured_width: f32, title_font_size: f32) -> f32 {
    measured_width.min(title_font_size * 4.0)
}

/// 卡头宽度档位决策(:157-163)。
pub fn table_actions_layout(max_width: f32, min_title_width: f32) -> TableActions {
    let regular_fits = max_width >= 24.0 + 12.0 + min_title_width + TABLE_ACTIONS_WIDTH_DP;
    let marker_size = table_marker_size(regular_fits);
    let title_gap = if regular_fits { 12.0 } else { 8.0 };
    let below = max_width < marker_size + title_gap + min_title_width + TABLE_ACTIONS_WIDTH_DP;
    TableActions {
        marker_size,
        title_gap,
        layout: if below {
            TableActionsLayout::Below
        } else {
            TableActionsLayout::Inline
        },
    }
}

/// IconButton 折算(AllTablesScreen.kt:209-255 / PeriodTablesScreen.kt:186-198):
/// 48dp 触控目标(GlassControlLayout.touchTarget)内居 20dp 图标; 仅图标无底色。
fn icon_action_button(
    ui: &mut egui::Ui,
    icon: &crate::render::icons::Icon,
    tint: Color32,
) -> egui::Response {
    icon_action_button_labeled(ui, icon, tint, None)
}

/// app-closeout 8d / B2 单元 14: contentDescription 承载点 — label Some 时逐钮
/// 登记 widget_info(沿 quick_add 语义先例), None = 基线无标签分支(禁发明)。
fn icon_action_button_labeled(
    ui: &mut egui::Ui,
    icon: &crate::render::icons::Icon,
    tint: Color32,
    label: Option<&str>,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ACTION_TOUCH_TARGET_DP, ACTION_TOUCH_TARGET_DP),
        egui::Sense::click(),
    );
    if let Some(label) = label {
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    }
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
///   room=LocationOn :138, 评审 P3-6 行号实测订正)。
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
            styled_label(
                ui,
                &group_title_text(&group.name),
                TypeToken::TitleMedium,
                scheme.on_surface,
            );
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
                            let (icon_rect, _) = ui
                                .allocate_exact_size(egui::vec2(12.0, 12.0), egui::Sense::hover());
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
            styled_label(
                ui,
                "当前课表还没有课程",
                TypeToken::BodyLarge,
                scheme.on_surface_variant,
            );
        });
        return;
    }
    egui::Frame::new()
        .inner_margin(egui::Margin {
            left: 16,
            right: 16,
            top: 8,
            bottom: 24,
        })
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
        ui.painter().rect_filled(
            rect,
            corner_radius(ShapeToken::Medium),
            scheme.outline_variant,
        );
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
        crate::render::measure::PainterMeasurer::new(&painter, title_format.font_id.family.clone())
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
            let action_tint = if is_current {
                scheme.on_primary_container
            } else {
                scheme.on_surface_variant
            };
            let glass = style == UiStyle::LiquidGlass;
            let mut button_hits: Vec<(TablesPageAction, egui::Rect)> = Vec::new();
            let paint_actions =
                |ui: &mut egui::Ui,
                 action: &mut Option<TablesPageAction>,
                 hits: &mut Vec<(TablesPageAction, egui::Rect)>| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        let copy_icon = if glass {
                            &crate::render::icons::CONTENT_COPY_ROUNDED
                        } else {
                            &crate::render::icons::CONTENT_COPY_OUTLINED
                        };
                        // 单元 14(8d 记档): AllTablesScreen.kt:210/:228 contentDescription=
                        // all_tables_duplicate; :237/:240 update_from_jw; :245/:249 action_settings。
                        let copy = icon_action_button_labeled(
                            ui,
                            copy_icon,
                            action_tint,
                            Some(&crate::render::strings::resolve_string(
                                "all_tables_duplicate",
                            )),
                        );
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
                            let update = icon_action_button_labeled(
                                ui,
                                refresh_icon,
                                action_tint,
                                Some(&crate::render::strings::resolve_string("update_from_jw")),
                            );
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
                        let edit = icon_action_button_labeled(
                            ui,
                            settings_icon,
                            action_tint,
                            Some(&crate::render::strings::resolve_string("action_settings")),
                        );
                        hits.push((TablesPageAction::Edit(table.id), edit.rect));
                        if edit.clicked() {
                            *action = Some(TablesPageAction::Edit(table.id));
                        }
                    });
                };
            let row_rect = match header.layout {
                TableActionsLayout::Inline => {
                    ui.horizontal(|ui| {
                        identity(ui);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.horizontal(|ui| paint_actions(ui, &mut action, &mut button_hits));
                        });
                    })
                    .response
                    .rect
                }
                TableActionsLayout::Below => {
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| identity(ui));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            paint_actions(ui, &mut action, &mut button_hits);
                        });
                    })
                    .response
                    .rect
                }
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
                    styled_label(
                        ui,
                        &format!("导入于 {stamp}"),
                        TypeToken::BodySmall,
                        colors.subtitle,
                    );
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
                    button_hits
                        .iter()
                        .find(|(_, r)| r.contains(p))
                        .map(|(a, _)| *a)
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
        .inner_margin(egui::Margin {
            left: 16,
            right: 16,
            top: 4,
            bottom: 16,
        })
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
        .inner_margin(egui::Margin {
            left: 16,
            right: 16,
            top: 16,
            bottom: 16,
        })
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
                                styled_label(
                                    ui,
                                    &period.name,
                                    TypeToken::BodyMedium,
                                    scheme.on_surface,
                                );
                                styled_label(
                                    ui,
                                    &period_bound_subtitle(period.id, tables),
                                    TypeToken::BodySmall,
                                    scheme.on_surface_variant,
                                );
                            });
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    // PeriodTablesScreen.kt:186-198: classic IconButton
                                    // Outlined.Edit/ContentCopy 24dp 缺省, glasmio
                                    // GlasmioIsolatedIconButton Rounded 20dp; 序 编辑→复制;
                                    // tint onSurfaceVariant(两处一致)。
                                    ui.spacing_mut().item_spacing.x = 8.0;
                                    let glass = style == UiStyle::LiquidGlass;
                                    let (edit_icon, copy_icon) = if glass {
                                        (
                                            &crate::render::icons::EDIT_ROUNDED,
                                            &crate::render::icons::CONTENT_COPY_ROUNDED,
                                        )
                                    } else {
                                        (
                                            &crate::render::icons::EDIT_OUTLINED,
                                            &crate::render::icons::CONTENT_COPY_OUTLINED,
                                        )
                                    };
                                    let size = if glass { 20.0 } else { 24.0 };
                                    let icon_button =
                                        |ui: &mut egui::Ui, icon: &crate::render::icons::Icon| {
                                            let (rect, response) = ui.allocate_exact_size(
                                                egui::vec2(
                                                    ACTION_TOUCH_TARGET_DP,
                                                    ACTION_TOUCH_TARGET_DP,
                                                ),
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
                                },
                            );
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
    /// 作息表 Tab 选择(TimeSlotEditor.kt:232-236 onSelectPeriodTable):
    /// None = 未绑定; 选中态由调用方持有(pendingBind), 组件内零写库。
    SelectPeriodBind(Option<i64>),
}

/// resolve_string 简写(编辑器消费面内高频)。
fn s(key: &str) -> String {
    crate::render::strings::resolve_string(key)
}

/// 校验错误 → 文案键(SmartPeriodEditor.kt:311-316 messageResId)。
fn smart_error_key(error: SmartPeriodValidationError) -> &'static str {
    match error {
        SmartPeriodValidationError::StartTime => "smart_period_invalid_start",
        SmartPeriodValidationError::PeriodCount => "smart_period_invalid_count",
        SmartPeriodValidationError::Duration => "smart_period_invalid_duration",
        SmartPeriodValidationError::ExceedsDay => "smart_period_exceeds_day",
    }
}

/// 添加一节按钮(TimeSlotEditor.kt:404-421): 小号色块 Button +
/// Icons.Outlined.Add(18dp) + add_period 文案; secondaryContainer 底。
fn add_period_button(ui: &mut egui::Ui, scheme: &WakeUpColorScheme) -> egui::Response {
    let label = s("add_period");
    let width = 18.0 + 4.0 + label.chars().count() as f32 * 14.0 + 48.0;
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 36.0), egui::Sense::click());
    let fill = if response.hovered() {
        scheme.secondary
    } else {
        scheme.secondary_container
    };
    ui.painter()
        .rect_filled(rect, corner_radius(ShapeToken::Medium), fill);
    let icon_rect = egui::Rect::from_min_size(
        egui::pos2(rect.left() + 24.0, rect.center().y - 9.0),
        egui::vec2(18.0, 18.0),
    );
    crate::render::icons::paint_icon(
        ui.painter(),
        &crate::render::icons::ADD_OUTLINED,
        icon_rect,
        scheme.on_secondary_container,
    );
    ui.painter().text(
        egui::pos2(icon_rect.right() + 4.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        text_format(TypeToken::LabelMedium).font_id,
        scheme.on_secondary_container,
    );
    response
}

/// SmartPeriodEditor NumberField 消费(:579-637): 缓冲走 remember(value) 单点,
/// updateText 闸 + updateConfig 拒收回滚; 拒收错误上屏+Toast 候选。
/// 返回是否受理(受理时 new_config 已写入)。
fn smart_number_field(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    editor: &mut TimeSlotEditorUiState,
    key: &str,
    label: &str,
    unit: &str,
    value: i32,
    make_candidate: impl Fn(i32) -> SmartPeriodConfig,
    new_config: &mut Option<SmartPeriodConfig>,
) {
    let old_buffer = editor.number_buffer(key, value);
    let mut buffer = old_buffer.clone();
    ui.horizontal(|ui| {
        if !label.is_empty() {
            styled_label(ui, label, TypeToken::LabelSmall, scheme.on_surface_variant);
        }
        let response = ui.add(egui::TextEdit::singleline(&mut buffer).desired_width(64.0));
        if !unit.is_empty() {
            styled_label(ui, unit, TypeToken::LabelSmall, scheme.on_surface_variant);
        }
        if response.changed() {
            let text = number_field_input(&old_buffer, &buffer, value, |n| {
                let candidate = make_candidate(n);
                if smart_editor_update_config(&candidate, &mut editor.rejected_change) {
                    *new_config = Some(candidate);
                    true
                } else {
                    if let Some(err) = editor.rejected_change {
                        editor.smart_toast = Some(s(smart_error_key(err)));
                    }
                    false
                }
            });
            editor.set_number_buffer(key, value, text);
        }
    });
}

/// SmartPeriodEditor 自动模式消费面(SmartPeriodEditor.kt:74-309)。
/// 窄网格像素排布(每行卡数/48dp 触达/8dp 间隙)按基线 Compose 折叠先例记档归 CI;
/// 换行决策消费 assignment_cards_per_row 模型单点, 功能控件(数字字段/添加组/
/// 位置多选/删组/预览)全量接线。
fn show_smart_period_editor(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    editor: &mut TimeSlotEditorUiState,
    config: &SmartPeriodConfig,
    new_config: &mut Option<SmartPeriodConfig>,
) {
    styled_label(
        ui,
        &s("edit_period_input"),
        TypeToken::TitleSmall,
        scheme.on_surface,
    );
    // 每节时长 + 总节数(:118-141)。
    smart_number_field(
        ui,
        scheme,
        editor,
        "smart_duration",
        &s("edit_period_duration_label"),
        &s("unit_minutes"),
        config.period_minutes,
        |n| SmartPeriodConfig {
            period_minutes: n,
            ..config.clone()
        },
        new_config,
    );
    smart_number_field(
        ui,
        scheme,
        editor,
        "smart_total",
        &s("edit_period_total_label"),
        &s("unit_periods"),
        config.total_periods,
        |n| SmartPeriodConfig {
            total_periods: n,
            ..config.clone()
        },
        new_config,
    );
    // 第一节开始(:144-150): TimePickerField 弹窗平台面按桌面 TextEdit 先例折算。
    ui.horizontal(|ui| {
        styled_label(
            ui,
            &s("edit_period_first_start"),
            TypeToken::LabelSmall,
            scheme.on_surface_variant,
        );
        let mut start = config.start_time.clone();
        if ui
            .add(egui::TextEdit::singleline(&mut start).desired_width(64.0))
            .changed()
        {
            let candidate = SmartPeriodConfig {
                start_time: start,
                ..config.clone()
            };
            if smart_editor_update_config(&candidate, &mut editor.rejected_change) {
                *new_config = Some(candidate);
            } else if let Some(err) = editor.rejected_change {
                editor.smart_toast = Some(s(smart_error_key(err)));
            }
        }
    });
    // rejectedChange ?: config.validationError()(:152-160)。
    if let Some(err) = editor.rejected_change.or_else(|| config.validation_error()) {
        styled_label(
            ui,
            &s(smart_error_key(err)),
            TypeToken::BodyMedium,
            scheme.error,
        );
    }
    // 添加 duration chips(:163-181): 短 30/false, 长 60/true。
    ui.horizontal(|ui| {
        for (label_key, minutes, is_long) in
            [("short_duration", 30, false), ("long_duration", 60, true)]
        {
            let chip = s("add_label").replacen("%1$s", &s(label_key), 1);
            if ui.button(chip).clicked() {
                let mut durations = config.durations.clone();
                durations.push(DurationOption {
                    minutes,
                    is_long,
                    label: None,
                });
                let candidate = SmartPeriodConfig {
                    durations,
                    ..config.clone()
                };
                if smart_editor_update_config(&candidate, &mut editor.rejected_change) {
                    *new_config = Some(candidate);
                } else if let Some(err) = editor.rejected_change {
                    editor.smart_toast = Some(s(smart_error_key(err)));
                }
            }
        }
    });
    let total = config.total_periods.clamp(0, MAX_PERIODS_PER_DAY);
    let duration_assigns = config.effective_period_assignments();
    // Duration 分组区(:184-225)。
    if !config.durations.is_empty() {
        styled_label(
            ui,
            &s("duration_assign_hint"),
            TypeToken::TitleSmall,
            scheme.on_surface,
        );
        for (group_idx, dur) in config.durations.iter().enumerate() {
            let group_color = if dur.is_long {
                scheme.primary
            } else {
                scheme.tertiary
            };
            egui::Frame::new()
                .fill(scheme.surface_container_low)
                .corner_radius(corner_radius(ShapeToken::Medium))
                .inner_margin(egui::Margin::same(12))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        styled_label(
                            ui,
                            &duration_display_label(dur),
                            TypeToken::BodyMedium,
                            scheme.on_surface,
                        );
                        smart_number_field(
                            ui,
                            scheme,
                            editor,
                            &format!("dur#{group_idx}_min"),
                            "",
                            &s("unit_minutes"),
                            dur.minutes,
                            |n| {
                                let mut durations = config.durations.clone();
                                durations[group_idx].minutes = n;
                                SmartPeriodConfig {
                                    durations,
                                    ..config.clone()
                                }
                            },
                            new_config,
                        );
                        // contentDescription=delete(:434) 平台面记档: 图标钮
                        // 语义身份由 CLOSE_OUTLINED 实体承载, 无障碍读屏归终审。
                        if icon_action_button(
                            ui,
                            &crate::render::icons::CLOSE_OUTLINED,
                            scheme.on_surface_variant,
                        )
                        .clicked()
                        {
                            let mut durations = config.durations.clone();
                            durations.remove(group_idx);
                            let assigns =
                                remap_assignments_after_deletion(&duration_assigns, group_idx);
                            let candidate = SmartPeriodConfig {
                                durations,
                                period_assignments: assigns,
                                ..config.clone()
                            };
                            if smart_editor_update_config(&candidate, &mut editor.rejected_change) {
                                *new_config = Some(candidate);
                            } else if let Some(err) = editor.rejected_change {
                                editor.smart_toast = Some(s(smart_error_key(err)));
                            }
                        }
                    });
                    show_assignment_grid(
                        ui,
                        scheme,
                        editor,
                        config,
                        new_config,
                        total.max(0) as usize,
                        group_idx,
                        group_color,
                        &duration_assigns,
                        false,
                        "duration_min_one_period",
                    );
                });
        }
    }
    // 添加 break chips(:228-246): 短 10/false, 长 30/true。
    ui.horizontal(|ui| {
        for (label_key, minutes, is_long) in [("short_break", 10, false), ("long_break", 30, true)]
        {
            let chip = s("add_label").replacen("%1$s", &s(label_key), 1);
            if ui.button(chip).clicked() {
                let mut breaks = config.breaks.clone();
                breaks.push(BreakOption {
                    minutes,
                    is_long,
                    label: None,
                });
                let candidate = SmartPeriodConfig {
                    breaks,
                    ..config.clone()
                };
                if smart_editor_update_config(&candidate, &mut editor.rejected_change) {
                    *new_config = Some(candidate);
                } else if let Some(err) = editor.rejected_change {
                    editor.smart_toast = Some(s(smart_error_key(err)));
                }
            }
        }
    });
    let break_assigns = config.effective_assignments();
    // Break 分组区(:249-297): slotCount = total-1, 位置标签 "{pos+1}.5"。
    if !config.breaks.is_empty() {
        styled_label(
            ui,
            &s("break_assign_hint"),
            TypeToken::TitleSmall,
            scheme.on_surface,
        );
        for (group_idx, br) in config.breaks.iter().enumerate() {
            let group_color = if br.is_long {
                scheme.primary
            } else {
                scheme.tertiary
            };
            egui::Frame::new()
                .fill(scheme.surface_container_low)
                .corner_radius(corner_radius(ShapeToken::Medium))
                .inner_margin(egui::Margin::same(12))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        styled_label(
                            ui,
                            &break_display_label(br),
                            TypeToken::BodyMedium,
                            scheme.on_surface,
                        );
                        smart_number_field(
                            ui,
                            scheme,
                            editor,
                            &format!("break#{group_idx}_min"),
                            "",
                            &s("unit_minutes"),
                            br.minutes,
                            |n| {
                                let mut breaks = config.breaks.clone();
                                breaks[group_idx].minutes = n;
                                SmartPeriodConfig {
                                    breaks,
                                    ..config.clone()
                                }
                            },
                            new_config,
                        );
                        if icon_action_button(
                            ui,
                            &crate::render::icons::CLOSE_OUTLINED,
                            scheme.on_surface_variant,
                        )
                        .clicked()
                        {
                            let mut breaks = config.breaks.clone();
                            breaks.remove(group_idx);
                            let assigns =
                                remap_assignments_after_deletion(&break_assigns, group_idx);
                            let candidate = SmartPeriodConfig {
                                breaks,
                                transition_assignments: assigns,
                                ..config.clone()
                            };
                            if smart_editor_update_config(&candidate, &mut editor.rejected_change) {
                                *new_config = Some(candidate);
                            } else if let Some(err) = editor.rejected_change {
                                editor.smart_toast = Some(s(smart_error_key(err)));
                            }
                        }
                    });
                    show_assignment_grid(
                        ui,
                        scheme,
                        editor,
                        config,
                        new_config,
                        (total - 1).max(0) as usize,
                        group_idx,
                        group_color,
                        &break_assigns,
                        true,
                        "break_min_two_periods",
                    );
                });
        }
    }
    // 预览(:300-307 PreviewList)。
    ui.add_space(16.0);
    styled_label(ui, &s("preview"), TypeToken::TitleSmall, scheme.on_surface);
    show_smart_preview(ui, scheme, config);
}

/// AssignmentGroupSection 位置卡网格(:440-479): 换行决策消费模型单点;
/// 点击切换分配(选中→null, 否则→groupIdx), 像素排布记档归 CI。
#[allow(clippy::too_many_arguments)]
fn show_assignment_grid(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    editor: &mut TimeSlotEditorUiState,
    config: &SmartPeriodConfig,
    new_config: &mut Option<SmartPeriodConfig>,
    slot_count: usize,
    group_idx: usize,
    group_color: egui::Color32,
    assigns: &[Option<usize>],
    is_break: bool,
    empty_hint_key: &str,
) {
    if slot_count == 0 {
        styled_label(
            ui,
            &s(empty_hint_key),
            TypeToken::BodySmall,
            scheme.on_surface_variant,
        );
        return;
    }
    // fontScale 平台面: 桌面以 zoom_factor 承载(字体缩放语义), 记档。
    let cards_per_row = assignment_cards_per_row(ui.available_width(), ui.ctx().zoom_factor());
    for chunk in (0..slot_count).collect::<Vec<_>>().chunks(cards_per_row) {
        ui.horizontal(|ui| {
            for &pos_idx in chunk {
                let selected = assigns.get(pos_idx).copied().flatten() == Some(group_idx);
                let label = if is_break {
                    format!("{}.5", pos_idx + 1)
                } else {
                    format!("{}", pos_idx + 1)
                };
                let fill = if selected {
                    group_color
                } else {
                    scheme.surface_container_high
                };
                let fg = if selected {
                    if group_color == scheme.tertiary {
                        scheme.on_tertiary
                    } else {
                        scheme.on_primary
                    }
                } else {
                    scheme.on_surface_variant
                };
                let response = ui.add(
                    egui::Button::new(egui::RichText::new(label).color(fg))
                        .fill(fill)
                        .min_size(egui::vec2(48.0, 48.0)),
                );
                if response.clicked() {
                    let mut new_assigns = assigns.to_vec();
                    new_assigns[pos_idx] = if selected { None } else { Some(group_idx) };
                    let candidate = if is_break {
                        SmartPeriodConfig {
                            transition_assignments: new_assigns,
                            ..config.clone()
                        }
                    } else {
                        SmartPeriodConfig {
                            period_assignments: new_assigns,
                            ..config.clone()
                        }
                    };
                    if smart_editor_update_config(&candidate, &mut editor.rejected_change) {
                        *new_config = Some(candidate);
                    } else if let Some(err) = editor.rejected_change {
                        editor.smart_toast = Some(s(smart_error_key(err)));
                    }
                }
            }
        });
    }
}

/// PreviewList(SmartPeriodEditor.kt:517-577): derive 行 + 时长后缀 + 课间连续行。
fn show_smart_preview(ui: &mut egui::Ui, scheme: &WakeUpColorScheme, config: &SmartPeriodConfig) {
    let rows = config.derive();
    if rows.is_empty() {
        styled_label(
            ui,
            &s("empty_placeholder"),
            TypeToken::BodySmall,
            scheme.on_surface_variant,
        );
        return;
    }
    let trans_mins = config.effective_transition_minutes();
    let period_mins = config.effective_period_minutes();
    let duration_assigns = config.effective_period_assignments();
    let break_assigns = config.effective_assignments();
    egui::Frame::new()
        .fill(scheme.surface_container_low)
        .corner_radius(corner_radius(ShapeToken::Medium))
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            for (i, slot) in rows.iter().enumerate() {
                let mut line = s("period_time_range")
                    .replacen("%1$s", &slot.node.to_string(), 1)
                    .replacen("%2$s", &slot.start, 1)
                    .replacen("%3$s", &slot.end, 1);
                if let Some(mins) = period_mins.get(i) {
                    if let Some(Some(idx)) = duration_assigns.get(i) {
                        if let Some(dur) = config.durations.get(*idx) {
                            let label = if dur.is_long {
                                s("long_duration")
                            } else {
                                s("short_duration")
                            };
                            line += &format!(
                                " · {}",
                                s("duration_period_n")
                                    .replacen("%1$d", &mins.to_string(), 1)
                                    .replacen("%2$s", &label, 1)
                            );
                        }
                    }
                }
                styled_label(ui, &line, TypeToken::BodySmall, scheme.on_surface);
                if i < trans_mins.len() {
                    let mins = trans_mins[i];
                    let text = if mins == 0 {
                        s("break_continuous_0")
                    } else {
                        let label = match break_assigns.get(i).copied().flatten() {
                            Some(idx)
                                if config.breaks.get(idx).map(|b| b.is_long).unwrap_or(false) =>
                            {
                                s("long_break")
                            }
                            _ => s("short_break"),
                        };
                        s("break_continuous_n")
                            .replacen("%1$d", &mins.to_string(), 1)
                            .replacen("%2$s", &label, 1)
                    };
                    styled_label(ui, &text, TypeToken::BodySmall, scheme.on_surface_variant);
                }
            }
        });
}

/// TimeSlotEditor 三 Tab 消费面(TimeSlotEditor.kt:186-247)。
/// 手动/自动/作息表; 拖拽手势面基线生产不可达(reorderEnabled 恒 false,
/// app/src/main 零启用调用点), 记档归 CI; 模型单点 reorder/canReorder 已锁。
pub fn show_time_slot_editor(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    form: &mut EditTableForm,
    editor: &mut TimeSlotEditorUiState,
    period_options: &[(i64, String, i32)],
    selected_bind: Option<i64>,
) -> Option<EditTableAction> {
    let mut action = None;
    let has_bind_tab = !period_options.is_empty() || selected_bind.is_some();
    // ModeTabSwitch(:211-217): Auto 走 switchToAuto, 其余直切。
    ui.horizontal(|ui| {
        let mut tabs = vec![
            (TimeSlotEditorMode::Manual, "mode_manual"),
            (TimeSlotEditorMode::Auto, "mode_auto"),
        ];
        if has_bind_tab {
            tabs.push((TimeSlotEditorMode::PeriodTable, "period_tables_tab"));
        }
        for (mode, key) in tabs {
            let selected = editor.mode == mode;
            let fill = if selected {
                scheme.primary_container
            } else {
                scheme.surface_container
            };
            if ui.add(egui::Button::new(s(key)).fill(fill)).clicked() {
                if mode == TimeSlotEditorMode::Auto {
                    let mut session = TimeSlotEditorSession { mode: editor.mode };
                    let resolved = session.switch_to_auto(&form.rows, form.stored_config.as_ref());
                    editor.mode = TimeSlotEditorMode::Auto;
                    form.stored_config = Some(resolved);
                } else {
                    editor.mode = mode;
                }
            }
        }
    });
    match editor.mode {
        TimeSlotEditorMode::Manual => {
            // ManualTimeSlotEditor(:355-604): displayRows 同步 + 增删行 + 钟面编辑。
            let editor_rows = editor.sync_editor_rows(&form.rows);
            let plain: Vec<TimeSlotRow> = editor_rows.iter().map(|r| r.row.clone()).collect();
            let can_delete = editor_rows.len() > 1;
            #[derive(Clone)]
            enum RowChange {
                Append,
                Delete(i32),
                Time(i32, Option<String>, Option<String>),
            }
            let mut change: Option<RowChange> = None;
            ui.horizontal(|ui| {
                styled_label(
                    ui,
                    &s("n_periods").replacen("%1$d", &form.rows.len().to_string(), 1),
                    TypeToken::BodySmall,
                    scheme.on_surface_variant,
                );
                if add_period_button(ui, scheme).clicked() {
                    change = Some(RowChange::Append);
                }
            });
            for row in &editor_rows {
                ui.horizontal(|ui| {
                    // 节次列基线只读标签(TimeSlotRowItem nodeLabel)。
                    ui.label(s("course_node_format").replacen(
                        "%1$s",
                        &row.row.node.to_string(),
                        1,
                    ));
                    let mut start = row.row.start.clone();
                    ui.vertical(|ui| {
                        styled_label(
                            ui,
                            &s("start_label"),
                            TypeToken::LabelSmall,
                            scheme.on_surface_variant,
                        );
                        if ui
                            .add(egui::TextEdit::singleline(&mut start).desired_width(64.0))
                            .changed()
                        {
                            change = Some(RowChange::Time(row.row.node, Some(start.clone()), None));
                        }
                    });
                    let mut end = row.row.end.clone();
                    ui.vertical(|ui| {
                        styled_label(
                            ui,
                            &s("end_label"),
                            TypeToken::LabelSmall,
                            scheme.on_surface_variant,
                        );
                        if ui
                            .add(egui::TextEdit::singleline(&mut end).desired_width(64.0))
                            .changed()
                        {
                            change = Some(RowChange::Time(row.row.node, None, Some(end.clone())));
                        }
                    });
                    if can_delete {
                        // contentDescription=delete_period(:719) 平台面记档:
                        // 图标实体 REMOVE_CIRCLE_OUTLINE_OUTLINED 承载语义身份。
                        if icon_action_button(
                            ui,
                            &crate::render::icons::REMOVE_CIRCLE_OUTLINE_OUTLINED,
                            scheme.error,
                        )
                        .clicked()
                        {
                            change = Some(RowChange::Delete(row.row.node));
                        }
                    } else {
                        // 单行禁删守卫(:727 Spacer touchTarget): 占位无入口。
                        ui.allocate_exact_size(
                            egui::vec2(ACTION_TOUCH_TARGET_DP, ACTION_TOUCH_TARGET_DP),
                            egui::Sense::hover(),
                        );
                    }
                });
                if sleepy_core::format::kotlin_is_blank(&row.row.start)
                    && sleepy_core::format::kotlin_is_blank(&row.row.end)
                {
                    styled_label(
                        ui,
                        &s("timeslot_row_blank_hint"),
                        TypeToken::BodySmall,
                        scheme.on_surface_variant,
                    );
                }
                if let Some(conflict) = find_conflict_for_slot(&plain, row.row.node) {
                    styled_label(
                        ui,
                        &conflict.error_message(),
                        TypeToken::BodySmall,
                        scheme.error,
                    );
                }
            }
            if let Some(change) = change {
                let new_rows: Vec<ManualEditorRow> = match change {
                    RowChange::Append => append_empty_row(&editor_rows),
                    RowChange::Delete(node) => remove_and_renumber(&editor_rows, node),
                    RowChange::Time(node, start, end) => {
                        update_manual_row_time(&editor_rows, node, start.as_deref(), end.as_deref())
                    }
                };
                // onRowsChange(EditTableScreen.kt:319-334): rows 写回 +
                // resolveAutoPeriodConfig 同步(None 保旧配置)。
                form.rows = editor.commit_editor_rows(new_rows);
                form.stored_config =
                    resolve_auto_period_config(&form.rows, form.stored_config.as_ref())
                        .or_else(|| form.stored_config.clone());
            }
        }
        TimeSlotEditorMode::Auto => {
            let config = form.stored_config.clone().unwrap_or_default();
            let mut new_config: Option<SmartPeriodConfig> = None;
            show_smart_period_editor(ui, scheme, editor, &config, &mut new_config);
            if let Some(candidate) = new_config {
                // onSmartConfigChange(EditTableScreen.kt:336-349)。
                form.stored_config = Some(candidate);
            }
        }
        TimeSlotEditorMode::PeriodTable => {
            // PeriodTableBindTab(:280-313): 未绑定 + 全部作息表; 零写库。
            if ui
                .add(egui::RadioButton::new(
                    selected_bind.is_none(),
                    s("period_table_unbound"),
                ))
                .clicked()
            {
                action = Some(EditTableAction::SelectPeriodBind(None));
            }
            for (id, name, nodes_per_day) in period_options {
                let subtitle =
                    s("period_table_nodes_count").replacen("%1$d", &nodes_per_day.to_string(), 1);
                if ui
                    .add(egui::RadioButton::new(
                        selected_bind == Some(*id),
                        format!("{name} · {subtitle}"),
                    ))
                    .clicked()
                {
                    action = Some(EditTableAction::SelectPeriodBind(Some(*id)));
                }
            }
        }
    }
    // LaunchedEffect(mode, smartConfig)(:193-197 Bug 2 fix)同步折算:
    // Auto+合法配置 → merge 派生行写回(保存的 timeJson 必来自自动模式数据)。
    if let Some(merged) = auto_derive_sync(editor.mode, &form.rows, form.stored_config.as_ref()) {
        if merged != form.rows {
            form.rows = merged.clone();
            editor.editor_rows = Some(merged.iter().cloned().map(ManualEditorRow::from).collect());
            form.stored_config =
                resolve_auto_period_config(&form.rows, form.stored_config.as_ref())
                    .or_else(|| form.stored_config.clone());
        }
    }
    action
}

/// 编辑课表页表单(EditTableScreen 消费面): 名称/开始日期/周数/节次行/策略组。
/// 草稿字段直接绑定 EditTableForm(模型持有), 本层只画控件与回传动作。
/// 旧签名委托入口: 无会话态调用方(既有直调锁)以默认编辑器态折算。
pub fn show_edit_table_form(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    form: &mut EditTableForm,
    pending_policy: SchedulePolicy,
    delete_visible: bool,
) -> Option<EditTableAction> {
    let mut editor = TimeSlotEditorUiState::default();
    show_edit_table_form_with_editor(
        ui,
        scheme,
        form,
        pending_policy,
        delete_visible,
        &mut editor,
        &[],
        None,
    )
}

/// 带 TimeSlotEditor 会话态的编辑表单(main.rs 消费入口): 节次段整体走
/// show_time_slot_editor(TimeSlotEditor.kt:186-247 三 Tab), 其余段不变。
#[allow(clippy::too_many_arguments)]
pub fn show_edit_table_form_with_editor(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    form: &mut EditTableForm,
    pending_policy: SchedulePolicy,
    delete_visible: bool,
    editor: &mut TimeSlotEditorUiState,
    period_options: &[(i64, String, i32)],
    selected_bind: Option<i64>,
) -> Option<EditTableAction> {
    let mut action = None;
    egui::Frame::new()
        .inner_margin(egui::Margin::same(16))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 12.0;
            ui.label(crate::render::strings::resolve_string("edit_table_name"));
            ui.add(egui::TextEdit::singleline(&mut form.name));
            ui.label(crate::render::strings::resolve_string(
                "edit_table_start_date",
            ));
            ui.add(egui::TextEdit::singleline(&mut form.start_date));
            ui.label(crate::render::strings::resolve_string(
                "edit_table_max_week",
            ));
            ui.add(egui::TextEdit::singleline(&mut form.max_week_text));
            ui.separator();
            ui.label(crate::render::strings::resolve_string("time_slot_rows"));
            if let Some(editor_action) =
                show_time_slot_editor(ui, scheme, form, editor, period_options, selected_bind)
            {
                action = Some(editor_action);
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
            if delete_visible
                && ui
                    .add(egui::Button::new(crate::render::strings::resolve_string(
                        "edit_table_delete",
                    )))
                    .clicked()
            {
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
        styled_label(
            ui,
            &display.summary,
            TypeToken::BodyMedium,
            scheme.on_surface,
        );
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
