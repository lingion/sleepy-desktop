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

use crate::render::icons::{
    paint_icon, CHECK_OUTLINED, DELETE_OUTLINED, EXPAND_MORE_OUTLINED, INFO_OUTLINED,
    KEYBOARD_ARROW_DOWN_ROUNDED, KEYBOARD_ARROW_RIGHT_ROUNDED, KEYBOARD_ARROW_UP_ROUNDED,
};
use crate::render::measure::TextMeasurer as _;
use crate::render::strings::format_string;
use crate::screens::manage::courses::CourseGroup;
use crate::screens::manage::edit_table::{
    assignment_cards_per_row, auto_derive_sync, break_display_label, duration_display_label,
    number_field_input, remap_assignments_after_deletion, smart_editor_update_config,
    EditTableForm, SchedulePolicy, TimeSlotEditorMode, TimeSlotEditorSession,
    TimeSlotEditorUiState,
};
use crate::screens::manage::periods::period_bound_subtitle;
use crate::screens::manage::tables::jw_update_entry_visible;
use crate::screens::today::model::{current_short_day_name, short_node_string};
use crate::theme::metrics::REGULAR_BUTTON_HEIGHT_DP;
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
    format!(
        "{} · {}",
        current_short_day_name(course.day),
        format_string(
            "course_week_range",
            &[
                &short_node_string(course),
                &course.start_week.to_string(),
                &course.end_week.to_string(),
            ],
        )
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
                .min_size(egui::vec2(ui.available_width(), REGULAR_BUTTON_HEIGHT_DP));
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

/// 标题 Medium 字重(PeriodTablesScreen.kt:158 itemStyle.copy(fontWeight=Medium)):
/// 字号/行高/字距沿用 token 档位, 仅字族换成 Medium(与 `styled_label` 同类手法,
/// 本文件已有先例见 `theme::fonts::medium_family` 的其余调用点)。
fn styled_label_medium(ui: &mut egui::Ui, text: &str, token: TypeToken, color: Color32) {
    let mut format = text_format(token);
    format.font_id.family = crate::theme::fonts::medium_family();
    format.color = color;
    let job = egui::text::LayoutJob::single_section(text.to_string(), format);
    ui.add(egui::Label::new(job));
}

/// 整宽图标+文案按钮(SleepyGlassActionButton 默认内容 Row: Icon + Spacer(8dp) +
/// Text, Button 默认把内容水平/垂直居中)。本文件/`period_edit.rs` 各自一份
/// (与 `styled_label` 同款仓库既有约定, 不跨文件共享)。
fn icon_label_button(
    ui: &mut egui::Ui,
    icon: &crate::render::icons::Icon,
    icon_size: f32,
    label: &str,
    fill: Color32,
    content_color: Color32,
    corner: f32,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), REGULAR_BUTTON_HEIGHT_DP),
        egui::Sense::click(),
    );
    ui.painter().rect_filled(
        rect,
        egui::CornerRadius::same(corner as u8),
        if response.hovered() {
            fill.gamma_multiply(0.92)
        } else {
            fill
        },
    );
    let mut format = text_format(TypeToken::LabelLarge);
    format.color = content_color;
    let galley = ui
        .painter()
        .layout_job(egui::text::LayoutJob::single_section(
            label.to_owned(),
            format,
        ));
    let gap = 8.0;
    let total_w = icon_size + gap + galley.size().x;
    let start_x = rect.center().x - total_w * 0.5;
    let icon_rect = egui::Rect::from_min_size(
        egui::pos2(start_x, rect.center().y - icon_size * 0.5),
        egui::vec2(icon_size, icon_size),
    );
    crate::render::icons::paint_icon(ui.painter(), icon, icon_rect, content_color);
    let text_pos = egui::pos2(
        start_x + icon_size + gap,
        rect.center().y - galley.size().y * 0.5,
    );
    ui.painter().galley(text_pos, galley, content_color);
    response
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
                let mut row_action: Option<PeriodsPageAction> = None;
                let glass = style == UiStyle::LiquidGlass;
                let scene = glass.then(|| super::settings::settings_backdrop(ui));
                let carrier = glass.then(|| ui.painter().add(egui::Shape::Noop));
                let state_layer = glass.then(|| ui.painter().add(egui::Shape::Noop));
                let frame_resp = egui::Frame::new()
                    .fill(if glass {
                        Color32::TRANSPARENT
                    } else {
                        scheme.surface_container
                    })
                    .corner_radius(period_row_corner(style))
                    .inner_margin(egui::Margin::symmetric(
                        LIST_INSET_DP as i8,
                        if glass { 12 } else { LIST_INSET_DP as i8 },
                    ))
                    .show(ui, |ui| {
                        if glass {
                            ui.set_min_height(44.0);
                        }
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                // :158 itemStyle.copy(fontWeight=Medium)。
                                styled_label_medium(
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
                                    // 复制按钮先消费点击(行点击在本块之后才注册),
                                    // 命中复制/编辑按钮时各自落自己的动作, 不再落行点击
                                    // ("行内复制按钮不能同时触发编辑")。
                                    if icon_button(ui, edit_icon).clicked() {
                                        row_action = Some(PeriodsPageAction::Edit(period.id));
                                    }
                                    if icon_button(ui, copy_icon).clicked() {
                                        row_action = Some(PeriodsPageAction::Copy(period.id));
                                    }
                                },
                            );
                        });
                    });
                if let (Some(carrier), Some(scene)) = (carrier, scene) {
                    let shape = super::settings::settings_material_shape(
                        ui,
                        scheme,
                        frame_resp.response.rect,
                        [period_row_corner(style); 4],
                        sleepy_glass::control::GlassControl::default(),
                        scene,
                    );
                    ui.painter().set(carrier, shape);
                }
                if glass {
                    // 仅液态玻璃主题整行可点进入编辑(PeriodTablesScreen.kt:134-158
                    // `SettingsListRow(onClick = openEdit)` 整行可点; 经典主题的
                    // `Row` 无 `clickable`, 只能点编辑图标) — 行级 interact
                    // 最后注册, 按钮已消费的点击不会走到这里。
                    let row = ui.interact(
                        frame_resp.response.rect,
                        ui.scope_id().with(("period_row", period.id)),
                        egui::Sense::click(),
                    );
                    if row.hovered() || row.is_pointer_button_down_on() {
                        if let Some(state_layer) = state_layer {
                            ui.painter().set(
                                state_layer,
                                egui::Shape::rect_filled(
                                    frame_resp.response.rect,
                                    period_row_corner(style),
                                    super::theme::with_alpha(scheme.on_surface, 0.08),
                                ),
                            );
                        }
                    }
                    if row_action.is_none() && row.clicked() {
                        row_action = Some(PeriodsPageAction::Edit(period.id));
                    }
                }
                if action.is_none() {
                    action = row_action;
                }
            }
            let glass = style == UiStyle::LiquidGlass;
            let add_icon = if glass {
                &crate::render::icons::ADD_ROUNDED
            } else {
                &crate::render::icons::ADD_OUTLINED
            };
            let add_response = if glass {
                ui.add_space(12.0);
                let response = super::settings::show_settings_action_button(
                    ui,
                    scheme,
                    crate::screens::mine::settings::layout::SettingsStyle::resolve(true, true),
                    "period_table_new",
                    false,
                    true,
                    Some(add_icon),
                );
                ui.add_space(12.0);
                response
            } else {
                icon_label_button(
                    ui,
                    add_icon,
                    18.0,
                    &s("period_table_new"),
                    scheme.primary,
                    scheme.on_primary,
                    corner_radius(ShapeToken::Large),
                )
            };
            if add_response.clicked() {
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
    /// 待执行提示条「修改」按钮点击(PendingPolicyBanner.kt onClick =
    /// openConflictSheet): 重新打开三选项面板, 已选策略/草稿不清。
    ModifyPolicy,
    /// 作息表 Tab 选择(TimeSlotEditor.kt:232-236 onSelectPeriodTable):
    /// None = 未绑定; 选中态由调用方持有(pendingBind), 组件内零写库。
    SelectPeriodBind(Option<i64>),
    /// 调休入口行点击(EditTableScreen.kt:360-366 `AppearanceNavigationRow`
    /// `onClick = { onOpenHoliday(table.id) }`): 携带课表编号归调用方持有
    /// (本函数已知 table.id 来自调用方, 不在组件内重复传参), 组件内零写库。
    OpenHoliday,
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
/// 内边距窄容器为 8、否则 24; 宽度按 LabelMedium 实测排版宽度计算。
fn add_period_button(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    narrow: bool,
) -> egui::Response {
    let label = s("add_period");
    let padding = if narrow { 8.0 } else { 24.0 };
    let width = add_period_button_width(ui, scheme, narrow);
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, 36.0), egui::Sense::click());
    let fill = if response.hovered() {
        scheme.secondary
    } else {
        scheme.secondary_container
    };
    ui.painter()
        .rect_filled(rect, corner_radius(ShapeToken::Medium), fill);
    let icon_rect = egui::Rect::from_min_size(
        egui::pos2(rect.left() + padding, rect.center().y - 9.0),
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

fn add_period_button_width(ui: &egui::Ui, scheme: &WakeUpColorScheme, narrow: bool) -> f32 {
    let padding = if narrow { 8.0 } else { 24.0 };
    let text_width = ui
        .painter()
        .layout_no_wrap(
            s("add_period"),
            text_format(TypeToken::LabelMedium).font_id,
            scheme.on_secondary_container,
        )
        .size()
        .x;
    2.0 * padding + 18.0 + 4.0 + text_width
}

fn cell_builder(rect: egui::Rect) -> egui::UiBuilder {
    egui::UiBuilder::new()
        .max_rect(rect)
        .layout(egui::Layout::left_to_right(egui::Align::Center))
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
    width: Option<f32>,
    value: i32,
    make_candidate: impl Fn(i32) -> SmartPeriodConfig,
    new_config: &mut Option<SmartPeriodConfig>,
) {
    let old_buffer = editor.number_buffer(key, value);
    let mut buffer = old_buffer.clone();
    // SmartPeriodEditor.kt:592-640 NumberField: label 非空且容器窄于 160dp 时走紧凑
    // 布局(标签在上、单位在右), 否则走标准 TextField(标签浮动、unit 当 suffix)。
    let compact = !label.is_empty() && ui.available_width() < 160.0;
    let text_response = if compact {
        ui.vertical(|ui| {
            styled_label(ui, label, TypeToken::LabelSmall, scheme.on_surface_variant);
            crate::render::filled_text_field::filled_text_field(
                ui,
                scheme,
                &mut buffer,
                crate::render::filled_text_field::FilledTextFieldOptions {
                    suffix: if unit.is_empty() { None } else { Some(unit) },
                    id_salt: Some(key),
                    width,
                    ..Default::default()
                },
            )
        })
        .inner
    } else {
        crate::render::filled_text_field::filled_text_field(
            ui,
            scheme,
            &mut buffer,
            crate::render::filled_text_field::FilledTextFieldOptions {
                label: if label.is_empty() { None } else { Some(label) },
                suffix: if unit.is_empty() { None } else { Some(unit) },
                id_salt: Some(key),
                width,
                ..Default::default()
            },
        )
    };
    if text_response.text.changed() {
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
        None,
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
        None,
        config.total_periods,
        |n| SmartPeriodConfig {
            total_periods: n,
            ..config.clone()
        },
        new_config,
    );
    // 第一节开始(:144-150): B04/G07-011 接线, TimePickerField 弹 24h 表盘。
    ui.horizontal(|ui| {
        let mut start = config.start_time.clone();
        if crate::render::time_picker_field::time_field_with_dialog(
            ui,
            scheme,
            egui::Id::unique("smart_period_first_start"),
            &mut start,
            &s("edit_period_first_start"),
            64.0,
            false,
        ) {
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
                        // SmartPeriodEditor.kt:421-430: 数字框宽 110，尾部另留删除钮。
                        // 若取尽 available_width，后面的 48dp + 间距会逐帧撑宽 Area。
                        let field_width = 110.0_f32.min(
                            (ui.available_width()
                                - ACTION_TOUCH_TARGET_DP
                                - ui.spacing().item_spacing.x)
                                .max(0.0),
                        );
                        smart_number_field(
                            ui,
                            scheme,
                            editor,
                            &format!("dur#{group_idx}_min"),
                            "",
                            &s("unit_minutes"),
                            Some(field_width),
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
                        let field_width = 110.0_f32.min(
                            (ui.available_width()
                                - ACTION_TOUCH_TARGET_DP
                                - ui.spacing().item_spacing.x)
                                .max(0.0),
                        );
                        smart_number_field(
                            ui,
                            scheme,
                            editor,
                            &format!("break#{group_idx}_min"),
                            "",
                            &s("unit_minutes"),
                            Some(field_width),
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
                        .min_size(egui::vec2(48.0, REGULAR_BUTTON_HEIGHT_DP)),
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
            let full = ui.available_width();
            let narrow = full < 240.0;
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
            let title_inset = if narrow { 4.0 } else { 12.0 };
            let (title_rect, _) =
                ui.allocate_exact_size(egui::vec2(full, 36.0), egui::Sense::hover());
            ui.painter().text(
                egui::pos2(title_rect.left() + title_inset, title_rect.center().y),
                egui::Align2::LEFT_CENTER,
                s("n_periods").replacen("%1$d", &form.rows.len().to_string(), 1),
                text_format(TypeToken::BodySmall).font_id,
                scheme.on_surface_variant,
            );
            let button_width = add_period_button_width(ui, scheme, narrow);
            let button_rect = egui::Rect::from_min_size(
                egui::pos2(
                    title_rect.right() - title_inset - button_width,
                    title_rect.top(),
                ),
                egui::vec2(button_width, 36.0),
            );
            ui.scope_builder(egui::UiBuilder::new().max_rect(button_rect), |ui| {
                if add_period_button(ui, scheme, narrow).clicked() {
                    change = Some(RowChange::Append);
                }
            });
            ui.allocate_rect(title_rect, egui::Sense::hover());
            ui.add_space((6.0 - ui.spacing().item_spacing.y).max(0.0));
            let list_inset = if narrow { 4 } else { 10 };
            let row_pad = if narrow { 4.0 } else { 10.0 };
            let gap = if narrow { 4.0 } else { 8.0 };
            let label_width = if narrow { 20.0 } else { 44.0 };
            egui::Frame::new()
                .fill(scheme.surface_container_low)
                .corner_radius(corner_radius(ShapeToken::Large))
                .inner_margin(egui::Margin::same(list_inset))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for (index, row) in editor_rows.iter().enumerate() {
                        if index > 0 {
                            ui.add_space(10.0);
                        }
                        ui.push_id(row.row.node, |ui| {
                            let row_width = ui.available_width();
                            let (row_rect, _) = ui.allocate_exact_size(
                                egui::vec2(row_width, 56.0 + 16.0),
                                egui::Sense::hover(),
                            );
                            let field_width = ((row_width
                                - 2.0 * row_pad
                                - label_width
                                - ACTION_TOUCH_TARGET_DP
                                - 3.0 * gap)
                                / 2.0)
                                .max(1.0);
                            let column = |left: f32, width: f32| {
                                egui::Rect::from_min_max(
                                    egui::pos2(left, row_rect.top() + 8.0),
                                    egui::pos2(left + width, row_rect.bottom() - 8.0),
                                )
                            };
                            let label_left = row_rect.left() + row_pad;
                            let start_left = label_left + label_width + gap;
                            let end_left = start_left + field_width + gap;
                            let delete_left = end_left + field_width + gap;
                            ui.scope_builder(cell_builder(column(label_left, label_width)), |ui| {
                                // 节次列基线只读标签(TimeSlotRowItem nodeLabel)。
                                let node_text = if narrow {
                                    row.row.node.to_string()
                                } else {
                                    s("course_node_format").replacen(
                                        "%1$s",
                                        &row.row.node.to_string(),
                                        1,
                                    )
                                };
                                let mut format = text_format(if narrow {
                                    TypeToken::LabelSmall
                                } else {
                                    TypeToken::BodyMedium
                                });
                                format.color = scheme.on_surface;
                                ui.add(
                                    egui::Label::new(egui::text::LayoutJob::single_section(
                                        node_text, format,
                                    ))
                                    .extend(),
                                );
                            });
                            ui.scope_builder(cell_builder(column(start_left, field_width)), |ui| {
                                let mut start = row.row.start.clone();
                                let start_label = s("start_label");
                                let start_salt = format!("row_start_{}", row.row.node);
                                if crate::render::filled_text_field::filled_text_field(
                                    ui,
                                    scheme,
                                    &mut start,
                                    crate::render::filled_text_field::FilledTextFieldOptions {
                                        label: Some(&start_label),
                                        width: Some(field_width),
                                        id_salt: Some(&start_salt),
                                        compact: true,
                                        ..Default::default()
                                    },
                                )
                                .text
                                .changed()
                                {
                                    change = Some(RowChange::Time(
                                        row.row.node,
                                        Some(start.clone()),
                                        None,
                                    ));
                                }
                            });
                            ui.scope_builder(cell_builder(column(end_left, field_width)), |ui| {
                                let mut end = row.row.end.clone();
                                let end_label = s("end_label");
                                let end_salt = format!("row_end_{}", row.row.node);
                                if crate::render::filled_text_field::filled_text_field(
                                    ui,
                                    scheme,
                                    &mut end,
                                    crate::render::filled_text_field::FilledTextFieldOptions {
                                        label: Some(&end_label),
                                        width: Some(field_width),
                                        id_salt: Some(&end_salt),
                                        compact: true,
                                        ..Default::default()
                                    },
                                )
                                .text
                                .changed()
                                {
                                    change = Some(RowChange::Time(
                                        row.row.node,
                                        None,
                                        Some(end.clone()),
                                    ));
                                }
                            });
                            ui.scope_builder(
                                cell_builder(column(delete_left, ACTION_TOUCH_TARGET_DP)),
                                |ui| {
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
                                            egui::vec2(
                                                ACTION_TOUCH_TARGET_DP,
                                                ACTION_TOUCH_TARGET_DP,
                                            ),
                                            egui::Sense::hover(),
                                        );
                                    }
                                },
                            );
                            ui.allocate_rect(row_rect, egui::Sense::hover());
                            if sleepy_core::format::kotlin_is_blank(&row.row.start)
                                && sleepy_core::format::kotlin_is_blank(&row.row.end)
                            {
                                ui.horizontal(|ui| {
                                    ui.add_space(12.0);
                                    styled_label(
                                        ui,
                                        &s("timeslot_row_blank_hint"),
                                        TypeToken::BodySmall,
                                        scheme.on_surface_variant,
                                    );
                                });
                                ui.add_space(4.0);
                            }
                            if let Some(conflict) = find_conflict_for_slot(&plain, row.row.node) {
                                ui.horizontal(|ui| {
                                    ui.add_space(12.0);
                                    styled_label(
                                        ui,
                                        &conflict.error_message(),
                                        TypeToken::BodySmall,
                                        scheme.error,
                                    );
                                });
                                ui.add_space(4.0);
                            }
                        });
                    }
                });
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
    // 无会话态调用方占位 today: 本委托入口无真实时钟来源, 仅影响日期
    // 弹窗"今天"描边, 取 1970-01-01 占位(同
    // screens/mine/settings/holiday_edit_dialog.rs `DatePopup::default` 的
    // epoch 占位先例, 不会被实际读取)。
    let today = chrono::NaiveDate::from_ymd_opt(1970, 1, 1).expect("valid epoch date");
    show_edit_table_form_with_editor(
        ui,
        scheme,
        form,
        pending_policy,
        delete_visible,
        false,
        None,
        &mut editor,
        &[],
        None,
        today,
    )
}

/// 调休入口行(`AppearanceNavigationRow` 经典分支, `AppearanceNavigationRow.kt:38-59`):
/// 整行圆角卡(bg surfaceContainer, shape medium=12), 横向内边距 16、纵向内边距 16,
/// 标题左对齐占满剩余宽, 行尾箭头 KEYBOARD_ARROW_RIGHT_ROUNDED(:52-57, tint
/// onSurfaceVariant, 不乘 inactive alpha, 行不带 disabled 态)。glasmio 分支
/// (`SettingsGroupedList`/`SettingsListRow`)桌面未落地的 isGlasmioSettings 判据不在本函数
/// 消费(与本文件其余管理页族同口径, 只画经典分支), 真实实现与接线归本批(I)。
fn paint_holiday_entry_row(ui: &mut egui::Ui, scheme: &WakeUpColorScheme) -> bool {
    let title = crate::render::strings::resolve_string("settings_holiday_title_rules");
    let frame = egui::Frame::new()
        .fill(scheme.surface_container)
        .corner_radius(egui::CornerRadius::same(
            corner_radius(ShapeToken::Medium) as u8
        ))
        .inner_margin(egui::Margin::symmetric(16, 16));
    let mut clicked = false;
    let inner = frame.show(ui, |ui| {
        ui.horizontal(|ui| {
            styled_label(ui, &title, TypeToken::BodyLarge, scheme.on_surface);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(20.0, 20.0), egui::Sense::hover());
                paint_icon(
                    ui.painter(),
                    &KEYBOARD_ARROW_RIGHT_ROUNDED,
                    rect,
                    scheme.on_surface_variant,
                );
            });
        });
    });
    if ui
        .interact(
            inner.response.rect,
            ui.scope_id().with("edit_table_holiday"),
            egui::Sense::click(),
        )
        .clicked()
    {
        clicked = true;
    }
    clicked
}

/// 表单卡圆角(EditTableScreen.kt :281-283): 经典 extraLarge(28), 液态玻璃
/// FlClashGlassShape(26f)。
fn form_card_corner(glass: bool) -> f32 {
    if glass {
        LIQUID_CARD_CORNER_DP
    } else {
        corner_radius(ShapeToken::ExtraLarge)
    }
}

/// 卡标题(CardSection 标题行, 对位设置页卡片标题字阶: TitleSmall Bold
/// on_surface, settings.rs `styled_bold_label` 同款, 本文件不引入跨文件私有
/// 依赖, 原地复刻)。
fn card_title_label(ui: &mut egui::Ui, text: &str, color: Color32) {
    let mut format = text_format(TypeToken::TitleSmall);
    format.font_id.family = crate::theme::fonts::bold_family();
    format.color = color;
    let text = crate::render::strings::resolve_string(text);
    ui.add(egui::Label::new(egui::text::LayoutJob::single_section(
        text, format,
    )));
}

/// 开始日期弹窗帧间记忆态(同 render/time_picker_field.rs `DialogMemory`
/// 先例): 是否打开 + 当前编辑中的日期选择器状态。
#[derive(Clone, Debug, Default, PartialEq)]
struct StartDatePickerMemory {
    open: bool,
    state: Option<crate::render::date_time_pickers::DatePickerState>,
}

/// 开始日期字段 + 弹窗接线(DateTimePickers.kt `DatePickerField` 对照):
/// `open_now` 为真时用当前 `form.start_date` 定位弹窗展示月份, 但不预选
/// 日期(安卓语义: 刚打开直接点确定只关弹窗不写值, `DatePickerState.selected`
/// 可表达未选态, 故不必借当前输入值兜底初选); 确认写回 yyyy-MM-dd,
/// 取消/点遮罩/Esc 均不改值。外壳统一走 `show_date_picker_modal`。
fn paint_start_date_picker_dialog(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    glass: bool,
    form: &mut EditTableForm,
    today: chrono::NaiveDate,
    open_now: bool,
) {
    use crate::render::date_time_pickers::{
        show_date_picker_modal, DatePickerOutcome, DatePickerState,
    };
    let id = ui.make_persistent_id("edit_table_start_date_dialog");
    let mut memory: StartDatePickerMemory = ui.memory(|m| m.data.get_temp(id)).unwrap_or_default();

    if open_now {
        let mut state = DatePickerState::from_value(&form.start_date, today);
        state.selected = None;
        memory.open = true;
        memory.state = Some(state);
    }

    if memory.open {
        let mut state = memory
            .state
            .clone()
            .unwrap_or_else(|| DatePickerState::from_value(&form.start_date, today));
        let mut keep_open = true;
        let theme = crate::render::dialog_shell::current_dialog_theme(ui.ctx()).unwrap_or(
            crate::render::dialog_shell::DialogTheme {
                style: if glass {
                    crate::shell::nav::UiStyle::LiquidGlass
                } else {
                    crate::shell::nav::UiStyle::Classic
                },
                dark: ui.visuals().dark_mode,
                tier: None,
            },
        );
        let outcome = show_date_picker_modal(
            ui.ctx(),
            scheme,
            &mut state,
            theme,
            id.with("modal"),
            &|_| true,
        );
        match outcome {
            DatePickerOutcome::Confirm(text) => {
                form.start_date = text;
                keep_open = false;
            }
            DatePickerOutcome::Cancel => {
                keep_open = false;
            }
            DatePickerOutcome::None => {}
        }
        memory.open = keep_open;
        memory.state = if keep_open { Some(state) } else { None };
    } else {
        memory.state = None;
    }

    ui.memory_mut(|m| m.data.insert_temp(id, memory));
}

/// 基础信息卡(CardSection edit_table_basic_info): 标题下 12 间距, 三个输入框
/// 间距 12, 输入框本身不改, 开始日期行外加日历图标按钮与弹窗。出错态
/// (EditTableScreen.kt 错误分流): 周数错误只高亮周数框, 其余错误只高亮
/// 日期框, 课表名框恒不出错。
fn paint_basic_info_card(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    glass: bool,
    form: &mut EditTableForm,
    error: Option<&str>,
    today: chrono::NaiveDate,
) {
    let week_count_error_text = crate::render::strings::resolve_string("edit_table_max_week_error");
    let week_count_error = error == Some(week_count_error_text.as_str());
    let date_error = error.is_some() && !week_count_error;
    egui::Frame::new()
        .fill(scheme.surface_container)
        .corner_radius(form_card_corner(glass))
        .inner_margin(egui::Margin::same(16))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 12.0;
            card_title_label(ui, "edit_table_basic_info", scheme.on_surface);
            let name_label = crate::render::strings::resolve_string("edit_table_name");
            crate::render::filled_text_field::filled_text_field(
                ui,
                scheme,
                &mut form.name,
                crate::render::filled_text_field::FilledTextFieldOptions {
                    label: Some(&name_label),
                    id_salt: Some("edit_table_name"),
                    ..Default::default()
                },
            );
            // 开始日期行(安卓一横排竖直居中: 填充框占满剩余宽 + 4dp 间距 +
            // 48dp 图标按钮, 图标在框外非 trailing_icon)。item_spacing.x 清零
            // 避免默认间距叠加 add_space(4) 导致双倍间隙。
            let start_date_label = crate::render::strings::resolve_string("edit_table_start_date");
            let select_date_label = crate::render::strings::resolve_string("select_date");
            let mut date_icon_clicked = false;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                let field_width = (ui.available_width() - 4.0 - ACTION_TOUCH_TARGET_DP).max(0.0);
                crate::render::filled_text_field::filled_text_field(
                    ui,
                    scheme,
                    &mut form.start_date,
                    crate::render::filled_text_field::FilledTextFieldOptions {
                        label: Some(&start_date_label),
                        id_salt: Some("edit_table_start_date"),
                        error: date_error,
                        width: Some(field_width),
                        ..Default::default()
                    },
                );
                ui.add_space(4.0);
                let (rect, response) = ui.allocate_exact_size(
                    egui::vec2(ACTION_TOUCH_TARGET_DP, ACTION_TOUCH_TARGET_DP),
                    egui::Sense::click(),
                );
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Button, true, select_date_label.clone())
                });
                let icon_rect = egui::Rect::from_center_size(rect.center(), egui::vec2(24.0, 24.0));
                paint_icon(
                    ui.painter(),
                    &crate::render::icons::CALENDAR_MONTH_OUTLINED,
                    icon_rect,
                    scheme.primary,
                );
                if response.clicked() {
                    date_icon_clicked = true;
                }
            });
            paint_start_date_picker_dialog(ui, scheme, glass, form, today, date_icon_clicked);
            let max_week_label = crate::render::strings::resolve_string("edit_table_max_week");
            form.max_week_text.retain(|ch| ch.is_ascii_digit());
            crate::render::filled_text_field::filled_text_field(
                ui,
                scheme,
                &mut form.max_week_text,
                crate::render::filled_text_field::FilledTextFieldOptions {
                    label: Some(&max_week_label),
                    id_salt: Some("edit_table_max_week"),
                    error: week_count_error,
                    ..Default::default()
                },
            );
        });
}

/// 任意进度旋转图标(choice_menu.rs `paint_rotated_icon` 只支持 0/180 两态,
/// 本函数支持连续 progress∈[0,1] 以配合 animate_bool_with_time 动画)。
fn paint_icon_rotated_progress(
    painter: &egui::Painter,
    icon: &crate::render::icons::Icon,
    rect: egui::Rect,
    tint: Color32,
    progress: f32,
) {
    if progress <= 0.0 {
        paint_icon(painter, icon, rect, tint);
        return;
    }
    let angle = progress * std::f32::consts::PI;
    let (sin, cos) = angle.sin_cos();
    let mut mesh = crate::render::icons::icon_mesh(icon, rect, tint);
    let center = rect.center();
    for vertex in &mut mesh.vertices {
        let v = vertex.pos - center;
        vertex.pos = center + egui::vec2(v.x * cos - v.y * sin, v.x * sin + v.y * cos);
    }
    painter.add(egui::Shape::mesh(mesh));
}

/// 节次卡表头(EditTableScreen.kt :284-320 AccordionHeader 两行 + 24dp 箭头):
/// 第一行标题同卡标题字阶, 第二行 BodySmall on_surface_variant 节数+展开态
/// 文案; 整行可点, 返回是否被点击(调用方据此切换折叠态)。箭头经典主题用
/// EXPAND_MORE_OUTLINED 按 animate_bool_with_time 连续旋转 0°→180°
/// (AccordionChevron, AccordionControls.kt:74-90); 液态玻璃主题换符号不转
/// (单独箭头按钮形态, 现状已对)。
pub(crate) fn paint_time_slots_header(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    glass: bool,
    row_count: usize,
    expanded: bool,
) -> bool {
    const PAD_X: f32 = 16.0;
    const PAD_Y: f32 = 16.0;
    const ARROW_DP: f32 = 24.0;
    const LINE_GAP: f32 = 4.0;
    // 经典 accordionEffectsSpec 未钉死具体数值(基线记 None, 走
    // MaterialTheme.motionScheme 默认档); 桌面取一个近似的 fast 档时长。
    const CHEVRON_ANIM_MS: f32 = 200.0;
    let mut title_format = text_format(TypeToken::TitleSmall);
    title_format.font_id.family = crate::theme::fonts::bold_family();
    title_format.color = scheme.on_surface;
    let title_galley = ui
        .painter()
        .layout_job(egui::text::LayoutJob::single_section(
            crate::render::strings::resolve_string("edit_table_time_slots"),
            title_format,
        ));
    let state_key = if expanded { "collapse" } else { "expand" };
    let subtitle_text = format!(
        "{} · {}",
        crate::render::strings::resolve_string("n_periods").replacen(
            "%1$d",
            &row_count.to_string(),
            1
        ),
        crate::render::strings::resolve_string(state_key),
    );
    let mut subtitle_format = text_format(TypeToken::BodySmall);
    subtitle_format.color = scheme.on_surface_variant;
    let subtitle_galley = ui
        .painter()
        .layout_job(egui::text::LayoutJob::single_section(
            subtitle_text,
            subtitle_format,
        ));
    let content_h = title_galley.size().y + LINE_GAP + subtitle_galley.size().y;
    let header_h = (content_h + 2.0 * PAD_Y).max(48.0);
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), header_h),
        egui::Sense::click(),
    );
    let text_x = rect.min.x + PAD_X;
    let text_top = rect.center().y - content_h * 0.5;
    ui.painter().galley(
        egui::pos2(text_x, text_top),
        title_galley.clone(),
        scheme.on_surface,
    );
    ui.painter().galley(
        egui::pos2(text_x, text_top + title_galley.size().y + LINE_GAP),
        subtitle_galley.clone(),
        scheme.on_surface_variant,
    );
    let icon_rect = egui::Rect::from_center_size(
        egui::pos2(rect.max.x - PAD_X - ARROW_DP * 0.5, rect.center().y),
        egui::vec2(ARROW_DP, ARROW_DP),
    );
    if glass {
        let icon = if expanded {
            &KEYBOARD_ARROW_UP_ROUNDED
        } else {
            &KEYBOARD_ARROW_DOWN_ROUNDED
        };
        paint_icon(ui.painter(), icon, icon_rect, scheme.on_surface_variant);
    } else {
        let progress = ui.ctx().animate_bool_with_time(
            ui.scope_id().with("time_slots_chevron"),
            expanded,
            CHEVRON_ANIM_MS / 1000.0,
        );
        paint_icon_rotated_progress(
            ui.painter(),
            &EXPAND_MORE_OUTLINED,
            icon_rect,
            scheme.on_surface_variant,
            progress,
        );
    }
    response.clicked()
}

/// 节次卡(可折叠, 进页默认收起): 表头 + 展开后内容(左右/下内边距 16,
/// 内容即 show_time_slot_editor 原样三 Tab, 几何零变化)。
fn paint_time_slots_card(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    glass: bool,
    form: &mut EditTableForm,
    editor: &mut TimeSlotEditorUiState,
    period_options: &[(i64, String, i32)],
    selected_bind: Option<i64>,
) -> Option<EditTableAction> {
    let mut action = None;
    egui::Frame::new()
        .fill(scheme.surface_container)
        .corner_radius(form_card_corner(glass))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            if paint_time_slots_header(ui, scheme, glass, form.rows.len(), editor.slots_expanded) {
                editor.slots_expanded = !editor.slots_expanded;
            }
            if editor.slots_expanded {
                egui::Frame::new()
                    .inner_margin(egui::Margin {
                        left: 16,
                        right: 16,
                        top: 0,
                        bottom: 16,
                    })
                    .show(ui, |ui| {
                        if let Some(editor_action) = show_time_slot_editor(
                            ui,
                            scheme,
                            form,
                            editor,
                            period_options,
                            selected_bind,
                        ) {
                            action = Some(editor_action);
                        }
                    });
            }
        });
    action
}

/// 整宽图标+文字按钮(保存/删除复用): 图标居左、文字间距 8, 图标+文字整体
/// 水平居中; 高 REGULAR_BUTTON_HEIGHT_DP, 圆角 ShapeToken::Large。
fn icon_text_action_button(
    ui: &mut egui::Ui,
    icon: &crate::render::icons::Icon,
    label_key: &str,
    fill: Color32,
    content: Color32,
) -> bool {
    const ICON_DP: f32 = 20.0;
    const GAP_DP: f32 = 8.0;
    let mut format = text_format(TypeToken::LabelLarge);
    format.color = content;
    let galley = ui
        .painter()
        .layout_job(egui::text::LayoutJob::single_section(
            crate::render::strings::resolve_string(label_key),
            format,
        ));
    let (rect, response) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), REGULAR_BUTTON_HEIGHT_DP),
        egui::Sense::click(),
    );
    ui.painter()
        .rect_filled(rect, corner_radius(ShapeToken::Large), fill);
    let text_size = galley.size();
    let group_w = ICON_DP + GAP_DP + text_size.x;
    let group_left = rect.center().x - group_w * 0.5;
    let icon_rect = egui::Rect::from_min_size(
        egui::pos2(group_left, rect.center().y - ICON_DP * 0.5),
        egui::vec2(ICON_DP, ICON_DP),
    );
    paint_icon(ui.painter(), icon, icon_rect, content);
    let text_pos = egui::pos2(
        group_left + ICON_DP + GAP_DP,
        rect.center().y - text_size.y * 0.5,
    );
    ui.painter().galley(text_pos, galley, content);
    response.clicked()
}

/// 带 TimeSlotEditor 会话态的编辑表单(main.rs 消费入口): 按安卓 LazyColumn
/// 卡片顺序排——基础信息卡/节次卡(可折叠)/调休入口行/错误文字/待执行提示条/
/// 保存按钮/删除按钮, 卡间距 8(SettingsLayout.cardGap), 页面外边距 16。
#[allow(clippy::too_many_arguments)]
pub fn show_edit_table_form_with_editor(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    form: &mut EditTableForm,
    pending_policy: SchedulePolicy,
    delete_visible: bool,
    glass: bool,
    error: Option<&str>,
    editor: &mut TimeSlotEditorUiState,
    period_options: &[(i64, String, i32)],
    selected_bind: Option<i64>,
    today: chrono::NaiveDate,
) -> Option<EditTableAction> {
    let mut action = None;
    egui::Frame::new()
        .inner_margin(egui::Margin::same(16))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 8.0;
            paint_basic_info_card(ui, scheme, glass, form, error, today);
            if let Some(editor_action) = paint_time_slots_card(
                ui,
                scheme,
                glass,
                form,
                editor,
                period_options,
                selected_bind,
            ) {
                action = Some(editor_action);
            }
            // 调休入口行(EditTableScreen.kt:360-366 `AppearanceNavigationRow`,
            // tag=edit_table_holiday): 紧跟节次卡、早于错误文字/提示条/保存, 始终可见。
            if paint_holiday_entry_row(ui, scheme) {
                action = Some(EditTableAction::OpenHoliday);
            }
            // 错误文字(EditTableScreen.kt :369-373): 调休入口行之后、提示条之前。
            if let Some(msg) = error {
                styled_label(ui, msg, TypeToken::BodyMedium, scheme.error);
            }
            // 待执行提示条(PendingPolicyBanner.kt): 策略不再用单选组上屏,
            // 只在保存弹出的三选项面板选过之后才画一条提示, "修改"重开面板。
            if pending_policy != SchedulePolicy::None
                && paint_pending_policy_banner(ui, scheme, glass, pending_policy)
            {
                action = Some(EditTableAction::ModifyPolicy);
            }
            // 保存在前、删除在后(EditTableScreen.kt :506-535 顺序)。
            if icon_text_action_button(
                ui,
                &CHECK_OUTLINED,
                "edit_table_save",
                scheme.primary,
                scheme.on_primary,
            ) {
                action = Some(EditTableAction::Save);
            }
            if delete_visible
                && icon_text_action_button(
                    ui,
                    &DELETE_OUTLINED,
                    "edit_table_delete",
                    scheme.error_container,
                    scheme.on_error_container,
                )
            {
                action = Some(EditTableAction::Delete);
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
/// 待执行策略提示条(PendingPolicyBanner.kt 对照, 整宽卡): secondaryContainer
/// 底, 横16竖12内边距, 经典圆角 ShapeToken::Large / 液态玻璃 26; 左 18dp
/// INFO_OUTLINED(on_secondary_container), 间距8, 中间 BodyMedium 可换行文案,
/// 间距8, 右侧"修改"文字按钮(最小高48, 内边距横12竖6, LabelLarge 半粗
/// primary)。先量按钮宽度, 说明文字按"剩余宽度-按钮宽度-两段间距"的宽度
/// 换行, 不再被按钮挤出卡片; 整行按钮纵向居中。返回按钮是否被点击。
fn paint_pending_policy_banner(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    glass: bool,
    pending_policy: SchedulePolicy,
) -> bool {
    const ICON_DP: f32 = 18.0;
    const GAP_DP: f32 = 8.0;
    const BUTTON_PAD_X: f32 = 12.0;
    let policy_title_key = match pending_policy {
        SchedulePolicy::DetachCopy => "schedule_conflict_option_detach_title",
        SchedulePolicy::CreateNew => "schedule_conflict_option_create_title",
        SchedulePolicy::Sync | SchedulePolicy::None => "schedule_conflict_option_sync_sub_only",
    };
    let policy_title = crate::render::strings::resolve_string(policy_title_key);
    let banner_text = crate::render::strings::resolve_string("schedule_conflict_banner_format")
        .replacen("%1$s", &policy_title, 1);
    let modify_label = crate::render::strings::resolve_string("schedule_conflict_banner_modify");
    let corner = if glass {
        LIQUID_CARD_CORNER_DP
    } else {
        corner_radius(ShapeToken::Large)
    };
    let mut clicked = false;
    egui::Frame::new()
        .fill(scheme.secondary_container)
        .corner_radius(corner)
        .inner_margin(egui::Margin::symmetric(16, 12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            // 先量按钮宽度(半粗 LabelLarge primary), 再决定说明文字换行宽度。
            let mut button_format = text_format(TypeToken::LabelLarge);
            button_format.font_id.family = crate::theme::fonts::medium_family();
            button_format.color = scheme.primary;
            let button_galley = ui
                .painter()
                .layout_job(egui::text::LayoutJob::single_section(
                    modify_label.clone(),
                    button_format,
                ));
            let button_w = button_galley.size().x + BUTTON_PAD_X * 2.0;
            let button_h = ACTION_TOUCH_TARGET_DP;
            let text_col_w = (ui.available_width() - ICON_DP - GAP_DP - button_w - GAP_DP).max(0.0);
            let mut text_format_banner = text_format(TypeToken::BodyMedium);
            text_format_banner.color = scheme.on_secondary_container;
            let mut text_job =
                egui::text::LayoutJob::single_section(banner_text.clone(), text_format_banner);
            text_job.wrap.max_width = text_col_w;
            let text_galley = ui.painter().layout_job(text_job);
            let row_h = text_galley.size().y.max(ICON_DP).max(button_h);
            let (rect, _) = ui.allocate_exact_size(
                egui::vec2(ui.available_width(), row_h),
                egui::Sense::hover(),
            );
            let icon_rect = egui::Rect::from_center_size(
                egui::pos2(rect.min.x + ICON_DP * 0.5, rect.center().y),
                egui::vec2(ICON_DP, ICON_DP),
            );
            paint_icon(
                ui.painter(),
                &INFO_OUTLINED,
                icon_rect,
                scheme.on_secondary_container,
            );
            let text_x = rect.min.x + ICON_DP + GAP_DP;
            let text_y = rect.center().y - text_galley.size().y * 0.5;
            ui.painter().galley(
                egui::pos2(text_x, text_y),
                text_galley.clone(),
                scheme.on_secondary_container,
            );
            let button_rect = egui::Rect::from_min_size(
                egui::pos2(rect.max.x - button_w, rect.center().y - button_h * 0.5),
                egui::vec2(button_w, button_h),
            );
            let button_response = ui.interact(
                button_rect,
                ui.scope_id().with("pending_policy_modify"),
                egui::Sense::click(),
            );
            let button_text_pos = egui::pos2(
                button_rect.center().x - button_galley.size().x * 0.5,
                button_rect.center().y - button_galley.size().y * 0.5,
            );
            ui.painter()
                .galley(button_text_pos, button_galley.clone(), scheme.primary);
            if button_response.clicked() {
                clicked = true;
            }
        });
    clicked
}
