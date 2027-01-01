//! 教务选校页渲染，对照 SchoolSelectScreen.kt（baseline b356e2349）。
//! 同城推荐使用桌面城市选择，目录及来源等待状态由页面状态控制。
//!
//! school-select-look 批: 补齐搜索框/计数行/分组标题/字母索引栏的像素面
//! (:230-300 索引栏显示条件与换算、:350-400 搜索框与计数行、:430-540 列表
//! 与索引栏横排、:1010-1090 SectionHeader/AlphabetIndexBar)。
//!
//! school-select-look-row 批: 补学校行外观与最近学校卡(:556-586
//! RecentSchoolsCard、:1095-1172 SchoolRow、:1188-1222 SchoolStatusBadge、
//! :507-525 分组/索引栏列表外壳)、修点击拦截(对位 `isClickable` 语义)。
//! 自定义教务网址入口已在之后的网址直连批补齐(见 show_classic_url_direct_row)。
//! 推荐卡位于最近学校与自定义网址之间，搜索时收起。

use egui::{Color32, FontId, Margin, Rect, Sense, Vec2};

use sleepy_jw::catalog::{
    School, STATUS_GRAD_PENDING, STATUS_GRAD_SUPPORTED, STATUS_LEGACY, STATUS_PENDING,
};

use crate::jw_login::domain_match::{looks_like_url, normalize_url, selections_for_url};
use crate::jw_login::protocol_detect::detect_protocol_from_url;
use crate::render::filled_text_field::{filled_text_field, FilledTextFieldOptions};
use crate::render::icons::{paint_icon, LINK_OUTLINED, SCHOOL_OUTLINED, SCHOOL_ROUNDED};
use crate::render::settings::show_settings_list_row;
use crate::render::strings::resolve_string;
use crate::render::theme::with_alpha;
use crate::screens::import::school_select::{
    current_letter_for_offset, filtered_schools, letter_index_from_ratio, recent_schools,
    recommended_schools, sections_for, SchoolSelectAction, SchoolSelectStage, SchoolSelectState,
};
use crate::screens::mine::settings::layout::{group_corner_dp, SettingsStyle};
use crate::theme::fonts::{bold_family, medium_family};
use crate::theme::mode::alpha;
use crate::theme::palette::WakeUpColorScheme;
use crate::theme::shape::{corner_radius, ShapeToken};
use crate::theme::type_scale::{font_size, text_format, TypeToken};
use sleepy_glass::pipeline::decide::PipelineTier;

/// 真实路由提供当前主题和管线能力；纯绘制调用保留无 GPU 的回退。
#[derive(Debug, Clone, Copy)]
pub struct SchoolSelectGlass {
    pub theme: crate::theme::mode::ThemeResolution,
    pub tier: Option<PipelineTier>,
}

/// 右侧字母索引栏总宽(dp), 含栏自身右内边距 4——对位安卓
/// `AlphabetIndexBar` 的 `Modifier.width(32.dp)`。
const INDEX_BAR_WIDTH: f32 = 32.0;

/// 桌面目录在应用启动时同步解析；只报告不可用，不承诺重开页面会重新加载。
pub fn catalog_load_error_text() -> &'static str {
    match crate::render::strings::ui_locale_tag(&crate::render::strings::current_ui_locale()) {
        "en" => "Unable to load the school directory.",
        "es" => "No se pudo cargar el directorio de centros.",
        "ja" => "学校一覧を読み込めません。",
        "zh-TW" => "學校目錄載入失敗。",
        _ => "学校目录加载失败。",
    }
}

/// 协议·裸网址一行(安卓 SchoolRow 第二行 :1160-1167 去掉状态文案后的部分,
/// 及 `schoolSubtitle` 的 endpoint 段), 网址空则 None。桌面没有
/// `JwProtocol.displayName` 的直接对位, 复用 sleepy-jw 已移植的
/// `protocol_display_name`。
fn school_endpoint_line(school: &School) -> Option<String> {
    if school.url.trim().is_empty() {
        return None;
    }
    let bare = school
        .url
        .replacen("https://", "", 1)
        .replacen("http://", "", 1);
    Some(format!(
        "{} · {}",
        sleepy_jw::draft::protocol_display_name(school.ty.as_deref()),
        bare.trim_end_matches('/')
    ))
}

/// `SchoolStatusBadge` 直译(:1188-1222): `supported` 直接 `return`(:1196),
/// 判定按 status 字面值分支(`_ => return` 的隐含分支覆盖 `unverified`/
/// `grad_unverified`, unverified 在列表中不显示, 与
/// `is_unverified()` 等价但避免误把 `grad_supported` 一并挡掉——
/// `is_supported()` 把 `grad_supported` 算作"受支持", 口径与这里的徽章
/// 分支不同, 不能共用)。返回文案与色对(bg, fg), 色对取自
/// `WakeUpColorScheme`, 与安卓 `colorScheme.xxxContainer`/`onXxxContainer`
/// 一一对应。
fn school_status_badge(
    scheme: &WakeUpColorScheme,
    school: &School,
) -> Option<(String, Color32, Color32)> {
    match school.status.as_str() {
        STATUS_PENDING => Some((
            resolve_string("jw_pending_pending"),
            scheme.tertiary_container,
            scheme.on_tertiary_container,
        )),
        STATUS_GRAD_PENDING => Some((
            format!(
                "{} · {}",
                resolve_string("jw_pending_pending"),
                resolve_string("jw_pending_grad")
            ),
            scheme.tertiary_container,
            scheme.on_tertiary_container,
        )),
        STATUS_GRAD_SUPPORTED => Some((
            resolve_string("jw_pending_grad"),
            scheme.secondary_container,
            scheme.on_secondary_container,
        )),
        STATUS_LEGACY => Some((
            resolve_string("jw_pending_legacy"),
            scheme.surface_variant,
            scheme.on_surface_variant,
        )),
        _ => None,
    }
}

/// `schoolSubtitle` 直译 (SchoolSelectScreen.kt): 协议·网址 + 状态文案,
/// `" · "` 连接, 两段都空则 None。玻璃行(`show_glasmio_school_row`)的
/// 第二行消费面——经典行(`show_classic_school_row`)状态已单独画成徽章,
/// 第二行只消费 `school_endpoint_line`, 不走这个函数。
fn school_subtitle(scheme: &WakeUpColorScheme, school: &School) -> Option<String> {
    let endpoint = school_endpoint_line(school);
    let status = school_status_badge(scheme, school).map(|(label, _, _)| label);
    let parts: Vec<String> = [endpoint, status].into_iter().flatten().collect();
    if parts.is_empty() {
        None
    } else {
        Some(parts.join(" · "))
    }
}

/// 状态徽章小块(安卓 :1218-1222 `Box.clip(shapes.small).background(bg)
/// .padding(horizontal = 6, vertical = 2)` + `labelSmall` 文字): 圆角
/// `ShapeToken::Small`, 内边距左右 6 上下 2。返回占用宽度(含内边距), 供
/// 调用方给紧随其后的校名文字让出等宽的换行空间。
fn show_status_badge_chip(ui: &mut egui::Ui, label: &str, bg: Color32, fg: Color32) -> f32 {
    const PAD_H: f32 = 6.0;
    const PAD_V: f32 = 2.0;
    let font_id = text_format(TypeToken::LabelSmall).font_id;
    let galley = ui.painter().layout_no_wrap(label.to_string(), font_id, fg);
    let size = galley.size() + Vec2::new(PAD_H * 2.0, PAD_V * 2.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.painter()
        .rect_filled(rect, corner_radius(ShapeToken::Small), bg);
    ui.painter()
        .galley(rect.min + Vec2::new(PAD_H, PAD_V), galley, fg);
    size.x
}

/// `SchoolRow` 经典分支直译(:1113-1172)。整行可点, 点击始终返回 true,
/// 可否导入交给路由层 `decide_school_select_outcome` 把关。内边距上下
/// 14 左右 4 垂直居中; 行首 36 见方圆角 primary_container 底与居中图标,
/// 间距 12; 右侧第一行状态徽章加校名, 第二行网址(均单行截断)。行下是否
/// 画发丝线由 `draw_divider` 决定(对位 :507-508/:518-519/:585-586 的
/// `HorizontalDivider` 为调用方在列表里追加的写法, 网址候选列表没有这一
/// 笔, school-select-look-url 批补这个开关; 其余调用处传 true 保持原样)。
fn show_classic_school_row(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    school: &School,
    draw_divider: bool,
) -> bool {
    const ROW_PAD_V: f32 = 14.0;
    const ROW_PAD_H: f32 = 4.0;
    const ICON_BOX: f32 = 36.0;
    const ICON_SIZE: f32 = 20.0;
    const ICON_GAP: f32 = 12.0;
    const BADGE_GAP: f32 = 6.0;

    let total_width = ui.available_width();
    let text_width = (total_width - ROW_PAD_H * 2.0 - ICON_BOX - ICON_GAP).max(0.0);

    // 先量出徽章(只量不画, 拿宽高)与校名/网址行的 galley, 定下整行高度,
    // 再 `ui.set_min_height` 进横排——对位 `render/settings.rs`
    // `show_settings_list_row` 同款手法的注释: egui 横排按放入那一刻的
    // 行高居中, 不像 Compose Row 是子项量完后整行统一纵向居中, 必须先量
    // 后放, 否则图标盒会按放入时(可能更矮的)行高错误居中。
    let badge = school_status_badge(scheme, school);
    let badge_size = badge.as_ref().map(|(label, _, _)| {
        let font_id = text_format(TypeToken::LabelSmall).font_id;
        let galley = ui
            .painter()
            .layout_no_wrap(label.clone(), font_id, Color32::WHITE);
        galley.size() + Vec2::new(12.0, 4.0) // 对位 show_status_badge_chip 的左右 6/上下 2 内边距
    });
    let name_width = (text_width - badge_size.map_or(0.0, |size| size.x + BADGE_GAP)).max(1.0);
    let name_color = if school.can_import() {
        scheme.on_surface
    } else {
        scheme.on_surface_variant
    };
    let name_galley = {
        let mut format = text_format(TypeToken::BodyLarge);
        format.font_id.family = medium_family();
        format.color = name_color;
        let mut job = egui::text::LayoutJob::single_section(school.name.clone(), format);
        job.wrap = egui::text::TextWrapping::from_wrap_mode_and_width(
            egui::TextWrapMode::Wrap,
            name_width,
        );
        ui.painter().layout_job(job)
    };
    let endpoint_galley = school_endpoint_line(school).map(|line| {
        let mut format = text_format(TypeToken::BodySmall);
        format.color = scheme.on_surface_variant;
        let mut job = egui::text::LayoutJob::single_section(line, format);
        job.wrap = egui::text::TextWrapping::from_wrap_mode_and_width(
            egui::TextWrapMode::Truncate,
            text_width.max(1.0),
        );
        ui.painter().layout_job(job)
    });
    let first_line_height = name_galley
        .size()
        .y
        .max(badge_size.map_or(0.0, |size| size.y));
    let text_height = first_line_height
        + endpoint_galley
            .as_ref()
            .map_or(0.0, |galley| galley.size().y);
    let row_height = text_height.max(ICON_BOX);

    // 整行连同行下发丝线包进同一个零纵向间距的 scope: egui 默认
    // `item_spacing.y` 会插在 Frame 与紧随其后的发丝线矩形之间, 这里不能
    // 借用外层列表的间距(由调用方按分组/列表项口径单独设), 必须自己清零。
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let row_response = egui::Frame::new()
            .inner_margin(Margin::symmetric(ROW_PAD_H as i8, ROW_PAD_V as i8))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.set_min_height(row_height);
                    ui.spacing_mut().item_spacing.x = 0.0;
                    let (box_rect, _) =
                        ui.allocate_exact_size(Vec2::splat(ICON_BOX), Sense::hover());
                    ui.painter().rect_filled(
                        box_rect,
                        corner_radius(ShapeToken::Small),
                        scheme.primary_container,
                    );
                    paint_icon(
                        ui.painter(),
                        &SCHOOL_OUTLINED,
                        Rect::from_center_size(box_rect.center(), Vec2::splat(ICON_SIZE)),
                        scheme.on_primary_container,
                    );
                    ui.add_space(ICON_GAP);
                    ui.allocate_ui_with_layout(
                        Vec2::new(text_width, text_height),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.set_width(text_width);
                            ui.spacing_mut().item_spacing.y = 0.0;
                            ui.horizontal(|ui| {
                                ui.set_min_height(first_line_height);
                                ui.spacing_mut().item_spacing.x = 0.0;
                                if let Some((label, bg, fg)) = &badge {
                                    show_status_badge_chip(ui, label, *bg, *fg);
                                    ui.add_space(BADGE_GAP);
                                }
                                ui.add(egui::Label::new(name_galley.clone()));
                            });
                            if let Some(galley) = endpoint_galley {
                                ui.add(egui::Label::new(galley));
                            }
                        },
                    );
                });
            })
            .response;

        let interact = ui.interact(
            row_response.rect,
            ui.scope_id()
                .with(("classic_school_row", school.stable_key())),
            Sense::click(),
        );

        if draw_divider {
            let (divider_rect, _) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
            ui.painter().rect_filled(
                divider_rect,
                0.0,
                with_alpha(scheme.outline_variant, alpha::HAIRLINE),
            );
        }

        interact.clicked()
    })
    .inner
}

/// `SchoolRow` 玻璃分支直译(:1098-1113), 与 `RecentSchoolsCard` 玻璃分支里
/// 内联写的那一份(:579-584)同形状——两处都是 `SettingsListRow` + 24dp
/// `SCHOOL_ROUNDED` primary 前导图标, 只是 enabled 取值不同(调用方
/// `show_school_row` 已把差异揉进 `enabled` 参数, 这里只负责画)。
fn show_glasmio_school_row(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    school: &School,
    show_top_separator: bool,
    enabled: bool,
) -> bool {
    let subtitle = school_subtitle(scheme, school);
    show_settings_list_row(
        ui,
        scheme,
        style,
        &school.name,
        subtitle.as_deref(),
        None,
        enabled,
        false,
        show_top_separator,
        Some(&SCHOOL_ROUNDED),
        Some(24.0),
    )
}

/// 学校行按经典/玻璃分派(消费面): `force_enabled` 为 true 时(最近学校卡,
/// 对位安卓 `RecentSchoolsCard` 两分支都没有把 `enabled`/`isClickable`
/// 传给行组件, 默认可点)点击永远产生选中动作; 为 false 时(普通分组列表)
/// 经典仍然永远可点(:1098 `isClickable` 只控制玻璃分支的 `enabled`, 经典
/// `Row` 本身没有 enabled 语义, 不可导入只是弹窗提示), 玻璃按
/// `can_import()` 把关(:1098 `enabled = isClickable`)。
/// `draw_divider` 只影响经典分支(对位网址候选列表直接复用 `SchoolRow`,
/// 不像普通分组列表那样由调用方在后面追加 `HorizontalDivider`); 玻璃
/// 分支的 `SettingsListRow` 本身就不画行下分隔线, 这个开关对它不起作用。
fn show_school_row(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    school: &School,
    show_top_separator: bool,
    force_enabled: bool,
    draw_divider: bool,
) -> bool {
    if style.is_glasmio() {
        show_glasmio_school_row(
            ui,
            scheme,
            style,
            school,
            show_top_separator,
            force_enabled || school.can_import(),
        )
    } else {
        show_classic_school_row(ui, scheme, school, draw_divider)
    }
}

/// 复用已移植的连续超椭圆轮廓，不把玻璃分组退化成圆弧圆角矩形。
fn school_group_shape(rect: Rect, corners: [f32; 4], fill: Color32) -> egui::Shape {
    use sleepy_glass::shape::{build_path, tessellate_path, Radii, Rect2, Size2};
    let radii = corners.map(|radius| Size2::new(radius, radius));
    let operations = build_path(
        Rect2::new(rect.left(), rect.top(), rect.right(), rect.bottom()),
        Radii {
            top_left: radii[0],
            top_right: radii[1],
            bottom_right: radii[2],
            bottom_left: radii[3],
        },
    );
    let points = tessellate_path(&operations, 0.1)
        .into_iter()
        .map(|point| egui::pos2(point.x, point.y))
        .collect();
    egui::Shape::convex_polygon(points, fill, egui::Stroke::NONE)
}

fn show_grouped_school_row(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    school: &School,
    first: bool,
    last: bool,
) -> bool {
    let background = ui.painter().add(egui::Shape::Noop);
    let row = ui.scope(|ui| {
        show_glasmio_school_row(ui, scheme, style, school, !first, school.can_import())
    });
    let radius = group_corner_dp(style);
    let top = if first { radius } else { 0.0 };
    let bottom = if last { radius } else { 0.0 };
    ui.painter().set(
        background,
        school_group_shape(
            row.response.rect,
            [top, top, bottom, bottom],
            scheme.surface_container,
        ),
    );
    row.inner
}

/// `RecentSchoolsCard` 经典分支直译(:556-586): 外边距上下 8(本函数两头各
/// `ui.add_space(8.0)` 对位), `groupShape`(经典即 `ShapeToken::Large`)
/// 圆角、`surfaceContainer` 底, 内边距 12; 标题 `recent_import_schools`
/// titleMedium primary; 说明 `recent_import_schools_hint` bodySmall
/// on_surface_variant; 间距 4; 逐所学校复用 `show_classic_school_row`(与
/// 下方分组列表同一经典行组件, 行后发丝线, 含卡内最后一行)。
fn show_classic_recent_card(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    recent: &[School],
) -> Option<SchoolSelectAction> {
    let mut action = None;
    ui.add_space(8.0);
    egui::Frame::new()
        .fill(scheme.surface_container)
        .corner_radius(group_corner_dp(style))
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            // 标题与说明之间、说明到首行学校(经 add_space(4.0))之间、及
            // 逐所学校之间, 安卓 Column 都没有额外纵向间距, 这里清零。
            ui.spacing_mut().item_spacing.y = 0.0;
            let mut title_format = text_format(TypeToken::TitleMedium);
            title_format.color = scheme.primary;
            ui.add(egui::Label::new(egui::text::LayoutJob::single_section(
                resolve_string("recent_import_schools"),
                title_format,
            )));
            let mut hint_format = text_format(TypeToken::BodySmall);
            hint_format.color = scheme.on_surface_variant;
            ui.add(egui::Label::new(egui::text::LayoutJob::single_section(
                resolve_string("recent_import_schools_hint"),
                hint_format,
            )));
            ui.add_space(4.0);
            for school in recent {
                if show_classic_school_row(ui, scheme, school, true) {
                    action = Some(SchoolSelectAction::SchoolSelected(school.clone()));
                }
            }
        });
    ui.add_space(8.0);
    action
}

/// `RecentSchoolsCard` 玻璃分支直译(:558-575): 外边距上下 8; 标题左右
/// 16 上下 4, 设置页玻璃标题样式(`TypeToken::LabelLarge` 本身已是
/// Medium 字重, 见 `type_scale.rs` 的 `medium` 位、on_surface_variant);
/// 说明左右 16; 间距 8; 再是分组列表容器——容器外观复用 `render/
/// settings.rs` 分组卡同款(`surface_container` 底 + `group_corner_dp`),
/// 容器内逐所学校复用 `show_glasmio_school_row`(行之间才有分隔线,
/// `index > 0` 对位 :507-508 一贯用法), enabled 恒 true(对位安卓两处
/// `RecentSchoolsCard` 都没把 enabled 传给行组件)。
fn show_glasmio_recent_card(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    recent: &[School],
) -> Option<SchoolSelectAction> {
    let mut action = None;
    // 标题 Frame 与说明 Frame 是两次独立 `Frame::show`, 中间的纵向间距
    // 由这个函数自己的 `ui` 控制, 这里清零, 两者之间按安卓 Column 无间距。
    ui.spacing_mut().item_spacing.y = 0.0;
    ui.add_space(8.0);
    egui::Frame::new()
        .inner_margin(Margin {
            left: 16,
            right: 16,
            top: 4,
            bottom: 4,
        })
        .show(ui, |ui| {
            let mut title_format = text_format(TypeToken::LabelLarge);
            title_format.color = scheme.on_surface_variant;
            ui.add(egui::Label::new(egui::text::LayoutJob::single_section(
                resolve_string("recent_import_schools"),
                title_format,
            )));
        });
    egui::Frame::new()
        .inner_margin(Margin {
            left: 16,
            right: 16,
            top: 0,
            bottom: 0,
        })
        .show(ui, |ui| {
            let mut hint_format = text_format(TypeToken::BodySmall);
            hint_format.color = scheme.on_surface_variant;
            ui.add(egui::Label::new(egui::text::LayoutJob::single_section(
                resolve_string("recent_import_schools_hint"),
                hint_format,
            )));
        });
    ui.add_space(8.0);
    egui::Frame::new()
        .fill(scheme.surface_container)
        .corner_radius(group_corner_dp(style))
        .show(ui, |ui| {
            for (index, school) in recent.iter().enumerate() {
                if show_glasmio_school_row(ui, scheme, style, school, index > 0, true) {
                    action = Some(SchoolSelectAction::SchoolSelected(school.clone()));
                }
            }
        });
    ui.add_space(8.0);
    action
}

fn city_picker_text() -> &'static str {
    match crate::render::strings::ui_locale_tag(&crate::render::strings::current_ui_locale()) {
        "en" => "Select city",
        "es" => "Seleccionar ciudad",
        "ja" => "都市を選択",
        "zh-TW" => "選擇城市",
        _ => "选择城市",
    }
}

/// 桌面的显式城市选择对位定位完成后的 Ready(city)，学校仍走同一个选择动作。
fn show_possible_schools_card(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    state: &mut SchoolSelectState,
    schools: &[School],
    glass: Option<&SchoolSelectGlass>,
) -> Option<SchoolSelectAction> {
    let cities = state.cached_cities(schools);
    let mut action = None;
    ui.add_space(8.0);
    // 在卡片及其子项绘制之前冻结底图，避免推荐列表被捕获到自己的磨砂材质中。
    let scene = if style.is_glasmio() && glass.is_some() {
        let background = egui::LayerId::background();
        let mut layers = vec![background];
        ui.ctx().memory(|memory| {
            layers.extend(
                memory
                    .layer_ids()
                    .filter(|layer| *layer != background && layer.order <= ui.layer_id().order),
            );
        });
        crate::glass_host::dock_frame::scene_capture_shapes(ui.ctx(), &layers, egui::Pos2::ZERO)
    } else {
        Vec::new()
    };
    let material = ui.painter().add(egui::Shape::Noop);
    let card = egui::Frame::new()
        .fill(if style.is_glasmio() {
            Color32::TRANSPARENT
        } else {
            scheme.surface_container
        })
        .corner_radius(group_corner_dp(style))
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 4.0;
            let mut title = text_format(if style.is_glasmio() {
                TypeToken::BodyMedium
            } else {
                TypeToken::TitleMedium
            });
            title.color = if style.is_glasmio() {
                scheme.on_surface
            } else {
                scheme.primary
            };
            ui.label(egui::text::LayoutJob::single_section(
                resolve_string("possible_schools"),
                title,
            ));
            let mut selected_city = state.selected_city.clone();
            egui::ComboBox::from_id_salt("school_select_city")
                .selected_text(state.selected_city.as_deref().unwrap_or(city_picker_text()))
                .width(ui.available_width().min(280.0))
                .height(240.0)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut selected_city, None, city_picker_text());
                    for city in cities.iter() {
                        ui.selectable_value(&mut selected_city, Some(city.clone()), city.as_str());
                    }
                });
            state.select_city(selected_city);
            let recommended = recommended_schools(state.selected_city.as_deref(), schools);
            if let Some(city) = state.selected_city.as_deref() {
                let key = if recommended.len() == 1 {
                    "school_location_city_one"
                } else {
                    "school_location_city"
                };
                let summary = crate::render::strings::format_string(
                    key,
                    &[city, &recommended.len().to_string()],
                );
                ui.label(egui::RichText::new(summary).color(scheme.on_surface_variant));
                action = show_possible_schools_content(ui, scheme, style, state, &recommended);
            }
        });
    if style.is_glasmio() {
        let rect = card.response.rect;
        let corners = [group_corner_dp(style); 4];
        ui.painter().set(
            material,
            school_group_shape(rect, corners, scheme.surface_container_high),
        );
        if let Some(glass) = glass {
            use crate::glass_host::component::Backdrop;
            use crate::glass_host::seat_frame::SeatFrameExecutor;
            use sleepy_glass::control::{Component, GlassControl};
            let mut scene = scene;
            for shape in &mut scene {
                shape.shape.translate(-rect.min.to_vec2());
                shape.clip_rect = shape.clip_rect.translate(-rect.min.to_vec2());
            }
            if let Some(executor) = SeatFrameExecutor::for_component(
                ui.ctx().clone(),
                rect,
                &glass.theme,
                glass.tier,
                Backdrop::Host,
                Component::Control(GlassControl::default()),
                corners,
                false,
                scene,
            ) {
                ui.painter().set(material, executor.into_shape());
            }
        }
    }
    ui.add_space(8.0);
    action
}

fn show_possible_schools_content(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    state: &mut SchoolSelectState,
    recommended: &[School],
) -> Option<SchoolSelectAction> {
    if recommended.is_empty() {
        ui.label(
            egui::RichText::new(resolve_string("school_location_no_matches"))
                .color(scheme.on_surface_variant),
        );
        return None;
    }
    let mut action = None;
    ui.label(
        egui::RichText::new(resolve_string("school_location_city_hint"))
            .color(scheme.on_surface_variant),
    );
    let mut scroll = egui::ScrollArea::vertical()
        .id_salt(("school_possible_list", &state.selected_city))
        .max_height(if style.is_glasmio() {
            68.0 * 5.0
        } else {
            360.0
        })
        .auto_shrink([false, true]);
    if !state.recommendations_expanded {
        scroll = scroll.vertical_scroll_offset(0.0);
    }
    scroll.show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let limit = if state.recommendations_expanded {
            recommended.len()
        } else {
            5
        };
        for school in recommended.iter().take(limit) {
            let clicked = ui
                .push_id(("possible_school", school.stable_key()), |ui| {
                    show_school_row(ui, scheme, style, school, true, true, true)
                })
                .inner;
            if clicked {
                action = Some(SchoolSelectAction::SchoolSelected(school.clone()));
            }
        }
    });
    if recommended.len() > 5 {
        let key = if state.recommendations_expanded {
            "school_location_collapse"
        } else {
            "school_location_show_all"
        };
        if ui.button(resolve_string(key)).clicked() {
            state.recommendations_expanded = !state.recommendations_expanded;
            ui.ctx().request_repaint();
        }
    }
    action
}

/// `CustomUrlEntryRow` 直译(:908 起) + 列表位置(:477-491): 最近学校卡后、
/// 首个字母分组前恒显示(有无搜索词都显示, 整个列表的空态在调用方更早
/// 短路返回, 不会走到这里, 空态逻辑本批不改)。按经典/玻璃分派, 点击只
/// 把焦点交给搜索框, 不产生 `SchoolSelectAction`(对位安卓
/// `onClick = { focusRequester.requestFocus() }`, 不跳转)。
fn show_custom_url_entry_row(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
) -> bool {
    if style.is_glasmio() {
        // 玻璃外观(:908 起玻璃分支): 单行分组列表容器, 行首 24dp
        // `LINK_OUTLINED` primary, 标题/副标题走 `show_settings_list_row`
        // (与 `show_glasmio_school_row` 复用同一前导尺寸覆盖参数), 不画
        // 上分隔线, 行下也没有发丝线——`show_settings_list_row` 本身不画
        // 底部分隔线, 这里只需把 `show_top_separator` 固定传 false。
        show_settings_list_row(
            ui,
            scheme,
            style,
            &resolve_string("custom_url_entry"),
            Some(&resolve_string("custom_url_entry_hint")),
            None,
            true,
            false,
            false,
            Some(&LINK_OUTLINED),
            Some(24.0),
        )
    } else {
        show_classic_custom_url_entry_row(ui, scheme)
    }
}

/// 自定义教务链接入口行经典外观: 整行可点, 内边距上下 14 左右 4、垂直
/// 居中; 36 见方圆角 `ShapeToken::Small` primary 底, 中间 `LINK_OUTLINED`
/// 20 on_primary; 间距 12; 标题 `custom_url_entry` BodyLarge Medium 字重
/// primary; 副标题 `custom_url_entry_hint` BodySmall on_surface_variant
/// 单行截断。行下一条发丝线(outline_variant 乘 alpha::HAIRLINE), 与
/// `show_classic_school_row` 同款手法: 先量文字定行高, 再放入横排。
fn show_classic_custom_url_entry_row(ui: &mut egui::Ui, scheme: &WakeUpColorScheme) -> bool {
    const ROW_PAD_V: f32 = 14.0;
    const ROW_PAD_H: f32 = 4.0;
    const ICON_BOX: f32 = 36.0;
    const ICON_SIZE: f32 = 20.0;
    const ICON_GAP: f32 = 12.0;

    let total_width = ui.available_width();
    let text_width = (total_width - ROW_PAD_H * 2.0 - ICON_BOX - ICON_GAP).max(1.0);

    let title_galley = {
        let mut format = text_format(TypeToken::BodyLarge);
        format.font_id.family = medium_family();
        format.color = scheme.primary;
        ui.painter().layout_no_wrap(
            resolve_string("custom_url_entry"),
            format.font_id,
            format.color,
        )
    };
    let subtitle_galley = {
        let mut format = text_format(TypeToken::BodySmall);
        format.color = scheme.on_surface_variant;
        let mut job =
            egui::text::LayoutJob::single_section(resolve_string("custom_url_entry_hint"), format);
        job.wrap = egui::text::TextWrapping::from_wrap_mode_and_width(
            egui::TextWrapMode::Truncate,
            text_width,
        );
        ui.painter().layout_job(job)
    };
    let text_height = title_galley.size().y + subtitle_galley.size().y;
    let row_height = text_height.max(ICON_BOX);

    // 同 `show_classic_school_row`: 整行与行下发丝线包进零纵向间距的
    // scope, 标题与副标题之间也清零(安卓 Column 无间距)。
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let row_response = egui::Frame::new()
            .inner_margin(Margin::symmetric(ROW_PAD_H as i8, ROW_PAD_V as i8))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.set_min_height(row_height);
                    ui.spacing_mut().item_spacing.x = 0.0;
                    let (box_rect, _) =
                        ui.allocate_exact_size(Vec2::splat(ICON_BOX), Sense::hover());
                    ui.painter().rect_filled(
                        box_rect,
                        corner_radius(ShapeToken::Small),
                        scheme.primary,
                    );
                    paint_icon(
                        ui.painter(),
                        &LINK_OUTLINED,
                        Rect::from_center_size(box_rect.center(), Vec2::splat(ICON_SIZE)),
                        scheme.on_primary,
                    );
                    ui.add_space(ICON_GAP);
                    ui.allocate_ui_with_layout(
                        Vec2::new(text_width, text_height),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.set_width(text_width);
                            ui.spacing_mut().item_spacing.y = 0.0;
                            ui.add(egui::Label::new(title_galley.clone()));
                            ui.add(egui::Label::new(subtitle_galley.clone()));
                        },
                    );
                });
            })
            .response;

        let interact = ui.interact(
            row_response.rect,
            ui.scope_id().with("classic_custom_url_entry_row"),
            Sense::click(),
        );

        let (divider_rect, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
        ui.painter().rect_filled(
            divider_rect,
            0.0,
            with_alpha(scheme.outline_variant, alpha::HAIRLINE),
        );

        interact.clicked()
    })
    .inner
}

/// 把本地化模板里的占位符替换成实际值。五种语言的 `url_match_school`
/// 占位符写法不一, 有的用 `%s`, 有的用 `%1$s`, 两种都替换。
fn apply_placeholder(template: String, value: &str) -> String {
    template.replace("%1$s", value).replace("%s", value)
}

/// `UrlDirectRow` 第三行文案与颜色(:1301-1317 经典分支 `when` 三支):
/// 命中目录条目显示校名(`url_match_school`); 否则有协议显示协议名
/// (`url_detected` 加一个空格加 `JwProtocol.displayName`); 否则
/// `url_auto_detect`。前两支 primary, 最后一支 on_surface_variant。
/// 经典行三行文字各自取色、玻璃行把这段文字并进单一 subtitle, 两处
/// 共用这个判定, 不重复写一遍三支分支。
fn url_direct_detail(
    scheme: &WakeUpColorScheme,
    protocol_type: Option<&str>,
    matched_school: Option<&School>,
) -> (String, Color32) {
    if let Some(school) = matched_school {
        (
            apply_placeholder(resolve_string("url_match_school"), &school.name),
            scheme.primary,
        )
    } else if let Some(ty) = protocol_type {
        (
            format!(
                "{} {}",
                resolve_string("url_detected"),
                sleepy_jw::draft::protocol_display_name(Some(ty))
            ),
            scheme.primary,
        )
    } else {
        (resolve_string("url_auto_detect"), scheme.on_surface_variant)
    }
}

/// `UrlDirectRow` 经典外观直译(:1253-1305, 对位安卓非 Glasmio 分支): 外层
/// 没有额外左右 16(调用方不像学校列表那样套一层水平内边距), 行自身内
/// 边距上下 14 左右 4、垂直居中, 行下不画发丝线(安卓这里本就没有
/// `HorizontalDivider`); 36 见方圆角 `ShapeToken::Small` primary 底,
/// 中间 `LINK_OUTLINED` 20 on_primary; 间距 12; 右侧文字列行间距 0,
/// 三行都单行截断: 标题 `url_direct_login` BodyLarge Medium primary;
/// 网址(trim 后的原输入) BodySmall on_surface_variant; 第三行 LabelSmall
/// 文案与色见 `url_direct_detail`。手法同 `show_classic_school_row`:
/// 先量文字定行高, 再放入横排。
fn show_classic_url_direct_row(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    url: &str,
    protocol_type: Option<&str>,
    matched_school: Option<&School>,
) -> bool {
    const ROW_PAD_V: f32 = 14.0;
    const ROW_PAD_H: f32 = 4.0;
    const ICON_BOX: f32 = 36.0;
    const ICON_SIZE: f32 = 20.0;
    const ICON_GAP: f32 = 12.0;

    let total_width = ui.available_width();
    let text_width = (total_width - ROW_PAD_H * 2.0 - ICON_BOX - ICON_GAP).max(1.0);

    let title_galley = {
        let mut format = text_format(TypeToken::BodyLarge);
        format.font_id.family = medium_family();
        format.color = scheme.primary;
        let mut job =
            egui::text::LayoutJob::single_section(resolve_string("url_direct_login"), format);
        job.wrap.max_width = text_width;
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
        ui.painter().layout_job(job)
    };
    let url_galley = {
        let mut format = text_format(TypeToken::BodySmall);
        format.color = scheme.on_surface_variant;
        let mut job = egui::text::LayoutJob::single_section(url.to_string(), format);
        job.wrap = egui::text::TextWrapping::from_wrap_mode_and_width(
            egui::TextWrapMode::Truncate,
            text_width,
        );
        ui.painter().layout_job(job)
    };
    let (detail_text, detail_color) = url_direct_detail(scheme, protocol_type, matched_school);
    let detail_galley = {
        let mut format = text_format(TypeToken::LabelSmall);
        format.color = detail_color;
        let mut job = egui::text::LayoutJob::single_section(detail_text, format);
        job.wrap = egui::text::TextWrapping::from_wrap_mode_and_width(
            egui::TextWrapMode::Truncate,
            text_width,
        );
        ui.painter().layout_job(job)
    };
    let text_height = title_galley.size().y + url_galley.size().y + detail_galley.size().y;
    let row_height = text_height.max(ICON_BOX);

    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        let row_response = egui::Frame::new()
            .inner_margin(Margin::symmetric(ROW_PAD_H as i8, ROW_PAD_V as i8))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.set_min_height(row_height);
                    ui.spacing_mut().item_spacing.x = 0.0;
                    let (box_rect, _) =
                        ui.allocate_exact_size(Vec2::splat(ICON_BOX), Sense::hover());
                    ui.painter().rect_filled(
                        box_rect,
                        corner_radius(ShapeToken::Small),
                        scheme.primary,
                    );
                    paint_icon(
                        ui.painter(),
                        &LINK_OUTLINED,
                        Rect::from_center_size(box_rect.center(), Vec2::splat(ICON_SIZE)),
                        scheme.on_primary,
                    );
                    ui.add_space(ICON_GAP);
                    ui.allocate_ui_with_layout(
                        Vec2::new(text_width, text_height),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.set_width(text_width);
                            ui.spacing_mut().item_spacing.y = 0.0;
                            ui.add(egui::Label::new(title_galley.clone()));
                            ui.add(egui::Label::new(url_galley.clone()));
                            ui.add(egui::Label::new(detail_galley.clone()));
                        },
                    );
                });
            })
            .response;

        ui.interact(
            row_response.rect,
            ui.scope_id().with("classic_url_direct_row"),
            Sense::click(),
        )
        .clicked()
    })
    .inner
}

/// `UrlDirectRow` 玻璃外观直译(:1254-1264): `SettingsListRow`, 标题
/// `url_direct_login`, 副标题是网址加 `" · "` 加 `url_direct_detail` 的
/// 文案, 行首 `LINK_OUTLINED` 24dp primary, 不画上分隔线(对位同文件
/// `CustomUrlEntryRow` 玻璃写法)。
fn show_glasmio_url_direct_row(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    url: &str,
    protocol_type: Option<&str>,
    matched_school: Option<&School>,
) -> bool {
    let (detail_text, _) = url_direct_detail(scheme, protocol_type, matched_school);
    let subtitle = format!("{url} · {detail_text}");
    show_settings_list_row(
        ui,
        scheme,
        style,
        &resolve_string("url_direct_login"),
        Some(&subtitle),
        None,
        true,
        false,
        false,
        Some(&LINK_OUTLINED),
        Some(24.0),
    )
}

/// 网址直连行按经典/玻璃分派(消费面)。
fn show_url_direct_row(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    url: &str,
    protocol_type: Option<&str>,
    matched_school: Option<&School>,
) -> bool {
    if style.is_glasmio() {
        show_glasmio_url_direct_row(ui, scheme, style, url, protocol_type, matched_school)
    } else {
        show_classic_url_direct_row(ui, scheme, url, protocol_type, matched_school)
    }
}

/// `SectionHeader` 直译(:1010-1028): 外边距上下 8、左右 4; 字母用
/// titleSmall 加粗(`bold_family`)、primary, 背后 `primaryContainer`
/// 乘发丝透明度(`alpha::HAIRLINE`)的小底块, 圆角 extraSmall, 内边距左右
/// 10 上下 2。返回本行在列表内容坐标系里的顶部 y(含上边距), 供调用方记录
/// `section_offsets`(对位安卓 `letterToIndex` 的像素版)。
fn show_section_header(ui: &mut egui::Ui, scheme: &WakeUpColorScheme, letter: &str) -> f32 {
    const OUTER_MARGIN_V: f32 = 8.0;
    const OUTER_MARGIN_H: f32 = 4.0;
    const CHIP_PAD_H: f32 = 10.0;
    const CHIP_PAD_V: f32 = 2.0;

    let header_top = ui.cursor().top();

    let font_id = FontId::new(font_size(TypeToken::TitleSmall), bold_family());
    let galley = ui
        .painter()
        .layout_no_wrap(letter.to_string(), font_id, scheme.primary);
    let chip_size = galley.size() + Vec2::new(CHIP_PAD_H * 2.0, CHIP_PAD_V * 2.0);
    let row_height = chip_size.y + OUTER_MARGIN_V * 2.0;

    let (outer_rect, _) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), row_height), Sense::hover());

    let chip_rect = Rect::from_min_size(
        outer_rect.min + Vec2::new(OUTER_MARGIN_H, OUTER_MARGIN_V),
        chip_size,
    );
    let painter = ui.painter();
    painter.rect_filled(
        chip_rect,
        corner_radius(ShapeToken::ExtraSmall),
        with_alpha(scheme.primary_container, alpha::HAIRLINE),
    );
    painter.galley(
        chip_rect.min + Vec2::new(CHIP_PAD_H, CHIP_PAD_V),
        galley,
        scheme.primary,
    );

    header_top
}

/// `AlphabetIndexBar` 直译(:1030-1086): 按下/拖动换算字母下标
/// (`letter_index_from_ratio` 纯函数)、瞬间跳转(写 `pending_scroll_to`,
/// 下一帧被列表的 `ScrollArea` 消费,不传 `f32::MAX`); 当前字母加粗
/// primary + `primaryContainer` 乘非激活透明度(`alpha::INACTIVE`)的底块,
/// 其余字母 onSurfaceVariant、无底。每个字母占等高一格、水平居中
/// (对位 `Arrangement.SpaceEvenly` + `CenterHorizontally`), 右内边距 4。
fn show_alphabet_index_bar(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    letters: &[String],
    active_letter: Option<&str>,
    section_offsets: &[(String, f32)],
    pending_scroll_to: &mut Option<f32>,
) {
    const RIGHT_PADDING: f32 = 4.0;
    const CHIP_PAD_H: f32 = 4.0;
    const CHIP_PAD_V: f32 = 1.0;

    let bar_rect = ui.available_rect_before_wrap();
    let response = ui.allocate_rect(bar_rect, Sense::click_and_drag());

    if response.is_pointer_button_down_on() {
        if let Some(pos) = response.interact_pointer_pos() {
            let y = pos.y - bar_rect.top();
            if let Some(idx) = letter_index_from_ratio(y, bar_rect.height(), letters.len()) {
                if let Some(letter) = letters.get(idx) {
                    if let Some(offset) = section_offsets
                        .iter()
                        .find(|(l, _)| l == letter)
                        .map(|(_, o)| *o)
                    {
                        *pending_scroll_to = Some(offset);
                        // 没有后续输入时跳转会停在原地(下一帧才会消费
                        // pending_scroll_to), 这里显式请求重绘。
                        ui.ctx().request_repaint();
                    }
                }
            }
        }
    }

    if letters.is_empty() {
        return;
    }

    let slot_height = bar_rect.height() / letters.len() as f32;
    let content_center_x = bar_rect.left() + (bar_rect.width() - RIGHT_PADDING) / 2.0;
    let painter = ui.painter();
    for (index, letter) in letters.iter().enumerate() {
        let is_active = active_letter == Some(letter.as_str());
        let slot_center_y = bar_rect.top() + slot_height * (index as f32 + 0.5);
        let (font_id, color) = if is_active {
            (
                FontId::new(font_size(TypeToken::LabelSmall), bold_family()),
                scheme.primary,
            )
        } else {
            (
                text_format(TypeToken::LabelSmall).font_id,
                scheme.on_surface_variant,
            )
        };
        let galley = painter.layout_no_wrap(letter.clone(), font_id, color);
        let chip_size = galley.size() + Vec2::new(CHIP_PAD_H * 2.0, CHIP_PAD_V * 2.0);
        let chip_rect =
            Rect::from_center_size(egui::pos2(content_center_x, slot_center_y), chip_size);
        if is_active {
            painter.rect_filled(
                chip_rect,
                corner_radius(ShapeToken::ExtraSmall),
                with_alpha(scheme.primary_container, alpha::INACTIVE),
            );
        }
        painter.galley(
            chip_rect.min + Vec2::new(CHIP_PAD_H, CHIP_PAD_V),
            galley,
            color,
        );
    }
}

/// 选校页主绘制函数。经典主题下点中任意一行学校都返回
/// `Some(SchoolSelectAction)`, 是否真的可导入由路由层把关(对位安卓
/// "点击仍发生, Activity 层把关实际导航" 的语义)。
pub fn show_school_select(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    state: &mut SchoolSelectState,
    schools: &[School],
    recent_keys: &[String],
) -> Option<SchoolSelectAction> {
    show_school_select_with_glass(ui, scheme, style, state, schools, recent_keys, None)
}

pub fn show_school_select_with_glass(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: SettingsStyle,
    state: &mut SchoolSelectState,
    schools: &[School],
    recent_keys: &[String],
    glass: Option<&SchoolSelectGlass>,
) -> Option<SchoolSelectAction> {
    if state.stage != SchoolSelectStage::Ready {
        state.section_offsets.clear();
        state.pending_scroll_to = None;
        ui.centered_and_justified(|ui| match &state.stage {
            SchoolSelectStage::Failed(message) => {
                ui.colored_label(scheme.error, message);
            }
            _ => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(resolve_string("loading"));
                });
            }
        });
        return None;
    }
    let mut action = None;

    // 搜索框(:374-391 非 Glasmio 分支): 占位 search_school_url、
    // supportingText school_pinyin_hint, 左右 16、上下 8; 原来单独画的那行
    // 提示文字已删除, 并入 `filled_text_field` 的 supporting_text。
    // `consume_focus_request`: 本帧开始时取走上一帧自定义教务链接入口行
    // 点击写入的待聚焦请求, 画完输入框后若为真则让它拿到输入焦点, 一次性
    // 消费(对位安卓 `focusRequester.requestFocus()`, 不重复抢焦点)。
    let consume_focus_request = state.focus_search;
    egui::Frame::new()
        .inner_margin(Margin::symmetric(16, 8))
        .show(ui, |ui| {
            let field_response = filled_text_field(
                ui,
                scheme,
                &mut state.query,
                FilledTextFieldOptions {
                    hint: Some(&resolve_string("search_school_url")),
                    supporting_text: Some(&resolve_string("school_pinyin_hint")),
                    id_salt: Some("school_select_search"),
                    ..Default::default()
                },
            );
            if consume_focus_request {
                field_response.text.request_focus();
            }
        });
    if consume_focus_request {
        state.focus_search = false;
    }

    let filtered = filtered_schools(&state.query, schools);
    let supported_count = schools
        .iter()
        .filter(|s| s.is_supported() && s.can_import())
        .count();
    let unverified_count = schools.iter().filter(|s| s.is_unverified()).count();
    let query_blank = state.query.trim().is_empty();

    // 计数行(:395-409): 左右 20、上下 4, 两端对齐——左总数 bodySmall
    // onSurfaceVariant, 右匹配数 bodySmall primary(仅搜索时显示)。右侧
    // 文字先量出宽度, 左侧文字按剩余宽度截断, 窄窗口下右侧不被挤出。
    egui::Frame::new()
        .inner_margin(Margin::symmetric(20, 4))
        .show(ui, |ui| {
            let right_galley = (!query_blank).then(|| {
                let mut format = text_format(TypeToken::BodySmall);
                format.color = scheme.primary;
                ui.painter()
                    .layout_job(egui::text::LayoutJob::single_section(
                        resolve_string("school_match_count")
                            .replace("%1$d", &filtered.len().to_string()),
                        format,
                    ))
            });
            let right_width = right_galley.as_ref().map_or(0.0, |g| g.size().x);
            let left_width = (ui.available_width() - right_width).max(1.0);
            let mut left_format = text_format(TypeToken::BodySmall);
            left_format.color = scheme.on_surface_variant;
            let mut left_job = egui::text::LayoutJob::single_section(
                resolve_string("jw_catalog_counts")
                    .replace("%1$d", &schools.len().to_string())
                    .replace("%2$d", &supported_count.to_string())
                    .replace("%3$d", &unverified_count.to_string()),
                left_format,
            );
            left_job.wrap = egui::text::TextWrapping::from_wrap_mode_and_width(
                egui::TextWrapMode::Truncate,
                left_width,
            );
            let left_galley = ui.painter().layout_job(left_job);
            ui.horizontal(|ui| {
                ui.add(egui::Label::new(left_galley));
                if let Some(galley) = right_galley {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add(egui::Label::new(galley));
                    });
                }
            });
        });

    // 网址直连行(:410-420): isUrl 时算出 `selectionsForUrl`, 恰好一个就画
    // 直连行, 多个就画一个最高 240、按内容收缩的竖向滚动区逐个画学校行
    // (这里安卓没有画发丝线)。本段必须在过滤结果为空的早退之前, 因为
    // 网址行与下方学校列表是否绘制各自独立判断(:421-425)。
    let is_url = looks_like_url(&state.query);
    let url_protocol = if is_url {
        detect_protocol_from_url(&state.query)
    } else {
        None
    };
    if is_url {
        let normalized = normalize_url(state.query.trim());
        let url_selections =
            selections_for_url(&normalized, schools, url_protocol.as_deref(), "自定义教务");
        if url_selections.len() == 1 {
            let candidate = url_selections[0].clone();
            let matched = schools.contains(&candidate).then(|| candidate.clone());
            if show_url_direct_row(
                ui,
                scheme,
                style,
                state.query.trim(),
                url_protocol.as_deref(),
                matched.as_ref(),
            ) {
                action = Some(SchoolSelectAction::SchoolSelected(candidate));
            }
        } else {
            egui::ScrollArea::vertical()
                .id_salt("school_select_url_candidates")
                .max_height(240.0)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    for school in &url_selections {
                        if show_school_row(ui, scheme, style, school, false, false, false) {
                            action = Some(SchoolSelectAction::SchoolSelected(school.clone()));
                        }
                    }
                });
        }
    }

    // 列表区三种情况(:421-425): 过滤结果为空且不是网址画空态; 是网址且
    // 过滤结果为空, 网址行以下(含自定义教务链接入口行)什么都不画; 其余
    // 照旧画下方列表。前两种提前返回时要把网址行可能已产生的 `action`
    // 带出去, 不能写死 `None`。
    if filtered.is_empty() && !is_url {
        ui.centered_and_justified(|ui| {
            let mut format = text_format(TypeToken::BodyLarge);
            format.color = scheme.on_surface_variant;
            ui.add(egui::Label::new(egui::text::LayoutJob::single_section(
                resolve_string("no_school_found"),
                format,
            )));
        });
        state.section_offsets.clear();
        return action;
    } else if is_url && filtered.is_empty() {
        state.section_offsets.clear();
        return action;
    }

    let sections = sections_for(&filtered);
    // `showIndexBar = query.isBlank() && sections.size > 1`(:260)。
    let show_index_bar = query_blank && sections.len() > 1;

    // 列表单独一个竖向滚动区, 占满剩余高度; 外层子页壳(main.rs
    // paint_subpage)对 `Subpage::SchoolSelect` 已不再套整页滚动(school-
    // select-look 批改动), 这里的 `ui.available_height()`/`available_width()`
    // 因此是真实剩余空间, 不是未裁剪的内容高度。
    let available_height = ui.available_height();
    let total_width = ui.available_width();
    let list_width = if show_index_bar {
        (total_width - INDEX_BAR_WIDTH).max(0.0)
    } else {
        total_width
    };

    // 取走上一帧索引栏按下/拖动写入的跳转目标, 本帧只消费一次——避免每帧
    // 都把偏移锁死导致用户之后的手动滚动被弹回(对位安卓一次性
    // `scope.launch { listState.scrollToItem(idx) }`)。
    let pending_scroll = state.pending_scroll_to.take();
    let mut new_offsets: Vec<(String, f32)> = Vec::with_capacity(sections.len());
    let mut current_scroll_offset = 0.0f32;

    // 外层只负责把列表区与索引栏区左右并排、顶端对齐(默认按行高纵向居中,
    // 这里改成 Align::Min 让两者都从计数行下方顶端开始)。
    ui.with_layout(egui::Layout::left_to_right(egui::Align::Min), |ui| {
        ui.spacing_mut().item_spacing.x = 0.0;

        // allocate_ui 沿用父级(此刻是左到右)的布局方向, 子区域里的 ScrollArea
        // 内容又沿用它, 分组标题与学校行因此横着排而不是竖排。这里显式给
        // 子区域竖排布局, 并 set_width 让 ScrollArea 按列表宽度(而非父级
        // 剩余宽度)折行。
        ui.allocate_ui_with_layout(
            Vec2::new(list_width, available_height),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.set_width(list_width);
                let mut scroll_area = egui::ScrollArea::vertical()
                    .id_salt("school_select_list")
                    .auto_shrink([false, false]);
                if let Some(offset) = pending_scroll {
                    scroll_area = scroll_area.vertical_scroll_offset(offset);
                }
                let output = scroll_area.show(ui, |ui| {
                    // 列表内容坐标系原点: 本帧第一个控件绘制前的光标位置。分组
                    // 标题的偏移都相对这一点记录, 与滚动区自身的滚动量无关
                    // (ScrollArea 内容布局坐标恒定, 不随滚动偏移重算)。
                    let content_top = ui.cursor().top();

                    // 列表项之间的间距(安卓 LazyColumn :455 `spacedBy`):
                    // 经典 2、玻璃 0。同一分组内的分组标题与它名下的学校、
                    // 以及学校彼此之间算同一个列表项, 间距清零; 各列表项
                    // (最近学校卡/自定义教务入口行/各分组)之间才用这个值。
                    let item_gap = if style.is_glasmio() { 0.0 } else { 2.0 };
                    ui.spacing_mut().item_spacing.y = item_gap;

                    // `showRecentSchools = query.isBlank() && recentSchools.isNotEmpty()`。
                    if query_blank {
                        let recent = recent_schools(recent_keys, schools);
                        if !recent.is_empty() {
                            let recent_action = if style.is_glasmio() {
                                show_glasmio_recent_card(ui, scheme, style, &recent)
                            } else {
                                show_classic_recent_card(ui, scheme, style, &recent)
                            };
                            if recent_action.is_some() {
                                action = recent_action;
                            }
                        }
                    }

                    if query_blank {
                        if let Some(selected) =
                            show_possible_schools_card(ui, scheme, style, state, schools, glass)
                        {
                            action = Some(selected);
                        }
                    }

                    ui.spacing_mut().item_spacing.y = item_gap;
                    // 自定义教务链接入口行(school-select-look-custom-url 批):
                    // 最近学校卡后、首个字母分组前恒显示, 有无搜索词都显示
                    // (:477-491)。点击只把焦点交给搜索框, 不产生
                    // `SchoolSelectAction`, 因此不写 `action`。
                    if show_custom_url_entry_row(ui, scheme, style) {
                        state.focus_search = true;
                        ui.ctx().request_repaint();
                    }

                    for section in &sections {
                        ui.spacing_mut().item_spacing.y = item_gap;
                        let header_top = show_section_header(ui, scheme, &section.letter);
                        new_offsets.push((section.letter.clone(), header_top - content_top));
                        ui.spacing_mut().item_spacing.y = 0.0;
                        for (index, school) in section.schools.iter().enumerate() {
                            let clicked = if style.is_glasmio() {
                                show_grouped_school_row(
                                    ui,
                                    scheme,
                                    style,
                                    school,
                                    index == 0,
                                    index + 1 == section.schools.len(),
                                )
                            } else {
                                show_classic_school_row(ui, scheme, school, true)
                            };
                            if clicked {
                                action = Some(SchoolSelectAction::SchoolSelected(school.clone()));
                            }
                        }
                    }
                });
                current_scroll_offset = output.state.clamped_offset().y;
            },
        );

        if show_index_bar {
            ui.allocate_ui_with_layout(
                Vec2::new(INDEX_BAR_WIDTH, available_height),
                egui::Layout::top_down(egui::Align::Min),
                |ui| {
                    let letters: Vec<String> = sections
                        .iter()
                        .map(|section| section.letter.clone())
                        .collect();
                    // activeLetter(:299-310) 的连续坐标版: 列表顶部落在哪一组
                    // 的区间里就高亮哪个字母, 顶部仍在最近学校卡片区时没有
                    // 当前字母(对位 :299 firstVisible 落在 sectionStartIndex
                    // 之前)。
                    let active_letter =
                        current_letter_for_offset(&new_offsets, current_scroll_offset);
                    show_alphabet_index_bar(
                        ui,
                        scheme,
                        &letters,
                        active_letter.as_deref(),
                        &new_offsets,
                        &mut state.pending_scroll_to,
                    );
                },
            );
        }
    });

    state.section_offsets = new_offsets;

    action
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screens::mine::settings::layout::SettingsStyle;
    use crate::theme::palette::light_scheme;
    use sleepy_jw::catalog::School;

    #[test]
    fn catalog_and_city_choices_are_reused_across_frames_and_refresh_on_content_change() {
        use crate::screens::import::school_select::DERIVED_CATALOG_BUILDS;

        for style in [
            SettingsStyle::resolve(false, false),
            SettingsStyle::resolve(true, true),
        ] {
            DERIVED_CATALOG_BUILDS.with(|counts| counts.set((0, 0)));
            let ctx = egui::Context::default();
            let mut state = SchoolSelectState::new();
            let mut source = vec![school("beijing", "北京大学", "https://pku.example")];
            let frame =
                |state: &mut SchoolSelectState, source: &[School], events: Vec<egui::Event>| {
                    run_frame_capture(&ctx, 480.0, 1000.0, events, |ui| {
                        let catalog = state.cached_catalog(source);
                        show_school_select(ui, &scheme(), style, state, &catalog, &[]);
                    })
                };

            for _ in 0..2 {
                frame(&mut state, &source, vec![]);
            }
            let output = frame(&mut state, &source, vec![]);
            let city_picker = find_text_rect(&output.shapes, city_picker_text())
                .expect("城市选择器应可见")
                .center();
            for event in [press_at(city_picker), release_at(city_picker)] {
                frame(&mut state, &source, vec![event]);
            }
            for _ in 0..3 {
                let output = frame(&mut state, &source, vec![]);
                assert!(find_text_pos(&output.shapes, "北京").is_some());
                assert_eq!(
                    DERIVED_CATALOG_BUILDS.with(|counts| counts.get()),
                    (1, 1),
                    "菜单持续展开也只能附加一次城市并整理一次城市列表"
                );
            }

            // 原地替换同一条目，数量和 Vec 地址均不变，仍须按内容使两个缓存失效。
            source[0] = school("shanghai", "复旦大学", "https://fudan.example");
            for _ in 0..3 {
                let output = frame(&mut state, &source, vec![]);
                assert!(find_text_pos(&output.shapes, "复旦大学").is_some());
                assert!(find_text_pos(&output.shapes, "上海").is_some());
                assert!(find_text_pos(&output.shapes, "北京").is_none());
                assert_eq!(
                    DERIVED_CATALOG_BUILDS.with(|counts| counts.get()),
                    (2, 2),
                    "目录内容改变后各重算一次，随后继续复用"
                );
            }
            assert_eq!(
                state.cached_catalog(&source)[0].url,
                "https://fudan.example"
            );
        }
    }

    #[test]
    fn recommendation_backplate_registers_one_optical_callback_only_when_available() {
        let s = scheme();
        for (style, tier, expected) in [
            (
                SettingsStyle::resolve(true, true),
                Some(PipelineTier::Full),
                1,
            ),
            (
                SettingsStyle::resolve(true, true),
                Some(PipelineTier::BlurVibrancy),
                1,
            ),
            (
                SettingsStyle::resolve(true, true),
                Some(PipelineTier::TintOnly),
                0,
            ),
            (SettingsStyle::resolve(true, true), None, 0),
            (
                SettingsStyle::resolve(false, false),
                Some(PipelineTier::Full),
                0,
            ),
        ] {
            let ctx = egui::Context::default();
            let mut state = SchoolSelectState::new();
            let glass = SchoolSelectGlass {
                theme: crate::theme::mode::ThemeResolution {
                    scheme: s,
                    dark: false,
                    ui_style: sleepy_core::prefs::store::UiStyle::LiquidGlass,
                },
                tier,
            };
            let output = run_frame_capture(&ctx, 480.0, 1200.0, vec![], |ui| {
                show_school_select_with_glass(
                    ui,
                    &s,
                    style,
                    &mut state,
                    &five_section_schools(),
                    &[],
                    Some(&glass),
                );
            });
            assert_eq!(
                output
                    .shapes
                    .iter()
                    .filter(|shape| matches!(shape.shape, egui::Shape::Callback(_)))
                    .count(),
                expected
            );
            if tier == Some(PipelineTier::TintOnly) {
                let material_tint = egui::Color32::from_rgba_unmultiplied(0xfd, 0xfd, 0xfd, 0x8a);
                assert!(
                    output.shapes.iter().any(|shape| {
                        matches!(
                            &shape.shape,
                            egui::Shape::Rect(rect)
                                if rect.fill == material_tint && rect.rect.is_positive()
                        )
                    }),
                    "TintOnly 推荐卡应绘制 regular 材质色块"
                );
            }
        }
    }

    #[test]
    fn recommendation_card_uses_one_shared_continuous_backplate() {
        let ctx = egui::Context::default();
        let mut state = SchoolSelectState::new();
        let s = scheme();
        let output = run_frame_capture(&ctx, 480.0, 600.0, vec![], |ui| {
            show_possible_schools_card(
                ui,
                &s,
                SettingsStyle::resolve(true, true),
                &mut state,
                &five_section_schools(),
                None,
            );
        });
        let backplates = output.shapes.iter().filter(|shape| {
                matches!(&shape.shape, egui::Shape::Path(path) if path.fill == s.surface_container_high)
        }).count();
        assert_eq!(backplates, 1, "推荐卡应由一个连续形状承载全部内容");
    }

    #[test]
    fn glass_school_sections_round_only_the_outer_corners() {
        let schools: Vec<School> = (0..3)
            .map(|index| {
                school(
                    &format!("aa{index}"),
                    &format!("A学校{index}"),
                    "https://group.example",
                )
            })
            .collect();
        let ctx = egui::Context::default();
        let mut state = SchoolSelectState::new();
        let s = scheme();
        let output = run_frame_capture(&ctx, 480.0, 1200.0, vec![], |ui| {
            show_school_select(
                ui,
                &s,
                SettingsStyle::resolve(true, true),
                &mut state,
                &schools,
                &[],
            );
        });
        let paths: Vec<_> = output
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::Path(path) if path.fill == s.surface_container => Some(path),
                _ => None,
            })
            .collect();
        assert_eq!(paths.len(), 3, "每所学校都必须消费分组背景形状");
        for (index, path) in paths.iter().enumerate() {
            let bounds = Rect::from_points(&path.points);
            let has_corner =
                |corner: egui::Pos2| path.points.iter().any(|point| point.distance(corner) < 0.1);
            assert_eq!(has_corner(bounds.left_top()), index != 0);
            assert_eq!(has_corner(bounds.right_bottom()), index != 2);
            if index > 0 {
                let previous = Rect::from_points(&paths[index - 1].points);
                assert!(
                    (bounds.top() - previous.bottom()).abs() < 0.5,
                    "组内背景必须相接"
                );
            }
        }
    }

    #[test]
    fn recommended_school_list_has_working_expand_and_collapse_actions() {
        let schools: Vec<School> = (0..7)
            .map(|index| {
                let mut item = school(
                    &format!("a{index}"),
                    &format!("同城学校{index}"),
                    "https://city.example",
                );
                item.cities = vec!["北京".to_owned()];
                item
            })
            .collect();
        for style in [
            SettingsStyle::resolve(false, false),
            SettingsStyle::resolve(true, true),
        ] {
            let ctx = egui::Context::default();
            let mut state = SchoolSelectState {
                selected_city: Some("北京".to_owned()),
                ..Default::default()
            };
            for _ in 0..2 {
                run_frame(&ctx, 480.0, 1000.0, vec![], |ui| {
                    show_possible_schools_card(ui, &scheme(), style, &mut state, &schools, None);
                });
            }
            for (key, expanded) in [
                ("school_location_show_all", true),
                ("school_location_collapse", false),
            ] {
                let output = run_frame_capture(&ctx, 480.0, 1000.0, vec![], |ui| {
                    show_possible_schools_card(ui, &scheme(), style, &mut state, &schools, None);
                });
                let point = find_text_rect(&output.shapes, &resolve_string(key))
                    .expect("超过五项必须能展开及收起")
                    .center();
                for event in [press_at(point), release_at(point)] {
                    run_frame(&ctx, 480.0, 1000.0, vec![event], |ui| {
                        show_possible_schools_card(
                            ui,
                            &scheme(),
                            style,
                            &mut state,
                            &schools,
                            None,
                        );
                    });
                }
                assert_eq!(state.recommendations_expanded, expanded);
            }
        }
    }

    #[test]
    fn ready_city_without_matches_explains_how_to_continue() {
        for style in [
            SettingsStyle::resolve(false, false),
            SettingsStyle::resolve(true, true),
        ] {
            let ctx = egui::Context::default();
            let mut state = SchoolSelectState {
                selected_city: Some("未收录城市".to_owned()),
                ..Default::default()
            };
            let output = run_frame_capture(&ctx, 480.0, 600.0, vec![], |ui| {
                show_school_select(
                    ui,
                    &scheme(),
                    style,
                    &mut state,
                    &five_section_schools(),
                    &[],
                );
            });
            assert!(find_text_pos(
                &output.shapes,
                &resolve_string("school_location_no_matches")
            )
            .is_some());
            assert!(find_text_pos(&output.shapes, &resolve_string("custom_url_entry")).is_some());
        }
    }

    #[test]
    fn recommendation_card_follows_recent_schools_and_precedes_url_and_letters() {
        let schools = five_section_schools();
        let recent = vec![schools[0].stable_key()];
        for style in [
            SettingsStyle::resolve(false, false),
            SettingsStyle::resolve(true, true),
        ] {
            let ctx = egui::Context::default();
            let mut state = SchoolSelectState::new();
            let output = run_frame_capture(&ctx, 480.0, 1200.0, vec![], |ui| {
                show_school_select(ui, &scheme(), style, &mut state, &schools, &recent);
            });
            let recent_y = find_text_pos(&output.shapes, &resolve_string("recent_import_schools"))
                .unwrap()
                .y;
            let possible_y = find_text_pos(&output.shapes, &resolve_string("possible_schools"))
                .expect("空搜索必须显示同城推荐区")
                .y;
            let url_y = find_text_pos(&output.shapes, &resolve_string("custom_url_entry"))
                .unwrap()
                .y;
            let section_y = find_text_pos(&output.shapes, "A").unwrap().y;
            assert!(recent_y < possible_y && possible_y < url_y && url_y < section_y);
            state.query = "A1".to_owned();
            let output = run_frame_capture(&ctx, 480.0, 1200.0, vec![], |ui| {
                show_school_select(ui, &scheme(), style, &mut state, &schools, &recent);
            });
            assert!(find_text_pos(&output.shapes, &resolve_string("possible_schools")).is_none());
        }
    }

    #[test]
    fn completed_empty_catalog_does_not_wait_forever() {
        let ctx = egui::Context::default();
        let mut state = SchoolSelectState::new();
        let output = run_frame_capture(&ctx, 480.0, 600.0, vec![], |ui| {
            assert!(show_school_select(
                ui,
                &scheme(),
                SettingsStyle::resolve(false, false),
                &mut state,
                &[],
                &[]
            )
            .is_none());
        });
        assert!(find_text_pos(&output.shapes, &resolve_string("no_school_found")).is_some());
        assert!(find_text_pos(&output.shapes, &resolve_string("loading")).is_none());
    }

    #[test]
    fn catalog_and_source_waits_block_the_picker_and_errors_are_visible() {
        let schools = five_section_schools();
        for stage in [
            SchoolSelectStage::LoadingCatalog,
            SchoolSelectStage::CheckingUpdateSource,
            SchoolSelectStage::Failed("目录不可用".to_owned()),
        ] {
            let ctx = egui::Context::default();
            let mut state = SchoolSelectState {
                stage,
                ..Default::default()
            };
            let output = run_frame_capture(&ctx, 480.0, 600.0, vec![], |ui| {
                assert!(show_school_select(
                    ui,
                    &scheme(),
                    SettingsStyle::resolve(false, false),
                    &mut state,
                    &schools,
                    &[]
                )
                .is_none());
            });
            assert!(state.section_offsets.is_empty());
            assert!(find_text_pos(&output.shapes, &resolve_string("custom_url_entry")).is_none());
            if let SchoolSelectStage::Failed(message) = &state.stage {
                assert!(find_text_pos(&output.shapes, message).is_some());
                assert!(find_text_pos(&output.shapes, &resolve_string("loading")).is_none());
            }
        }
    }

    fn scheme() -> WakeUpColorScheme {
        light_scheme()
    }

    fn school(sort_key: &str, name: &str, url: &str) -> School {
        let mut s = School::new(sort_key, name, url, Some("shuwei_m"));
        s.sort_key_full = sort_key.to_string();
        s.catalog_id = name.to_string();
        s
    }

    /// 带指定 status 的学校, 供学校行外观(徽章/点击门槛)测试用。
    fn school_with_status(sort_key: &str, name: &str, url: &str, status: &str) -> School {
        let mut s = school(sort_key, name, url);
        s.status = status.to_string();
        s
    }

    /// 跑一帧, 捕获 `show_school_select` 本帧的返回值(`run_frame` 只跑帧、
    /// 丢弃返回值, 这几个新测试要断言点击产生的 `SchoolSelectAction`)。
    fn run_frame_action(
        ctx: &egui::Context,
        width: f32,
        height: f32,
        events: Vec<egui::Event>,
        mut body: impl FnMut(&mut egui::Ui) -> Option<SchoolSelectAction>,
    ) -> Option<SchoolSelectAction> {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                Vec2::new(width, height),
            )),
            events,
            ..Default::default()
        };
        let mut result = None;
        let mut output = ctx.run_ui(input, |ui| {
            result = body(ui);
        });
        output.textures_delta.clear();
        result
    }

    /// 五所学校各占一个首字母(A..E), 保证 `sections.len() > 1`、索引栏
    /// 有足够的字母用来区分"顶部"与"底部"命中不同分组。
    fn five_section_schools() -> Vec<School> {
        [
            ("aacaa", "A1大学"),
            ("bbcbb", "B1大学"),
            ("cccbc", "C1大学"),
            ("ddcdd", "D1大学"),
            ("eecee", "E1大学"),
        ]
        .into_iter()
        .map(|(k, n)| school(k, n, "https://x.example"))
        .collect()
    }

    /// 跑一帧并丢弃纹理增量, 对位 `filled_text_field` 测试里的 `run_once`。
    fn run_frame(
        ctx: &egui::Context,
        width: f32,
        height: f32,
        events: Vec<egui::Event>,
        mut body: impl FnMut(&mut egui::Ui),
    ) {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                Vec2::new(width, height),
            )),
            events,
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| body(ui));
        output.textures_delta.clear();
    }

    fn press_at(pos: egui::Pos2) -> egui::Event {
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::default(),
        }
    }

    fn release_at(pos: egui::Pos2) -> egui::Event {
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::default(),
        }
    }

    #[test]
    fn index_bar_shown_when_query_blank_and_hidden_while_searching() {
        let s = scheme();
        let style = SettingsStyle::resolve(false, false);
        let schools = five_section_schools();
        let ctx = egui::Context::default();
        let mut state = SchoolSelectState::new();

        // 点击前先空画两帧, 让滚动区/字体布局状态稳定。
        for _ in 0..2 {
            run_frame(&ctx, 480.0, 600.0, vec![], |ui| {
                show_school_select(ui, &s, style, &mut state, &schools, &[]);
            });
        }
        assert_eq!(state.section_offsets.len(), 5, "五所学校各占一组");

        // 索引栏宽 32、右内边距 4, 点击列表区最右侧贴底部位置, 命中最后
        // 一组(ratio 钳到 0.999)。
        let click = egui::pos2(480.0 - 16.0, 599.0);
        run_frame(&ctx, 480.0, 600.0, vec![press_at(click)], |ui| {
            show_school_select(ui, &s, style, &mut state, &schools, &[]);
        });
        let last_offset = state.section_offsets.last().unwrap().1;
        assert_eq!(
            state.pending_scroll_to,
            Some(last_offset),
            "搜索为空且分组数大于一时应显示索引栏, 按住底部应命中最后一组"
        );

        // 切到非空搜索词: 索引栏不再显示, 同一位置的按压不应再产生跳转。
        state.pending_scroll_to = None;
        state.query = "A1".to_string();
        run_frame(&ctx, 480.0, 600.0, vec![], |ui| {
            show_school_select(ui, &s, style, &mut state, &schools, &[]);
        });
        run_frame(&ctx, 480.0, 600.0, vec![press_at(click)], |ui| {
            show_school_select(ui, &s, style, &mut state, &schools, &[]);
        });
        assert_eq!(
            state.pending_scroll_to, None,
            "输入搜索词后不应再显示索引栏, 同一位置按压不应产生跳转"
        );
    }

    #[test]
    fn dragging_index_bar_follows_pointer_to_different_letters() {
        let s = scheme();
        let style = SettingsStyle::resolve(false, false);
        let schools = five_section_schools();
        let ctx = egui::Context::default();
        let mut state = SchoolSelectState::new();

        // 用较高的画布让顶部固定控件(搜索框/计数行)的高度相对索引栏总高
        // 可忽略不计, 避免像素级断言依赖那两块的精确高度。点击前先空画
        // 两帧。
        const WIDTH: f32 = 480.0;
        const HEIGHT: f32 = 2000.0;
        for _ in 0..2 {
            run_frame(&ctx, WIDTH, HEIGHT, vec![], |ui| {
                show_school_select(ui, &s, style, &mut state, &schools, &[]);
            });
        }

        let bar_x = WIDTH - 16.0;

        // 按住栏中部: 落在中间某个分组, 不是最后一组。
        run_frame(
            &ctx,
            WIDTH,
            HEIGHT,
            vec![press_at(egui::pos2(bar_x, HEIGHT / 2.0))],
            |ui| {
                show_school_select(ui, &s, style, &mut state, &schools, &[]);
            },
        );
        let mid_target = state.pending_scroll_to;
        let last_offset = state.section_offsets.last().unwrap().1;
        assert!(mid_target.is_some(), "栏中部的按压应命中某个分组");
        assert_ne!(mid_target, Some(last_offset), "栏中部不应命中最后一组");

        // 拖动(用 PointerMoved + 按住)到栏底部: 命中最后一组, 与中部不同。
        state.pending_scroll_to = None;
        run_frame(
            &ctx,
            WIDTH,
            HEIGHT,
            vec![
                egui::Event::PointerMoved(egui::pos2(bar_x, HEIGHT - 1.0)),
                press_at(egui::pos2(bar_x, HEIGHT - 1.0)),
            ],
            |ui| {
                show_school_select(ui, &s, style, &mut state, &schools, &[]);
            },
        );
        let bottom_target = state.pending_scroll_to;
        assert_eq!(bottom_target, Some(last_offset), "拖到栏底部应命中最后一组");
        assert_ne!(mid_target, bottom_target, "拖动时跟着指针换到不同分组");
    }
    /// 捕获一帧的完整输出(含绘制形状), 供按文字内容断言竖排位置用。
    fn run_frame_capture(
        ctx: &egui::Context,
        width: f32,
        height: f32,
        events: Vec<egui::Event>,
        mut body: impl FnMut(&mut egui::Ui),
    ) -> egui::FullOutput {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(
                egui::pos2(0.0, 0.0),
                Vec2::new(width, height),
            )),
            events,
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| body(ui));
        output.textures_delta.clear();
        output
    }

    /// 在(可能嵌套的) `Shape::Vec` 里找第一个文字内容与 `text` 完全相等的
    /// `Shape::Text`, 返回其 `pos`(galley 原点, 通常是首字符左上角)。
    fn find_text_pos(shapes: &[egui::epaint::ClippedShape], text: &str) -> Option<egui::Pos2> {
        fn walk(shape: &egui::Shape, text: &str) -> Option<egui::Pos2> {
            match shape {
                egui::Shape::Text(ts) => (ts.galley.text() == text).then_some(ts.pos),
                egui::Shape::Vec(nested) => nested.iter().find_map(|s| walk(s, text)),
                _ => None,
            }
        }
        shapes.iter().find_map(|cs| walk(&cs.shape, text))
    }

    /// 同 `find_text_pos`, 但额外返回 galley 尺寸, 拼成完整矩形(顶边=
    /// `pos.y`, 底边=`pos.y + size.y`), 供校验"某行文字底边与另一行文字
    /// 顶边贴合"一类断言用。
    fn find_text_rect(shapes: &[egui::epaint::ClippedShape], text: &str) -> Option<egui::Rect> {
        fn walk(shape: &egui::Shape, text: &str) -> Option<egui::Rect> {
            match shape {
                egui::Shape::Text(ts) => (ts.galley.text() == text)
                    .then(|| egui::Rect::from_min_size(ts.pos, ts.galley.size())),
                egui::Shape::Vec(nested) => nested.iter().find_map(|s| walk(s, text)),
                _ => None,
            }
        }
        shapes.iter().find_map(|cs| walk(&cs.shape, text))
    }

    /// 二十二所学校各占一个首字母(A..V), 分组数大于二十, 用于校验超出
    /// 视口时索引栏仍能把最后一组滚进可见区域。
    fn many_section_schools() -> Vec<School> {
        ('a'..='v')
            .enumerate()
            .map(|(i, c)| {
                let key = format!("{c}{c}");
                let name = format!("{}{}大学", c.to_ascii_uppercase(), i);
                school(&key, &name, "https://x.example")
            })
            .collect()
    }

    #[test]
    fn section_offsets_increase_by_at_least_one_header_and_row() {
        let s = scheme();
        let style = SettingsStyle::resolve(false, false);
        let schools = five_section_schools();
        let ctx = egui::Context::default();
        let mut state = SchoolSelectState::new();

        // 点击前先空画两帧, 让滚动区/字体布局状态稳定。
        for _ in 0..2 {
            run_frame(&ctx, 480.0, 600.0, vec![], |ui| {
                show_school_select(ui, &s, style, &mut state, &schools, &[]);
            });
        }

        assert_eq!(state.section_offsets.len(), 5, "五所学校各占一组");
        for pair in state.section_offsets.windows(2) {
            let prev = pair[0].1;
            let next = pair[1].1;
            assert!(
                next > prev,
                "分组标题应竖排递增, 不应横排导致偏移持平或变小: {prev} -> {next}"
            );
            assert!(
                next - prev >= 60.0,
                "相邻分组标题的偏移差应至少 60(一个标题加一行学校): {prev} -> {next}"
            );
        }
    }

    #[test]
    fn schools_in_different_sections_are_stacked_vertically_not_side_by_side() {
        let s = scheme();
        let style = SettingsStyle::resolve(false, false);
        let schools = five_section_schools();
        let ctx = egui::Context::default();
        let mut state = SchoolSelectState::new();

        for _ in 0..2 {
            run_frame(&ctx, 480.0, 600.0, vec![], |ui| {
                show_school_select(ui, &s, style, &mut state, &schools, &[]);
            });
        }
        let output = run_frame_capture(&ctx, 480.0, 600.0, vec![], |ui| {
            show_school_select(ui, &s, style, &mut state, &schools, &[]);
        });

        let a1 = find_text_pos(&output.shapes, "A1大学").expect("应能找到 A1大学 的文字形状");
        let b1 = find_text_pos(&output.shapes, "B1大学").expect("应能找到 B1大学 的文字形状");
        assert!(
            b1.y > a1.y,
            "B1大学 应竖排在 A1大学 下方, 而不是同一行横排: A1.y={}, B1.y={}",
            a1.y,
            b1.y
        );
        assert!(
            (b1.x - a1.x).abs() < 1.0,
            "同一竖排列表里 B1大学 应与 A1大学 左对齐, x 差: {}",
            (b1.x - a1.x).abs()
        );
    }

    #[test]
    fn pressing_index_bar_bottom_scrolls_last_section_into_small_viewport() {
        let s = scheme();
        let style = SettingsStyle::resolve(false, false);
        let schools = many_section_schools();
        let ctx = egui::Context::default();
        let mut state = SchoolSelectState::new();

        const WIDTH: f32 = 480.0;
        const HEIGHT: f32 = 400.0;
        for _ in 0..2 {
            run_frame(&ctx, WIDTH, HEIGHT, vec![], |ui| {
                show_school_select(ui, &s, style, &mut state, &schools, &[]);
            });
        }
        assert!(state.section_offsets.len() > 20, "应造出二十组以上");

        let bar_x = WIDTH - 16.0;
        run_frame(
            &ctx,
            WIDTH,
            HEIGHT,
            vec![press_at(egui::pos2(bar_x, HEIGHT - 1.0))],
            |ui| {
                show_school_select(ui, &s, style, &mut state, &schools, &[]);
            },
        );
        // 按住索引栏底部一帧后, 再空画两帧(第一帧消费跳转目标, 第二帧捕获
        // 形状做断言)。
        run_frame(&ctx, WIDTH, HEIGHT, vec![], |ui| {
            show_school_select(ui, &s, style, &mut state, &schools, &[]);
        });

        let last_letter = state.section_offsets.last().unwrap().0.clone();
        let last_school_name = schools
            .iter()
            .rev()
            .find(|sc| sc.sort_order_key().starts_with(&format!("{last_letter}|")))
            .map(|sc| sc.name.clone())
            .expect("应能找到最后一组里的学校");

        let output = run_frame_capture(&ctx, WIDTH, HEIGHT, vec![], |ui| {
            show_school_select(ui, &s, style, &mut state, &schools, &[]);
        });
        let header_y = find_text_pos(&output.shapes, &last_letter).map(|p| p.y);
        let school_y = find_text_pos(&output.shapes, &last_school_name).map(|p| p.y);
        let y = header_y
            .or(school_y)
            .expect("最后一组的标题或学校文字应可见");
        assert!(
            (0.0..=HEIGHT).contains(&y),
            "按住索引栏底部后最后一组应落在视口内(0..={HEIGHT}): y={y}"
        );
    }

    /// 在(可能嵌套的) `Shape::Vec` 里找第一个文字内容包含 `needle` 子串的
    /// `Shape::Text`, 返回完整文字(供断言"不应再把两段拼到一起")。
    fn find_text_containing(shapes: &[egui::epaint::ClippedShape], needle: &str) -> Option<String> {
        fn walk(shape: &egui::Shape, needle: &str) -> Option<String> {
            match shape {
                egui::Shape::Text(ts) => {
                    let text = ts.galley.text();
                    text.contains(needle).then(|| text.to_string())
                }
                egui::Shape::Vec(nested) => nested.iter().find_map(|s| walk(s, needle)),
                _ => None,
            }
        }
        shapes.iter().find_map(|cs| walk(&cs.shape, needle))
    }

    /// 在(可能嵌套的) `Shape::Vec` 里找第一个填充色等于 `color` 的
    /// `Shape::Rect`。
    fn find_rect_with_fill(shapes: &[egui::epaint::ClippedShape], color: egui::Color32) -> bool {
        fn walk(shape: &egui::Shape, color: egui::Color32) -> bool {
            match shape {
                egui::Shape::Rect(r) => r.fill == color,
                egui::Shape::Vec(nested) => nested.iter().any(|s| walk(s, color)),
                _ => false,
            }
        }
        shapes.iter().any(|cs| walk(&cs.shape, color))
    }

    /// 同 `find_rect_with_fill`, 但返回匹配到的矩形本身(而不只是
    /// 是否存在), 供校验矩形边界位置用。
    fn find_rect_with_fill_rect(
        shapes: &[egui::epaint::ClippedShape],
        color: egui::Color32,
    ) -> Option<egui::Rect> {
        fn walk(shape: &egui::Shape, color: egui::Color32) -> Option<egui::Rect> {
            match shape {
                egui::Shape::Rect(r) => (r.fill == color).then_some(r.rect),
                egui::Shape::Vec(nested) => nested.iter().find_map(|s| walk(s, color)),
                _ => None,
            }
        }
        shapes.iter().find_map(|cs| walk(&cs.shape, color))
    }

    #[test]
    fn classic_theme_clicking_pending_school_selects_it() {
        let s = scheme();
        let style = SettingsStyle::resolve(false, false);
        let pending =
            school_with_status("aapend", "A待适配大学", "https://x.example", STATUS_PENDING);
        let schools = vec![pending.clone()];
        let ctx = egui::Context::default();
        let mut state = SchoolSelectState::new();

        for _ in 0..2 {
            run_frame(&ctx, 480.0, 600.0, vec![], |ui| {
                show_school_select(ui, &s, style, &mut state, &schools, &[]);
            });
        }
        let output = run_frame_capture(&ctx, 480.0, 600.0, vec![], |ui| {
            show_school_select(ui, &s, style, &mut state, &schools, &[]);
        });
        let name_pos =
            find_text_pos(&output.shapes, &pending.name).expect("应能找到校名文字, 定位点击坐标");
        let click = egui::pos2(name_pos.x + 2.0, name_pos.y + 2.0);

        let press_action = run_frame_action(&ctx, 480.0, 600.0, vec![press_at(click)], |ui| {
            show_school_select(ui, &s, style, &mut state, &schools, &[])
        });
        assert!(
            press_action.is_none(),
            "按下那一帧 clicked() 尚未成立, 不应产生动作: {press_action:?}"
        );
        let action = run_frame_action(&ctx, 480.0, 600.0, vec![release_at(click)], |ui| {
            show_school_select(ui, &s, style, &mut state, &schools, &[])
        });
        match action {
            Some(SchoolSelectAction::SchoolSelected(selected)) => {
                assert_eq!(selected.name, pending.name);
            }
            other => panic!(
                "经典主题下点击 pending(不可导入)学校仍应返回 SchoolSelected, 可导入性由路由层 \
                 decide_school_select_outcome 把关; 实际: {other:?}"
            ),
        }
    }

    #[test]
    fn glasmio_theme_clicking_pending_school_returns_none() {
        let s = scheme();
        let style = SettingsStyle::resolve(true, true);
        let pending =
            school_with_status("aapend", "A待适配大学", "https://x.example", STATUS_PENDING);
        let schools = vec![pending.clone()];
        let ctx = egui::Context::default();
        let mut state = SchoolSelectState::new();

        for _ in 0..2 {
            run_frame(&ctx, 480.0, 600.0, vec![], |ui| {
                show_school_select(ui, &s, style, &mut state, &schools, &[]);
            });
        }
        let output = run_frame_capture(&ctx, 480.0, 600.0, vec![], |ui| {
            show_school_select(ui, &s, style, &mut state, &schools, &[]);
        });
        let name_pos =
            find_text_pos(&output.shapes, &pending.name).expect("应能找到校名文字, 定位点击坐标");
        let click = egui::pos2(name_pos.x + 2.0, name_pos.y + 2.0);

        let press_action = run_frame_action(&ctx, 480.0, 600.0, vec![press_at(click)], |ui| {
            show_school_select(ui, &s, style, &mut state, &schools, &[])
        });
        assert!(
            press_action.is_none(),
            "玻璃主题下普通分组的 pending(不可导入)学校不应产生选中动作: {press_action:?}"
        );
        let action = run_frame_action(&ctx, 480.0, 600.0, vec![release_at(click)], |ui| {
            show_school_select(ui, &s, style, &mut state, &schools, &[])
        });
        assert!(
            action.is_none(),
            "玻璃主题下普通分组的 pending(不可导入)学校不应产生选中动作: {action:?}"
        );
    }

    #[test]
    fn classic_row_badge_separate_from_url_line_and_unverified_has_no_badge() {
        let s = scheme();
        let style = SettingsStyle::resolve(false, false);
        let pending =
            school_with_status("aapend", "A待适配大学", "https://x.example", STATUS_PENDING);
        let unverified = school_with_status(
            "bbunve",
            "B未核实大学",
            "https://y.example",
            sleepy_jw::catalog::STATUS_UNVERIFIED,
        );
        let schools = vec![pending.clone(), unverified.clone()];
        let ctx = egui::Context::default();
        let mut state = SchoolSelectState::new();

        for _ in 0..2 {
            run_frame(&ctx, 480.0, 600.0, vec![], |ui| {
                show_school_select(ui, &s, style, &mut state, &schools, &[]);
            });
        }
        let output = run_frame_capture(&ctx, 480.0, 600.0, vec![], |ui| {
            show_school_select(ui, &s, style, &mut state, &schools, &[]);
        });

        let badge_text = resolve_string("jw_pending_pending");
        assert!(
            find_text_pos(&output.shapes, &badge_text).is_some(),
            "pending 学校应能找到徽章文字 {badge_text:?}"
        );
        let url_line = find_text_containing(&output.shapes, "x.example")
            .expect("应能找到 pending 学校第二行的协议·网址文字");
        assert!(
            !url_line.contains(&badge_text),
            "第二行(协议·网址)不应再把徽章文字拼进去: {url_line:?}"
        );
        assert!(
            school_status_badge(&s, &unverified).is_none(),
            "unverified 不应有徽章"
        );
        assert!(
            school_status_badge(&s, &pending).is_some(),
            "pending 应有徽章"
        );
    }

    #[test]
    fn classic_recent_card_draws_surface_container_background() {
        let s = scheme();
        let style = SettingsStyle::resolve(false, false);
        let schools = five_section_schools();
        let recent_keys = vec![schools[0].stable_key()];
        let ctx = egui::Context::default();
        let mut state = SchoolSelectState::new();

        for _ in 0..2 {
            run_frame(&ctx, 480.0, 600.0, vec![], |ui| {
                show_school_select(ui, &s, style, &mut state, &schools, &recent_keys);
            });
        }
        let output = run_frame_capture(&ctx, 480.0, 600.0, vec![], |ui| {
            show_school_select(ui, &s, style, &mut state, &schools, &recent_keys);
        });

        assert!(
            find_rect_with_fill(&output.shapes, s.surface_container),
            "经典最近学校卡应能找到 surface_container 底色矩形"
        );
    }

    #[test]
    fn custom_url_entry_row_visible_with_and_without_search_query() {
        let s = scheme();
        let style = SettingsStyle::resolve(false, false);
        let schools = five_section_schools();
        let ctx = egui::Context::default();
        let mut state = SchoolSelectState::new();
        let title = resolve_string("custom_url_entry");

        // 点击前先空画两帧, 让滚动区/字体布局状态稳定。
        for _ in 0..2 {
            run_frame(&ctx, 480.0, 600.0, vec![], |ui| {
                show_school_select(ui, &s, style, &mut state, &schools, &[]);
            });
        }
        let output = run_frame_capture(&ctx, 480.0, 600.0, vec![], |ui| {
            show_school_select(ui, &s, style, &mut state, &schools, &[]);
        });
        assert!(
            find_text_pos(&output.shapes, &title).is_some(),
            "无搜索词时应能找到自定义教务链接入口标题"
        );

        state.query = "A1".to_string();
        for _ in 0..2 {
            run_frame(&ctx, 480.0, 600.0, vec![], |ui| {
                show_school_select(ui, &s, style, &mut state, &schools, &[]);
            });
        }
        let output = run_frame_capture(&ctx, 480.0, 600.0, vec![], |ui| {
            show_school_select(ui, &s, style, &mut state, &schools, &[]);
        });
        assert!(
            find_text_pos(&output.shapes, &title).is_some(),
            "有搜索词时自定义教务链接入口标题也应仍能找到"
        );
    }

    #[test]
    fn clicking_custom_url_entry_focuses_search_box_and_returns_no_action() {
        let s = scheme();
        let style = SettingsStyle::resolve(false, false);
        let schools = five_section_schools();
        let ctx = egui::Context::default();
        let mut state = SchoolSelectState::new();

        // 点击前先空画两帧。
        for _ in 0..2 {
            run_frame(&ctx, 480.0, 600.0, vec![], |ui| {
                show_school_select(ui, &s, style, &mut state, &schools, &[]);
            });
        }
        let title = resolve_string("custom_url_entry");
        let output = run_frame_capture(&ctx, 480.0, 600.0, vec![], |ui| {
            show_school_select(ui, &s, style, &mut state, &schools, &[]);
        });
        let title_pos =
            find_text_pos(&output.shapes, &title).expect("应能找到入口标题, 定位点击坐标");
        let click = egui::pos2(title_pos.x + 2.0, title_pos.y + 2.0);

        let press_action = run_frame_action(&ctx, 480.0, 600.0, vec![press_at(click)], |ui| {
            show_school_select(ui, &s, style, &mut state, &schools, &[])
        });
        assert!(press_action.is_none(), "按下那一帧不应产生选中动作");
        let action = run_frame_action(&ctx, 480.0, 600.0, vec![release_at(click)], |ui| {
            show_school_select(ui, &s, style, &mut state, &schools, &[])
        });
        assert!(action.is_none(), "点击自定义教务链接入口不应产生选中动作");

        // 再画两帧(第一帧消费 focus_search 请求焦点, 第二帧确认聚焦已
        // 生效), 然后发 Event::Text, 应写进 state.query。
        for _ in 0..2 {
            run_frame(&ctx, 480.0, 600.0, vec![], |ui| {
                show_school_select(ui, &s, style, &mut state, &schools, &[]);
            });
        }
        run_frame(
            &ctx,
            480.0,
            600.0,
            vec![egui::Event::Text("z".to_string())],
            |ui| {
                show_school_select(ui, &s, style, &mut state, &schools, &[]);
            },
        );
        assert_eq!(
            state.query, "z",
            "点击入口后搜索框应获得焦点, 发 Event::Text 应能写进 query"
        );
    }

    #[test]
    fn classic_school_row_name_and_url_lines_touch_with_no_gap() {
        // 经典主题下一所有网址的学校(无徽章, 简化为单纯测两行文字间距):
        // 校名(第一行)与协议·网址(第二行)之间不应再带 egui 默认纵向
        // item_spacing, 发丝线也应紧贴行底(用网址文字矩形的底边 + 行下
        // 内边距 ROW_PAD_V 14.0 还原出行交互矩形的理论下边, 与发丝线
        // 顶边比较; 两行文字高度合计大于 36 见方图标盒, 不能再用图标
        // 盒底边估算)。
        let s = scheme();
        let sc = school("aaurl", "有网址大学", "https://x.example");
        let ctx = egui::Context::default();

        // 画两帧让字体/布局状态稳定, 再捕获第三帧的形状。
        for _ in 0..2 {
            run_frame(&ctx, 480.0, 200.0, vec![], |ui| {
                show_classic_school_row(ui, &s, &sc, true);
            });
        }
        let output = run_frame_capture(&ctx, 480.0, 200.0, vec![], |ui| {
            show_classic_school_row(ui, &s, &sc, true);
        });

        let name_rect =
            find_text_rect(&output.shapes, &sc.name).expect("应能找到校名文字, 取其矩形");
        let url_text =
            find_text_containing(&output.shapes, "x.example").expect("应能找到网址文字内容");
        let url_rect = find_text_rect(&output.shapes, &url_text).expect("应能找到网址文字矩形");
        assert!(
            (url_rect.top() - name_rect.bottom()).abs() < 0.5,
            "网址文字顶边应贴合校名文字底边(误差 0.5 内): name_bottom={}, url_top={}",
            name_rect.bottom(),
            url_rect.top()
        );

        // 这所学校两行文字(校名 24 加协议·网址 16)合计 40, 比 36 见方
        // 图标盒更高, 行内容区的高度由文字决定而非图标盒, 所以行交互矩
        // 形的理论下边要用网址文字矩形的底边(两行文字里更靠下的一行)
        // 加行下内边距 ROW_PAD_V(14.0, 对位 `show_classic_school_row`
        // 内同名常量)来还原, 不能再假定与图标盒等高。
        const ROW_PAD_V: f32 = 14.0;
        let expected_row_bottom = url_rect.bottom() + ROW_PAD_V;

        let divider_rect = find_rect_with_fill_rect(
            &output.shapes,
            with_alpha(s.outline_variant, alpha::HAIRLINE),
        )
        .expect("应能找到行下发丝线矩形");
        assert!(
            (divider_rect.top() - expected_row_bottom).abs() < 0.5,
            "发丝线顶边应等于行交互矩形底边(误差 0.5 内): row_bottom={}, divider_top={}",
            expected_row_bottom,
            divider_rect.top()
        );
    }

    #[test]
    fn url_outside_catalog_shows_direct_login_with_auto_detect_and_selects_custom_entry() {
        let s = scheme();
        let style = SettingsStyle::resolve(false, false);
        let schools = five_section_schools();
        let ctx = egui::Context::default();
        let mut state = SchoolSelectState::new();
        state.query = "https://totally-unknown-xyz.example.org".to_string();

        // 点击前先空画两帧。
        for _ in 0..2 {
            run_frame(&ctx, 480.0, 600.0, vec![], |ui| {
                show_school_select(ui, &s, style, &mut state, &schools, &[]);
            });
        }
        let title = resolve_string("url_direct_login");
        let auto_detect = resolve_string("url_auto_detect");
        let output = run_frame_capture(&ctx, 480.0, 600.0, vec![], |ui| {
            show_school_select(ui, &s, style, &mut state, &schools, &[]);
        });
        assert!(
            find_text_pos(&output.shapes, &title).is_some(),
            "目录外网址应能找到网址直连标题"
        );
        assert!(
            find_text_pos(&output.shapes, &auto_detect).is_some(),
            "未命中协议/目录条目时应显示自动检测文案"
        );

        let title_pos =
            find_text_pos(&output.shapes, &title).expect("应能找到网址直连标题, 定位点击坐标");
        let click = egui::pos2(title_pos.x + 2.0, title_pos.y + 2.0);
        let press_action = run_frame_action(&ctx, 480.0, 600.0, vec![press_at(click)], |ui| {
            show_school_select(ui, &s, style, &mut state, &schools, &[])
        });
        assert!(
            press_action.is_none(),
            "按下那一帧不应产生动作: {press_action:?}"
        );
        let action = run_frame_action(&ctx, 480.0, 600.0, vec![release_at(click)], |ui| {
            show_school_select(ui, &s, style, &mut state, &schools, &[])
        });
        match action {
            Some(SchoolSelectAction::SchoolSelected(selected)) => {
                assert_eq!(selected.name, "自定义教务");
                assert_eq!(selected.url, "https://totally-unknown-xyz.example.org");
            }
            other => panic!("点击网址直连行应返回自定义教务条目, 网址为补全后的值: {other:?}"),
        }
    }

    #[test]
    fn url_direct_row_title_truncates_instead_of_overflowing_row() {
        const ROW_PAD_H: f32 = 4.0;
        const ICON_BOX: f32 = 36.0;
        const ICON_GAP: f32 = 12.0;
        let s = scheme();
        // 很长的网址: 行很窄时标题("直接用此 URL 登录")本身也要跟着截断,
        // 不能像 layout_no_wrap 那样直接画出行内容区右边。只画
        // show_classic_url_direct_row 这一行, 不经过整页选校页, 避免
        // 页内更宽的控件把窗口撑宽、使这一行拿到的可用宽度失真。
        let url =
            "https://totally-unknown-xyz-with-a-very-long-hostname-for-this-test.example.org/path";
        let ctx = egui::Context::default();

        let total_width = 120.0;
        for _ in 0..2 {
            run_frame(&ctx, total_width, 600.0, vec![], |ui| {
                show_classic_url_direct_row(ui, &s, url, None, None);
            });
        }
        let title = resolve_string("url_direct_login");
        let mut max_rect = Rect::NOTHING;
        let output = run_frame_capture(&ctx, total_width, 600.0, vec![], |ui| {
            max_rect = ui.max_rect();
            show_classic_url_direct_row(ui, &s, url, None, None);
        });
        let content_right = max_rect.right() - ROW_PAD_H;
        let title_left = max_rect.left() + ROW_PAD_H + ICON_BOX + ICON_GAP;
        let title_rect = find_text_rect(&output.shapes, &title).expect("应能找到网址直连标题");
        assert!(
            title_rect.right() <= content_right + 0.5,
            "标题文字右边({})不应超出行内容区右边({content_right})",
            title_rect.right()
        );
        assert!(
            (title_rect.left() - title_left).abs() <= 1.0,
            "标题文字左边({})应等于行内容区左边加图标宽加间距({title_left})",
            title_rect.left()
        );
        let url_rect = find_text_rect(&output.shapes, url).expect("应能找到网址直连行的网址文字");
        assert!(
            url_rect.right() <= content_right + 0.5,
            "网址文字右边({})不应超出行内容区右边({content_right})",
            url_rect.right()
        );
    }

    #[test]
    fn url_matching_catalog_school_shows_matched_name_and_selects_that_entry() {
        let s = scheme();
        let style = SettingsStyle::resolve(false, false);
        let schools = vec![
            school("aacaa", "A1大学", "https://a1.example"),
            school("bbcbb", "B1大学", "https://b1.example"),
        ];
        let ctx = egui::Context::default();
        let mut state = SchoolSelectState::new();
        state.query = "https://a1.example".to_string();

        for _ in 0..2 {
            run_frame(&ctx, 480.0, 600.0, vec![], |ui| {
                show_school_select(ui, &s, style, &mut state, &schools, &[]);
            });
        }
        let match_text = resolve_string("url_match_school")
            .replace("%1$s", "A1大学")
            .replace("%s", "A1大学");
        let output = run_frame_capture(&ctx, 480.0, 600.0, vec![], |ui| {
            show_school_select(ui, &s, style, &mut state, &schools, &[]);
        });
        assert!(
            find_text_pos(&output.shapes, &match_text).is_some(),
            "命中目录条目应显示匹配学校文案: {match_text:?}"
        );

        let title = resolve_string("url_direct_login");
        let title_pos =
            find_text_pos(&output.shapes, &title).expect("应能找到网址直连标题, 定位点击坐标");
        let click = egui::pos2(title_pos.x + 2.0, title_pos.y + 2.0);
        let press_action = run_frame_action(&ctx, 480.0, 600.0, vec![press_at(click)], |ui| {
            show_school_select(ui, &s, style, &mut state, &schools, &[])
        });
        assert!(
            press_action.is_none(),
            "按下那一帧不应产生动作: {press_action:?}"
        );
        let action = run_frame_action(&ctx, 480.0, 600.0, vec![release_at(click)], |ui| {
            show_school_select(ui, &s, style, &mut state, &schools, &[])
        });
        match action {
            Some(SchoolSelectAction::SchoolSelected(selected)) => {
                assert_eq!(selected.name, "A1大学")
            }
            other => panic!("点击网址直连行应返回命中的目录条目: {other:?}"),
        }
    }

    #[test]
    fn shared_url_between_two_schools_shows_both_rows_and_second_row_selects_second_school() {
        let s = scheme();
        let style = SettingsStyle::resolve(false, false);
        let schools = vec![
            school("aacaa", "A1大学", "https://shared.example"),
            school("bbcbb", "B1大学", "https://shared.example"),
        ];
        let ctx = egui::Context::default();
        let mut state = SchoolSelectState::new();
        state.query = "https://shared.example".to_string();

        for _ in 0..2 {
            run_frame(&ctx, 480.0, 600.0, vec![], |ui| {
                show_school_select(ui, &s, style, &mut state, &schools, &[]);
            });
        }
        let output = run_frame_capture(&ctx, 480.0, 600.0, vec![], |ui| {
            show_school_select(ui, &s, style, &mut state, &schools, &[]);
        });
        let a1 = find_text_pos(&output.shapes, "A1大学").expect("应能找到 A1大学 行");
        let b1 = find_text_pos(&output.shapes, "B1大学").expect("应能找到 B1大学 行");
        assert!(b1.y > a1.y, "两行应竖排, B1大学 应在 A1大学 下方");

        let click = egui::pos2(b1.x + 2.0, b1.y + 2.0);
        let press_action = run_frame_action(&ctx, 480.0, 600.0, vec![press_at(click)], |ui| {
            show_school_select(ui, &s, style, &mut state, &schools, &[])
        });
        assert!(
            press_action.is_none(),
            "按下那一帧不应产生动作: {press_action:?}"
        );
        let action = run_frame_action(&ctx, 480.0, 600.0, vec![release_at(click)], |ui| {
            show_school_select(ui, &s, style, &mut state, &schools, &[])
        });
        match action {
            Some(SchoolSelectAction::SchoolSelected(selected)) => {
                assert_eq!(selected.name, "B1大学")
            }
            other => panic!("点击第二行应返回第二所学校: {other:?}"),
        }
    }

    #[test]
    fn url_with_empty_filtered_results_hides_custom_url_entry_row() {
        let s = scheme();
        let style = SettingsStyle::resolve(false, false);
        let schools = vec![school("aacaa", "A1大学", "https://a1.example")];
        let ctx = egui::Context::default();
        let mut state = SchoolSelectState::new();
        state.query = "https://totally-unknown-xyz.example.org".to_string();

        for _ in 0..2 {
            run_frame(&ctx, 480.0, 600.0, vec![], |ui| {
                show_school_select(ui, &s, style, &mut state, &schools, &[]);
            });
        }
        let output = run_frame_capture(&ctx, 480.0, 600.0, vec![], |ui| {
            show_school_select(ui, &s, style, &mut state, &schools, &[]);
        });
        let custom_entry_title = resolve_string("custom_url_entry");
        assert!(
            find_text_pos(&output.shapes, &custom_entry_title).is_none(),
            "是网址且过滤结果为空时不应再画自定义教务链接入口行"
        );
    }

    #[test]
    fn plain_query_with_no_matches_still_shows_empty_state() {
        let s = scheme();
        let style = SettingsStyle::resolve(false, false);
        let schools = five_section_schools();
        let ctx = egui::Context::default();
        let mut state = SchoolSelectState::new();
        state.query = "zzznomatch".to_string();

        for _ in 0..2 {
            run_frame(&ctx, 480.0, 600.0, vec![], |ui| {
                show_school_select(ui, &s, style, &mut state, &schools, &[]);
            });
        }
        let output = run_frame_capture(&ctx, 480.0, 600.0, vec![], |ui| {
            show_school_select(ui, &s, style, &mut state, &schools, &[]);
        });
        let empty_text = resolve_string("no_school_found");
        assert!(
            find_text_pos(&output.shapes, &empty_text).is_some(),
            "普通无结果搜索(非网址)应仍显示空态文案"
        );
    }

    #[test]
    fn count_row_right_text_stays_within_narrow_viewport() {
        let s = scheme();
        let style = SettingsStyle::resolve(false, false);
        let schools = five_section_schools();
        let ctx = egui::Context::default();
        let mut state = SchoolSelectState::new();
        state.query = "A1".to_string();
        const WIDTH: f32 = 320.0;

        for _ in 0..2 {
            run_frame(&ctx, WIDTH, 600.0, vec![], |ui| {
                show_school_select(ui, &s, style, &mut state, &schools, &[]);
            });
        }
        let output = run_frame_capture(&ctx, WIDTH, 600.0, vec![], |ui| {
            show_school_select(ui, &s, style, &mut state, &schools, &[]);
        });
        let match_text = resolve_string("school_match_count").replace("%1$d", "1");
        let rect =
            find_text_rect(&output.shapes, &match_text).expect("窄窗口下也应能找到匹配数文字");
        assert!(
            rect.right() <= WIDTH + 0.5,
            "匹配数文字矩形右边不应超出可视宽度: right={}, width={WIDTH}",
            rect.right()
        );
    }
}
