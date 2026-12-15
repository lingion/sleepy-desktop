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

/// 固定种子 (全部目标同一份种子数据, 数据构造归渲染批消费)。
pub const GOLDEN_SEED: u64 = 1_735_654_321;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GoldenFamily {
    Shell,
    Widget,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ThemeVariant {
    ClassicLight,
    ClassicDark,
    GlassLight,
    GlassDark,
}

impl ThemeVariant {
    pub fn slug(self) -> &'static str {
        match self {
            ThemeVariant::ClassicLight => "classic_light",
            ThemeVariant::ClassicDark => "classic_dark",
            ThemeVariant::GlassLight => "glass_light",
            ThemeVariant::GlassDark => "glass_dark",
        }
    }
}

/// 小窗三档声明尺寸 (单点消费 widgets/forms.rs 常量, 与 res/xml 对应)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WidgetTier {
    Standard,
    Wide,
    Small,
}

impl WidgetTier {
    pub fn w(self) -> u32 {
        match self {
            WidgetTier::Standard => sleepy_app::widgets::forms::L_W as u32,
            WidgetTier::Wide => sleepy_app::widgets::forms::M_W as u32,
            WidgetTier::Small => sleepy_app::widgets::forms::S_W as u32,
        }
    }
    pub fn h(self) -> u32 {
        match self {
            WidgetTier::Standard => sleepy_app::widgets::forms::L_H as u32,
            WidgetTier::Wide => sleepy_app::widgets::forms::M_H as u32,
            WidgetTier::Small => sleepy_app::widgets::forms::S_H as u32,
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
}

impl GoldenTarget {
    pub fn baseline_path(&self) -> String {
        format!("tests/golden/baselines/{}", self.id)
    }
}

/// 目标外观元数据(义务6, 台账 Ruling 509 消费面): harness 与 compare.py
/// 对表的可测量真源, 全部取自 render::golden_meta 单点, 本文件不重写色值。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TargetMeta {
    /// 小窗 pane 轮廓(16dp 四角); 主壳/Dock 轮廓由形状批供给, 此处 None。
    pub pane_outline: Option<PaneOutline>,
    /// 发丝 border.rgb(8bit): 液态玻璃档 Some, 经典档 None。
    pub border_rgb8: Option<[u8; 3]>,
    /// coverage_growth 判据方向: 亮发丝 +1 / 暗发丝 -1; 经典档 None。
    pub growth_direction: Option<i32>,
}

pub fn target_meta(target: &GoldenTarget) -> TargetMeta {
    let pane_outline = match target.family {
        GoldenFamily::Widget => Some(widget_pane_outline(target.width as f32, target.height as f32)),
        GoldenFamily::Shell => None,
    };
    let border_rgb8 = match target.theme {
        ThemeVariant::GlassLight => Some(glass_border_rgb8(false)),
        ThemeVariant::GlassDark => Some(glass_border_rgb8(true)),
        ThemeVariant::ClassicLight | ThemeVariant::ClassicDark => None,
    };
    let growth_direction = border_rgb8.map(|rgb| {
        border_growth_direction([
            rgb[0] as f32 / 255.0,
            rgb[1] as f32 / 255.0,
            rgb[2] as f32 / 255.0,
        ])
    });
    TargetMeta { pane_outline, border_rgb8, growth_direction }
}

const THEMES: [ThemeVariant; 4] = [
    ThemeVariant::ClassicLight,
    ThemeVariant::ClassicDark,
    ThemeVariant::GlassLight,
    ThemeVariant::GlassDark,
];

/// 全量目标表 (确定性排序, 契约锁 ids_are_unique_and_deterministically_sorted)。
pub fn golden_targets() -> Vec<GoldenTarget> {
    let mut out = Vec::new();
    for theme in THEMES {
        // 双栏平板态: 宽>=600dp 且 宽>=高 (DESIGN.md 自适应不变量 1)。
        out.push(GoldenTarget {
            id: leak_id(format!("shell/dual_pane/{}.png", theme.slug())),
            family: GoldenFamily::Shell,
            theme,
            widget_form: None,
            width: 1280,
            height: 800,
            seed: GOLDEN_SEED,
        });
        // 单栏手机态: 宽<600dp。
        out.push(GoldenTarget {
            id: leak_id(format!("shell/single_pane/{}.png", theme.slug())),
            family: GoldenFamily::Shell,
            theme,
            widget_form: None,
            width: 412,
            height: 915,
            seed: GOLDEN_SEED,
        });
        for form in [
            WidgetForm::Today,
            WidgetForm::TwoDay,
            WidgetForm::WeekList,
            WidgetForm::WeekView,
            WidgetForm::WeekGrid,
        ] {
            // verify-2 D9: 五形态按基线三档声明尺寸 (res/xml/*_widget_info.xml
            // 与 widgets/forms.rs 常量逐一对应), 旧 320x240 不对应任何档位。
            for (tier, width, height) in [
                ("standard", WidgetTier::Standard.w(), WidgetTier::Standard.h()),
                ("wide", WidgetTier::Wide.w(), WidgetTier::Wide.h()),
                ("small", WidgetTier::Small.w(), WidgetTier::Small.h()),
            ] {
                out.push(GoldenTarget {
                    id: leak_id(format!(
                        "widget/{}/{tier}/{}.png",
                        form.slug(),
                        theme.slug()
                    )),
                    family: GoldenFamily::Widget,
                    theme,
                    widget_form: Some(form),
                    width,
                    height,
                    seed: GOLDEN_SEED,
                });
            }
        }
    }
    out.sort_by(|a, b| a.id.cmp(b.id));
    out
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
use sleepy_glass::pipeline::decide::PipelineTier;
use sleepy_app::render::nav::{show_bottom_nav, show_rail, NavStyle};
use sleepy_app::render::pages::{
    show_schedule_page, show_today_page, ScheduleCardStyle, SchedulePageEnv,
};
use sleepy_app::render::widgets_paint::{
    show_today_widget, show_two_day_widget, show_week_grid_compact_widget, show_week_list_widget,
    show_week_view_widget,
};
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
use sleepy_core::model::{Course, TimeTable};
use sleepy_core::prefs::store::{JsonFilePrefs, UiStyle};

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
    }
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
/// DPI 钉 1.0; screen_rect = 目标逻辑尺寸; 无指针输入 (静态首帧)。
pub fn compose_target_frame(target: &GoldenTarget) -> ComposedFrame {
    let (scheme, dark, ui_style) = theme_faces(target.theme);
    let ctx = egui::Context::default();
    install_fonts(&ctx);
    ctx.set_pixels_per_point(1.0);
    // 主题视觉态与 scheme 同源 (玻璃 Dock 装配读 global_style dark_mode,
    // 必须与目标主题一致, 否则暗色目标拿到浅色 Dock 参数)。
    ctx.set_visuals(if dark { egui::Visuals::dark() } else { egui::Visuals::light() });
    let w = target.width as f32;
    let h = target.height as f32;
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(w, h))),
        ..Default::default()
    };
    let scheme2 = scheme;
    let output = ctx.run_ui(input, |ui| {
        match target.family {
            GoldenFamily::Shell => paint_shell_frame(ui, &scheme2, dark, ui_style, w, h),
            GoldenFamily::Widget => paint_widget_frame(
                ui,
                &scheme2,
                dark,
                ui_style,
                target.widget_form.expect("widget target form"),
                w,
                h,
            ),
        }
    });
    let primitives = ctx.tessellate(output.shapes, 1.0);
    ComposedFrame { primitives, textures_delta: output.textures_delta }
}

/// 主壳静态首帧: decide_shell_frame 决策 → Rail/底栏 + 课表/今日页。
/// 会话冷启动 (start_view 默认 cards → Schedule 首位), 无子页无弹层;
/// 玻璃档 dock 光学 pane 由 GlassHostState capture 链承载 (capture 帧),
/// 本帧组装只画 nav 承载面, 光学回调装配在 capture_target_to_png。
fn paint_shell_frame(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    dark: bool,
    ui_style: UiStyle,
    w: f32,
    h: f32,
) {
    let session = TabSessionState::new("cards");
    // core UiStyle → shell 接缝枚举 (prefs_bridge::to_shell_ui_style 单点)。
    let shell_style = sleepy_app::host::prefs_bridge::to_shell_ui_style(ui_style);
    // verify-2 D1: 玻璃档金像必须真开闸 — 玻璃主题注入 glass_available=true
    // 与 PipelineTier::Full (CI xvfb+llvmpipe 满血 WGSL 可用), 经典档保持
    // false/None。旧实现恒 false/None → 玻璃目标与经典逐像素相同。
    let glass = ui_style == UiStyle::LiquidGlass;
    let tier = if glass { Some(PipelineTier::Full) } else { None };
    let decision = decide_shell_frame(w, h, &session, false, shell_style, glass, 0.0);
    ui.painter().rect_filled(ui.max_rect(), 0.0, scheme.background);
    let nav_style = NavStyle { scheme: *scheme, tier };
    let neutral = neutral_argb(scheme);
    let ShellFrameDecision::Main { split, nav_form, dock_bottom_inset: inset, .. } = decision else {
        return;
    };
    if split {
        let full = ui.max_rect();
        let rail_rect =
            egui::Rect::from_min_size(full.min, egui::vec2(RAIL_WIDTH_DP, full.height()));
        show_rail(ui, rail_rect, session.selected(), false, &nav_style);
        let content_area = egui::Rect::from_min_max(
            egui::pos2(full.min.x + RAIL_WIDTH_DP, full.min.y),
            full.max,
        );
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
        ui.painter().rect_filled(left, CARD_CORNER_RADIUS, scheme.surface_container_low);
        ui.painter().rect_filled(gutter, 0.0, scheme.background);
        ui.painter().rect_filled(right, CARD_CORNER_RADIUS, scheme.surface_container_low);
        paint_schedule_pane(ui, left, scheme, dark, neutral);
        paint_today_pane(ui, right, scheme, dark, neutral);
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
        paint_schedule_pane(ui, content, scheme, dark, neutral);
        let bar_rect = egui::Rect::from_min_size(
            egui::pos2(full.min.x, content.max.y),
            egui::vec2(full.width(), bar_height),
        );
        show_bottom_nav(ui, bar_rect, nav_form, session.selected(), session.today_first(), false, &nav_style);
    }
}

/// 课表 pane: 固定种子课程 + 第 15 周投影 (全课 1-20 周恒在周)。
fn paint_schedule_pane(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    scheme: &WakeUpColorScheme,
    dark: bool,
    neutral: u32,
) {
    let courses = golden_courses();
    let colors = course_colors(&courses, dark, neutral);
    let env = SchedulePageEnv::default();
    let style = ScheduleCardStyle { sub_info: "room".to_string(), holiday_style: "grey".to_string() };
    let visible_days: Vec<i32> = (1..=7).collect();
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
        ui.set_clip_rect(rect);
        show_schedule_page(
            ui,
            scheme,
            &courses,
            Some(sleepy_core::time_table::DEFAULT_TIME_JSON),
            &visible_days,
            &env,
            &style,
            &[],
            dark,
            |c| colors.get(&c.id).copied().unwrap_or(neutral),
        );
    });
}

/// 今日 pane: TodayInput 固定种子直入 build_today_view_model。
fn paint_today_pane(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    scheme: &WakeUpColorScheme,
    dark: bool,
    neutral: u32,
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
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
        ui.set_clip_rect(rect);
        show_today_page(ui, scheme, &model, golden_now(), dark, |c| {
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
    w: f32,
    h: f32,
) {
    let today = golden_date();
    let courses = golden_courses();
    let neutral = neutral_argb(scheme);
    let colors = course_colors(&courses, dark, neutral);
    let tj = sleepy_core::time_table::DEFAULT_TIME_JSON.to_string();
    let day_courses = |day: i32| -> Vec<Course> {
        courses.iter().filter(|c| c.day == day).cloned().collect()
    };
    let mut today_data = WidgetData::new(today, day_courses(1), tj.clone(), true);
    today_data.is_dark = dark;
    let days: Vec<DayData> = (0..7i64)
        .map(|offset| {
            use chrono::Datelike as _;
            let date = today + chrono::Duration::days(offset);
            DayData::new(date, date.weekday().number_from_monday() as i32, day_courses(offset as i32 + 1), tj.clone())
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
    match form {
        WidgetForm::Today => {
            show_today_widget(
                ui, scheme, &today_data, WidgetFamily::Today, h, Some(GOLDEN_NOW_MIN),
                true, false, true, WidgetScrollPolicy::Fixed, true, &measure,
            );
        }
        WidgetForm::TwoDay => {
            show_two_day_widget(
                ui, scheme, &two_day, WidgetFamily::TwoDay, h, Some(GOLDEN_NOW_MIN),
                today, sleepy_app::widgets::fixed_window::FOOTER_H_DP,
                WidgetScrollPolicy::Fixed, true, &measure,
            );
        }
        WidgetForm::WeekList => {
            show_week_list_widget(
                ui, scheme, &week, WidgetFamily::WeekList, h, 0.0,
                WidgetScrollPolicy::Fixed, true, &measure,
            );
        }
        WidgetForm::WeekView => {
            show_week_view_widget(
                ui, scheme, &week, WidgetFamily::WeekView, h, 0.0, 16.0,
                WidgetScrollPolicy::Fixed, true, &measure,
            );
        }
        WidgetForm::WeekGrid => {
            let prefs = JsonFilePrefs::in_memory();
            show_week_grid_compact_widget(
                ui, &week, today, w, h, 1.0, 1.0, 12, false, true, false,
                "dot", &Default::default(), 0, scheme, &prefs,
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
            to_u8(border[0]), to_u8(border[1]), to_u8(border[2]), to_u8(border[3]),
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

/// 手写 PNG 编码 (8bit RGBA 非交错, filter 0): IHDR/IDAT/IEND,
/// zlib 压缩 flate2 + CRC32 crc32fast (workspace 既有依赖)。
/// compare.py read_png_rgba 直接可解; 尺寸/数据长不符显式 Err。
pub fn encode_png_rgba(width: u32, height: u32, rgba: &[u8]) -> Result<Vec<u8>, String> {
    if width == 0 || height == 0 {
        return Err("png dimensions must be nonzero".to_string());
    }
    let expect = width as usize * height as usize * 4;
    if rgba.len() != expect {
        return Err(format!("png data length {} != {expect} ({width}x{height} rgba)", rgba.len()));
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
pub fn capture_target_to_png(target: &GoldenTarget, out_path: &std::path::Path) -> Result<(), String> {
    let frame = compose_target_frame(target);
    if frame.primitives.is_empty() {
        return Err(format!("{}: empty frame, refusing to write blank PNG", target.id));
    }
    // verify-2 D3: 必须走 *_from_env (wgpu-types-30.0.2 instance.rs:85-88,
    // 非 env 构造 backends 恒 all)。CI 的 WGPU_BACKEND=gl 只对 env 构造生效;
    // 用非 env 构造时 runner 一旦有 Vulkan 软驱动, 适配器选择静默漂移,
    // 基线跨 runner 不可复现。契约锁见 targets.rs 文件尾注释锁与
    // golden_targets_contract.rs capture 入口说明。
    let instance =
        wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let adapter = {
        let fut = Box::pin(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            force_fallback_adapter: false,
            compatible_surface: None,
            ..Default::default()
        }));
        use std::future::Future as _;
        let waker = std::task::Waker::noop();
        let mut cx = std::task::Context::from_waker(waker);
        let mut fut = fut;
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
    let screen = egui_wgpu::ScreenDescriptor { size_in_pixels: [w, h], pixels_per_point: 1.0 };
    let rt_format = sleepy_app::glass_host::pipeline::RT_FORMAT;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("golden-rt"),
        size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: rt_format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let mut renderer = egui_wgpu::Renderer::new(&device, rt_format, egui_wgpu::RendererOptions::PREDICTABLE);
    // 玻璃档 Dock 光学链: GlassHostState 进 callback_resources (glass-3 契约)。
    // 经典/降级档不装 pane 回调, state 仅承载 capture_renderer 语义不触发。
    if matches!(target.theme, ThemeVariant::GlassLight | ThemeVariant::GlassDark) {
        renderer.callback_resources.insert(GlassHostState::new(&device));
    }
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("golden-enc") });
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
            layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(padded), rows_per_image: Some(h) },
        },
        wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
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
fn block_on_device_request(
    instance: &wgpu::Instance,
    adapter: &wgpu::Adapter,
) -> Result<(wgpu::Device, wgpu::Queue), String> {
    use std::future::Future as _;
    let mut fut = Box::pin(adapter.request_device(&wgpu::DeviceDescriptor {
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
