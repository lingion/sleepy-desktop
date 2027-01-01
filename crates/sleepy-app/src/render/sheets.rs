//! render-1 义务4: detail/share 弹层绘制接线(screens-2 消费面)。
//! 决策唯一真源 = screens/today/detail.rs 与 share.rs(已锁), 本文件只做
//! 像素折算与绘制, 零第二份决策。基线视觉证据(冻结 b356e2349):
//! - CourseDetailSheet.kt:102-103 sheet shape: LiquidGlass → null(玻璃回调画,
//!   本层外壳折合上 36/下 20, 见 sheet_shell), 否则 topStart/topEnd 28dp;
//! - :113-117 body pad horizontal 20 / vertical 12, spacedBy 12, 底部 pad 24;
//! - :142-152 编辑按钮 fillMaxWidth heightIn(min=Buttons.regularHeight=48dp,
//!   Theme.kt:420), shape = nativeGlass ? null : Buttons.shape(large 16dp);
//! - :188-198 置顶区标题 titleSmall SemiBold pad top/bottom 4, spacedBy 2;
//! - :209-232 行 min 48dp vertical pad 8 spacedBy 8, RadioButton
//!   primary/onSurfaceVariant, label bodyMedium maxLines1 ellipsis;
//! - :254-270 SheetHeader bg = LiquidGlass&&host ? Transparent : surfaceContainer,
//!   pad start16/top16/bottom12/end16, title titleLarge maxLines3;
//! - :283-291 TimeChip labelMedium onSecondaryContainer, medium(12dp) 圆角,
//!   secondaryContainer 底, pad 12/6;
//! - :292-308 DetailRow key 宽 54dp, 间距 12dp, bodyMedium,
//!   key onSurfaceVariant / value onSurface;
//! - ShareScheduleSheet.kt:63-68 标题 titleMedium SemiBold pad 16/12;
//!   :92-95 分隔线 thickness 0.5dp, outlineVariant.copy(alpha=hairline 0.3),
//!   水平 pad 16, 五入口间 4 条;
//! - ExportScreen.kt:591-629 ExportItem classic: 行 pad 16/14, 图标盒 44dp
//!   clip(LiquidGlass?FlClashGlassShape(12):medium) bg primaryContainer,
//!   图标 tint onPrimaryContainer(资源批已接真源: 五入口图标
//!   ShareScheduleSheet.kt:70/98/123/147/169 Link/Star/Share/Code/CalendarMonth),
//!   Spacer controlGap 12, Column spacedBy descriptionGap 4,
//!   title=SettingsLayout.headingStyle, subtitle=bodySmall onSurfaceVariant;
//!   glasmio 分支委托 SettingsPreferenceEntry(行高/内边距走 settings layout 单点)。
//!
//! 动作回传: 详情 Edit / DefaultTopChange(经 detail::select_default_top 单点),
//! 分享 ShareFormat(载荷生成归 share::share_payload, 本层只回传选中格式)。
//! PresentationCache: screens/today/model.rs 明示缓存属状态容器优化非决策,
//! 不移植; 本层按模型输出直接绘制(协调者已批准记档)。

use egui::Color32;
use sleepy_core::prefs::store::UiStyle;

use crate::render::strings::resolve_string;
use crate::screens::mine::settings::layout::{
    preference_row_height, preference_row_vertical_padding, SettingsStyle,
};
use crate::screens::today::detail::{select_default_top, CourseDetailSheet, DefaultTopChange};
use crate::screens::today::share::{share_entries, ShareFormat};
use crate::theme::mode::alpha;
use crate::theme::palette::WakeUpColorScheme;
use crate::theme::shape::{corner_radius, ShapeToken};
use crate::theme::type_scale::{text_format, TypeToken};

/// CourseDetailSheet.kt:102-103: LiquidGlass 弹层外壳交给 sheet_shell 的玻璃
/// 外形(折合上 36dp), 经典 topStart/topEnd 28dp。
pub fn sheet_top_corner(style: UiStyle) -> f32 {
    match style {
        UiStyle::Classic => 28.0,
        UiStyle::LiquidGlass => 36.0,
    }
}

/// 弹层外壳底角: 经典贴底 0, 玻璃外形下 20dp(GlassOverlays.kt:346-404
/// 悬浮外形, 本层折合, 非「折 0」)。
pub fn sheet_bottom_corner(style: UiStyle) -> f32 {
    match style {
        UiStyle::Classic => 0.0,
        UiStyle::LiquidGlass => 20.0,
    }
}

/// SheetHeader 底色(:254-259): LiquidGlass && 宿主在场 → 透明, 否则 surfaceContainer。
pub fn header_background(
    scheme: &WakeUpColorScheme,
    style: UiStyle,
    glass_host_present: bool,
) -> Color32 {
    if style == UiStyle::LiquidGlass && glass_host_present {
        Color32::TRANSPARENT
    } else {
        scheme.surface_container
    }
}

/// TimeChip clip(SleepyTheme.shapes.medium) = 12dp(:283)。
pub fn time_chip_corner() -> f32 {
    corner_radius(ShapeToken::Medium)
}

/// ShareScheduleSheet 五入口之间 4 条分隔线(:92/117/141/163)。
pub const fn share_divider_count() -> usize {
    4
}

/// 分隔线色(:94-95): outlineVariant.copy(alpha = Alpha.hairline)。
pub fn share_divider_color(scheme: &WakeUpColorScheme) -> Color32 {
    let base = scheme.outline_variant;
    let rgba = base.to_srgba_unmultiplied();
    Color32::from_rgba_unmultiplied(
        rgba[0],
        rgba[1],
        rgba[2],
        (alpha::HAIRLINE * 255.0).round() as u8,
    )
}

/// 分隔线粗细 0.5dp(:94)。
pub const SHARE_DIVIDER_THICKNESS_DP: f32 = 0.5;
/// 编辑按钮最小高度 Theme.kt:420 Buttons.regularHeight。
pub const EDIT_BUTTON_MIN_HEIGHT_DP: f32 = 48.0;
/// 置顶行最小高度(:211)。
pub const DEFAULT_TOP_ROW_MIN_HEIGHT_DP: f32 = 48.0;
/// DetailRow key 列宽(:298)。
pub const DETAIL_KEY_WIDTH_DP: f32 = 54.0;
/// ExportItem classic 图标盒边长(ExportScreen.kt:610)。
pub const SHARE_ICON_BOX_DP: f32 = 44.0;
/// classic Icon 缺省尺寸 24dp(ExportScreen.kt:617-621 无 size 修饰);
/// glasmio 分支 23dp(ExportScreen.kt:595)。
pub const SHARE_ICON_DP: f32 = 24.0;
pub const SHARE_ICON_GLASMIO_DP: f32 = 23.0;

/// 五入口图标真源(ShareScheduleSheet.kt:70/98/123/147/169, 全 Outlined)。
pub fn share_entry_icon(format: ShareFormat) -> &'static crate::render::icons::Icon {
    use crate::render::icons as ic;
    match format {
        ShareFormat::WebLink => &ic::LINK_OUTLINED,
        ShareFormat::Native => &ic::STAR_OUTLINED,
        ShareFormat::ShareText => &ic::SHARE_OUTLINED,
        ShareFormat::WakeUpJson => &ic::CODE_OUTLINED,
        ShareFormat::Ics => &ic::CALENDAR_MONTH_OUTLINED,
    }
}

fn styled_label(ui: &mut egui::Ui, text: &str, token: TypeToken, color: Color32) -> egui::Response {
    let mut format = text_format(token);
    format.color = color;
    let job = egui::text::LayoutJob::single_section(text.to_string(), format);
    ui.add(egui::Label::new(job))
}

/// styled_label 的 Bold 版(main.rs 同型先例), 分享面板标题用。
fn styled_bold_label(
    ui: &mut egui::Ui,
    text: &str,
    token: TypeToken,
    color: Color32,
) -> egui::Response {
    let mut format = text_format(token);
    format.font_id.family = crate::theme::fonts::bold_family();
    format.color = color;
    let job = egui::text::LayoutJob::single_section(text.to_string(), format);
    ui.add(egui::Label::new(job))
}

fn truncate_label(
    ui: &mut egui::Ui,
    text: &str,
    token: TypeToken,
    color: Color32,
) -> egui::Response {
    let mut format = text_format(token);
    format.color = color;
    let job = egui::text::LayoutJob::single_section(text.to_string(), format);
    ui.add(egui::Label::new(job).truncate())
}

/// 详情弹层帧动作。收弹/路由归宿主(TodayScreen.kt:215-218 决策已锁)。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DetailSheetAction {
    Edit,
    DefaultTop(DefaultTopChange),
}

/// TimeChip(:281-291): medium 圆角 secondaryContainer 底, labelMedium 文本, pad 12/6。
fn paint_time_chip(ui: &mut egui::Ui, scheme: &WakeUpColorScheme, text: &str) {
    egui::Frame::new()
        .fill(scheme.secondary_container)
        .corner_radius(time_chip_corner())
        .inner_margin(egui::Margin::symmetric(12, 6))
        .show(ui, |ui| {
            styled_label(
                ui,
                text,
                TypeToken::LabelMedium,
                scheme.on_secondary_container,
            );
        });
}

/// DetailRow(:292-308): key 54dp onSurfaceVariant + 12dp 间距 + value onSurface。
fn paint_detail_row(ui: &mut egui::Ui, scheme: &WakeUpColorScheme, key: &str, value: &str) {
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        ui.allocate_ui_with_layout(
            egui::vec2(DETAIL_KEY_WIDTH_DP, 0.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.set_width(DETAIL_KEY_WIDTH_DP);
                styled_label(ui, key, TypeToken::BodyMedium, scheme.on_surface_variant);
            },
        );
        styled_label(ui, value, TypeToken::BodyMedium, scheme.on_surface);
    });
}

/// M3 RadioButton 折算: 外环 20dp 直径 2dp 描边, 选中内点 10dp 直径。
/// egui 0.38 RadioButton 无按角色着色入口, 用 painter 直译 Compose 配色
/// (selectedColor=primary / unselectedColor=onSurfaceVariant)。
fn paint_radio(ui: &mut egui::Ui, selected: bool, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(20.0, 20.0), egui::Sense::hover());
    let center = rect.center();
    ui.painter()
        .circle_stroke(center, 9.0, egui::Stroke::new(2.0, color));
    if selected {
        ui.painter().circle_filled(center, 5.0, color);
    }
}

/// 置顶选择区(:166-248 视觉): 标题 titleSmall SemiBold, 行 min48 pad8 间距8,
/// RadioButton primary/onSurfaceVariant, label bodyMedium 单行省略。
/// 点击决策走 detail::select_default_top 单点。
fn paint_default_top(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    section: &crate::screens::today::detail::DefaultTopSection,
) -> Option<DefaultTopChange> {
    let saved_rep_id = section.rows.iter().find(|r| r.selected).map(|r| r.rep_id);
    let mut change = None;
    ui.vertical(|ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.add_space(4.0);
        let mut title_format = text_format(TypeToken::TitleSmall);
        title_format.color = scheme.on_surface;
        // SemiBold: egui 字族只有 Regular/Medium 两档, Medium 近似(记档金像批标定)。
        let job = egui::text::LayoutJob::single_section(
            "默认置顶课程".to_string(), // strings.xml conflict_default_top_title
            title_format,
        );
        ui.add(egui::Label::new(job));
        ui.add_space(4.0);
        for row in &section.rows {
            let row_response = ui
                .horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let min_h = DEFAULT_TOP_ROW_MIN_HEIGHT_DP;
                    ui.set_min_height(min_h);
                    // :209-226 行只有 padding(vertical = 8.dp), 无水平内边距;
                    // 单选环与文字间距由 spacedBy(8.dp) 提供(item_spacing.x)。
                    let radio_color = if row.selected {
                        scheme.primary
                    } else {
                        scheme.on_surface_variant
                    };
                    paint_radio(ui, row.selected, radio_color);
                    truncate_label(ui, &row.label, TypeToken::BodyMedium, scheme.on_surface);
                })
                .response;
            let interact = ui.interact(
                row_response.rect,
                ui.scope_id().with(("default_top", row.rep_id)),
                egui::Sense::click(),
            );
            if interact.clicked() {
                change = Some(select_default_top(
                    &section.cluster_key,
                    row.rep_id,
                    saved_rep_id,
                ));
            }
        }
    });
    change
}

/// 课程详情弹层内容绘制(消费 CourseDetailSheet 已锁输出)。
/// sheet 外框/收弹手势归宿主壳; 本函数画 header 到编辑按钮的完整列。
pub fn show_course_detail_sheet(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: UiStyle,
    glass_host_present: bool,
    sheet: &CourseDetailSheet,
) -> Option<DetailSheetAction> {
    if !sheet.visible {
        return None;
    }
    let mut action = None;
    // SheetHeader(:252-274): bg 决议 + pad 16/16/12/16, titleLarge maxLines3。
    egui::Frame::new()
        .fill(header_background(scheme, style, glass_host_present))
        .inner_margin(egui::Margin {
            left: 16,
            right: 16,
            top: 16,
            bottom: 12,
        })
        .show(ui, |ui| {
            // SheetHeader.kt fillMaxWidth(安卓同款), 标题底色需铺满整宽,
            // 而非被内容自然宽度收窄。
            ui.set_min_width(ui.available_width());
            // titleLarge maxLines = 3 + Ellipsis(:266-269): 超出第 3 行以 … 收尾。
            let mut format = text_format(TypeToken::TitleLarge);
            format.color = scheme.on_surface;
            let mut job = egui::text::LayoutJob::single_section(sheet.title.clone(), format);
            job.wrap.max_rows = 3;
            ui.add(egui::Label::new(job));
        });
    // Body(:113-117): horizontal 20 / vertical 12, spacedBy 12。
    egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(20, 12))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 12.0;
            if let Some(chip) = &sheet.time_chip {
                paint_time_chip(ui, scheme, chip);
            }
            for row in &sheet.rows {
                paint_detail_row(ui, scheme, &row.key, &row.value);
            }
            if let Some(section) = &sheet.default_top {
                if let Some(change) = paint_default_top(ui, scheme, section) {
                    action = Some(DetailSheetAction::DefaultTop(change));
                }
            }
            if sheet.edit_action.is_some() {
                let rounding = if style == UiStyle::LiquidGlass && glass_host_present {
                    0.0
                } else {
                    corner_radius(ShapeToken::Large)
                };
                let button = egui::Button::new({
                    let mut format = text_format(TypeToken::LabelLarge);
                    format.color = scheme.on_primary;
                    egui::text::LayoutJob::single_section(
                        crate::render::strings::resolve_string("course_detail_edit_course"),
                        format,
                    )
                })
                .fill(scheme.primary)
                .corner_radius(rounding)
                .min_size(egui::vec2(ui.available_width(), EDIT_BUTTON_MIN_HEIGHT_DP));
                if ui.add(button).clicked() {
                    action = Some(DetailSheetAction::Edit);
                }
            }
        });
    ui.add_space(24.0); // :105 Column bottom pad 24
    action
}

/// 分享弹层内容绘制: 标题 + 五入口(share_entries 顺序单点) + 4 条发丝分隔线。
/// 选中即回传格式, 弹窗保持展开(share::sheet_dismiss_on_select=false 已锁);
/// 载荷生成/系统分享通道归宿主(share::share_payload)。
pub fn show_share_sheet(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: UiStyle,
    glass_host_present: bool,
) -> Option<ShareFormat> {
    let settings_style = SettingsStyle::resolve(style == UiStyle::LiquidGlass, glass_host_present);
    let mut picked = None;
    ui.spacing_mut().item_spacing.y = 0.0;
    // 标题(:63-68): titleMedium SemiBold, pad 16/12。
    egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(16, 12))
        .show(ui, |ui| {
            styled_bold_label(
                ui,
                &resolve_string("share_sheet_title"),
                TypeToken::TitleMedium,
                scheme.on_surface,
            );
        });
    let entries = share_entries();
    for (index, entry) in entries.iter().enumerate() {
        if index > 0 {
            // HorizontalDivider(:92-95): 水平 pad 16, 0.5dp hairline。
            ui.add_space(0.0);
            let (rect, _) = ui.allocate_exact_size(
                egui::vec2(ui.available_width(), SHARE_DIVIDER_THICKNESS_DP),
                egui::Sense::hover(),
            );
            let line = rect.shrink2(egui::vec2(16.0, 0.0));
            ui.painter()
                .rect_filled(line, 0.0, share_divider_color(scheme));
        }
        let title = resolve_string(entry.title_key);
        let subtitle = resolve_string(entry.subtitle_key);
        let clicked = if settings_style.is_glasmio() {
            paint_share_entry_glasmio(
                ui,
                scheme,
                share_entry_icon(entry.format),
                index,
                &title,
                &subtitle,
            )
        } else {
            paint_share_entry_classic(
                ui,
                scheme,
                style,
                share_entry_icon(entry.format),
                index,
                &title,
                &subtitle,
            )
        };
        if clicked {
            picked = Some(entry.format);
        }
    }
    ui.add_space(24.0); // :62 Column bottom pad 24
    picked
}

/// ExportItem classic(ExportScreen.kt:603-629): pad 16/14, 44dp 图标盒
/// primaryContainer 内 24dp 图标 tint onPrimaryContainer(资源批已接真源),
/// controlGap 12, title titleSmall / subtitle bodySmall, 行距 descriptionGap 4。
/// `pub(crate)`: 作息表分享面板(`render::period_edit::draw_period_share_sheet`)
/// 复用同一份绘制, 图标由调用方传入(不再从 `ShareFormat` 派生)。
pub(crate) fn paint_share_entry_classic(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: UiStyle,
    icon: &'static crate::render::icons::Icon,
    index: usize,
    title: &str,
    subtitle: &str,
) -> bool {
    let full = ui.max_rect();
    let inner = ui
        .horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 12.0;
            egui::Frame::new()
                .inner_margin(egui::Margin::symmetric(16, 14))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    let icon_corner = match style {
                        // FlClashGlassShape(12f) 与 medium 同 12dp 档位(连续曲率归玻璃批)。
                        UiStyle::LiquidGlass => 12.0,
                        UiStyle::Classic => corner_radius(ShapeToken::Medium),
                    };
                    let (box_rect, _) = ui.allocate_exact_size(
                        egui::vec2(SHARE_ICON_BOX_DP, SHARE_ICON_BOX_DP),
                        egui::Sense::hover(),
                    );
                    ui.painter()
                        .rect_filled(box_rect, icon_corner, scheme.primary_container);
                    // Icon 24dp 缺省尺寸 tint onPrimaryContainer(:617-621)。
                    let icon_rect = egui::Rect::from_center_size(
                        box_rect.center(),
                        egui::vec2(SHARE_ICON_DP, SHARE_ICON_DP),
                    );
                    crate::render::icons::paint_icon(
                        ui.painter(),
                        icon,
                        icon_rect,
                        scheme.on_primary_container,
                    );
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 4.0;
                        styled_label(ui, title, TypeToken::TitleSmall, scheme.on_surface);
                        styled_label(
                            ui,
                            subtitle,
                            TypeToken::BodySmall,
                            scheme.on_surface_variant,
                        );
                    });
                });
        })
        .response;
    // 可点区域铺满整行(面板内容左边缘到右边缘, 高含上下内边距),
    // 不再只覆盖图标+文字的内容宽度。
    let row_rect = egui::Rect::from_min_max(
        egui::pos2(full.min.x, inner.rect.min.y),
        egui::pos2(full.max.x, inner.rect.max.y),
    );
    ui.interact(
        row_rect,
        egui::Id::unique(("share_entry_classic", index)),
        egui::Sense::click(),
    )
    .clicked()
}

/// ExportItem glasmio 分支(ExportScreen.kt:591-601): 委托 SettingsPreferenceEntry,
/// 行高/垂直内边距走 settings layout 单点(68/12), leading 23dp Icon
/// (ExportScreen.kt:595); glasmio accent 未移植, primary 兜底(与
/// render/settings.rs:139 同记档口径)。leading 盒水平 pad 4 + Spacer 12
/// (SettingsLayout.kt:484-487)。
/// `pub(crate)`: 同 classic, 供作息表分享面板复用, 图标由调用方传入。
pub(crate) fn paint_share_entry_glasmio(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    icon: &'static crate::render::icons::Icon,
    index: usize,
    title: &str,
    subtitle: &str,
) -> bool {
    let min_h = preference_row_height(true, false, true);
    let pad = preference_row_vertical_padding(true, false);
    let full = ui.max_rect();
    let response = ui
        .horizontal(|ui| {
            ui.set_min_height(min_h);
            ui.add_space(pad);
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.add_space(4.0);
            let (icon_rect, _) = ui.allocate_exact_size(
                egui::vec2(SHARE_ICON_GLASMIO_DP, SHARE_ICON_GLASMIO_DP),
                egui::Sense::hover(),
            );
            crate::render::icons::paint_icon(
                ui.painter(),
                icon,
                icon_rect,
                scheme.primary, // glasmio accent 未移植, primary 兜底记档
            );
            ui.add_space(4.0 + 12.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                // headingStyle glasmio = labelLarge Medium(:75-107 SettingsLayout)。
                styled_label(ui, title, TypeToken::LabelLarge, scheme.on_surface);
                styled_label(
                    ui,
                    subtitle,
                    TypeToken::BodySmall,
                    scheme.on_surface_variant,
                );
            });
            ui.add_space(pad);
        })
        .response;
    // 同 classic: 可点区域铺满整行左右边缘。
    let row_rect = egui::Rect::from_min_max(
        egui::pos2(full.min.x, response.rect.min.y),
        egui::pos2(full.max.x, response.rect.max.y),
    );
    ui.interact(
        row_rect,
        egui::Id::unique(("share_entry_glasmio", index)),
        egui::Sense::click(),
    )
    .clicked()
}
