//! 课程块内文字水平居中, 高度放不下时按整行截断, 不越出卡片。
//!
//! 安卓 v1.1.0 CourseTableView.kt:1759-1821 CourseCard: Box(padding sd(2f),
//! :1764 clip(shape), background, :1767 padding sd(4f)) 内, 无副信息时课名
//! Text(textAlign = Center, maxLines = 6, Ellipsis)(:1771-1784)居中放置; 有副信息时
//! Column(CenterHorizontally) 里课名 Text(同上, :1794-1806)在 weight(1f) 区, 副信息
//! Text(9sp, maxLines = 2, Ellipsis, Center)(:1808-1819)在其下。每一行都在卡片内容区
//! (卡片矩形向内缩 4 x scale)里居中。
//!
//! 不变量: 每一行课名与副信息, 水平中心永远等于卡片内容区的水平中心(误差 0.5 内),
//! 横向范围永远落在内容区以内; 高度放不下时按整行截断, 每块文字至少 1 行, 显示不全的
//! 末行以省略号结尾(:1781-1782、:1804-1805、:1816-1817 maxLines 加 Ellipsis); 每行
//! 实际可见的部分(包围盒与裁剪区的交集)永远在卡片矩形以内(:1764 clip(shape), 截断后
//! 仍放不下的那 1 行只在卡内可见), 裁剪区永远含于调用方原裁剪区与卡片矩形的交集(卡片
//! 裁剪只在调用方裁剪之内再收窄); 不随行宽、卡宽、缩放、有无副信息变化。
//!
//! 取形: 无头 egui Context 跑一帧(纯 CPU, 不开窗口不建渲染上下文), 一帧只画一张卡,
//! 收集 TextShape, 每行实际包围盒 = galley.rect 平移 pos, 裁剪区 = ClippedShape.clip_rect。
//! 调用方裁剪默认是整屏; card_text_clip_stays_inside_caller_clip_and_card_rect 先把它收窄
//! 到只露出半张卡的视口。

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
/// 无头一帧的屏幕尺寸, 调用方默认裁剪即整屏。
const SCREEN: Vec2 = Vec2::new(600.0, 800.0);

/// 卡宽: 金像两种布局里整列课程卡的宽度(7 天, 缩放与密度 1.0)。show_schedule_page 的列宽 =
/// (窗格宽 - 2 x 网格内边距 8 - 时间列 46 - 8 x 列隙 5) / 7, 卡宽 = 列宽 - 2 x 外边距 2:
/// 单栏窗格 412 宽得 40.29, 双栏左半 562 宽(1280 减导轨 80 后经 split_geometry 分半)得
/// 61.71, 与该函数实际画出的卡宽一致; 120 是比两者都宽、常规课名一行放得下的宽卡。
const CARD_WIDTHS: [f32; 3] = [40.3, 61.7, 120.0];
const SCALES: [f32; 2] = [1.0, 1.5];
const CARD_HEIGHT: f32 = 100.0;
/// 矮卡(卡高, 缩放): 内容区放不下排满的文字, 只能整行截断。(25, 1.0) 与 (36, 1.5) 的
/// 内容区只容一行副信息; (16, 1.5) 内容区高 4, 一行都放不下, 至少留的那 1 行越出卡片。
const SQUEEZED: [(f32, f32); 3] = [(25.0, 1.0), (36.0, 1.5), (16.0, 1.5)];

#[derive(Debug, Clone, Copy)]
struct Case {
    card_w: f32,
    card_h: f32,
    scale: f32,
    name: &'static str,
    sub_info: &'static str,
}

fn cases_for(card_h: f32, scales: &[f32]) -> Vec<Case> {
    let mut cases = Vec::new();
    for card_w in CARD_WIDTHS {
        for &scale in scales {
            for name in [NAME_REGULAR, NAME_LONG] {
                for sub_info in ["room", ""] {
                    cases.push(Case {
                        card_w,
                        card_h,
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

fn all_cases() -> Vec<Case> {
    cases_for(CARD_HEIGHT, &SCALES)
}

/// 矮卡组合, 见 SQUEEZED。
fn squeezed_cases() -> Vec<Case> {
    SQUEEZED
        .iter()
        .flat_map(|&(card_h, scale)| cases_for(card_h, &[scale]))
        .collect()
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
    /// 字号: 课名 10 x scale, 副信息 9 x scale。
    size: f32,
    bounds: Rect,
    /// 该形状的裁剪区(ClippedShape.clip_rect)。
    clip: Rect,
}

/// 卡片矩形, 左上角固定在 (100, 100)。
fn card_rect_for(case: Case) -> Rect {
    Rect::from_min_size(Pos2::new(100.0, 100.0), Vec2::new(case.card_w, case.card_h))
}

/// 无头跑一帧, 只画一张卡, 返回卡片矩形与每个 TextShape 的实际包围盒和裁剪区。
fn paint_card(case: Case) -> (Rect, Vec<PaintedLine>) {
    paint_card_in_viewport(case, None)
}

/// 同 paint_card; 给出 viewport 时, 调用方先把 painter 的裁剪收窄到它(调用方的可见区只
/// 盖住卡片一部分), 再交给 paint_course_card_contents。
fn paint_card_in_viewport(case: Case, viewport: Option<Rect>) -> (Rect, Vec<PaintedLine>) {
    let ctx = Context::default();
    install_fonts(&ctx);
    let scheme = light_scheme();
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, SCREEN)),
        ..Default::default()
    };
    let card_rect = card_rect_for(case);
    let env = SchedulePageEnv {
        scale: case.scale,
        use_alias: false,
        ..SchedulePageEnv::default()
    };
    let style = ScheduleCardStyle {
        sub_info: case.sub_info.to_owned(),
        holiday_style: String::new(),
        ..Default::default()
    };
    let course = course(case.name);
    let (r, g, b) = CARD_ARGB_RGB;
    let mut output = ctx.run_ui(input, |ui| {
        let painter = match viewport {
            Some(viewport) => ui.painter().with_clip_rect(viewport),
            None => ui.painter().clone(),
        };
        paint_course_card_contents(
            &painter,
            &scheme,
            card_rect,
            &course,
            Color32::from_rgb(r, g, b),
            &env,
            &style,
            false,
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
                size: font_size(&t.galley.job),
                bounds: t.galley.rect.translate(t.pos.to_vec2()),
                clip: clipped.clip_rect,
            }),
            _ => None,
        })
        .collect();
    (card_rect, lines)
}

fn font_size(job: &egui::text::LayoutJob) -> f32 {
    job.sections.first().map_or(0.0, |s| s.format.font_id.size)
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
/// 裁剪区的交集, 都在卡片矩形以内(容差 0.5)。矮卡(16 高、缩放 1.5)内容区一行都放不下,
/// 整行截断后至少留的 1 行纵向越出卡片; 不按卡片裁剪时这行画进上下相邻的格子, 即变红。
#[test]
fn card_text_is_visible_only_inside_card_rect() {
    let mut checked = 0usize;
    let mut overflowing = 0usize;
    let mut failures = Vec::new();
    for case in all_cases().into_iter().chain(squeezed_cases()) {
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

/// 不变量四(安卓 v1.1.0 CourseTableView.kt 课名 :1781-1782、:1804-1805 maxLines = 6,
/// 副信息 :1816-1817 maxLines = 2, 都是 Ellipsis; Compose 在高度放不下时按整行截断):
/// 每块文字的行数永远在 1 到 max(1, min(上限, 可用高度 / 行高 向下取整)) 之间。可用高度:
/// 无副信息时课名取内容区高; 有副信息时副信息取内容区高, 课名取内容区高减副信息行高
/// (weight(1f) 区)。显示不全的文字末行以「…」结尾。不按高度截断即变红: 窄卡大缩放下
/// 排满 6 行的课名越出可用高度, 矮卡里两行副信息也放不下。
#[test]
fn card_text_truncates_to_whole_lines_that_fit_height() {
    let mut truncated = 0usize;
    let mut failures = Vec::new();
    for case in all_cases().into_iter().chain(squeezed_cases()) {
        let (card_rect, lines) = paint_card(case);
        let content = content_rect(card_rect, case.scale);
        let (name, sub): (Vec<&PaintedLine>, Vec<&PaintedLine>) = lines
            .iter()
            .partition(|l| (l.size - 10.0 * case.scale).abs() < 0.01);
        let sub_line_h = 11.0 * case.scale;
        let name_avail = (content.height() - sub_line_h * sub.len() as f32).max(0.0);
        let mut blocks = vec![("课名", case.name, name, 6, 13.0 * case.scale, name_avail)];
        if !case.sub_info.is_empty() {
            blocks.push(("副信息", ROOM, sub, 2, sub_line_h, content.height()));
        }
        for (kind, full, block, cap, line_h, avail) in blocks {
            let fit = ((avail + 0.01) / line_h).floor() as usize;
            let allowed = fit.min(cap).max(1);
            if block.is_empty() || block.len() > allowed {
                failures.push(format!(
                    "{case:?} {kind} {} 行, 可用高 {avail:.2} 只容 {allowed} 行",
                    block.len()
                ));
            }
            let shown: String = block.iter().map(|l| l.text.as_str()).collect();
            if shown != full {
                truncated += 1;
                if !shown.ends_with('…') {
                    failures.push(format!(
                        "{case:?} {kind} 显示不全却没有以省略号结尾: {shown}"
                    ));
                }
            }
        }
    }
    assert!(truncated > 0, "组合里没有显示不全的文字, 锁不住截断");
    assert!(
        failures.is_empty(),
        "{} 处不合:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// 调用方裁剪只盖住卡片一部分的两种视口: 上沿切过卡片水平中线(只露出下半张), 右沿切过
/// 卡片竖直中线(只露出左半张)。
fn partial_viewports(card_rect: Rect) -> [Rect; 2] {
    let screen = Rect::from_min_size(Pos2::ZERO, SCREEN);
    [
        Rect::from_min_max(Pos2::new(screen.left(), card_rect.center().y), screen.max),
        Rect::from_min_max(screen.min, Pos2::new(card_rect.center().x, screen.bottom())),
    ]
}

/// 不变量五(基线 CourseTableView.kt:1764 clip(shape), 在父级裁剪之内再裁): 调用方已把
/// painter 裁剪收窄到只盖住卡片一部分的视口时, 卡内每行文字的裁剪区永远含于视口与卡片
/// 矩形的交集(容差 0.5)。卡片裁剪若直接设成卡片矩形、丢掉调用方原裁剪, 视口外那半张卡
/// 上的字会画到视口以外, 即变红; 调用方裁剪是整屏时, 不变量三测不出这一点。
#[test]
fn card_text_clip_stays_inside_caller_clip_and_card_rect() {
    let mut checked = 0usize;
    let mut failures = Vec::new();
    for case in all_cases() {
        let card_rect = card_rect_for(case);
        for viewport in partial_viewports(card_rect) {
            // 前提: 视口只盖住卡片一部分, 交集严格小于卡片矩形。
            assert!(
                viewport.intersects(card_rect) && !viewport.contains_rect(card_rect),
                "视口 {viewport:?} 没有只盖住卡片 {card_rect:?} 的一部分"
            );
            let allowed = viewport.intersect(card_rect);
            let (_, lines) = paint_card_in_viewport(case, Some(viewport));
            assert!(
                !lines.is_empty(),
                "{case:?} 视口 {viewport:?} 下没有画出文字"
            );
            for line in &lines {
                checked += 1;
                if !allowed.expand(0.5).contains_rect(line.clip) {
                    failures.push(format!(
                        "{case:?} 行「{}」裁剪区 {:.2?} 不在视口与卡片的交集 {allowed:.2?} 内",
                        line.text, line.clip
                    ));
                }
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{} / {checked} 行裁剪区越出视口与卡片的交集:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
