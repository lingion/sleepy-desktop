//! 最小 egui 接线(编译验证层, 本机禁 GUI/GPU/窗口执行)。
//! 只把本批纯决策模型接到 egui 控件面: 行/按钮/开关的排布与动作回传;
//! 文案一律走资源键占位(壳层注入翻译), 平台窗口壳(eframe viewport 创建/
//! 置顶/穿透)归 desktop 批, 本文件不创建任何窗口, 不跑渲染循环。
//! 决策唯一真源 = 本目录 management/gallery/edit/settings/create 五模块,
//! 本文件零第二份逻辑。
//! 义务5 升级: 占位 label 全部换真实绘制(卡片框/行高/选中态/开关/滑杆),
//! 布局常量对照基线 Composable:
//! - WidgetManagementScreen.kt:107-118 单分组列表, 行 = 标题 + 副标题两行,
//!   index>0 顶部分隔线;
//! - WidgetGalleryScreen.kt:82 两列 + :312/:333 卡框比例 row_box_aspect_ratios,
//!   卡内 = 变体名 + 预览图(widget-gallery-cards 批已接: render/
//!   widget_preview_images.rs 解码安卓同名 PNG, Fit 居中, 多尺寸组标题行
//!   加 AccordionChevron, 见本文件 gallery_card/show_gallery);
//! - WidgetEditScreen 各分区: Schedule 单选行 / Alias 单选行 / Compact 单选行 /
//!   Scroll 开关 + 确认流 / Appearance 透明度滑杆与色板;
//! - 行为设置行: 标题 + 右侧开关(置顶/穿透/锁定位, desktop 新增标记不额外绘制)。

use crate::render::icons;
use crate::render::settings::{
    mine_separator_color, padded_settings_toggle_row, reminder_sub_divider, settings_section_title,
    DIVIDER_INSET_DP,
};
use crate::screens::mine::settings::layout::{group_corner_dp, SettingsStyle};
use crate::screens::widgets::create::{CreateRequest, PinOutcome};
use crate::screens::widgets::edit::{
    build_alias_options, build_compact_options, build_schedule_options,
    build_scroll_toggle_decision, default_swatch_click, marker_capsule_visible,
    opacity_slider_change, opacity_slider_finish, removable_hex, reset_appearance, swatch_click,
    swatch_list, wide_preview_decision, wide_preview_status_for, EditAppearancePreview,
    EditSection, EditState, ScrollToggleDecision,
};
use crate::screens::widgets::gallery::{
    card_enabled, gallery_click, press_begin, press_end, GalleryClickOutcome, GalleryInteraction,
    GalleryRow, GALLERY_COLUMNS,
};
use crate::screens::widgets::management::{
    build_management_page, ManagementAction, ManagementRowKind,
};
use crate::screens::widgets::settings::{behavior_rows, BehaviorToggleKind, DesktopWidgetSettings};
use crate::theme::palette::WakeUpColorScheme;
use crate::theme::type_scale::{text_format, TypeToken};
use crate::widgets::appearance::TodayWidgetAppearance;
use crate::widgets::forms::WidgetVariantInfo;
use crate::widgets::gallery::row_box_aspect_ratios;
use crate::widgets::geometry::{WeekGridWideLabelSide, WeekGridWideMode, WeekGridWideSettings};
use crate::widgets::management::PlacedWidgetItem;

fn styled_label(ui: &mut egui::Ui, text: &str, token: TypeToken, color: egui::Color32) {
    let mut format = text_format(token);
    format.color = color;
    // P2-4: 资源键经单点解析出中文; 数据面文本原样透传。
    let text = crate::render::strings::resolve_string(text);
    ui.add(egui::Label::new(egui::text::LayoutJob::single_section(
        text, format,
    )));
}

/// 外观卡内分隔线(WidgetEditAppearanceSection.kt 分组卡内各行分隔同款
/// HorizontalDivider, padding horizontal dividerInset=16): 复用
/// reminder_sub_divider 的经典/玻璃取舍(玻璃不画)与颜色, 只是左右各缩进
/// 16, 不再整栏铺满。不改 reminder_sub_divider 本身, 提醒页仍用原版。
fn appearance_card_divider(ui: &mut egui::Ui, scheme: &WakeUpColorScheme, style: SettingsStyle) {
    if style.is_glasmio() {
        return;
    }
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
    ui.painter().rect_filled(
        rect.shrink2(egui::vec2(DIVIDER_INSET_DP, 0.0)),
        0.0,
        crate::render::theme::with_alpha(scheme.outline, crate::theme::mode::alpha::HAIRLINE),
    );
}

/// 外观区分组卡壳(SettingsCards.kt 分组卡同款 fill+圆角单点, 复用
/// group_corner_dp, 不另画一套; 与 holiday_date_management.rs 等既有
/// card_frame 同一惯例)。
fn card_frame(scheme: &WakeUpColorScheme, style: SettingsStyle) -> egui::Frame {
    egui::Frame::new()
        .fill(scheme.surface_container)
        .corner_radius(group_corner_dp(style))
}

/// 带透明度的同色(:489 strokeColor.copy(alpha=0.6f) 同口径)。
fn with_alpha(color: egui::Color32, alpha: f32) -> egui::Color32 {
    egui::Color32::from_rgba_unmultiplied(
        color.r(),
        color.g(),
        color.b(),
        (alpha * 255.0).round() as u8,
    )
}

/// 虚线圆边(AddCustomColorButton:487-495 dashPathEffect(8f,6f) 同口径): 按弧长分段,
/// 每段 dash_len 实线 + gap_len 间隔, 用折线近似弧段(egui 无内建虚线描边)。
fn dashed_circle_stroke(
    painter: &egui::Painter,
    center: egui::Pos2,
    radius: f32,
    stroke: egui::Stroke,
    dash_len: f32,
    gap_len: f32,
) {
    let circumference = std::f32::consts::TAU * radius;
    if circumference <= 0.0 {
        return;
    }
    let period = dash_len + gap_len;
    let mut distance = 0.0f32;
    while distance < circumference {
        let dash_end = (distance + dash_len).min(circumference);
        let steps = (((dash_end - distance) / 2.0).ceil() as usize).max(1);
        let points: Vec<egui::Pos2> = (0..=steps)
            .map(|i| {
                let d = distance + (dash_end - distance) * (i as f32 / steps as f32);
                let angle = d / radius;
                egui::pos2(
                    center.x + radius * angle.cos(),
                    center.y + radius * angle.sin(),
                )
            })
            .collect();
        painter.add(egui::Shape::line(points, stroke));
        distance += period;
    }
}
/// 单选行: 20dp 环 + 选中内点, 行高 48dp(基线 RadioButton 触控档)。
fn radio_row(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    label: &str,
    selected: bool,
    enabled: bool,
) -> bool {
    let height = 48.0f32;
    let desired = egui::vec2(ui.available_width(), height);
    let (rect, resp) = ui.allocate_exact_size(desired, egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let center = egui::pos2(rect.left() + 20.0, rect.center().y);
        let color = if enabled {
            scheme.on_surface
        } else {
            scheme.on_surface.gamma_multiply(0.38)
        };
        ui.painter().circle_stroke(
            center,
            10.0,
            egui::Stroke::new(2.0, scheme.on_surface_variant),
        );
        if selected {
            ui.painter().circle_filled(center, 5.0, scheme.primary);
        }
        ui.painter().text(
            egui::pos2(rect.left() + 44.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            crate::render::strings::resolve_string(label),
            egui::FontId::proportional(14.0),
            color,
        );
    }
    enabled && resp.clicked()
}

/// 编辑页分组选项行(DisplayModeOption 合并口径, SettingsCards.kt:318-368;
/// WidgetEditScheduleSection/AliasSection/CompactWindowSection.kt 里 Content
/// 实际只调用这一个, DefaultRow/TableRow/OptionRow 三个旧私有函数未被调用,
/// 不照搬)。整行一个命中矩形, 没有圆形单选: 选中时标题 primary 色、行尾画
/// CHECK_OUTLINED(经典 20dp/玻璃 17dp, primary), 未选中标题 on_surface 且不画
/// 对勾。标题可换行, 行高随内容增高但不压到对勾(对勾按行高居中)。
/// show_top_separator: 安卓经典的 DisplayModeOption(SettingsCards.kt:318-368)完全
/// 不读 showTopSeparator, 只有玻璃分支转调 SettingsPreferenceEntry 时才画(该函数
/// 玻璃分支 SettingsLayout.kt:492 走 glasmioGroupedListSeparator(colors.separator,
/// visible = showTopSeparator); 库内部缩进/粗细不可读, 按本仓库同类设置行分隔线的
/// 既有取值(DIVIDER_INSET_DP/mine_separator_color, show_settings_list_row 同款)取
/// 左右缩进 16、粗细 1、颜色 colors.separator 对应的 mine_separator_color)。经典
/// 分支不画, 不复用 reminder_sub_divider(它对经典/玻璃的取舍与这里相反)。
fn display_mode_option_row(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    label: &str,
    selected: bool,
    show_top_separator: bool,
) -> bool {
    const MIN_HEIGHT_DP: f32 = 52.0;
    const H_PAD_DP: f32 = 16.0;
    const V_PAD_DP: f32 = 8.0;
    // 文字与对勾间距: 经典 SettingsLayout.kt:409 controlGap=12、玻璃分支
    // SettingsLayout.kt:513 Spacer(Modifier.width(12.dp)), 两边都是 12。
    const CHECK_GAP_DP: f32 = 12.0;
    let check_size = if style.is_glasmio() { 17.0 } else { 20.0 };

    if style.is_glasmio() && show_top_separator {
        let (rect, _) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
        ui.painter().rect_filled(
            rect.shrink2(egui::vec2(DIVIDER_INSET_DP, 0.0)),
            0.0,
            mine_separator_color(scheme, style, ui.ctx().global_style().visuals.dark_mode),
        );
    }

    let text = crate::render::strings::resolve_string(label);
    let avail_w = ui.available_width();
    let text_max_w = (avail_w - H_PAD_DP * 2.0 - check_size - CHECK_GAP_DP).max(0.0);
    let title_color = if selected {
        scheme.primary
    } else {
        scheme.on_surface
    };
    let mut format = text_format(TypeToken::BodyMedium);
    format.color = title_color;
    let mut job = egui::text::LayoutJob::single_section(text, format);
    job.wrap =
        egui::text::TextWrapping::from_wrap_mode_and_width(egui::TextWrapMode::Wrap, text_max_w);
    let galley = ui.painter().layout_job(job);

    let row_h = MIN_HEIGHT_DP.max(galley.size().y + V_PAD_DP * 2.0);
    let desired = egui::vec2(avail_w, row_h);
    let (rect, resp) = ui.allocate_exact_size(desired, egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let text_pos = egui::pos2(
            rect.left() + H_PAD_DP,
            rect.center().y - galley.size().y / 2.0,
        );
        ui.painter().galley(text_pos, galley, title_color);
        if selected {
            let icon_rect = egui::Rect::from_center_size(
                egui::pos2(rect.right() - H_PAD_DP - check_size / 2.0, rect.center().y),
                egui::vec2(check_size, check_size),
            );
            icons::paint_icon(
                ui.painter(),
                &icons::CHECK_OUTLINED,
                icon_rect,
                scheme.primary,
            );
        }
    }
    resp.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::Role::RadioButton,
            ui.is_enabled(),
            selected,
            crate::render::strings::resolve_string(label),
        )
    });
    resp.clicked()
}

/// 管理页接线: 整页重建 → 行控件; 返回本帧触发的动作(无动作 = None)。
pub fn show_management_page(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    items: Vec<PlacedWidgetItem>,
    style: SettingsStyle,
) -> ManagementAction {
    let page = build_management_page(items);
    let mut action = ManagementAction::None;
    ui.horizontal(|ui| {
        styled_label(
            ui,
            "widget_manage_title",
            TypeToken::TitleLarge,
            scheme.on_surface,
        );
        action = management_add_button(ui, scheme, style);
    });
    if action != ManagementAction::None {
        return page.top_bar_action;
    }
    management_rows(ui, scheme, style, &page)
}

/// 右上「＋」(:67-75): glasmioChromeEnabled() 判据只看 LiquidGlass(与
/// render/subpage_shell.rs resolve_back_button_chrome 同口径, 不要求 host
/// 存在), 真走 Icons.Rounded.Add, 否则 Icons.Outlined.Add; contentDescription
/// = widget_gallery_title(:69/:72), 点击区域固定 48dp
/// (render/manage.rs ACTION_TOUCH_TARGET_DP 同一单点)。
pub fn management_add_button(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
) -> ManagementAction {
    let mut action = ManagementAction::None;
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        let (rect, response) = ui.allocate_exact_size(
            egui::vec2(
                crate::render::manage::ACTION_TOUCH_TARGET_DP,
                crate::render::manage::ACTION_TOUCH_TARGET_DP,
            ),
            egui::Sense::click(),
        );
        let label = crate::render::strings::resolve_string("widget_gallery_title");
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
        if ui.is_rect_visible(rect) {
            let icon = if style.liquid_glass {
                &crate::render::icons::ADD_ROUNDED
            } else {
                &crate::render::icons::ADD_OUTLINED
            };
            let icon_rect = egui::Rect::from_center_size(rect.center(), egui::vec2(24.0, 24.0));
            crate::render::icons::paint_icon(ui.painter(), icon, icon_rect, scheme.on_background);
        }
        if response.clicked() {
            action = ManagementAction::OpenGallery;
        }
    });
    action
}

pub fn show_management_rows(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    items: Vec<PlacedWidgetItem>,
    style: SettingsStyle,
) -> ManagementAction {
    management_rows(ui, scheme, style, &build_management_page(items))
}

/// 空态说明文字左右内边距。
const MANAGEMENT_EMPTY_PADDING_DP: f32 = 24.0;

/// 空态按钮内边距/最小高/圆角(Material3 FilledTonalButton 默认 ButtonDefaults:
/// ContentPadding horizontal=24, minHeight=40; 圆角同 render/settings.rs
/// tonal_action_button 的 16dp)。这里按内容宽度, 不占满整行(与
/// tonal_action_button 的整宽版本区分, 同一视觉常量, 尺寸算法不同)。
const MANAGEMENT_EMPTY_BUTTON_H_PAD_DP: f32 = 24.0;
const MANAGEMENT_EMPTY_BUTTON_MIN_HEIGHT_DP: f32 = 40.0;
const MANAGEMENT_EMPTY_BUTTON_RADIUS_DP: u8 = 16;
/// 文案到按钮的竖向间距(:92 Modifier.padding(top = 16.dp))。
const MANAGEMENT_EMPTY_GAP_DP: f32 = 16.0;

/// 空态(:78-95): 文案(BodyLarge, onSurfaceVariant) + FilledTonalButton 整体
/// 在页面可用区域水平/垂直都居中。外层若是 ScrollArea, 内容域高度恒为
/// f32::INFINITY(egui-0.38.0 containers/scroll_area.rs:873), 不能直接拿
/// available_height() 当可用区域高度; 退回 clip_rect() 的可见视口高度,
/// 不写死任何数值。
fn show_management_empty_state(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    message_res: &str,
    button_res: &str,
) -> bool {
    let avail_w = ui.available_width();
    let avail_h = ui.available_height();
    let area_h = if avail_h.is_finite() {
        avail_h
    } else {
        // clip_rect 是整个滚动可见视口, 不是从当前内容起点往下的剩余可见高度;
        // 不减去起点以上部分会把空态往下挤、并且比视口还高一截多出滚动。
        // clip_rect 底边到当前光标(内容起点)顶边之间才是真正剩下的可用高度。
        (ui.clip_rect().bottom() - ui.cursor().top()).max(0.0)
    };
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(avail_w, area_h.max(0.0)), egui::Sense::hover());
    let mut clicked = false;
    if ui.is_rect_visible(rect) {
        let mut text_fmt = text_format(TypeToken::BodyLarge);
        text_fmt.color = scheme.on_surface_variant;
        let message = crate::render::strings::resolve_string(message_res);
        let mut text_job = egui::text::LayoutJob::single_section(message, text_fmt);
        text_job.wrap.max_width = (avail_w - 2.0 * MANAGEMENT_EMPTY_PADDING_DP).max(1.0);
        let text_galley = ui.painter().layout_job(text_job);

        let mut btn_fmt = text_format(TypeToken::LabelLarge);
        btn_fmt.color = scheme.on_secondary_container;
        let btn_label = crate::render::strings::resolve_string(button_res);
        let btn_galley = ui
            .painter()
            .layout_job(egui::text::LayoutJob::single_section(btn_label, btn_fmt));
        let btn_size = egui::vec2(
            btn_galley.size().x + MANAGEMENT_EMPTY_BUTTON_H_PAD_DP * 2.0,
            btn_galley
                .size()
                .y
                .max(MANAGEMENT_EMPTY_BUTTON_MIN_HEIGHT_DP),
        );

        let block_w = text_galley.size().x.max(btn_size.x);
        let block_h = text_galley.size().y + MANAGEMENT_EMPTY_GAP_DP + btn_size.y;
        let block_min = rect.center() - egui::vec2(block_w, block_h) * 0.5;

        let text_pos = egui::pos2(rect.center().x - text_galley.size().x * 0.5, block_min.y);
        ui.painter()
            .galley(text_pos, text_galley.clone(), scheme.on_surface_variant);

        let btn_rect = egui::Rect::from_min_size(
            egui::pos2(
                rect.center().x - btn_size.x * 0.5,
                block_min.y + text_galley.size().y + MANAGEMENT_EMPTY_GAP_DP,
            ),
            btn_size,
        );
        ui.painter().rect_filled(
            btn_rect,
            egui::CornerRadius::same(MANAGEMENT_EMPTY_BUTTON_RADIUS_DP),
            scheme.secondary_container,
        );
        let btn_text_pos = btn_rect.center() - btn_galley.size() * 0.5;
        ui.painter()
            .galley(btn_text_pos, btn_galley, scheme.on_secondary_container);

        let resp = ui.interact(
            btn_rect,
            ui.scope_id().with("widget_manage_empty_cta"),
            egui::Sense::click(),
        );
        clicked = resp.clicked();
    }
    clicked
}

fn management_rows(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    page: &super::management::ManagementPage,
) -> ManagementAction {
    let mut action = ManagementAction::None;
    if page.is_empty {
        let message_row = page
            .rows
            .iter()
            .find(|r| r.kind == ManagementRowKind::EmptyMessage);
        let button_row = page
            .rows
            .iter()
            .find(|r| r.kind == ManagementRowKind::EmptyGalleryButton);
        if let (Some(message_row), Some(button_row)) = (message_row, button_row) {
            if show_management_empty_state(ui, scheme, message_row.title_res, button_row.title_res)
            {
                action = button_row.on_click;
            }
        }
        return action;
    }
    // 非空(:107-118): 全部行同一张分组卡片(:159-227 SettingsGroupedList 同口径
    // surfaceContainer + groupShape 圆角), 复用 render/settings.rs 已对齐的
    // show_settings_list_row(标题/副标题字号间距、dividerInset=16 分隔线、
    // 两套主题各自箭头样式都在这一个单点里), 不另写一套。
    egui::Frame::new()
        .fill(scheme.surface_container)
        .corner_radius(group_corner_dp(style))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for row in &page.rows {
                let subtitle = row
                    .subtitle
                    .clone()
                    .or_else(|| row.subtitle_res.map(|s| s.to_string()));
                if crate::render::settings::show_settings_list_row(
                    ui,
                    scheme,
                    style,
                    row.title_res,
                    subtitle.as_deref(),
                    None,
                    true,
                    false,
                    row.show_top_separator,
                    None,
                    None,
                ) {
                    action = row.on_click;
                }
            }
        });
    action
}

/// 两列卡宽(间距 12dp, :305 spacedBy(12.dp))。
fn gallery_card_width(ui: &egui::Ui) -> f32 {
    (ui.available_width() - 12.0) / GALLERY_COLUMNS as f32
}

/// 卡框比例越界回落 1.2f(:312/:333/:473 if index in indices else 1.2f)。
pub fn ratio_at(ratios: &[f32], index: usize) -> f32 {
    ratios
        .get(index)
        .copied()
        .filter(|r| r.is_finite() && *r > 0.0)
        .unwrap_or(1.2)
}

/// 折叠卡尺寸: 比例取「主变体组序」行比例(基线 :244/:312)。
fn collapsed_card_size(ui: &egui::Ui, primary_ratios: &[f32], index: usize) -> egui::Vec2 {
    let width = gallery_card_width(ui);
    egui::vec2(width, width / ratio_at(primary_ratios, index))
}

/// 展开卡尺寸: 比例取组内 allVariants 行比例(基线 :435/:527)。
fn gallery_card_size(ui: &egui::Ui, variants: &[WidgetVariantInfo], index: usize) -> egui::Vec2 {
    let width = gallery_card_width(ui);
    let ratios = row_box_aspect_ratios(variants, GALLERY_COLUMNS);
    egui::vec2(width, width / ratio_at(&ratios, index))
}

/// 按压态整体缩放系数(基线 WidgetGalleryScreen.kt:541-640 按压反馈: 图+标题
/// 整块绕卡片矩形中心缩小, 没有过渡动画, 松手/取消立即回 1.0)。
const GALLERY_CARD_PRESS_SCALE: f32 = 0.98;
/// 按住移动超过这个距离(px)就取消本次按压, 松手不算点击(基线 :169-185
/// tryBeginCardPress 互斥 + onDragStart 取消口径)。
const GALLERY_CARD_PRESS_MOVE_CANCEL_DP: f32 = 8.0;

/// 展开指示箭头外框(dp)。Classic AccordionChevron 固定 24dp 图标盒
/// (render/expandable_card.rs:138-155 toggle_affordance RotatingChevron
/// icon_dp=24 分支同口径, 画廊折叠卡复用同一常量, 不新开一套尺寸)。
const GALLERY_CHEVRON_SIZE_DP: f32 = 24.0;
const GALLERY_CHEVRON_GAP_DP: f32 = 8.0;
/// 预览图与标题行之间的竖向间距(基线 :396/:525 Spacer(height=8.dp))。
const GALLERY_TITLE_GAP_DP: f32 = 8.0;

/// 展开组底板内边距(dp)。SettingsLayout.cardInset = Spacing.md = 16
/// (SettingsLayout.kt:66, Theme.kt:412), 展开组 ExpandedGroupItem 复用同一
/// 单点(WidgetGalleryScreen.kt:438-442 .padding(SettingsLayout.cardInset))。
const GALLERY_GROUP_CARD_INSET_DP: i8 = 16;
/// 展开组头与下方变体网格之间的竖向间距(基线 :446 Spacer(height=10.dp))。
const GALLERY_GROUP_HEADER_GAP_DP: f32 = 10.0;
/// 展开组内变体网格的行间距(基线 :452-454 rowIndex>0 时 Spacer(height=12.dp))。
const GALLERY_GROUP_ROW_GAP_DP: f32 = 12.0;

/// 预览图 contentScale=Fit: 在容器矩形内保持原图宽高比, 居中, 不裁切
/// (ContentScale.Fit 语义, WidgetGalleryScreen.kt :391-397/:523-530)。
fn fit_image_rect(container: egui::Rect, image_aspect: f32) -> egui::Rect {
    if !image_aspect.is_finite() || image_aspect <= 0.0 {
        return container;
    }
    let container_aspect = container.width() / container.height().max(1.0);
    if image_aspect > container_aspect {
        let height = container.width() / image_aspect;
        let y = container.center().y - height * 0.5;
        egui::Rect::from_min_size(
            egui::pos2(container.min.x, y),
            egui::vec2(container.width(), height),
        )
    } else {
        let width = container.height() * image_aspect;
        let x = container.center().x - width * 0.5;
        egui::Rect::from_min_size(
            egui::pos2(x, container.min.y),
            egui::vec2(width, container.height()),
        )
    }
}

/// 单卡按压起点坐标的临时存储键(跨帧持久, 不进 GalleryInteraction 决策结构:
/// 这是纯几何缓存, 不是互斥/冷却决策状态)。
fn gallery_card_press_origin_id(card_key: &str) -> egui::Id {
    egui::Id::unique(("gallery_card_press_origin", card_key))
}

/// 画廊卡片: 预览图(占满卡宽, Fit 居中) + 8dp 间距 + 居中两行省略标题
/// (折叠卡标题带多尺寸后缀时标题右侧加 AccordionChevron, 与标题同一行
/// 整体居中, 基线 WidgetGalleryScreen.kt:405-413)。整块(图+标题)可点,
/// 按下时整块绕卡片中心缩到 GALLERY_CARD_PRESS_SCALE(无过渡动画); 同一时刻
/// 全画廊只有一张卡能按压(互斥态在 GalleryInteraction 里), 按住移动超过
/// GALLERY_CARD_PRESS_MOVE_CANCEL_DP 就作废本次按压, 松手不算点击; 冷却期间
/// (enabled=false)外观不变淡, 仅禁止点击。
fn gallery_card(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    preview_image_res: &str,
    title: &str,
    show_chevron: bool,
    enabled: bool,
    box_size: egui::Vec2,
    card_key: &str,
    interaction: &mut GalleryInteraction,
) -> bool {
    let resolved_title = crate::render::strings::resolve_string(title);
    let text_color = scheme.on_surface;

    // 标题(+可选箭头)整体居中两行省略: 先排版文字(wrap 留出箭头位), 取实际
    // 占用宽高后, 再把「文字+间距+箭头」整块按卡宽居中(对位 Android
    // Column(CenterHorizontally) 包 Row(spacedBy(8dp)) 的几何)。
    let chevron_reserve = if show_chevron {
        GALLERY_CHEVRON_SIZE_DP + GALLERY_CHEVRON_GAP_DP
    } else {
        0.0
    };
    let title_wrap_width = (box_size.x - chevron_reserve).max(1.0);
    let mut job = egui::text::LayoutJob::default();
    {
        let mut format = text_format(TypeToken::TitleSmall);
        format.color = text_color;
        job.append(&resolved_title, 0.0, format);
    }
    job.wrap.max_width = title_wrap_width;
    job.wrap.max_rows = 2;
    job.halign = egui::Align::Center;
    let galley = ui.painter().layout_job(job);
    let text_size = galley.rect.size();

    let title_row_height = text_size.y.max(if show_chevron {
        GALLERY_CHEVRON_SIZE_DP
    } else {
        0.0
    });
    let total_size = egui::vec2(
        box_size.x,
        box_size.y + GALLERY_TITLE_GAP_DP + title_row_height,
    );
    let (rect, resp) = ui.allocate_exact_size(total_size, egui::Sense::click());

    // 互斥按压 + 移动取消 + 松手判定点击(:169-185)。未松手卡住的释放兜底
    // (例如拖出窗口没收到松手)交给壳层 on_focus_lost 清 active_pressed_card,
    // 本函数只处理「这一帧真收到了松开事件」的情形。
    let mut clicked_by_pointer = false;
    if enabled {
        let (primary_pressed, primary_released, latest_pos) = ui.input(|i| {
            (
                i.pointer.primary_pressed(),
                i.pointer.primary_released(),
                i.pointer.latest_pos(),
            )
        });
        let origin_id = gallery_card_press_origin_id(card_key);
        // 用 contains_pointer(纯几何命中, 不受「按下与松开同一帧」时
        // is_pointer_button_down_on 已被同帧松手事件清零的影响)判定按下是否
        // 落在本卡上, 保证「按下与松手落在同一帧」也能算一次点击(:按下即松手)。
        if primary_pressed && resp.contains_pointer() && press_begin(interaction, card_key) {
            if let Some(pos) = latest_pos {
                ui.ctx().data_mut(|d| d.insert_temp(origin_id, pos));
            }
        }
        if interaction.active_pressed_card.as_deref() == Some(card_key) {
            if let (Some(origin), Some(cur)) = (
                ui.ctx().data(|d| d.get_temp::<egui::Pos2>(origin_id)),
                latest_pos,
            ) {
                if (cur - origin).length() > GALLERY_CARD_PRESS_MOVE_CANCEL_DP {
                    // 移动超距作废本次按压(:169-179 一经取消, 按住期间不会再
                    // 重新 press_begin, 因为 primary_pressed 只在首次按下帧为真)。
                    press_end(interaction, card_key);
                }
            }
        }
        if primary_released {
            if interaction.active_pressed_card.as_deref() == Some(card_key) {
                clicked_by_pointer = true;
            }
            press_end(interaction, card_key);
        }
    }
    // 渲染态缩放取「本帧处理完按下/取消/松手之后」的互斥按压归属, 松手帧已经
    // press_end 过, 不会再画缩小态(基线无过渡动画, 松手立即回 1.0)。
    let is_pressed_visual = enabled && interaction.active_pressed_card.as_deref() == Some(card_key);

    if ui.is_rect_visible(rect) {
        let scale = if is_pressed_visual {
            GALLERY_CARD_PRESS_SCALE
        } else {
            1.0
        };
        let transform =
            egui::emath::TSTransform::new(rect.center().to_vec2() * (1.0 - scale), scale);
        ui.with_visual_transform(transform, |ui| {
            let image_rect = egui::Rect::from_min_size(rect.min, box_size);
            if let Some(handle) =
                crate::render::widget_preview_images::preview_texture(ui.ctx(), preview_image_res)
            {
                let fitted = fit_image_rect(image_rect, handle.aspect_ratio());
                // TextureHandle::size_vec2 已弃用(epaint-0.38.0 src/texture_handle.rs:108,
                // 改名 resolution_vec2, 返回类型仍是 Vec2, 纯改名)。
                egui::Image::new((handle.id(), handle.resolution_vec2())).paint_at(ui, fitted);
            } else {
                // 预览图缺失/解码失败兜底: 维持原卡片底色块, 不留空白。
                ui.painter()
                    .rect_filled(image_rect, 20.0f32, scheme.surface_container_high);
            }

            let title_top = rect.min.y + box_size.y + GALLERY_TITLE_GAP_DP;
            let block_width = text_size.x + if show_chevron { chevron_reserve } else { 0.0 };
            let block_left = rect.min.x + (box_size.x - block_width).max(0.0) * 0.5;
            // job.halign = Center 时 epaint 每行的横向范围是 pos.x 的 -宽/2..宽/2
            // (galley 以锚点为行中心排版, 不是行左), 绘制锚点必须给文字块中心,
            // 不能直接给 block_left(那是整块左边界, 会让标题整体左偏半个文字宽)。
            // 箭头位置不受影响, 仍按 block_left + 文字宽 + 间距 算(块布局几何本身
            // 没变, 只是 galley 的绘制锚点语义不同)。
            let text_pos = egui::pos2(
                block_left + text_size.x * 0.5,
                title_top + (title_row_height - text_size.y) * 0.5,
            );
            ui.painter().galley(text_pos, galley, text_color);
            if show_chevron {
                let chevron_rect = egui::Rect::from_min_size(
                    egui::pos2(
                        block_left + text_size.x + GALLERY_CHEVRON_GAP_DP,
                        title_top + (title_row_height - GALLERY_CHEVRON_SIZE_DP) * 0.5,
                    ),
                    egui::vec2(GALLERY_CHEVRON_SIZE_DP, GALLERY_CHEVRON_SIZE_DP),
                );
                crate::render::icons::paint_icon(
                    ui.painter(),
                    &crate::render::icons::EXPAND_MORE_OUTLINED,
                    chevron_rect,
                    scheme.on_surface_variant,
                );
            }
        });
    }
    // 键盘(Space/Enter)触发的 clicked() 不依赖指针松开事件; 用「本帧没有指针
    // 松开」排除一次鼠标点击在指针分支和这里被算两次。
    let keyboard_clicked = resp.clicked() && !ui.input(|i| i.pointer.primary_released());
    enabled && (clicked_by_pointer || keyboard_clicked)
}

/// 展开组头(AccordionHeader, contentPadding=0): 左基名(TitleMedium+SemiBold,
/// 单行省略) + 右端一个 GALLERY_HEADER_BUTTON_DP 见方的箭头按钮框, 框内图标
/// 居中, 行高取「标题高」与 GALLERY_HEADER_BUTTON_DP 的较大值(基线
/// WidgetGalleryScreen.kt:431-446 AccordionHeader(expanded=true,
/// onToggle=onCollapse), heightIn(min=48dp)口径同 AccordionControls.kt:190
/// header_min_height_dp 经典/玻璃均 48; 文字样式 :437-442)。整行可点, 点击
/// 回传真, 由调用方决定收起。本组头出现时已经是展开终态, 不画任何展开/收起
/// 过渡动画(没有从 0 态长出来的过程, 不同于 render/settings.rs 里带
/// animate_bool 的甲块折叠卡)。
/// 箭头风格按 group_corner_dp(style) 同一 is_glasmio() 判据二选一:
/// - 经典(!is_glasmio): EXPAND_MORE_OUTLINED, 24dp, 旋转 180° 画成朝上
///   (与折叠卡 AccordionChevron 同一图标, 旋转口径同
///   render/settings.rs:1288-1305 "顶点绕中心变换"先例, 这里旋 180° 等价于
///   每个顶点改成「2*中心-原位置」的点反演, 不用三角函数)。
/// - 玻璃(is_glasmio): KEYBOARD_ARROW_UP_ROUNDED, 20dp, 不旋转(玻璃态展开/
///   收起换符号不转圈, 同 render/settings.rs:1266-1276 先例)。
///   两种风格箭头颜色都是 on_surface_variant。
const GALLERY_HEADER_BUTTON_DP: f32 = 48.0;
const GALLERY_HEADER_TITLE_GAP_DP: f32 = 8.0;

fn expanded_group_header(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    title: &str,
    style: SettingsStyle,
) -> bool {
    let resolved_title = crate::render::strings::resolve_string(title);
    let mut format = text_format(TypeToken::TitleMedium);
    format.font_id.family = crate::theme::fonts::bold_family();
    format.color = scheme.on_surface;
    let available = ui.available_width();
    let title_width = (available - GALLERY_HEADER_BUTTON_DP - GALLERY_HEADER_TITLE_GAP_DP).max(1.0);
    let mut job = egui::text::LayoutJob::single_section(resolved_title, format);
    job.wrap.max_width = title_width;
    job.wrap.max_rows = 1;
    let galley = ui.painter().layout_job(job);
    let row_height = galley.rect.size().y.max(GALLERY_HEADER_BUTTON_DP);
    let (rect, resp) =
        ui.allocate_exact_size(egui::vec2(available, row_height), egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let text_pos = egui::pos2(
            rect.min.x,
            rect.min.y + (row_height - galley.rect.size().y) * 0.5,
        );
        ui.painter().galley(text_pos, galley, scheme.on_surface);
        let button_rect = egui::Rect::from_min_size(
            egui::pos2(
                rect.max.x - GALLERY_HEADER_BUTTON_DP,
                rect.center().y - GALLERY_HEADER_BUTTON_DP * 0.5,
            ),
            egui::vec2(GALLERY_HEADER_BUTTON_DP, GALLERY_HEADER_BUTTON_DP),
        );
        if style.is_glasmio() {
            let icon_dp = 20.0f32;
            let icon_rect =
                egui::Rect::from_center_size(button_rect.center(), egui::vec2(icon_dp, icon_dp));
            crate::render::icons::paint_icon(
                ui.painter(),
                &crate::render::icons::KEYBOARD_ARROW_UP_ROUNDED,
                icon_rect,
                scheme.on_surface_variant,
            );
        } else {
            let icon_dp = 24.0f32;
            let icon_rect =
                egui::Rect::from_center_size(button_rect.center(), egui::vec2(icon_dp, icon_dp));
            let pixels_per_point = ui.ctx().pixels_per_point();
            let mut mesh = icons::icon_mesh_scaled(
                &crate::render::icons::EXPAND_MORE_OUTLINED,
                icon_rect,
                scheme.on_surface_variant,
                pixels_per_point,
            );
            // 旋转 180° 等价于「点反演」: 新位置 = 中心 + (中心 - 原位置),
            // 不用三角函数, 也不借 Pos2 的标量乘法(epaint Pos2 未必实现该
            // 运算符, Vec2 减法/加法是稳的)。
            let center = icon_rect.center();
            for vertex in &mut mesh.vertices {
                vertex.pos = center + (center - vertex.pos);
            }
            ui.painter().add(egui::Shape::mesh(mesh));
        }
    }
    resp.clicked()
}

/// 画廊接线: 行排布消费 build_gallery_rows; 点击回传变体名或展开组键。
/// 页面内边距左右/上下各 16(先查外层未加左右内边距, 本层统一落地);
/// 行间距/列间距各 12(对位 Android :305/:522 spacedBy(12.dp))。
pub fn show_gallery(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    groups: &[crate::widgets::gallery::WidgetGalleryGroup],
    rows: &[GalleryRow],
    interaction: &GalleryInteraction,
    style: SettingsStyle,
) -> Option<String> {
    // 只读既有签名(既有测试与 tests/golden/targets.rs 在用, 不改); 按压/冷却
    // 到期需要写回 GalleryInteraction 的调用方走 show_gallery_interactive,
    // 本函数内部 clone 一份, 丢弃本帧按压写回(与既有行为等价: 调用方原本就
    // 不消费按压态)。
    let mut owned = interaction.clone();
    show_gallery_interactive(ui, scheme, groups, rows, &mut owned, style)
}

/// 画廊接线(可写互斥按压/冷却态版本): 与 show_gallery 同参, 只是
/// interaction 换成 &mut, 供壳层(route_seam/widget_gallery.rs)驱动真实的
/// 按压反馈与冷却落地。
pub fn show_gallery_interactive(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    groups: &[crate::widgets::gallery::WidgetGalleryGroup],
    rows: &[GalleryRow],
    interaction: &mut GalleryInteraction,
    style: SettingsStyle,
) -> Option<String> {
    egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(16, 16))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 12.0;
            // 基线 :244 折叠卡比例按「组序头主变体」跨组算行(:312/:333 按组下标取),
            // 本层同一口径: primaryRowAspectRatios = row_box_aspect_ratios(主变体, 2)。
            let primaries: Vec<WidgetVariantInfo> =
                groups.iter().map(|g| g.primary_variant).collect();
            let primary_ratios = row_box_aspect_ratios(&primaries, GALLERY_COLUMNS);
            let mut clicked: Option<String> = None;
            for row in rows {
                match row {
                    GalleryRow::Collapsed { first, second, .. } => {
                        let card_width = gallery_card_width(ui);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 12.0;
                            for slot in [Some(first), second.as_ref()] {
                                let Some(group) = slot else {
                                    // 一行只有一张时右侧留出等宽空位, 维持两列表格对齐。
                                    ui.add_space(card_width);
                                    continue;
                                };
                                let enabled =
                                    card_enabled(interaction, group.primary_variant.receiver_name);
                                let index =
                                    groups.iter().position(|g| g.key == group.key).unwrap_or(0);
                                let size = collapsed_card_size(ui, &primary_ratios, index);
                                // N3: 折叠卡标题消费已锁单点 collapsed_display_name
                                // (基线 :375-378 base+多尺寸后缀), render 层只出文案不重写决策。
                                let full = crate::render::strings::resolve_string(
                                    group.primary_variant.display_name_res,
                                );
                                let title =
                                    crate::screens::widgets::gallery::collapsed_display_name(
                                        group,
                                        &full,
                                        &crate::render::strings::resolve_string(
                                            "widget_multi_size_suffix",
                                        ),
                                    );
                                let card_key = format!("group_{}", group.key);
                                if gallery_card(
                                    ui,
                                    scheme,
                                    group.primary_variant.preview_image_res,
                                    &title,
                                    group.is_multi_size,
                                    enabled,
                                    size,
                                    &card_key,
                                    interaction,
                                ) {
                                    clicked = Some(match gallery_click(group) {
                                        GalleryClickOutcome::ExpandGroup(key) => key.to_string(),
                                        GalleryClickOutcome::CreateVariant(receiver) => {
                                            receiver.to_string()
                                        }
                                    });
                                }
                            }
                        });
                    }
                    GalleryRow::Expanded { group } => {
                        // N3: 展开组头消费已锁单点 expanded_display_name
                        // (基线 :431-433 仅基名, 无「（多尺寸）」后缀)。
                        let full = crate::render::strings::resolve_string(
                            group.primary_variant.display_name_res,
                        );
                        let title =
                            crate::screens::widgets::gallery::expanded_display_name(group, &full);
                        // 整组底板(基线 :438-442): surfaceContainer + groupShape 圆角 +
                        // cardInset 内边距; 液态玻璃/经典取值差异已封在
                        // group_corner_dp(style) 单点(同 SettingsLayout.groupShape())。
                        egui::Frame::new()
                            .fill(scheme.surface_container)
                            .corner_radius(group_corner_dp(style))
                            .inner_margin(egui::Margin::same(GALLERY_GROUP_CARD_INSET_DP))
                            .show(ui, |ui| {
                                // 外层 show_gallery 把 item_spacing.y 设成了 12(行间距),
                                // Frame 内层子区会继承这个值, 叠加在下面手写的
                                // add_space(10/12) 上面, 必须先清零, 竖向间距完全交给
                                // 手写的 add_space 控制。
                                ui.spacing_mut().item_spacing.y = 0.0;
                                // AccordionHeader(expanded=true, onToggle=onCollapse): 整行可点,
                                // 点击回传组 key; 外层 route_seam/widget_gallery.rs 对「再收到
                                // 同一 key」已有收起语义(:19-22), 这里复用同一回传通道。
                                if expanded_group_header(ui, scheme, &title, style) {
                                    clicked = Some(group.key.to_string());
                                }
                                ui.add_space(GALLERY_GROUP_HEADER_GAP_DP);
                                let mut index = 0usize;
                                let mut first_row = true;
                                while index < group.all_variants.len() {
                                    if !first_row {
                                        ui.add_space(GALLERY_GROUP_ROW_GAP_DP);
                                    }
                                    first_row = false;
                                    let card_width = gallery_card_width(ui);
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 12.0;
                                        for offset in 0..GALLERY_COLUMNS {
                                            let Some(variant) =
                                                group.all_variants.get(index + offset)
                                            else {
                                                // 奇数项补齐空占位, 维持 2 列表格对齐。
                                                ui.add_space(card_width);
                                                continue;
                                            };
                                            let enabled =
                                                card_enabled(interaction, variant.receiver_name);
                                            let size = gallery_card_size(
                                                ui,
                                                &group.all_variants,
                                                index + offset,
                                            );
                                            let card_key =
                                                format!("variant_{}", variant.receiver_name);
                                            if gallery_card(
                                                ui,
                                                scheme,
                                                variant.preview_image_res,
                                                variant.display_name_res,
                                                false,
                                                enabled,
                                                size,
                                                &card_key,
                                                interaction,
                                            ) {
                                                clicked = Some(variant.receiver_name.to_string());
                                            }
                                        }
                                    });
                                    index += GALLERY_COLUMNS;
                                }
                            });
                    }
                }
            }
            clicked
        })
        .inner
}

/// 编辑页帧动作(全部走 edit 模型单点回传, 本层不写存储)。
#[derive(Debug, Clone, PartialEq)]
pub enum EditPaintAction {
    WideSettings(WeekGridWideSettings),
    SetAppearance(TodayWidgetAppearance),
    BindTable(Option<i64>),
    SetAlias(bool),
    SetCompactTodayFirst(bool),
    /// 滚动开关被拨动: ShowConfirm 时壳层弹确认, Write 时直接落盘。
    Scroll(ScrollToggleDecision),
    /// 加号点击: 打开自定义取色弹窗(状态放壳层会话结构)。
    OpenColorPicker,
    /// 标题行关闭按钮点击: 移除该自定义底色。
    RemoveCustomColor(String),
}

/// 编辑页接线: 分区序消费 build_edit_sections, 每分区真实控件。
pub fn show_edit_page(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    state: &EditState,
    sections: &[EditSection],
    preview: Option<&EditAppearancePreview<'_>>,
) -> Option<EditPaintAction> {
    let inset = crate::render::subpage_shell::content_horizontal_inset_dp();
    egui::Frame::new()
        .inner_margin(inset)
        .show(ui, |ui| {
            edit_sections(ui, scheme, style, state, sections, preview)
        })
        .inner
}

/// WeekGridWidePreviewLoader.kt:90-97 固定 300×160dp 后等比显示。宽网格必须
/// 走专用绘制器; 紧凑网格会增加星期表头, 并把课程名改为逐字竖排。
fn paint_wide_grid_preview(
    ui: &mut egui::Ui,
    state: &EditState,
    preview: &EditAppearancePreview<'_>,
) {
    use crate::render::wide_shell::WideShellEnv;
    use crate::theme::palette::to_argb;
    use crate::widgets::appearance::resolve_today_scheme;
    use crate::widgets::scheme_host::{resolve_widget_color_scheme, scheme_for_appearance};
    use sleepy_core::prefs::keys::{
        DEFAULT_GRID_SHOW_SEPARATORS, KEY_GRID_SHOW_SEPARATORS, KEY_HOLIDAY_STYLE,
        KEY_WIDGET_COLORLESS,
    };

    let data = &preview.week;
    let base = resolve_widget_color_scheme(preview.prefs, &data.theme_key, data.is_dark);
    let appearance = resolve_today_scheme(
        &scheme_for_appearance(&base, data.is_dark),
        data.appearance.as_ref(),
    );
    let settings = state.wide_grid_settings;
    let vertical = settings.mode == WeekGridWideMode::Vertical;
    let holiday_style = preview.prefs.get_string(KEY_HOLIDAY_STYLE, "grey");
    let env = WideShellEnv {
        density: ui.available_width() / 300.0,
        vertical,
        label_left: vertical || settings.label_side == WeekGridWideLabelSide::Left,
        has_table: data.has_table,
        bg: appearance.bg,
        on_surface: appearance.on_surface,
        on_surface_variant: appearance.on_surface_variant,
        separator: to_argb(base.surface_variant),
        show_separators: preview
            .prefs
            .get_bool(KEY_GRID_SHOW_SEPARATORS, DEFAULT_GRID_SHOW_SEPARATORS),
        holiday_style: &holiday_style,
        colorless: preview.prefs.get_bool(KEY_WIDGET_COLORLESS, false),
    };
    let now = preview.resolved_today.and_time(chrono::NaiveTime::MIN)
        + chrono::Duration::minutes(i64::from(preview.now_min.unwrap_or(0)));
    crate::render::widgets_paint::show_week_grid_wide_widget(
        ui,
        data,
        now,
        settings,
        1.0,
        state.use_alias,
        &env,
        "widget_create_schedule",
        |course| {
            preview
                .colors
                .get(&course.id)
                .copied()
                .unwrap_or(preview.neutral)
        },
    );
}

/// WideGrid 分区绘制(WidgetEditWideGridSection.kt:93-151): 标题 + 仅无帧时的
/// 单行状态文案 + 整宽预览卡(真实绘制走专用宽网格, 无帧时同尺寸区域
/// 居中状态文案/转圈) + 仅 HORIZONTAL 时的侧位分组卡(两行单选, 行间分隔线)。
/// 形态(纵/横)由接收器固定, 本区不提供形态切换。
fn paint_wide_grid_section(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    state: &EditState,
    preview: Option<&EditAppearancePreview<'_>>,
) -> Option<EditPaintAction> {
    let mut action = None;
    styled_label(
        ui,
        "widget_wide_grid_preview",
        TypeToken::TitleSmall,
        scheme.on_surface,
    );
    ui.add_space(8.0);
    let mode = state.wide_grid_settings.mode;
    let has_frame = preview.is_some();
    let all_days_empty = preview.is_some_and(|p| p.week.days.iter().all(|d| d.courses.is_empty()));
    let status = wide_preview_status_for(has_frame, all_days_empty);
    let decision = wide_preview_decision(status, has_frame, mode);
    if decision.show_message {
        styled_label(
            ui,
            decision
                .message_res
                .unwrap_or(decision.no_frame_message_res),
            TypeToken::BodyMedium,
            scheme.on_surface_variant,
        );
        ui.add_space(12.0);
    }
    card_frame(scheme, style).inner_margin(16.0).show(ui, |ui| {
        let mode_label = match mode {
            WeekGridWideMode::Vertical => "widget_wide_grid_vertical",
            WeekGridWideMode::Horizontal => "widget_wide_grid_horizontal",
        };
        styled_label(ui, mode_label, TypeToken::TitleSmall, scheme.on_surface);
        ui.add_space(8.0);
        let inner_w = ui.available_width();
        if inner_w <= 0.0 {
            return;
        }
        let inner_h = inner_w / decision.preview_aspect;
        let (rect, _resp) =
            ui.allocate_exact_size(egui::vec2(inner_w, inner_h), egui::Sense::hover());
        if !ui.is_rect_visible(rect) {
            return;
        }
        if let Some(prev) = preview {
            ui.scope_builder(
                egui::UiBuilder::new()
                    .max_rect(rect)
                    .sense(egui::Sense::hover()),
                |ui| {
                    paint_wide_grid_preview(ui, state, prev);
                },
            );
        } else {
            if decision.show_spinner {
                let spinner_rect = egui::Rect::from_center_size(
                    egui::pos2(rect.center().x, rect.center().y - 10.0),
                    egui::vec2(20.0, 20.0),
                );
                ui.put(spinner_rect, egui::Spinner::new().size(20.0));
            }
            ui.painter().text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                crate::render::strings::resolve_string(decision.no_frame_message_res),
                text_format(TypeToken::BodyMedium).font_id,
                scheme.on_surface_variant,
            );
        }
    });
    if !decision.side_options.is_empty() {
        ui.add_space(12.0);
        card_frame(scheme, style).inner_margin(16.0).show(ui, |ui| {
            for (index, side) in decision.side_options.iter().enumerate() {
                if index > 0 {
                    reminder_sub_divider(ui, scheme, style);
                }
                let label = match side {
                    WeekGridWideLabelSide::Left => "widget_wide_grid_left",
                    WeekGridWideLabelSide::Right => "widget_wide_grid_right",
                };
                if radio_row(
                    ui,
                    scheme,
                    label,
                    state.wide_grid_settings.label_side == *side,
                    true,
                ) {
                    action = Some(EditPaintAction::WideSettings(WeekGridWideSettings {
                        label_side: *side,
                        ..state.wide_grid_settings
                    }));
                }
            }
        });
    }
    action
}

fn edit_sections(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    state: &EditState,
    sections: &[EditSection],
    preview: Option<&EditAppearancePreview<'_>>,
) -> Option<EditPaintAction> {
    let mut action = None;
    for (index, section) in sections.iter().enumerate() {
        if index > 0 {
            ui.add_space(
                crate::screens::mine::settings::layout::SECTION_GAP_DP
                    - ui.spacing().item_spacing.y,
            );
        }
        match section {
            EditSection::WideGrid => {
                if let Some(next) = paint_wide_grid_section(ui, scheme, style, state, preview) {
                    action = Some(next);
                }
            }
            EditSection::Appearance => {
                styled_label(
                    ui,
                    "widget_edit_appearance",
                    TypeToken::TitleSmall,
                    scheme.on_surface,
                );
                ui.add_space(8.0);
                // 预览块底色/内边距与安卓一致。小号周网格先按160×160绘制，
                // 再连同字体和裁切框等比缩放，预览不接受输入。宽网格由专用分区承载。
                let wide_family = preview.is_some_and(|prev| {
                    matches!(
                        prev.family,
                        crate::widgets::forms::WidgetFamily::WeekGridVertical
                            | crate::widgets::forms::WidgetFamily::WeekGridHorizontal
                    )
                });
                if let Some(prev) = preview.filter(|_| !wide_family) {
                    let avail_w = ui.available_width();
                    if avail_w > 0.0 {
                        egui::Frame::new()
                            .fill(egui::Color32::from_rgb(0x30, 0x36, 0x2E))
                            .corner_radius(group_corner_dp(style))
                            .inner_margin(16.0)
                            .show(ui, |ui| {
                                let inner_w = ui.available_width();
                                let (logical_w, logical_h) = crate::host::float_runtime::edit_preview_logical_size(prev.family);
                                let inner_h = inner_w * (logical_h / logical_w);
                                let (rect, _resp) = ui.allocate_exact_size(
                                    egui::vec2(inner_w, inner_h),
                                    egui::Sense::hover(),
                                );
                                if ui.is_rect_visible(rect) {
                                    ui.scope_builder(
                                        egui::UiBuilder::new()
                                            .max_rect(rect)
                                            .sense(egui::Sense::hover()),
                                        |ui| {
                                            if prev.family == crate::widgets::forms::WidgetFamily::WeekGridSmall {
                                                let scale = inner_w / logical_w;
                                                let transform = egui::emath::TSTransform::new(
                                                    rect.min.to_vec2() * (1.0 - scale), scale,
                                                );
                                                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(
                                                    egui::Rect::from_min_size(rect.min, egui::vec2(logical_w, logical_h)),
                                                ));
                                                child.set_clip_rect(transform.inverse() * rect.intersect(ui.clip_rect()));
                                                child.with_visual_transform(transform, |ui| {
                                                    crate::host::float_runtime::paint_widget_form(
                                                        ui, scheme, prev.prefs, prev.family, &prev.today,
                                                        &prev.two_day, &prev.week, prev.resolved_today,
                                                        prev.now_min, logical_w, logical_h,
                                                        |c| prev.colors.get(&c.id).copied().unwrap_or(prev.neutral),
                                                    );
                                                });
                                                return;
                                            }
                                            crate::host::float_runtime::paint_widget_form(
                                                ui,
                                                scheme,
                                                prev.prefs,
                                                prev.family,
                                                &prev.today,
                                                &prev.two_day,
                                                &prev.week,
                                                prev.resolved_today,
                                                prev.now_min,
                                                inner_w,
                                                inner_h,
                                                |c| {
                                                    prev.colors
                                                        .get(&c.id)
                                                        .copied()
                                                        .unwrap_or(prev.neutral)
                                                },
                                            );
                                        },
                                    );
                                }
                            });
                        ui.add_space(8.0);
                    }
                }
                // 分组卡(透明度+颜色+开关+重置收进同一张卡, cardGap(8)=分区标题/预览块/卡三者间距;
                // 卡自身不留内边距, 各块/行自行补左右 16, 避免跟卡边距叠成 32, 开关行与
                // 重置行走 settings_toggle_row 自带的 0 左右边距再自行加垫)。
                card_frame(scheme, style).inner_margin(0.0).show(ui, |ui| {
                    egui::Frame::new().inner_margin(16.0).show(ui, |ui| {
                        let outcome = crate::render::value_slider::opacity_value_slider(
                            ui,
                            scheme,
                            style,
                            state.appearance.opacity,
                            state.opacity_baseline,
                        );
                        if outcome.changed {
                            let (_, write) =
                                opacity_slider_change(&state.appearance, outcome.value as f32);
                            if let Some(next) = write {
                                action = Some(EditPaintAction::SetAppearance(next));
                            }
                        }
                        if outcome.released {
                            if let Some(next) =
                                opacity_slider_finish(&state.appearance, outcome.value)
                            {
                                action = Some(EditPaintAction::SetAppearance(next));
                            }
                        }
                    });
                    appearance_card_divider(ui, scheme, style);
                    egui::Frame::new().inner_margin(16.0).show(ui, |ui| {
                        // 标题行(:264-299): 左标题占满, 右十六进制或默认文案, 可删时再加关闭按钮。
                        let selected_hex = crate::widgets::appearance::normalize_hex(
                            state.appearance.background_color_hex.as_deref(),
                        );
                        let removable =
                            removable_hex(&state.appearance, &state.custom_background_colors);
                        let row_height = 28.0f32;
                        let desired = egui::vec2(ui.available_width(), row_height);
                        let (row_rect, _) = ui.allocate_exact_size(desired, egui::Sense::hover());
                        let mut remove_resp = None;
                        if ui.is_rect_visible(row_rect) {
                            let mut right_x = row_rect.right();
                            if removable.is_some() {
                                let button_rect = egui::Rect::from_center_size(
                                    egui::pos2(right_x - 14.0, row_rect.center().y),
                                    egui::vec2(28.0, 28.0),
                                );
                                let resp = ui.interact(
                                    button_rect,
                                    ui.scope_id()
                                        .with(("widget-remove-custom-color", state.widget_id)),
                                    egui::Sense::click(),
                                );
                                let resp =
                                    resp.on_hover_text(crate::render::strings::resolve_string(
                                        "widget_remove_custom_color",
                                    ));
                                let icon_rect = egui::Rect::from_center_size(
                                    button_rect.center(),
                                    egui::vec2(16.0, 16.0),
                                );
                                icons::paint_icon(
                                    ui.painter(),
                                    &icons::CLOSE_OUTLINED,
                                    icon_rect,
                                    scheme.on_surface_variant,
                                );
                                right_x -= 28.0;
                                remove_resp = Some(resp);
                            }
                            let hex_text = selected_hex.clone().unwrap_or_else(|| {
                                crate::render::strings::resolve_string(
                                    "widget_background_color_default",
                                )
                            });
                            let galley = ui.painter().layout_no_wrap(
                                hex_text,
                                text_format(TypeToken::BodySmall).font_id,
                                scheme.on_surface_variant,
                            );
                            let text_pos = egui::pos2(
                                right_x - galley.size().x,
                                row_rect.center().y - galley.size().y / 2.0,
                            );
                            ui.painter()
                                .galley(text_pos, galley, scheme.on_surface_variant);
                            // 标题左对齐、行内垂直居中, 宽度到右侧文案左边再减 12
                            // (WidgetEditAppearanceSection.kt:264-303 同行横排, 间距 12)。
                            let title_max_width = (text_pos.x - 12.0 - row_rect.left()).max(0.0);
                            let mut title_format = text_format(TypeToken::BodyMedium);
                            title_format.color = scheme.on_surface;
                            let mut title_job = egui::text::LayoutJob::single_section(
                                crate::render::strings::resolve_string("widget_background_color"),
                                title_format,
                            );
                            title_job.wrap.max_width = title_max_width;
                            title_job.wrap.max_rows = 1;
                            title_job.wrap.break_anywhere = true;
                            title_job.wrap.overflow_character = Some('…');
                            let title_galley = ui.painter().layout_job(title_job);
                            let title_pos = egui::pos2(
                                row_rect.left(),
                                row_rect.center().y - title_galley.size().y / 2.0,
                            );
                            ui.painter()
                                .galley(title_pos, title_galley, scheme.on_surface);
                        }
                        if let Some(resp) = remove_resp {
                            if resp.clicked() {
                                if let Some(hex) = removable.clone() {
                                    action = Some(EditPaintAction::RemoveCustomColor(hex));
                                }
                            }
                        }
                        // 色板流式排列(:300-341): 默认色块 + 预设/自定义色板 + 加号。
                        ui.horizontal_wrapped(|ui| {
                            ui.spacing_mut().item_spacing = egui::vec2(10.0, 10.0);
                            let default_selected = selected_hex.is_none();
                            let (rect, resp) = ui
                                .allocate_exact_size(egui::vec2(36.0, 36.0), egui::Sense::click());
                            if ui.is_rect_visible(rect) {
                                let center = rect.center();
                                ui.painter().circle_filled(
                                    center,
                                    18.0,
                                    scheme.surface_container_highest,
                                );
                                let icon_rect =
                                    egui::Rect::from_center_size(center, egui::vec2(18.0, 18.0));
                                if default_selected {
                                    ui.painter().circle_stroke(
                                        center,
                                        18.0,
                                        egui::Stroke::new(2.0, scheme.primary),
                                    );
                                    icons::paint_icon(
                                        ui.painter(),
                                        &icons::CHECK_OUTLINED,
                                        icon_rect,
                                        scheme.primary,
                                    );
                                } else {
                                    icons::paint_icon(
                                        ui.painter(),
                                        &icons::AUTO_AWESOME_OUTLINED,
                                        icon_rect,
                                        scheme.on_surface_variant,
                                    );
                                }
                            }
                            if resp.clicked() {
                                action = Some(EditPaintAction::SetAppearance(
                                    default_swatch_click(&state.appearance),
                                ));
                            }
                            for hex in swatch_list(&state.custom_background_colors) {
                                let Some(argb) =
                                    crate::widgets::appearance::parse_hex_rgb(Some(&hex))
                                else {
                                    continue;
                                };
                                let fill = egui::Color32::from_rgb(
                                    ((argb >> 16) & 0xFF) as u8,
                                    ((argb >> 8) & 0xFF) as u8,
                                    (argb & 0xFF) as u8,
                                );
                                let selected = state
                                    .appearance
                                    .background_color_hex
                                    .as_deref()
                                    .is_some_and(|h| h.eq_ignore_ascii_case(&hex));
                                let (rect, resp) = ui.allocate_exact_size(
                                    egui::vec2(36.0, 36.0),
                                    egui::Sense::click(),
                                );
                                if ui.is_rect_visible(rect) {
                                    let center = rect.center();
                                    ui.painter().circle_filled(center, 18.0, fill);
                                    if selected {
                                        ui.painter().circle_stroke(
                                            center,
                                            18.0,
                                            egui::Stroke::new(2.0, scheme.primary),
                                        );
                                        let check_tint =
                                            if crate::theme::course_color::luminance_color(fill)
                                                < 0.5
                                            {
                                                egui::Color32::WHITE
                                            } else {
                                                egui::Color32::BLACK
                                            };
                                        let icon_rect = egui::Rect::from_center_size(
                                            center,
                                            egui::vec2(18.0, 18.0),
                                        );
                                        icons::paint_icon(
                                            ui.painter(),
                                            &icons::CHECK_OUTLINED,
                                            icon_rect,
                                            check_tint,
                                        );
                                    } else {
                                        ui.painter().circle_stroke(
                                            center,
                                            18.0,
                                            egui::Stroke::new(1.0, scheme.outline_variant),
                                        );
                                    }
                                }
                                if resp.clicked() {
                                    action = Some(EditPaintAction::SetAppearance(swatch_click(
                                        &state.appearance,
                                        &hex,
                                    )));
                                }
                            }
                            let (rect, resp) = ui
                                .allocate_exact_size(egui::vec2(36.0, 36.0), egui::Sense::click());
                            if ui.is_rect_visible(rect) {
                                let center = rect.center();
                                let stroke_color = with_alpha(scheme.on_surface_variant, 0.6);
                                dashed_circle_stroke(
                                    ui.painter(),
                                    center,
                                    17.25,
                                    egui::Stroke::new(1.5, stroke_color),
                                    8.0,
                                    6.0,
                                );
                                let icon_rect =
                                    egui::Rect::from_center_size(center, egui::vec2(18.0, 18.0));
                                icons::paint_icon(
                                    ui.painter(),
                                    &icons::ADD_OUTLINED,
                                    icon_rect,
                                    scheme.on_surface_variant,
                                );
                            }
                            if resp.clicked() {
                                action = Some(EditPaintAction::OpenColorPicker);
                            }
                        });
                    });
                    if marker_capsule_visible(state.receiver_simple_name.as_deref()) {
                        appearance_card_divider(ui, scheme, style);
                        egui::Frame::new()
                            .inner_margin(egui::Margin::symmetric(16, 0))
                            .show(ui, |ui| {
                                let mut marker_on = state.appearance.course_color_marker;
                                let _ = padded_settings_toggle_row(
                                    ui,
                                    scheme,
                                    style,
                                    &crate::render::strings::resolve_string(
                                        "widget_course_color_marker",
                                    ),
                                    None,
                                    &mut marker_on,
                                );
                                if marker_on != state.appearance.course_color_marker {
                                    action = Some(EditPaintAction::SetAppearance(
                                        TodayWidgetAppearance {
                                            course_color_marker: marker_on,
                                            ..state.appearance.clone()
                                        },
                                    ));
                                }
                            });

                        appearance_card_divider(ui, scheme, style);
                        egui::Frame::new()
                            .inner_margin(egui::Margin::symmetric(16, 0))
                            .show(ui, |ui| {
                                let mut capsule_on = state.appearance.show_remaining_course_capsule;
                                let _ = padded_settings_toggle_row(
                                    ui,
                                    scheme,
                                    style,
                                    &crate::render::strings::resolve_string(
                                        "widget_show_remaining_course_capsule",
                                    ),
                                    None,
                                    &mut capsule_on,
                                );
                                if capsule_on != state.appearance.show_remaining_course_capsule {
                                    action = Some(EditPaintAction::SetAppearance(
                                        TodayWidgetAppearance {
                                            show_remaining_course_capsule: capsule_on,
                                            ..state.appearance.clone()
                                        },
                                    ));
                                }
                            });
                    }
                    // 重置行上方分隔线(SettingsListRow 同款左右缩进 16, 只有经典画;
                    // 这里之前没有画过, 不是重复); 玻璃不画。
                    if !style.is_glasmio() {
                        let (rect, _) = ui.allocate_exact_size(
                            egui::vec2(ui.available_width(), 1.0),
                            egui::Sense::hover(),
                        );
                        ui.painter().rect_filled(
                            rect.shrink2(egui::vec2(DIVIDER_INSET_DP, 0.0)),
                            0.0,
                            mine_separator_color(
                                scheme,
                                style,
                                ui.ctx().global_style().visuals.dark_mode,
                            ),
                        );
                    }
                    // 重置行(:378-387): 最小高 48→52, 整行(含左右 16 内边距)都可点,
                    // 标题 primary 色, 无右箭头。不再用 Frame 的 inner_margin 收窄点击
                    // 区域, 改为在满宽矩形里手动留出文字左缩进。
                    const RESET_ROW_MIN_HEIGHT_DP: f32 = 52.0;
                    let reset_desired = egui::vec2(ui.available_width(), RESET_ROW_MIN_HEIGHT_DP);
                    let (reset_rect, reset_resp) =
                        ui.allocate_exact_size(reset_desired, egui::Sense::click());
                    if ui.is_rect_visible(reset_rect) {
                        ui.painter().text(
                            egui::pos2(reset_rect.left() + 16.0, reset_rect.center().y),
                            egui::Align2::LEFT_CENTER,
                            crate::render::strings::resolve_string("widget_reset_appearance"),
                            text_format(TypeToken::BodyMedium).font_id,
                            scheme.primary,
                        );
                    }
                    if reset_resp.clicked() {
                        action = Some(EditPaintAction::SetAppearance(reset_appearance()));
                    }
                });
            }
            EditSection::Schedule => {
                settings_section_title(ui, scheme, style, "widget_edit_schedule");
                ui.add_space(8.0);
                card_frame(scheme, style).inner_margin(0.0).show(ui, |ui| {
                    // 相邻选项行首尾相接, 不留 egui 默认的 item_spacing 缝隙。
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for (index, option) in build_schedule_options(state).into_iter().enumerate() {
                        if display_mode_option_row(
                            ui,
                            scheme,
                            style,
                            &option.label,
                            option.selected,
                            index > 0,
                        ) {
                            action = Some(EditPaintAction::BindTable(option.table_id));
                        }
                    }
                });
            }
            EditSection::Alias => {
                settings_section_title(ui, scheme, style, "widget_edit_alias");
                ui.add_space(8.0);
                card_frame(scheme, style).inner_margin(0.0).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for (index, option) in
                        build_alias_options(state.use_alias).into_iter().enumerate()
                    {
                        if display_mode_option_row(
                            ui,
                            scheme,
                            style,
                            option.label_res,
                            option.selected,
                            index > 0,
                        ) {
                            action = Some(EditPaintAction::SetAlias(option.value));
                        }
                    }
                });
            }
            EditSection::Compact => {
                settings_section_title(ui, scheme, style, "widget_edit_compact_window");
                ui.add_space(8.0);
                card_frame(scheme, style).inner_margin(0.0).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for (index, option) in build_compact_options(state.compact_today_first)
                        .into_iter()
                        .enumerate()
                    {
                        if display_mode_option_row(
                            ui,
                            scheme,
                            style,
                            option.label_res,
                            option.selected,
                            index > 0,
                        ) {
                            action = Some(EditPaintAction::SetCompactTodayFirst(option.value));
                        }
                    }
                });
            }
            EditSection::Scroll => {
                settings_section_title(ui, scheme, style, "settings_widget_advanced");
                ui.add_space(8.0);
                card_frame(scheme, style).inner_margin(0.0).show(ui, |ui| {
                    egui::Frame::new()
                        .inner_margin(egui::Margin::symmetric(16, 0))
                        .show(ui, |ui| {
                            let mut on = state.scroll_enabled;
                            let _ = padded_settings_toggle_row(
                                ui,
                                scheme,
                                style,
                                &crate::render::strings::resolve_string(
                                    "widget_scroll_dialog_title",
                                ),
                                Some(&crate::render::strings::resolve_string(
                                    "widget_edit_scroll_subtitle",
                                )),
                                &mut on,
                            );
                            if on != state.scroll_enabled {
                                action =
                                    Some(EditPaintAction::Scroll(build_scroll_toggle_decision(on)));
                            }
                        });
                });
            }
        }
    }
    action
}

/// 小窗行为设置卡(桌面新增三项): 行序与生效值取自 settings 单点,
/// 回传被拨动的开关与目标值。穿透开启时锁定位恒生效, 拨它不回传。
pub fn show_behavior_settings(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    settings: &DesktopWidgetSettings,
) -> Option<(BehaviorToggleKind, bool)> {
    let mut changed = None;
    card_frame(scheme, style).inner_margin(0.0).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        for (index, row) in behavior_rows(settings).into_iter().enumerate() {
            if index > 0 {
                appearance_card_divider(ui, scheme, style);
            }
            egui::Frame::new()
                .inner_margin(egui::Margin::symmetric(16, 0))
                .show(ui, |ui| {
                    let mut on = row.value;
                    let _ = padded_settings_toggle_row(
                        ui,
                        scheme,
                        style,
                        &crate::render::strings::resolve_string(row.label_res),
                        None,
                        &mut on,
                    );
                    let pinned =
                        row.kind == BehaviorToggleKind::PositionLocked && settings.click_through;
                    if on != row.value && !pinned {
                        changed = Some((row.kind, on));
                    }
                });
        }
    });
    changed
}

/// 删除小窗行: 整行可点, 文字用 error 色。返回是否被点击。
pub fn show_widget_delete_row(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
) -> bool {
    card_frame(scheme, style)
        .inner_margin(0.0)
        .show(ui, |ui| {
            let (rect, resp) = ui
                .allocate_exact_size(egui::vec2(ui.available_width(), 52.0), egui::Sense::click());
            let label = crate::render::strings::resolve_string("delete");
            if ui.is_rect_visible(rect) {
                ui.painter().text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    &label,
                    text_format(TypeToken::BodyMedium).font_id,
                    scheme.error,
                );
            }
            resp.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), &label)
            });
            resp.clicked()
        })
        .inner
}

/// 创建结果接线: REQUESTED → 请求模型交壳层(本批不创建真窗口);
/// Hint → 提示文案键。返回壳层待消费的创建请求。
pub fn show_create_outcome(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    outcome: &PinOutcome,
) -> Option<CreateRequest> {
    match outcome {
        PinOutcome::Requested(request) => {
            egui::Frame::new()
                .fill(scheme.surface_container)
                .corner_radius(16.0f32)
                .inner_margin(egui::Margin::same(16))
                .show(ui, |ui| {
                    styled_label(
                        ui,
                        "widget_create_floating_title",
                        TypeToken::TitleSmall,
                        scheme.on_surface,
                    );
                });
            Some(request.clone())
        }
        PinOutcome::Hint(res) => {
            styled_label(ui, res, TypeToken::BodyMedium, scheme.on_surface_variant);
            None
        }
    }
}

#[cfg(test)]
mod appearance_toggle_tests {
    use super::*;
    use egui::{Context, Event, Modifiers, PointerButton, RawInput, Shape};

    pub(super) fn style() -> SettingsStyle {
        SettingsStyle::resolve(false, false)
    }

    pub(super) fn base_input() -> RawInput {
        RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                egui::vec2(600.0, 1200.0),
            )),
            ..Default::default()
        }
    }

    pub(super) fn edit_state(receiver: &str) -> EditState {
        EditState {
            widget_id: 1,
            current_binding: None,
            available_tables: vec![],
            use_alias: false,
            receiver_simple_name: Some(receiver.to_string()),
            scroll_enabled: true,
            compact_today_first: true,
            wide_grid_settings: WeekGridWideSettings::default(),
            appearance: TodayWidgetAppearance::default(),
            custom_background_colors: vec![],
            opacity_baseline: 100,
        }
    }

    /// 开关轨道形状(material_switch): 52x32、圆角 16, 与滑杆手柄、色板按钮、
    /// 重置按钮的圆角/尺寸都不同, 用来在不解析控件树的情况下定位点击落点。
    fn switch_track_center(shapes: &[egui::epaint::ClippedShape]) -> Option<egui::Pos2> {
        shapes.iter().find_map(|c| match &c.shape {
            Shape::Rect(r)
                if r.corner_radius == egui::CornerRadius::same(16)
                    && (r.rect.width() - 52.0).abs() < 0.5
                    && (r.rect.height() - 32.0).abs() < 0.5 =>
            {
                Some(r.rect.center())
            }
            _ => None,
        })
    }

    pub(super) fn click(
        ctx: &Context,
        scheme: &WakeUpColorScheme,
        state: &EditState,
        pos: egui::Pos2,
    ) {
        let sections = crate::screens::widgets::edit::build_edit_sections(
            state.receiver_simple_name.as_deref(),
        );
        let press = RawInput {
            events: vec![
                Event::PointerMoved(pos),
                Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed: true,
                    modifiers: Modifiers::default(),
                },
            ],
            ..base_input()
        };
        let mut mid = ctx.run_ui(press, |ui| {
            let _ = show_edit_page(ui, scheme, style(), state, &sections, None);
        });
        mid.textures_delta.clear();
    }

    pub(super) fn release(
        ctx: &Context,
        scheme: &WakeUpColorScheme,
        state: &EditState,
        pos: egui::Pos2,
    ) -> Option<EditPaintAction> {
        let sections = crate::screens::widgets::edit::build_edit_sections(
            state.receiver_simple_name.as_deref(),
        );
        let release = RawInput {
            events: vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::default(),
            }],
            ..base_input()
        };
        let mut action = None;
        let mut out = ctx.run_ui(release, |ui| {
            action = show_edit_page(ui, scheme, style(), state, &sections, None);
        });
        out.textures_delta.clear();
        action
    }

    /// Today 系列点击课程色标记开关: 只有 course_color_marker 取反, 其余字段不变。
    #[test]
    fn today_series_toggles_only_course_color_marker() {
        let ctx = Context::default();
        crate::theme::fonts::install_fonts(&ctx);
        let scheme = crate::theme::palette::light_scheme();
        let state = edit_state("TodayWidgetReceiver");
        let sections = crate::screens::widgets::edit::build_edit_sections(
            state.receiver_simple_name.as_deref(),
        );

        let mut warm = ctx.run_ui(base_input(), |ui| {
            let _ = show_edit_page(ui, &scheme, style(), &state, &sections, None);
        });
        warm.textures_delta.clear();
        let mut probe = ctx.run_ui(base_input(), |ui| {
            let _ = show_edit_page(ui, &scheme, style(), &state, &sections, None);
        });
        probe.textures_delta.clear();

        let pos = switch_track_center(&probe.shapes).expect("应能画出课程色标记开关");
        click(&ctx, &scheme, &state, pos);
        let action = release(&ctx, &scheme, &state, pos);

        let expected = TodayWidgetAppearance {
            course_color_marker: !state.appearance.course_color_marker,
            ..state.appearance.clone()
        };
        assert_eq!(action, Some(EditPaintAction::SetAppearance(expected)));
    }

    /// TwoDay 系列点击剩余课程胶囊开关: 只有 show_remaining_course_capsule 取反。
    #[test]
    fn twoday_series_toggles_only_capsule() {
        let ctx = Context::default();
        crate::theme::fonts::install_fonts(&ctx);
        let scheme = crate::theme::palette::light_scheme();
        let state = edit_state("TwoDaySmallWidgetReceiver");
        let sections = crate::screens::widgets::edit::build_edit_sections(
            state.receiver_simple_name.as_deref(),
        );

        let mut warm = ctx.run_ui(base_input(), |ui| {
            let _ = show_edit_page(ui, &scheme, style(), &state, &sections, None);
        });
        warm.textures_delta.clear();
        let mut probe = ctx.run_ui(base_input(), |ui| {
            let _ = show_edit_page(ui, &scheme, style(), &state, &sections, None);
        });
        probe.textures_delta.clear();

        // 三条开关行同形状: 课程色标记、剩余课程胶囊、滚动三条开关行
        // (滚动分区同样有一个开关轨道, WidgetEditScrollSection 安卓源码同理)。
        let mut hits = Vec::new();
        for c in &probe.shapes {
            if let Shape::Rect(r) = &c.shape {
                if r.corner_radius == egui::CornerRadius::same(16)
                    && (r.rect.width() - 52.0).abs() < 0.5
                    && (r.rect.height() - 32.0).abs() < 0.5
                {
                    hits.push(r.rect.center());
                }
            }
        }
        hits.sort_by(|a, b| a.y.partial_cmp(&b.y).unwrap());
        assert_eq!(hits.len(), 3, "课程色标记、剩余课程胶囊、滚动三条开关行");
        let pos = hits[1];
        click(&ctx, &scheme, &state, pos);
        let action = release(&ctx, &scheme, &state, pos);

        let expected = TodayWidgetAppearance {
            show_remaining_course_capsule: !state.appearance.show_remaining_course_capsule,
            ..state.appearance.clone()
        };
        assert_eq!(action, Some(EditPaintAction::SetAppearance(expected)));
    }

    /// WeekGrid 系列不适用 Appearance 分区, 两个开关都不出现。
    #[test]
    fn week_grid_series_has_no_marker_capsule_rows() {
        let ctx = Context::default();
        crate::theme::fonts::install_fonts(&ctx);
        let scheme = crate::theme::palette::light_scheme();
        let state = edit_state("WeekGridVerticalWidgetProvider");
        let sections = crate::screens::widgets::edit::build_edit_sections(
            state.receiver_simple_name.as_deref(),
        );

        let mut out = ctx.run_ui(base_input(), |ui| {
            let _ = show_edit_page(ui, &scheme, style(), &state, &sections, None);
        });
        out.textures_delta.clear();

        assert!(
            switch_track_center(&out.shapes).is_none(),
            "WeekGrid 不应出现开关轨道"
        );
    }
}

#[cfg(test)]
mod background_color_tests {
    use super::appearance_toggle_tests::{base_input, click, edit_state, release, style};
    use super::*;
    use egui::{Context, Shape};

    /// 扫描圆形色板(半径 18, 对应 36 直径色块): 返回 (圆心, 填充色) 列表,
    /// 按圆心 x 升序(与流式排列的绘制序一致)。
    fn circle_swatches(shapes: &[egui::epaint::ClippedShape]) -> Vec<(egui::Pos2, egui::Color32)> {
        let mut out: Vec<(egui::Pos2, egui::Color32)> = shapes
            .iter()
            .filter_map(|c| match &c.shape {
                Shape::Circle(circle) if (circle.radius - 18.0).abs() < 0.5 => {
                    Some((circle.center, circle.fill))
                }
                _ => None,
            })
            .collect();
        out.sort_by(|a, b| a.0.x.partial_cmp(&b.0.x).unwrap());
        out
    }

    /// 默认色块点击只清底色, 其余字段不变。
    #[test]
    fn default_swatch_click_only_clears_background_color() {
        let ctx = Context::default();
        crate::theme::fonts::install_fonts(&ctx);
        let scheme = crate::theme::palette::light_scheme();
        let mut state = edit_state("TodayWidgetReceiver");
        state.appearance.background_color_hex = Some("#E3EDF7".to_string());
        let sections = crate::screens::widgets::edit::build_edit_sections(
            state.receiver_simple_name.as_deref(),
        );

        let mut warm = ctx.run_ui(base_input(), |ui| {
            let _ = show_edit_page(ui, &scheme, style(), &state, &sections, None);
        });
        warm.textures_delta.clear();
        let mut probe = ctx.run_ui(base_input(), |ui| {
            let _ = show_edit_page(ui, &scheme, style(), &state, &sections, None);
        });
        probe.textures_delta.clear();

        let swatches = circle_swatches(&probe.shapes);
        let default_center = swatches
            .iter()
            .find(|(_, fill)| *fill == scheme.surface_container_highest)
            .map(|(center, _)| *center)
            .expect("应能画出默认色块");

        click(&ctx, &scheme, &state, default_center);
        let action = release(&ctx, &scheme, &state, default_center);

        let expected = TodayWidgetAppearance {
            background_color_hex: None,
            ..state.appearance.clone()
        };
        assert_eq!(action, Some(EditPaintAction::SetAppearance(expected)));
    }

    /// 加号色块(流式排列末位, 预设色板全无选中/自定义色时紧随最后一个预设)
    /// 点击产生打开取色动作, 不直接改外观。
    #[test]
    fn add_button_click_opens_color_picker() {
        let ctx = Context::default();
        crate::theme::fonts::install_fonts(&ctx);
        let scheme = crate::theme::palette::light_scheme();
        let state = edit_state("TodayWidgetReceiver");
        let sections = crate::screens::widgets::edit::build_edit_sections(
            state.receiver_simple_name.as_deref(),
        );

        let mut warm = ctx.run_ui(base_input(), |ui| {
            let _ = show_edit_page(ui, &scheme, style(), &state, &sections, None);
        });
        warm.textures_delta.clear();
        let mut probe = ctx.run_ui(base_input(), |ui| {
            let _ = show_edit_page(ui, &scheme, style(), &state, &sections, None);
        });
        probe.textures_delta.clear();

        let swatches = circle_swatches(&probe.shapes);
        // 每个色块都画 circle_filled(底色) + circle_stroke(选中/未选中边)两个
        // 同心圆形状, 无自定义色时 = (默认色块 + 5 个预设) x 2; 加号紧随最后
        // 一个色块, 同一行、按 36 直径 + 10 间距的节距右移一格。
        let expected_count = 2 * (1 + crate::widgets::appearance::PRESET_BACKGROUND_HEXES.len());
        assert_eq!(swatches.len(), expected_count, "应画出默认色块加全部预设");
        let last = swatches.last().copied().expect("至少有一个色块");
        let add_center = egui::pos2(last.0.x + 36.0 + 10.0, last.0.y);

        click(&ctx, &scheme, &state, add_center);
        let action = release(&ctx, &scheme, &state, add_center);

        assert_eq!(action, Some(EditPaintAction::OpenColorPicker));
    }
}

#[cfg(test)]
mod appearance_preview_tests {
    //! 外观区预览块绘制: 有预览数据时画出底色 #30362E 的容器, 没有(宽网格/
    //! 未绑表)时整块不画, 只保留分组卡(不额外留预览的空隙)。
    use super::appearance_toggle_tests::{base_input, edit_state, style};
    use super::*;
    use crate::widgets::models::{TwoDayData, WeekData, WidgetData};
    use egui::{Context, Shape};
    use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs};
    use std::collections::HashMap;

    fn base_fill_rect_present(shapes: &[egui::epaint::ClippedShape]) -> bool {
        shapes.iter().any(|c| {
            matches!(&c.shape, Shape::Rect(r) if r.fill == egui::Color32::from_rgb(0x30, 0x36, 0x2E))
        })
    }

    fn sample_preview(prefs: &AppPrefs<JsonFilePrefs>) -> EditAppearancePreview<'_> {
        let today = chrono::NaiveDate::from_ymd_opt(2026, 12, 29).unwrap();
        EditAppearancePreview {
            prefs: prefs.store(),
            family: crate::widgets::forms::WidgetFamily::Today,
            today: WidgetData::new(
                today,
                Vec::new(),
                sleepy_core::time_table::DEFAULT_TIME_JSON.to_string(),
                true,
            ),
            two_day: TwoDayData::new(Vec::new(), false),
            week: WeekData::new(Vec::new(), false),
            resolved_today: today,
            now_min: Some(540),
            colors: HashMap::new(),
            neutral: 0xFF8899AA,
        }
    }

    /// 小号周网格的外框保持正方形，逻辑卡片和裁切框一起放大。
    #[test]
    fn week_grid_small_preview_keeps_square_and_scales_the_logical_card() {
        let scheme = crate::theme::palette::light_scheme();
        let state = edit_state("WeekGridSmallWidgetProvider");
        let sections = crate::screens::widgets::edit::build_edit_sections(
            state.receiver_simple_name.as_deref(),
        );
        let prefs = AppPrefs::new(JsonFilePrefs::in_memory());
        let mut preview = sample_preview(&prefs);
        preview.family = crate::widgets::forms::WidgetFamily::WeekGridSmall;
        assert_eq!(
            crate::host::float_runtime::edit_preview_logical_size(preview.family),
            (160.0, 160.0)
        );
        let ctx = Context::default();
        crate::theme::fonts::install_fonts(&ctx);
        let mut out = ctx.run_ui(base_input(), |ui| {
            let _ = show_edit_page(ui, &scheme, style(), &state, &sections, Some(&preview));
        });
        let container = out
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                Shape::Rect(rect) if rect.fill == egui::Color32::from_rgb(0x30, 0x36, 0x2E) => {
                    Some(rect.rect)
                }
                _ => None,
            })
            .expect("small preview container");
        assert!((container.width() - container.height()).abs() < 1.0);
        let inner = container.shrink(16.0);
        assert!(inner.width() > 160.0);
        assert!(out
            .shapes
            .iter()
            .any(
                |shape| (shape.clip_rect.width() - inner.width()).abs() < 1.0
                    && (shape.clip_rect.height() - inner.height()).abs() < 1.0
            ));
        out.textures_delta.clear();
    }

    /// Today 系列、已有预览数据: 画出底色 #30362E 的预览容器。
    #[test]
    fn today_preview_paints_base_fill_when_present() {
        let ctx = Context::default();
        crate::theme::fonts::install_fonts(&ctx);
        let scheme = crate::theme::palette::light_scheme();
        let state = edit_state("TodayWidgetReceiver");
        let sections = crate::screens::widgets::edit::build_edit_sections(
            state.receiver_simple_name.as_deref(),
        );
        let prefs = AppPrefs::new(JsonFilePrefs::in_memory());
        let preview = sample_preview(&prefs);

        let mut out = ctx.run_ui(base_input(), |ui| {
            let _ = show_edit_page(ui, &scheme, style(), &state, &sections, Some(&preview));
        });
        out.textures_delta.clear();

        assert!(
            base_fill_rect_present(&out.shapes),
            "有预览数据时应画出 #30362E 预览容器"
        );
    }

    /// 没有预览数据(未绑表/宽网格): 不画 #30362E 容器。
    #[test]
    fn no_preview_paints_no_base_fill() {
        let ctx = Context::default();
        crate::theme::fonts::install_fonts(&ctx);
        let scheme = crate::theme::palette::light_scheme();
        let state = edit_state("TodayWidgetReceiver");
        let sections = crate::screens::widgets::edit::build_edit_sections(
            state.receiver_simple_name.as_deref(),
        );

        let mut out = ctx.run_ui(base_input(), |ui| {
            let _ = show_edit_page(ui, &scheme, style(), &state, &sections, None);
        });
        out.textures_delta.clear();

        assert!(
            !base_fill_rect_present(&out.shapes),
            "没有预览数据时不应画出 #30362E 容器"
        );
    }
}
