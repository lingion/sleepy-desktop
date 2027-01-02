//! render-1 义务1: CubicBezier(0.1,0.1,0,1) 曲线求值。
//! 真源: float_drag.rs:32 FLOAT_PAGE_EASING 只存控制点, 求值归渲染层;
//! 语义对位 Compose CubicBezierEasing.transform(fraction): 二分反解 x(t)=fraction
//! 再取 y(t); fraction 钳 [0,1], 端点恒等 0→0 / 1→1。

use sleepy_app::render::easing::evaluate_bezier;
use sleepy_app::screens::schedule::float_drag::FLOAT_PAGE_EASING;

#[test]
fn endpoints_are_identity() {
    assert_eq!(evaluate_bezier(&FLOAT_PAGE_EASING, 0.0), 0.0);
    assert_eq!(evaluate_bezier(&FLOAT_PAGE_EASING, 1.0), 1.0);
}

#[test]
fn out_of_range_fraction_is_clamped() {
    assert_eq!(evaluate_bezier(&FLOAT_PAGE_EASING, -0.5), 0.0);
    assert_eq!(evaluate_bezier(&FLOAT_PAGE_EASING, 1.5), 1.0);
}

#[test]
fn known_midpoint_of_page_easing() {
    // 参考求值(独立 Python 二分 200 次, 与 Compose CubicBezierEasing 同算法):
    // x(t)=0.3*t*(1-t)^2+t^3 = fraction; fraction=0.5 → t≈0.78804018
    // y(t)=0.3*t*(1-t)^2+3*t^2*(1-t)+t^3 → y≈0.89488580
    let y = evaluate_bezier(&FLOAT_PAGE_EASING, 0.5);
    assert!((y - 0.894_885_8).abs() < 1e-5, "y={y}");
}

#[test]
fn page_easing_is_fast_out_decelerating() {
    // fraction=0.1 → t≈0.38318647 → y≈0.37170365(先快后慢的预测性返回曲线)。
    let early = evaluate_bezier(&FLOAT_PAGE_EASING, 0.1);
    assert!((early - 0.37170365).abs() < 1e-5, "early={early}");
}

#[test]
fn monotonic_over_fraction() {
    let mut prev = -1.0f32;
    for i in 0..=100 {
        let f = i as f32 / 100.0;
        let y = evaluate_bezier(&FLOAT_PAGE_EASING, f);
        assert!(y >= prev, "not monotonic at f={f}: {prev} -> {y}");
        prev = y;
    }
}

#[test]
fn symmetric_bezier_is_linear() {
    let linear = sleepy_app::screens::schedule::float_drag::CubicBezierEasing {
        x1: 1.0 / 3.0,
        y1: 1.0 / 3.0,
        x2: 2.0 / 3.0,
        y2: 2.0 / 3.0,
    };
    for i in 0..=10 {
        let f = i as f32 / 10.0;
        assert!((evaluate_bezier(&linear, f) - f).abs() < 1e-5);
    }
}
