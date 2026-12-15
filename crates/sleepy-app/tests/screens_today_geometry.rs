//! screens-2 geometry: ClusterOwnTimeGeometryTest.kt R1/R2 簇内几何契约
//! (冻结基线 b356e2349, :90-182)。消费 core 既有单点:
//! build_render_slot_plan / time_to_fractional_rows / conflict_card_rect_frac。
//! R3(详情面时间域聚簇)已在 screens_today_detail.rs 覆盖, 本文件只锁几何。
//! 契约测试对既有 core 实现, 首轮即绿属预期(回归锁); 折算说明见批次报告。

use sleepy_app::screens::today::model::{node_string, short_node_string};
use sleepy_core::conflict::{conflict_card_rect_frac, ConflictVariant};
use sleepy_core::model::Course;
use sleepy_core::time_table::{build_render_slot_plan, time_to_fractional_rows};

const TJ: &str = r#"[{"node":1,"start":"08:00","end":"08:45"},
    {"node":2,"start":"08:55","end":"09:40"},{"node":3,"start":"09:50","end":"10:35"},
    {"node":4,"start":"10:45","end":"11:30"},{"node":5,"start":"11:40","end":"12:25"},
    {"node":6,"start":"14:00","end":"14:45"},{"node":7,"start":"14:55","end":"15:40"},
    {"node":8,"start":"16:00","end":"16:45"},{"node":9,"start":"17:05","end":"17:50"},
    {"node":10,"start":"18:00","end":"18:45"},{"node":11,"start":"18:55","end":"19:40"},
    {"node":12,"start":"19:50","end":"20:35"}]"#;

fn c(id: i64, sn: i32, step: i32, own: bool, st: &str, en: &str) -> Course {
    Course {
        id,
        group_id: "g".into(),
        table_id: 1,
        course_name: if own { "B" } else { "REG" }.into(),
        day: 1,
        start_node: sn,
        step,
        start_week: 1,
        end_week: 16,
        own_time: own,
        start_time: st.into(),
        end_time: en.into(),
        ..Course::default()
    }
}

fn b_and_reg() -> (Course, Course) {
    (
        c(2, 8, 1, true, "16:40", "16:50"),
        c(1, 8, 1, false, "", ""),
    )
}

/// R1(:98-109): span = endFrac - startFrac, 不是 endFrac 本身。
#[test]
fn own_time_cluster_span_is_end_minus_start_not_end() {
    let (b, reg) = b_and_reg();
    let plan = build_render_slot_plan(&[reg, b], TJ);
    let frac = time_to_fractional_rows("16:40", "16:50", &plan.slots).expect("可解析");
    let span = frac.1 - frac.0;
    assert!(
        (span - 1.111).abs() < 0.01,
        "B 真实时长 ≈ 1.111 标准行, 实得 {span}"
    );
    assert!(
        span < 2.0,
        "旧 bug 把 endFrac(~9.0) 当 span, span 必须远小于 2"
    );
    assert!(frac.0 > 7.0 && frac.0 < 8.0, "起点落在节8 行内");
}

/// R2(:116-138): 分钟加权坐标下 B 顶端严格在 16:45 线之上, 顶端 = 7 + 40/45 行。
#[test]
fn weighted_axis_b_top_above_1645_line() {
    let (b, reg) = b_and_reg();
    let plan = build_render_slot_plan(&[reg, b], TJ);
    let ws = plan.slot_weights.as_ref().expect("占位行存在 → 权重表存在");
    let y_of_rows = |r: f32| -> f32 {
        let full = (r as usize).min(ws.len());
        let mut acc = 0.0f32;
        for w in &ws[..full] {
            acc += *w;
        }
        if full < ws.len() && r > full as f32 {
            acc += ws[full] * (r - full as f32);
        }
        acc
    };
    let frac = time_to_fractional_rows("16:40", "16:50", &plan.slots).expect("可解析");
    let idx8 = plan
        .slots
        .iter()
        .position(|s| s.node_start == 8 && !s.is_placeholder())
        .expect("节8 基槽位存在");
    let b_top = y_of_rows(frac.0);
    let line_1645 = y_of_rows((idx8 + 1) as f32);
    assert!(
        b_top < line_1645,
        "B 顶端 {b_top} 必须在 16:45 线 {line_1645} 之上"
    );
    assert!(
        (frac.0 - (7.0 + 40.0 / 45.0)).abs() < 0.001,
        "顶端 = 节8 行顶 + 40/45, 实得 {}",
        frac.0
    );
}

/// R1(:147-182): STACK 底卡高度 = 加权自身时长 - inset, 下缘钉死自身区间底。
#[test]
fn frac_rect_stack_bottom_card_bounded_to_weighted_own_interval() {
    let row_h = 58.0f32;
    let gap_h = 4.0f32;
    let inset = 7.0f32;
    let min_start_row = 7.0f32;
    let start_frac = 7.0 + 40.0 / 45.0;
    let span = 9.0 - start_frac;
    let r = conflict_card_rect_frac(
        start_frac,
        span,
        false,
        ConflictVariant::Stack,
        100.0,
        row_h,
        gap_h,
        min_start_row,
        inset,
        None,
        None,
    );
    let own_h = row_h * span - gap_h;
    assert!(
        (r.height - (own_h - inset)).abs() < 1e-3,
        "底卡高度 = 加权自身时长 - inset: {} vs {}",
        r.height,
        own_h - inset
    );
    assert!(
        (r.y + r.height - (row_h * (9.0 - min_start_row) - gap_h)).abs() < 1e-3,
        "底卡下缘必须等于自身区间底(节9 行底)"
    );
    assert!(r.height < row_h * 2.0, "高度不再是 rowH*9 的旧 bug 值");
}

/// 附带锁: 详情面/卡片面 nodeString 与几何面同源, ownTime 原串不做节次改写。
#[test]
fn own_time_node_strings_stay_raw_on_geometry_path() {
    let b = c(2, 8, 1, true, "16:40", "16:50");
    assert_eq!("16:40-16:50", node_string(&b));
    assert_eq!("16:40-16:50", short_node_string(&b));
}
