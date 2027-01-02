//! CubicBezier 缓动求值(Compose CubicBezierEasing.transform 语义)。
//! 真源: float_drag.rs:32 FLOAT_PAGE_EASING 只存四控制点, 求值归渲染层。
//! 算法: x(t) = 3x1·t·(1-t)² + 3x2·t²·(1-t) + t³, 对 fraction 二分反解 t
//! 再取 y(t) 同式。fraction 钳 [0,1], 端点恒等。二分 40 次后误差 < 1e-7。

use crate::screens::schedule::float_drag::CubicBezierEasing;

const BISECT_ITERATIONS: usize = 40;

fn sample(a: f32, b: f32, t: f32) -> f32 {
    // (1-t)³·0 + 3(1-t)²t·a + 3(1-t)t²·b + t³·1
    let inv = 1.0 - t;
    3.0 * inv * inv * t * a + 3.0 * inv * t * t * b + t * t * t
}

/// Compose CubicBezierEasing.transform(fraction)。
pub fn evaluate_bezier(easing: &CubicBezierEasing, fraction: f32) -> f32 {
    let f = fraction.clamp(0.0, 1.0);
    if f == 0.0 || f == 1.0 {
        return f;
    }
    let mut lo = 0.0f32;
    let mut hi = 1.0f32;
    let mut t = f;
    for _ in 0..BISECT_ITERATIONS {
        let x = sample(easing.x1, easing.x2, t);
        if (x - f).abs() < 1e-7 {
            break;
        }
        if x > f {
            hi = t;
        } else {
            lo = t;
        }
        t = (lo + hi) / 2.0;
    }
    sample(easing.y1, easing.y2, t)
}
