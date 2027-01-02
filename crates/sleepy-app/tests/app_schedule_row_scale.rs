//! G8 双指行高缩放(修复批 B2 单元 3): 会话态 + 捏合手势规约 + 行高消费三面锁。
//! 基线 ScheduleScreen.kt:163-166/:296-299/:736-744, CourseTableView.kt:1525-1636,
//! 行高 = manualRowHeightDp(base, rowHeightScale, 36×safeScale, 96×safeScale)(:424-439)。

use egui::{Context, RawInput, Rect};
use sleepy_app::render::pages::{show_schedule_page, ScheduleCardStyle, SchedulePageEnv};
use sleepy_app::screens::schedule::row_scale::{
    PinchGesture, PinchOutcome, RowScaleSession, TouchEvent,
};
use sleepy_app::theme::fonts::install_fonts;
use sleepy_app::theme::palette::light_scheme;
use sleepy_core::model::Course;

const TJ: &str = sleepy_core::time_table::DEFAULT_TIME_JSON;

fn snapshot_row_h(env: SchedulePageEnv) -> f32 {
    let ctx = Context::default();
    install_fonts(&ctx);
    let scheme = light_scheme();
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(900.0, 1400.0),
        )),
        ..Default::default()
    };
    let mut row_h = None;
    let mut output = ctx.run_ui(input, |ui| {
        if let Some(snapshot) = show_schedule_page(
            ui,
            &scheme,
            &[course(1)],
            Some(TJ),
            &[1],
            &env,
            &ScheduleCardStyle::default(),
            &[],
            false,
            |_| 0xFFE57373,
        ) {
            row_h = Some(snapshot.row_h);
        }
    });
    // 纯内存录制: 字形纹理增量显式清空防 Drop 哨兵(host_schedule_grey 先例)。
    output.textures_delta.clear();
    row_h.expect("网格快照")
}

#[test]
fn session_resets_to_pref_on_table_switch_and_tracks_uncommitted() {
    let mut s = RowScaleSession::default();
    s.sync_table(Some(1), 1.25);
    assert_eq!((s.scale, s.saved), (1.25, 1.25));
    assert!(!s.uncommitted(), "两值同源不算未提交");
    s.set_from_row_height(104.0, 52.0);
    assert!((s.scale - 2.0).abs() < 1e-6);
    assert!(s.uncommitted(), "捏合后差值 > 0.001");
    // 阈值 0.001: 差 0.0005 不算未提交。
    let t = RowScaleSession {
        scale: 1.0005,
        saved: 1.0,
        ..Default::default()
    };
    assert!(!t.uncommitted());
    // 提交: saved 追平, 返回待落盘值, 未提交态消失。
    assert!((s.commit() - 2.0).abs() < 1e-6);
    assert!(!s.uncommitted());
    // remember(selectedTableId): 切表两值重建为偏好值, 未提交改动丢弃。
    let mut u = RowScaleSession::default();
    u.sync_table(Some(1), 1.0);
    u.set_from_row_height(78.0, 52.0);
    u.sync_table(Some(2), 1.5);
    assert_eq!((u.scale, u.saved, u.table_id), (1.5, 1.5, Some(2)));
    // 同表重进不重置。
    u.set_from_row_height(60.0, 52.0);
    u.sync_table(Some(2), 1.5);
    assert!((u.scale - 60.0 / 52.0).abs() < 1e-6);
}

#[test]
fn pinch_locks_on_vertical_span_and_scales_row_height() {
    let mut g = PinchGesture::default();
    g.ingest(TouchEvent::Start {
        id: 1,
        x: 100.0,
        y: 100.0,
    });
    g.ingest(TouchEvent::Start {
        id: 2,
        x: 100.0,
        y: 200.0,
    });
    // 起始纵向跨度 100, 横向 0。
    let out = g.update(52.0, 52.0, 1.0);
    assert_eq!(out, PinchOutcome::IDLE, "跨度未变不锁不消费");
    // 纵向拉开到 150 → 锁定, 行高 52 × 1.5 = 78。
    g.ingest(TouchEvent::Move {
        id: 2,
        x: 100.0,
        y: 250.0,
    });
    let out = g.update(52.0, 52.0, 1.0);
    assert_eq!(
        out,
        PinchOutcome {
            row_dp: Some(78.0),
            consume: true
        }
    );
    // 钳上限 96。
    g.ingest(TouchEvent::Move {
        id: 2,
        x: 100.0,
        y: 500.0,
    });
    let out = g.update(78.0, 52.0, 1.0);
    assert_eq!(out.row_dp, Some(96.0));
    // 少于两指 → 重置, 下一帧空闲。
    g.ingest(TouchEvent::End { id: 1 });
    assert_eq!(g.update(96.0, 52.0, 1.0), PinchOutcome::IDLE);
    g.ingest(TouchEvent::Start {
        id: 3,
        x: 100.0,
        y: 404.0,
    });
    assert_eq!(
        g.update(96.0, 52.0, 1.0),
        PinchOutcome::IDLE,
        "重置后以新跨度重起"
    );
}

#[test]
fn pinch_small_vertical_motion_does_not_lock_and_horizontal_dominance_only_consumes() {
    let mut g = PinchGesture::default();
    g.ingest(TouchEvent::Start {
        id: 1,
        x: 100.0,
        y: 100.0,
    });
    g.ingest(TouchEvent::Start {
        id: 2,
        x: 100.0,
        y: 200.0,
    });
    g.update(52.0, 52.0, 1.0);
    // 纵向变化 4dp < 8dp 阈值: 不锁不消费。
    g.ingest(TouchEvent::Move {
        id: 2,
        x: 100.0,
        y: 204.0,
    });
    assert_eq!(g.update(52.0, 52.0, 1.0), PinchOutcome::IDLE);
    // 横向拉开 40dp ≥ 8 且 > 纵向×1.25: 只消费, 行高不变。
    g.ingest(TouchEvent::Move {
        id: 2,
        x: 140.0,
        y: 204.0,
    });
    assert_eq!(
        g.update(52.0, 52.0, 1.0),
        PinchOutcome {
            row_dp: None,
            consume: true
        }
    );
}

#[test]
fn page_row_height_consumes_session_scale_with_36_96_bounds() {
    // scale 1.0: 行高等于既有 fit 结果(默认档铺满可用高)。
    let plain = snapshot_row_h(SchedulePageEnv::default());
    let mut env = SchedulePageEnv {
        row_height_scale: 1.5,
        ..Default::default()
    };
    let scaled = snapshot_row_h(env);
    assert!(
        (scaled - (plain * 1.5)).abs() < 0.01,
        "行高 = fit × 会话缩放: {scaled} vs {}",
        plain * 1.5
    );
    assert!(scaled > plain, "捏合放大后行高增大");
    // 上限 96×safeScale。
    env.row_height_scale = 10.0;
    assert_eq!(snapshot_row_h(env), 96.0);
    // 下限 36×safeScale。
    env.row_height_scale = 0.01;
    assert_eq!(snapshot_row_h(env), 36.0);
}

fn course(id: i64) -> Course {
    Course {
        id,
        day: 1,
        start_node: 1,
        step: 1,
        start_week: 1,
        end_week: 20,
        course_name: "课".into(),
        ..Course::default()
    }
}
