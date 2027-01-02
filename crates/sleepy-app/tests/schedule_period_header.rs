//! 节次表头(PeriodHeader)的偏好下传与时间列宽。
//!
//! 安卓 v1.1.0: 六项偏好的键与出厂值在 AppPrefs.kt:153-158(getter :941-991); 对齐方式以外的
//! 五项在课表网格 CourseTableView.kt:329-337 读取, 对齐方式在 PeriodHeaderCellContent.kt:395
//! 读取; 桌面经 schedule_page_env 装进 SchedulePageEnv 交给渲染层。
//! 时间列宽 CourseTableView.kt:343-374 timeW: three_line 走 threeLineWidthDp, 其余走
//! legacyTimeWidthDp(不传 centerTime, 对齐方式不改列宽), 都不小于 46 x scale。墨迹宽按基准字号实测
//! (PeriodHeaderCellContent.kt:31-40: 时间 11 x scale, 标签 12 x scale SemiBold), 取
//! measure().size 的整数 px。
//!
//! 取形: 无头 egui Context 跑一帧 show_schedule_page(DEFAULT_TIME_JSON, 7 天, 单栏窗格), 时间列宽取
//! 返回快照的 time_w 减网格内边距; 期望值在同一帧里用同一套字体按安卓公式另算。

use egui::{Color32, Context, FontFamily, FontId, Painter, Pos2, RawInput, Rect, Vec2};
use sleepy_app::host::prefs_bridge::schedule_page_env;
use sleepy_app::render::pages::{
    show_schedule_page, ScheduleCardStyle, ScheduleGridSnapshot, SchedulePageEnv,
};
use sleepy_app::screens::schedule::grid::grid_padding_dp;
use sleepy_app::screens::schedule::header::{header_label_text, PeriodHeaderMetrics};
use sleepy_app::theme::fonts::{install_fonts, medium_family};
use sleepy_app::theme::palette::light_scheme;
use sleepy_core::model::Course;
use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs, PrefsStore};
use sleepy_core::time_table::{time_slots_for, TimeSlot, DEFAULT_TIME_JSON};

/// 单栏金像窗格。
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

/// 晚间无课, 第 9 节起不显示, 可见行为第 1 到第 8 节。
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

fn header_fields(
    env: &SchedulePageEnv,
) -> (&'static str, &'static str, f32, bool, bool, &'static str) {
    (
        env.header_layout,
        env.header_style,
        env.header_hanging,
        env.header_show_x,
        env.header_hide_time,
        env.header_time_alignment,
    )
}

/// 安卓 timeW(CourseTableView.kt:343-374)按 PeriodHeaderCellContent.kt 的宽度函数另算一遍。
fn expected_time_width_dp(painter: &Painter, slots: &[TimeSlot], env: &SchedulePageEnv) -> f32 {
    // measure().size.width 是整数 px(向上取整)。
    let px = |text: &str, size: f32, family: FontFamily| {
        let width = painter
            .layout_no_wrap(text.to_owned(), FontId::new(size, family), Color32::WHITE)
            .size()
            .x;
        (width * env.density).ceil()
    };
    let time = |text: &str| px(text, 11.0 * env.scale, FontFamily::Proportional);
    let label = |slot: &TimeSlot| {
        let text = header_label_text(
            slot.node_start,
            slot.node_end,
            env.header_style,
            env.header_show_x,
        );
        px(&text, 12.0 * env.scale, medium_family())
    };
    let pads = 2.0 * 3.0 * env.scale;
    let width = if env.header_layout == "three_line" {
        // threeLineWidthDp(:68-102): 全部行, inkWidth(悬挂量) x 16 / 12 取最大。
        let widest = slots
            .iter()
            .map(|slot| {
                let metrics = PeriodHeaderMetrics {
                    start_width: time(&slot.display_start),
                    end_width: time(&slot.display_end),
                    label_width: label(slot),
                    show_x: env.header_show_x && slot.node_start == slot.node_end,
                };
                metrics.ink_width(env.header_hanging) * 16.0 / 12.0
            })
            .fold(0.0, f32::max);
        widest / env.density + pads
    } else if env.header_hide_time {
        // legacyTimeWidthDp 隐藏时间(:163-176): 全部行的最长标签, 下限 36 x scale。
        let widest = slots.iter().map(label).fold(0.0, f32::max);
        (widest / env.density + pads).max(36.0 * env.scale)
    } else {
        // legacyLineWidthDp(:110-136): 非占位行, dash 轴左右两侧最大延伸之和。
        let (mut left, mut right) = (0.0f32, 0.0f32);
        for slot in slots.iter().filter(|slot| !slot.is_placeholder()) {
            let (l, dash) = (label(slot), time("-"));
            left = left.max((l / 2.0).max(time(&slot.display_start) + dash / 2.0));
            right = right.max((l / 2.0).max(dash / 2.0 + time(&slot.display_end)));
        }
        (left + right) / env.density + pads
    };
    width.max(46.0 * env.scale)
}

/// 无头跑一帧, 返回 (快照, 实际时间列宽, 期望时间列宽)。期望值在同一帧里按可见行另算。
fn paint_and_expect(env: &SchedulePageEnv) -> (ScheduleGridSnapshot, f32, f32) {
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
        ..Default::default()
    };
    let courses = courses();
    let mut snapshot = None;
    let mut expected = 0.0;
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
            if let Some(snap) = &snapshot {
                let slots: Vec<TimeSlot> = time_slots_for(DEFAULT_TIME_JSON)
                    .into_iter()
                    .filter(|slot| snap.visible_nodes.contains(&slot.node_start))
                    .collect();
                expected = expected_time_width_dp(ui.painter(), &slots, env);
            }
        });
    });
    // 纯内存录制: 字形纹理增量不交给任何 GPU 纹理, 显式清空。
    output.textures_delta.clear();
    let snap = snapshot.expect("课表应画出网格");
    let actual = snap.time_w - grid_padding_dp(env.scale, env.density);
    (snap, actual, expected)
}

/// 不变量一(AppPrefs.kt:153-158; 读取点 CourseTableView.kt:329-337 与
/// PeriodHeaderCellContent.kt:395): schedule_page_env 把六项偏好交给 SchedulePageEnv。内存偏好里
/// 六项都设成非出厂值, 产出的六个字段都要对上; 少接任何一项即变红。
#[test]
fn schedule_page_env_carries_period_header_prefs() {
    let mut prefs = AppPrefs::new(JsonFilePrefs::in_memory());
    prefs.set_period_header_layout("three_line");
    prefs.set_period_header_style("roman");
    prefs.set_period_header_hanging(0.5);
    prefs.set_period_header_show_x(true);
    prefs.set_period_header_hide_time(true);
    prefs.set_period_header_time_alignment("center");
    let env = schedule_page_env(&prefs, 1.0, 1.0);
    assert_eq!(
        header_fields(&env),
        ("three_line", "roman", 0.5, true, true, "center"),
        "六项偏好应下传: (layout, style, hanging, showX, hideTime, timeAlignment)"
    );
}

/// 不变量二: 出厂偏好装出的环境与 SchedulePageEnv::default() 的六项都是安卓出厂值
/// (AppPrefs.kt:153-158)。
#[test]
fn period_header_prefs_default_to_factory_values() {
    let factory = ("legacy", "arabic", 0.0, false, false, "dash");
    for (label, env) in [
        ("出厂偏好", factory_env()),
        ("default()", SchedulePageEnv::default()),
    ] {
        assert_eq!(header_fields(&env), factory, "{label}");
    }
}

/// 不变量三(AppPrefs.kt:954-955 getPeriodHeaderStyle 不归一, PeriodHeaderFormatter 对未知样式写
/// 数字、区间不加「节」): 存了五种以外的样式时下传空串, 格式化结果与安卓相同。
#[test]
fn unknown_period_header_style_maps_to_empty() {
    let mut store = JsonFilePrefs::in_memory();
    store.put_string("period_header_style", "gothic");
    let env = schedule_page_env(&AppPrefs::new(store), 1.0, 1.0);
    assert_eq!(env.header_style, "", "未知样式应记为空串");
    assert_eq!(header_label_text(1, 2, env.header_style, false), "1-2");
}

/// 不变量四(CourseTableView.kt:343-374 timeW): 时间列宽按表头偏好取安卓的宽度函数, 都不小于
/// 46 x scale; 对齐方式(dash 或 center)不改列宽。出厂老式两行的列宽由「08:00-08:45」这样的完整
/// 时间串撑开, 大于 46。列宽固定 46 x scale 即变红。
#[test]
fn time_column_width_follows_period_header_prefs() {
    let factory = factory_env();
    let cases = [
        ("出厂", factory),
        (
            "出厂 1.25 倍",
            SchedulePageEnv {
                scale: 1.25,
                ..factory
            },
        ),
        (
            "单节写第X节",
            SchedulePageEnv {
                header_show_x: true,
                ..factory
            },
        ),
        (
            "隐藏时间",
            SchedulePageEnv {
                header_hide_time: true,
                ..factory
            },
        ),
        (
            "时间居中",
            SchedulePageEnv {
                header_time_alignment: "center",
                ..factory
            },
        ),
        (
            "三行式",
            SchedulePageEnv {
                header_layout: "three_line",
                ..factory
            },
        ),
        (
            "三行式悬挂 1",
            SchedulePageEnv {
                header_layout: "three_line",
                header_hanging: 1.0,
                ..factory
            },
        ),
    ];
    let mut failures = Vec::new();
    for (label, env) in cases {
        let (snap, actual, expected) = paint_and_expect(&env);
        // 前提: 可见行为第 1 到第 8 节; 出厂列宽确实被时间串撑过 46。
        assert_eq!(
            snap.visible_nodes,
            (1..=8).collect::<Vec<i32>>(),
            "{label}: 可见行"
        );
        if label == "出厂" {
            assert!(expected > 47.0, "出厂期望列宽 {expected:.2} 应大于 46");
        }
        if (actual - expected).abs() > 0.01 {
            failures.push(format!("{label}: 时间列宽 {actual:.2}, 应为 {expected:.2}"));
        }
    }
    assert!(
        failures.is_empty(),
        "时间列宽不对:\n{}",
        failures.join("\n")
    );
}

/// 节次卡绘制(SingleTimeHeadCell CourseTableView.kt:1643-1697; PeriodHeaderCellContent.kt):
/// 无头跑一帧, 收集 (文本, 字号, 色) 与填充矩形。返回 (快照, 文本, 填充)。
type PaintedHeader = (
    ScheduleGridSnapshot,
    Vec<(String, f32, Color32)>,
    Vec<(Rect, u8, Color32)>,
);

fn paint_rect_and_text(env: &SchedulePageEnv) -> PaintedHeader {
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
        ..Default::default()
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
    output.textures_delta.clear();
    let mut texts = Vec::new();
    let mut fills = Vec::new();
    for clipped in &output.shapes {
        match &clipped.shape {
            egui::Shape::Text(t) => texts.push((
                t.galley.job.text.clone(),
                t.galley.job.sections[0].format.font_id.size,
                t.galley.job.sections[0].format.color,
            )),
            egui::Shape::Rect(r) if r.fill.a() > 0 => {
                fills.push((r.rect, r.corner_radius.nw, r.fill))
            }
            _ => {}
        }
    }
    (snapshot.expect("课表应画出网格"), texts, fills)
}

#[test]
fn period_cells_paint_surface_container_low_card_with_label_and_time() {
    let env = factory_env();
    let (snap, texts, fills) = paint_rect_and_text(&env);
    let scheme = light_scheme();
    // 卡底 surfaceContainerLow(CourseTableView.kt:1663), 圆角 8×scale×min(cornerRatio,1)(:1649),
    // 卡宽 = 时间列宽 time_w。
    let time_w = snap.time_w - grid_padding_dp(env.scale, env.density);
    let card = fills
        .iter()
        .find(|(r, corner, fill)| {
            *corner == 8
                && *fill == scheme.surface_container_low
                && (r.width() - time_w).abs() < 0.01
        })
        .expect("节次卡矩形");
    assert!(card.0.height() > 0.0);
    // legacy 两行: 节次号 + 合并时间串; 不再单独画 start 文本。
    assert!(
        texts.iter().any(|(t, ..)| t == "08:00-08:45"),
        "时间串合并文案: {texts:?}"
    );
    assert!(
        texts.iter().any(|(t, ..)| t == "1"),
        "节次号文本: {texts:?}"
    );
    // 标签 onSurface, 时间 onSurfaceVariant(PeriodHeaderCellContent.kt:431/439)。
    let label = texts.iter().find(|(t, ..)| t == "1").expect("节次号");
    assert_eq!(label.2, scheme.on_surface, "节次号 onSurface");
    let time = texts
        .iter()
        .find(|(t, ..)| t == "08:00-08:45")
        .expect("合并时间串");
    assert_eq!(time.2, scheme.on_surface_variant, "时间串 onSurfaceVariant");
}

#[test]
fn three_line_layout_paints_start_label_end_three_texts() {
    let env = SchedulePageEnv {
        header_layout: "three_line",
        ..factory_env()
    };
    let (_snap, texts, fills) = paint_rect_and_text(&env);
    // 三行式(:255-386): 不再画合并时间串, 分别画 displayStart / 标签 / displayEnd 三行。
    assert!(
        !texts.iter().any(|(t, ..)| t == "08:00-08:45"),
        "三行式不画合并时间串"
    );
    assert!(
        texts.iter().any(|(t, ..)| t == "08:00"),
        "三行式画开始时间: {texts:?}"
    );
    assert!(
        texts.iter().any(|(t, ..)| t == "08:45"),
        "三行式画结束时间: {texts:?}"
    );
    // 三行字号上限 16(MAX_LABEL_SP), 下限 11; 标签字号应 ≥ 11。
    let label = texts.iter().find(|(t, ..)| t == "1").expect("三行节次号");
    assert!(
        label.1 >= 11.0 && label.1 <= 16.0,
        "三行标签字号 {}",
        label.1
    );
    assert!(!fills.is_empty());
}

#[test]
fn hide_time_paints_only_label_with_shrunk_font_floor() {
    let env = SchedulePageEnv {
        header_hide_time: true,
        ..factory_env()
    };
    let (_snap, texts, _fills) = paint_rect_and_text(&env);
    assert!(
        !texts.iter().any(|(t, ..)| t.contains(':')),
        "hideTime 不画时间: {texts:?}"
    );
    let label = texts.iter().find(|(t, ..)| t == "1").expect("节次号");
    assert!(
        (label.1 - 12.0).abs() < 0.01,
        "卡高足够时不缩字, 字号 12, 实际 {}",
        label.1
    );
}
