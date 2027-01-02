//! 长课间留白打开时的课表网格几何。
//!
//! 安卓 v1.1.0 CourseTableView.kt: 留白开关(AppPrefs.kt:123 出厂关)打开时, :380 mealGapExtra =
//! 24 x fontScale, 锚行与下一行之间多出一段空白; :1061-1065 带区间为
//! [yOfRows(r + 1) - gapAfterRow(r), yOfRows(r + 1)], 锚行是最后一行时不放带。带本身不画:
//! :1057 起只在 showSeparators 打开时给竖线断段、画带上缘横线, 文件里没有对带区的填充, 带里
//! 露出的是网格底色。
//!
//! 网格底色: :406 外层 Box 与 :1019 内层 Column 都是 background(surfaceContainerHigh), 没有课程卡
//! 与日头的地方(包括带区)露出的都是这个颜色。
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

/// 默认作息的 12 节, 只把第 12 节挪到数组最前。显示行按节次号排序(time_slots_for), 仍是第 1 到
/// 第 8 节可见; 长课间检测按数组序(detect_meal_breaks): 午休锚是数组下标 4 的第 4 节, 晚饭锚是
/// 下标 8 的第 8 节, 与显示行号(3 与 7)差一。
const REORDERED_TIME_JSON: &str = r#"[
    {"node":12,"start":"21:45","end":"22:30"},
    {"node":1,"start":"08:00","end":"08:45"},
    {"node":2,"start":"08:55","end":"09:40"},
    {"node":3,"start":"10:00","end":"10:45"},
    {"node":4,"start":"10:55","end":"11:40"},
    {"node":5,"start":"14:00","end":"14:45"},
    {"node":6,"start":"14:55","end":"15:40"},
    {"node":7,"start":"16:00","end":"16:45"},
    {"node":8,"start":"16:55","end":"17:40"},
    {"node":9,"start":"19:00","end":"19:45"},
    {"node":10,"start":"19:55","end":"20:40"},
    {"node":11,"start":"20:50","end":"21:35"}
]"#;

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
    /// 同 fills, 带上填色, 按绘制先后排列(后画的盖住先画的)。
    fill_colors: Vec<(Rect, egui::Color32)>,
    /// 所有文字形状: 文本与实际包围盒(galley.rect 平移 pos)。
    texts: Vec<(String, Rect)>,
}

/// 无头跑一帧, 在单栏窗格里按默认作息画周一到周日的课表网格。
fn paint_schedule(env: &SchedulePageEnv) -> Frame {
    paint_schedule_with(env, DEFAULT_TIME_JSON)
}

/// 同 paint_schedule, 作息取 time_json。
fn paint_schedule_with(env: &SchedulePageEnv, time_json: &str) -> Frame {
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
                Some(time_json),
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
    let fill_colors = output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            Shape::Rect(r) if r.fill.a() > 0 => Some((r.rect, r.fill)),
            _ => None,
        })
        .collect();
    let texts = output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            Shape::Text(t) => Some((
                t.galley.job.text.clone(),
                t.galley.rect.translate(t.pos.to_vec2()),
            )),
            _ => None,
        })
        .collect();
    Frame {
        snapshot: snapshot.expect("课表应画出网格"),
        fills,
        fill_colors,
        texts,
    }
}

/// 第 i 个可见行的纵向区间(绝对坐标): [行顶, 行顶 + 行高 - gapH], 行权重都是 1
/// (安卓 :1095-1099 时间栏 Row 高 rowHeightAt(i) - gapH, offset(y = yOfRows(i)))。
fn row_span(snap: &ScheduleGridSnapshot, i: usize) -> (f32, f32) {
    let top = snap.origin.y
        + snap.body_y0
        + snap
            .geometry
            .y_of_rows(i as f32, snap.row_h, snap.meal_gap_extra);
    (top, top + snap.row_h - snap.gap_h)
}

/// 带区间(绝对坐标, 安卓 :1061-1065): 锚行 r 不是最后一个可见行时为
/// [yOfRows(r + 1) - gapAfterRow(r), yOfRows(r + 1)]。锚行由跨带计数在 r 与 r + 1 之间加一认出。
fn band_spans(snap: &ScheduleGridSnapshot) -> Vec<(f32, f32)> {
    let g = &snap.geometry;
    let rows = snap.visible_nodes.len();
    (0..rows.saturating_sub(1))
        .filter(|&r| g.crossed_breaks((r + 1) as f32) > g.crossed_breaks(r as f32))
        .map(|r| {
            let bottom = snap.origin.y
                + snap.body_y0
                + g.y_of_rows((r + 1) as f32, snap.row_h, snap.meal_gap_extra);
            (
                bottom - g.gap_after_row(r, snap.gap_h, snap.meal_gap_extra),
                bottom,
            )
        })
        .collect()
}

/// 时间标签的文本形如 08:00, 或接上节次号后的起止范围 08:00-08:45
/// (pages.rs::show_schedule_page_dated time_text = "{display_start}-{display_end}"):
/// 只认开头 5 个字符的 HH:MM 形状, 不要求整串长度。
fn is_clock(text: &str) -> bool {
    let b = text.as_bytes();
    b.len() >= 5
        && b[2] == b':'
        && b[..2].iter().all(u8::is_ascii_digit)
        && b[3..5].iter().all(u8::is_ascii_digit)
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
            // 时间列节次卡(CourseTableView.kt:1663 surfaceContainerLow)宽于单列但住在时间列内,
            // 不是跨列通栏, 先排除; 只看伸进日列区的填充。
            .filter(|r| {
                r.top() > snap.origin.y + 0.5
                    && r.width() > snap.col_w + 0.5
                    && r.right() > snap.origin.x + snap.time_w + 0.5
            })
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

/// 不变量二(:1094-1099 时间栏每行 offset(y = yOfRows(i)), 与课程卡同一套行坐标): 每个时间标签
/// 相对自己那一行行顶的偏移都相同(容差 0.5), 不随行号累积; 标签整个落在自己那一行
/// [行顶, 行顶 + 行高 - gapH] 之内, 不与任何带区间相交。标签游标每行比卡片网格多走 gapH 即变红。
#[test]
fn time_labels_share_card_grid_rows() {
    let mut failures = Vec::new();
    for (label, env) in [("出厂", factory_env()), ("留白打开", spacing_on_env())] {
        let frame = paint_schedule(&env);
        let snap = &frame.snapshot;
        let rows = snap.visible_nodes.len();
        let mut clocks: Vec<&(String, Rect)> =
            frame.texts.iter().filter(|(t, _)| is_clock(t)).collect();
        clocks.sort_by(|a, b| a.1.top().total_cmp(&b.1.top()));
        // 前提: 每个可见行一个时间标签; 留白打开时末行之前只有午休一条带。
        assert_eq!(clocks.len(), rows, "{label}: 时间标签 {clocks:?}");
        let bands = band_spans(snap);
        if env.long_break_spacing {
            assert_eq!(bands.len(), 1, "{label}: 带区间 {bands:?}");
        }
        let first_offset = clocks[0].1.top() - row_span(snap, 0).0;
        for (i, (text, bounds)) in clocks.iter().map(|c| (&c.0, c.1)).enumerate() {
            let (top, bottom) = row_span(snap, i);
            let offset = bounds.top() - top;
            if (offset - first_offset).abs() > 0.5 {
                failures.push(format!(
                    "{label}: 第 {i} 行「{text}」离行顶 {offset:.1}, 首行 {first_offset:.1}"
                ));
            }
            if bounds.top() < top - 0.5 || bounds.bottom() > bottom + 0.5 {
                failures.push(format!(
                    "{label}: 第 {i} 行「{text}」{bounds:.1?} 越出本行 [{top:.1}, {bottom:.1}]"
                ));
            }
            for (b0, b1) in &bands {
                if bounds.top() < *b1 && bounds.bottom() > *b0 {
                    failures.push(format!(
                        "{label}: 第 {i} 行「{text}」{bounds:.1?} 与带 [{b0:.1}, {b1:.1}] 相交"
                    ));
                }
            }
        }
    }
    assert!(
        failures.is_empty(),
        "时间标签应与卡片网格同一套行坐标:\n{}",
        failures.join("\n")
    );
}

/// 不变量三(:1217-1219 卡高走 contentSpanDpOf, 即 :504-505 naturalSpan 之差, 空隙落在卡后):
/// 每张课程卡的高度都等于 行高 x 节数 - gapH - 2 x 外边距(2 x scale), 不随跨过的带数变化; 卡顶
/// 等于起始行行顶加外边距; 卡片不与任何带区间相交。卡底取含带的边界坐标即变红。
#[test]
fn course_cards_span_natural_rows_without_bands() {
    let mut failures = Vec::new();
    for (label, env) in [("出厂", factory_env()), ("留白打开", spacing_on_env())] {
        let frame = paint_schedule(&env);
        let snap = &frame.snapshot;
        let outer = 2.0 * env.scale;
        let bands = band_spans(snap);
        // 前提: 每门课一张卡(四门课互不冲突)。
        assert_eq!(snap.cards.len(), courses().len(), "{label}: 课程卡数不对");
        for (course, local) in &snap.cards {
            let card = local.translate(snap.origin.to_vec2());
            let id = course.id;
            let (row_top, _) = row_span(snap, (course.start_node - 1) as usize);
            let expected_h = snap.row_h * course.step as f32 - snap.gap_h - 2.0 * outer;
            if (card.height() - expected_h).abs() > 0.5 {
                failures.push(format!(
                    "{label}: 课{id} 卡高 {:.1}, 应为 {expected_h:.1}",
                    card.height()
                ));
            }
            if (card.top() - (row_top + outer)).abs() > 0.5 {
                failures.push(format!(
                    "{label}: 课{id} 卡顶 {:.1}, 应为 {:.1}",
                    card.top(),
                    row_top + outer
                ));
            }
            for (b0, b1) in &bands {
                if card.top() < *b1 && card.bottom() > *b0 {
                    failures.push(format!(
                        "{label}: 课{id} 卡片 {card:.1?} 与带 [{b0:.1}, {b1:.1}] 相交"
                    ));
                }
            }
        }
    }
    assert!(
        failures.is_empty(),
        "课程卡应按自然跨度定高:\n{}",
        failures.join("\n")
    );
}

/// 不变量四(:415-417 拟合行高只扣行间的带): 拟合行高不触钳时, 最后一个可见行的行底在出厂与
/// 留白打开两种环境下相同(容差 0.5): 行间的带由各行分摊, 最后一个可见行之后的锚不放带、不占
/// 高度。末行之后的锚也计入带总厚即变红(留白打开时网格底部空出一个带厚)。
#[test]
fn fitted_grid_bottom_ignores_anchor_after_last_row() {
    let factory = paint_schedule(&factory_env());
    let spacing_on = paint_schedule(&spacing_on_env());
    let rows = spacing_on.snapshot.visible_nodes.len();
    // 前提: 两帧拟合行高都不触 36 到 56 的钳; 最后一个可见行(第 8 节)之后确有晚饭锚。
    for (label, snap) in [
        ("出厂", &factory.snapshot),
        ("留白打开", &spacing_on.snapshot),
    ] {
        assert!(
            snap.row_h > 36.5 && snap.row_h < 55.5,
            "{label}: 拟合行高 {} 触钳",
            snap.row_h
        );
    }
    let g = &spacing_on.snapshot.geometry;
    assert!(
        g.crossed_breaks(rows as f32) > g.crossed_breaks((rows - 1) as f32),
        "最后一个可见行之后应有晚饭锚"
    );
    let factory_bottom = row_span(&factory.snapshot, rows - 1).1;
    let spacing_on_bottom = row_span(&spacing_on.snapshot, rows - 1).1;
    assert!(
        (spacing_on_bottom - factory_bottom).abs() < 0.5,
        "末行行底应相同: 出厂 {factory_bottom:.1}, 留白打开 {spacing_on_bottom:.1}"
    );
}

/// 不变量五(:382-393 锚行按显示行映射, renderSlots.indexOfLast { it.nodeEnd == leftNode }): 节次
/// 数组乱序时, 长课间空隙仍落在午休前后的第 4 节与第 5 节之间: 留白打开时相邻两个时间标签的纵向
/// 步长只在 10:55 到 14:00 之间多出一个带厚, 其余都等于行高。锚行直接取检测给出的数组下标即变红
/// (空隙落到第 5、6 节之间)。
#[test]
fn meal_band_follows_node_not_array_index() {
    let frame = paint_schedule_with(&spacing_on_env(), REORDERED_TIME_JSON);
    let snap = &frame.snapshot;
    // 前提: 可见行仍是第 1 到第 8 节, 带厚大于 0, 每行一个时间标签。
    assert_eq!(snap.visible_nodes, (1..=8).collect::<Vec<i32>>());
    assert!(snap.meal_gap_extra > 0.0, "留白打开时带厚应大于 0");
    let mut clocks: Vec<&(String, Rect)> =
        frame.texts.iter().filter(|(t, _)| is_clock(t)).collect();
    clocks.sort_by(|a, b| a.1.top().total_cmp(&b.1.top()));
    assert_eq!(clocks.len(), 8, "时间标签 {clocks:?}");
    let mut failures = Vec::new();
    for pair in clocks.windows(2) {
        let (from, to) = (&pair[0].0, &pair[1].0);
        let step = pair[1].1.top() - pair[0].1.top();
        let expected = if from.starts_with("10:55") {
            snap.row_h + snap.meal_gap_extra
        } else {
            snap.row_h
        };
        if (step - expected).abs() > 0.5 {
            failures.push(format!("{from} 到 {to} 步长 {step:.1}, 应为 {expected:.1}"));
        }
    }
    assert!(
        failures.is_empty(),
        "长课间空隙应落在第 4、5 节之间:\n{}",
        failures.join("\n")
    );
}

/// 不变量六(:406 外层 Box background(surfaceContainerHigh, gridBgShape), :1019 内层 Column
/// background(surfaceContainerHigh)): 网格里没有课程卡与日头的地方露出 surface_container_high。
/// 取周日那一列(无课)第 1 行的中点; 留白打开时再取第一个带区在周一列中线上的中点。按绘制先后,
/// 最后一块盖住该点的填充矩形就是露出的颜色。底色画成 surface 即变红。
#[test]
fn grid_background_is_surface_container_high() {
    let scheme = light_scheme();
    let mut failures = Vec::new();
    for (label, env) in [("出厂", factory_env()), ("留白打开", spacing_on_env())] {
        let frame = paint_schedule(&env);
        let snap = &frame.snapshot;
        let column_center = |index: usize| {
            snap.origin.x
                + snap.time_w
                + snap.gap_w
                + (snap.col_w + snap.gap_w) * index as f32
                + snap.col_w / 2.0
        };
        let (row_top, row_bottom) = row_span(snap, 0);
        let mut probes = vec![(
            "周日第 1 行",
            Pos2::new(column_center(6), (row_top + row_bottom) / 2.0),
        )];
        if env.long_break_spacing {
            let bands = band_spans(snap);
            // 前提: 留白打开时至少有一个带区, 带厚大于 0。
            assert!(
                !bands.is_empty() && snap.meal_gap_extra > 0.0,
                "{label}: 带区 {bands:?}"
            );
            let (band_top, band_bottom) = bands[0];
            probes.push((
                "第一个带区",
                Pos2::new(column_center(0), (band_top + band_bottom) / 2.0),
            ));
        }
        for (place, point) in probes {
            let shown = frame
                .fill_colors
                .iter()
                .rev()
                .find(|(r, _)| r.contains(point))
                .map(|(_, c)| *c);
            if shown != Some(scheme.surface_container_high) {
                failures.push(format!(
                    "{label} {place} {point:?}: 露出 {shown:?}, 应为 surface_container_high {:?}",
                    scheme.surface_container_high
                ));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "网格底色不对:\n{}",
        failures.join("\n")
    );
}
