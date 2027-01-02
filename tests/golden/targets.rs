//! desktop-2 金像目标表 (DESIGN.md:143-146 验收双轨; brief 控制器增补 3)。
//! 本文件同时被 harness.rs 以 #[path] 引入 (crate 外集成测试, 无新依赖)。
//!
//! 截屏目标清单按 DESIGN.md 列全: 双栏/单栏主壳、五形态悬浮小窗、
//! 经典/液态玻璃×明/暗主题切换。固定种子数据 + 固定窗口逻辑尺寸 (dp)
//! + 固定主题 = 金像基线三要素。
//!
//! host-runtime 义务 11 (u11t) 渲染入口已收口: compose_target_frame 纯 CPU
//! 帧组装 (lib 绘制面直组, ShellApp bin-only 不可入集成测试),
//! capture_target_to_png 真实离屏渲染 (headless wgpu → gamma RT → readback →
//! 手写 PNG)。GPU 实跑仍只在 CI xvfb+llvmpipe; 本机 (Hackintosh) 禁跑任何
//! 渲染执行路径, 契约测试只验帧组装非空与 PNG 编码器。

use sleepy_app::render::golden_meta::{glass_border_rgb8, widget_pane_outline, PaneOutline};
use sleepy_app::render::sdf_direction::border_growth_direction;

#[path = "p05.rs"]
mod p05;
use p05::ImportScene;

#[path = "p09.rs"]
mod p09;
use p09::DialogScene;

/// 固定种子 (全部目标同一份种子数据, 数据构造归渲染批消费)。
pub const GOLDEN_SEED: u64 = 1_735_654_321;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GoldenFamily {
    Shell,
    Widget,
    /// verify-2 单元7: 单栏导航四形态 (贴底经典/贴底玻璃/悬浮药丸/玻璃 Dock)。
    Nav,
    /// B05: 独立组件场景 (通用下拉选择器), 画面为组件本身, 非整页。
    Dropdown,
    /// B04: 独立组件场景 (日期选择器/时间选择器), 画面为组件本身, 非整页。
    Picker,
    /// 独立组件场景 (可展开分组卡/子页通用外壳 B03, 分段切换器 B02), 画面为组件本身, 非整页。
    Component,
    /// 设置子页整页场景 (B06): 已有独立绘制入口(show_general_page 等)的 Mine>Settings
    /// 子页, 画面为整页(含容器/标题), 复用 "component/" 基线前缀归类(非完整壳)。
    SettingsPage,
    /// 周视图整页场景 (B06): render::pages::show_week_page, 画面为整页(WeekStrip+DetailPanel),
    /// 复用 "shell/" 基线前缀归类。
    WeekPage,
    /// 作息表页整页/弹窗场景 (C09g 第 8 步): 复用已有独立绘制入口
    /// (render::manage::show_period_tables / render::period_edit::{draw_period_edit_page,
    /// show_period_preview_dialog, show_period_delete_dialog, show_period_copy_dialog,
    /// draw_period_share_sheet}), 画面为整页或弹窗内容, 复用 "component/" 基线前缀归类
    /// (与 SettingsPage 同一归类口径, 非完整壳)。
    PeriodPage,
    /// 第 4 步(G13-conflict): 冲突叠层课表网格场景(两课 stack/rail/fold +
    /// 三课徽标 + 徽标选课弹窗打开态), 画面为课表网格单页, 复用 "shell/"
    /// 基线前缀归类(同 schedule_header_variant 先例)。
    ConflictSchedule,
    /// 小组件画廊/管理子页整页场景: 与 SettingsPage 同类处理(走正式界面
    /// show_gallery/show_management_rows 这两个生产绘制入口, 画面为整页),
    /// 复用 "component/" 基线前缀归类; 具体场景(折叠/展开/空态/三行)由
    /// header_variant 携带的场景 id 区分, 不另开新字段(沿用 scroll_bottom
    /// 场景已有的 header_variant 复用先例)。
    WidgetScreen,
}

/// B05 组件场景组件族。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DropdownComponent {
    MaterialDropdown,
    GlassDropdown,
}

impl DropdownComponent {
    pub fn slug(self) -> &'static str {
        match self {
            DropdownComponent::MaterialDropdown => "material_dropdown",
            DropdownComponent::GlassDropdown => "glass_dropdown",
        }
    }
}

/// B04 组件场景组件族。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PickerComponent {
    DatePicker,
    TimePicker,
}

impl PickerComponent {
    pub fn slug(self) -> &'static str {
        match self {
            PickerComponent::DatePicker => "date_picker",
            PickerComponent::TimePicker => "time_picker",
        }
    }
}

/// 组件族 (B02 分段切换器), 与 ThemeVariant 的材质分叉配对出经典/玻璃两态。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ComponentForm {
    Segmented,
}

impl ComponentForm {
    pub fn slug(self) -> &'static str {
        match self {
            ComponentForm::Segmented => "segmented",
        }
    }
}

/// B03 组件场景组件族(可展开分组卡 / 子页通用外壳)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ComponentFamily {
    P05(ImportScene),
    P09(DialogScene),
    P10DisplayModes,
    P10SliderDragged,
    P10SegmentedHeld,
    P10MenuHeld,
    P10MenuScrolled,
    P10MenuOpening,
    P10MenuClosing,
    P10ActionHeld,
    P10ActionsDisabled,
    P10PeriodHeld,
    P10DaysExpanded,
    P10AboutPage,
    P10AppearancePage,
    P10ReminderPage,
    ExpandableCard,
    SubpageShell,
    WidgetEdit,
    WidgetEditPreviewTodaySample,
    WidgetEditPreviewTodayNearest,
    WidgetEditPreviewWeekGridSmall,
    WidgetEditPreviewWeekGridSmallEmpty,
    WidgetEditPreviewTwoDaySample,
    WidgetEditPreviewTwoDayNearest,
    WidgetEditPreviewTwoDayNormal,
    /// 编辑页小窗行为开关与删除行, 默认设置。
    WidgetEditBehaviorDefault,
    /// 同上, 鼠标穿透开启(锁定位置随之显示为开)。
    WidgetEditBehaviorClickThrough,
    /// M-071 批次 0: 登录子页「导入此页」入口, 空闲态(按钮可点)。
    JwImportCaptureBarIdle,
    /// M-071 批次 0: 登录子页「导入此页」入口, 抓取进行中态(按钮置灰,
    /// 文案换 `jw_fetching`)。
    JwImportCaptureBarCapturing,
    /// jw-sg-asset 批次 2: 教务脚本弹窗提示框(`show_sg_interaction_dialog`
    /// `Kind::Alert` 分支)。`show_sg_interaction_dialog` 不接收 `UiStyle`/
    /// glass 参数, 画法与经典/液态玻璃主题无关, 故只拍 classic_light/
    /// classic_dark 两态(同 `WidgetEdit` 先例), 不拍 glass 两态。
    JwSgAlertDialog,
    /// jw-sg-asset 批次 2: 教务脚本弹窗输入框(`Kind::Prompt`), 夹具带一条
    /// 校验失败错误文案(`error_visible = true`)。主题画法与 `JwSgAlertDialog`
    /// 同理只拍经典明暗两态。
    JwSgPromptDialog,
    /// jw-sg-asset 批次 2: 教务脚本弹窗单选列表(`Kind::Selection`), 夹具
    /// 三候选且 `default_selected_index = Some(1)`(选中第二项)。主题画法
    /// 同理只拍经典明暗两态。
    JwSgSelectionDialog,
    /// G06-11 批五: 教务登录页玻璃工具条, 折叠端点(expandProgress=0)。
    JwGlassToolbarCollapsed,
    /// G06-11 批五: 教务登录页玻璃工具条, 展开端点(expandProgress=1)。
    JwGlassToolbarExpanded,
    JwGlassToolbarProductionRest,
    JwGlassToolbarProductionLifted,
    JwGlassCaptureProduction,
    /// G06-11 批六: 教务登录页玻璃底部提示条与导入按钮
    /// (`paint_jw_glass_capture_bar`, 只画 Glasmio 分支)。经典主题下
    /// 安卓并不调用这个组件(`JwImportGlassCaptureBar`只在液态玻璃主题下
    /// 被调用, `JwWebViewLoginScreen.kt:1090-1091`), 但桌面绘制函数本身
    /// 不分支, 四主题沿用与 `JwGlassToolbarCollapsed`/`Expanded`一致的
    /// 既有做法: 同一调用只换 `scheme`, 不按主题跳过。
    JwGlassCaptureBar,
    /// G10-004 步骤4: 关于页更新弹窗(`render::update_dialog::paint_update_dialog`),
    /// 有新版态(`UpdateUiState::UpdateAvailable`, 带一段更新日志夹具)。
    AboutUpdateDialogAvailable,
    /// G10-004 步骤4: 关于页更新弹窗, 检查失败态
    /// (`UpdateUiState::Failed{is_check_failure: true}`)。
    AboutUpdateDialogFailed,
    /// feat/edit-table-look 批次: 编辑课表页整页, 普通态(未展开节次卡,
    /// 无错误, 有删除键)。
    EditTableNormal,
    /// 同上, 节次卡展开态(editor.slots_expanded = true)。
    EditTableSlotsExpanded,
    /// 同上, 日期校验错误态(error = edit_table_validation_error, 日期框高亮)。
    EditTableError,
    /// 同上, 新建态(pendingNew 会话态存在, 无删除键)。
    EditTableNew,
    /// 选校页：已选择热门城市的列表态，以及固定查询的搜索结果态。
    SchoolSelectCityList,
    SchoolSelectSearchResults,
    /// 浮卡操作横排、末列独立胶囊和整板玻璃，均有对比色底图。
    FloatActionsRow,
    FloatActionsStacked,
    BottomSheetMaterial,
}

impl ComponentFamily {
    pub fn slug(self) -> &'static str {
        match self {
            ComponentFamily::P05(scene) => scene.slug(),
            ComponentFamily::P09(scene) => scene.slug(),
            ComponentFamily::P10DisplayModes => "p10_display_modes",
            ComponentFamily::P10SliderDragged => "p10_slider_dragged",
            ComponentFamily::P10SegmentedHeld => "p10_segmented_held",
            ComponentFamily::P10MenuHeld => "p10_menu_held",
            ComponentFamily::P10MenuScrolled => "p10_menu_scrolled",
            ComponentFamily::P10MenuOpening => "p10_menu_opening",
            ComponentFamily::P10MenuClosing => "p10_menu_closing",
            ComponentFamily::P10ActionHeld => "p10_action_held",
            ComponentFamily::P10ActionsDisabled => "p10_actions_disabled",
            ComponentFamily::P10PeriodHeld => "p10_period_held",
            ComponentFamily::P10DaysExpanded => "p10_days_expanded",
            ComponentFamily::P10AboutPage => "p10_about_page",
            ComponentFamily::P10AppearancePage => "p10_appearance_page",
            ComponentFamily::P10ReminderPage => "p10_reminder_page",
            ComponentFamily::ExpandableCard => "expandable_card",
            ComponentFamily::SubpageShell => "subpage_shell",
            ComponentFamily::WidgetEdit => "widget_edit",
            ComponentFamily::WidgetEditPreviewTodaySample => "widget_edit_preview_today_sample",
            ComponentFamily::WidgetEditPreviewTodayNearest => "widget_edit_preview_today_nearest",
            ComponentFamily::WidgetEditPreviewWeekGridSmall => {
                "widget_edit_preview_week_grid_small"
            }
            ComponentFamily::WidgetEditPreviewWeekGridSmallEmpty => {
                "widget_edit_preview_week_grid_small_empty"
            }
            ComponentFamily::WidgetEditPreviewTwoDaySample => "widget_edit_preview_two_day_sample",
            ComponentFamily::WidgetEditPreviewTwoDayNearest => {
                "widget_edit_preview_two_day_nearest"
            }
            ComponentFamily::WidgetEditPreviewTwoDayNormal => "widget_edit_preview_two_day_normal",
            ComponentFamily::WidgetEditBehaviorDefault => "widget_edit_behavior_default",
            ComponentFamily::WidgetEditBehaviorClickThrough => "widget_edit_behavior_click_through",
            ComponentFamily::JwImportCaptureBarIdle => "jw_import_capture_bar_idle",
            ComponentFamily::JwImportCaptureBarCapturing => "jw_import_capture_bar_capturing",
            ComponentFamily::JwSgAlertDialog => "sg_interaction_dialog_alert",
            ComponentFamily::JwSgPromptDialog => "sg_interaction_dialog_prompt",
            ComponentFamily::JwSgSelectionDialog => "sg_interaction_dialog_selection",
            ComponentFamily::JwGlassToolbarCollapsed => "jw_glass_toolbar_collapsed",
            ComponentFamily::JwGlassToolbarExpanded => "jw_glass_toolbar_expanded",
            ComponentFamily::JwGlassToolbarProductionRest => "jw_glass_toolbar_production_rest",
            ComponentFamily::JwGlassToolbarProductionLifted => "jw_glass_toolbar_production_lifted",
            ComponentFamily::JwGlassCaptureProduction => "jw_glass_capture_production",
            ComponentFamily::JwGlassCaptureBar => "jw_glass_capture_bar",
            ComponentFamily::AboutUpdateDialogAvailable => "about_update_dialog_available",
            ComponentFamily::AboutUpdateDialogFailed => "about_update_dialog_failed",
            ComponentFamily::EditTableNormal => "edit_table_normal",
            ComponentFamily::EditTableSlotsExpanded => "edit_table_slots_expanded",
            ComponentFamily::EditTableError => "edit_table_error",
            ComponentFamily::EditTableNew => "edit_table_new",
            ComponentFamily::SchoolSelectCityList => "school_select_city_list",
            ComponentFamily::SchoolSelectSearchResults => "school_select_search_results",
            ComponentFamily::FloatActionsRow => "float_actions_row",
            ComponentFamily::FloatActionsStacked => "float_actions_stacked",
            ComponentFamily::BottomSheetMaterial => "bottom_sheet_material",
        }
    }
}

fn component_form_from_id(id: &str) -> ComponentForm {
    match id {
        "segmented" => ComponentForm::Segmented,
        other => panic!("scenes.json 未知 component form: {other}"),
    }
}

/// B06: 设置子页场景(SettingsPage 族)路由 — 只收已有独立绘制入口
/// (show_general_page/show_appearance_sections/show_reminder_page/
/// show_widget_page/show_about_page/show_backup_page), 不含需要
/// &SleepyApp 才能调用的子页(如 holiday_page::paint)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SettingsRoute {
    General,
    Appearance,
    Reminder,
    Widget,
    About,
    Backup,
}

impl SettingsRoute {
    pub fn slug(self) -> &'static str {
        match self {
            SettingsRoute::General => "settings_general",
            SettingsRoute::Appearance => "settings_appearance",
            SettingsRoute::Reminder => "settings_reminder",
            SettingsRoute::Widget => "settings_widget",
            SettingsRoute::About => "settings_about",
            SettingsRoute::Backup => "settings_backup",
        }
    }
}

fn settings_route_from_id(id: &str) -> SettingsRoute {
    match id {
        "general" => SettingsRoute::General,
        "appearance" => SettingsRoute::Appearance,
        "reminder" => SettingsRoute::Reminder,
        "widget" => SettingsRoute::Widget,
        "about" => SettingsRoute::About,
        "backup" => SettingsRoute::Backup,
        other => panic!(
            "scenes.json settings 组路由 {other} 未接独立绘制入口 (以实际存在的绘制入口为准)"
        ),
    }
}

/// C09g 第 8 步: 作息表页场景(PeriodPage 族)路由 —— 只收已有独立绘制入口
/// (render::manage::show_period_tables / render::period_edit::{draw_period_edit_page,
/// show_period_preview_dialog, show_period_delete_dialog, show_period_copy_dialog,
/// draw_period_share_sheet}), 与 SettingsPage 同一接入口径(对未接线路由
/// period_route_from_id panic, 防止静默漏判)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PeriodPageRoute {
    /// 作息表列表页(render::manage::show_period_tables)。
    TablesList,
    /// 作息表编辑页整页(render::period_edit::draw_period_edit_page)。
    Edit,
    /// 保存预览弹窗(render::period_edit::show_period_preview_dialog)。
    SavePreview,
    /// 删除确认弹窗(render::period_edit::show_period_delete_dialog)。
    DeleteConfirm,
    /// 复制命名弹窗(render::period_edit::show_period_copy_dialog, 与列表页
    /// `route_seam::mine_period_tables` 共用同一绘制函数)。
    NameDialog,
    /// 分享面板(render::period_edit::draw_period_share_sheet)。
    ShareSheet,
}

impl PeriodPageRoute {
    pub fn slug(self) -> &'static str {
        match self {
            PeriodPageRoute::TablesList => "period_tables_list",
            PeriodPageRoute::Edit => "period_edit",
            PeriodPageRoute::SavePreview => "period_edit_save_preview",
            PeriodPageRoute::DeleteConfirm => "period_edit_delete_confirm",
            PeriodPageRoute::NameDialog => "period_edit_name_dialog",
            PeriodPageRoute::ShareSheet => "period_edit_share_sheet",
        }
    }
}

fn period_route_from_id(id: &str) -> PeriodPageRoute {
    match id {
        "period_tables_list" => PeriodPageRoute::TablesList,
        "period_edit" => PeriodPageRoute::Edit,
        "period_edit_save_preview" => PeriodPageRoute::SavePreview,
        "period_edit_delete_confirm" => PeriodPageRoute::DeleteConfirm,
        "period_edit_name_dialog" => PeriodPageRoute::NameDialog,
        "period_edit_share_sheet" => PeriodPageRoute::ShareSheet,
        other => panic!(
            "scenes.json period_page 组路由 {other} 未接独立绘制入口 (以实际存在的绘制入口为准)"
        ),
    }
}

/// scenes.json widget_screens 组场景 id 校验 + 转 'static(header_variant 要
/// 存一个 'static 字符串, doc 里借出来的 &str 生命周期跟着局部 Value 走,
/// 不能直接塞; 和其余 *_from_id 一样, 未知 id 直接 panic, 不静默放行)。
fn widget_screen_scenario_slug(id: &str) -> &'static str {
    match id {
        "widget_gallery_collapsed" => "widget_gallery_collapsed",
        "widget_gallery_expanded" => "widget_gallery_expanded",
        "widget_management_empty" => "widget_management_empty",
        "widget_management_rows" => "widget_management_rows",
        other => panic!("scenes.json 未知 widget screen scenario: {other}"),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ThemeVariant {
    ClassicLight,
    ClassicDark,
    GlassLight,
    GlassDark,
    CustomLight,
    CustomDark,
}

impl ThemeVariant {
    pub fn slug(self) -> &'static str {
        match self {
            ThemeVariant::ClassicLight => "classic_light",
            ThemeVariant::ClassicDark => "classic_dark",
            ThemeVariant::GlassLight => "glass_light",
            ThemeVariant::GlassDark => "glass_dark",
            ThemeVariant::CustomLight => "custom_light",
            ThemeVariant::CustomDark => "custom_dark",
        }
    }
}

/// 五形态族 (widgets::forms::WidgetFamily 的族级投影, 档位变体不逐个截)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WidgetForm {
    Today,
    TwoDay,
    WeekList,
    WeekView,
    WeekGrid,
}

impl WidgetForm {
    pub fn slug(self) -> &'static str {
        match self {
            WidgetForm::Today => "today",
            WidgetForm::TwoDay => "two_day",
            WidgetForm::WeekList => "week_list",
            WidgetForm::WeekView => "week_view",
            WidgetForm::WeekGrid => "week_grid",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GoldenTarget {
    /// 唯一 id = 基线 PNG 相对路径 (含 .png 后缀)。
    pub id: &'static str,
    pub family: GoldenFamily,
    pub theme: ThemeVariant,
    pub widget_form: Option<WidgetForm>,
    /// 逻辑像素 (dp) 宽高; DPI=1 截屏保证跨 runner 物理尺寸一致。
    pub width: u32,
    pub height: u32,
    pub seed: u64,
    /// 主壳/导航目标画哪个主页 tab; 小窗目标 None。
    pub tab: Option<GoldenTab>,
    /// 悬浮 Dock 形态开关 (基线 nav_dock, 默认贴底 false)。
    pub nav_dock: bool,
    /// 小窗夹具有无长课名 (竖排极矮卡需长名触发截断/首字缩放)。
    pub long_names: bool,
    /// 节次头偏好变体 ("default" 不覆盖; "three_line"/"hide_time" 覆盖课表
    /// 网格 SchedulePageEnv (另有 "no_date" 关课表网格日头日期); "three_line"/
    /// "center" 覆盖小窗节次头 prefs)。
    /// 其余场景一律 "default", 行为与改动前逐像素一致。
    pub header_variant: &'static str,
    /// B05 组件场景的组件族; 其余家族为 None。
    pub dropdown_component: Option<DropdownComponent>,
    /// B04 组件场景的组件族; 其余家族为 None。
    pub picker_component: Option<PickerComponent>,
    /// B03 组件场景的组件族; 其余家族为 None。
    pub component_family: Option<ComponentFamily>,
    /// B02: 组件族形态; 非组件目标一律 None。
    pub component_form: Option<ComponentForm>,
    /// B06: SettingsPage 族的子页路由; 其余家族为 None。
    pub settings_route: Option<SettingsRoute>,
    /// C09g 第 8 步: PeriodPage 族的子页路由; 其余家族为 None。
    pub period_route: Option<PeriodPageRoute>,
}

impl GoldenTarget {
    pub fn baseline_path(&self) -> String {
        format!("tests/golden/baselines/{}", self.id)
    }
}

/// 目标外观元数据(义务6, 台账 Ruling 509 消费面): harness 与 compare.py
/// 对表的可测量真源, 全部取自 render::golden_meta 单点, 本文件不重写色值。
#[allow(dead_code, reason = "#[path] 引入方中只有 golden_targets_contract 用")]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TargetMeta {
    /// 小窗 pane 轮廓(16dp 四角); 主壳/Dock 轮廓由形状批供给, 此处 None。
    pub pane_outline: Option<PaneOutline>,
    /// 发丝 border.rgb(8bit): 液态玻璃档 Some, 经典档 None。
    pub border_rgb8: Option<[u8; 3]>,
    /// coverage_growth 判据方向: 亮发丝 +1 / 暗发丝 -1; 经典档 None。
    pub growth_direction: Option<i32>,
}

#[allow(dead_code, reason = "#[path] 引入方中只有 golden_targets_contract 用")]
pub fn target_meta(target: &GoldenTarget) -> TargetMeta {
    let pane_outline = match target.family {
        GoldenFamily::Widget => Some(widget_pane_outline(
            target.width as f32,
            target.height as f32,
        )),
        GoldenFamily::Shell
        | GoldenFamily::Nav
        | GoldenFamily::Dropdown
        | GoldenFamily::Picker
        | GoldenFamily::Component
        | GoldenFamily::SettingsPage
        | GoldenFamily::WidgetScreen
        | GoldenFamily::PeriodPage
        | GoldenFamily::WeekPage
        | GoldenFamily::ConflictSchedule => None,
    };
    let border_rgb8 = match target.theme {
        ThemeVariant::GlassLight => Some(glass_border_rgb8(false)),
        ThemeVariant::GlassDark => Some(glass_border_rgb8(true)),
        ThemeVariant::ClassicLight
        | ThemeVariant::ClassicDark
        | ThemeVariant::CustomLight
        | ThemeVariant::CustomDark => None,
    };
    let growth_direction = border_rgb8.map(|rgb| {
        border_growth_direction([
            rgb[0] as f32 / 255.0,
            rgb[1] as f32 / 255.0,
            rgb[2] as f32 / 255.0,
        ])
    });
    TargetMeta {
        pane_outline,
        border_rgb8,
        growth_direction,
    }
}

/// 主页 tab 场景投影 (shell::tabs::Tab 的金像侧别名, 避免壳枚举进目标表签名)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GoldenTab {
    Schedule,
    Today,
    Manage,
    Mine,
}

impl GoldenTab {
    pub fn slug(self) -> &'static str {
        match self {
            GoldenTab::Schedule => "schedule",
            GoldenTab::Today => "today",
            GoldenTab::Manage => "manage",
            GoldenTab::Mine => "mine",
        }
    }
    pub fn to_shell(self) -> sleepy_app::shell::tabs::Tab {
        match self {
            GoldenTab::Schedule => sleepy_app::shell::tabs::Tab::Schedule,
            GoldenTab::Today => sleepy_app::shell::tabs::Tab::Today,
            GoldenTab::Manage => sleepy_app::shell::tabs::Tab::Manage,
            GoldenTab::Mine => sleepy_app::shell::tabs::Tab::Mine,
        }
    }
}

fn tab_from_id(id: &str) -> GoldenTab {
    match id {
        "schedule" => GoldenTab::Schedule,
        "today" => GoldenTab::Today,
        "manage" => GoldenTab::Manage,
        "mine" => GoldenTab::Mine,
        other => panic!("scenes.json 未知 tab: {other}"),
    }
}

fn theme_from_id(id: &str) -> ThemeVariant {
    match id {
        "classic_light" => ThemeVariant::ClassicLight,
        "classic_dark" => ThemeVariant::ClassicDark,
        "glass_light" => ThemeVariant::GlassLight,
        "glass_dark" => ThemeVariant::GlassDark,
        "custom_light" => ThemeVariant::CustomLight,
        "custom_dark" => ThemeVariant::CustomDark,
        other => panic!("scenes.json 未知 theme: {other}"),
    }
}

fn form_from_id(id: &str) -> WidgetForm {
    match id {
        "today" => WidgetForm::Today,
        "two_day" => WidgetForm::TwoDay,
        "week_list" => WidgetForm::WeekList,
        "week_view" => WidgetForm::WeekView,
        "week_grid" => WidgetForm::WeekGrid,
        other => panic!("scenes.json 未知 widget form: {other}"),
    }
}

/// verify-2 单元7: 场景真源 = tests/golden/scenes.json (与目标表同目录,
/// include_str 编译期内嵌, 无运行时文件依赖)。P0 组 enabled=true 展开成
/// 目标; P1 组 enabled=false 只列提案, 修复批 B 接线后置 true。
pub fn scenes_doc() -> serde_json::Value {
    serde_json::from_str(include_str!("scenes.json")).expect("scenes.json 必须是合法 JSON")
}

fn layout_size(doc: &serde_json::Value, name: &str) -> (u32, u32) {
    let l = &doc["layouts"][name];
    (
        l["width"].as_u64().expect("layout width") as u32,
        l["height"].as_u64().expect("layout height") as u32,
    )
}

fn tier_size(doc: &serde_json::Value, name: &str) -> (u32, u32) {
    let t = &doc["widget_tiers"][name];
    (
        t["width"].as_u64().expect("tier width") as u32,
        t["height"].as_u64().expect("tier height") as u32,
    )
}

/// 全量目标表 (确定性排序, 契约锁 ids_are_unique_and_deterministically_sorted)。
/// 展开规则: shell_tab = layouts × tabs × themes; nav_form = variants ×
/// screens × themes; widget = forms × tiers × themes (fixture=long_names
/// 换竖排极矮卡夹具)。
pub fn golden_targets() -> Vec<GoldenTarget> {
    let doc = scenes_doc();
    let all_themes: Vec<ThemeVariant> = doc["themes"]
        .as_array()
        .expect("themes 数组")
        .iter()
        .map(|t| theme_from_id(t["id"].as_str().expect("theme id")))
        .collect();
    let group_themes = |g: &serde_json::Value| -> Vec<ThemeVariant> {
        match &g["themes"] {
            serde_json::Value::String(s) if s == "all" => all_themes.clone(),
            serde_json::Value::Array(a) => a
                .iter()
                .map(|v| theme_from_id(v.as_str().expect("theme id")))
                .collect(),
            // nav_form 组主题在 variants[].themes 里逐变体给出, 无组级字段。
            serde_json::Value::Null if g["kind"].as_str() == Some("nav_form") => Vec::new(),
            _ => panic!("group themes 必须是 \"all\" 或 id 数组 (nav_form 例外)"),
        }
    };
    let mut out = Vec::new();
    for g in doc["groups"].as_array().expect("groups 数组") {
        if !g["enabled"].as_bool().unwrap_or(false) {
            continue; // P1 提案组: 渲染入口未接线, 不产目标 (blocked_by 记档)。
        }
        let themes = group_themes(g);
        match g["kind"].as_str().expect("group kind") {
            "shell_tab" => {
                for layout in g["layouts"].as_array().expect("layouts") {
                    let lname = layout.as_str().expect("layout id");
                    let (width, height) = layout_size(&doc, lname);
                    for tab in g["tabs"].as_array().expect("tabs") {
                        let tab = tab_from_id(tab.as_str().expect("tab id"));
                        for theme in &themes {
                            out.push(GoldenTarget {
                                id: leak_id(format!(
                                    "shell/{lname}/{}/{}.png",
                                    tab.slug(),
                                    theme.slug()
                                )),
                                family: GoldenFamily::Shell,
                                theme: *theme,
                                widget_form: None,
                                width,
                                height,
                                seed: GOLDEN_SEED,
                                tab: Some(tab),
                                nav_dock: false,
                                long_names: false,
                                header_variant: "default",
                                dropdown_component: None,
                                picker_component: None,
                                component_family: None,
                                component_form: None,
                                settings_route: None,
                                period_route: None,
                            });
                        }
                    }
                }
            }
            "nav_form" => {
                let (width, height) = layout_size(&doc, "single_pane");
                for v in g["variants"].as_array().expect("variants") {
                    let form = v["form"].as_str().expect("nav form id");
                    let nav_dock = v["nav_dock"].as_bool().expect("nav_dock");
                    let vthemes: Vec<ThemeVariant> = v["themes"]
                        .as_array()
                        .expect("variant themes")
                        .iter()
                        .map(|t| theme_from_id(t.as_str().expect("theme id")))
                        .collect();
                    for screen in g["screens"].as_array().expect("screens") {
                        let tab = tab_from_id(screen.as_str().expect("screen id"));
                        for theme in &vthemes {
                            out.push(GoldenTarget {
                                id: leak_id(format!(
                                    "nav/{form}/{}/{}.png",
                                    tab.slug(),
                                    theme.slug()
                                )),
                                family: GoldenFamily::Nav,
                                theme: *theme,
                                widget_form: None,
                                width,
                                height,
                                seed: GOLDEN_SEED,
                                tab: Some(tab),
                                nav_dock,
                                long_names: false,
                                header_variant: "default",
                                dropdown_component: None,
                                picker_component: None,
                                component_family: None,
                                component_form: None,
                                settings_route: None,
                                period_route: None,
                            });
                        }
                    }
                }
            }
            "widget" => {
                let prefix = g
                    .get("id_prefix")
                    .and_then(|v| v.as_str())
                    .unwrap_or("widget");
                let long_names = g["fixture"].as_str() == Some("long_names");
                for form in g["forms"].as_array().expect("forms") {
                    let form = form_from_id(form.as_str().expect("form id"));
                    for tier in g["tiers"].as_array().expect("tiers") {
                        let tname = tier.as_str().expect("tier id");
                        let (width, height) = tier_size(&doc, tname);
                        for theme in &themes {
                            out.push(GoldenTarget {
                                id: leak_id(format!(
                                    "{prefix}/{}/{tname}/{}.png",
                                    form.slug(),
                                    theme.slug()
                                )),
                                family: GoldenFamily::Widget,
                                theme: *theme,
                                widget_form: Some(form),
                                width,
                                height,
                                seed: GOLDEN_SEED,
                                tab: None,
                                nav_dock: false,
                                long_names,
                                header_variant: "default",
                                dropdown_component: None,
                                picker_component: None,
                                component_family: None,
                                component_form: None,
                                settings_route: None,
                                period_route: None,
                            });
                        }
                    }
                }
            }
            "dropdown" => {
                // B05 组件场景: 组级 width/height 为组件外框逻辑尺寸,
                // components × themes 展开; 基线图不入库, 新场景只拍 actual。
                let width = g["width"].as_u64().expect("dropdown width") as u32;
                let height = g["height"].as_u64().expect("dropdown height") as u32;
                for component in g["components"].as_array().expect("components") {
                    let component =
                        dropdown_component_from_id(component.as_str().expect("component id"));
                    for theme in &themes {
                        out.push(GoldenTarget {
                            id: leak_id(format!(
                                "dropdown/{}/{}.png",
                                component.slug(),
                                theme.slug()
                            )),
                            family: GoldenFamily::Dropdown,
                            theme: *theme,
                            widget_form: None,
                            width,
                            height,
                            seed: GOLDEN_SEED,
                            tab: None,
                            nav_dock: false,
                            long_names: false,
                            header_variant: "default",
                            dropdown_component: Some(component),
                            picker_component: None,
                            component_family: None,
                            component_form: None,
                            settings_route: None,
                            period_route: None,
                        });
                    }
                }
            }
            "schedule_header_variant" | "schedule_float_variant" => {
                let family = if g["kind"] == "schedule_float_variant" {
                    "float_card"
                } else {
                    "schedule_header"
                };
                for layout in g["layouts"].as_array().expect("layouts") {
                    let lname = layout.as_str().expect("layout id");
                    let (width, height) = layout_size(&doc, lname);
                    for variant in g["variants"].as_array().expect("variants") {
                        let variant = variant.as_str().expect("header variant id");
                        for theme in &themes {
                            out.push(GoldenTarget {
                                id: leak_id(format!(
                                    "shell/{family}/{variant}/{lname}/{}.png",
                                    theme.slug()
                                )),
                                family: GoldenFamily::Shell,
                                theme: *theme,
                                widget_form: None,
                                width,
                                height,
                                seed: GOLDEN_SEED,
                                tab: Some(GoldenTab::Schedule),
                                nav_dock: false,
                                long_names: false,
                                header_variant: leak_id(variant.to_string()),
                                dropdown_component: None,
                                picker_component: None,
                                component_family: None,
                                component_form: None,
                                settings_route: None,
                                period_route: None,
                            });
                        }
                    }
                }
            }
            "conflict_schedule_variant" => {
                // 第 4 步(G13-conflict): 冲突叠层课表网格场景, 布局/变体/
                // 主题三层展开, 与 schedule_header_variant 同一套写法
                // (header_variant 字段复用做场景选择键, 不新增字段)。
                for layout in g["layouts"].as_array().expect("layouts") {
                    let lname = layout.as_str().expect("layout id");
                    let (width, height) = layout_size(&doc, lname);
                    for variant in g["variants"].as_array().expect("variants") {
                        let variant = variant.as_str().expect("conflict scene id");
                        for theme in &themes {
                            out.push(GoldenTarget {
                                id: leak_id(format!(
                                    "shell/conflict_layers/{variant}/{lname}/{}.png",
                                    theme.slug()
                                )),
                                family: GoldenFamily::ConflictSchedule,
                                theme: *theme,
                                widget_form: None,
                                width,
                                height,
                                seed: GOLDEN_SEED,
                                tab: None,
                                nav_dock: false,
                                long_names: false,
                                header_variant: leak_id(variant.to_string()),
                                dropdown_component: None,
                                picker_component: None,
                                component_family: None,
                                component_form: None,
                                settings_route: None,
                                period_route: None,
                            });
                        }
                    }
                }
            }
            "widget_header_variant" => {
                for form in g["forms"].as_array().expect("forms") {
                    let form = form_from_id(form.as_str().expect("form id"));
                    for tier in g["tiers"].as_array().expect("tiers") {
                        let tname = tier.as_str().expect("tier id");
                        let (width, height) = tier_size(&doc, tname);
                        for variant in g["variants"].as_array().expect("variants") {
                            let variant = variant.as_str().expect("header variant id");
                            for theme in &themes {
                                out.push(GoldenTarget {
                                    id: leak_id(format!(
                                        "widget/header/{}/{variant}/{tname}/{}.png",
                                        form.slug(),
                                        theme.slug()
                                    )),
                                    family: GoldenFamily::Widget,
                                    theme: *theme,
                                    widget_form: Some(form),
                                    width,
                                    height,
                                    seed: GOLDEN_SEED,
                                    tab: None,
                                    nav_dock: false,
                                    long_names: false,
                                    header_variant: leak_id(variant.to_string()),
                                    dropdown_component: None,
                                    picker_component: None,
                                    component_family: None,
                                    component_form: None,
                                    settings_route: None,
                                    period_route: None,
                                });
                            }
                        }
                    }
                }
            }
            "picker" => {
                // B04 组件场景: 组级 width/height 为组件外框逻辑尺寸,
                // components × themes 展开; 基线图不入库, 新场景只拍 actual。
                let width = g["width"].as_u64().expect("picker width") as u32;
                let height = g["height"].as_u64().expect("picker height") as u32;
                for component in g["components"].as_array().expect("components") {
                    let component =
                        picker_component_from_id(component.as_str().expect("component id"));
                    for theme in &themes {
                        out.push(GoldenTarget {
                            id: leak_id(format!(
                                "picker/{}/{}.png",
                                component.slug(),
                                theme.slug()
                            )),
                            family: GoldenFamily::Picker,
                            theme: *theme,
                            widget_form: None,
                            width,
                            height,
                            seed: GOLDEN_SEED,
                            tab: None,
                            nav_dock: false,
                            long_names: false,
                            header_variant: "default",
                            dropdown_component: None,
                            picker_component: Some(component),
                            component_family: None,
                            component_form: None,
                            settings_route: None,
                            period_route: None,
                        });
                    }
                }
            }
            "component" if g.get("components").is_some() => {
                // B03 组件场景: 组级 width/height 为组件外框逻辑尺寸,
                // components × themes 展开; 基线图不入库, 新场景只拍 actual。
                let width = g["width"].as_u64().expect("component width") as u32;
                let height = g["height"].as_u64().expect("component height") as u32;
                for component in g["components"].as_array().expect("components") {
                    let component =
                        component_family_from_id(component.as_str().expect("component id"));
                    for theme in &themes {
                        out.push(GoldenTarget {
                            id: leak_id(format!(
                                "component/{}/{}.png",
                                component.slug(),
                                theme.slug()
                            )),
                            family: GoldenFamily::Component,
                            theme: *theme,
                            widget_form: None,
                            width,
                            height,
                            seed: GOLDEN_SEED,
                            tab: None,
                            nav_dock: false,
                            long_names: false,
                            header_variant: "default",
                            dropdown_component: None,
                            picker_component: None,
                            component_family: Some(component),
                            component_form: None,
                            settings_route: None,
                            period_route: None,
                        });
                    }
                }
            }
            "component" => {
                // B02: 组件族 (分段切换器) × 形态 × 主题 (经典/玻璃 × 深浅)。
                let (width, height) = layout_size(&doc, "component");
                for form in g["forms"].as_array().expect("forms") {
                    let form = component_form_from_id(form.as_str().expect("form id"));
                    for theme in &themes {
                        out.push(GoldenTarget {
                            id: leak_id(format!("component/{}/{}.png", form.slug(), theme.slug())),
                            family: GoldenFamily::Component,
                            theme: *theme,
                            widget_form: None,
                            width,
                            height,
                            seed: GOLDEN_SEED,
                            tab: None,
                            nav_dock: false,
                            long_names: false,
                            header_variant: "default",
                            dropdown_component: None,
                            picker_component: None,
                            component_family: None,
                            component_form: Some(form),
                            settings_route: None,
                            period_route: None,
                        });
                    }
                }
            }
            "settings" => {
                // B06: 设置子页整页场景, 只收已有独立绘制入口的路由 (settings_route_from_id
                // 对未接线路由 panic, 防止静默漏判); 画布尺寸复用单栏壳尺寸。
                let (width, height) = layout_size(&doc, "single_pane");
                for route in g["routes"].as_array().expect("routes") {
                    let route = settings_route_from_id(route.as_str().expect("route id"));
                    for theme in &themes {
                        out.push(GoldenTarget {
                            id: leak_id(format!("component/{}/{}.png", route.slug(), theme.slug())),
                            family: GoldenFamily::SettingsPage,
                            theme: *theme,
                            widget_form: None,
                            width,
                            height,
                            seed: GOLDEN_SEED,
                            tab: None,
                            nav_dock: false,
                            long_names: false,
                            header_variant: "default",
                            dropdown_component: None,
                            picker_component: None,
                            component_family: None,
                            component_form: None,
                            settings_route: Some(route),
                            period_route: None,
                        });
                    }
                }
                // B06 增补: 提醒页整页比单栏画布高(每日提醒/上课免打扰/权限与后台
                // 运行三卡叠加), 单屏截图看不到底部两卡。画布尺寸不变, 只加一个
                // 滚动到底部的场景核对三卡都能画出 (header_variant 复用既有字段,
                // "scroll_bottom" 只在 Reminder 路由下被 paint_settings_page_frame 消费)。
                for theme in &themes {
                    out.push(GoldenTarget {
                        id: leak_id(format!(
                            "component/settings_reminder_scroll_bottom/{}.png",
                            theme.slug()
                        )),
                        family: GoldenFamily::SettingsPage,
                        theme: *theme,
                        widget_form: None,
                        width,
                        height,
                        seed: GOLDEN_SEED,
                        tab: None,
                        nav_dock: false,
                        long_names: false,
                        header_variant: "scroll_bottom",
                        dropdown_component: None,
                        picker_component: None,
                        component_family: None,
                        component_form: None,
                        settings_route: Some(SettingsRoute::Reminder),
                        period_route: None,
                    });
                }
            }
            "period_page" => {
                // C09g 第 8 步: 作息表页六个场景(列表整页/编辑整页/保存预览弹窗/
                // 删除确认弹窗/复制命名弹窗/分享面板), 只收已有独立绘制入口的路由
                // (period_route_from_id 对未接线路由 panic); 画布尺寸复用单栏壳
                // 尺寸, 与 settings 分支同口径。固定种子夹具(两张作息表/12 节课表/
                // 课程等)在 paint_period_page_frame 内按路由构造, 不取当前时间。
                let (width, height) = layout_size(&doc, "single_pane");
                for route in g["routes"].as_array().expect("routes") {
                    let route = period_route_from_id(route.as_str().expect("route id"));
                    for theme in &themes {
                        out.push(GoldenTarget {
                            id: leak_id(format!("component/{}/{}.png", route.slug(), theme.slug())),
                            family: GoldenFamily::PeriodPage,
                            theme: *theme,
                            widget_form: None,
                            width,
                            height,
                            seed: GOLDEN_SEED,
                            tab: None,
                            nav_dock: false,
                            long_names: false,
                            header_variant: "default",
                            dropdown_component: None,
                            picker_component: None,
                            component_family: None,
                            component_form: None,
                            settings_route: None,
                            period_route: Some(route),
                        });
                    }
                }
            }
            "week_page" => {
                // B06: 周视图整页, variants[] 给出宽度变体 (normal/narrow), narrow 用于核对
                // WeekStrip 日期胶囊在窄宽度下的换行。
                for variant in g["variants"].as_array().expect("variants") {
                    let vname = variant["id"].as_str().expect("variant id");
                    let width = variant["width"].as_u64().expect("variant width") as u32;
                    let height = variant["height"].as_u64().expect("variant height") as u32;
                    for theme in &themes {
                        out.push(GoldenTarget {
                            id: leak_id(format!("shell/week_page/{vname}/{}.png", theme.slug())),
                            family: GoldenFamily::WeekPage,
                            theme: *theme,
                            widget_form: None,
                            width,
                            height,
                            seed: GOLDEN_SEED,
                            tab: None,
                            nav_dock: false,
                            long_names: false,
                            header_variant: "default",
                            dropdown_component: None,
                            picker_component: None,
                            component_family: None,
                            component_form: None,
                            settings_route: None,
                            period_route: None,
                        });
                    }
                }
            }
            "widget_screens" => {
                // 小组件画廊/管理子页整页场景: 复用 settings 组同款单栏壳尺寸
                // (这两页在生产里也是单栏壳内的子页, 不是独立窗口)。场景列表
                // 由 scenes.json 的 scenarios 字段给出, 场景 id 直接存进
                // header_variant, paint_widget_screen_frame 按字面值分叉,
                // 不必再建一套场景枚举/from_id(settings 组 route 需要强类型是
                // 因为要转手给生产 SettingsRoute 参数, 这里四个场景各自内联
                // 拼装生产函数的入参, 没有对应的生产枚举可转)。
                let (width, height) = layout_size(&doc, "single_pane");
                for scenario in g["scenarios"].as_array().expect("scenarios") {
                    let scenario = scenario.as_str().expect("scenario id");
                    let scenario = widget_screen_scenario_slug(scenario);
                    for theme in &themes {
                        out.push(GoldenTarget {
                            id: leak_id(format!("component/{scenario}/{}.png", theme.slug())),
                            family: GoldenFamily::WidgetScreen,
                            theme: *theme,
                            widget_form: None,
                            width,
                            height,
                            seed: GOLDEN_SEED,
                            tab: None,
                            nav_dock: false,
                            long_names: false,
                            header_variant: scenario,
                            dropdown_component: None,
                            picker_component: None,
                            component_family: None,
                            component_form: None,
                            settings_route: None,
                            period_route: None,
                        });
                    }
                }
            }
            other => panic!("scenes.json 未知 kind: {other} (P1 组应 enabled=false)"),
        }
    }
    out.sort_by(|a, b| a.id.cmp(b.id));
    out
}

/// scenes.json 组件 id → DropdownComponent。
fn dropdown_component_from_id(id: &str) -> DropdownComponent {
    match id {
        "material_dropdown" => DropdownComponent::MaterialDropdown,
        "glass_dropdown" => DropdownComponent::GlassDropdown,
        other => panic!("scenes.json 未知 dropdown component: {other}"),
    }
}

/// scenes.json 组件 id → PickerComponent。
fn picker_component_from_id(id: &str) -> PickerComponent {
    match id {
        "date_picker" => PickerComponent::DatePicker,
        "time_picker" => PickerComponent::TimePicker,
        other => panic!("scenes.json 未知 picker component: {other}"),
    }
}

/// scenes.json 组件 id → ComponentFamily。
fn component_family_from_id(id: &str) -> ComponentFamily {
    if let Some(scene) = ImportScene::from_slug(id) {
        return ComponentFamily::P05(scene);
    }
    if let Some(scene) = DialogScene::from_slug(id) {
        return ComponentFamily::P09(scene);
    }
    match id {
        "p10_display_modes" => ComponentFamily::P10DisplayModes,
        "p10_slider_dragged" => ComponentFamily::P10SliderDragged,
        "p10_segmented_held" => ComponentFamily::P10SegmentedHeld,
        "p10_menu_held" => ComponentFamily::P10MenuHeld,
        "p10_menu_scrolled" => ComponentFamily::P10MenuScrolled,
        "p10_menu_opening" => ComponentFamily::P10MenuOpening,
        "p10_menu_closing" => ComponentFamily::P10MenuClosing,
        "p10_action_held" => ComponentFamily::P10ActionHeld,
        "p10_actions_disabled" => ComponentFamily::P10ActionsDisabled,
        "p10_period_held" => ComponentFamily::P10PeriodHeld,
        "p10_days_expanded" => ComponentFamily::P10DaysExpanded,
        "p10_about_page" => ComponentFamily::P10AboutPage,
        "p10_appearance_page" => ComponentFamily::P10AppearancePage,
        "p10_reminder_page" => ComponentFamily::P10ReminderPage,
        "expandable_card" => ComponentFamily::ExpandableCard,
        "subpage_shell" => ComponentFamily::SubpageShell,
        "widget_edit" => ComponentFamily::WidgetEdit,
        "widget_edit_preview_today_sample" => ComponentFamily::WidgetEditPreviewTodaySample,
        "widget_edit_preview_today_nearest" => ComponentFamily::WidgetEditPreviewTodayNearest,
        "widget_edit_preview_week_grid_small" => ComponentFamily::WidgetEditPreviewWeekGridSmall,
        "widget_edit_preview_week_grid_small_empty" => {
            ComponentFamily::WidgetEditPreviewWeekGridSmallEmpty
        }
        "widget_edit_preview_two_day_sample" => ComponentFamily::WidgetEditPreviewTwoDaySample,
        "widget_edit_preview_two_day_nearest" => ComponentFamily::WidgetEditPreviewTwoDayNearest,
        "widget_edit_preview_two_day_normal" => ComponentFamily::WidgetEditPreviewTwoDayNormal,
        "widget_edit_behavior_default" => ComponentFamily::WidgetEditBehaviorDefault,
        "widget_edit_behavior_click_through" => ComponentFamily::WidgetEditBehaviorClickThrough,
        "jw_import_capture_bar_idle" => ComponentFamily::JwImportCaptureBarIdle,
        "jw_import_capture_bar_capturing" => ComponentFamily::JwImportCaptureBarCapturing,
        "sg_interaction_dialog_alert" => ComponentFamily::JwSgAlertDialog,
        "sg_interaction_dialog_prompt" => ComponentFamily::JwSgPromptDialog,
        "sg_interaction_dialog_selection" => ComponentFamily::JwSgSelectionDialog,
        "jw_glass_toolbar_collapsed" => ComponentFamily::JwGlassToolbarCollapsed,
        "jw_glass_toolbar_expanded" => ComponentFamily::JwGlassToolbarExpanded,
        "jw_glass_toolbar_production_rest" => ComponentFamily::JwGlassToolbarProductionRest,
        "jw_glass_toolbar_production_lifted" => ComponentFamily::JwGlassToolbarProductionLifted,
        "jw_glass_capture_production" => ComponentFamily::JwGlassCaptureProduction,
        "jw_glass_capture_bar" => ComponentFamily::JwGlassCaptureBar,
        "about_update_dialog_available" => ComponentFamily::AboutUpdateDialogAvailable,
        "about_update_dialog_failed" => ComponentFamily::AboutUpdateDialogFailed,
        "edit_table_normal" => ComponentFamily::EditTableNormal,
        "edit_table_slots_expanded" => ComponentFamily::EditTableSlotsExpanded,
        "edit_table_error" => ComponentFamily::EditTableError,
        "edit_table_new" => ComponentFamily::EditTableNew,
        "school_select_city_list" => ComponentFamily::SchoolSelectCityList,
        "school_select_search_results" => ComponentFamily::SchoolSelectSearchResults,
        "float_actions_row" => ComponentFamily::FloatActionsRow,
        "float_actions_stacked" => ComponentFamily::FloatActionsStacked,
        "bottom_sheet_material" => ComponentFamily::BottomSheetMaterial,
        other => panic!("scenes.json 未知 component: {other}"),
    }
}

/// id 集合在进程生命周期内固定 (每目标一条, 一次性泄漏换 'static 简洁签名)。
fn leak_id(id: String) -> &'static str {
    Box::leak(id.into_boxed_str())
}

// ==================== host-runtime 义务 11 (u11t): 真实离屏截屏 ====================
// 帧组装 = lib 级绘制面直组 (ShellApp 为 bin-only, 集成测试不可构造):
// 主壳帧走 decide_shell_frame + split_geometry/show_rail/show_bottom_nav +
// show_schedule_page/show_today_page; 小窗五形态走 render::widgets_paint 单点。
// GPU 执行只在 CI xvfb+llvmpipe (harness #[ignore]); 本机纯 CPU 只验帧组装非空。
// RT 硬约束 (glass-3 坑位 3): gamma Rgba8Unorm + mip_level_count=1;
// DPI 钉 1.0 (物理 px = 逻辑 dp); PNG 写 tests/golden/actual/<id>。

use sleepy_app::glass_host::pipeline::GlassHostState;
use sleepy_app::host::wiring::{decide_shell_frame, ShellFrameDecision};
use sleepy_app::render::conflict_paint::ConflictPaintConfig;
use sleepy_app::render::nav::{cover_pane_corners, show_bottom_nav, show_rail, NavStyle};
use sleepy_app::render::pages::{
    render_schedule_topbar, show_manage_tab_styled, show_schedule_page_dated, show_today_page,
    show_view_switcher, ScheduleCardStyle, ScheduleDateContext, SchedulePageEnv,
};
use sleepy_app::render::settings::show_mine_page;
use sleepy_app::render::widgets_paint::{
    show_today_widget, show_two_day_widget, show_week_grid_compact_widget, show_week_list_widget,
    show_week_view_widget, week_grid_max_node,
};
use sleepy_app::screens::schedule::ScheduleOverrideSession;
use sleepy_app::screens::today::model::{build_today_view_model, TodayInput};
use sleepy_app::shell::layout::{
    split_geometry, CARD_CORNER_RADIUS, DOCK_BOTTOM_FLOAT, DOCK_CAPSULE_HEIGHT, GUTTER_WIDTH,
    HALF_SPACING, OUTER_PADDING_HORIZONTAL, OUTER_PADDING_VERTICAL,
};
use sleepy_app::shell::tabs::TabSessionState;
use sleepy_app::theme::fonts::install_fonts;
use sleepy_app::theme::palette::{dark_scheme, light_scheme, WakeUpColorScheme};
use sleepy_app::widgets::forms::{WidgetFamily, WidgetScrollPolicy};
use sleepy_app::widgets::models::{DayData, TwoDayData, WeekData, WidgetData};
use sleepy_core::model::{Course, PeriodTable, TimeTable};
use sleepy_core::prefs::store::{JsonFilePrefs, UiStyle};
use sleepy_glass::pipeline::decide::PipelineTier;

/// 固定种子帧的墙钟: 2026-12-07 (周一) 10:00, 学期第 15 周。
/// 金像三要素之外的一切输入都由 GOLDEN_SEED 派生, 禁读真实时钟。
const GOLDEN_TODAY: (i32, u32, u32) = (2026, 12, 7);
const GOLDEN_NOW_MIN: i32 = 10 * 60;
/// Rail 宽 (main.rs:88 RAIL_WIDTH_DP 同值; bin 常量不可导入, 契约锁对表)。
const RAIL_WIDTH_DP: f32 = 80.0;
/// 贴底栏首帧高 (render::nav::ATTACHED_BAR_FALLBACK_DP 同值)。
const ATTACHED_BAR_DP: f32 = 80.0;

fn golden_date() -> chrono::NaiveDate {
    chrono::NaiveDate::from_ymd_opt(GOLDEN_TODAY.0, GOLDEN_TODAY.1, GOLDEN_TODAY.2).unwrap()
}

fn golden_now() -> chrono::NaiveDateTime {
    golden_date().and_hms_opt(10, 0, 0).unwrap()
}

/// 种子课表: 学期 2026-08-31 起 20 周, 12 节/天, 默认作息。
fn golden_table() -> TimeTable {
    TimeTable {
        id: 1,
        name: "金像课表".to_string(),
        start_date: "2026-08-31".to_string(),
        max_week: 20,
        nodes_per_day: 12,
        time_json: sleepy_core::time_table::DEFAULT_TIME_JSON.to_string(),
        is_default: true,
        ..TimeTable::default()
    }
}

/// 种子课程: 周一到周五每天两门 (1-2 节 / 3-4 节), 组色 AUTO。
/// 色相走 stable_hue(group_id) 确定派生, 与 GOLDEN_SEED 一样跨 runner 稳定。
fn golden_courses() -> Vec<Course> {
    let names = [
        ("高等数学", "教一101"),
        ("线性代数", "教二203"),
        ("大学英语", "外语楼305"),
        ("数据结构", "信息楼402"),
        ("体育", "操场"),
    ];
    let mut out = Vec::new();
    let mut id = 1i64;
    for (day, (name, room)) in names.iter().enumerate() {
        for (start, suffix) in [(1i32, "A"), (3i32, "B")] {
            out.push(Course {
                id,
                group_id: format!("golden-g{day}-{start}"),
                table_id: 1,
                course_name: format!("{name}{suffix}"),
                teacher: format!("教师{}", id),
                room: room.to_string(),
                day: day as i32 + 1,
                start_node: start,
                step: 2,
                start_week: 1,
                end_week: 20,
                color_mode: 1,
                ..Course::default()
            });
            id += 1;
        }
    }
    out
}

/// 主题变体 → (scheme, dark, ui_style)。色板单点 light/dark_scheme,
/// 玻璃档换 UiStyle 输入, 不改色值 (ThemeResolution 同口径)。
fn theme_faces(theme: ThemeVariant) -> (WakeUpColorScheme, bool, UiStyle) {
    match theme {
        ThemeVariant::ClassicLight => (light_scheme(), false, UiStyle::Classic),
        ThemeVariant::ClassicDark => (dark_scheme(), true, UiStyle::Classic),
        ThemeVariant::GlassLight => (light_scheme(), false, UiStyle::LiquidGlass),
        ThemeVariant::GlassDark => (dark_scheme(), true, UiStyle::LiquidGlass),
        ThemeVariant::CustomLight => (custom_scheme(false), false, UiStyle::Classic),
        ThemeVariant::CustomDark => (custom_scheme(true), true, UiStyle::Classic),
    }
}

/// 自定义主题夹具: scenes.json custom_theme_fixture 逐字段进 CustomTheme
/// (基线 CustomThemeEditorScreen.kt:102-111 默认草稿), 色板派生走
/// CustomSchemeDeriver::derive 单点, 与 theme/mode.rs resolve_scheme 同口径。
fn custom_fixture() -> sleepy_app::theme::custom::CustomTheme {
    let f = &scenes_doc()["custom_theme_fixture"];
    sleepy_app::theme::custom::CustomTheme {
        id: f["id"].as_str().expect("fixture id").to_string(),
        name: f["name"].as_str().expect("fixture name").to_string(),
        primary: f["primary"].as_str().expect("fixture primary").to_string(),
        secondary: f["secondary"]
            .as_str()
            .expect("fixture secondary")
            .to_string(),
        tertiary: f["tertiary"]
            .as_str()
            .expect("fixture tertiary")
            .to_string(),
        surface_hue: f["surface_hue"].as_f64().expect("fixture surface_hue"),
        surface_chroma: f["surface_chroma"]
            .as_f64()
            .expect("fixture surface_chroma"),
        created_at: 0,
    }
}

fn custom_scheme(dark: bool) -> WakeUpColorScheme {
    sleepy_app::theme::custom::CustomSchemeDeriver::derive(&custom_fixture(), dark)
}

/// 课卡中性底色 (main.rs course_neutral_argb 同式: secondaryContainer)。
fn neutral_argb(scheme: &WakeUpColorScheme) -> u32 {
    sleepy_app::theme::course_color::to_argb_color(scheme.secondary_container)
}

/// 逐课取色预算表: pick_course_color_int 单点, 先算后查
/// (Fn 闭包不可携带 &mut cache, main.rs paint_schedule 同款)。
fn course_colors(
    courses: &[Course],
    dark: bool,
    neutral: u32,
) -> std::collections::HashMap<i64, u32> {
    let mut cache = sleepy_app::theme::course_color::CourseColorCache::new();
    courses
        .iter()
        .map(|c| {
            (
                c.id,
                sleepy_app::theme::course_color::pick_course_color_int(
                    c, dark, neutral, false, None, &mut cache,
                ),
            )
        })
        .collect()
}

/// 组装好的离屏帧: tessellation 图元 + 字形纹理增量。
pub struct ComposedFrame {
    pub primitives: Vec<egui::epaint::ClippedPrimitive>,
    pub textures_delta: egui::TexturesDelta,
}

/// 帧组装 (纯 CPU): 固定种子数据 → lib 绘制面 → egui tessellate。
/// DPI 钉 1.0; screen_rect = 目标逻辑尺寸; 无指针输入，弹层先完成测量与淡入。
pub fn compose_target_frame(target: &GoldenTarget) -> ComposedFrame {
    let (scheme, dark, ui_style) = theme_faces(target.theme);
    let ctx = egui::Context::default();
    install_fonts(&ctx);
    ctx.set_pixels_per_point(1.0);
    // scenes.json declares Full for the offscreen glass fixtures. Production
    // obtains its tier from callback resources through the report callback.
    if ui_style == UiStyle::LiquidGlass {
        sleepy_app::render::settings::set_settings_material_tier(&ctx, Some(PipelineTier::Full));
    }
    // 主题视觉态与 scheme 同源 (玻璃 Dock 装配读 global_style dark_mode,
    // 必须与目标主题一致, 否则暗色目标拿到浅色 Dock 参数)。
    ctx.set_visuals(if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    });
    let w = target.width as f32;
    let h = target.height as f32;
    let scheme2 = scheme;
    let make_input = || egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(w, h),
        )),
        ..Default::default()
    };
    let paint = |ui: &mut egui::Ui| match target.family {
        GoldenFamily::Shell | GoldenFamily::Nav => paint_shell_frame(
            ui,
            &scheme2,
            dark,
            ui_style,
            w,
            h,
            target.tab.unwrap_or(GoldenTab::Schedule),
            target.nav_dock,
            target.header_variant,
        ),
        GoldenFamily::Widget => paint_widget_frame(
            ui,
            &scheme2,
            dark,
            ui_style,
            target.widget_form.expect("widget target form"),
            target.long_names,
            w,
            h,
            target.header_variant,
        ),
        GoldenFamily::Dropdown => paint_dropdown_frame(
            ui,
            &scheme2,
            ui_style,
            target.dropdown_component.expect("dropdown component"),
            w,
            h,
        ),
        GoldenFamily::Picker => paint_picker_frame(
            ui,
            &scheme2,
            ui_style,
            target.picker_component.expect("picker component"),
            w,
            h,
        ),
        GoldenFamily::Component if target.component_family.is_some() => paint_component_frame(
            ui,
            &scheme2,
            dark,
            ui_style,
            target.component_family.expect("component family"),
            w,
            h,
        ),
        GoldenFamily::Component => paint_segmented_component_frame(
            ui,
            &scheme2,
            ui_style,
            target.component_form.expect("component target form"),
            w,
            h,
        ),
        GoldenFamily::SettingsPage => paint_settings_page_frame(
            ui,
            &scheme2,
            ui_style,
            target.settings_route.expect("settings route"),
            w,
            h,
            target.header_variant,
        ),
        GoldenFamily::PeriodPage => paint_period_page_frame(
            ui,
            &scheme2,
            ui_style,
            target.period_route.expect("period page route"),
            w,
            h,
        ),
        GoldenFamily::WeekPage => paint_week_page_frame(ui, &scheme2, dark, w, h),
        GoldenFamily::ConflictSchedule => {
            paint_conflict_schedule_frame(ui, &scheme2, ui_style, dark, w, h, target.header_variant)
        }
        GoldenFamily::WidgetScreen => {
            paint_widget_screen_frame(ui, &scheme2, ui_style, target.header_variant, w, h)
        }
    };
    let mut final_input = make_input();
    let mut warmup_textures_delta = None;
    if let Some(ComponentFamily::P05(_)) = target.component_family {
        let mut textures = egui::TexturesDelta::default();
        for frame in 0..3 {
            let mut input = make_input();
            input.time = Some(f64::from(frame) * 0.1);
            let mut output = ctx.run_ui(input, paint);
            textures = merge_frame_textures(textures, std::mem::take(&mut output.textures_delta));
        }
        final_input.time = Some(0.3);
        warmup_textures_delta = Some(textures);
    } else if let Some(ComponentFamily::P09(scene)) = target.component_family {
        let mut textures = egui::TexturesDelta::default();
        let mut stable = None;
        // Size, title wrapping, scroll bounds and chrome feedback must settle.
        // Preserve every atlas allocation and partial update in frame order.
        for frame in 0..6 {
            let mut input = make_input();
            input.time = Some(f64::from(frame) * 0.1);
            let mut output = ctx.run_ui(input, paint);
            textures = merge_frame_textures(textures, std::mem::take(&mut output.textures_delta));
            stable = Some(output);
        }
        if scene.has_pointer() {
            let pos = p09::pointer_position(
                stable.as_ref().unwrap(),
                scene,
                ui_style == UiStyle::LiquidGlass,
            );
            let button = |pressed| egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::default(),
            };
            let mut down = make_input();
            down.time = Some(1.0);
            down.events = vec![egui::Event::PointerMoved(pos), button(true)];
            textures = merge_frame_textures(textures, ctx.run_ui(down, paint).textures_delta);
            if scene == DialogScene::SlotTime {
                let mut up = make_input();
                up.time = Some(1.1);
                up.events = vec![button(false)];
                textures = merge_frame_textures(textures, ctx.run_ui(up, paint).textures_delta);
                // The click opens a second modal. Let its size and atlas settle.
                for frame in 0..6 {
                    let mut warmup = make_input();
                    warmup.time = Some(1.2 + f64::from(frame) * 0.1);
                    textures =
                        merge_frame_textures(textures, ctx.run_ui(warmup, paint).textures_delta);
                }
                final_input.time = Some(2.0);
            } else if scene == DialogScene::ActionsReleased {
                let mut held = make_input();
                held.time = Some(1.2);
                textures = merge_frame_textures(textures, ctx.run_ui(held, paint).textures_delta);
                let mut up = make_input();
                up.time = Some(1.3);
                up.events = vec![button(false)];
                textures = merge_frame_textures(textures, ctx.run_ui(up, paint).textures_delta);
                final_input.time = Some(3.3);
            } else {
                final_input.time = Some(1.12);
                final_input.events = vec![egui::Event::PointerMoved(pos + egui::vec2(2.0, 0.0))];
            }
        } else {
            final_input.time = Some(1.0);
        }
        warmup_textures_delta = Some(textures);
    } else if matches!(
        target.period_route,
        Some(PeriodPageRoute::SavePreview)
            | Some(PeriodPageRoute::DeleteConfirm)
            | Some(PeriodPageRoute::NameDialog)
    ) {
        // 完整作息外壳需要收敛正文滚动高度和面板尺寸，保留每次纹理增量。
        let mut textures = egui::TexturesDelta::default();
        for frame in 0..6 {
            let mut warmup = make_input();
            warmup.time = Some(f64::from(frame) * 0.1);
            textures = merge_frame_textures(textures, ctx.run_ui(warmup, paint).textures_delta);
        }
        final_input.time = Some(1.0);
        warmup_textures_delta = Some(textures);
    } else if matches!(
        target.component_family,
        Some(
            ComponentFamily::JwGlassToolbarProductionRest
                | ComponentFamily::JwGlassToolbarProductionLifted
                | ComponentFamily::JwGlassCaptureProduction
        )
    ) {
        // 长按经过等待、触发和抬起积分；提示卡预热字体与模糊纹理。
        // 首帧字体全量纹理与后续每帧增量依次合并。
        let lifted =
            target.component_family == Some(ComponentFamily::JwGlassToolbarProductionLifted);
        let mut textures = egui::TexturesDelta::default();
        for index in 0..18 {
            let mut input = make_input();
            input.time = Some(if index == 0 {
                0.0
            } else {
                0.5 + (index - 1) as f64 / 60.0
            });
            if lifted && index == 0 {
                let pos = egui::pos2(40.0, 32.0);
                input.events = vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed: true,
                        modifiers: egui::Modifiers::default(),
                    },
                ];
            }
            textures = merge_frame_textures(textures, ctx.run_ui(input, paint).textures_delta);
        }
        warmup_textures_delta = Some(textures);
        final_input.time = Some(0.8);
    }
    // 教务提示条、弹窗和既有分享夹具先让 Area 记住尺寸，再跳过淡入。
    else if matches!(
        target.component_family,
        Some(
            ComponentFamily::SchoolSelectCityList
                | ComponentFamily::SchoolSelectSearchResults
                | ComponentFamily::FloatActionsRow
                | ComponentFamily::FloatActionsStacked
                | ComponentFamily::BottomSheetMaterial
        )
    ) {
        // 新 Area 先测量，再让几何和淡入稳定；三帧字形增量按顺序合并。
        let mut warmup_input = make_input();
        warmup_input.time = Some(0.0);
        let warm = ctx.run_ui(warmup_input, paint).textures_delta;
        let mut settled_input = make_input();
        settled_input.time = Some(1.0);
        warmup_textures_delta = Some(merge_frame_textures(
            warm,
            ctx.run_ui(settled_input, paint).textures_delta,
        ));
        final_input.time = Some(2.0);
    } else if matches!(
        target.component_family,
        Some(
            ComponentFamily::P10SliderDragged
                | ComponentFamily::P10SegmentedHeld
                | ComponentFamily::P10MenuHeld
                | ComponentFamily::P10MenuScrolled
                | ComponentFamily::P10ActionHeld
                | ComponentFamily::P10PeriodHeld
        )
    ) {
        let mut warm = ctx.run_ui(make_input(), paint).textures_delta;
        let pos = ctx
            .data(|data| data.get_temp::<egui::Pos2>(p10_pointer_id()))
            .expect("P10 production widget target");
        if target.component_family == Some(ComponentFamily::P10MenuScrolled) {
            let mut wheel = make_input();
            wheel.events = vec![
                egui::Event::PointerMoved(pos),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0.0, -900.0),
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Wheel,
                    modifiers: egui::Modifiers::NONE,
                },
            ];
            warm = merge_frame_textures(warm, ctx.run_ui(wheel, paint).textures_delta);
            // ScrollArea consumes wheel input after painting the content. Let
            // its real smooth scroll finish before capturing the visible rows.
            for _ in 0..45 {
                warm = merge_frame_textures(warm, ctx.run_ui(make_input(), paint).textures_delta);
            }
            final_input.events = vec![egui::Event::PointerMoved(pos)];
        } else {
            let events = vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ];
            if target.component_family == Some(ComponentFamily::P10SliderDragged) {
                let mut press = make_input();
                press.events = events;
                warm = merge_frame_textures(warm, ctx.run_ui(press, paint).textures_delta);
                final_input.events = vec![egui::Event::PointerMoved(pos + egui::vec2(60.0, 0.0))];
            } else {
                final_input.events = events;
            }
        }
        warmup_textures_delta = Some(warm);
    } else if matches!(
        target.component_family,
        Some(ComponentFamily::JwImportCaptureBarCapturing)
            | Some(ComponentFamily::JwSgAlertDialog)
            | Some(ComponentFamily::JwSgPromptDialog)
            | Some(ComponentFamily::JwSgSelectionDialog)
            | Some(ComponentFamily::AboutUpdateDialogAvailable)
            | Some(ComponentFamily::AboutUpdateDialogFailed)
    ) || target.period_route == Some(PeriodPageRoute::ShareSheet)
        || matches!(
            target.header_variant,
            "float_lifted"
                | "p07_history_keep"
                | "p07_other_week"
                | "p07_week_start"
                | "p07_week_middle"
                | "p07_week_end"
                | "p07_switch_middle"
                | "p07_week_held"
                | "p07_action_held"
                | "p07_manage_held"
                | "p07_subpage_scrolled"
                | "p07_subpage_color_middle"
                | "p07_course_new"
                | "p07_course_edit"
                | "p07_course_quick"
                | "p07_tab_start"
                | "p07_tab_middle"
                | "p07_tab_end"
                | "p07_push_start"
                | "p07_push_middle"
                | "p07_push_end"
                | "p07_pop_start"
                | "p07_pop_middle"
                | "p07_pop_end"
        )
    {
        let mut warmup_input = make_input();
        warmup_input.time = Some(0.0);
        final_input.time = Some(if target.header_variant == "p07_pop_start" {
            3.0
        } else if target.header_variant == "p07_pop_middle" {
            3.04
        } else if target.header_variant == "p07_pop_end" {
            4.0
        } else if matches!(target.header_variant, "p07_tab_middle" | "p07_push_middle") {
            1.04
        } else if matches!(target.header_variant, "p07_tab_end" | "p07_push_end") {
            2.0
        } else if target.header_variant == "p07_switch_middle" {
            0.04
        } else if target.header_variant == "p07_subpage_color_middle" {
            0.06
        } else {
            1.0
        });
        let warmup = ctx.run_ui(warmup_input, paint);
        if target.header_variant == "p07_manage_held" {
            let label = sleepy_app::render::strings::resolve_string("manage_view_all_tables");
            let pos = warmup
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    egui::Shape::Text(t) if t.galley.job.text == label => {
                        Some(t.pos + t.galley.size() * 0.5)
                    }
                    _ => None,
                })
                .expect("P07 manage fixture paints its actual label");
            ctx.data_mut(|d| d.insert_temp(egui::Id::unique("p07-golden-press"), pos));
        }
        warmup_textures_delta = Some(warmup.textures_delta);
    } else if target.header_variant == "scroll_bottom" {
        // 提醒页首帧测量实际滚动范围，正式帧读取偏移。两帧共用字体图集。
        warmup_textures_delta = Some(ctx.run_ui(make_input(), paint).textures_delta);
    } else if target.family == GoldenFamily::ConflictSchedule
        && target.header_variant == "picker_three_open"
    {
        // Area 先测量尺寸，再让列表布局与淡入收敛。首帧创建的字体图集
        // 包含纯色几何也要用的白色像素，必须与后续增量一起交给新渲染器。
        let mut warmup_input = make_input();
        warmup_input.time = Some(0.0);
        let warm = ctx.run_ui(warmup_input, paint).textures_delta;
        let mut settled_input = make_input();
        settled_input.time = Some(1.0);
        warmup_textures_delta = Some(merge_frame_textures(
            warm,
            ctx.run_ui(settled_input, paint).textures_delta,
        ));
        final_input.time = Some(2.0);
    }
    if target.header_variant == "p07_switch_middle" {
        let mut input = make_input();
        input.time = Some(0.01);
        let delta = ctx.run_ui(input, paint).textures_delta;
        warmup_textures_delta = Some(merge_frame_textures(
            warmup_textures_delta.unwrap_or_default(),
            delta,
        ));
    }
    if matches!(
        target.header_variant,
        "p07_tab_start"
            | "p07_tab_middle"
            | "p07_tab_end"
            | "p07_push_start"
            | "p07_push_middle"
            | "p07_push_end"
            | "p07_pop_start"
            | "p07_pop_middle"
            | "p07_pop_end"
    ) {
        // The old tab is laid out at rest before changing the target at t=1.
        // Keep every warm-up atlas delta, including the incoming title's glyphs.
        for time in [0.5, 1.0] {
            let mut input = make_input();
            input.time = Some(time);
            let delta = ctx.run_ui(input, paint).textures_delta;
            warmup_textures_delta = Some(merge_frame_textures(
                warmup_textures_delta.unwrap_or_default(),
                delta,
            ));
        }
        if target.header_variant.starts_with("p07_pop_") {
            for time in [2.0, 3.0] {
                let mut input = make_input();
                input.time = Some(time);
                let delta = ctx.run_ui(input, paint).textures_delta;
                warmup_textures_delta = Some(merge_frame_textures(
                    warmup_textures_delta.unwrap_or_default(),
                    delta,
                ));
            }
        }
    }
    if matches!(
        target.header_variant,
        "p07_week_held" | "p07_action_held" | "p07_manage_held"
    ) {
        let pos = ctx
            .data_mut(|d| d.get_temp::<egui::Pos2>(egui::Id::unique("p07-golden-press")))
            .expect("P07 fixture must capture its live response");
        let mut down = make_input();
        down.time = Some(1.01);
        down.events = vec![
            egui::Event::PointerMoved(pos),
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: Default::default(),
            },
        ];
        let delta = ctx.run_ui(down, paint).textures_delta;
        warmup_textures_delta = Some(merge_frame_textures(
            warmup_textures_delta.unwrap_or_default(),
            delta,
        ));
        final_input.time = Some(1.5);
    }
    if matches!(
        target.header_variant,
        "p07_subpage_scrolled" | "p07_subpage_color_middle"
    ) {
        let mut scroll = make_input();
        scroll.time = Some(0.01);
        scroll.events = vec![
            egui::Event::PointerMoved(egui::pos2(w * 0.5, 240.0)),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, -180.0),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Wheel,
                modifiers: Default::default(),
            },
        ];
        let delta = ctx.run_ui(scroll, paint).textures_delta;
        warmup_textures_delta = Some(merge_frame_textures(
            warmup_textures_delta.unwrap_or_default(),
            delta,
        ));
    }
    let output = ctx.run_ui(final_input, paint);
    let primitives = ctx.tessellate(output.shapes, 1.0);
    let textures_delta = match warmup_textures_delta {
        Some(warmup) => merge_frame_textures(warmup, output.textures_delta),
        None => output.textures_delta,
    };
    ComposedFrame {
        primitives,
        textures_delta,
    }
}

fn merge_frame_textures(
    mut warmup: egui::TexturesDelta,
    mut frame: egui::TexturesDelta,
) -> egui::TexturesDelta {
    // 字体图集可能在热身帧创建，正式帧再局部更新。同一编号的增量须按帧追加。
    for (id, deltas) in std::mem::take(&mut frame.set) {
        warmup.set.entry(id).or_default().extend(deltas);
    }
    warmup.free.extend(std::mem::take(&mut frame.free));
    warmup
}

#[test]
fn same_texture_keeps_warmup_before_frame_updates() {
    use egui::{epaint::ImageDelta, Color32, ColorImage, TextureId, TextureOptions};

    let id = TextureId::Managed(0);
    let mut warmup = egui::TexturesDelta::default();
    let mut frame = egui::TexturesDelta::default();
    let image = |size| ColorImage::filled(size, Color32::WHITE);
    warmup.push(id, ImageDelta::full(image([2, 2]), TextureOptions::LINEAR));
    frame.push(
        id,
        ImageDelta::partial([1, 0], image([1, 1]), TextureOptions::LINEAR),
    );
    warmup.free(TextureId::Managed(1));
    frame.free(TextureId::Managed(2));

    let mut merged = merge_frame_textures(warmup, frame);
    let updates = merged.set.remove(&id).unwrap_or_default();
    let freed = std::mem::take(&mut merged.free);
    assert_eq!(updates.len(), 2);
    assert_eq!(updates[0].pos, None);
    assert_eq!(updates[1].pos, Some([1, 0]));
    assert!(freed.contains(&TextureId::Managed(1)));
    assert!(freed.contains(&TextureId::Managed(2)));
}

#[test]
fn p09_six_warmups_keep_atlas_allocation_and_every_partial_update() {
    use egui::{epaint::ImageDelta, Color32, ColorImage, TextureId, TextureOptions};
    let id = TextureId::Managed(0);
    let mut merged = egui::TexturesDelta::default();
    for index in 0..7 {
        let mut frame = egui::TexturesDelta::default();
        let image = ColorImage::filled(if index == 0 { [8, 1] } else { [1, 1] }, Color32::WHITE);
        frame.push(
            id,
            if index == 0 {
                ImageDelta::full(image, TextureOptions::LINEAR)
            } else {
                ImageDelta::partial([index, 0], image, TextureOptions::LINEAR)
            },
        );
        merged = merge_frame_textures(merged, frame);
    }
    let updates = merged.set.remove(&id).unwrap();
    assert_eq!(updates.len(), 7);
    assert_eq!(updates[0].pos, None);
    for (index, update) in updates.iter().enumerate().skip(1) {
        assert_eq!(update.pos, Some([index, 0]));
    }
}

/// 主壳静态首帧: decide_shell_frame 决策 → Rail/底栏 + 按 tab 的页面。
/// 会话以 start_view=cards 冷启动并选中 `tab` (双栏时右半显示该 tab,
/// 左半恒课表; 单栏时内容区为该 tab 页面)。nav_dock 是基线悬浮 Dock 开关,
/// 导航形态目标据此分叉贴底/悬浮; 无子页无弹层。玻璃档 dock 光学 pane 由
/// GlassHostState capture 链承载 (capture 帧), 本帧组装只画 nav 承载面。
#[allow(clippy::too_many_arguments)]
fn paint_shell_frame(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    dark: bool,
    ui_style: UiStyle,
    w: f32,
    h: f32,
    tab: GoldenTab,
    nav_dock: bool,
    header_variant: &'static str,
) {
    if header_variant.starts_with("p07_push_") || header_variant.starts_with("p07_pop_") {
        use sleepy_app::render::subpage_shell::{show_pinned_subpage, show_subpage_transition};
        let time = ui.input(|i| i.time);
        let target = if time < 1.0 || (header_variant.starts_with("p07_pop_") && time >= 3.0) {
            0
        } else {
            1
        };
        let glass = ui_style == UiStyle::LiquidGlass;
        show_subpage_transition(
            ui,
            egui::Id::unique("p07-route-scene"),
            egui::Id::unique(target),
            scheme.background,
            |ui| {
                show_pinned_subpage(
                    ui,
                    scheme,
                    sleepy_app::screens::mine::settings::layout::SettingsStyle::resolve(
                        glass, glass,
                    ),
                    if target == 0 {
                        "create_course"
                    } else {
                        "edit_course"
                    },
                    glass.then_some(PipelineTier::Full),
                    egui::Id::unique(("p07-route-body", target)),
                    |ui| {
                        for _ in 0..3 {
                            ui.label(sleepy_app::render::strings::resolve_string(
                                "course_field_name",
                            ));
                            ui.add_space(24.0);
                            ui.label(sleepy_app::render::strings::resolve_string(
                                "course_teacher",
                            ));
                            ui.add_space(24.0);
                        }
                    },
                );
            },
        );
        return;
    }
    if matches!(
        header_variant,
        "p07_tab_start" | "p07_tab_middle" | "p07_tab_end"
    ) {
        use sleepy_app::render::subpage_shell::{show_pinned_subpage, show_tab_content};
        let glass = ui_style == UiStyle::LiquidGlass;
        let selected = if ui.input(|i| i.time) < 1.0 { 0 } else { 1 };
        show_tab_content(
            ui,
            egui::Id::unique("p07-tab-scene"),
            egui::Id::unique(selected),
            scheme.background,
            |ui| {
                show_pinned_subpage(
                    ui,
                    scheme,
                    sleepy_app::screens::mine::settings::layout::SettingsStyle::resolve(
                        glass, glass,
                    ),
                    if selected == 0 {
                        "create_course"
                    } else {
                        "edit_course"
                    },
                    glass.then_some(PipelineTier::Full),
                    egui::Id::unique(("p07-tab-body", selected)),
                    |ui| {
                        ui.label(sleepy_app::render::strings::resolve_string(
                            "course_field_name",
                        ));
                        ui.add_space(32.0);
                        ui.label(sleepy_app::render::strings::resolve_string(
                            "course_teacher",
                        ));
                    },
                );
            },
        );
        return;
    }
    if matches!(
        header_variant,
        "p07_course_new" | "p07_course_edit" | "p07_course_quick"
    ) {
        let glass = ui_style == UiStyle::LiquidGlass;
        ui.painter()
            .rect_filled(ui.max_rect(), 0.0, scheme.background);
        sleepy_app::render::subpage_shell::show_course_editor_scaffold(
            ui,
            scheme,
            sleepy_app::screens::mine::settings::layout::SettingsStyle::resolve(glass, glass),
            glass.then_some(PipelineTier::Full),
            header_variant != "p07_course_quick",
            header_variant == "p07_course_edit",
            |ui| {
                ui.label(sleepy_app::render::strings::resolve_string(
                    "course_field_name",
                ));
            },
        );
        return;
    }
    if matches!(
        header_variant,
        "p07_subpage_scrolled" | "p07_subpage_color_middle"
    ) {
        use sleepy_app::render::subpage_shell::show_pinned_subpage;
        use sleepy_app::screens::mine::settings::layout::SettingsStyle;
        let glass = ui_style == UiStyle::LiquidGlass;
        let id = egui::Id::unique("p07-subpage-scene");
        ui.painter()
            .rect_filled(ui.max_rect(), 0.0, scheme.background);
        show_pinned_subpage(
            ui,
            scheme,
            SettingsStyle::resolve(glass, glass),
            "create_course",
            glass.then_some(PipelineTier::Full),
            id,
            |ui| {
                for _ in 0..20 {
                    ui.label(sleepy_app::render::strings::resolve_string(
                        "course_field_name",
                    ));
                    ui.add_space(56.0);
                }
            },
        );
        return;
    }
    let tab = if header_variant == "p07_manage_held" {
        GoldenTab::Manage
    } else {
        tab
    };
    let mut session = TabSessionState::new("cards");
    session.select(tab.to_shell());
    // core UiStyle → shell 接缝枚举 (prefs_bridge::to_shell_ui_style 单点)。
    let shell_style = sleepy_app::host::prefs_bridge::to_shell_ui_style(ui_style);
    // verify-2 D1: 玻璃档金像必须真开闸 — 玻璃主题注入 glass_available=true
    // 与 PipelineTier::Full (CI xvfb+llvmpipe 满血 WGSL 可用), 经典/自定义
    // 档保持 false/None。旧实现恒 false/None → 玻璃目标与经典逐像素相同。
    let glass = ui_style == UiStyle::LiquidGlass;
    let tier = if glass {
        Some(PipelineTier::Full)
    } else {
        None
    };
    let decision = decide_shell_frame(w, h, &session, nav_dock, shell_style, glass, 0.0);
    ui.painter()
        .rect_filled(ui.max_rect(), 0.0, scheme.background);
    let nav_style = NavStyle {
        scheme: *scheme,
        tier,
        locale: "zh",
    };
    let neutral = neutral_argb(scheme);
    let ShellFrameDecision::Main {
        split,
        nav_form,
        dock_bottom_inset: inset,
        ..
    } = decision
    else {
        return;
    };
    if split {
        let full = ui.max_rect();
        let rail_rect =
            egui::Rect::from_min_size(full.min, egui::vec2(RAIL_WIDTH_DP, full.height()));
        show_rail(ui, rail_rect, session.selected(), false, &nav_style);
        let content_area =
            egui::Rect::from_min_max(egui::pos2(full.min.x + RAIL_WIDTH_DP, full.min.y), full.max);
        let geometry = split_geometry(content_area.width(), content_area.height());
        let origin = egui::pos2(
            content_area.min.x + OUTER_PADDING_HORIZONTAL,
            content_area.min.y + OUTER_PADDING_VERTICAL,
        );
        let left = egui::Rect::from_min_size(
            origin,
            egui::vec2(geometry.half_width, geometry.content_height),
        );
        let gutter = egui::Rect::from_min_size(
            egui::pos2(left.max.x + HALF_SPACING, origin.y),
            egui::vec2(GUTTER_WIDTH, geometry.content_height),
        );
        let right = egui::Rect::from_min_size(
            egui::pos2(gutter.max.x + HALF_SPACING, origin.y),
            egui::vec2(geometry.half_width, geometry.content_height),
        );
        ui.painter()
            .rect_filled(left, CARD_CORNER_RADIUS, scheme.surface_container_low);
        ui.painter().rect_filled(gutter, 0.0, scheme.background);
        ui.painter()
            .rect_filled(right, CARD_CORNER_RADIUS, scheme.surface_container_low);
        paint_schedule_pane(ui, left, scheme, dark, neutral, ui_style, header_variant);
        // 基线 effectiveRightTab: 课表 tab 在双栏派生为今日 (DESIGN 不变量 3)。
        let right_tab = if tab == GoldenTab::Schedule {
            GoldenTab::Today
        } else {
            tab
        };
        paint_tab_pane(
            ui,
            right,
            right_tab,
            scheme,
            dark,
            neutral,
            ui_style,
            true,
            header_variant,
        );
        cover_pane_corners(ui.painter(), left, scheme.background);
        cover_pane_corners(ui.painter(), right, scheme.background);
    } else {
        let full = ui.max_rect();
        let bar_height = match nav_form {
            sleepy_app::shell::nav::NavForm::Rail => 0.0,
            sleepy_app::shell::nav::NavForm::NavigationBar
            | sleepy_app::shell::nav::NavForm::GlassAttachedNavigationBar => ATTACHED_BAR_DP,
            sleepy_app::shell::nav::NavForm::GlassDock => {
                sleepy_glass::physics::dock::BAR_HEIGHT + DOCK_BOTTOM_FLOAT
            }
            sleepy_app::shell::nav::NavForm::PillNavigationBar => {
                DOCK_CAPSULE_HEIGHT + DOCK_BOTTOM_FLOAT
            }
        };
        let reserved = inset.max(bar_height);
        let content = egui::Rect::from_min_size(
            full.min,
            egui::vec2(full.width(), (full.height() - reserved).max(0.0)),
        );
        paint_tab_pane(
            ui,
            content,
            tab,
            scheme,
            dark,
            neutral,
            ui_style,
            false,
            header_variant,
        );
        let bar_rect = egui::Rect::from_min_size(
            egui::pos2(full.min.x, content.max.y),
            egui::vec2(full.width(), bar_height),
        );
        show_bottom_nav(
            ui,
            bar_rect,
            nav_form,
            session.selected(),
            session.today_first(),
            false,
            &nav_style,
        );
    }
}

/// B05 独立组件场景: 把通用下拉选择器直接画在整幅画布上。
/// 画布底色 = 主题 background; 组件走 `render::choice_menu` 的真实绘制入口,
/// 上方按 SingleChoiceDropdown.kt 的主题分支绘制收起态，下方展示指定组件的展开终态。
fn paint_dropdown_frame(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    ui_style: UiStyle,
    component: DropdownComponent,
    w: f32,
    h: f32,
) {
    use sleepy_app::render::choice_menu::{
        paint_glass_dropdown, paint_glass_field, paint_material_dropdown, paint_material_field,
        ChoiceMotion, ChoiceOption, ChoiceViewport,
    };
    ui.painter()
        .rect_filled(ui.max_rect(), 0.0, scheme.background);
    let options = [
        ChoiceOption::new("first", "第一张课表"),
        ChoiceOption::new("second", "第二张课表"),
        ChoiceOption::new("third", "第三张课表"),
    ];
    let viewport = ChoiceViewport::new(w, h);
    let area = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(w, h));
    let column = egui::Rect::from_min_size(egui::pos2(48.0, 64.0), egui::vec2(280.0, h - 64.0));
    ui.scope_builder(egui::UiBuilder::new().max_rect(column), |ui| {
        ui.set_clip_rect(area);
        let _ = if ui_style == UiStyle::LiquidGlass {
            paint_glass_field(ui, scheme, "选择课表", "第二张课表", true, false)
        } else {
            paint_material_field(ui, scheme, "选择课表", "第二张课表", true, false)
        };
        ui.add_space(64.0);
        match component {
            DropdownComponent::MaterialDropdown => {
                let _ = paint_material_dropdown(
                    ui,
                    scheme,
                    viewport,
                    "选择课表",
                    "第二张课表",
                    &options,
                    "second",
                    true,
                    true,
                );
            }
            DropdownComponent::GlassDropdown => {
                let motion = ChoiceMotion::settled(true);
                let _ = paint_glass_dropdown(
                    ui,
                    scheme,
                    viewport,
                    "选择课表",
                    "第二张课表",
                    &options,
                    "second",
                    true,
                    Some(&motion),
                );
            }
        }
    });
}

/// B04 独立组件场景: 把日期/时间选择器对话框直接画在整幅画布上。
/// 画布底色 = 主题 background; 对话框组件走 `render::date_time_pickers`
/// / `render::time_picker` 的真实绘制入口, 不接页面。
fn paint_picker_frame(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    ui_style: UiStyle,
    component: PickerComponent,
    w: f32,
    h: f32,
) {
    ui.painter()
        .rect_filled(ui.max_rect(), 0.0, scheme.background);
    let glass = ui_style == UiStyle::LiquidGlass;
    // 组件居中; 画布尺寸即组件外框。
    let area = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(w, h));
    ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
        ui.set_clip_rect(area);
        match component {
            PickerComponent::DatePicker => {
                let mut state =
                    sleepy_app::render::date_time_pickers::DatePickerState::new(golden_date());
                // 夹具: 固定今天 2026-12-07, 选中 2026-12-15, 展示 2026 年 12 月。
                state.select(golden_date(), |_| true);
                let _ = sleepy_app::render::date_time_pickers::paint_date_dialog(
                    ui,
                    scheme,
                    &mut state,
                    ui_style,
                    glass,
                    &|_| true,
                );
            }
            PickerComponent::TimePicker => {
                let mut state = sleepy_app::render::time_picker::TimePickerState::new(10, 30);
                let _ = sleepy_app::render::time_picker::paint_time_dialog(
                    ui, scheme, &mut state, ui_style, glass,
                );
            }
        }
    });
}

/// jw-sg-asset 批次 2 夹具: 教务脚本弹窗提示框(`Kind::Alert`), 合成请求
/// 不对应任何真实抓包存档, 只核验布局分支与动作编码(同模块内 `#[cfg(test)]`
/// 的既有合成样本口径)。
fn sg_dialog_alert_request() -> sleepy_jw::parsers::sg_bridge::interaction::InteractionRequest {
    use sleepy_jw::parsers::sg_bridge::interaction::{InteractionRequest, Kind};
    InteractionRequest {
        session_id: "golden".to_string(),
        id: 1,
        kind: Kind::Alert,
        title: "提示".to_string(),
        content: "即将结束当前登录会话, 未提交的内容不会保存。".to_string(),
        confirm_text: String::new(),
        tip: String::new(),
        default_text: String::new(),
        items: Vec::new(),
        default_selected_index: None,
    }
}

/// jw-sg-asset 批次 2 夹具: 教务脚本弹窗输入框(`Kind::Prompt`); 画面场景
/// 额外在 `SgDialogEditState` 上钉死一条校验失败错误文案(见调用方)。
fn sg_dialog_prompt_request() -> sleepy_jw::parsers::sg_bridge::interaction::InteractionRequest {
    use sleepy_jw::parsers::sg_bridge::interaction::{InteractionRequest, Kind};
    InteractionRequest {
        session_id: "golden".to_string(),
        id: 2,
        kind: Kind::Prompt,
        title: "请输入学号".to_string(),
        content: String::new(),
        confirm_text: "提交".to_string(),
        tip: "请输入学号后六位".to_string(),
        default_text: "2021".to_string(),
        items: Vec::new(),
        default_selected_index: None,
    }
}

/// jw-sg-asset 批次 2 夹具: 教务脚本弹窗单选列表(`Kind::Selection`), 三候选
/// 且默认选中第二项(`default_selected_index = Some(1)`)。
fn sg_dialog_selection_request() -> sleepy_jw::parsers::sg_bridge::interaction::InteractionRequest {
    use sleepy_jw::parsers::sg_bridge::interaction::{InteractionRequest, Kind};
    InteractionRequest {
        session_id: "golden".to_string(),
        id: 3,
        kind: Kind::Selection,
        title: "选择校区".to_string(),
        content: String::new(),
        confirm_text: String::new(),
        tip: String::new(),
        default_text: String::new(),
        items: vec!["南区".to_string(), "北区".to_string(), "东区".to_string()],
        default_selected_index: Some(1),
    }
}

/// B03 独立组件场景: 把可展开分组卡 / 子页通用外壳直接画在整幅画布上。
/// 画布底色 = 主题 background; 组件走 `render::expandable_card` /
/// `render::subpage_shell` 的真实绘制入口, 不接页面。
/// 主题映射: classic → Classic 容器形态; glass → LiquidGlass 容器形态
/// (SettingsStyle::resolve(liquid_glass, glass_host_present=true), 与 picker 场景
/// 同口径把 glass 主题视为 glass_host_present=true)。
fn paint_component_frame(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    dark: bool,
    ui_style: UiStyle,
    component: ComponentFamily,
    w: f32,
    h: f32,
) {
    ui.painter()
        .rect_filled(ui.max_rect(), 0.0, scheme.background);
    let glass = ui_style == UiStyle::LiquidGlass;
    let style = sleepy_app::screens::mine::settings::layout::SettingsStyle::resolve(glass, glass);
    let area = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(w, h));
    ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
        ui.set_clip_rect(area);
        match component {
            ComponentFamily::SchoolSelectCityList | ComponentFamily::SchoolSelectSearchResults => {
                let _ = sleepy_app::render::subpage_shell::show_subpage_header_material(
                    ui,
                    scheme,
                    style,
                    &sleepy_app::render::strings::resolve_string("select_school"),
                    Some(PipelineTier::Full),
                );
                let (mut state, schools) = school_select_fixture(
                    component == ComponentFamily::SchoolSelectSearchResults,
                );
                let material = sleepy_app::render::school_select::SchoolSelectGlass {
                    theme: sleepy_app::theme::mode::ThemeResolution {
                        scheme: *scheme,
                        dark,
                        ui_style,
                    },
                    tier: Some(PipelineTier::Full),
                };
                let _ = sleepy_app::render::school_select::show_school_select_with_glass(
                    ui,
                    scheme,
                    style,
                    &mut state,
                    &schools,
                    &[],
                    Some(&material),
                );
            }
            ComponentFamily::FloatActionsRow
            | ComponentFamily::FloatActionsStacked
            | ComponentFamily::BottomSheetMaterial => {
                paint_overlay_material_frame(ui, scheme, dark, ui_style, component, w, h);
            }
            ComponentFamily::P10DisplayModes
            | ComponentFamily::P10SliderDragged
            | ComponentFamily::P10SegmentedHeld
            | ComponentFamily::P10MenuHeld
            | ComponentFamily::P10MenuScrolled
            | ComponentFamily::P10MenuOpening
            | ComponentFamily::P10MenuClosing
            | ComponentFamily::P10ActionHeld
            | ComponentFamily::P10ActionsDisabled
            | ComponentFamily::P10PeriodHeld
            | ComponentFamily::P10DaysExpanded
            | ComponentFamily::P10AboutPage
            | ComponentFamily::P10AppearancePage
            | ComponentFamily::P10ReminderPage => paint_p10_controls(ui, scheme, ui_style, component),
            ComponentFamily::WidgetEditPreviewTodaySample
            | ComponentFamily::WidgetEditPreviewTodayNearest
            | ComponentFamily::WidgetEditPreviewWeekGridSmall
            | ComponentFamily::WidgetEditPreviewWeekGridSmallEmpty
            | ComponentFamily::WidgetEditPreviewTwoDaySample
            | ComponentFamily::WidgetEditPreviewTwoDayNearest
            | ComponentFamily::WidgetEditPreviewTwoDayNormal => {
                paint_widget_edit_preview_frame(ui, scheme, dark, style, component);
            }
            ComponentFamily::P05(scene) => p05::paint(ui, scheme, ui_style, scene),
            ComponentFamily::P09(scene) => p09::paint(ui, scheme, ui_style, scene),
            ComponentFamily::ExpandableCard => {
                // 夹具: 展开态, 标题「通用」(安卓 SettingsCard 的分组标题键)。
                let mut state = sleepy_app::render::expandable_card::ExpandableCardState::new(true);
                sleepy_app::render::expandable_card::paint_expandable_card(
                    ui,
                    scheme,
                    sleepy_app::render::expandable_card::CardStyle::resolve(style),
                    "mine_general",
                    &mut state,
                );
            }
            ComponentFamily::WidgetEdit => {
                use sleepy_app::screens::widgets::edit::{
                    build_edit_sections, build_edit_state, EditAppearancePreview, EditReloadInputs,
                };
                use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs};
                let state = build_edit_state(&EditReloadInputs {
                    widget_id: 2,
                    tables: vec![(7, "秋季课表".to_owned())],
                    course_counts: [(7, 2)].into(),
                    raw_binding: Some(7),
                    prefs: AppPrefs::new(JsonFilePrefs::in_memory()),
                    scroll_raw: Default::default(),
                    compact_raw: Default::default(),
                    wide_raw: Default::default(),
                    appearance_raw: Default::default(),
                    receiver_class_name: Some("WeekListSmallWidgetReceiver".to_owned()),
                    configure_class_name: None,
                });
                let sections = build_edit_sections(state.receiver_simple_name.as_deref());
                // 外观区预览夹具(截图要拍到预览图, 不留空): WeekListSmall 族 +
                // golden 固定课表数据, 与其余族级截图同一批 golden_courses/
                // course_colors 单点, 不另造第二份种子数据。
                let preview_today = golden_date();
                let preview_now = golden_now();
                let preview_courses = golden_courses();
                let preview_tj = sleepy_core::time_table::DEFAULT_TIME_JSON.to_string();
                let preview_days: Vec<DayData> = (0..7i64)
                    .map(|offset| {
                        use chrono::Datelike as _;
                        let date = preview_today + chrono::Duration::days(offset);
                        DayData::new(
                            date,
                            date.weekday().number_from_monday() as i32,
                            preview_courses
                                .iter()
                                .filter(|c| c.day == offset as i32 + 1)
                                .cloned()
                                .collect(),
                            preview_tj.clone(),
                        )
                    })
                    .collect();
                // 与生产入口一致, 预览数据和课程配色使用当前截图目标的深浅色。
                let mut preview_week_data = WeekData::new(preview_days.clone(), true);
                preview_week_data.is_dark = dark;
                preview_week_data.compact_window = preview_week_data.days.clone();
                let mut preview_today_data = WidgetData::new(
                    preview_today,
                    preview_courses
                        .iter()
                        .filter(|c| c.day == 1)
                        .cloned()
                        .collect(),
                    preview_tj.clone(),
                    true,
                );
                preview_today_data.is_dark = dark;
                let mut preview_two_day_data = TwoDayData::new(preview_days[..2].to_vec(), true);
                preview_two_day_data.is_dark = dark;
                let preview_neutral = neutral_argb(scheme);
                let preview_colors = course_colors(&preview_courses, dark, preview_neutral);
                let preview_prefs = AppPrefs::new(JsonFilePrefs::in_memory());
                let preview_now_min = preview_now
                    .time()
                    .format("%H")
                    .to_string()
                    .parse::<i32>()
                    .unwrap_or(0)
                    * 60
                    + preview_now
                        .time()
                        .format("%M")
                        .to_string()
                        .parse::<i32>()
                        .unwrap_or(0);
                let preview = EditAppearancePreview {
                    prefs: preview_prefs.store(),
                    family: WidgetFamily::WeekListSmall,
                    today: preview_today_data,
                    two_day: preview_two_day_data,
                    week: preview_week_data,
                    resolved_today: preview_today,
                    now_min: Some(preview_now_min),
                    colors: preview_colors,
                    neutral: preview_neutral,
                };
                // 与正式路由同一外壳: 正文自带左右留白, 页头下不另加 8dp 间隔。
                sleepy_app::render::subpage_shell::show_pinned_subpage_with(
                    ui,
                    scheme,
                    style,
                    "widget_edit_title",
                    glass.then_some(PipelineTier::Full),
                    egui::Id::unique("golden-widget-edit"),
                    sleepy_app::render::subpage_shell::PinnedSubpageOptions {
                        content_inset: 0,
                        trailing_width: 0.0,
                    },
                    |ui| {
                        sleepy_app::screens::widgets::ui::show_edit_page(
                            ui,
                            scheme,
                            style,
                            &state,
                            &sections,
                            Some(&preview),
                        );
                    },
                );
            }
            ComponentFamily::WidgetEditBehaviorDefault
            | ComponentFamily::WidgetEditBehaviorClickThrough => {
                use sleepy_app::screens::mine::settings::layout::CARD_GAP_DP;
                use sleepy_app::screens::widgets::settings::DesktopWidgetSettings;
                use sleepy_app::screens::widgets::ui::{
                    show_behavior_settings, show_widget_delete_row,
                };
                let settings = DesktopWidgetSettings {
                    click_through: component == ComponentFamily::WidgetEditBehaviorClickThrough,
                    ..Default::default()
                };
                // 与 route_seam/widget_edit.rs 同一留白和卡片间距。
                let gap = CARD_GAP_DP - ui.spacing().item_spacing.y;
                ui.add_space(gap);
                egui::Frame::new()
                    .inner_margin(sleepy_app::render::subpage_shell::content_horizontal_inset_dp())
                    .show(ui, |ui| {
                        let _ = show_behavior_settings(ui, scheme, style, &settings);
                        ui.add_space(gap);
                        let _ = show_widget_delete_row(ui, scheme, style);
                    });
            }
            ComponentFamily::SubpageShell => {
                sleepy_app::render::subpage_shell::paint_subpage_shell(
                    ui,
                    scheme,
                    style,
                    "theme_appearance",
                    glass.then_some(PipelineTier::Full),
                );
            }
            ComponentFamily::JwImportCaptureBarIdle => {
                let _ = sleepy_app::render::jw_import_capture_bar::paint_jw_import_capture_bar(
                    ui,
                    scheme,
                    "zh-CN",
                    "jw_nav_hint",
                    glass,
                );
            }
            ComponentFamily::JwImportCaptureBarCapturing => {
                // jw-capture-behavior 批: 按钮本身不再因"抓取中"置灰或换
                // 文案(对齐安卓 :848/:620——与 idle 态绘制结果一致), 这个
                // 场景改为展示点击后真正的可见差异: 既有提示条通道弹出的
                // `jw_fetching` 提示, 不是底栏常驻文案。
                let _ = sleepy_app::render::jw_import_capture_bar::paint_jw_import_capture_bar(
                    ui,
                    scheme,
                    "zh-CN",
                    "jw_nav_hint",
                    glass,
                );
                sleepy_app::render::import::show_import_message(
                    ui.ctx(),
                    scheme,
                    &sleepy_app::render::strings::resolve_string("jw_fetching"),
                );
            }
            ComponentFamily::JwSgAlertDialog => {
                use sleepy_app::render::sg_interaction_dialog::{
                    show_sg_interaction_dialog, SgDialogEditState,
                };
                let request = sg_dialog_alert_request();
                let mut state = SgDialogEditState::initial(&request);
                let dialog_ctx = ui.ctx().clone();
                let _ =
                    show_sg_interaction_dialog(&dialog_ctx, scheme, &request, &mut state, "zh-CN");
            }
            ComponentFamily::JwSgPromptDialog => {
                use sleepy_app::render::sg_interaction_dialog::{
                    show_sg_interaction_dialog, SgDialogEditState,
                };
                let request = sg_dialog_prompt_request();
                let mut state = SgDialogEditState::initial(&request);
                // 夹具: 校验失败后的错误文案常驻可见(对位 :59-67
                // handleAcknowledged false 分支写回的服务端错误)。
                state.error_text = "学号格式不正确, 请输入 6 位数字".to_string();
                state.error_visible = true;
                let dialog_ctx = ui.ctx().clone();
                let _ =
                    show_sg_interaction_dialog(&dialog_ctx, scheme, &request, &mut state, "zh-CN");
            }
            ComponentFamily::JwSgSelectionDialog => {
                use sleepy_app::render::sg_interaction_dialog::{
                    show_sg_interaction_dialog, SgDialogEditState,
                };
                let request = sg_dialog_selection_request();
                let mut state = SgDialogEditState::initial(&request);
                let dialog_ctx = ui.ctx().clone();
                let _ =
                    show_sg_interaction_dialog(&dialog_ctx, scheme, &request, &mut state, "zh-CN");
            }
            ComponentFamily::JwGlassToolbarCollapsed => {
                let _ = sleepy_app::render::jw_glass_paint::paint_jw_glass_toolbar(
                    ui,
                    scheme,
                    sleepy_app::render::jw_glass_paint::JwGlassToolbarEndpoint::Collapsed,
                    1.0,
                    "某某大学",
                    glass,
                );
            }
            ComponentFamily::JwGlassToolbarExpanded => {
                let _ = sleepy_app::render::jw_glass_paint::paint_jw_glass_toolbar(
                    ui,
                    scheme,
                    sleepy_app::render::jw_glass_paint::JwGlassToolbarEndpoint::Expanded,
                    1.0,
                    "某某大学",
                    glass,
                );
            }
            ComponentFamily::JwGlassToolbarProductionRest | ComponentFamily::JwGlassToolbarProductionLifted => {
                use sleepy_app::render::jw_login_glass_toolbar::{paint_jw_login_glass_toolbar_interactive, JwGlassChromeState, toolbar_height};
                let state_id = ui.scope_id().with("jw_glass_production_fixture");
                let mut chrome = ui.ctx().data_mut(|d| d.get_temp::<JwGlassChromeState>(state_id).unwrap_or_default());
                chrome.viewport = area;
                chrome.material = Some(sleepy_app::render::jw_glass_paint::JwGlassMaterial {
                    theme: sleepy_app::theme::mode::ThemeResolution { scheme: *scheme, dark: ui.visuals().dark_mode,
                        ui_style: sleepy_core::prefs::store::UiStyle::LiquidGlass },
                    tier: Some(sleepy_glass::pipeline::decide::PipelineTier::Full),
                });
                let mut draft = String::new();
                let mut toolbar = sleepy_app::render::jw_login_toolbar::JwLoginToolbarState {
                    school_name: "示例大学", current_url: "https://jw.example.edu.cn/portal", url_draft: &mut draft,
                    editing_url: false, show_adapter: true, desktop_ua: false,
                };
                let rect = egui::Rect::from_min_size(area.min, egui::vec2(w, toolbar_height(0.0)));
                let _ = paint_jw_login_glass_toolbar_interactive(ui, scheme, "zh-CN", rect, 0.0, true, &mut toolbar, &mut chrome);
                ui.ctx().data_mut(|d| d.insert_temp(state_id, chrome));
            }
            ComponentFamily::JwGlassCaptureProduction => {
                use sleepy_app::render::jw_login_glass_toolbar::JwGlassChromeState;
                let state_id = ui.scope_id().with("jw_glass_capture_production_fixture");
                let mut chrome = ui.ctx().data_mut(|data| data.get_temp::<JwGlassChromeState>(state_id).unwrap_or_default());
                chrome.viewport = area;
                chrome.material = Some(sleepy_app::render::jw_glass_paint::JwGlassMaterial {
                    theme: sleepy_app::theme::mode::ThemeResolution {
                        scheme: *scheme, dark: ui.visuals().dark_mode,
                        ui_style: sleepy_core::prefs::store::UiStyle::LiquidGlass,
                    },
                    tier: Some(sleepy_glass::pipeline::decide::PipelineTier::Full),
                });
                ui.scope_builder(egui::UiBuilder::new().max_rect(area)
                    .layout(egui::Layout::bottom_up(egui::Align::Min)), |ui| {
                    let _ = sleepy_app::render::jw_import_capture_bar::paint_jw_import_capture_bar_interactive(
                        ui, scheme, "zh-CN", "jw_nav_hint", true, &mut chrome,
                    );
                });
                ui.ctx().data_mut(|data| data.insert_temp(state_id, chrome));
            }
            ComponentFamily::JwGlassCaptureBar => {
                // 只画 Glasmio 分支(批六已删经典分支), 四主题同一调用,
                // 只随 `scheme`变化, 与 toolbar 两个端点场景同口径。
                let _ = sleepy_app::render::jw_glass_paint::paint_jw_glass_capture_bar(
                    ui,
                    scheme,
                    "zh-CN",
                    true,
                    None,
                    sleepy_app::render::jw_glass::GlassOffset::ZERO,
                    sleepy_app::render::jw_glass::GlassOffset::ZERO,
                    1.0,
                );
            }
            ComponentFamily::AboutUpdateDialogAvailable => {
                // G10-004 步骤4 夹具: 有新版, 更新日志带标题/列表/粗体/代码,
                // 覆盖 paint_changelog 的主要块级/行内分支。
                use sleepy_app::screens::mine::about::UpdateUiState;
                let state = UpdateUiState::UpdateAvailable {
                    version: "9.9.9".to_string(),
                    changelog: "## 新特性\n- 支持**粗体**与`代码`\n- [项目主页](https://github.com/lingion/sleepy)\n\n修复了一些问题。".to_string(),
                    url: "https://example.invalid/app.apk".to_string(),
                };
                let dialog_ctx = ui.ctx().clone();
                let _ = sleepy_app::render::update_dialog::paint_update_dialog(
                    &dialog_ctx,
                    scheme,
                    &state,
                );
            }
            ComponentFamily::AboutUpdateDialogFailed => {
                // G10-004 步骤4 夹具: 检查失败, 复用 drain_about_update_check
                // 落的同一失败文案口径(error_unknown)。
                use sleepy_app::screens::mine::about::UpdateUiState;
                let state = UpdateUiState::Failed {
                    message: sleepy_app::render::strings::resolve_string("error_unknown"),
                    version: String::new(),
                    changelog: String::new(),
                    url: String::new(),
                    is_check_failure: true,
                };
                let dialog_ctx = ui.ctx().clone();
                let _ = sleepy_app::render::update_dialog::paint_update_dialog(
                    &dialog_ctx,
                    scheme,
                    &state,
                );
            }
            ComponentFamily::EditTableNormal
            | ComponentFamily::EditTableSlotsExpanded
            | ComponentFamily::EditTableError
            | ComponentFamily::EditTableNew => {
                // feat/edit-table-look 批次: 整页编辑课表场景, 直接调用正式
                // show_edit_table_form_with_editor, 固定种子表单(节次表只
                // 一行), 日期固定不随真实时钟漂移(同 render_manage.rs
                // edit_table_today 先例)。
                use sleepy_app::screens::manage::edit_table::{
                    EditTableForm, SchedulePolicy, TimeSlotEditorUiState,
                };
                let today = chrono::NaiveDate::from_ymd_opt(2026, 12, 7).expect("valid date");
                let mut form = EditTableForm {
                    name: "大三上".to_owned(),
                    start_date: "2026-09-07".to_owned(),
                    max_week_text: "20".to_owned(),
                    rows: vec![sleepy_core::time_table::TimeSlotRow {
                        node: 1,
                        start: "08:00".to_owned(),
                        end: "08:45".to_owned(),
                        edge_class: None,
                    }],
                    stored_config: None,
                    baseline_time_json: String::new(),
                    baseline_config_json: String::new(),
                };
                let mut editor = TimeSlotEditorUiState {
                    slots_expanded: component == ComponentFamily::EditTableSlotsExpanded,
                    ..Default::default()
                };
                let error_text = if component == ComponentFamily::EditTableError {
                    Some(sleepy_app::render::strings::resolve_string(
                        "edit_table_validation_error",
                    ))
                } else {
                    None
                };
                let delete_visible = component != ComponentFamily::EditTableNew;
                let _ = sleepy_app::render::manage::show_edit_table_form_with_editor(
                    ui,
                    scheme,
                    &mut form,
                    SchedulePolicy::None,
                    delete_visible,
                    glass,
                    error_text.as_deref(),
                    &mut editor,
                    &[],
                    None,
                    today,
                );
            }
        }
    });
}

/// 固定学校目录、城市和查询由 scenes.json 提供，渲染过程只读夹具。
/// 不启动目录下载、城市定位、URL 访问或学校登录。
pub fn school_select_fixture(
    search: bool,
) -> (
    sleepy_app::screens::import::school_select::SchoolSelectState,
    Vec<sleepy_jw::catalog::School>,
) {
    use sleepy_app::screens::import::school_select::SchoolSelectState;
    let doc = scenes_doc();
    let fixture = &doc["school_select_fixture"];
    let schools = fixture["schools"]
        .as_array()
        .expect("school fixture")
        .iter()
        .map(|school| {
            let text = |key: &str| {
                school[key]
                    .as_str()
                    .expect("school fixture field")
                    .to_owned()
            };
            sleepy_jw::catalog::School {
                catalog_id: text("id"),
                name: text("name"),
                sort_key: text("sort_key"),
                sort_key_full: text("sort_key"),
                url: text("url"),
                ty: Some(text("type")),
                status: text("status"),
                cities: school["cities"]
                    .as_array()
                    .expect("fixture cities")
                    .iter()
                    .map(|city| city.as_str().expect("city").to_owned())
                    .collect(),
                ..Default::default()
            }
        })
        .collect();
    let state = SchoolSelectState {
        selected_city: Some(fixture["city"].as_str().expect("fixture city").to_owned()),
        recommendations_expanded: true,
        query: if search {
            fixture["query"].as_str().expect("fixture query").to_owned()
        } else {
            String::new()
        },
        ..Default::default()
    };
    (state, schools)
}

fn paint_overlay_material_frame(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    dark: bool,
    ui_style: UiStyle,
    component: ComponentFamily,
    w: f32,
    h: f32,
) {
    // 穿过整个载体的条纹和横线让背景采样、模糊和折射有可见参照，
    // 经典与自定义主题使用同一底图，便于比较实色回退。
    let fills = [scheme.primary, scheme.tertiary, scheme.secondary_container];
    for stripe in 0..((w / 24.0).ceil() as usize) {
        ui.painter().rect_filled(
            egui::Rect::from_min_size(egui::pos2(stripe as f32 * 24.0, 0.0), egui::vec2(24.0, h)),
            0,
            fills[stripe % fills.len()],
        );
    }
    for row in 0..((h / 48.0).ceil() as usize) {
        ui.painter().rect_filled(
            egui::Rect::from_min_size(egui::pos2(0.0, row as f32 * 48.0), egui::vec2(w, 4.0)),
            0,
            scheme.on_surface,
        );
    }
    if component == ComponentFamily::BottomSheetMaterial {
        let _ = sleepy_app::render::sheet_shell::show_bottom_sheet_with_material(
            ui.ctx(),
            scheme,
            ui_style,
            dark,
            Some(PipelineTier::Full),
            egui::Id::unique("golden_sheet_material"),
            |ui| {
                let _ = sleepy_app::render::sheets::show_share_sheet(
                    ui,
                    scheme,
                    ui_style,
                    ui_style == UiStyle::LiquidGlass,
                );
            },
        );
    } else {
        use sleepy_app::screens::schedule::float_drag::{CourseFloatState, FloatLift};
        let stacked = component == ComponentFamily::FloatActionsStacked;
        let day = if stacked { 7 } else { 3 };
        let mut course = golden_courses()
            .into_iter()
            .find(|course| course.day == 3)
            .expect("fixture course for day");
        course.day = day;
        let mut state = CourseFloatState::default();
        state.lift(
            course,
            FloatLift {
                day,
                week: 15,
                start_node: 1,
                end_node: 2,
                x: if stacked { w - 120.0 } else { (w - 96.0) / 2.0 },
                y: 150.0,
                width: 96.0,
                height: 144.0,
                is_grey: false,
            },
        );
        sleepy_app::render::float_host::paint_float_card(
            ui,
            &state,
            &SchedulePageEnv::default(),
            scheme,
            &ScheduleCardStyle::default(),
            dark,
            |_| 0xFF546E7A,
        );
        let appearance = sleepy_app::render::float_host::FloatActionAppearance {
            theme: sleepy_app::theme::mode::ThemeResolution {
                scheme: *scheme,
                dark,
                ui_style,
            },
            tier: Some(PipelineTier::Full),
            scale: 1.0,
        };
        let _ = sleepy_app::render::float_host::show_float_actions_with_material(
            ui,
            &mut state,
            egui::Pos2::ZERO,
            stacked,
            &appearance,
        );
    }
}

fn p10_pointer_id() -> egui::Id {
    egui::Id::unique("golden_p10_pointer")
}

/// Fixtures call production controls; held and drag states come from RawInput.
fn paint_p10_controls(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    ui_style: UiStyle,
    component: ComponentFamily,
) {
    use sleepy_app::render::{choice_menu, segmented, settings};
    use sleepy_app::screens::mine::settings::{display, layout::SettingsStyle};
    let glass = ui_style == UiStyle::LiquidGlass;
    let style = SettingsStyle::resolve(glass, glass);
    let page = match component {
        ComponentFamily::P10AboutPage => Some(SettingsRoute::About),
        ComponentFamily::P10AppearancePage => Some(SettingsRoute::Appearance),
        ComponentFamily::P10ReminderPage => Some(SettingsRoute::Reminder),
        _ => None,
    };
    if let Some(route) = page {
        let width = ui.available_width();
        let height = ui.available_height();
        paint_settings_page_frame(ui, scheme, ui_style, route, width, height, "default");
        return;
    }
    egui::Frame::new().inner_margin(16).show(ui, |ui| {
        let mut pointer = None;
        match component {
            ComponentFamily::P10DisplayModes => {
                for row in display::week_rows(true)
                    .iter()
                    .filter(|row| row.kind == display::DisplayRowKind::ModeOption)
                {
                    settings::show_display_mode_option(
                        ui,
                        scheme,
                        style,
                        row,
                        row.key.ends_with("days"),
                    );
                }
                settings::show_display_group(ui, scheme, style, |ui| {
                    for row in display::week_rows(true)
                        .iter()
                        .filter(|row| row.kind == display::DisplayRowKind::ModeOption)
                    {
                        settings::show_display_mode_option(
                            ui,
                            scheme,
                            style,
                            row,
                            row.key.ends_with("balance"),
                        );
                    }
                });
            }
            ComponentFamily::P10SliderDragged => {
                let id = egui::Id::unique("golden_p10_slider");
                let mut state = ui
                    .ctx()
                    .data(|data| data.get_temp::<display::DisplaySliderState>(id))
                    .unwrap_or_else(|| {
                        display::DisplaySliderState::enter(
                            1.0,
                            display::slider_config("week_scale").unwrap(),
                        )
                    });
                let result = settings::value_slider::show(ui, scheme, &mut state, glass);
                pointer = Some(result.response.rect.center() + egui::vec2(20.0, 0.0));
                ui.ctx().data_mut(|data| data.insert_temp(id, state));
            }
            ComponentFamily::P10SegmentedHeld => {
                let top = ui.next_widget_position();
                let options: Vec<_> = display::CONFLICT_STYLE_OPTIONS
                    .iter()
                    .map(|(value, label)| segmented::SegmentOption::new(*value, *label))
                    .collect();
                segmented::show_segmented(ui, scheme, glass, "p10_segmented", &options, &"stack");
                pointer = Some(top + egui::vec2(ui.available_width() * 0.5, 20.0));
            }
            ComponentFamily::P10MenuHeld
            | ComponentFamily::P10MenuScrolled
            | ComponentFamily::P10MenuOpening
            | ComponentFamily::P10MenuClosing => {
                let count = if component == ComponentFamily::P10MenuScrolled {
                    40
                } else {
                    4
                };
                let options: Vec<_> = (0..count)
                    .map(|index| {
                        choice_menu::ChoiceOption::new(
                            index.to_string(),
                            format!(
                                "{} {}",
                                sleepy_app::render::strings::resolve_string(
                                    "settings_holiday_style"
                                ),
                                index + 1
                            ),
                        )
                    })
                    .collect();
                let rect =
                    egui::Rect::from_min_size(ui.next_widget_position(), egui::vec2(250.0, 240.0));
                let animated = matches!(
                    component,
                    ComponentFamily::P10MenuOpening | ComponentFamily::P10MenuClosing
                );
                let result = if glass && animated {
                    let mut motion = if component == ComponentFamily::P10MenuClosing {
                        let mut motion = choice_menu::ChoiceMotion::settled(true);
                        motion.close();
                        motion
                    } else {
                        choice_menu::ChoiceMotion::new()
                    };
                    motion.tick(0.06);
                    let anchor = egui::Rect::from_min_size(
                        rect.min - egui::vec2(0.0, 56.0),
                        egui::vec2(180.0, 48.0),
                    );
                    choice_menu::show_animated_glass_menu(
                        ui,
                        scheme,
                        egui::Id::unique("golden_p10_menu"),
                        anchor,
                        rect,
                        &options,
                        "0",
                        motion.progress.value,
                        !motion.closing,
                    )
                } else {
                    choice_menu::show_scrollable_menu(
                        ui,
                        scheme,
                        egui::Id::unique("golden_p10_menu"),
                        rect,
                        &options,
                        "0",
                        glass,
                        true,
                    )
                };
                pointer = Some(if component == ComponentFamily::P10MenuScrolled {
                    rect.center()
                } else {
                    result.rows[1].center()
                });
            }
            ComponentFamily::P10ActionHeld | ComponentFamily::P10ActionsDisabled => {
                let enabled = component != ComponentFamily::P10ActionsDisabled;
                let response = settings::show_settings_action_button(
                    ui,
                    scheme,
                    style,
                    "mine_refresh_widgets",
                    true,
                    enabled,
                    None,
                );
                pointer = Some(response.rect.center());
                settings::show_settings_action_button(
                    ui,
                    scheme,
                    style,
                    "period_table_new",
                    false,
                    enabled,
                    Some(&sleepy_app::render::icons::ADD_ROUNDED),
                );
            }
            ComponentFamily::P10PeriodHeld => {
                pointer = Some(ui.next_widget_position() + egui::vec2(60.0, 40.0));
                let fixture = period_page_fixture();
                sleepy_app::render::manage::show_period_tables(
                    ui,
                    scheme,
                    ui_style,
                    &fixture.periods,
                    &fixture.tables,
                );
            }
            ComponentFamily::P10DaysExpanded => {
                let mut state = sleepy_app::render::expandable_card::ExpandableCardState::new(true);
                let mut days = (1..=5).collect();
                settings::show_display_days_card(ui, scheme, style, &mut state, &mut days);
                settings::show_settings_footer(ui, scheme, style, "settings_display_shared_footer");
            }
            _ => unreachable!("P10 component dispatch"),
        }
        if let Some(pointer) = pointer {
            ui.ctx()
                .data_mut(|data| data.insert_temp(p10_pointer_id(), pointer));
        }
    });
}

/// P13 截图直接消费生产预览数据适配及编辑页绘制入口。样例与真实最近忙日分别取数。
fn paint_widget_edit_preview_frame(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    dark: bool,
    style: sleepy_app::screens::mine::settings::layout::SettingsStyle,
    component: ComponentFamily,
) {
    use sleepy_app::host::float_runtime::edit_preview_forms;
    use sleepy_app::screens::widgets::edit::{
        build_edit_sections, build_edit_state, EditAppearancePreview, EditReloadInputs,
    };
    use sleepy_app::widgets::instance_data::WidgetWeekSource;
    use sleepy_app::widgets::week_display::{resolve, NearestBusyDayTrigger};
    use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs};
    let mut prefs = AppPrefs::new(JsonFilePrefs::in_memory());
    prefs.set_nearest_busy_day(false);
    let small_grid = matches!(
        component,
        ComponentFamily::WidgetEditPreviewWeekGridSmall
            | ComponentFamily::WidgetEditPreviewWeekGridSmallEmpty
    );
    let family = if small_grid {
        WidgetFamily::WeekGridSmall
    } else if matches!(
        component,
        ComponentFamily::WidgetEditPreviewTwoDaySample
            | ComponentFamily::WidgetEditPreviewTwoDayNearest
            | ComponentFamily::WidgetEditPreviewTwoDayNormal
    ) {
        WidgetFamily::TwoDay
    } else {
        WidgetFamily::Today
    };
    let source = if matches!(
        component,
        ComponentFamily::WidgetEditPreviewTodaySample
            | ComponentFamily::WidgetEditPreviewWeekGridSmallEmpty
            | ComponentFamily::WidgetEditPreviewTwoDaySample
    ) {
        None
    } else {
        let table = golden_table();
        let courses: Vec<_> = golden_courses()
            .into_iter()
            .filter(|c| {
                if component == ComponentFamily::WidgetEditPreviewTwoDayNormal {
                    c.day <= 3
                } else if component == ComponentFamily::WidgetEditPreviewTwoDayNearest {
                    c.day == 3 || c.day == 5
                } else {
                    c.day == 3
                }
            })
            .collect();
        Some(WidgetWeekSource {
            display: resolve(
                &table.start_date,
                table.max_week,
                golden_now(),
                &courses,
                &table.time_json,
                small_grid,
                &[],
                NearestBusyDayTrigger::AfterClasses,
            ),
            table,
            courses,
            transfers: Vec::new(),
            period_table: None,
        })
    };
    let forms = edit_preview_forms(source.as_ref(), family, golden_now(), &prefs, dark);
    let courses: Vec<_> = forms
        .today
        .courses
        .iter()
        .chain(forms.two_day.days.iter().flat_map(|day| day.courses.iter()))
        .cloned()
        .collect();
    let neutral = neutral_argb(scheme);
    let mut colors = course_colors(&courses, dark, neutral);
    for course in courses.iter().filter(|c| c.table_id == -1) {
        colors.insert(
            course.id,
            u32::from_str_radix(course.color.trim_start_matches('#'), 16).unwrap(),
        );
    }
    let state = build_edit_state(&EditReloadInputs {
        widget_id: 13,
        tables: Vec::new(),
        course_counts: Default::default(),
        raw_binding: None,
        prefs: AppPrefs::new(prefs.store().clone()),
        scroll_raw: Default::default(),
        compact_raw: Default::default(),
        wide_raw: Default::default(),
        appearance_raw: Default::default(),
        receiver_class_name: Some(
            if small_grid {
                "WeekGridSmallWidgetProvider"
            } else if family == WidgetFamily::TwoDay {
                "TwoDayWidgetReceiver"
            } else {
                "TodayWidgetReceiver"
            }
            .to_owned(),
        ),
        configure_class_name: None,
    });
    let preview = EditAppearancePreview {
        prefs: prefs.store(),
        family,
        today: forms.today,
        two_day: forms.two_day,
        week: forms.week,
        resolved_today: golden_date(),
        now_min: Some(600),
        colors,
        neutral,
    };
    let sections = build_edit_sections(state.receiver_simple_name.as_deref());
    let _ = sleepy_app::screens::widgets::ui::show_edit_page(
        ui,
        scheme,
        style,
        &state,
        &sections,
        Some(&preview),
    );
}

/// B06: 设置子页整页场景 — 只接已有独立绘制入口(不经 &SleepyApp)的子页。
/// 画布底色 = 主题 background, 顶部留一行返回按钮占位(主壳子页统一外观),
/// 下方整页滚动区按该路由的既有绘制单点消费。夹具状态为最小占位态,
/// 不复刻安卓逐字内容(内容归各自绘制单点的既有单测覆盖)。
fn paint_settings_page_frame(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    ui_style: UiStyle,
    route: SettingsRoute,
    w: f32,
    h: f32,
    header_variant: &'static str,
) {
    use sleepy_app::screens::mine::settings::layout::SettingsStyle;
    ui.painter()
        .rect_filled(ui.max_rect(), 0.0, scheme.background);
    let glass = ui_style == UiStyle::LiquidGlass;
    let style = SettingsStyle::resolve(glass, glass);
    let area = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(w, h));
    ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
        ui.set_clip_rect(area);
        // "scroll_bottom" 只有 Reminder 增补场景使用, 把滚动偏移钉在底部
        // 这个场景需要钉到底部, 但 compose_target_frame 对每个目标只跑一次
        // ctx.run_ui, 没有"上一帧"可量: 不能用 vertical_scroll_offset(f32::MAX),
        // 它当帧直接把内容平移这个值, 之后才收回合法范围, 坐标先变成负的极大值,
        // 高度算出 NaN 导致崩溃。改成两段式: compose_target_frame 对
        // scroll_bottom 目标先额外画一遍量高(本函数走 else 分支, 偏移取默认值
        // 0), 量出的 content_size.y - inner_rect.height() (不小于 0) 存进同一个
        // ctx 的临时数据; 本函数真正返回帧要用的那一遍再从 ctx 读出这个真实
        // 偏移量喂给 vertical_scroll_offset, 全程不出现任何任意大数。
        let scroll_bottom_offset_id = egui::Id::unique("golden_scroll_bottom_offset");
        let stored_offset = if header_variant == "scroll_bottom" {
            ui.ctx()
                .data(|d| d.get_temp::<f32>(scroll_bottom_offset_id))
        } else {
            None
        };
        let scroll = egui::ScrollArea::vertical();
        let scroll = match stored_offset {
            Some(offset) => scroll.vertical_scroll_offset(offset),
            None => scroll,
        };
        let scroll_output = scroll.show(ui, |ui| {
            use sleepy_app::render::settings::{
                with_settings_page_insets, ABOUT_PAGE_MARGIN, APPEARANCE_PAGE_MARGIN,
                REMINDER_PAGE_MARGIN, SUBPAGE_BODY_GAP_DP,
            };
            let margin = match route {
                SettingsRoute::About => ABOUT_PAGE_MARGIN,
                SettingsRoute::Appearance => APPEARANCE_PAGE_MARGIN,
                SettingsRoute::Reminder => REMINDER_PAGE_MARGIN,
                _ => egui::Margin::ZERO,
            };
            if matches!(
                route,
                SettingsRoute::About | SettingsRoute::Appearance | SettingsRoute::Reminder
            ) {
                ui.add_space(SUBPAGE_BODY_GAP_DP as f32);
            }
            with_settings_page_insets(ui, margin, |ui| match route {
                SettingsRoute::General => {
                    use sleepy_app::render::choice_menu::ChoiceSession;
                    let mut session = ChoiceSession::idle();
                    let mut high_refresh = false;
                    let mut undo_state =
                        sleepy_app::screens::mine::settings::general::UndoState::initial(0);
                    let _ = sleepy_app::render::settings::show_general_page(
                        ui,
                        scheme,
                        style,
                        "zh-CN",
                        &mut session,
                        &mut high_refresh,
                        &mut undo_state,
                    );
                }
                SettingsRoute::Appearance => {
                    let state = sleepy_app::render::settings::appearance_page::AppearancePageState {
                        theme_mode: "system",
                        theme_key: sleepy_app::theme::palette::all()[0].key,
                        themes: &[],
                        nav_dock: false,
                        dock_theme: sleepy_app::screens::mine::settings::appearance::DOCK_THEME_CLASSIC,
                        course_color: sleepy_app::render::settings::course_color_section::CourseColorState {
                            colorless: false,
                            mode: 0,
                            seed: -1.0,
                            preview_groups: &[],
                            persisted_hues: &[],
                        },
                    };
                    let _ = sleepy_app::render::settings::appearance_page::show_appearance_page(
                        ui, scheme, style, &state,
                    );
                }
                SettingsRoute::Reminder => {
                    let mut gates =
                        sleepy_app::screens::mine::settings::reminder::ReminderGatesSnapshot {
                            master_enabled: true,
                            before_class_enabled: true,
                            fluid_enabled: true,
                            daily_enabled: true,
                            date_rules_enabled: true,
                            class_dnd_enabled: true,
                        };
                    let mut before = sleepy_app::render::settings::BeforeClassState::new(
                        10,
                        "room".into(),
                        "reminder_before_class_preview".into(),
                    );
                    let mut choices =
                        sleepy_app::screens::mine::settings::reminder::DateRuleChoices {
                            public_holiday: true,
                            transfer_holiday: true,
                            makeup_workday: true,
                            ordinary_weekend: true,
                        };
                    // 时间与安卓默认值一致 (AppPrefs.kt: KEY_DAILY_TIME 默认 "07:00",
                    // KEY_TOMORROW_REMINDER_TIME 默认 "22:00")。预览文字不手写, 用生产
                    // 拼装函数 build_daily_preview_text 对固定种子日期(与 scenes.json
                    // clock.date 一致, 2026-12-07/12-08)生成"暂无课程"态文案。
                    let mut daily_choices =
                        sleepy_app::screens::mine::settings::reminder::DailyReminderChoices {
                            today_enabled: true,
                            tomorrow_enabled: true,
                            today_time: "07:00".into(),
                            tomorrow_time: "22:00".into(),
                        };
                    let today_date =
                        chrono::NaiveDate::from_ymd_opt(2026, 12, 7).expect("valid date");
                    let tomorrow_date = today_date.succ_opt().expect("valid date");
                    let today_day =
                        sleepy_app::screens::mine::settings::reminder::ReminderDayPreview {
                            date: today_date,
                            courses: Vec::new(),
                            first_course: None,
                        };
                    let tomorrow_day =
                        sleepy_app::screens::mine::settings::reminder::ReminderDayPreview {
                            date: tomorrow_date,
                            courses: Vec::new(),
                            first_course: None,
                        };
                    let today_preview =
                        sleepy_app::screens::mine::settings::reminder::build_daily_preview_text_locale(
                            &today_day,
                            "reminder_preview_today_date",
                            &sleepy_app::render::strings::current_ui_locale(),
                        );
                    let tomorrow_preview =
                        sleepy_app::screens::mine::settings::reminder::build_daily_preview_text_locale(
                            &tomorrow_day,
                            "reminder_preview_tomorrow_date",
                            &sleepy_app::render::strings::current_ui_locale(),
                        );
                    // 权限快照: 桌面生产代码当前给出的那组状态(通知未知,
                    // 精确闹钟/电池优化/小组件绑定三项结构性不适用), 不自造字段值。
                    let reliability =
                        sleepy_app::screens::mine::settings::reminder::desktop_reliability_snapshot(
                        );
                    let _ = sleepy_app::render::settings::show_reminder_page(
                        ui,
                        scheme,
                        style,
                        &mut gates,
                        false,
                        &mut choices,
                        &mut before,
                        &mut daily_choices,
                        &today_preview,
                        &tomorrow_preview,
                        &reliability,
                    );
                }
                SettingsRoute::Widget => {
                    let mut colorless = false;
                    let mut separator = true;
                    let mut vert_punct = false;
                    let mut card_state =
                        sleepy_app::screens::mine::settings::widget::GlobalCardState::default();
                    let _ = sleepy_app::render::settings::show_widget_page(
                        ui,
                        scheme,
                        style,
                        true,
                        &mut card_state,
                        &mut colorless,
                        &mut separator,
                        &mut vert_punct,
                    );
                }
                SettingsRoute::About => {
                    let mut update = sleepy_app::render::settings::AboutUpdateUi {
                        update_version: None,
                        update_check_enabled: true,
                        checking: false,
                    };
                    let version = sleepy_app::render::strings::resolve_string("about_version_detail")
                        .replacen("%1$s", sleepy_app::screens::mine::about::VERSION_NAME, 1)
                        .replacen(
                            "%2$d",
                            &sleepy_app::screens::mine::about::VERSION_CODE.to_string(),
                            1,
                        );
                    let _ = sleepy_app::render::settings::show_about_page(
                        ui,
                        scheme,
                        style,
                        &version,
                        &mut update,
                    );
                }
                SettingsRoute::Backup => {
                    let _ = sleepy_app::render::settings::show_backup_page(
                        ui, scheme, style, false, false,
                    );
                }
            });
        });
        if header_variant == "scroll_bottom" {
            let offset =
                (scroll_output.content_size.y - scroll_output.inner_rect.height()).max(0.0);
            ui.ctx()
                .data_mut(|d| d.insert_temp(scroll_bottom_offset_id, offset));
        }
    });
}

/// C09g 第 8 步: 作息表页六场景固定种子夹具(两张作息表, periods[1] 是
/// 12 节、含上午/下午/晚上、且被 tables[0] 绑定的"正在使用"那张; periods[0]
/// 是另一张 8 节/未绑定的, 只用来让列表场景看出"两张表"); courses 给保存
/// 预览弹窗一门真会变化时间的课。全部字段都是写死的常量, 不取当前时间
/// (`chrono::Utc::now`/`Local::now` 禁用)。
struct PeriodPageFixture {
    periods: Vec<PeriodTable>,
    tables: Vec<TimeTable>,
    courses: Vec<Course>,
    /// periods[1] 编辑后的新节次(:08-:22 共 12 节), 供 Edit/SavePreview 场景
    /// 共用同一份"编辑中"的行数据。
    edited_rows: Vec<sleepy_core::time_table::TimeSlotRow>,
}

fn period_page_fixture() -> PeriodPageFixture {
    use sleepy_core::time_table::TimeSlotRow;
    let row = |node: i32, start: &str, end: &str| TimeSlotRow {
        node,
        start: start.to_owned(),
        end: end.to_owned(),
        edge_class: None,
    };
    // 12 节, 上午 4 节(08:00-11:35)/下午 4 节(14:00-17:30)/晚上 4 节
    // (19:00-22:30), 全部固定时刻。
    let edited_rows = vec![
        row(1, "08:00", "08:45"),
        row(2, "08:55", "09:40"),
        row(3, "09:55", "10:40"),
        row(4, "10:50", "11:35"),
        row(5, "14:00", "14:45"),
        row(6, "14:55", "15:40"),
        row(7, "15:50", "16:35"),
        row(8, "16:45", "17:30"),
        row(9, "19:00", "19:45"),
        row(10, "19:55", "20:40"),
        row(11, "20:50", "21:35"),
        row(12, "21:45", "22:30"),
    ];
    let edited_time_json = sleepy_core::time_table::build_time_json_from_rows(&edited_rows);
    let period_in_use = PeriodTable {
        id: 2,
        name: "标准作息".to_owned(),
        nodes_per_day: 12,
        time_json: edited_time_json,
        smart_config_json: String::new(),
        combo_schedule_json: String::new(),
        created_at: 0,
        updated_at: 0,
    };
    let period_other = PeriodTable {
        id: 1,
        name: "周末作息".to_owned(),
        nodes_per_day: 8,
        time_json: sleepy_core::time_table::DEFAULT_TIME_JSON.to_owned(),
        smart_config_json: String::new(),
        combo_schedule_json: String::new(),
        created_at: 0,
        updated_at: 0,
    };
    let bound_table = TimeTable {
        id: 1,
        name: "高三(1)班".to_owned(),
        start_date: "2026-09-01".to_owned(),
        max_week: 20,
        nodes_per_day: period_in_use.nodes_per_day,
        time_json: period_in_use.time_json.clone(),
        color: "#FF6750A4".to_owned(),
        is_default: true,
        smart_config_json: String::new(),
        created_at: 0,
        period_table_id: Some(period_in_use.id),
        pre_bind_snapshot_json: String::new(),
        reminder_enabled: true,
        ..TimeTable::default()
    };
    let courses = vec![Course {
        id: 1,
        group_id: String::new(),
        table_id: bound_table.id,
        course_name: "高等数学".to_owned(),
        day: 1,
        start_node: 1,
        step: 2,
        start_week: 1,
        end_week: 20,
        ..Course::default()
    }];
    PeriodPageFixture {
        periods: vec![period_other, period_in_use],
        tables: vec![bound_table],
        courses,
        edited_rows,
    }
}

/// 与应用一致的弹窗主题: 玻璃风格用完整材质档, 经典风格不带材质。
fn golden_dialog_theme(
    ui: &egui::Ui,
    ui_style: UiStyle,
) -> sleepy_app::render::dialog_shell::DialogTheme {
    let glass = ui_style == UiStyle::LiquidGlass;
    sleepy_app::render::dialog_shell::DialogTheme {
        style: if glass {
            sleepy_app::shell::nav::UiStyle::LiquidGlass
        } else {
            sleepy_app::shell::nav::UiStyle::Classic
        },
        dark: ui.visuals().dark_mode,
        tier: glass.then_some(sleepy_glass::pipeline::decide::PipelineTier::Full),
    }
}

/// C09g 第 8 步: 作息表页六场景分派 —— 全部复用已有的独立绘制入口
/// (render::manage::show_period_tables / render::period_edit::{draw_period_edit_page,
/// show_period_preview_dialog, show_period_delete_dialog, show_period_copy_dialog,
/// draw_period_share_sheet}), 不另画一份假的。三个确认弹窗直接走完整主题入口，
/// 分享内容保留既有夹具承载。
fn paint_period_page_frame(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    ui_style: UiStyle,
    route: PeriodPageRoute,
    w: f32,
    h: f32,
) {
    ui.painter()
        .rect_filled(ui.max_rect(), 0.0, scheme.background);
    let area = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(w, h));
    ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
        ui.set_clip_rect(area);
        let fixture = period_page_fixture();
        let modal_width = (w - 64.0).clamp(280.0, 560.0);
        let theme = golden_dialog_theme(ui, ui_style);
        match route {
            PeriodPageRoute::TablesList => {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    let _ = sleepy_app::render::manage::show_period_tables(
                        ui,
                        scheme,
                        ui_style,
                        &fixture.periods,
                        &fixture.tables,
                    );
                });
            }
            PeriodPageRoute::Edit => {
                let mut state = sleepy_app::render::period_edit::PeriodEditState::new(
                    fixture.periods[1].clone(),
                    fixture.edited_rows.clone(),
                    false,
                );
                egui::ScrollArea::vertical().show(ui, |ui| {
                    let _ = sleepy_app::render::period_edit::draw_period_edit_page(
                        ui, scheme, ui_style, &mut state,
                    );
                });
            }
            PeriodPageRoute::SavePreview => {
                let old_time_json = sleepy_core::time_table::DEFAULT_TIME_JSON.to_owned();
                let new_time_json =
                    sleepy_core::time_table::build_time_json_from_rows(&fixture.edited_rows);
                let preview = sleepy_core::time_table::preview_period_table_change(
                    &old_time_json,
                    &new_time_json,
                    &fixture.courses,
                );
                let bound_count = fixture
                    .tables
                    .iter()
                    .filter(|t| t.period_table_id == Some(fixture.periods[1].id))
                    .count();
                let _ = sleepy_app::render::period_edit::show_period_preview_dialog(
                    ui.ctx(),
                    scheme,
                    theme,
                    egui::Id::unique("golden_period_save_preview"),
                    bound_count,
                    &preview,
                );
            }
            PeriodPageRoute::DeleteConfirm => {
                let _ = sleepy_app::render::period_edit::show_period_delete_dialog(
                    ui.ctx(),
                    scheme,
                    theme,
                    egui::Id::unique("golden_period_delete_confirm"),
                    &fixture.periods[1],
                    &fixture.tables,
                    false,
                );
            }
            PeriodPageRoute::NameDialog => {
                let mut name = format!("{} 副本", fixture.periods[1].name);
                let _ = sleepy_app::render::period_edit::show_period_copy_dialog(
                    ui.ctx(),
                    scheme,
                    theme,
                    egui::Id::unique("golden_period_name_dialog"),
                    &mut name,
                    &fixture.periods[1],
                    &fixture.tables,
                    &fixture.periods,
                );
            }
            PeriodPageRoute::ShareSheet => {
                let pending = None;
                let mut pending_path = String::new();
                let status = None;
                let _ = egui::Modal::new(egui::Id::unique("golden_period_share_sheet")).show(
                    ui.ctx(),
                    |ui| {
                        ui.set_width(modal_width);
                        let _ = sleepy_app::render::period_edit::draw_period_share_sheet(
                            ui,
                            scheme,
                            ui_style,
                            ui_style == UiStyle::LiquidGlass,
                            &pending,
                            &mut pending_path,
                            &status,
                        );
                    },
                );
            }
        }
    });
}

/// 小组件画廊/管理子页整页场景: 画布尺寸复用单栏壳尺寸(与 SettingsPage 族
/// 同口径, 这两页在生产里也是单栏壳内的子页); 场景由 header_variant 携带的
/// scenes.json 场景 id 区分, 四选一直接走生产绘制入口, 本函数不另画任何
/// 像素:
/// - widget_gallery_collapsed/widget_gallery_expanded:
///   screens::widgets::ui::show_gallery, 消费 widgets::gallery::build_groups +
///   screens::widgets::gallery::build_gallery_rows; expanded 场景取
///   build_groups() 原始序里第一个 is_multi_size 的组 key 当展开态
///   (WidgetGalleryScreen.kt:418-495 展开组语义)。
/// - widget_management_empty/widget_management_rows:
///   screens::widgets::ui::show_management_rows, 消费 widgets::management::
///   PlacedWidgetItem; rows 场景固定三个实例, 第一个绑定课表名(复用本文件
///   golden_table() 的夹具名「金像课表」, 不另造字符串), 其余两个走默认标签
///   (WidgetManagementScreen.kt:107-138)。
///
/// 预览图纹理(render::widget_preview_images::preview_texture)在
/// show_gallery 内部 ctx.load_texture 一次性完成, 这是每个目标独立全新
/// Context 的唯一一帧, delta 随这一帧的 ctx.run_ui 输出原样带出, 不需要
/// compose_target_frame 的热身+合并通道(该通道只在需要两帧才能拿到最终
/// 画面时才用, 如 scroll_bottom 先测高度、jw 弹窗先定尺寸, 本场景单帧即
/// 完整, 不触发)。
fn paint_widget_screen_frame(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    ui_style: UiStyle,
    scenario: &'static str,
    w: f32,
    h: f32,
) {
    use sleepy_app::screens::mine::settings::layout::SettingsStyle;
    ui.painter()
        .rect_filled(ui.max_rect(), 0.0, scheme.background);
    let glass = ui_style == UiStyle::LiquidGlass;
    let style = SettingsStyle::resolve(glass, glass);
    let area = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(w, h));
    ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
        ui.set_clip_rect(area);
        egui::ScrollArea::vertical().show(ui, |ui| match scenario {
            "widget_gallery_collapsed" | "widget_gallery_expanded" => {
                use sleepy_app::screens::widgets::gallery::{
                    build_gallery_rows, GalleryInteraction,
                };
                use sleepy_app::widgets::gallery::build_groups;
                let groups = build_groups();
                let expanded_key = if scenario == "widget_gallery_expanded" {
                    groups
                        .iter()
                        .find(|g| g.is_multi_size)
                        .map(|g| g.key.clone())
                } else {
                    None
                };
                let rows = build_gallery_rows(&groups, expanded_key.as_deref());
                let interaction = GalleryInteraction::default();
                let _ = sleepy_app::screens::widgets::ui::show_gallery(
                    ui,
                    scheme,
                    &groups,
                    &rows,
                    &interaction,
                    style,
                );
            }
            "widget_management_empty" => {
                let _ = sleepy_app::screens::widgets::ui::show_management_rows(
                    ui,
                    scheme,
                    Vec::new(),
                    style,
                );
            }
            "widget_management_rows" => {
                use sleepy_app::widgets::forms::all_widget_variants;
                use sleepy_app::widgets::management::PlacedWidgetItem;
                let variants = all_widget_variants();
                let items = vec![
                    PlacedWidgetItem {
                        widget_id: 1,
                        variant: variants[0],
                        table_name: Some(golden_table().name),
                    },
                    PlacedWidgetItem {
                        widget_id: 2,
                        variant: variants[1],
                        table_name: None,
                    },
                    PlacedWidgetItem {
                        widget_id: 3,
                        variant: variants[2],
                        table_name: None,
                    },
                ];
                let _ = sleepy_app::screens::widgets::ui::show_management_rows(
                    ui, scheme, items, style,
                );
            }
            other => panic!("未知小组件画廊/管理页场景: {other}"),
        });
    });
}

/// B06: 周视图整页场景 — render::pages::show_week_page(:2702) 直消费,
/// 固定种子课表/课程(golden_table/golden_courses), 周一到周日全可见,
/// 窄宽度变体(narrow width)用于核对 WeekStrip 日期胶囊在空间不足时换行。
fn paint_week_page_frame(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    dark: bool,
    w: f32,
    h: f32,
) {
    use sleepy_app::render::pages::WeekPageContext;
    ui.painter()
        .rect_filled(ui.max_rect(), 0.0, scheme.background);
    let area = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(w, h));
    ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
        ui.set_clip_rect(area);
        let table = golden_table();
        let courses = golden_courses();
        let visible_days: Vec<i32> = (1..=7).collect();
        let grey_days: Vec<i32> = Vec::new();
        let ctx = WeekPageContext {
            start_date: table.start_date.clone(),
            current_week: 15,
            today: golden_date(),
            show_date: true,
            dark,
            ..WeekPageContext::default()
        };
        let _ = sleepy_app::render::pages::show_week_page(
            ui,
            scheme,
            &courses,
            &visible_days,
            Some(table.time_json.as_str()),
            &grey_days,
            1.0,
            1.0,
            false,
            "auto",
            false,
            false,
            &ctx,
            |_course| 0xFF6750A4,
        );
    });
}

/// 第 4 步(G13-conflict) 固定课程数据: 两课/三课冲突, 同日同节次(day=1,
/// start_node=1, step=1), 课名固定便于肉眼核对叠层/徽标画面。
fn conflict_scene_course(id: i64, name: &str) -> Course {
    Course {
        id,
        day: 1,
        start_node: 1,
        step: 1,
        start_week: 1,
        end_week: 20,
        course_name: name.to_string(),
        ..Course::default()
    }
}

/// scenes.json 冲突叠层场景 id → (样式, 课程集)。
fn conflict_scene_courses(variant: &str) -> (&'static str, Vec<Course>) {
    let two = vec![
        conflict_scene_course(9001, "高等数学"),
        conflict_scene_course(9002, "大学英语"),
    ];
    let three = vec![
        conflict_scene_course(9001, "高等数学"),
        conflict_scene_course(9002, "大学英语"),
        conflict_scene_course(9003, "程序设计"),
    ];
    match variant {
        "stack_two" => ("stack", two),
        "rail_two" => ("rail", two),
        "fold_two" => ("fold", two),
        "stack_three_badge" => ("stack", three),
        "picker_three_open" => ("stack", three),
        other => panic!("scenes.json 未知冲突叠层场景: {other}"),
    }
}

/// 第 4 步(G13-conflict): 冲突叠层课表网格场景——单页课表网格(非完整壳),
/// 复用 show_schedule_page_dated 真实绘制入口(第 1-3 步同一函数), 固定
/// 课程数据按 scenes.json variants 分流; picker_three_open 额外在网格之
/// 上叠一帧选课弹窗(数据取该簇唯一 Badge 命中, 不走手势模拟)。
fn paint_conflict_schedule_frame(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    ui_style: UiStyle,
    dark: bool,
    w: f32,
    h: f32,
    variant: &'static str,
) {
    ui.painter()
        .rect_filled(ui.max_rect(), 0.0, scheme.background);
    let area = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(w, h));
    ui.scope_builder(egui::UiBuilder::new().max_rect(area), |ui| {
        ui.set_clip_rect(area);
        let table = golden_table();
        let (style, courses) = conflict_scene_courses(variant);
        let visible_days: Vec<i32> = vec![1];
        let date_ctx = ScheduleDateContext {
            start_date: table.start_date.clone(),
            current_week: 15,
            today: golden_date(),
        };
        let cfg = ConflictPaintConfig {
            style: style.to_string(),
            stack_inset: sleepy_core::prefs::keys::CONFLICT_TOP_INSET_DEFAULT,
            rail_inset: sleepy_core::prefs::keys::CONFLICT_TOP_INSET_DEFAULT,
            fold_size: sleepy_core::prefs::keys::CONFLICT_FOLD_SIZE_DEFAULT,
            session: ScheduleOverrideSession::default(),
            default_top: std::collections::HashMap::new(),
        };
        let snapshot = show_schedule_page_dated(
            ui,
            scheme,
            &courses,
            Some(table.time_json.as_str()),
            &visible_days,
            &SchedulePageEnv::default(),
            &ScheduleCardStyle::default(),
            &[],
            dark,
            Some(&date_ctx),
            Some(&cfg),
            |_course| 0xFF6750A4,
        );
        if variant != "picker_three_open" {
            return;
        }
        let Some(snapshot) = snapshot else {
            return;
        };
        let Some(badge) = snapshot.conflict_hits.iter().find(|h| {
            matches!(
                h.kind,
                sleepy_app::render::conflict_paint::ConflictHitKind::Badge
            )
        }) else {
            return;
        };
        let Some(data) = &badge.badge else {
            return;
        };
        let theme = golden_dialog_theme(ui, ui_style);
        sleepy_app::render::dialog_shell::with_dialog_theme(ui.ctx(), theme, || {
            let _ = sleepy_app::render::conflict_picker::show_conflict_course_picker(
                ui.ctx(),
                scheme,
                &data.courses,
                &data.layer_rep_of,
                data.top_rep_id,
                true,
                "zh",
            );
        });
    });
}

/// 主页 tab → 页面绘制单点 (双栏右半与单栏内容区共用)。
#[allow(clippy::too_many_arguments)]
fn paint_tab_pane(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    tab: GoldenTab,
    scheme: &WakeUpColorScheme,
    dark: bool,
    neutral: u32,
    ui_style: UiStyle,
    compact: bool,
    header_variant: &'static str,
) {
    match tab {
        GoldenTab::Schedule => {
            paint_schedule_pane(ui, rect, scheme, dark, neutral, ui_style, header_variant)
        }
        GoldenTab::Today => paint_today_pane(ui, rect, scheme, dark, neutral, compact),
        GoldenTab::Manage => paint_manage_pane(ui, rect, scheme, ui_style),
        GoldenTab::Mine => paint_mine_pane(ui, rect, scheme, ui_style),
    }
}

/// 管理页: 固定种子课表/周次/课程数直入 show_manage_tab_styled (基线 ManagementPage)。
/// 接上当帧 ui_style (修复轮: 旧实现恒经典, 液态玻璃目标与经典逐像素相同)。
fn paint_manage_pane(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    scheme: &WakeUpColorScheme,
    ui_style: UiStyle,
) {
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
        ui.set_clip_rect(rect);
        let table = golden_table();
        let courses = golden_courses();
        show_manage_tab_styled(ui, scheme, Some(&table), 15, courses.len(), ui_style);
    });
}

/// 我的页: MineInput 固定种子直入 build_mine_view_model → show_mine_page。
/// 设置族风格 = liquid_glass × 管线宿主能力 (glass_settings_style 同闸)。
fn paint_mine_pane(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    scheme: &WakeUpColorScheme,
    ui_style: UiStyle,
) {
    use sleepy_app::screens::mine::model::{build_mine_view_model, MineCourse, MineInput};
    let input = MineInput {
        table_count: 1,
        courses: golden_courses()
            .into_iter()
            .map(|c| MineCourse {
                course_name: c.course_name,
                group_id: c.id,
            })
            .collect(),
        period_table_count: 1,
        liquid_glass: ui_style == UiStyle::LiquidGlass,
        start_view: "cards".to_string(),
        reminder_enabled: true,
        language: "zh-CN".to_string(),
        update_notice_visible: false,
        version_name: sleepy_app::screens::mine::about::VERSION_NAME.to_string(),
    };
    let view = build_mine_view_model(&input);
    let style = sleepy_app::glass_host::availability::glass_settings_style(
        ui_style == UiStyle::LiquidGlass,
        Some(PipelineTier::Full),
    );
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
        ui.set_clip_rect(rect);
        show_mine_page(ui, scheme, style, &view);
    });
}

/// 课表夹具环境: 空偏好经 prefs_bridge 装配, 即安卓出厂默认(v1.1.0 AppPrefs.kt:123
/// 午休加宽关, :1040-1041 网格别名关, :751-752 与 :929-930 缩放、圆角比 1.0);
/// 密度与字体缩放取 1.0。不用 SchedulePageEnv::default(): 那里两个开关都开。
pub fn schedule_fixture_env() -> SchedulePageEnv {
    use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs};
    sleepy_app::host::prefs_bridge::schedule_page_env(
        &AppPrefs::new(JsonFilePrefs::in_memory()),
        1.0,
        1.0,
    )
}

/// 课表 pane: 固定种子课程 + 第 15 周投影 (全课 1-20 周恒在周)。
/// 课表页顶栏固定输入: 第 15 周投影恒为"实际周"(课表 1-20 周全程在, 无提醒越界),
/// 学期状态恒 InRange — 与 schedule_fixture_env 同一只读装配纪律, 不产第二份决策。
const GOLDEN_SCHEDULE_WEEK: i32 = 15;

#[allow(clippy::too_many_arguments)]
fn paint_schedule_pane(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    scheme: &WakeUpColorScheme,
    dark: bool,
    neutral: u32,
    ui_style: UiStyle,
    header_variant: &'static str,
) {
    let courses = golden_courses();
    let colors = course_colors(&courses, dark, neutral);
    let mut env = schedule_fixture_env();
    // 课表网格节次头变体夹具(补缺件场景): "three_line" 切三行式布局,
    // "hide_time" 开 hideTime 单行缩字, "no_date" 关日头日期(KEY_SHOW_DATE,
    // CourseTableView.kt:156 showDate=false), 其余(含 "default")保持出厂默认。
    match header_variant {
        "three_line" => env.header_layout = "three_line",
        "hide_time" => env.header_hide_time = true,
        "no_date" => env.show_date = false,
        _ => {}
    }
    let style = ScheduleCardStyle {
        sub_info: "room".to_string(),
        holiday_style: "grey".to_string(),
    };
    let visible_days: Vec<i32> = (1..=7).collect();
    let glass_tier = if ui_style == UiStyle::LiquidGlass {
        Some(PipelineTier::Full)
    } else {
        None
    };
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
        ui.set_clip_rect(rect);
        use sleepy_app::screens::schedule::topbar as tb;
        let week = GOLDEN_SCHEDULE_WEEK;
        let week_label = sleepy_app::render::strings::resolve_string("schedule_current_week")
            .replace("%1$d", &week.to_string());
        let number_label = tb::week_number_label(week);
        let week_description = tb::week_description(tb::SemesterStatus::InRange, week, None);
        let _clicks = render_schedule_topbar(
            ui,
            scheme,
            header_variant == "p07_history_keep",
            header_variant == "p07_history_keep",
            header_variant == "p07_history_keep",
            week,
            week,
            &week_label,
            &number_label,
            &week_description,
            ui_style,
            glass_tier,
        );
        let optical = ui_style == UiStyle::LiquidGlass;
        if matches!(header_variant, "p07_week_held" | "p07_action_held") {
            let tag = if header_variant == "p07_week_held" {
                "schedule_week_label"
            } else {
                "schedule_add_course"
            };
            if let Some(response) = ui.ctx().read_response(ui.scope_id().with(tag)) {
                ui.ctx().data_mut(|d| {
                    d.insert_temp(egui::Id::unique("p07-golden-press"), response.rect.center())
                });
            }
        }
        let selected = if header_variant == "p07_switch_middle" && ui.input(|i| i.time) > 0.0 {
            tb::ViewMode::Full
        } else {
            tb::ViewMode::Cards
        };
        let _ = show_view_switcher(ui, scheme, selected, optical);
        let mut pager = sleepy_app::render::pages::WeekPager::new(week);
        let elapsed = match header_variant {
            "p07_week_start" => Some(0.0),
            "p07_week_middle" => Some(0.15),
            "p07_week_end" => Some(0.3),
            _ => None,
        };
        if let Some(elapsed) = elapsed {
            pager.request(week + 1, 20, ui.input(|i| i.time) - elapsed);
        }
        sleepy_app::render::pages::show_week_pager(ui, &mut pager, 20, false, |ui, week, _| {
            // 日头日期/isToday 锚日上下文与真实应用同源(main.rs paint_schedule 装配处):
            // 种子课表 start_date、当前周与固定墙钟 today。
            let date_ctx = ScheduleDateContext {
                start_date: golden_table().start_date,
                current_week: week,
                today: golden_date(),
            };
            // 固定默认配置(不走偏好/会话, 基线截图目标恒定): rail 样式 + core 出厂
            // 收窄量(sleepy_core::prefs::keys::CONFLICT_TOP_INSET_DEFAULT), 会话态与
            // 默认置顶表均空。
            let conflict_cfg = ConflictPaintConfig {
                style: "rail".to_string(),
                stack_inset: sleepy_core::prefs::keys::CONFLICT_TOP_INSET_DEFAULT,
                rail_inset: sleepy_core::prefs::keys::CONFLICT_TOP_INSET_DEFAULT,
                fold_size: sleepy_core::prefs::keys::CONFLICT_FOLD_SIZE_DEFAULT,
                session: ScheduleOverrideSession::default(),
                default_top: std::collections::HashMap::new(),
            };
            let float_capture = matches!(header_variant, "float_lifted" | "p07_other_week")
                .then(|| sleepy_app::glass_host::neutral_blur::GridBlurCapture::begin(ui));
            let grid = show_schedule_page_dated(
                ui,
                scheme,
                &courses,
                Some(sleepy_core::time_table::DEFAULT_TIME_JSON),
                &visible_days,
                &env,
                &style,
                &[],
                dark,
                Some(&date_ctx),
                Some(&conflict_cfg),
                |c| colors.get(&c.id).copied().unwrap_or(neutral),
            );
            if let (Some(capture), Some(snapshot)) = (float_capture, grid) {
                let Some((course, rect)) = snapshot.cards.first() else {
                    return;
                };
                use sleepy_app::screens::schedule::float_drag::{CourseFloatState, FloatLift};
                let mut state = CourseFloatState::default();
                state.lift(
                    course.clone(),
                    FloatLift {
                        day: course.day,
                        week,
                        start_node: course.start_node,
                        end_node: course.start_node + course.step.max(1) - 1,
                        x: rect.min.x,
                        y: rect.min.y,
                        width: rect.width(),
                        height: rect.height(),
                        is_grey: false,
                    },
                );
                let mut effect = sleepy_app::glass_host::neutral_blur::FloatGridEffects::default();
                if header_variant == "p07_other_week" {
                    state.sync_settled_week(week + 1, Some(week + 1));
                    assert!(!state.active());
                    return;
                }
                effect.set_gpu_limit(Some(8192));
                effect.frame(&state, Some(golden_table().id), week, 0.0);
                let frame = effect.frame(&state, Some(golden_table().id), week, 1.0);
                capture.paint(ui, frame, scheme);
                let mut paint_state = state.clone();
                paint_state.x += snapshot.origin.x;
                paint_state.y += snapshot.origin.y;
                sleepy_app::render::float_host::paint_float_card(
                    ui,
                    &paint_state,
                    &env,
                    scheme,
                    &style,
                    dark,
                    |c| colors.get(&c.id).copied().unwrap_or(neutral),
                );
                let appearance = sleepy_app::render::float_host::FloatActionAppearance {
                    theme: sleepy_app::theme::mode::ThemeResolution {
                        scheme: *scheme,
                        dark,
                        ui_style,
                    },
                    tier: Some(PipelineTier::Full),
                    scale: 1.0,
                };
                let _ = sleepy_app::render::float_host::show_float_actions_with_material(
                    ui,
                    &mut state,
                    snapshot.origin,
                    false,
                    &appearance,
                );
            }
        });
    });
}

/// 今日 pane: TodayInput 固定种子直入 build_today_view_model。
/// 今日 pane: TodayInput 固定种子直入 build_today_view_model。容器随 compact
/// 走真实壳层决策(main.rs paint_pane: 双栏 = CompactTodayPane, 单栏 = TodayScreen
/// 整页 D7), 不再恒 Compact — 修复轮: 旧实现忽略 compact, 单栏今日页目标缺 16/16
/// 整页边距、只有双栏 12/12 紧凑边距一种画面。
fn paint_today_pane(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    scheme: &WakeUpColorScheme,
    dark: bool,
    neutral: u32,
    compact: bool,
) {
    let courses = golden_courses();
    let colors = course_colors(&courses, dark, neutral);
    let input = TodayInput {
        today: golden_date(),
        current_table: Some(golden_table()),
        current_week: 15,
        courses,
        time_json: Some(sleepy_core::time_table::DEFAULT_TIME_JSON.to_string()),
        ..TodayInput::default()
    };
    let model = build_today_view_model(&input);
    let container = if compact {
        sleepy_app::render::pages::TodayContainer::Compact
    } else {
        sleepy_app::render::pages::TodayContainer::FullPage { nav_extra: 0.0 }
    };
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
        ui.set_clip_rect(rect);
        show_today_page(ui, scheme, &model, golden_now(), dark, container, |c| {
            colors.get(&c.id).copied().unwrap_or(neutral)
        });
    });
}

/// 小窗五形态帧: 种子数据 → widgets_paint 单点 (族级标准档)。
/// verify-2 D1: ui_style 传入后玻璃档在整窗 rect 上叠 16dp 轮廓发丝
/// (golden_meta 单点: widget_pane_outline 四角 + glass_border_rgba 色值,
/// 线宽 dock_border_width_dp 1dp×density), 经典档不叠 — 玻璃目标由此
/// 与经典目标产生可判别图元差异 (旧实现丢弃 ui_style, 两者逐像素相同)。
fn paint_widget_frame(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    dark: bool,
    ui_style: UiStyle,
    form: WidgetForm,
    long_names: bool,
    w: f32,
    h: f32,
    header_variant: &'static str,
) {
    let today = golden_date();
    let mut courses = golden_courses();
    if long_names {
        // 竖排极矮卡夹具: 长课名触发贪心截断/首字缩放 (fit_vertical_name
        // 的极端矮卡分支), 数据确定性不变 (固定覆盖首两门)。
        // 审计发现(parity_audit/report.md 7.5): vert_small(110x110) 与普通
        // small(110x110) 同尺寸, 原夹具只换了课名, 未动节次跨度。110x110
        // 下单格太小, 课名区域本就不出字形(实测: 把替换名换成首字不同的
        // 名字后, 两档 PNG 仍逐字节相同, 证明矮卡下课名文字确实不可见,
        // 不是"首字恰好相同"的巧合)。真正让 vert_small/vert_ultra 变成
        // 「极矮卡」的是节次数(max_node)更多、行更矮: 这里把第二门课延伸
        // 到第 8 节, max_node 由 4 升到 8, 表头行数与每行高度随之改变,
        // 画面不再与 small 档同形; 只改这两门课的数据, 不碰 scenes.json
        // 的档位尺寸表。
        for c in courses.iter_mut().take(2) {
            if c.id == 1 {
                c.course_name = "综合素养与创新实践（高等数学先修）Advanced Practice".to_string();
            } else {
                c.course_name = "跨学科项目研讨与线性代数应用提高课程".to_string();
                c.step = 6;
            }
        }
    }
    let neutral = neutral_argb(scheme);
    let colors = course_colors(&courses, dark, neutral);
    let tj = sleepy_core::time_table::DEFAULT_TIME_JSON.to_string();
    let day_courses =
        |day: i32| -> Vec<Course> { courses.iter().filter(|c| c.day == day).cloned().collect() };
    let mut today_data = WidgetData::new(today, day_courses(1), tj.clone(), true);
    today_data.is_dark = dark;
    let days: Vec<DayData> = (0..7i64)
        .map(|offset| {
            use chrono::Datelike as _;
            let date = today + chrono::Duration::days(offset);
            DayData::new(
                date,
                date.weekday().number_from_monday() as i32,
                day_courses(offset as i32 + 1),
                tj.clone(),
            )
        })
        .collect();
    let mut week = WeekData::new(days.clone(), true);
    week.is_dark = dark;
    week.compact_window = week.days.clone();
    let mut two_day = TwoDayData::new(days[..2].to_vec(), true);
    two_day.is_dark = dark;
    // 度量闭包: EguiMeasure 同口径 (layout_no_wrap galley.size().x, LabelSmall 11)。
    let painter = ui.painter().clone();
    let measure = move |text: &str| -> f32 {
        painter
            .layout_no_wrap(
                text.to_string(),
                egui::FontId::new(11.0, egui::FontFamily::Proportional),
                egui::Color32::WHITE,
            )
            .size()
            .x
    };
    // 夹具用内存空偏好(固定数据, 不含自定义主题); 宿主 paint_widget_form 的偏好由调用方传入。
    let mut prefs = JsonFilePrefs::in_memory();
    // 小窗节次头变体夹具(补缺件场景, 仅 WeekGrid 消费): "three_line" 切三行
    // 布局卡, "center" 在 legacy 布局下切时间居中对齐; 其余(含 "default")
    // 维持出厂默认 legacy/dash。两个 key 的归一在 render 层(normalize_*)
    // 完成, 这里只写入原始 prefs 值, 与真实偏好读取路径同源。
    if form == WidgetForm::WeekGrid {
        match header_variant {
            "three_line" => {
                sleepy_core::prefs::store::PrefsStore::put_string(
                    &mut prefs,
                    sleepy_core::prefs::keys::KEY_PERIOD_HEADER_LAYOUT,
                    "three_line",
                );
            }
            "center" => {
                sleepy_core::prefs::store::PrefsStore::put_string(
                    &mut prefs,
                    sleepy_core::prefs::keys::KEY_PERIOD_HEADER_TIME_ALIGNMENT,
                    "center",
                );
            }
            _ => {}
        }
    }
    match form {
        WidgetForm::Today => {
            show_today_widget(
                ui,
                scheme,
                &prefs,
                &today_data,
                WidgetFamily::Today,
                h,
                Some(GOLDEN_NOW_MIN),
                true,
                false,
                true,
                WidgetScrollPolicy::Fixed,
                true,
                &measure,
                &|c: &Course| colors.get(&c.id).copied().unwrap_or(neutral),
            );
        }
        WidgetForm::TwoDay => {
            show_two_day_widget(
                ui,
                scheme,
                &prefs,
                &two_day,
                WidgetFamily::TwoDay,
                h,
                Some(GOLDEN_NOW_MIN),
                today,
                sleepy_app::widgets::fixed_window::FOOTER_H_DP,
                WidgetScrollPolicy::Fixed,
                true,
                &measure,
                &|c: &Course| colors.get(&c.id).copied().unwrap_or(neutral),
            );
        }
        WidgetForm::WeekList => {
            show_week_list_widget(
                ui,
                scheme,
                &prefs,
                &week,
                WidgetFamily::WeekList,
                h,
                0.0,
                WidgetScrollPolicy::Fixed,
                true,
                today,
                &measure,
                &|c: &Course| colors.get(&c.id).copied().unwrap_or(neutral),
            );
        }
        WidgetForm::WeekView => {
            show_week_view_widget(
                ui,
                scheme,
                &prefs,
                &week,
                WidgetFamily::WeekView,
                today,
                h,
                WidgetScrollPolicy::Fixed,
                true,
            );
        }
        WidgetForm::WeekGrid => {
            show_week_grid_compact_widget(
                ui,
                &week,
                today,
                w,
                h,
                1.0,
                1.0,
                week_grid_max_node(&week),
                false,
                true,
                false,
                "dot",
                &Default::default(),
                0,
                scheme,
                &prefs,
                |c| colors.get(&c.id).copied().unwrap_or(neutral),
            );
        }
    }
    // verify-2 D1: 玻璃档整窗 pane 轮廓发丝 (最后叠层, 覆盖内容边缘)。
    // 色值/圆角/线宽全部取 golden_meta 与 glass::fallback 单点, 禁重写常量。
    if ui_style == UiStyle::LiquidGlass {
        let outline = widget_pane_outline(w, h);
        let border = sleepy_app::render::golden_meta::glass_border_rgba(dark);
        let to_u8 = |c: f32| (c.clamp(0.0, 1.0) * 255.0).round() as u8;
        let color = egui::Color32::from_rgba_unmultiplied(
            to_u8(border[0]),
            to_u8(border[1]),
            to_u8(border[2]),
            to_u8(border[3]),
        );
        let rect = ui.max_rect();
        ui.painter().rect_stroke(
            rect,
            outline.corners_dp[0],
            egui::Stroke::new(
                sleepy_glass::fallback::dock_border_width_dp(ui.ctx().pixels_per_point()),
                color,
            ),
            egui::epaint::StrokeKind::Middle,
        );
    }
}

/// B02 组件帧: 分段切换器 SegmentedSwitcher 真绘制面 (`render::segmented::show_segmented_at`)。
/// 画布按组件设计宽 320、高 120 (占位高经典 44、玻璃 48, 上下留观察余量), 背景取
/// scheme.background (组件自身不自铺底)。画一条三选项、带徽标的经典/玻璃分段,
/// 选中第一段, 露出滑块色块、文字、徽标胶囊三要素; `glass` 由主题的 UiStyle 决定
/// (玻璃主题 true, 经典/自定义 false), 深浅由 scheme 决定。
fn paint_segmented_component_frame(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    ui_style: UiStyle,
    form: ComponentForm,
    w: f32,
    _h: f32,
) {
    ui.painter()
        .rect_filled(ui.max_rect(), 0.0, scheme.background);
    assert_eq!(
        form,
        ComponentForm::Segmented,
        "组件族目前只有分段切换器一种形态"
    );
    let glass = ui_style == UiStyle::LiquidGlass;
    let options = vec![
        sleepy_app::render::segmented::SegmentOption::with_badge("week", "周视图", "实验"),
        sleepy_app::render::segmented::SegmentOption::new("day", "日视图"),
        sleepy_app::render::segmented::SegmentOption::new("list", "列表"),
    ];
    let pad = 16.0;
    let width = (w - pad * 2.0).max(0.0);
    let rect = egui::Rect::from_min_size(egui::pos2(pad, pad), egui::vec2(width, 48.0));
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
        sleepy_app::render::segmented::show_segmented_at(
            ui,
            scheme,
            glass,
            "golden_segmented",
            &options,
            &"week",
            width,
            None,
            None,
        );
    });
}

/// 手写 PNG 编码 (8bit RGBA 非交错, filter 0): IHDR/IDAT/IEND,
/// zlib 压缩 flate2 + CRC32 crc32fast (workspace 既有依赖)。
/// compare.py read_png_rgba 直接可解; 尺寸/数据长不符显式 Err。
pub fn encode_png_rgba(width: u32, height: u32, rgba: &[u8]) -> Result<Vec<u8>, String> {
    if width == 0 || height == 0 {
        return Err("png dimensions must be nonzero".to_string());
    }
    let expect = width as usize * height as usize * 4;
    if rgba.len() != expect {
        return Err(format!(
            "png data length {} != {expect} ({width}x{height} rgba)",
            rgba.len()
        ));
    }
    fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], body: &[u8]) {
        out.extend_from_slice(&(body.len() as u32).to_be_bytes());
        out.extend_from_slice(kind);
        out.extend_from_slice(body);
        let mut hasher = crc32fast::Hasher::new();
        hasher.update(kind);
        hasher.update(body);
        out.extend_from_slice(&hasher.finalize().to_be_bytes());
    }
    let mut out = Vec::new();
    out.extend_from_slice(b"\x89PNG\r\n\x1a\n");
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &ihdr);
    let stride = width as usize * 4;
    let mut raw = Vec::with_capacity((stride + 1) * height as usize);
    for row in rgba.chunks(stride) {
        raw.push(0u8);
        raw.extend_from_slice(row);
    }
    let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    std::io::Write::write_all(&mut encoder, &raw).map_err(|e| format!("zlib: {e}"))?;
    let idat = encoder.finish().map_err(|e| format!("zlib finish: {e}"))?;
    chunk(&mut out, b"IDAT", &idat);
    chunk(&mut out, b"IEND", &[]);
    Ok(out)
}

/// 真实离屏截屏 (CI only 执行路径): headless wgpu → egui 帧 →
/// egui_wgpu Renderer 录进 gamma RT (Rgba8Unorm, mip=1) → readback → PNG。
/// 本机 Hackintosh 禁调用本函数 (harness #[ignore] 闸门)。
#[allow(dead_code, reason = "#[path] 引入方中只有 golden_harness 用")]
pub fn capture_target_to_png(
    target: &GoldenTarget,
    out_path: &std::path::Path,
) -> Result<(), String> {
    let frame = compose_target_frame(target);
    // CI 首跑红根因 (run 49547577116): epaint TexturesDelta 带未应用 delta 被
    // drop 触发 debug_assert panic (epaint-0.38.0 textures.rs:337)。
    // 成功路径 delta 已被 renderer.update_texture / free_texture 消费,
    // 但 wgpu 初始化/渲染任一步 Err 早退时整个 frame 连带未消费 delta 被
    // drop。此处守卫覆盖本函数全部返回路径 (含 ? 早退与 panic 展开):
    // drop 前显式 clear。正常走完 capture 时 set/free 已逐项移交 renderer,
    // clear 为空操作, 与真实渲染路径的消费语义一致; 失败路径 GPU 侧从未
    // 建立 (或已废弃), 无对应纹理可释放, 显式丢弃是唯一正确处理。
    struct PendingFrame(ComposedFrame);
    impl Drop for PendingFrame {
        fn drop(&mut self) {
            self.0.textures_delta.clear();
        }
    }
    impl std::ops::Deref for PendingFrame {
        type Target = ComposedFrame;
        fn deref(&self) -> &ComposedFrame {
            &self.0
        }
    }
    let frame = PendingFrame(frame);
    if frame.primitives.is_empty() {
        return Err(format!(
            "{}: empty frame, refusing to write blank PNG",
            target.id
        ));
    }
    // verify-2 D3: 必须走 *_from_env (wgpu-types-30.0.2 instance.rs:85-88,
    // 非 env 构造 backends 恒 all)。CI 的 WGPU_BACKEND=gl 只对 env 构造生效;
    // 用非 env 构造时 runner 一旦有 Vulkan 软驱动, 适配器选择静默漂移,
    // 基线跨 runner 不可复现。契约锁见 targets.rs 文件尾注释锁与
    // golden_targets_contract.rs capture 入口说明。
    let instance =
        wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let adapter = {
        let mut fut = std::pin::pin!(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            force_fallback_adapter: false,
            compatible_surface: None,
            ..Default::default()
        }));
        use std::future::Future as _;
        let waker = std::task::Waker::noop();
        let mut cx = std::task::Context::from_waker(waker);
        loop {
            if let std::task::Poll::Ready(v) = fut.as_mut().poll(&mut cx) {
                break v.map_err(|e| format!("adapter: {e}"))?;
            }
            instance.poll_all(true);
        }
    };
    let (device, queue) = block_on_device_request(&instance, &adapter)?;
    let w = target.width;
    let h = target.height;
    let screen = egui_wgpu::ScreenDescriptor {
        size_in_pixels: [w, h],
        pixels_per_point: 1.0,
    };
    let rt_format = sleepy_app::glass_host::pipeline::RT_FORMAT;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("golden-rt"),
        size: wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: rt_format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let mut renderer =
        egui_wgpu::Renderer::new(&device, rt_format, egui_wgpu::RendererOptions::PREDICTABLE);
    // 玻璃档 Dock 光学链: GlassHostState 进 callback_resources (glass-3 契约)。
    // 经典/降级档不装 pane 回调, state 仅承载 capture_renderer 语义不触发。
    if matches!(
        target.theme,
        ThemeVariant::GlassLight | ThemeVariant::GlassDark
    ) || target.header_variant == "float_lifted"
    {
        renderer
            .callback_resources
            .insert(GlassHostState::new(&device));
    }
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("golden-enc"),
    });
    for (id, deltas) in &frame.textures_delta.set {
        for delta in deltas {
            renderer.update_texture(&device, &queue, *id, delta);
        }
    }
    let extra = renderer.update_buffers(&device, &queue, &mut encoder, &frame.primitives, &screen);
    {
        let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("golden-pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        let mut pass = pass.forget_lifetime();
        renderer.render(&mut pass, &frame.primitives, &screen);
    }
    for id in &frame.textures_delta.free {
        renderer.free_texture(id);
    }
    // readback: 256 字节行对齐 (wgpu COPY_BYTES_PER_ROW_ALIGNMENT)。
    let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let unpadded = w * 4;
    let padded = unpadded.div_ceil(align) * align;
    let readback = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("golden-readback"),
        size: (padded * h) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded),
                rows_per_image: Some(h),
            },
        },
        wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
    );
    queue.submit(extra.into_iter().chain(std::iter::once(encoder.finish())));
    let (tx, rx) = std::sync::mpsc::channel();
    readback.slice(..).map_async(wgpu::MapMode::Read, move |r| {
        let _ = tx.send(r);
    });
    loop {
        let _ = device.poll(wgpu::PollType::wait_indefinitely());
        if let Ok(r) = rx.try_recv() {
            r.map_err(|e| format!("map: {e}"))?;
            break;
        }
    }
    let rgba = {
        let mapped = readback
            .slice(..)
            .get_mapped_range()
            .map_err(|e| format!("mapped range: {e}"))?;
        let mut out = Vec::with_capacity((unpadded * h) as usize);
        for row in mapped.chunks(padded as usize) {
            out.extend_from_slice(&row[..unpadded as usize]);
        }
        out
    };
    readback.unmap();
    let png = encode_png_rgba(w, h, &rgba)?;
    if let Some(parent) = out_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("mkdir {}: {e}", parent.display()))?;
    }
    std::fs::write(out_path, png).map_err(|e| format!("write {}: {e}", out_path.display()))?;
    Ok(())
}

/// request_device 的无 pollster 阻塞等待 (adapter future 同款手动轮询)。
#[allow(dead_code, reason = "#[path] 引入方中只有 golden_harness 用")]
fn block_on_device_request(
    instance: &wgpu::Instance,
    adapter: &wgpu::Adapter,
) -> Result<(wgpu::Device, wgpu::Queue), String> {
    use std::future::Future as _;
    let mut fut = std::pin::pin!(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("golden-device"),
        ..Default::default()
    }));
    let waker = std::task::Waker::noop();
    let mut cx = std::task::Context::from_waker(waker);
    loop {
        if let std::task::Poll::Ready(v) = fut.as_mut().poll(&mut cx) {
            return v.map_err(|e| format!("device: {e}"));
        }
        instance.poll_all(true);
    }
}
