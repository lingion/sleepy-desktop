//! 批 9(parity-export-target): `ExportScreen.kt` 顶部目标卡 + 课表七项集合落地
//! (G10-050 整页外壳/空态/顶部目标卡/选择框, G10-051 课表七项集合与顺序)。
//! 基线冻结 b356e2349:
//! - :104-119 目标本地选择(exportTableId/exportPeriodTableId, 不污染全局
//!   selectedTableId); effectiveId = periodTable 选中时 null, 否则
//!   exportTableId ?: state.selectedTableId。
//! - :121-134 课程来源: 当前表直接用已观察 state.courses; 其它表在选中时
//!   现读一次 repository.getCourses(id)。
//! - :173-186 空态三条件同时成立(table==null && selectedPeriodTable==null
//!   && allPeriodTables.isEmpty())才显示 export_no_table。
//! - :186-243 顶部目标卡(经典/液态玻璃形态; Glasmio 分支本机不表达):
//!   标题取当前目标名, 副标题课表分支「N 门课程 · 开学 yyyy-MM-dd」,
//!   作息表分支「作息表 · N 节/天」。
//! - :286-394 settings_export_sharing 四项(网页链接/原生文件/分享文本/JSON);
//!   :396-447 settings_export_calendar_assistants 三项(日历导入/ICS/小爱)。
//! - :461-523 选择框(全部课表, 分隔线, 全部作息表; PickerRow 选中态)。
//!
//! 不在本批: G10-052(作息表导出两项的落盘通道, 核心生成器
//! `export_period_table_share_text`/`export_period_table_json` 已在
//! `sleepy-core` 就位, 本批只接读; 真正落盘/分享通道归 G10-055)、
//! G10-053(系统日历导入权限状态机, 按 MASTER_LEDGER_v2:251 有意不移植,
//! 入口文案保留但点击只提示改走 ICS)、G10-054(小爱课程表深链, 入口保留,
//! 点击提示待实现)。
//!
//! 入口与安卓一致：管理页“备份与导出”卡片打开 Subpage::Export，返回管理页。

use crate::{styled_label, ShellApp};
use sleepy_app::render::icons::{
    Icon, CALENDAR_MONTH_OUTLINED, CODE_OUTLINED, LINK_OUTLINED, SHARE_OUTLINED,
    SMART_TOY_OUTLINED, STAR_OUTLINED,
};
// `PeriodTableExportEntry`/`EntryText`/`paint_item_row`/`paint_item_divider` 迁到
// `render::period_edit`(金像截图批次, 需要纯绘制面脱离 bin-only 的 route_seam
// 才能从 tests/golden 外部调用), 本文件(ScheduleExportEntry 自己的七项仍留
// 这里)改成引用那边的单点, 不留重复定义。
use sleepy_app::render::period_edit::{paint_item_row, EntryText, PeriodTableExportEntry};
use sleepy_app::render::strings::{format_string, resolve_string};
use sleepy_app::screens::today::share::{
    share_file_name, share_payload, share_stamp, ShareError, ShareFormat, SharePayload,
};
use sleepy_app::theme::palette::WakeUpColorScheme;
use sleepy_app::theme::type_scale::TypeToken;
use sleepy_core::model::{Course, PeriodTable, TimeTable};
use sleepy_core::prefs::store::UiStyle;

#[cfg(test)]
#[path = "export_entry_tests.rs"]
mod entry_tests;

/// strings.xml:348。
const EXPORT_TITLE: &str = "export_title";
/// strings.xml:349。
const EXPORT_NO_TABLE: &str = "export_no_table";
/// strings.xml:350。
const EXPORT_PICK_TABLE: &str = "export_pick_table";
/// strings.xml:351。
const EXPORT_CURRENT_TABLE_BADGE: &str = "export_current_table_badge";
/// strings.xml:1004。
const PERIOD_TABLES_TITLE: &str = "period_tables_title";
/// strings.xml:1027 `%1$d 节/天`。
fn period_table_nodes_count(n: i32) -> String {
    format_string("period_table_nodes_count", &[&n.to_string()])
}
/// strings.xml:352 `%1$d 门课程`。
fn export_course_count(n: usize) -> String {
    format_string("export_course_count", &[&n.to_string()])
}
/// strings.xml:353 `开学 %1$s`。
fn export_start_date(date: &str) -> String {
    format_string("export_start_date", &[date])
}

/// settings_widget_misc.xml:8。
const SETTINGS_EXPORT_SHARING: &str = "settings_export_sharing";
/// settings_widget_misc.xml:9。
const SETTINGS_EXPORT_CALENDAR_ASSISTANTS: &str = "settings_export_calendar_assistants";

/// 课表七项(G10-051): 分享组四项 + 日历与助手组三项, 顺序为安卓源序。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScheduleExportEntry {
    /// :286-312 export_web_link_title/subtitle。
    WebLink,
    /// :313-345 settings_export_native_file_title/sub。
    NativeFile,
    /// :346-362 export_share_title/subtitle。
    ShareText,
    /// :363-378 export_json_title/subtitle。
    WakeUpJson,
    /// :396-421 calendar_import_title + subtitle/loading。
    CalendarImport,
    /// :422-436 export_ics_title/subtitle。
    Ics,
    /// :437-452 export_xiaoai_title/subtitle。
    Xiaoai,
}

impl ScheduleExportEntry {
    /// 顺序不变量(:286-447): 先分享组四项, 再日历与助手组三项。
    pub const ORDER: [ScheduleExportEntry; 7] = [
        ScheduleExportEntry::WebLink,
        ScheduleExportEntry::NativeFile,
        ScheduleExportEntry::ShareText,
        ScheduleExportEntry::WakeUpJson,
        ScheduleExportEntry::CalendarImport,
        ScheduleExportEntry::Ics,
        ScheduleExportEntry::Xiaoai,
    ];

    /// 分组标题(settingsSection 分段; 第一项前插入对应组标题)。
    pub fn group_title(self) -> Option<&'static str> {
        match self {
            ScheduleExportEntry::WebLink => Some(SETTINGS_EXPORT_SHARING),
            ScheduleExportEntry::CalendarImport => Some(SETTINGS_EXPORT_CALENDAR_ASSISTANTS),
            _ => None,
        }
    }

    /// 条目图标(ExportScreen.kt:248-438 逐项 Icons.Outlined.*)。
    pub fn icon(self) -> &'static Icon {
        match self {
            ScheduleExportEntry::WebLink => &LINK_OUTLINED,
            ScheduleExportEntry::NativeFile => &STAR_OUTLINED,
            ScheduleExportEntry::ShareText => &SHARE_OUTLINED,
            ScheduleExportEntry::WakeUpJson => &CODE_OUTLINED,
            ScheduleExportEntry::CalendarImport | ScheduleExportEntry::Ics => {
                &CALENDAR_MONTH_OUTLINED
            }
            ScheduleExportEntry::Xiaoai => &SMART_TOY_OUTLINED,
        }
    }

    /// 文案(strings.xml :242-370; calendar_import 副标题按加载态二态, 这里
    /// 取非加载稳态 calendar_import_subtitle, 加载态由调用方按需覆盖)——键名对位
    /// 安卓资源键, 五语言走 `resolve_string`。
    pub fn text(self) -> EntryText {
        let (title_key, subtitle_key) = match self {
            ScheduleExportEntry::WebLink => ("export_web_link_title", "export_web_link_subtitle"),
            ScheduleExportEntry::NativeFile => (
                "settings_export_native_file_title",
                "settings_export_native_file_sub",
            ),
            ScheduleExportEntry::ShareText => ("export_share_title", "export_share_subtitle"),
            ScheduleExportEntry::WakeUpJson => ("export_json_title", "export_json_subtitle"),
            ScheduleExportEntry::CalendarImport => {
                ("calendar_import_title", "calendar_import_subtitle")
            }
            ScheduleExportEntry::Ics => ("export_ics_title", "export_ics_subtitle"),
            ScheduleExportEntry::Xiaoai => ("export_xiaoai_title", "export_xiaoai_subtitle"),
        };
        EntryText {
            title: resolve_string(title_key),
            subtitle: resolve_string(subtitle_key),
        }
    }
}

/// 顶部目标卡当前目标(:104-119 effectiveId 决策的桌面对位)。
#[derive(Debug, Clone, PartialEq)]
pub enum ExportTarget {
    Schedule(TimeTable),
    PeriodTable(PeriodTable),
    None,
}

/// effectiveId 决策(:108): periodTable 选中时课表分支恒 null。
pub fn resolve_effective_table_id(
    export_table_id: Option<i64>,
    export_period_table_id: Option<i64>,
    selected_table_id: Option<i64>,
) -> Option<i64> {
    if export_period_table_id.is_some() {
        None
    } else {
        export_table_id.or(selected_table_id)
    }
}

/// 目标解析(:109-119 table/selectedPeriodTable)。
pub fn resolve_target(
    tables: &[TimeTable],
    period_tables: &[PeriodTable],
    effective_table_id: Option<i64>,
    export_period_table_id: Option<i64>,
    current_table: Option<&TimeTable>,
) -> ExportTarget {
    if let Some(pid) = export_period_table_id {
        if let Some(pt) = period_tables.iter().find(|p| p.id == pid) {
            return ExportTarget::PeriodTable(pt.clone());
        }
    }
    let table = effective_table_id
        .and_then(|id| tables.iter().find(|t| t.id == id))
        .or(current_table);
    match table {
        Some(t) => ExportTarget::Schedule(t.clone()),
        None => ExportTarget::None,
    }
}

/// 空态条件(:173): 课表与作息表均不存在。
pub fn is_empty_state(target: &ExportTarget, period_tables: &[PeriodTable]) -> bool {
    matches!(target, ExportTarget::None) && period_tables.is_empty()
}

/// 顶部目标卡副标题(:196-235)。
pub fn top_card_subtitle(target: &ExportTarget, courses_len: usize) -> String {
    match target {
        ExportTarget::PeriodTable(pt) => format!(
            "{} · {}",
            resolve_string(PERIOD_TABLES_TITLE),
            period_table_nodes_count(pt.nodes_per_day)
        ),
        ExportTarget::Schedule(t) => format!(
            "{} · {}",
            export_course_count(courses_len),
            export_start_date(&t.start_date)
        ),
        ExportTarget::None => String::new(),
    }
}

/// 顶部目标卡标题(:188/:213)。
pub fn top_card_title(target: &ExportTarget) -> &str {
    match target {
        ExportTarget::PeriodTable(pt) => &pt.name,
        ExportTarget::Schedule(t) => &t.name,
        ExportTarget::None => "",
    }
}

/// 会话态(egui 持久内存持有, 不写入 ShellApp, 对位 Compose 本地 remember)。
#[derive(Debug, Clone, Default, PartialEq)]
struct ExportPageState {
    export_table_id: Option<i64>,
    export_period_table_id: Option<i64>,
    show_picker: bool,
    /// 最近一次导出结果的只读展示(文本载荷直接展示可复制; 文件载荷展示
    /// 待写路径, 写盘通道归 G10-055, 本批仅提供路径输入+写入动作)。
    pending: Option<PendingExport>,
    pending_path: String,
    /// `pending_path` 最近一次被自动填入的值(C09g 第 6 步, 存错文件名的
    /// 根因修复): 路径框仍等于这个值才算"没被手改", 换条目就整段替换成新
    /// 默认路径; 不等于(用户已手改)就只换文件名, 保留目录。
    pending_path_auto: String,
    status: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
enum PendingExport {
    Text { content: String },
    File { file_name: String, content: String },
}

fn state_id() -> egui::Id {
    egui::Id::unique("route_seam_export_page_state")
}

fn load_state(ctx: &egui::Context) -> ExportPageState {
    ctx.data_mut(|d| {
        d.get_temp::<ExportPageState>(state_id())
            .unwrap_or_default()
    })
}

fn store_state(ctx: &egui::Context, state: ExportPageState) {
    ctx.data_mut(|d| d.insert_temp(state_id(), state));
}

pub(crate) fn paint(app: &mut ShellApp, ui: &mut egui::Ui, scheme: &WakeUpColorScheme) {
    let mut state = load_state(ui.ctx());

    let tables = app.pipeline.tables().to_vec();
    let period_tables = app.repo.get_all_period_tables();
    let selected_table_id = app.pipeline.selected_table_id();

    let effective_id = resolve_effective_table_id(
        state.export_table_id,
        state.export_period_table_id,
        selected_table_id,
    );
    let target = resolve_target(
        &tables,
        &period_tables,
        effective_id,
        state.export_period_table_id,
        app.pipeline.current_table(),
    );

    // :121-134 课程来源: 当前表用已观察数据, 其它表现读一次(无网络, 纯本地
    // 数据库读, 与 Compose 版 withContext(Dispatchers.IO) 效果等价)。
    let courses: Vec<Course> = match &target {
        ExportTarget::Schedule(t) => {
            if Some(t.id) == selected_table_id {
                app.pipeline.courses().to_vec()
            } else {
                app.repo.get_courses(t.id)
            }
        }
        _ => Vec::new(),
    };

    styled_label(
        ui,
        &resolve_string(EXPORT_TITLE),
        TypeToken::TitleMedium,
        scheme.on_surface,
    );
    ui.add_space(8.0);

    if is_empty_state(&target, &period_tables) {
        ui.vertical_centered(|ui| {
            ui.add_space(48.0);
            styled_label(
                ui,
                &resolve_string(EXPORT_NO_TABLE),
                TypeToken::BodyMedium,
                scheme.on_surface_variant,
            );
        });
        store_state(ui.ctx(), state);
        return;
    }

    // 顶部目标卡(:186-243 经典形态; 液态玻璃视觉差异本批不表达)。
    egui::Frame::NONE
        .fill(scheme.primary_container)
        .corner_radius(16.0)
        .inner_margin(egui::Margin::same(20))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                styled_label(
                    ui,
                    top_card_title(&target),
                    TypeToken::TitleMedium,
                    scheme.on_primary_container,
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(egui::Label::new("⌄").sense(egui::Sense::click()))
                        .on_hover_text(resolve_string(EXPORT_PICK_TABLE))
                        .clicked()
                    {
                        state.show_picker = true;
                    }
                });
            });
            ui.add_space(4.0);
            styled_label(
                ui,
                &top_card_subtitle(&target, courses.len()),
                TypeToken::BodyMedium,
                scheme.on_primary_container,
            );
        });
    if ui
        .interact(
            ui.min_rect(),
            ui.scope_id().with("export_top_card_click"),
            egui::Sense::click(),
        )
        .clicked()
    {
        state.show_picker = true;
    }

    ui.add_space(12.0);

    let ui_style = app.repo.prefs().get_ui_style();
    match &target {
        ExportTarget::PeriodTable(pt) => {
            paint_period_table_group(ui, scheme, ui_style, &mut state, pt, app.data_now());
        }
        ExportTarget::Schedule(table) => {
            paint_schedule_groups(ui, scheme, app, &mut state, table, &courses, &period_tables);
        }
        ExportTarget::None => {}
    }

    if let Some(status) = state.status.clone() {
        ui.add_space(8.0);
        styled_label(ui, &status, TypeToken::BodySmall, scheme.on_surface_variant);
    }

    if let Some(pending) = state.pending.clone() {
        paint_pending_export(ui, scheme, &mut state, &pending);
    }

    if state.show_picker {
        paint_table_picker(
            ui,
            scheme,
            &mut state,
            &tables,
            &period_tables,
            selected_table_id,
            effective_id,
        );
    }

    store_state(ui.ctx(), state);
}

fn paint_period_table_group(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    style: UiStyle,
    state: &mut ExportPageState,
    pt: &PeriodTable,
    now_local: chrono::NaiveDateTime,
) {
    egui::Frame::NONE
        .fill(scheme.surface_container)
        .corner_radius(16.0)
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            for (idx, entry) in PeriodTableExportEntry::ORDER.into_iter().enumerate() {
                if idx > 0 {
                    // 本页(ExportScreen.kt:248-280)经典/液态玻璃分支的
                    // `ExportGroup` 条目之间没有画分隔线(与
                    // `PeriodTableShareSheet.kt` 不同, 那里才是本批第二点要改
                    // 的对象), 维持既有 `ui.separator()`, 不套新样式。
                    ui.separator();
                }
                let text = entry.text();
                if paint_item_row(ui, scheme, style, entry.icon(), &text.title, &text.subtitle) {
                    let stamp = share_stamp(now_local);
                    let (file_name, content) = period_table_export_payload(entry, pt, &stamp);
                    set_pending_file(state, file_name, content);
                }
            }
        });
}

#[allow(clippy::too_many_arguments)]
fn paint_schedule_groups(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    app: &mut ShellApp,
    state: &mut ExportPageState,
    table: &TimeTable,
    courses: &[Course],
    period_tables: &[PeriodTable],
) {
    let now_local = app.data_now();
    let now_utc = chrono::Utc::now();
    let bound_period = table
        .period_table_id
        .and_then(|id| period_tables.iter().find(|p| p.id == id));
    let style = app.repo.prefs().get_ui_style();

    for entry in ScheduleExportEntry::ORDER {
        if let Some(title) = entry.group_title() {
            ui.add_space(4.0);
            styled_label(
                ui,
                &resolve_string(title),
                TypeToken::LabelSmall,
                scheme.on_surface_variant,
            );
            ui.add_space(4.0);
        }
        let text = entry.text();
        let clicked = paint_item_row(ui, scheme, style, entry.icon(), &text.title, &text.subtitle);
        if !clicked {
            continue;
        }
        match entry {
            ScheduleExportEntry::WebLink => {
                // ExportScreen.kt:295-314：整页带目标绑定作息，快捷面板不传。
                let target = table.hydrated_with(bound_period, now_local.date());
                let period =
                    bound_period.map(
                        |p| sleepy_core::format::native_exporter::PeriodTableExport {
                            id: p.id,
                            name: p.name.clone(),
                            nodes_per_day: p.nodes_per_day,
                            time_json: p.time_json.clone(),
                        },
                    );
                match sleepy_core::share::encode_schedule_link(
                    &target.name,
                    &target.start_date,
                    target.max_week,
                    target.nodes_per_day,
                    &target.time_json,
                    courses,
                    period.as_ref(),
                    sleepy_core::share::SHARE_LINK_BASE_URL,
                ) {
                    Ok(content) => {
                        state.pending = Some(PendingExport::Text { content });
                        state.status = None;
                    }
                    Err(err) => state.status = Some(err.to_string()),
                }
            }
            ScheduleExportEntry::NativeFile => {
                let content = sleepy_core::format::native_exporter::export_file(
                    &table.name,
                    &table.start_date,
                    table.max_week,
                    table.nodes_per_day,
                    &table.time_json,
                    courses,
                    bound_period
                        .map(
                            |p| sleepy_core::format::native_exporter::PeriodTableExport {
                                id: p.id,
                                name: p.name.clone(),
                                nodes_per_day: p.nodes_per_day,
                                time_json: p.time_json.clone(),
                            },
                        )
                        .as_ref(),
                    &table.import_source_json,
                    &table.jw_school_source_json,
                );
                let stamp = share_stamp(now_local);
                set_pending_file(
                    state,
                    share_file_name(&table.name, &stamp, "sleepy"),
                    content,
                );
                state.status = None;
            }
            ScheduleExportEntry::ShareText => {
                match share_payload(
                    ShareFormat::ShareText,
                    table,
                    courses,
                    &[],
                    now_local,
                    now_utc,
                    None,
                ) {
                    Ok(SharePayload::Text { content, .. }) => {
                        state.pending = Some(PendingExport::Text { content });
                        state.status = None;
                    }
                    Ok(SharePayload::File { .. }) => {}
                    Err(err) => state.status = Some(format_share_error(&err)),
                }
            }
            ScheduleExportEntry::WakeUpJson => {
                match share_payload(
                    ShareFormat::WakeUpJson,
                    table,
                    courses,
                    &[],
                    now_local,
                    now_utc,
                    None,
                ) {
                    Ok(SharePayload::File {
                        file_name, content, ..
                    }) => {
                        set_pending_file(state, file_name, content);
                        state.status = None;
                    }
                    Ok(SharePayload::Text { .. }) => {}
                    Err(err) => state.status = Some(format_share_error(&err)),
                }
            }
            ScheduleExportEntry::CalendarImport => {
                // G10-053: 有意不移植(MASTER_LEDGER_v2:251), 改走 ICS 导出。
                state.status = Some(
                    "桌面版不直接写入系统日历。请用下方「ICS 日历」导出，再用日历应用打开导入。"
                        .to_string(),
                );
            }
            ScheduleExportEntry::Ics => {
                // ExportScreen.kt:430：导出目标独立于主页当前课表。
                let transfers = app.repo.prefs_mut().get_holiday_transfers(table.id);
                match share_payload(
                    ShareFormat::Ics,
                    table,
                    courses,
                    &transfers,
                    now_local,
                    now_utc,
                    None,
                ) {
                    Ok(SharePayload::File {
                        file_name, content, ..
                    }) => {
                        set_pending_file(state, file_name, content);
                        state.status = None;
                    }
                    Ok(SharePayload::Text { .. }) => {}
                    Err(err) => state.status = Some(format_share_error(&err)),
                }
            }
            ScheduleExportEntry::Xiaoai => {
                // Android 的 voiceassist 接收宿主在桌面尚无等价接入；
                // 协议、现有外链接口的边界及未核实部分见 docs/export-entry.md。
                state.status = Some("小爱课程表需要手机上的小爱 App，桌面版暂不支持。可以用「分享文本」或「Sleepy 原生文件」把课表传到手机。".to_string());
            }
        }
    }
}

fn format_share_error(err: &ShareError) -> String {
    err.to_string()
}

/// 由条目生成待导出内容(作息表两项共用, C09g 第 5 步): 文件名走
/// `share_file_name`, 内容走 `sleepy_core::format::native_exporter` 对应
/// 导出器。本列表页的作息表导出组与编辑页分享面板
/// (`route_seam::period_edit`)共用本函数, 不各自一份。
pub(super) fn period_table_export_payload(
    entry: PeriodTableExportEntry,
    pt: &PeriodTable,
    stamp: &str,
) -> (String, String) {
    match entry {
        PeriodTableExportEntry::NativeShare => {
            let content = sleepy_core::format::native_exporter::export_period_table_share_text(pt);
            (share_file_name(&pt.name, stamp, "sleepy"), content)
        }
        PeriodTableExportEntry::Json => {
            let content = sleepy_core::format::native_exporter::export_period_table_json(pt);
            (share_file_name(&pt.name, stamp, "json"), content)
        }
    }
}

/// 待导出文件写入结果(成功/失败两态); 取消不经过本函数, 不产生提示
/// (与安卓 PeriodTableShareSheet 同口径: 面板不自动关闭, 用户主动取消零提示)。
pub(super) enum PendingExportWriteOutcome {
    Saved(String),
    Failed(String),
}

/// 处理待导出内容(落盘, C09g 第 5 步共用点): `paint_pending_export` 的
/// "写入文件"按钮与编辑页分享面板共用同一条写入路径, 提示文案口径一致。
pub(super) fn write_pending_export_file(path: &str, content: &str) -> PendingExportWriteOutcome {
    match write_export_file(path, content) {
        // 桌面落盘路径是用户可改的完整路径, 与安卓 export_saved_to 的
        // %1$s=文件名语义不同, 另开一个桌面键(desktop_export_saved_to,
        // %1$s=完整路径)。
        Ok(()) => PendingExportWriteOutcome::Saved(
            resolve_string("desktop_export_saved_to").replacen("%1$s", path, 1),
        ),
        Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => {
            PendingExportWriteOutcome::Failed(resolve_string("desktop_export_file_exists"))
        }
        // 复用安卓既有 export_failed 文案, 技术错误详情另起一行追加(桌面调试
        // 用, 安卓侧无此追加)。
        Err(err) => {
            PendingExportWriteOutcome::Failed(format!("{}：{err}", resolve_string("export_failed")))
        }
    }
}

fn paint_pending_export(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    state: &mut ExportPageState,
    pending: &PendingExport,
) {
    ui.add_space(8.0);
    egui::Frame::NONE
        .fill(scheme.surface_container_high)
        .corner_radius(12.0)
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            match pending {
                PendingExport::Text { content } => {
                    styled_label(
                        ui,
                        "导出内容(可全选复制)：",
                        TypeToken::BodySmall,
                        scheme.on_surface_variant,
                    );
                    let mut text = content.clone();
                    ui.add(
                        egui::TextEdit::multiline(&mut text)
                            .desired_rows(6)
                            .interactive(false),
                    );
                    if ui.button("关闭").clicked() {
                        state.pending = None;
                    }
                }
                PendingExport::File { file_name, content } => {
                    let generated_text = resolve_string("desktop_export_generated_file")
                        .replacen("%1$s", file_name, 1)
                        .replacen("%2$d", &content.len().to_string(), 1);
                    styled_label(
                        ui,
                        &generated_text,
                        TypeToken::BodySmall,
                        scheme.on_surface_variant,
                    );
                    sleepy_app::render::filled_text_field::filled_text_field(
                        ui,
                        scheme,
                        &mut state.pending_path,
                        sleepy_app::render::filled_text_field::FilledTextFieldOptions {
                            label: Some(&sleepy_app::render::strings::resolve_string(
                                "desktop_save_path",
                            )),
                            width: Some(360.0),
                            ..Default::default()
                        },
                    );
                    // 安全兜底: 正常流程下 `set_pending_file` 已经把路径填好,
                    // 这里只防万一(例如旧存档恢复的空路径)。
                    if state.pending_path.trim().is_empty() {
                        state.pending_path = default_save_path(file_name);
                        state.pending_path_auto = state.pending_path.clone();
                    }
                    ui.horizontal(|ui| {
                        if ui
                            .button(resolve_string("desktop_export_write_file"))
                            .clicked()
                        {
                            match write_pending_export_file(&state.pending_path, content) {
                                PendingExportWriteOutcome::Saved(msg) => {
                                    state.status = Some(msg);
                                    state.pending = None;
                                    state.pending_path.clear();
                                    state.pending_path_auto.clear();
                                }
                                PendingExportWriteOutcome::Failed(msg) => {
                                    state.status = Some(msg);
                                }
                            }
                        }
                        if ui.button(resolve_string("cancel")).clicked() {
                            state.pending = None;
                            state.pending_path.clear();
                            state.pending_path_auto.clear();
                        }
                    });
                }
            }
        });
}

/// export_saved_to(%1$s=文件名) 的桌面落盘默认路径(Downloads 目录对位)。
fn default_save_path(file_name: &str) -> String {
    let dir = dirs::download_dir()
        .filter(|p| p.is_dir())
        .or_else(dirs::home_dir)
        .unwrap_or_default();
    dir.join(file_name).display().to_string()
}

/// 路径框是否仍是"没被手改"的自动填值(含首次为空)——`refreshed_pending_path`
/// 与调用方是否该把算出的新值记成新的"自动填"基线共用同一条判据。`pub(super)`:
/// `route_seam::period_edit` 分享面板同一状态复用同一条判断。
pub(super) fn pending_path_is_auto(current: &str, last_auto: &str) -> bool {
    current.is_empty() || current == last_auto
}

/// 换条目后路径框该取的值(C09g 第 6 步, 存错文件名根因修复)——先点第一项
/// 再点第二项时, 旧实现只在路径框为空才更新, 导致第二项的内容被存进第一项
/// 的文件名(如 JSON 内容存进了 `.sleepy` 文件): `current` 仍等于上次自动
/// 填的 `last_auto`(含首次为空), 换成 `new_file_name` 的全新默认路径;
/// 不等于(用户已手改过路径)只换文件名, 保留原目录。`pub(super)`:
/// `route_seam::period_edit` 分享面板的路径框共用同一条判断。
pub(super) fn refreshed_pending_path(
    current: &str,
    last_auto: &str,
    new_file_name: &str,
) -> String {
    if pending_path_is_auto(current, last_auto) {
        default_save_path(new_file_name)
    } else {
        let dir = std::path::Path::new(current)
            .parent()
            .map(std::path::Path::to_path_buf)
            .unwrap_or_default();
        dir.join(new_file_name).display().to_string()
    }
}

/// 生成新待导出文件时统一落 `pending`/`pending_path`/`pending_path_auto`
/// 三槽(本页 4 处生成点共用, 避免各自重复换算路径逻辑)。
///
/// `pending_path_auto` 只有这次真走了整段替换(换之前的路径为空或等于
/// `pending_path_auto`)才跟着更新; 保留目录的那条分支不能把手改的目录也
/// 记成"自动填", 否则下次换条目会被 `pending_path_is_auto` 误判成没改过,
/// 又跳回默认目录(C09g 第 7 步, 第 6 步遗留的二次回归)。
fn set_pending_file(state: &mut ExportPageState, file_name: String, content: String) {
    let was_auto = pending_path_is_auto(&state.pending_path, &state.pending_path_auto);
    let next = refreshed_pending_path(&state.pending_path, &state.pending_path_auto, &file_name);
    state.pending_path = next.clone();
    if was_auto {
        state.pending_path_auto = next;
    }
    state.pending = Some(PendingExport::File { file_name, content });
}

/// 通用文件写入(export_failed 对位错误通道)。本机专用小函数, 不复用
/// `CalendarSave`(其字段语义限定日历事件计数, 对非日历文件不适配)。
fn write_export_file(path: &str, content: &str) -> std::io::Result<()> {
    let path = std::path::Path::new(path);
    if !path.is_absolute() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            resolve_string("desktop_export_absolute_path"),
        ));
    }
    // A typed path is not overwrite consent. Both this page and period-table
    // sharing use atomic no-clobber publication; existing files stay untouched.
    sleepy_app::desktop::file_picker::write_new_file(path, content.as_bytes())
}

#[allow(clippy::too_many_arguments)]
fn paint_table_picker(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    state: &mut ExportPageState,
    tables: &[TimeTable],
    period_tables: &[PeriodTable],
    selected_table_id: Option<i64>,
    effective_id: Option<i64>,
) {
    let mut open = true;
    egui::Window::new(resolve_string(EXPORT_PICK_TABLE))
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .show(ui.ctx(), |ui| {
            egui::ScrollArea::vertical()
                .max_height(360.0)
                .show(ui, |ui| {
                    for t in tables {
                        let is_selected =
                            state.export_period_table_id.is_none() && Some(t.id) == effective_id;
                        let badge =
                            (Some(t.id) == selected_table_id).then_some(EXPORT_CURRENT_TABLE_BADGE);
                        if paint_picker_row(ui, scheme, &t.name, badge, is_selected) {
                            state.export_period_table_id = None;
                            state.export_table_id = Some(t.id);
                            state.show_picker = false;
                        }
                    }
                    if !period_tables.is_empty() {
                        ui.separator();
                    }
                    for pt in period_tables {
                        let is_selected = state.export_period_table_id == Some(pt.id);
                        if paint_picker_row(
                            ui,
                            scheme,
                            &pt.name,
                            Some(PERIOD_TABLES_TITLE),
                            is_selected,
                        ) {
                            state.export_period_table_id = Some(pt.id);
                            state.export_table_id = None;
                            state.show_picker = false;
                        }
                    }
                });
        });
    if !open {
        state.show_picker = false;
    }
}

/// PickerRow(:530-567)。
fn paint_picker_row(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    title: &str,
    subtitle: Option<&str>,
    is_selected: bool,
) -> bool {
    let mut clicked = false;
    egui::Frame::NONE
        .fill(if is_selected {
            scheme.primary_container
        } else {
            scheme.surface_container
        })
        .corner_radius(8.0)
        .inner_margin(egui::Margin::symmetric(8, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    styled_label(
                        ui,
                        title,
                        TypeToken::BodyMedium,
                        if is_selected {
                            scheme.on_primary_container
                        } else {
                            scheme.on_surface
                        },
                    );
                    if let Some(subtitle) = subtitle {
                        styled_label(
                            ui,
                            &resolve_string(subtitle),
                            TypeToken::LabelSmall,
                            if is_selected {
                                scheme.on_primary_container
                            } else {
                                scheme.on_surface_variant
                            },
                        );
                    }
                });
                if is_selected {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        styled_label(ui, "✓", TypeToken::BodyMedium, scheme.primary);
                    });
                }
            });
            let resp = ui.interact(
                ui.min_rect(),
                ui.scope_id().with(("export_picker_row", title)),
                egui::Sense::click(),
            );
            if resp.clicked() {
                clicked = true;
            }
        });
    clicked
}

#[cfg(test)]
mod tests {
    use super::*;

    struct RestoreLocale(String);

    impl Drop for RestoreLocale {
        fn drop(&mut self) {
            sleepy_app::render::strings::set_ui_locale(&self.0);
        }
    }

    fn export_fixture(targets: bool) -> ShellApp {
        use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs};
        let mut repo = sleepy_app::host::repo::Repo::new(
            sleepy_core::db::open_memory().unwrap(),
            AppPrefs::new(JsonFilePrefs::in_memory()),
            (|| 1_700_000_000_000) as fn() -> i64,
        );
        if targets {
            repo.insert_table(table(1, "用户课表")).unwrap();
            repo.insert_period_table_stamped(period(9, "用户作息"));
        }
        let mut app = ShellApp::with_repo(repo, None);
        app.test_now = Some(
            chrono::NaiveDate::from_ymd_opt(2026, 9, 7)
                .unwrap()
                .and_hms_opt(8, 0, 0)
                .unwrap(),
        );
        app.reload_data();
        app
    }

    fn export_painted_text(app: &mut ShellApp, scene: usize) -> Vec<String> {
        fn collect(shape: &egui::Shape, texts: &mut Vec<String>) {
            match shape {
                egui::Shape::Text(text) => texts.push(text.galley.job.text.clone()),
                egui::Shape::Vec(shapes) => shapes.iter().for_each(|shape| collect(shape, texts)),
                _ => {}
            }
        }
        let ctx = egui::Context::default();
        sleepy_app::theme::fonts::install_fonts(&ctx);
        ctx.all_styles_mut(|style| style.animation_time = 0.0);
        store_state(
            &ctx,
            ExportPageState {
                show_picker: scene != 0,
                export_period_table_id: (scene == 2)
                    .then(|| app.repo.get_all_period_tables()[0].id),
                ..Default::default()
            },
        );
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(900.0, 2400.0),
            )),
            ..Default::default()
        };
        let scheme = sleepy_app::theme::palette::light_scheme();
        let mut warm = ctx.run_ui(input.clone(), |ui| paint(app, ui, &scheme));
        warm.textures_delta.clear();
        let mut output = ctx.run_ui(input, |ui| paint(app, ui, &scheme));
        output.textures_delta.clear();
        let mut texts = Vec::new();
        for clipped in &output.shapes {
            collect(&clipped.shape, &mut texts);
        }
        texts
    }

    #[test]
    fn export_page_and_target_picker_paint_selected_language() {
        use sleepy_app::render::strings::{current_ui_locale, set_ui_locale};
        let _restore = RestoreLocale(current_ui_locale());
        let mut empty = export_fixture(false);
        let mut app = export_fixture(true);
        let mut original = None;
        for locale in ["zh-CN", "en", "zh-CN"] {
            set_ui_locale(locale);
            let mut texts = export_painted_text(&mut empty, 0);
            texts.extend(export_painted_text(&mut app, 1));
            texts.extend(export_painted_text(&mut app, 2));
            for key in [
                EXPORT_TITLE,
                EXPORT_NO_TABLE,
                EXPORT_PICK_TABLE,
                EXPORT_CURRENT_TABLE_BADGE,
                PERIOD_TABLES_TITLE,
                SETTINGS_EXPORT_SHARING,
                SETTINGS_EXPORT_CALENDAR_ASSISTANTS,
            ] {
                assert!(!texts.iter().any(|text| text == key), "unresolved {key}");
            }
            if locale == "en" {
                for expected in [
                    "Export Timetable/Bell Schedule",
                    "No schedule available to export",
                    "Choose a timetable to export",
                    "Current timetable",
                    "0 courses · Term starts 2026-09-07",
                    "Bell schedule · 8 periods/day",
                    "Sharing",
                    "Calendar and assistants",
                ] {
                    assert!(
                        texts.iter().any(|text| text == expected),
                        "missing {expected}: {texts:?}"
                    );
                }
                for text in &texts {
                    let fixed = text.replace("用户课表", "").replace("用户作息", "");
                    assert!(
                        !fixed.chars().any(
                            |ch| matches!(ch, '\u{3400}'..='\u{9fff}' | '\u{f900}'..='\u{faff}')
                        ),
                        "{text:?}"
                    );
                }
            } else {
                for expected in [
                    "导出课表/作息表",
                    "暂无可导出的课表",
                    "选择要导出的课表",
                    "当前课表",
                    "0 门课程 · 开学 2026-09-07",
                    "作息表 · 8 节/天",
                    "分享",
                    "日历与助手",
                ] {
                    assert!(
                        texts.iter().any(|text| text == expected),
                        "missing {expected}: {texts:?}"
                    );
                }
                if let Some(first) = &original {
                    assert_eq!(&texts, first);
                } else {
                    original = Some(texts);
                }
            }
        }
    }

    fn table(id: i64, name: &str) -> TimeTable {
        TimeTable {
            id,
            name: name.into(),
            start_date: "2026-09-07".into(),
            max_week: 18,
            nodes_per_day: 12,
            time_json: sleepy_core::time_table::DEFAULT_TIME_JSON.into(),
            ..TimeTable::default()
        }
    }

    fn period(id: i64, name: &str) -> PeriodTable {
        PeriodTable {
            id,
            name: name.into(),
            nodes_per_day: 8,
            time_json: sleepy_core::time_table::DEFAULT_TIME_JSON.into(),
            ..PeriodTable::default()
        }
    }

    /// :108 effectiveId: periodTable 选中时课表分支恒 null。
    #[test]
    fn effective_table_id_null_when_period_table_selected() {
        assert_eq!(None, resolve_effective_table_id(Some(3), Some(9), Some(1)));
    }

    /// :108 effectiveId: 未选 periodTable 时按 exportTableId ?: selectedTableId。
    #[test]
    fn effective_table_id_falls_back_to_selected() {
        assert_eq!(Some(1), resolve_effective_table_id(None, None, Some(1)));
        assert_eq!(Some(3), resolve_effective_table_id(Some(3), None, Some(1)));
    }

    /// :173 空态三条件同时成立才算空态; 无课表但有作息表时不算空态
    /// (G10-056 已核对一致的边界)。
    #[test]
    fn empty_state_requires_no_table_and_no_period_tables() {
        let periods = vec![period(1, "作息 A")];
        assert!(is_empty_state(&ExportTarget::None, &[]));
        assert!(!is_empty_state(&ExportTarget::None, &periods));
    }

    #[test]
    fn resolve_target_prefers_period_table_when_selected() {
        let tables = vec![table(1, "G5")];
        let periods = vec![period(9, "作息 A")];
        let target = resolve_target(&tables, &periods, None, Some(9), None);
        assert_eq!(ExportTarget::PeriodTable(periods[0].clone()), target);
    }

    #[test]
    fn resolve_target_falls_back_to_current_table() {
        let current = table(1, "G5");
        let tables = vec![current.clone()];
        let target = resolve_target(&tables, &[], None, None, Some(&current));
        assert_eq!(ExportTarget::Schedule(current), target);
    }

    #[test]
    fn resolve_target_none_when_nothing_matches() {
        let target = resolve_target(&[], &[], None, None, None);
        assert_eq!(ExportTarget::None, target);
    }

    /// :196-235 顶部目标卡副标题: 课表分支 vs 作息表分支。
    #[test]
    fn top_card_subtitle_schedule_branch() {
        let t = ExportTarget::Schedule(table(1, "G5"));
        assert_eq!("3 门课程 · 开学 2026-09-07", top_card_subtitle(&t, 3));
    }

    #[test]
    fn top_card_subtitle_period_table_branch() {
        let t = ExportTarget::PeriodTable(period(9, "作息 A"));
        assert_eq!("作息表 · 8 节/天", top_card_subtitle(&t, 0));
    }

    /// G10-051: 课表七项集合与顺序(分享组四项在前, 日历与助手组三项在后),
    /// 与顶栏分享 Sheet 五项是不同集合(ShareFormat 枚举只覆盖其中四项,
    /// 日历导入/小爱为导出页独有)。
    #[test]
    fn schedule_export_entry_order_matches_android_grouping() {
        assert_eq!(
            [
                ScheduleExportEntry::WebLink,
                ScheduleExportEntry::NativeFile,
                ScheduleExportEntry::ShareText,
                ScheduleExportEntry::WakeUpJson,
                ScheduleExportEntry::CalendarImport,
                ScheduleExportEntry::Ics,
                ScheduleExportEntry::Xiaoai,
            ],
            ScheduleExportEntry::ORDER
        );
        assert_eq!(
            Some(SETTINGS_EXPORT_SHARING),
            ScheduleExportEntry::WebLink.group_title()
        );
        assert_eq!(None, ScheduleExportEntry::NativeFile.group_title());
        assert_eq!(None, ScheduleExportEntry::ShareText.group_title());
        assert_eq!(None, ScheduleExportEntry::WakeUpJson.group_title());
        assert_eq!(
            Some(SETTINGS_EXPORT_CALENDAR_ASSISTANTS),
            ScheduleExportEntry::CalendarImport.group_title()
        );
        assert_eq!(None, ScheduleExportEntry::Ics.group_title());
        assert_eq!(None, ScheduleExportEntry::Xiaoai.group_title());
    }

    /// :286-388 条目文案逐项核对(strings.xml :242-378 / settings_widget_misc.xml :8-11)。
    #[test]
    fn schedule_export_entry_text_matches_strings_xml() {
        assert_eq!(
            "分享网页预览链接",
            ScheduleExportEntry::WebLink.text().title
        );
        assert_eq!("课表原生文件", ScheduleExportEntry::NativeFile.text().title);
        assert_eq!("分享文本", ScheduleExportEntry::ShareText.text().title);
        assert_eq!(
            "WakeUp 兼容 JSON",
            ScheduleExportEntry::WakeUpJson.text().title
        );
        assert_eq!(
            "添加到系统日历",
            ScheduleExportEntry::CalendarImport.text().title
        );
        assert_eq!("ICS 日历", ScheduleExportEntry::Ics.text().title);
        assert_eq!("小爱课程表", ScheduleExportEntry::Xiaoai.text().title);
    }

    /// :245-283 作息表两项文案(period_table_share_native_title/sub,
    /// period_table_share_json_title/sub)。
    #[test]
    fn period_table_export_entry_text_matches_strings_xml() {
        assert_eq!(
            "Sleepy 原生格式",
            PeriodTableExportEntry::NativeShare.text().title
        );
        assert_eq!(
            "纯作息分享·其他 Sleepy 可导入",
            PeriodTableExportEntry::NativeShare.text().subtitle
        );
        assert_eq!("JSON 格式", PeriodTableExportEntry::Json.text().title);
        assert_eq!(
            "节次时间数据·通用格式",
            PeriodTableExportEntry::Json.text().subtitle
        );
    }

    /// G10-052 核心生成器已在 sleepy-core 就位, 本页读取其输出字节不漂移。
    #[test]
    fn period_table_generators_are_reachable_from_export_page() {
        let pt = period(9, "作息 A");
        let text = sleepy_core::format::native_exporter::export_period_table_share_text(&pt);
        assert!(text.starts_with("【来自Sleepy】\n作息分享："));
        let json = sleepy_core::format::native_exporter::export_period_table_json(&pt);
        assert!(json.contains("startTime"));
    }

    /// C09g 第 6 步: 先点 Sleepy 原生再点 JSON 时, 路径框仍是上次自动填的
    /// 值(含首次为空)——整段换成新文件的默认路径, 后缀正确跟着变成
    /// `.json`(存错文件名的根因回归用例)。
    #[test]
    fn refreshed_pending_path_replaces_whole_default_when_untouched() {
        let first = refreshed_pending_path("", "", "sleepy_甲作息_20261229_000000.sleepy");
        assert!(
            first.ends_with("sleepy_甲作息_20261229_000000.sleepy"),
            "{first}"
        );

        // 第二次生成: current/last_auto 都是上一轮自动填的 .sleepy 路径,
        // 未被手改——应整段换成新文件的默认路径, 不是只替换后缀。
        let second = refreshed_pending_path(&first, &first, "sleepy_甲作息_20261229_000000.json");
        assert!(
            second.ends_with("sleepy_甲作息_20261229_000000.json"),
            "{second}"
        );
        assert_eq!(
            second,
            default_save_path("sleepy_甲作息_20261229_000000.json")
        );
    }

    /// C09g 第 6 步: 用户已手改过路径框(current != last_auto)时, 换条目只
    /// 换文件名, 目录保留。期望值用 `Path::join` 现算, 不写死分隔符——
    /// Windows 上 `Path::join` 拼反斜杠, 写死 `/` 必然在那条平台上断言失败。
    #[test]
    fn refreshed_pending_path_keeps_directory_when_hand_edited() {
        let last_auto = default_save_path("sleepy_甲作息_20261229_000000.sleepy");
        let dir = std::path::Path::new("/custom/export/dir");
        let hand_edited = dir.join("我的作息.sleepy").display().to_string();

        let next = refreshed_pending_path(
            &hand_edited,
            &last_auto,
            "sleepy_甲作息_20261229_000000.json",
        );

        assert_eq!(
            next,
            dir.join("sleepy_甲作息_20261229_000000.json")
                .display()
                .to_string()
        );
    }

    /// C09g 第 7 步: 手改目录后连续换两次条目(先点原生再点 JSON), 两次都
    /// 保留该目录——回归 `set_pending_file` 曾经把保留目录那条也错记成
    /// "自动填", 导致第二次换条目又跳回默认 Downloads 目录的问题。
    #[test]
    fn set_pending_file_keeps_hand_edited_directory_across_multiple_switches() {
        let dir = std::path::Path::new("/custom/export/dir");
        let mut state = ExportPageState {
            pending_path: dir.join("我的作息.sleepy").display().to_string(),
            // 与 pending_path 不同即视为"已手改"; 真实流程里 pending_path_auto
            // 是上一次自动填的默认路径, 这里直接给一个不同的占位值即可。
            pending_path_auto: default_save_path("其他文件.sleepy"),
            ..ExportPageState::default()
        };

        set_pending_file(
            &mut state,
            "sleepy_甲作息_20261229_000000.sleepy".to_owned(),
            "content-a".to_owned(),
        );
        assert_eq!(
            state.pending_path,
            dir.join("sleepy_甲作息_20261229_000000.sleepy")
                .display()
                .to_string()
        );

        set_pending_file(
            &mut state,
            "sleepy_甲作息_20261229_000000.json".to_owned(),
            "content-b".to_owned(),
        );
        assert_eq!(
            state.pending_path,
            dir.join("sleepy_甲作息_20261229_000000.json")
                .display()
                .to_string(),
            "第二次换条目也应保留手改目录, 不跳回默认 Downloads"
        );
    }

    /// C09g 第 5 步: `period_table_export_payload` 是编辑页分享面板与本页
    /// 列表组共用的唯一生成点——两项各自拿到扩展名正确的文件名, 内容与
    /// 核心生成器直接产出的字节一致(不在共用函数里二次加工)。
    #[test]
    fn period_table_export_payload_matches_core_generators_by_entry() {
        let pt = period(9, "作息 A");
        let stamp = "20261229_000000";

        let (native_name, native_content) =
            period_table_export_payload(PeriodTableExportEntry::NativeShare, &pt, stamp);
        assert!(native_name.ends_with(".sleepy"), "{native_name}");
        assert_eq!(
            native_content,
            sleepy_core::format::native_exporter::export_period_table_share_text(&pt)
        );

        let (json_name, json_content) =
            period_table_export_payload(PeriodTableExportEntry::Json, &pt, stamp);
        assert!(json_name.ends_with(".json"), "{json_name}");
        assert_eq!(
            json_content,
            sleepy_core::format::native_exporter::export_period_table_json(&pt)
        );
    }
}
