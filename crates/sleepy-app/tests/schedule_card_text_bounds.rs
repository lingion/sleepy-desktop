//! 4a: 课程块内文字水平居中, 不越出卡片。
//!
//! 安卓 v1.1.0 CourseTableView.kt:1759-1821 CourseCard: Box(padding sd(2f),
//! :1764 clip(shape), background, :1767 padding sd(4f)) 内 Column(CenterHorizontally);
//! 课名 Text(textAlign = Center, maxLines = 6, Ellipsis)(:1793-1806), 副信息
//! Text(9sp, maxLines = 2, Ellipsis, Center)(:1808-1819)。每一行都在卡片内容区
//! (卡片矩形向内缩 4 x scale)里居中。
//!
//! 不变量: 每一行课名与副信息, 水平中心永远等于卡片内容区的水平中心(误差 0.5 内),
//! 横向范围永远落在内容区以内; 每行实际可见的部分(包围盒与裁剪区的交集)永远在卡片
//! 矩形以内(:1764 clip(shape), 窄卡大缩放下放不下的行只在卡内可见); 不随行宽、卡宽、
//! 缩放、有无副信息变化。
//!
//! 取形: 无头 egui Context 跑一帧(纯 CPU, 不开窗口不建渲染上下文), 一帧只画一张卡,
//! 收集 TextShape, 每行实际包围盒 = galley.rect 平移 pos, 裁剪区 = ClippedShape.clip_rect。

use egui::{Color32, Context, Pos2, RawInput, Rect, Shape, Vec2};
use sleepy_app::render::pages::{paint_course_card_contents, ScheduleCardStyle, SchedulePageEnv};
use sleepy_app::theme::fonts::install_fonts;
use sleepy_app::theme::palette::light_scheme;
use sleepy_core::model::Course;

/// 金像课表里的常规课名(手机单栏断成两行, 平板一行放得下)。
const NAME_REGULAR: &str = "高等数学A";
/// 超长课名: 窄卡上超过 6 行, 末行走省略号。
const NAME_LONG: &str = "马克思主义基本原理概论与中国特色社会主义理论体系专题研究";
const ROOM: &str = "教一101";
const CARD_ARGB_RGB: (u8, u8, u8) = (0xE5, 0x73, 0x73);

/// 卡宽: 手机单栏 40.3、平板双栏 61.7、宽卡 120(分诊第 120 行)。
const CARD_WIDTHS: [f32; 3] = [40.3, 61.7, 120.0];
const SCALES: [f32; 2] = [1.0, 1.5];
const CARD_HEIGHT: f32 = 100.0;

#[derive(Debug, Clone, Copy)]
struct Case {
    card_w: f32,
    scale: f32,
    name: &'static str,
    sub_info: &'static str,
}

fn all_cases() -> Vec<Case> {
    let mut cases = Vec::new();
    for card_w in CARD_WIDTHS {
        for scale in SCALES {
            for name in [NAME_REGULAR, NAME_LONG] {
                for sub_info in ["room", ""] {
                    cases.push(Case {
                        card_w,
                        scale,
                        name,
                        sub_info,
                    });
                }
            }
        }
    }
    cases
}

fn course(name: &str) -> Course {
    Course {
        id: 1,
        day: 1,
        start_node: 1,
        step: 2,
        start_week: 1,
        end_week: 20,
        course_name: name.to_owned(),
        room: ROOM.to_owned(),
        ..Course::default()
    }
}

/// 一行文字的实际落点。
#[derive(Debug, Clone)]
struct PaintedLine {
    text: String,
    bounds: Rect,
    /// 该形状的裁剪区(ClippedShape.clip_rect)。
    clip: Rect,
}

/// 无头跑一帧, 只画一张卡, 返回卡片矩形与每个 TextShape 的实际包围盒和裁剪区。
fn paint_card(case: Case) -> (Rect, Vec<PaintedLine>) {
    let ctx = Context::default();
    install_fonts(&ctx);
    let scheme = light_scheme();
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(600.0, 800.0))),
        ..Default::default()
    };
    let card_rect =
        Rect::from_min_size(Pos2::new(100.0, 100.0), Vec2::new(case.card_w, CARD_HEIGHT));
    let env = SchedulePageEnv {
        scale: case.scale,
        use_alias: false,
        ..SchedulePageEnv::default()
    };
    let style = ScheduleCardStyle {
        sub_info: case.sub_info.to_owned(),
        holiday_style: String::new(),
    };
    let course = course(case.name);
    let (r, g, b) = CARD_ARGB_RGB;
    let mut output = ctx.run_ui(input, |ui| {
        paint_course_card_contents(
            ui.painter(),
            &scheme,
            card_rect,
            &course,
            Color32::from_rgb(r, g, b),
            &env,
            &style,
            false,
            false,
        );
    });
    // 纯内存录制: 字形纹理增量不交给任何 GPU 纹理, 显式清空。
    output.textures_delta.clear();
    let lines = output
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            Shape::Text(t) => Some(PaintedLine {
                text: t.galley.job.text.clone(),
                bounds: t.galley.rect.translate(t.pos.to_vec2()),
                clip: clipped.clip_rect,
            }),
            _ => None,
        })
        .collect();
    (card_rect, lines)
}

fn content_rect(card_rect: Rect, scale: f32) -> Rect {
    card_rect.shrink(4.0 * scale)
}

#[test]
fn card_text_lines_center_on_card_content_center() {
    let mut checked = 0usize;
    let mut failures = Vec::new();
    for case in all_cases() {
        let (card_rect, lines) = paint_card(case);
        assert!(!lines.is_empty(), "{case:?} 应画出文字");
        let center_x = content_rect(card_rect, case.scale).center().x;
        for line in &lines {
            checked += 1;
            let delta = line.bounds.center().x - center_x;
            if delta.abs() >= 0.5 {
                failures.push(format!(
                    "{case:?} 行「{}」中心 {:.2} 偏离内容区中心 {:.2} 共 {:.2}",
                    line.text,
                    line.bounds.center().x,
                    center_x,
                    delta
                ));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{} / {checked} 行未居中:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn card_text_lines_stay_within_card_content_width() {
    let mut checked = 0usize;
    let mut failures = Vec::new();
    for case in all_cases() {
        let (card_rect, lines) = paint_card(case);
        let content = content_rect(card_rect, case.scale);
        for line in &lines {
            checked += 1;
            let left_ok = line.bounds.left() >= content.left() - 0.5;
            let right_ok = line.bounds.right() <= content.right() + 0.5;
            if !(left_ok && right_ok) {
                failures.push(format!(
                    "{case:?} 行「{}」横向 {:.2}..{:.2} 越出内容区 {:.2}..{:.2}",
                    line.text,
                    line.bounds.left(),
                    line.bounds.right(),
                    content.left(),
                    content.right()
                ));
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{} / {checked} 行越出内容区:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// 不变量三(基线 CourseTableView.kt:1764 clip(shape)): 每行实际可见的部分, 即包围盒与
/// 裁剪区的交集, 都在卡片矩形以内(容差 0.5)。窄卡大缩放下的超长课名放不下, 纵向越出
/// 卡片; 不按卡片裁剪时这些行画进上下相邻的格子, 即变红。
#[test]
fn card_text_is_visible_only_inside_card_rect() {
    let mut checked = 0usize;
    let mut overflowing = 0usize;
    let mut failures = Vec::new();
    for case in all_cases() {
        let (card_rect, lines) = paint_card(case);
        for line in &lines {
            checked += 1;
            if !card_rect.contains_rect(line.bounds) {
                overflowing += 1;
            }
            let visible = line.bounds.intersect(line.clip);
            if visible.is_positive() && !card_rect.expand(0.5).contains_rect(visible) {
                failures.push(format!(
                    "{case:?} 行「{}」可见区 {visible:.2?} 越出卡片 {card_rect:.2?}",
                    line.text
                ));
            }
        }
    }
    // 组合里必须真有越出卡片的行, 否则这条不变量锁不住裁剪。
    assert!(
        overflowing > 0,
        "{checked} 行里没有越出卡片的行, 用例覆盖不到裁剪"
    );
    assert!(
        failures.is_empty(),
        "{} / {checked} 行在卡片外可见:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
