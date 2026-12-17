//! 长课间留白打开时的课表网格几何。
//!
//! 安卓 v1.1.0 CourseTableView.kt: 留白开关(AppPrefs.kt:123 出厂关)打开时, :380 mealGapExtra =
//! 24 x fontScale, 锚行与下一行之间多出一段空白; :1061-1065 带区间为
//! [yOfRows(r + 1) - gapAfterRow(r), yOfRows(r + 1)], 锚行是最后一行时不放带。带本身不画:
//! :1057 起只在 showSeparators 打开时给竖线断段、画带上缘横线, 文件里没有对带区的填充, 带里
//! 露出的是网格底色。
//!
//! 取形: 无头 egui Context 跑一帧 show_schedule_page(DEFAULT_TIME_JSON, 7 天, 单栏窗格), 从
//! ClippedShape 收集填充矩形, 行坐标取返回的 ScheduleGridSnapshot。

use egui::{Context, Pos2, RawInput, Rect, Shape, Vec2};
use sleepy_app::host::prefs_bridge::schedule_page_env;
use sleepy_app::render::pages::{
    show_schedule_page, ScheduleCardStyle, ScheduleGridSnapshot, SchedulePageEnv,
};
use sleepy_app::theme::fonts::install_fonts;
use sleepy_app::theme::palette::light_scheme;
use sleepy_core::model::Course;
use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs};
use sleepy_core::time_table::DEFAULT_TIME_JSON;

/// 单栏金像窗格宽 412。高取 480: 拟合行高钳在 36 到 56 之间(fit_row_height_dp), 这个高度下
/// 出厂与留白打开都不触钳, 网格正好填满可用高度。
const PANE: Vec2 = Vec2::new(412.0, 480.0);

fn course(id: i64, day: i32, start_node: i32, step: i32) -> Course {
    Course {
        id,
        day,
        start_node,
        step,
        start_week: 1,
        end_week: 20,
        course_name: format!("课{id}"),
        room: "教一101".to_owned(),
        ..Course::default()
    }
}

/// 都不跨长课间的四门课: 默认作息下检测到午休(第 4 节后)与晚饭(第 8 节后)两处长课间;
/// 晚间无课, 第 9 节起不显示, 第 8 节是最后一个可见行。
fn courses() -> Vec<Course> {
    vec![
        course(1, 1, 1, 2),
        course(2, 1, 3, 2),
        course(3, 2, 5, 2),
        course(4, 3, 7, 2),
    ]
}

fn factory_env() -> SchedulePageEnv {
    schedule_page_env(&AppPrefs::new(JsonFilePrefs::in_memory()), 1.0, 1.0)
}

/// 出厂环境只把长课间留白打开(用户手动打开的状态)。
fn spacing_on_env() -> SchedulePageEnv {
    SchedulePageEnv {
        long_break_spacing: true,
        ..factory_env()
    }
}

struct Frame {
    snapshot: ScheduleGridSnapshot,
    /// 所有填色不透明度大于 0 的矩形。
    fills: Vec<Rect>,
}

/// 无头跑一帧, 在单栏窗格里画周一到周日的课表网格。
fn paint_schedule(env: &SchedulePageEnv) -> Frame {
    let ctx = Context::default();
    install_fonts(&ctx);
    let scheme = light_scheme();
    let pane = Rect::from_min_size(Pos2::ZERO, PANE);
    let input = RawInput {
        screen_rect: Some(pane),
        ..Default::default()
    };
    let style = ScheduleCardStyle {
        sub_info: "room".to_owned(),
        holiday_style: "grey".to_owned(),
    };
    let courses = courses();
    let mut snapshot = None;
    let mut output = ctx.run_ui(input, |ui| {
        ui.scope_builder(egui::UiBuilder::new().max_rect(pane), |ui| {
            ui.set_clip_rect(pane);
            snapshot = show_schedule_page(
                ui,
                &scheme,
                &courses,
                Some(DEFAULT_TIME_JSON),
                &[1, 2, 3, 4, 5, 6, 7],
                env,
                &style,
                &[],
                false,
                |_| 0xFFE5_7373,
            );
        });
    });
    // 纯内存录制: 字形纹理增量不交给任何 GPU 纹理, 显式清空。
    output.textures_delta.clear();
    let fills = output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            Shape::Rect(r) if r.fill.a() > 0 => Some(r.rect),
            _ => None,
        })
        .collect();
    Frame {
        snapshot: snapshot.expect("课表应画出网格"),
        fills,
    }
}

/// 不变量一(:1057 只在 showSeparators 打开时画线, 带区不填充): 出厂环境与留白打开时, 除整页
/// 底色(顶边就是窗格顶)外都没有横跨一列以上的填充矩形, 带区只露出底色。日头与课程卡都不
/// 超过一列宽。把带画成通栏填色块即变红。
#[test]
fn meal_bands_are_not_filled() {
    let mut failures = Vec::new();
    for (label, env) in [("出厂", factory_env()), ("留白打开", spacing_on_env())] {
        let frame = paint_schedule(&env);
        let snap = &frame.snapshot;
        let rows = snap.visible_nodes.len();
        // 前提: 两处长课间都检测到(锚行在第 4、第 8 节后), 第 8 节是最后一个可见行。
        assert_eq!(
            rows, 8,
            "{label}: 可见行应为第 1 到第 8 节: {:?}",
            snap.visible_nodes
        );
        if env.long_break_spacing {
            assert!(snap.meal_gap_extra > 0.0, "{label}: 留白打开时带厚应大于 0");
            assert_eq!(
                snap.geometry.crossed_breaks(rows as f32),
                2,
                "{label}: 应检测到午休与晚饭两处长课间"
            );
        }
        let banded: Vec<Rect> = frame
            .fills
            .iter()
            .copied()
            .filter(|r| r.top() > snap.origin.y + 0.5 && r.width() > snap.col_w + 0.5)
            .collect();
        if !banded.is_empty() {
            failures.push(format!("{label}: {} 块通栏填充 {banded:.1?}", banded.len()));
        }
    }
    assert!(
        failures.is_empty(),
        "带区不应填色:\n{}",
        failures.join("\n")
    );
}
