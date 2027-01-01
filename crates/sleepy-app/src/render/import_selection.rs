//! CourseSelectionSheet.kt:104-245。公开全屏入口，宿主只消费确认或返回动作。
use crate::render::dialog_shell::DialogTheme;
use crate::render::strings::resolve_string;
use crate::shell::nav::UiStyle;
use crate::theme::palette::WakeUpColorScheme;
use crate::theme::type_scale::{text_format, TypeToken};
use sleepy_jw::pipeline::selection::ImportCourseGroup;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportSelectionAction {
    Confirm,
    Dismiss,
}

pub fn show_import_selection(
    ctx: &egui::Context,
    scheme: &WakeUpColorScheme,
    theme: DialogTheme,
    groups: &[ImportCourseGroup],
    selected: &mut Vec<String>,
) -> Option<ImportSelectionAction> {
    const TOPBAR_HEIGHT: f32 = 64.0;
    // 返回键左侧留白, 与 render/subpage_shell.rs 的 NAV_ICON_LEADING_PAD_DP 同值。
    const NAV_ICON_LEADING_PAD: f32 = 4.0;
    const NAV_TITLE_GAP: f32 = 16.0;
    const TITLE_ACTIONS_GAP: f32 = 8.0;
    const ACTION_BTN_HEIGHT: f32 = 40.0;
    const ACTION_BTN_HPAD: f32 = 12.0;
    // 安卓 actions 行两个文字按钮之间没有间距(:118-157)。
    const ACTION_BTN_GAP: f32 = 0.0;
    const BAR_TRAILING_PAD: f32 = 4.0;
    const CHECKBOX_HIT: f32 = 48.0;
    const CHECKBOX_BOX: f32 = 18.0;
    const CARD_INNER_LEFT: i8 = 4;
    const CARD_INNER_RIGHT: i8 = 16;
    const CARD_INNER_V: i8 = 12;
    const LIST_SIDE_PAD: f32 = 16.0;
    const LIST_TOP_PAD: f32 = 8.0;
    const LIST_BOTTOM_PAD: f32 = 24.0;
    const CARD_GAP: f32 = 12.0;
    // 卡片内文字列的纵向行距(课程名/教师/教室/课节数各行之间)。
    const TEXT_ROW_SPACING: f32 = 4.0;

    let mut confirm = false;
    let mut dismiss = false;
    let mut toggle_all = false;
    let total = groups.len();
    let selected_count = selected.len();
    let all_selected = total > 0 && selected_count == total;
    let glass = theme.style == UiStyle::LiquidGlass;
    let back_btn_size = if glass { 44.0 } else { 48.0 };
    let card_corner = if glass { 26.0 } else { 16.0 };

    let content_size = ctx.content_rect().size();
    let modal_frame = egui::Frame::new()
        .fill(scheme.background)
        .corner_radius(0.0)
        .inner_margin(egui::Margin::ZERO);
    let modal = egui::Modal::new(egui::Id::unique("import_selection_sheet"))
        .frame(modal_frame)
        .show(ctx, |ui| {
            ui.set_min_size(content_size);
            ui.set_max_size(content_size);

            // 顶栏: 固定 64dp, 不随列表滚动, 底色 background(:103-166)。
            let origin = ui.cursor().min;
            let bar_rect =
                egui::Rect::from_min_size(origin, egui::vec2(content_size.x, TOPBAR_HEIGHT));
            ui.painter()
                .rect_filled(bar_rect, egui::CornerRadius::ZERO, scheme.background);

            // 返回键: 经典48/24，玻璃44/20，使用公共材质执行器。
            let back_rect = egui::Rect::from_min_size(
                egui::pos2(
                    bar_rect.min.x + NAV_ICON_LEADING_PAD,
                    bar_rect.center().y - back_btn_size * 0.5,
                ),
                egui::vec2(back_btn_size, back_btn_size),
            );
            let back_response = ui.interact(
                back_rect,
                egui::Id::unique("selection_back"),
                egui::Sense::click(),
            );
            back_response.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::Button, true, resolve_string("back"))
            });
            if back_response.clicked() {
                dismiss = true;
            }
            if glass {
                paint_import_chrome(ui, scheme, theme, back_rect);
            }
            let back_icon: &crate::render::icons::Icon = if glass {
                &crate::render::icons::ARROW_BACK_ROUNDED
            } else {
                &crate::render::icons::ARROW_BACK_OUTLINED
            };
            let icon_size = if glass { 20.0 } else { 24.0 };
            let back_icon_rect =
                egui::Rect::from_center_size(back_rect.center(), egui::Vec2::splat(icon_size));
            crate::render::icons::paint_icon(
                ui.painter(),
                back_icon,
                back_icon_rect,
                if glass {
                    scheme.on_surface_variant
                } else {
                    scheme.on_background
                },
            );

            // 右侧两个文字按钮: 先全选/取消全选, 再确认导入; 先量宽度,
            // 余下宽度才给标题列(:118-157)。
            let confirm_label = resolve_string("import_confirm");
            let toggle_label = if all_selected {
                resolve_string("select_courses_none")
            } else {
                resolve_string("select_courses_all")
            };
            let measure = |ui: &egui::Ui, text: &str| -> f32 {
                let format = text_format(TypeToken::LabelLarge);
                ui.painter()
                    .layout_job(egui::text::LayoutJob::single_section(
                        text.to_owned(),
                        format,
                    ))
                    .size()
                    .x
            };
            let confirm_w = measure(ui, &confirm_label) + 2.0 * ACTION_BTN_HPAD;
            let toggle_w = measure(ui, &toggle_label) + 2.0 * ACTION_BTN_HPAD;
            let confirm_rect = egui::Rect::from_min_size(
                egui::pos2(
                    bar_rect.max.x - BAR_TRAILING_PAD - confirm_w,
                    bar_rect.center().y - ACTION_BTN_HEIGHT * 0.5,
                ),
                egui::vec2(confirm_w, ACTION_BTN_HEIGHT),
            );
            let toggle_rect = egui::Rect::from_min_size(
                egui::pos2(
                    confirm_rect.min.x - ACTION_BTN_GAP - toggle_w,
                    bar_rect.center().y - ACTION_BTN_HEIGHT * 0.5,
                ),
                egui::vec2(toggle_w, ACTION_BTN_HEIGHT),
            );

            let confirm_enabled = selected_count > 0;
            let confirm_response = ui.interact(
                confirm_rect,
                egui::Id::unique("selection_confirm"),
                if confirm_enabled {
                    egui::Sense::click()
                } else {
                    egui::Sense::hover()
                },
            );
            confirm_response.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::Button, confirm_enabled, &confirm_label)
            });
            if confirm_response.clicked() {
                confirm = true;
            }
            let confirm_color = if confirm_enabled {
                scheme.primary
            } else {
                crate::render::theme::with_alpha(scheme.on_surface, 0.38)
            };
            paint_action_button_label(ui, &confirm_label, confirm_rect, confirm_color);

            let toggle_response = ui.interact(
                toggle_rect,
                egui::Id::unique("selection_toggle_all"),
                egui::Sense::click(),
            );
            toggle_response
                .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &toggle_label));
            if toggle_response.clicked() {
                toggle_all = true;
            }
            paint_action_button_label(ui, &toggle_label, toggle_rect, scheme.primary);

            // 标题列: 占满返回键与两个按钮之间的余下宽度, 过窄则截断; 两行
            // 合起来的总高用 line_height(TypeToken) 现算, 在 64dp 顶栏里
            // 垂直居中, 不再贴顶边、不用固定数字。
            let title_left = back_rect.max.x + NAV_TITLE_GAP;
            let title_right = toggle_rect.min.x - TITLE_ACTIONS_GAP;
            let title_line_h = crate::theme::type_scale::line_height(TypeToken::TitleLarge);
            let count_line_h = crate::theme::type_scale::line_height(TypeToken::LabelSmall);
            let title_block_h = title_line_h + count_line_h;
            let title_top = bar_rect.center().y - title_block_h * 0.5;
            let title_rect = egui::Rect::from_min_size(
                egui::pos2(bar_rect.min.x.max(title_left), title_top),
                egui::vec2((title_right - title_left).max(0.0), title_block_h),
            );
            ui.scope_builder(egui::UiBuilder::new().max_rect(title_rect), |ui| {
                ui.set_width(title_rect.width());
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    let mut title_fmt = text_format(TypeToken::TitleLarge);
                    title_fmt.color = scheme.on_background;
                    ui.add(
                        egui::Label::new(egui::text::LayoutJob::single_section(
                            resolve_string("select_courses_title"),
                            title_fmt,
                        ))
                        .truncate(),
                    );
                    let mut count_fmt = text_format(TypeToken::LabelSmall);
                    count_fmt.color = scheme.on_surface_variant;
                    ui.add(
                        egui::Label::new(egui::text::LayoutJob::single_section(
                            resolve_string("select_courses_count")
                                .replacen("%1$d", &selected_count.to_string(), 1)
                                .replacen("%2$d", &total.to_string(), 1),
                            count_fmt,
                        ))
                        .truncate(),
                    );
                });
            });

            // 列表区: 占满顶栏以下全部高度, 不再设 420 上限(:160-245)。
            let list_rect = egui::Rect::from_min_size(
                egui::pos2(bar_rect.min.x, bar_rect.max.y),
                egui::vec2(
                    content_size.x,
                    (content_size.y - bar_rect.height()).max(0.0),
                ),
            );
            ui.scope_builder(egui::UiBuilder::new().max_rect(list_rect), |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        // 滚动区顶层纵向间距清零, 卡片之间的 12 由内层
                        // vertical 自己的 item_spacing 负责, 不叠加两层。
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.add_space(LIST_TOP_PAD);
                        ui.horizontal(|ui| {
                            // fix(import): 默认横向 item_spacing(8) 让内容总宽变成
                            // content_size.x + 8, Modal 居中后整页左移 4, 清零避免叠加。
                            ui.spacing_mut().item_spacing.x = 0.0;
                            ui.add_space(LIST_SIDE_PAD);
                            ui.vertical(|ui| {
                                ui.set_width((content_size.x - 2.0 * LIST_SIDE_PAD).max(0.0));
                                ui.spacing_mut().item_spacing.y = CARD_GAP;
                                for group in groups {
                                    let checked = selected.contains(&group.id);
                                    let label =
                                        if sleepy_core::format::kotlin_is_blank(&group.course_name)
                                        {
                                            resolve_string("course_detail_title")
                                        } else {
                                            group.course_name.clone()
                                        };
                                    egui::Frame::new()
                                        .fill(scheme.surface_container)
                                        .corner_radius(card_corner)
                                        .inner_margin(egui::Margin {
                                            left: CARD_INNER_LEFT,
                                            right: CARD_INNER_RIGHT,
                                            top: CARD_INNER_V,
                                            bottom: CARD_INNER_V,
                                        })
                                        .show(ui, |ui| {
                                            // 卡片必须撑满列表宽度, 否则宽度随文字变化
                                            // (egui::Frame 默认收缩到内容尺寸)。
                                            let card_width = ui.available_width();
                                            ui.set_width(card_width);

                                            let text_left = CHECKBOX_HIT;
                                            let text_width = (card_width - text_left).max(0.0);

                                            // 预量各行高度(只排版不绘制), 用于算整行高度
                                            // 与勾选框/文字的垂直居中偏移, 课程名/教师/
                                            // 教室/课节数过长时各自换行。
                                            let title_h = {
                                                let mut format =
                                                    text_format(TypeToken::TitleMedium);
                                                format.font_id.family =
                                                    crate::theme::fonts::bold_family();
                                                let mut job = egui::text::LayoutJob::single_section(
                                                    label.clone(),
                                                    format,
                                                );
                                                job.wrap.max_width = text_width;
                                                ui.painter().layout_job(job).size().y
                                            };
                                            let has_teacher = !sleepy_core::format::kotlin_is_blank(
                                                &group.teacher,
                                            );
                                            let teacher_h = if has_teacher {
                                                Some(measure_selection_meta_line_height(
                                                    ui,
                                                    &group.teacher,
                                                    text_width,
                                                ))
                                            } else {
                                                None
                                            };
                                            let room_heights: Vec<f32> = group
                                                .rooms
                                                .iter()
                                                .map(|room| {
                                                    measure_selection_meta_line_height(
                                                        ui, room, text_width,
                                                    )
                                                })
                                                .collect();
                                            // course_list_arrangements(:221-223): 课节数文案。
                                            let arrangements_text =
                                                resolve_string("course_list_arrangements")
                                                    .replacen(
                                                        "%1$d",
                                                        &group.rows.len().to_string(),
                                                        1,
                                                    );
                                            let arrangements_h = {
                                                let format = text_format(TypeToken::LabelSmall);
                                                let mut job = egui::text::LayoutJob::single_section(
                                                    arrangements_text.clone(),
                                                    format,
                                                );
                                                job.wrap.max_width = text_width;
                                                ui.painter().layout_job(job).size().y
                                            };

                                            let mut text_total = title_h;
                                            if let Some(h) = teacher_h {
                                                text_total += TEXT_ROW_SPACING + h;
                                            }
                                            for h in &room_heights {
                                                text_total += TEXT_ROW_SPACING + h;
                                            }
                                            text_total += TEXT_ROW_SPACING + arrangements_h;

                                            let row_height = text_total.max(CHECKBOX_HIT);
                                            let top_pad =
                                                ((row_height - text_total) * 0.5).max(0.0);

                                            let (row_rect, _) = ui.allocate_exact_size(
                                                egui::vec2(card_width, row_height),
                                                egui::Sense::hover(),
                                            );

                                            // 勾选热区: 48dp 见方, 垂直居中于整行(文字高于
                                            // 48 时随文字列一起居中, 不再固定贴顶)。
                                            let checkbox_rect = egui::Rect::from_center_size(
                                                egui::pos2(
                                                    row_rect.min.x + CHECKBOX_HIT * 0.5,
                                                    row_rect.center().y,
                                                ),
                                                egui::vec2(CHECKBOX_HIT, CHECKBOX_HIT),
                                            );
                                            let checkbox_response = ui.interact(
                                                checkbox_rect,
                                                egui::Id::unique(("selection_checkbox", &group.id)),
                                                egui::Sense::click(),
                                            );
                                            checkbox_response.widget_info(|| {
                                                egui::WidgetInfo::selected(
                                                    egui::Role::CheckBox,
                                                    true,
                                                    checked,
                                                    &label,
                                                )
                                            });
                                            if checkbox_response.clicked() {
                                                if checked {
                                                    selected.retain(|id| id != &group.id);
                                                } else {
                                                    selected.push(group.id.clone());
                                                }
                                            }
                                            let box_rect = egui::Rect::from_center_size(
                                                checkbox_rect.center(),
                                                egui::vec2(CHECKBOX_BOX, CHECKBOX_BOX),
                                            );
                                            let box_corner = egui::CornerRadius::same(2);
                                            if checked {
                                                ui.painter().rect(
                                                    box_rect,
                                                    box_corner,
                                                    scheme.primary,
                                                    egui::Stroke::NONE,
                                                    egui::StrokeKind::Inside,
                                                );
                                                let check_icon: &crate::render::icons::Icon =
                                                    if glass {
                                                        &crate::render::icons::CHECK_ROUNDED
                                                    } else {
                                                        &crate::render::icons::CHECK_OUTLINED
                                                    };
                                                crate::render::icons::paint_icon(
                                                    ui.painter(),
                                                    check_icon,
                                                    box_rect,
                                                    scheme.on_primary,
                                                );
                                            } else {
                                                ui.painter().rect(
                                                    box_rect,
                                                    box_corner,
                                                    egui::Color32::TRANSPARENT,
                                                    egui::Stroke::new(
                                                        2.0,
                                                        scheme.on_surface_variant,
                                                    ),
                                                    egui::StrokeKind::Inside,
                                                );
                                            }

                                            // 文字列: 左起 48, 顶部按 top_pad 整体居中。
                                            let text_x = row_rect.min.x + text_left;
                                            let mut cursor_y = row_rect.min.y + top_pad;
                                            {
                                                let mut format =
                                                    text_format(TypeToken::TitleMedium);
                                                format.font_id.family =
                                                    crate::theme::fonts::bold_family();
                                                format.color = scheme.on_surface;
                                                let mut job = egui::text::LayoutJob::single_section(
                                                    label.clone(),
                                                    format,
                                                );
                                                job.wrap.max_width = text_width;
                                                let galley = ui.painter().layout_job(job);
                                                ui.painter().galley(
                                                    egui::pos2(text_x, cursor_y),
                                                    galley,
                                                    scheme.on_surface,
                                                );
                                            }
                                            cursor_y += title_h;
                                            // CourseSelectionSheet.kt:217: group.rooms.forEach
                                            // { room -> MetaLine(...) } —— 每个教室单独一行,
                                            // 不再用 " / " 合并成一行。
                                            if has_teacher {
                                                cursor_y += TEXT_ROW_SPACING;
                                                let h = paint_selection_meta_line(
                                                    ui,
                                                    scheme,
                                                    &crate::render::icons::PERSON_OUTLINED,
                                                    &group.teacher,
                                                    egui::pos2(text_x, cursor_y),
                                                    text_width,
                                                );
                                                cursor_y += h;
                                            }
                                            for room in &group.rooms {
                                                cursor_y += TEXT_ROW_SPACING;
                                                let h = paint_selection_meta_line(
                                                    ui,
                                                    scheme,
                                                    &crate::render::icons::LOCATION_ON_OUTLINED,
                                                    room,
                                                    egui::pos2(text_x, cursor_y),
                                                    text_width,
                                                );
                                                cursor_y += h;
                                            }
                                            cursor_y += TEXT_ROW_SPACING;
                                            {
                                                let mut format = text_format(TypeToken::LabelSmall);
                                                format.color = scheme.on_surface_variant;
                                                let mut job = egui::text::LayoutJob::single_section(
                                                    arrangements_text,
                                                    format,
                                                );
                                                job.wrap.max_width = text_width;
                                                let galley = ui.painter().layout_job(job);
                                                ui.painter().galley(
                                                    egui::pos2(text_x, cursor_y),
                                                    galley,
                                                    scheme.on_surface_variant,
                                                );
                                            }
                                        });
                                }
                            });
                            ui.add_space(LIST_SIDE_PAD);
                        });
                        ui.add_space(LIST_BOTTOM_PAD);
                    });
            });
        });
    if modal.should_close() {
        dismiss = true;
    }
    if confirm {
        Some(ImportSelectionAction::Confirm)
    } else if dismiss {
        Some(ImportSelectionAction::Dismiss)
    } else {
        if toggle_all {
            *selected = sleepy_jw::pipeline::selection::toggle_select_all(groups, selected);
        }
        None
    }
}

fn measure_selection_meta_line_height(ui: &egui::Ui, text: &str, text_width: f32) -> f32 {
    const ICON_SIZE: f32 = 14.0;
    const ICON_GAP: f32 = 6.0;
    let avail = (text_width - ICON_SIZE - ICON_GAP).max(0.0);
    let format = text_format(TypeToken::BodySmall);
    let mut job = egui::text::LayoutJob::single_section(text.to_owned(), format);
    job.wrap.max_width = avail;
    let text_h = ui.painter().layout_job(job).size().y;
    text_h.max(ICON_SIZE)
}

/// 选课弹窗 MetaLine(CourseSelectionSheet.kt:208-224): Icon 14dp
/// onSurfaceVariant + padding-start 6dp + bodySmall onSurfaceVariant, 文字
/// 限宽换行, 图标与文字块垂直居中。教师/教室各一行(教室一行一个, 非合并),
/// 末尾另补课节数行。画在调用方给定的绝对位置 pos、限宽 text_width 的区域里
/// (不再用 ui.horizontal, 否则横排文字不会换行), 返回本行实际占用的高度。
fn paint_selection_meta_line(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    icon: &crate::render::icons::Icon,
    text: &str,
    pos: egui::Pos2,
    text_width: f32,
) -> f32 {
    const ICON_SIZE: f32 = 14.0;
    const ICON_GAP: f32 = 6.0;
    let avail = (text_width - ICON_SIZE - ICON_GAP).max(0.0);
    let mut format = text_format(TypeToken::BodySmall);
    format.color = scheme.on_surface_variant;
    let mut job = egui::text::LayoutJob::single_section(text.to_owned(), format);
    job.wrap.max_width = avail;
    let galley = ui.painter().layout_job(job);
    let text_h = galley.size().y;
    let row_h = text_h.max(ICON_SIZE);
    let icon_rect = egui::Rect::from_center_size(
        egui::pos2(pos.x + ICON_SIZE * 0.5, pos.y + row_h * 0.5),
        egui::vec2(ICON_SIZE, ICON_SIZE),
    );
    crate::render::icons::paint_icon(ui.painter(), icon, icon_rect, scheme.on_surface_variant);
    let text_pos = egui::pos2(pos.x + ICON_SIZE + ICON_GAP, pos.y + (row_h - text_h) * 0.5);
    ui.painter()
        .galley(text_pos, galley, scheme.on_surface_variant);
    row_h
}

/// 选课页顶栏文字按钮标签: 居中画在量好宽度的矩形里, 本身无底色无描边
/// (CourseSelectionSheet.kt TextButton)。调用方已分别处理点击与启用态颜色。
fn paint_action_button_label(
    ui: &mut egui::Ui,
    text: &str,
    rect: egui::Rect,
    color: egui::Color32,
) {
    let mut format = text_format(TypeToken::LabelLarge);
    format.color = color;
    let galley = ui
        .painter()
        .layout_job(egui::text::LayoutJob::single_section(
            text.to_owned(),
            format,
        ));
    let pos = egui::pos2(
        rect.center().x - galley.size().x * 0.5,
        rect.center().y - galley.size().y * 0.5,
    );
    ui.painter().galley(pos, galley, color);
}

/// 导入页顶栏共用材质路径；缺少管线时保留可读底色，不改变热区。
pub(crate) fn paint_import_chrome(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    theme: DialogTheme,
    rect: egui::Rect,
) {
    use crate::glass_host::component::Backdrop;
    use crate::glass_host::dock_frame::scene_capture_shapes;
    use crate::glass_host::seat_frame::SeatFrameExecutor;
    use sleepy_glass::control::{Component, GlassControl};
    let scene = scene_capture_shapes(ui.ctx(), &[ui.layer_id()], rect.min);
    let resolution = crate::theme::mode::ThemeResolution {
        scheme: *scheme,
        dark: theme.dark,
        ui_style: sleepy_core::prefs::store::UiStyle::LiquidGlass,
    };
    if let Some(executor) = SeatFrameExecutor::for_component(
        ui.ctx().clone(),
        rect,
        &resolution,
        theme.tier,
        Backdrop::Host,
        Component::Control(GlassControl::default()),
        [rect.height() * 0.5; 4],
        true,
        scene,
    ) {
        ui.painter().add(executor.into_shape());
    } else {
        ui.painter()
            .rect_filled(rect, rect.height() * 0.5, scheme.surface_container_high);
    }
}
