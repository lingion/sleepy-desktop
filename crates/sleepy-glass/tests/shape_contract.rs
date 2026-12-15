//! 超椭圆路径构建器契约锁(对安卓 v1.1.0 基线 b356e2349)。
//!
//! 移植源:
//! - libraries/.../LiquidGlassSuperellipse.kt(945 行,Flutter impeller
//!   round_superellipse_param.cc 的逐行移植,锁定修订 adc901062556672b4138e18a4dc62a4be8f4b3c2)
//! - app/src/test/.../LiquidGlassSuperellipsePrecisionTest.kt(位精度黄金值)
//! - app/src/test/.../LiquidGlassExactContourTest.kt(路径指令结构: Move+16 Cubic+Line+Close)
//! - app/src/test/.../CircularGlassCornerTest.kt(正圆胶囊精确圆弧分支门槛)
//!
//! 锁的不变量:
//! 1. 查表常数逐值等于 Kotlin 源(注释标行号);任何一值漂移即红。
//! 2. 右圆 circleMaxAngle 对引擎 -O2 黄金值 0.64088273 允许 ≤1 ULP
//!    (Cause B: JVM 双精度 atan2 与 glibc atan2f 的已知 1 ULP 差)。
//! 3. 均匀圆角路径结构恒为 Move + 16 Cubic + Line + Close,首尾闭合。
//! 4. 几何性质: 对称、超椭圆角相对圆弧内缩不超过 kCornerGap=0.03 倍半径。
//! 5. 正圆胶囊门槛与钳制逐值对 LiquidGlassEffect.kt:230-241。

use sleepy_glass::shape::{
    self, PathOp, Radii, Rect2, Size2, Vec as SVec, K_BEZIER_FACTORS, K_EH_CLOSE_ENOUGH,
    K_GAP_FACTOR, K_PRECOMPUTED_VARIABLES,
};

fn close(actual: f32, expected: f32, tol: f32) {
    assert!(
        (actual - expected).abs() <= tol,
        "actual={actual} expected={expected} tol={tol}"
    );
}

/// 两个 float 间以无符-格雷格码距离度量的 ULP(LiquidGlassSuperellipsePrecisionTest.kt:40-46)。
fn ulp_distance(a: f32, b: f32) -> i64 {
    let ia = a.to_bits() as i32 as i64;
    let ib = b.to_bits() as i32 as i64;
    let ga = if ia < 0 { 0x8000_0000i64 - ia } else { ia };
    let gb = if ib < 0 { 0x8000_0000i64 - ib } else { ib };
    (ga - gb).abs()
}

// ---------------------------------------------------------------------
// 查表常数逐值(LiquidGlassSuperellipse.kt:57-140)
// ---------------------------------------------------------------------

#[test]
fn precomputed_variables_match_kotlin_table_value_by_value() {
    // :57-80,第 0 列 n,第 1 列 k_xJ = 1/(1 - xJ/a)
    let expected: [f32; 22] = [
        2.00000000,
        1.132_766_7, // ratio=2.00 :59
        2.183_498_1,
        1.203_119_2, // ratio=2.10 :61
        2.338_886_7,
        1.286_987_9, // ratio=2.20 :63
        2.486_605_6,
        1.363_519_4, // ratio=2.30 :65
        2.622_266,
        1.447_179_8, // ratio=2.40 :67
        2.751_489_9,
        1.533_858_2, // ratio=2.50 :69
        3.362_982_7,
        1.982_882_9, // ratio=3.00 :71
        4.086_499,
        2.238_118_4, // ratio=3.50 :73
        4.854_811,
        2.475_634_6, // ratio=4.00 :75
        5.629_455_6,
        2.729_486, // ratio=4.50 :77
        6.430_238,
        2.980_204, // ratio=5.00 :79
    ];
    assert_eq!(K_PRECOMPUTED_VARIABLES.len(), 22);
    for (i, (a, e)) in K_PRECOMPUTED_VARIABLES
        .iter()
        .zip(expected.iter())
        .enumerate()
    {
        assert_eq!(a.to_bits(), e.to_bits(), "precomputed[{i}] {a} != {e}");
    }
}

#[test]
fn bezier_factors_match_kotlin_table_value_by_value() {
    // :96-125,第 0 列起始切线因子,第 1 列结束切线因子,n=2..15 共 14 档
    let expected: [f32; 28] = [
        0.01339448,
        0.05994973, // n=2.0 :98
        0.13664115,
        0.13592082, // n=3.0 :100
        0.24545546,
        0.14099516, // n=4.0 :102
        0.323_531_5,
        0.128_080_2, // n=5.0 :104
        0.39093068,
        0.11726264, // n=6.0 :106
        0.448_478,
        0.10808278, // n=7.0 :108
        0.49817452,
        0.10026175, // n=8.0 :110
        0.54105583,
        0.09344429, // n=9.0 :112
        0.578_125_8,
        0.08748984, // n=10.0 :114
        0.61050961,
        0.08224722, // n=11.0 :116
        0.639_039_9,
        0.07759639, // n=12.0 :118
        0.66416338,
        0.073_465_3, // n=13.0 :120
        0.686_753_4,
        0.06974996, // n=14.0 :122
        0.706_780_3,
        0.06529512, // n=15.0 :124
    ];
    assert_eq!(K_BEZIER_FACTORS.len(), 28);
    for (i, (a, e)) in K_BEZIER_FACTORS.iter().zip(expected.iter()).enumerate() {
        assert_eq!(a.to_bits(), e.to_bits(), "bezier[{i}] {a} != {e}");
    }
}

#[test]
fn scalar_constants_match_kotlin_source() {
    // :135 kGapFactor = 1 - cos(pi/4)
    assert_eq!(K_GAP_FACTOR.to_bits(), 0.292_893_23_f32.to_bits());
    // 源值 0.29289321881 是 1-cos(pi/4) 的 11 位截断,再收敛到 f32;
    // 锁「与解析值的最近 f32 一致」,容差取 f32 ulp 量级。
    let analytic = (1.0 - (std::f64::consts::PI / 4.0).cos()) as f32;
    assert!(ulp_distance(K_GAP_FACTOR, analytic) <= 1);
    // :140 引擎 ScalarNearlyEqual 默认容差
    assert_eq!(K_EH_CLOSE_ENOUGH, 1e-3);
    // :82-90 查表插值常数(经公开包装断言)
    close(shape::k_min_ratio(), 2.00, 0.0);
    close(shape::k_first_step_inverse(), 10.0, 0.0);
    close(shape::k_first_max_ratio(), 2.50, 0.0);
    assert_eq!(shape::k_first_num_records(), 6);
    close(shape::k_second_step_inverse(), 2.0, 0.0);
    close(shape::k_second_max_ratio(), 5.00, 0.0);
    close(shape::k_third_n_slope(), 1.559_599_4, 0.0);
    close(shape::k_third_kxj_slope(), 0.522_807_2, 0.0);
    assert_eq!(shape::k_num_records(), 11);
    assert_eq!(shape::k_bezier_num_records(), 14);
    close(shape::k_bezier_step(), 1.00, 0.0);
    close(shape::k_bezier_min_n(), 2.00, 0.0);
    close(shape::k_bezier_max_n(), 15.00, 0.0);
}

// ---------------------------------------------------------------------
// 位精度黄金值(LiquidGlassSuperellipsePrecisionTest.kt)
// ---------------------------------------------------------------------

#[test]
fn right_octant_circle_max_angle_fma_golden() {
    // LiquidGlassSuperellipsePrecisionTest.kt:60-71
    // 引擎 -O2 golden_labelled.txt: radius=25, a=50, right octant
    // circleMaxAngle bits = 1059328229 == 0.64088273f
    let bounds = Rect2::new(0.0, 0.0, 200.0, 100.0);
    let radii = Radii::make_radius(25.0);
    let param = shape::make_bounds_radii(bounds.get_positive(), radii);
    let right_angle = param.top_right.right.circle_max_angle;
    let dist = ulp_distance(right_angle, 0.64088273);
    assert!(
        dist <= 1,
        "expected=0.64088273 actual={right_angle} ulp={dist}"
    );
    // Kotlin 注释里的 bits 1059328229 是引擎 glibc atan2f 的原始位型;
    // JVM 双精度 atan2 给 1059328228(Cause B 的 1 ULP),两者都在容忍带内。
}

#[test]
fn deflate_shrinks_all_eight_radii() {
    // LiquidGlassSuperellipsePrecisionTest.kt:74-83
    let r = Radii::make_radius(20.0);
    let deflated = r.deflate(5.0);
    close(deflated.top_left.width, 15.0, 0.001);
    close(deflated.top_left.height, 15.0, 0.001);
    close(deflated.bottom_right.width, 15.0, 0.001);
    close(deflated.bottom_right.height, 15.0, 0.001);
    // inflate 下限 0(dart:ui _RRectLike.inflate,:223-228)
    let over = r.deflate(25.0);
    close(over.top_left.width, 0.0, 0.0);
    close(over.bottom_left.height, 0.0, 0.0);
}

#[test]
fn radii_scaled_caps_overlapping_corners() {
    // LiquidGlassSuperellipse.kt:429-460(RoundingRadii::Scaled)
    let bounds = Rect2::new(0.0, 0.0, 100.0, 100.0);
    let scaled = Radii::scaled(bounds, Radii::make_radius(80.0));
    close(scaled.top_left.width, 50.0, 1e-4);
    close(scaled.bottom_right.height, 50.0, 1e-4);
    // 放得下时不缩放
    let fits = Radii::scaled(bounds, Radii::make_radius(30.0));
    close(fits.top_left.width, 30.0, 0.0);
}

// ---------------------------------------------------------------------
// 路径指令结构(LiquidGlassExactContourTest.kt:40-73 的 raw 契约)
// ---------------------------------------------------------------------

fn count_ops(ops: &[PathOp]) -> (usize, usize, usize, usize) {
    let mut m = 0;
    let mut l = 0;
    let mut c = 0;
    let mut z = 0;
    for op in ops {
        match op {
            PathOp::Move { .. } => m += 1,
            PathOp::Line { .. } => l += 1,
            PathOp::Cubic { .. } => c += 1,
            PathOp::Close => z += 1,
        }
    }
    (m, l, c, z)
}

#[test]
fn uniform_rounded_rect_path_is_move_16_cubics_line_close() {
    // LiquidGlassExactContourTest.kt:57-69: 17 段 = Move + 16 Cubic,随后 Line + Close
    let fixtures = [
        Rect2::new(0.0, 0.0, 251.0, 147.0),
        Rect2::new(0.0, 0.0, 321.0, 173.0),
        Rect2::new(10.5, 10.5, 380.5, 61.833332),
    ];
    for bounds in fixtures {
        let ops = shape::build_path(bounds, Radii::make_radius(32.0));
        assert_eq!(ops.len(), 19, "bounds={bounds:?}");
        assert_eq!(count_ops(&ops), (1, 1, 16, 1));
        assert!(matches!(ops[0], PathOp::Move { .. }));
        for op in &ops[1..17] {
            assert!(matches!(op, PathOp::Cubic { .. }));
        }
        assert!(matches!(ops[17], PathOp::Line { .. }));
        assert!(matches!(ops[18], PathOp::Close));
        // 闭合线回到起点
        if let (PathOp::Move { x: mx, y: my }, PathOp::Line { x: lx, y: ly }) = (ops[0], ops[17]) {
            close(lx, mx, 1e-4);
            close(ly, my, 1e-4);
        } else {
            panic!("op kinds");
        }
        // 全部有限
        for op in &ops {
            for v in op_points(op) {
                assert!(v.x.is_finite() && v.y.is_finite());
            }
        }
    }
}

fn op_points(op: &PathOp) -> Vec<SVec> {
    match *op {
        PathOp::Move { x, y } | PathOp::Line { x, y } => vec![SVec::new(x, y)],
        PathOp::Cubic {
            c1x,
            c1y,
            c2x,
            c2y,
            x,
            y,
        } => {
            vec![SVec::new(c1x, c1y), SVec::new(c2x, c2y), SVec::new(x, y)]
        }
        PathOp::Close => vec![],
    }
}

#[test]
fn mixed_top_rounded_zero_bottom_uses_line_corners() {
    // LiquidGlassExactContourTest.kt:125-134 的 raw 输入: top=36, bottom=0
    let bounds = Rect2::new(0.0, 0.0, 344.0, 80.0);
    let radii = Radii {
        top_left: Size2::new(36.0, 36.0),
        top_right: Size2::new(36.0, 36.0),
        bottom_right: Size2::new(0.0, 0.0),
        bottom_left: Size2::new(0.0, 0.0),
    };
    let ops = shape::build_path(bounds, radii);
    let (_, lines, cubics, closes) = count_ops(&ops);
    assert!(cubics > 0, "top corners stay superelliptic");
    assert!(lines >= 2, "square bottom corners emit lines");
    assert_eq!(closes, 1);
    for op in &ops {
        for v in op_points(op) {
            assert!(v.x.is_finite() && v.y.is_finite());
        }
    }
}

// ---------------------------------------------------------------------
// 几何性质: 对称 / 内缩上限 / contains
// ---------------------------------------------------------------------

#[test]
fn tessellated_uniform_path_is_mirror_symmetric() {
    let bounds = Rect2::new(0.0, 0.0, 200.0, 100.0);
    let ops = shape::build_path(bounds, Radii::make_radius(25.0));
    let points = shape::tessellate_path(&ops, 0.05);
    assert!(points.len() > 40);
    let cx = 100.0;
    let cy = 50.0;
    for p in &points {
        let mirror_x = SVec::new(2.0 * cx - p.x, p.y);
        let mirror_y = SVec::new(p.x, 2.0 * cy - p.y);
        let near = |q: SVec| {
            points
                .iter()
                .any(|r| (r.x - q.x).abs() < 0.05 && (r.y - q.y).abs() < 0.05)
        };
        assert!(near(mirror_x), "x-mirror missing for {p:?}");
        assert!(near(mirror_y), "y-mirror missing for {p:?}");
    }
}

#[test]
fn superellipse_corner_inset_never_exceeds_k_corner_gap_share_of_radius() {
    // liquid_glass.agsl:195-197: kCornerGap=0.03 是超椭圆角相对圆弧角
    // 的最大内缩(半径占比),实际到达约 1.8%。
    let radius = 30.0f32;
    let bounds = Rect2::new(0.0, 0.0, 120.0, 120.0);
    let ops = shape::build_path(bounds, Radii::make_radius(radius));
    let points = shape::tessellate_path(&ops, 0.02);
    // 右上角圆弧圆心 (120-r, r);只检角落区域内的点。
    let center = SVec::new(120.0 - radius, radius);
    let mut checked = 0;
    for p in &points {
        if p.x > center.x && p.y < center.y {
            let d = ((p.x - center.x).powi(2) + (p.y - center.y).powi(2)).sqrt();
            assert!(
                d <= radius + 1e-3,
                "corner bulges outside the circular arc: {p:?} d={d}"
            );
            assert!(
                radius - d <= shape::K_CORNER_GAP * radius + 1e-3,
                "inset {} exceeds kCornerGap share at {p:?}",
                radius - d
            );
            checked += 1;
        }
    }
    assert!(checked > 10, "corner region must be sampled");
}

#[test]
fn contains_matches_corner_geometry() {
    let bounds = Rect2::new(0.0, 0.0, 200.0, 100.0);
    let radii = Radii::make_radius(25.0);
    assert!(shape::contains(bounds, radii, SVec::new(100.0, 50.0)));
    assert!(shape::contains(bounds, radii, SVec::new(190.0, 50.0)));
    // 贴近包围盒角点的位置在圆角之外
    assert!(!shape::contains(bounds, radii, SVec::new(199.0, 1.0)));
    assert!(!shape::contains(bounds, radii, SVec::new(1.0, 99.0)));
    // 边界外
    assert!(!shape::contains(bounds, radii, SVec::new(201.0, 50.0)));
}

// ---------------------------------------------------------------------
// 正圆胶囊精确圆弧分支(LiquidGlassEffect.kt:230-241 + CircularGlassCornerTest.kt)
// ---------------------------------------------------------------------

#[test]
fn capsule_outline_stays_circular_at_both_thumb_sizes_and_during_deformation() {
    // CircularGlassCornerTest.kt:20-34
    let sizes = [
        (37.0f32, 24.0f32),
        (27.75, 18.0),
        (58.0, 38.0 + 1.0 / 3.0),
        (94.0, 54.0),
        (107.0, 28.0),
        (131.0, 44.0),
        (36.0, 36.0),
    ];
    for scale in [1.0f32, 2.975] {
        for (w, h) in sizes {
            for (sx, sy) in [(1.0f32, 1.0f32), (1.15, 0.8), (0.83, 1.17)] {
                let pw = w * scale * sx;
                let ph = h * scale * sy;
                let rect = Rect2::new(0.0, 0.0, pw, ph);
                let r = pw.min(ph) / 2.0;
                let actual = shape::circular_glass_corner_radii(rect, Radii::make_radius(r), scale);
                let expected = pw.min(ph) / (2.0 * scale);
                let actual = actual.expect("capsule must be circular");
                close(actual, expected, 1e-4);
            }
        }
    }
}

#[test]
fn uniform_round_rect_keeps_its_own_radius_and_clamps_only_overlapping_arcs() {
    // CircularGlassCornerTest.kt:36-43
    for (requested, expected) in [(8.0f32, 8.0f32), (40.0, 15.0)] {
        let rect = Rect2::new(0.0, 0.0, 120.0, 60.0);
        let radii = Radii::make_radius(requested * 2.0);
        let actual = shape::circular_glass_corner_radii(rect, radii, 2.0).unwrap();
        close(actual, expected, 0.0);
    }
}

#[test]
fn asymmetric_and_elliptical_round_rects_are_not_uniform_circular_capsules() {
    // CircularGlassCornerTest.kt:45-54
    let rect = Rect2::new(0.0, 0.0, 100.0, 60.0);
    let asymmetric = Radii {
        top_left: Size2::new(50.0, 50.0),
        top_right: Size2::new(10.0, 10.0),
        bottom_right: Size2::new(10.0, 10.0),
        bottom_left: Size2::new(10.0, 10.0),
    };
    let elliptical = Radii::make_radii(Size2::new(30.0, 20.0));
    assert!(shape::circular_glass_corner_radii(rect, asymmetric, 1.0).is_none());
    assert!(shape::circular_glass_corner_radii(rect, elliptical, 1.0).is_none());
    // 非法 density / 空矩形
    assert!(shape::circular_glass_corner_radii(rect, Radii::make_radius(10.0), 0.0).is_none());
    assert!(shape::circular_glass_corner_radii(
        Rect2::new(0.0, 0.0, 0.0, 60.0),
        Radii::make_radius(10.0),
        1.0
    )
    .is_none());
}

#[test]
fn circular_path_points_lie_exactly_on_their_arcs() {
    // 正圆胶囊精确圆弧分支: 输出点必须落在真实圆上,不是超椭圆近似。
    let rect = Rect2::new(0.0, 0.0, 107.0, 28.0);
    let radius = 14.0f32;
    let points = shape::circular_path_points(rect, radius, 0.05);
    assert!(points.len() > 30);
    let left_center = SVec::new(radius, radius);
    let right_center = SVec::new(107.0 - radius, radius);
    for p in &points {
        if p.x < left_center.x {
            let d = ((p.x - left_center.x).powi(2) + (p.y - left_center.y).powi(2)).sqrt();
            close(d, radius, 1e-3);
        } else if p.x > right_center.x {
            let d = ((p.x - right_center.x).powi(2) + (p.y - right_center.y).powi(2)).sqrt();
            close(d, radius, 1e-3);
        } else {
            // 直边段只允许出现在上下两条水平边
            assert!(
                (p.y - 0.0).abs() < 1e-3 || (p.y - 28.0).abs() < 1e-3,
                "interior point off the straight edges: {p:?}"
            );
        }
    }
}

#[test]
fn tall_circular_path_points_lie_exactly_on_their_arcs() {
    // 竖胶囊(h > w): 圆弧门(CircularGlassCornerTest.kt 语义, min 短边/2)
    // 对竖矩形同样成立, 轮廓必须是「左右竖直边 + 上下半圆」, 不是横胶囊。
    let rect = Rect2::new(0.0, 0.0, 24.0, 60.0);
    let radius = 12.0f32;
    let points = shape::circular_path_points(rect, radius, 0.05);
    assert!(points.len() > 30);
    let cx = 12.0f32;
    let top_center = SVec::new(cx, radius);
    let bottom_center = SVec::new(cx, 60.0 - radius);
    let mut min_y = f32::INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for p in &points {
        min_y = min_y.min(p.y);
        max_y = max_y.max(p.y);
        if p.y < top_center.y {
            let d = ((p.x - top_center.x).powi(2) + (p.y - top_center.y).powi(2)).sqrt();
            close(d, radius, 1e-3);
        } else if p.y > bottom_center.y {
            let d = ((p.x - bottom_center.x).powi(2) + (p.y - bottom_center.y).powi(2)).sqrt();
            close(d, radius, 1e-3);
        } else {
            // 直边段只允许出现在左右两条竖直边
            assert!(
                (p.x - 0.0).abs() < 1e-3 || (p.x - 24.0).abs() < 1e-3,
                "interior point off the straight edges: {p:?}"
            );
        }
    }
    // 上下半圆必须覆盖整个高度, 而不是退化成 y=18..42 的圆
    close(min_y, 0.0, 1e-3);
    close(max_y, 60.0, 1e-3);
}

#[test]
fn empty_and_non_finite_bounds_degrade_without_panic() {
    // LiquidGlassSuperellipse.kt:529-533: 非有限 bounds 归零
    let ops = shape::build_path(
        Rect2::new(0.0, 0.0, f32::NAN, 100.0),
        Radii::make_radius(10.0),
    );
    assert!(!ops.is_empty());
    let empty = shape::build_path(Rect2::new(0.0, 0.0, 0.0, 0.0), Radii::make_radius(10.0));
    assert!(!empty.is_empty());
}
