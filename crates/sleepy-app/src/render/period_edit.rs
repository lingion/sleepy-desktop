//! 作息表编辑页(PeriodTableEditScreen.kt:95-513)绘制层。
//! 冻结基线 b356e2349。节次区复用 `TimeSlotEditor` 等价消费面
//! (render::manage::show_time_slot_editor, 与编辑课表页同款组件), 本页
//! period_options 传空 / selected_bind 传 None — 本页没有「作息表」第三
//! Tab(2026-09-20 用户拍板, aa23a443: 绑定只存在于课表→作息表单向)。
//!
//! 批次 10(parity-periods-editor)历史记录保留: G10-068/G10-069 判定 +
//! 折叠初值差异(:118 timeSlotsExpanded 默认 true, 与编辑课表页 :134 默认
//! false 不同源, 互不派生)。
//!
//! C09g 第 3 步接线完: 节次编辑(手动/自动两 Tab)、保存前预览
//! (`screens::manage::periods::{preview_scope_course_ids}` +
//! `sleepy_core::time_table::preview_period_table_change`)、删除三处的纯
//! 绘制/状态面在本文件; 仓库写入与弹窗 Modal 包裹留给 `route_seam::period_edit`
//! (main.rs 新增的 period_edit_* 方法持有 repo 访问权)。
//!
//! 分享(`PeriodTableShareSheet`, v1.0.56 T11)依赖平台级分享能力, 桌面尚无对应
//! 通道, 本批只保留 [`PeriodEditAction::Share`] 动作出口, 不绘制底部弹窗内容。
//!
//! C09g 第 4 步接线完: 复制(列表 `Copy(id)` 图标 + 本页复制图标共用本文件的
//! [`draw_period_copy_dialog`], 两处弹窗各自的 egui::Modal 包裹在
//! route_seam 侧); 命名撞名判定复用既有 [`check_period_copy_name`], 但本页
//! 门槛比安卓更严格(用户拍板): 去首尾空白后为空也不可点确认, 不止撞名。

use egui::Color32;
use sleepy_core::model::{PeriodTable, TimeTable};
use sleepy_core::prefs::store::UiStyle;
use sleepy_core::time_table::{PeriodTablePreview, PeriodValidationResult, TimeSlotRow};
use sleepy_jw::pipeline::smart_config::SmartPeriodConfig;

use crate::render::filled_text_field::{filled_text_field, FilledTextFieldOptions};
use crate::render::icons::{paint_icon, Icon, CODE_OUTLINED, STAR_OUTLINED};
use crate::render::manage::{
    paint_time_slots_header, show_period_preview, show_time_slot_editor, LIQUID_CARD_CORNER_DP,
};
use crate::render::settings::{CONTROL_GAP_DP, DESCRIPTION_GAP_DP};
use crate::render::strings::resolve_string;
use crate::screens::manage::edit_table::{EditTableForm, TimeSlotEditorUiState};
use crate::screens::manage::periods::{
    check_period_copy_name, period_back_decision, period_delete_dialog, period_preview_display,
    prepare_period_save, PeriodBackDecision, PeriodCopyCheck, PeriodDeleteDialog,
    PeriodPreviewDisplay, PeriodPreviewPending,
};
use crate::screens::mine::settings::layout::SettingsStyle;
use crate::theme::fonts::bold_family;
use crate::theme::metrics::REGULAR_BUTTON_HEIGHT_DP;
use crate::theme::palette::WakeUpColorScheme;
use crate::theme::shape::{corner_radius, ShapeToken};
use crate::theme::type_scale::{text_format, TypeToken};

/// 弹窗标题行; 与 `render/time_picker_field.rs` 等文件同款的模块内私有
/// 小工具(各弹窗文件各自一份, 不跨文件共享, 本仓库既有约定)。
fn styled_label(ui: &mut egui::Ui, text: &str, token: TypeToken, color: Color32) {
    let mut format = text_format(token);
    format.color = color;
    let job = egui::text::LayoutJob::single_section(text.to_string(), format);
    ui.add(egui::Label::new(job));
}

/// 整宽图标+文案按钮(SleepyGlassActionButton 默认内容 Row: Icon + Spacer(8dp) +
/// Text, 整体居中)。与 `render/manage.rs` 同款小工具, 各自一份(仓库既有约定,
/// 不跨文件共享)。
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

/// 卡形圆角单点(名称卡/节次卡共用, PeriodTableEditScreen.kt:215/243):
/// classic = extraLarge(28), LiquidGlass = FlClashGlassShape(26)。
fn period_edit_card_corner(style: UiStyle) -> f32 {
    match style {
        UiStyle::LiquidGlass => LIQUID_CARD_CORNER_DP,
        UiStyle::Classic => corner_radius(ShapeToken::ExtraLarge),
    }
}

/// 入口展示文案(标题/副标题, 分组标题归调用方按顺序插入)。文案走
/// `resolve_string`(五语言), 不再是硬编码中文字面量——`String` 而非
/// `&'static str`。与 `route_seam::export::ScheduleExportEntry` 共用
/// (金像截图批次迁移单点, 不留两份)。
pub struct EntryText {
    pub title: String,
    pub subtitle: String,
}

/// 作息表两项(G10-052 范围之外, 核心生成器已就位)。原在
/// `route_seam::export`, 金像截图批次迁到这里(lib 层): 分享面板
/// (`route_seam::period_edit`)与 `tests/golden` 都要从 bin-only 的
/// route_seam 之外调用同一份生产定义, 不许另画一份假的。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeriodTableExportEntry {
    /// :245-263 period_table_share_native_title/sub。
    NativeShare,
    /// :264-283 period_table_share_json_title/sub。
    Json,
}

impl PeriodTableExportEntry {
    pub const ORDER: [PeriodTableExportEntry; 2] = [
        PeriodTableExportEntry::NativeShare,
        PeriodTableExportEntry::Json,
    ];

    /// 条目图标(PeriodTableShareSheet.kt / ExportScreen.kt:249/266 同两项)。
    pub fn icon(self) -> &'static Icon {
        match self {
            PeriodTableExportEntry::NativeShare => &STAR_OUTLINED,
            PeriodTableExportEntry::Json => &CODE_OUTLINED,
        }
    }

    pub fn text(self) -> EntryText {
        let (title_key, subtitle_key) = match self {
            PeriodTableExportEntry::NativeShare => (
                "period_table_share_native_title",
                "period_table_share_native_sub",
            ),
            PeriodTableExportEntry::Json => (
                "period_table_share_json_title",
                "period_table_share_json_sub",
            ),
        };
        EntryText {
            title: resolve_string(title_key),
            subtitle: resolve_string(subtitle_key),
        }
    }
}

/// 条目分隔线(PeriodTableShareSheet.kt:78-82 `HorizontalDivider`/
/// `ExportGroup` 同款条目之间同一条线): 左右缩进 16, 粗 0.5, `outlineVariant`
/// 乘 `SleepyTheme.Alpha.hairline`(0.3, Theme.kt:384-389)。原在
/// `route_seam::export`, 金像截图批次迁到这里, 理由同 `PeriodTableExportEntry`。
pub fn paint_item_divider(ui: &mut egui::Ui, scheme: &WakeUpColorScheme) {
    const HAIRLINE_ALPHA: f32 = 0.3;
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 0.5), egui::Sense::hover());
    let rgba = scheme.outline_variant.to_srgba_unmultiplied();
    let color = egui::Color32::from_rgba_unmultiplied(
        rgba[0],
        rgba[1],
        rgba[2],
        (rgba[3] as f32 * HAIRLINE_ALPHA).round() as u8,
    );
    ui.painter()
        .rect_filled(rect.shrink2(egui::vec2(16.0, 0.0)), 0.0, color);
}

/// 条目行(ExportScreen.kt:583-630 `ExportItem`); 返回是否本帧被点击。原在
/// `route_seam::export`(`pub(super)`), 金像截图批次迁到这里(lib 层, 改
/// `pub`): `route_seam::export`/`route_seam::period_edit` 分享面板/
/// `tests/golden` 三处共用同一份生产绘制, 不许另画一份假的。
///
/// 经典: 左右内边距 16、上下 14、垂直居中; 前导 44x44 方块(圆角 medium)
/// `primaryContainer` 底、24dp `onPrimaryContainer` 图标; 图标到文字间距
/// `controlGap`(12, `SettingsLayout.controlGap`); 标题 `headingStyle`
/// (非 glasmio = titleSmall SemiBold, 本仓库映射到已有 Medium 字族的
/// `TypeToken::TitleSmall`)、说明 bodySmall onSurfaceVariant, 两行间距
/// `descriptionGap`(4, `SettingsLayout.descriptionGap`)。
/// 液态玻璃: 走 `SettingsPreferenceEntry` 对位——裸图标 23dp、强调色(本仓库
/// glasmio accent 未移植, 与 `settings.rs::mine_leading_box` 同口径 fallback
/// `primary`), 无底色方块; 本函数没有找到可以不画尾部 disclosure 箭头的既有
/// 组件可复用(`show_settings_list_row` 恒画箭头, `ExportItem` 没有), 因此
/// 两态几何都在本函数内手写, 不转发给那个组件。
pub fn paint_item_row(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: UiStyle,
    icon: &Icon,
    title: &str,
    subtitle: &str,
) -> bool {
    let mut clicked = false;
    egui::Frame::NONE
        .inner_margin(egui::Margin::symmetric(16, 14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = CONTROL_GAP_DP;
                match style {
                    UiStyle::Classic => {
                        let (box_rect, _) =
                            ui.allocate_exact_size(egui::vec2(44.0, 44.0), egui::Sense::hover());
                        ui.painter().rect_filled(
                            box_rect,
                            corner_radius(ShapeToken::Medium),
                            scheme.primary_container,
                        );
                        let icon_rect =
                            egui::Rect::from_center_size(box_rect.center(), egui::vec2(24.0, 24.0));
                        paint_icon(ui.painter(), icon, icon_rect, scheme.on_primary_container);
                    }
                    UiStyle::LiquidGlass => {
                        let (icon_rect, _) =
                            ui.allocate_exact_size(egui::vec2(23.0, 23.0), egui::Sense::hover());
                        paint_icon(ui.painter(), icon, icon_rect, scheme.primary);
                    }
                }
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = DESCRIPTION_GAP_DP;
                    styled_label(ui, title, TypeToken::TitleSmall, scheme.on_surface);
                    styled_label(
                        ui,
                        subtitle,
                        TypeToken::BodySmall,
                        scheme.on_surface_variant,
                    );
                });
            });
            let resp = ui.interact(
                ui.min_rect(),
                ui.scope_id().with(("export_item", title)),
                egui::Sense::click(),
            );
            if resp.clicked() {
                clicked = true;
            }
        });
    clicked
}

/// 页面状态(PeriodTableEditScreen.kt:106-135 remember 群)。
/// `time_slots_expanded` 默认 `true`(:118), 与编辑课表页的折叠默认 `false`
/// 语义不同, 两者互不共享初值(G10-069)。
/// 节次区复用编辑课表页同款 `EditTableForm`/`TimeSlotEditorUiState`
/// (C09g 第 3 步接线): 本页只用得上 `form.name`/`form.rows`/
/// `form.stored_config` 三个字段, `start_date`/`max_week_text`/
/// `baseline_*` 对作息表无意义, 恒留空。
#[derive(Debug, Clone, PartialEq)]
pub struct PeriodEditState {
    pub table: PeriodTable,
    pub form: EditTableForm,
    pub editor: TimeSlotEditorUiState,
    pub time_slots_expanded: bool,
    pub error: Option<String>,
    pub unsaved_new: bool,
    pub saving: bool,
    pub pending: PeriodPreviewPending<PeriodTablePreview>,
    pub show_delete_confirm: bool,
    pub show_copy_dialog: bool,
    pub copy_name: String,
    /// 分享面板(PeriodTableShareSheet.kt)开关: 页内弹出, 不再跳
    /// `Subpage::Export` 整页(C09g 第 5 步)。
    pub show_share_sheet: bool,
    /// 面板内点行后生成的待导出内容(两项选一); 面板不因此自动关闭。
    pub share_pending: Option<PendingShareExport>,
    /// 待导出文件的落盘路径输入框(复用 `route_seam::export` 同款流程)。
    pub share_pending_path: String,
    /// `share_pending_path` 最近一次被自动填入的值(C09g 第 6 步, 存错文件名
    /// 的根因修复单点, 与 `route_seam::export::ExportPageState.pending_path_auto`
    /// 同口径): 路径框仍等于这个值才算"没被手改", 换条目就整段替换成新默认
    /// 路径; 不等于(用户已手改)只换文件名, 保留目录。
    pub share_pending_path_auto: String,
    /// 上一次写入结果提示(成功/失败); 取消不设置本字段。
    pub share_status: Option<String>,
}

/// 分享面板待导出载荷(文件名+内容), 对位 `route_seam::export` 的
/// `PendingExport::File`; 本页两项(原生/JSON)恒是文件态, 不需要 `Text` 变体,
/// 单独开一个轻量结构体, 不引入对 route_seam 私有枚举的跨层依赖。
#[derive(Debug, Clone, PartialEq)]
pub struct PendingShareExport {
    pub file_name: String,
    pub content: String,
}

impl PeriodEditState {
    /// 以既有表进入编辑(:106-135); `unsaved_new`=true 对应"新建后直接进入"
    /// (管理页保证已存在于仓库, 本层不负责新建写库)。
    /// 智能配置从 `table.smart_config_json` 解码, 能 derive 当前行则原样
    /// 保留(issue#23 Task 4), 否则按行重推断; 不可推断留给调用方兜底
    /// (此处用最简默认: 总节数=行数下限 1, 起点取首行 start 或 08:00)。
    pub fn new(table: PeriodTable, rows: Vec<TimeSlotRow>, unsaved_new: bool) -> Self {
        let name = table.name.clone();
        let stored: Option<SmartPeriodConfig> = serde_json::from_str(&table.smart_config_json)
            .ok()
            .filter(|_| !table.smart_config_json.is_empty());
        let resolved =
            sleepy_jw::pipeline::smart_config::resolve_auto_period_config(&rows, stored.as_ref())
                .unwrap_or_else(|| SmartPeriodConfig {
                    total_periods: (rows.len() as i32).max(1),
                    start_time: rows
                        .first()
                        .map(|r| r.start.clone())
                        .filter(|s| !sleepy_core::format::kotlin_is_blank(s))
                        .unwrap_or_else(|| "08:00".to_owned()),
                    ..Default::default()
                });
        let form = EditTableForm {
            name,
            start_date: String::new(),
            max_week_text: String::new(),
            rows,
            stored_config: Some(resolved),
            baseline_time_json: String::new(),
            baseline_config_json: String::new(),
        };
        Self {
            table,
            form,
            editor: TimeSlotEditorUiState::default(),
            // :118 — 本页折叠默认展开, 与编辑课表页相反。
            time_slots_expanded: true,
            error: None,
            unsaved_new,
            saving: false,
            pending: PeriodPreviewPending {
                table: None,
                preview: None,
            },
            show_delete_confirm: false,
            show_copy_dialog: false,
            copy_name: String::new(),
            show_share_sheet: false,
            share_pending: None,
            share_pending_path: String::new(),
            share_pending_path_auto: String::new(),
            share_status: None,
        }
    }
}

/// 绘制面动作出口(:166-202、:299-328、:439-478、:488-513)。
/// 全部动作只登记意图, 写库/校验/预览计算仍走 `screens::manage::periods`
/// 已有的纯函数, 由接线批次(main.rs)消费。
#[derive(Debug, Clone, PartialEq)]
pub enum PeriodEditAction {
    Back,
    NameChanged(String),
    ToggleTimeSlots,
    RowsChanged(Vec<TimeSlotRow>),
    /// 保存按钮按下: 校验通过则产出待预览行(:299-328); 校验失败只设错误文案。
    RequestSave,
    ConfirmSave,
    CancelSave,
    RequestDelete,
    ConfirmDelete,
    CancelDelete,
    RequestCopy,
    ConfirmCopy,
    CancelCopy,
    /// 分享面板动作出口(v1.0.56 T11): 桌面暂无平台分享通道, 只登记意图。
    Share,
}

/// 整页绘制入口(main.rs 之外的消费面)。返回本帧产生的全部动作, 由调用方
/// (main.rs 的 `period_edit_*` 方法)按顺序应用到 [`PeriodEditState`] 与
/// 仓库副作用。节次区直接复用 `show_time_slot_editor`(写回 `state.form`
/// 内部完成, 本函数不用再单独产出 `RowsChanged`)。
pub fn draw_period_edit_page(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: UiStyle,
    state: &mut PeriodEditState,
) -> Vec<PeriodEditAction> {
    let mut actions = Vec::new();
    let card_corner = period_edit_card_corner(style);
    let glass = style == UiStyle::LiquidGlass;

    // 页边距(SettingsLayout.pageInset=16); 页底 28(PeriodTableEditScreen.kt
    // contentPadding bottom = padding.calculateBottomPadding() + 28.dp)。
    egui::Frame::new()
        .inner_margin(egui::Margin {
            left: 16,
            right: 16,
            top: 16,
            bottom: 28,
        })
        .show(ui, |ui| {
            // 卡片间距(SettingsLayout.cardGap=12)。
            ui.spacing_mut().item_spacing.y = 12.0;

            // 名称卡(:215-234): surfaceContainer 底, 圆角同节次卡,
            // 内容用 filled_text_field(安卓 TextField 对位)。
            egui::Frame::new()
                .fill(scheme.surface_container)
                .corner_radius(card_corner)
                .inner_margin(egui::Margin::same(16))
                .show(ui, |ui| {
                    let name_label = resolve_string("period_table_name_label");
                    let mut name = state.form.name.clone();
                    let field = filled_text_field(
                        ui,
                        scheme,
                        &mut name,
                        FilledTextFieldOptions {
                            label: Some(&name_label),
                            ..Default::default()
                        },
                    );
                    if field.text.changed() {
                        actions.push(PeriodEditAction::NameChanged(name));
                    }
                });

            // 节次折叠卡(:237-285, 安卓 PeriodTableEditScreen.kt:231-262 整宽
            // 卡片 + AccordionHeader): 整宽, 外层/头部零内边距(头部内边距随
            // `paint_time_slots_header` 自带, 与编辑课表页 render/manage.rs
            // 约 1935-2030 行同款组件, 整行命中 + 箭头均复用, 不复制一份)。
            egui::Frame::new()
                .fill(scheme.surface_container)
                .corner_radius(card_corner)
                .inner_margin(egui::Margin::ZERO)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    if paint_time_slots_header(
                        ui,
                        scheme,
                        glass,
                        state.form.rows.len(),
                        state.time_slots_expanded,
                    ) {
                        actions.push(PeriodEditAction::ToggleTimeSlots);
                    }
                    if state.time_slots_expanded {
                        egui::Frame::new()
                            .inner_margin(egui::Margin {
                                left: 16,
                                right: 16,
                                top: 0,
                                bottom: 16,
                            })
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                // period_options 传空 + selected_bind 传 None: 本页没有
                                // 「作息表」第三 Tab(2026-09-20 用户拍板), 只剩手动/自动两项。
                                // 组件内部直接写回 state.form(行/智能配置), 产出的
                                // SelectPeriodBind 动作在本页不可能出现, 原样丢弃。
                                let _ = show_time_slot_editor(
                                    ui,
                                    scheme,
                                    &mut state.form,
                                    &mut state.editor,
                                    &[],
                                    None,
                                );
                            });
                    }
                });

            if let Some(msg) = &state.error {
                ui.colored_label(scheme.error, msg.clone());
            }

            // 保存(:299-328): 带对勾图标, 安卓文案复用 edit_table_save。
            let check_icon = if glass {
                &crate::render::icons::CHECK_ROUNDED
            } else {
                &crate::render::icons::CHECK_OUTLINED
            };
            if icon_label_button(
                ui,
                check_icon,
                18.0,
                &resolve_string("edit_table_save"),
                scheme.primary,
                scheme.on_primary,
                corner_radius(ShapeToken::Large),
            )
            .clicked()
            {
                actions.push(PeriodEditAction::RequestSave);
            }

            // 删除(:341-349, 新建未保存不显示): 带垃圾桶图标,
            // errorContainer 底、onErrorContainer 字/图标。
            if !state.unsaved_new {
                let delete_icon = if glass {
                    &crate::render::icons::DELETE_ROUNDED
                } else {
                    &crate::render::icons::DELETE_OUTLINED
                };
                if icon_label_button(
                    ui,
                    delete_icon,
                    18.0,
                    &resolve_string("period_table_delete_confirm"),
                    scheme.error_container,
                    scheme.on_error_container,
                    corner_radius(ShapeToken::Large),
                )
                .clicked()
                {
                    actions.push(PeriodEditAction::RequestDelete);
                }
            }
        });

    actions
}

/// 保存预览弹窗绘制(:366-436); 展示面沿用既有 [`period_preview_display`]。
/// 调用方(route_seam::period_edit)负责套 `egui::Modal` 遮罩/居中/宽度限制,
/// 本函数只画弹窗内容与确认/取消两个按钮, 不关心外层承载。
pub fn draw_period_preview_dialog(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    bound_count: usize,
    preview: &PeriodTablePreview,
) -> Option<PeriodEditAction> {
    let display: PeriodPreviewDisplay = period_preview_display(bound_count, preview);
    let mut action = None;
    egui::Frame::new().show(ui, |ui| {
        show_period_preview(ui, scheme, &display);
        ui.horizontal(|ui| {
            if ui
                .button(resolve_string("period_table_preview_confirm"))
                .clicked()
            {
                action = Some(PeriodEditAction::ConfirmSave);
            }
            if ui.button(resolve_string("cancel")).clicked() {
                action = Some(PeriodEditAction::CancelSave);
            }
        });
    });
    action
}

/// 删除确认弹窗绘制(:439-478); 展示面沿用既有 [`period_delete_dialog`]。
/// 承载同上, 调用方负责 Modal 包裹。
pub fn draw_period_delete_dialog(
    ui: &mut egui::Ui,
    source: &PeriodTable,
    tables: &[sleepy_core::model::TimeTable],
    unsaved_new: bool,
) -> Option<PeriodEditAction> {
    let dialog: Option<PeriodDeleteDialog> = period_delete_dialog(source, tables, unsaved_new);
    let dialog = dialog?;
    let mut action = None;
    egui::Frame::new().show(ui, |ui| {
        ui.label(&dialog.body);
        if let Some(hint) = &dialog.bound_hint {
            ui.label(hint);
        }
        ui.horizontal(|ui| {
            if ui.button(resolve_string("delete")).clicked() {
                action = Some(PeriodEditAction::ConfirmDelete);
            }
            if ui.button(resolve_string("cancel")).clicked() {
                action = Some(PeriodEditAction::CancelDelete);
            }
        });
    });
    action
}

/// 复制命名弹窗绘制(CopyNameDialog 对位, 编辑页 :488-513 / 列表页
/// PeriodTablesScreen.kt:228-250, 两处共用本函数, 调用方负责套
/// `egui::Modal` 遮罩/居中/宽度限制)。撞名校验复用既有
/// [`check_period_copy_name`]; 本页门槛比安卓更严格(用户拍板):
/// 去首尾空白后为空也不可点确认, 不止撞名——撞名才显示提示文案,
/// 空白不额外提示(静默禁用)。落库前的"再查一次"在
/// `screens::manage::periods::confirm_period_copy` 里, 不在绘制层重复。
pub fn draw_period_copy_dialog(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    name: &mut String,
    source: &PeriodTable,
    tables: &[TimeTable],
    periods: &[PeriodTable],
) -> Option<PeriodEditAction> {
    let mut action = None;
    egui::Frame::new().show(ui, |ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 12.0;
            styled_label(
                ui,
                &resolve_string("period_table_copy_dialog_title"),
                TypeToken::TitleMedium,
                scheme.on_surface,
            );
            let candidate = sleepy_core::format::kotlin_trim(name).to_string();
            let blank = sleepy_core::format::kotlin_is_blank(&candidate);
            let taken = !blank
                && matches!(
                    check_period_copy_name(&candidate, tables, periods, source),
                    PeriodCopyCheck::NameTaken
                );
            let name_label = resolve_string("period_table_name_label");
            let taken_text = resolve_string("period_table_name_taken");
            filled_text_field(
                ui,
                scheme,
                name,
                FilledTextFieldOptions {
                    label: Some(&name_label),
                    error: taken,
                    supporting_text: if taken { Some(&taken_text) } else { None },
                    ..Default::default()
                },
            );
            ui.horizontal(|ui| {
                let enabled = !blank && !taken;
                if ui
                    .add_enabled(enabled, egui::Button::new(resolve_string("ok")))
                    .clicked()
                {
                    action = Some(PeriodEditAction::ConfirmCopy);
                }
                if ui.button(resolve_string("cancel")).clicked() {
                    action = Some(PeriodEditAction::CancelCopy);
                }
            });
        });
    });
    action
}

/// 返回决策绘制前置消费(:156-165); 纯函数沿用既有 [`period_back_decision`],
/// 本函数只是把动作面接到 [`PeriodEditAction::Back`]。
pub fn period_back_action(unsaved_new: bool, has_discard_pending: bool) -> PeriodBackDecision {
    period_back_decision(unsaved_new, has_discard_pending)
}

/// Complete overlay entry points for the period route. Replace the route's
/// outer Modal with these functions in the glass branch; classic content APIs
/// above retain their geometry and behavior.
fn glass_period_alert(
    ctx: &egui::Context,
    scheme: &WakeUpColorScheme,
    theme: crate::render::dialog_shell::DialogTheme,
    id: egui::Id,
    title_key: &str,
    body: impl FnOnce(&mut egui::Ui) -> bool,
    confirm_key: &str,
    destructive: bool,
    confirm: PeriodEditAction,
    cancel: PeriodEditAction,
) -> Option<PeriodEditAction> {
    use crate::render::dialog_actions::{
        show_glass_dialog_actions, DialogActionChoice, DialogActionSpec,
    };
    let (response, action) = crate::render::dialog_shell::themed_dialog(
        ctx,
        scheme,
        theme,
        id,
        &resolve_string(title_key),
        |ui, _| body(ui),
        |ui, width, enabled| {
            show_glass_dialog_actions(
                ui,
                scheme,
                &DialogActionSpec {
                    dismiss: Some(&resolve_string("cancel")),
                    third: None,
                    confirm: &resolve_string(confirm_key),
                    destructive,
                    third_destructive: false,
                },
                width,
                enabled,
            )
            .map(|choice| match choice {
                DialogActionChoice::Confirm => confirm,
                DialogActionChoice::Dismiss | DialogActionChoice::Third => cancel.clone(),
            })
        },
    );
    action.or_else(|| crate::render::dialog_shell::dismiss_requested(&response).then_some(cancel))
}

pub fn show_glass_period_preview_dialog(
    ctx: &egui::Context,
    scheme: &WakeUpColorScheme,
    theme: crate::render::dialog_shell::DialogTheme,
    id: egui::Id,
    bound_count: usize,
    preview: &PeriodTablePreview,
) -> Option<PeriodEditAction> {
    let display = period_preview_display(bound_count, preview);
    glass_period_alert(
        ctx,
        scheme,
        theme,
        id,
        "period_table_save_preview_title",
        |ui| {
            show_period_preview(ui, scheme, &display);
            true
        },
        "period_table_preview_confirm",
        false,
        PeriodEditAction::ConfirmSave,
        PeriodEditAction::CancelSave,
    )
}

pub fn show_glass_period_delete_dialog(
    ctx: &egui::Context,
    scheme: &WakeUpColorScheme,
    theme: crate::render::dialog_shell::DialogTheme,
    id: egui::Id,
    source: &PeriodTable,
    tables: &[TimeTable],
    unsaved_new: bool,
) -> Option<PeriodEditAction> {
    let dialog = period_delete_dialog(source, tables, unsaved_new)?;
    glass_period_alert(
        ctx,
        scheme,
        theme,
        id,
        "period_table_delete_confirm",
        |ui| {
            crate::render::dialog_shell::glass_body_label(
                ui,
                &dialog.body,
                scheme.on_surface_variant,
            );
            if let Some(hint) = &dialog.bound_hint {
                ui.add_space(8.0);
                crate::render::dialog_shell::glass_body_label(ui, hint, scheme.on_surface_variant);
            }
            true
        },
        "delete",
        true,
        PeriodEditAction::ConfirmDelete,
        PeriodEditAction::CancelDelete,
    )
}

pub fn show_glass_period_copy_dialog(
    ctx: &egui::Context,
    scheme: &WakeUpColorScheme,
    theme: crate::render::dialog_shell::DialogTheme,
    id: egui::Id,
    name: &mut String,
    source: &PeriodTable,
    tables: &[TimeTable],
    periods: &[PeriodTable],
) -> Option<PeriodEditAction> {
    glass_period_alert(
        ctx,
        scheme,
        theme,
        id,
        "period_table_copy_dialog_title",
        |ui| {
            let candidate = sleepy_core::format::kotlin_trim(name).to_string();
            let taken = !sleepy_core::format::kotlin_is_blank(&candidate)
                && matches!(
                    check_period_copy_name(&candidate, tables, periods, source),
                    PeriodCopyCheck::NameTaken
                );
            let label = resolve_string("period_table_name_label");
            let error = resolve_string("period_table_name_taken");
            filled_text_field(
                ui,
                scheme,
                name,
                FilledTextFieldOptions {
                    label: Some(&label),
                    error: taken,
                    supporting_text: taken.then_some(error.as_str()),
                    ..Default::default()
                },
            );
            let candidate = sleepy_core::format::kotlin_trim(name);
            !sleepy_core::format::kotlin_is_blank(candidate)
                && !matches!(
                    check_period_copy_name(candidate, tables, periods, source),
                    PeriodCopyCheck::NameTaken
                )
        },
        "ok",
        false,
        PeriodEditAction::ConfirmCopy,
        PeriodEditAction::CancelCopy,
    )
}

/// 保存按钮点击的前半段(:299-317): 校验失败只回填错误文案; 通过则产出待存行
/// 并交给调用方去算受影响课表预览(:319-326, 仓库读取留给接线批次)。
pub fn apply_request_save(state: &mut PeriodEditState) -> Option<PeriodTable> {
    match prepare_period_save(
        &state.table,
        &state.form.name,
        &state.form.rows,
        state.form.stored_config.as_ref(),
    ) {
        Ok(updated) => {
            state.error = None;
            Some(updated)
        }
        Err(validation) => {
            state.error = Some(validation_message(&validation));
            None
        }
    }
}

fn validation_message(validation: &PeriodValidationResult) -> String {
    match validation {
        PeriodValidationResult::Valid => String::new(),
        other => format!("{:?}", other),
    }
}

/// 分享面板内点击的动作出口。原在 `route_seam::period_edit`(私有), 金像
/// 截图批次迁到这里并改 `pub`: `route_seam::period_edit` 的
/// `paint_share_sheet_modal` 与 `tests/golden` 都要能拿到这个返回值——
/// 面板状态/写盘副作用仍在 route_seam 侧闭环, 本类型只是动作出口。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShareSheetAction {
    /// 点某一行(原生/JSON): 由 `route_seam::export::period_table_export_payload`
    /// 生成文件名+内容, 不自动关闭面板。
    Generate(PeriodTableExportEntry),
    /// "写入文件": 走 `route_seam::export::write_pending_export_file` 同一条路。
    Write,
    /// "取消": 只清待导出态, 不提示(用户取消不提示)。
    CancelPending,
}

/// 分享面板内容绘制(PeriodTableShareSheet.kt 对位, C09g 第 5 步; 金像截图
/// 批次迁到这里, 原在 `route_seam::period_edit`): 标题(titleMedium 半粗,
/// 左右 16 上下 12), 两行(复用 [`paint_item_row`]/
/// [`PeriodTableExportEntry::ORDER`]/`.icon()`, 之间一条 [`paint_item_divider`]),
/// 以及待导出态下的文件名/路径框/写入/取消(文案走 desktop_ 新增键/既有
/// `cancel` 键)。只画面板本身, 不画外层 `egui::Modal` 遮罩(那层留给
/// `route_seam::period_edit`, main.rs 持有的仓库/写盘副作用也在那层应用)。
pub fn draw_period_share_sheet(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: UiStyle,
    glass_host_present: bool,
    pending: &Option<PendingShareExport>,
    pending_path: &mut String,
    status: &Option<String>,
) -> Option<ShareSheetAction> {
    let mut action = None;
    let original_item_spacing_y = ui.spacing().item_spacing.y;
    ui.spacing_mut().item_spacing.y = 0.0;
    egui::Frame::NONE
        .inner_margin(egui::Margin::symmetric(16, 12))
        .show(ui, |ui| {
            let mut format = text_format(TypeToken::TitleMedium);
            format.font_id.family = bold_family();
            format.color = scheme.on_surface;
            let job = egui::text::LayoutJob::single_section(
                resolve_string("period_table_share_sheet_title"),
                format,
            );
            ui.add(egui::Label::new(job));
        });
    let settings_style = SettingsStyle::resolve(style == UiStyle::LiquidGlass, glass_host_present);
    for (idx, entry) in PeriodTableExportEntry::ORDER.into_iter().enumerate() {
        if idx > 0 {
            paint_item_divider(ui, scheme);
        }
        let text = entry.text();
        // 条目绘制复用课表分享面板(`render::sheets`)上一步改好的函数, 图标
        // 换传 `PeriodTableExportEntry::icon()`, 不另画一份。
        let clicked = if settings_style.is_glasmio() {
            crate::render::sheets::paint_share_entry_glasmio(
                ui,
                scheme,
                entry.icon(),
                idx,
                &text.title,
                &text.subtitle,
            )
        } else {
            crate::render::sheets::paint_share_entry_classic(
                ui,
                scheme,
                style,
                entry.icon(),
                idx,
                &text.title,
                &text.subtitle,
            )
        };
        if clicked {
            action = Some(ShareSheetAction::Generate(entry));
        }
    }
    ui.add_space(24.0); // 与课表分享面板(render/sheets.rs::show_share_sheet)同口径: 条目区底部 24。
                        // 桌面特有的待导出内容区(安卓无此区, 路径输入/写入/取消/状态提示);
                        // 左右内边距 16, 与条目区同一水平基线。
    egui::Frame::NONE
        .inner_margin(egui::Margin::symmetric(16, 0))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = original_item_spacing_y;
            if let Some(pending) = pending {
                egui::Frame::NONE
                    .fill(scheme.surface_container_high)
                    .corner_radius(12.0)
                    .inner_margin(egui::Margin::same(12))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        let generated_text = resolve_string("desktop_export_generated_file")
                            .replacen("%1$s", &pending.file_name, 1)
                            .replacen("%2$d", &pending.content.len().to_string(), 1);
                        ui.label(generated_text);
                        filled_text_field(
                            ui,
                            scheme,
                            pending_path,
                            FilledTextFieldOptions {
                                label: Some(&resolve_string("desktop_save_path")),
                                width: Some(360.0),
                                ..Default::default()
                            },
                        );
                        ui.horizontal(|ui| {
                            if ui
                                .button(resolve_string("desktop_export_write_file"))
                                .clicked()
                            {
                                action = Some(ShareSheetAction::Write);
                            }
                            if ui.button(resolve_string("cancel")).clicked() {
                                action = Some(ShareSheetAction::CancelPending);
                            }
                        });
                    });
                ui.add_space(8.0);
            }
            if let Some(status) = status {
                ui.label(status);
                ui.add_space(8.0);
            }
        });
    action
}

#[cfg(test)]
mod tests {
    use super::*;
    use sleepy_core::model::TimeTable;

    fn sample_table() -> PeriodTable {
        PeriodTable {
            id: 1,
            name: "作息表 A".into(),
            ..PeriodTable::default()
        }
    }

    fn sample_row(node: i32, start: &str, end: &str) -> TimeSlotRow {
        TimeSlotRow {
            node,
            start: start.into(),
            end: end.into(),
            edge_class: None,
        }
    }

    /// G10-069: 本页折叠默认展开为 true, 与编辑课表页默认收起不同。
    #[test]
    fn new_state_defaults_time_slots_expanded_true() {
        let state =
            PeriodEditState::new(sample_table(), vec![sample_row(1, "08:00", "08:45")], false);
        assert!(state.time_slots_expanded);
        assert_eq!(state.form.name, "作息表 A");
        assert!(!state.unsaved_new);
    }

    #[test]
    fn apply_request_save_rejects_invalid_rows_and_sets_error() {
        let mut state = PeriodEditState::new(sample_table(), vec![], false);
        let result = apply_request_save(&mut state);
        assert!(result.is_none());
        assert!(state.error.is_some());
    }

    #[test]
    fn apply_request_save_accepts_valid_rows_and_clears_error() {
        let mut state = PeriodEditState::new(
            sample_table(),
            vec![
                sample_row(1, "08:00", "08:45"),
                sample_row(2, "08:55", "09:40"),
            ],
            false,
        );
        state.error = Some("stale".into());
        let result = apply_request_save(&mut state);
        assert!(result.is_some());
        assert!(state.error.is_none());
    }

    /// 新建未保存表不显示删除键: period_delete_dialog 直接返回 None,
    /// 绘制层 draw_period_edit_page 据此跳过删除按钮(见非测试代码路径)。
    #[test]
    fn delete_dialog_hidden_for_unsaved_new() {
        let table = sample_table();
        let dialog = period_delete_dialog(&table, &[], true);
        assert!(dialog.is_none());
    }

    #[test]
    fn delete_dialog_reports_bound_hint_when_bound() {
        let table = sample_table();
        let bound = TimeTable {
            id: 10,
            period_table_id: Some(table.id),
            ..TimeTable::default()
        };
        let dialog = period_delete_dialog(&table, &[bound], false).expect("dialog visible");
        assert!(dialog.bound_hint.is_some());
    }

    /// 复制命名撞名校验直接委托既有纯函数, 不重复判定逻辑。
    #[test]
    fn copy_name_check_detects_name_taken() {
        let source = sample_table();
        let other = PeriodTable {
            id: 2,
            name: "作息表 B".into(),
            ..PeriodTable::default()
        };
        let result = check_period_copy_name("作息表 B", &[], &[other], &source);
        assert_eq!(result, PeriodCopyCheck::NameTaken);
    }

    /// 返回决策复用既有纯函数, 绘制层只接动作 —— 回归既有行为不变。
    #[test]
    fn back_action_matches_existing_decision_function() {
        let decision = period_back_action(true, true);
        assert!(decision.discard_unsaved);
        assert!(decision.only_if_unbound);
        assert!(!decision.close_after_cleanup);
    }

    /// C09g 第 3 步: 节次区改行后智能配置按 onRowsChange 规则重算
    /// (resolveAutoPeriodConfig 能 derive 当前行则直接保留原配置)。
    #[test]
    fn new_state_derives_smart_config_from_rows_when_possible() {
        let state = PeriodEditState::new(
            sample_table(),
            vec![
                sample_row(1, "08:00", "08:45"),
                sample_row(2, "08:55", "09:40"),
            ],
            false,
        );
        let config = state.form.stored_config.expect("应能派生智能配置");
        assert!(config.total_periods >= 2);
    }
}
