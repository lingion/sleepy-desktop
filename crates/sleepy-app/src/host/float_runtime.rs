//! D5 悬浮小窗运行面(修复批 B2 单元 9): 生产侧消费 float_shell 命令与
//! render/widgets_paint.rs 五形态绘制。基线锚: DESIGN.md:135-141 用户裁决 6
//! (复刻成桌面悬浮小窗, 几何/滚动/紧凑窗契约 1:1) + WidgetProvider 各族
//! onCreate 管线。本层只做「实例集 → eframe 视口 → 五形态帧」接线,
//! 不新造任何窗口行为: 无边框/置顶/穿透/尺寸命令全部走 float_shell 单点。
//! 本机禁开窗口: 视口真实行为归 CI 冒烟; 纯 CPU 探针锁帧组装分发。

use egui::{ViewportBuilder, ViewportCommand};

use crate::desktop::window_memory::WindowGeometry;
use crate::screens::widgets::create::CreateRequest;
use crate::theme::palette::WakeUpColorScheme;
use crate::widgets::forms::WidgetFamily;
use crate::widgets::models::{TwoDayData, WeekData, WidgetData};

/// 单个已创建实例: 稳定 widget_id + 创建请求(尺寸/设置/绑定)。
#[derive(Debug, Clone)]
pub struct FloatWidgetInstance {
    pub widget_id: i32,
    pub request: CreateRequest,
}

/// 宿主实例集: 画廊「创建」→ 注册; 管理页/关闭 → 移除。
#[derive(Debug, Default)]
pub struct FloatWidgetRuntime {
    instances: Vec<FloatWidgetInstance>,
    next_id: i32,
}

impl FloatWidgetRuntime {
    pub fn new() -> Self {
        Self {
            instances: Vec::new(),
            next_id: 1,
        }
    }

    /// onCreate 注册: 分配实例 id(Android appWidgetId 单调分配对位)。
    pub fn register(&mut self, request: CreateRequest) -> i32 {
        let widget_id = self.next_id;
        self.next_id += 1;
        self.instances
            .push(FloatWidgetInstance { widget_id, request });
        widget_id
    }

    pub fn instances(&self) -> &[FloatWidgetInstance] {
        &self.instances
    }

    pub fn remove(&mut self, widget_id: i32) -> bool {
        let before = self.instances.len();
        self.instances.retain(|i| i.widget_id != widget_id);
        before != self.instances.len()
    }
}

/// 视口构建: 逐条消费 float_shell 命令(唯一真源), 不另写窗口参数。
pub fn viewport_builder(
    request: &CreateRequest,
    density: f32,
    geometry: WindowGeometry,
) -> ViewportBuilder {
    let mut builder = ViewportBuilder::default()
        .with_decorations(!request.borderless)
        .with_inner_size(egui::vec2(
            request.width_dp * density,
            request.height_dp * density,
        ))
        .with_window_level(if request.settings.always_on_top {
            egui::WindowLevel::AlwaysOnTop
        } else {
            egui::WindowLevel::Normal
        })
        .with_mouse_passthrough(request.settings.click_through);
    if let (Some(x), Some(y)) = (geometry.x, geometry.y) {
        builder = builder.with_position(egui::pos2(x, y));
    }
    builder
}

/// 创建帧的初始命令(与 float_shell 单点逐条同源; 视口首帧回放)。
pub fn initial_commands(
    request: &CreateRequest,
    density: f32,
    geometry: WindowGeometry,
) -> Vec<ViewportCommand> {
    crate::host::float_shell::create_widget_viewport_commands(request, density, geometry)
}

/// receiver 类名 → WidgetFamily(forms.rs 15 变体注册表逐字对位)。
pub fn family_for_receiver(receiver: &str) -> Option<WidgetFamily> {
    Some(match receiver {
        "TodayWidgetReceiver" => WidgetFamily::Today,
        "TodaySmallWidgetReceiver" => WidgetFamily::TodaySmall,
        "TodayWideWidgetReceiver" => WidgetFamily::TodayWide,
        "TwoDayWidgetReceiver" => WidgetFamily::TwoDay,
        "TwoDaySmallWidgetReceiver" => WidgetFamily::TwoDaySmall,
        "TwoDayWideWidgetReceiver" => WidgetFamily::TwoDayWide,
        "WeekListWidgetReceiver" => WidgetFamily::WeekList,
        "WeekListSmallWidgetReceiver" => WidgetFamily::WeekListSmall,
        "WeekListWideWidgetReceiver" => WidgetFamily::WeekListWide,
        "WeekViewWidgetReceiver" => WidgetFamily::WeekView,
        "WeekViewSmallWidgetReceiver" => WidgetFamily::WeekViewSmall,
        "WeekGridWidgetProvider" => WidgetFamily::WeekGrid,
        "WeekGridSmallWidgetProvider" => WidgetFamily::WeekGridSmall,
        "WeekGridVerticalWidgetProvider" => WidgetFamily::WeekGridVertical,
        "WeekGridHorizontalWidgetProvider" => WidgetFamily::WeekGridHorizontal,
        _ => return None,
    })
}

/// 五形态绘制分发(widgets_paint 生产消费单点): 按 family 选绘制入口。
/// 数据由宿主按实例装配后传入, 本层不读存储。偏好也由调用方传入, 宿主传应用真实偏好: custom: 主题键
/// 要从偏好里的 CustomThemeStore 取主题, 取不到才退回默认预设(安卓 WidgetContent.kt:101-136), 本层若
/// 另起内存空偏好, 自定义主题就一律退回默认预设。测试传内存空偏好。
#[allow(clippy::too_many_arguments)]
pub fn paint_widget_form(
    ui: &mut egui::Ui,
    scheme: &WakeUpColorScheme,
    prefs: &dyn sleepy_core::prefs::store::PrefsStore,
    family: WidgetFamily,
    today_data: &WidgetData,
    two_day: &TwoDayData,
    week: &WeekData,
    today: chrono::NaiveDate,
    now_min: Option<i32>,
    w: f32,
    h: f32,
    color_of: impl Fn(&sleepy_core::model::Course) -> u32,
) {
    use crate::render::widgets_paint::*;
    use crate::widgets::forms::WidgetScrollPolicy;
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
    match family {
        WidgetFamily::Today | WidgetFamily::TodaySmall | WidgetFamily::TodayWide => {
            show_today_widget(
                ui,
                scheme,
                prefs,
                today_data,
                family,
                h,
                now_min,
                true,
                false,
                true,
                WidgetScrollPolicy::Fixed,
                true,
                &measure,
                &color_of,
            );
        }
        WidgetFamily::TwoDay | WidgetFamily::TwoDaySmall | WidgetFamily::TwoDayWide => {
            show_two_day_widget(
                ui,
                scheme,
                prefs,
                two_day,
                family,
                h,
                now_min,
                today,
                crate::widgets::fixed_window::FOOTER_H_DP,
                WidgetScrollPolicy::Fixed,
                true,
                &measure,
                &color_of,
            );
        }
        WidgetFamily::WeekList | WidgetFamily::WeekListSmall | WidgetFamily::WeekListWide => {
            show_week_list_widget(
                ui,
                scheme,
                prefs,
                week,
                family,
                h,
                0.0,
                WidgetScrollPolicy::Fixed,
                true,
                &measure,
            );
        }
        WidgetFamily::WeekView | WidgetFamily::WeekViewSmall => {
            show_week_view_widget(
                ui,
                scheme,
                prefs,
                week,
                family,
                today,
                h,
                WidgetScrollPolicy::Fixed,
                true,
            );
        }
        WidgetFamily::WeekGrid
        | WidgetFamily::WeekGridSmall
        | WidgetFamily::WeekGridVertical
        | WidgetFamily::WeekGridHorizontal => {
            // 网格族恒静止; 与金像目标同款紧凑网格单点(宽档 wide 渲染器
            // 的 WideShellEnv 主题参数装配归后续外观批, 记档不发明)。
            let _ = w;
            show_week_grid_compact_widget(
                ui,
                week,
                today,
                w,
                h,
                1.0,
                1.0,
                week_grid_max_node(week),
                false,
                true,
                false,
                "dot",
                &Default::default(),
                0,
                scheme,
                prefs,
                color_of,
            );
        }
    }
}
