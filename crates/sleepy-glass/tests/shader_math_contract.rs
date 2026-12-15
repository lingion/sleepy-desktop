//! shader 光学数学 CPU 参考契约:常量位相等、Vogel 序列、SDF、frost 分档。
//! 真源:agsl :179-207 常量,:230-307 Vogel/frost,:331-342 SDF。
//! 期望值从 agsl 公式独立构造(f64 中间量按 glass-1 坑位 1 的 f32 提升路径)。

use sleepy_glass::shader::reference::{
    frost_reach, frost_sigma, frost_tap_count, frost_taps, rounded_box_distance,
    rounded_box_normal, FrostMode, K_CORNER_GAP, K_END_SHADE, K_FROST_REACH, K_GOLDEN_ANGLE,
    K_LINE, K_LINE_CAP, K_LUMA, K_PART_HOLD, K_PART_REACH, K_RIM_TAIL, K_STEADY_FROST, K_TAU,
    K_TURNS,
};

#[test]
fn optical_constants_match_agsl_bit_for_bit() {
    assert_eq!(K_LUMA, [0.2126f32, 0.7152, 0.0722]);
    assert_eq!(K_TAU.to_bits(), 6.283_185_5_f32.to_bits());
    assert_eq!(K_TURNS.to_bits(), 64.0f32.to_bits());
    assert_eq!(K_GOLDEN_ANGLE.to_bits(), 2.399_963_1_f32.to_bits());
    assert_eq!(K_FROST_REACH.to_bits(), 2.078_461_f32.to_bits());
    assert_eq!(K_LINE.to_bits(), 0.67f32.to_bits());
    assert_eq!(K_LINE_CAP.to_bits(), 0.298f32.to_bits());
    assert_eq!(K_CORNER_GAP.to_bits(), 0.03f32.to_bits());
    assert_eq!(K_END_SHADE.to_bits(), 3.0f32.to_bits());
    assert_eq!(K_PART_REACH.to_bits(), 10.0f32.to_bits());
    assert_eq!(K_PART_HOLD.to_bits(), 7.0f32.to_bits());
    assert_eq!(K_RIM_TAIL.to_bits(), 4.5f32.to_bits());
    assert_eq!(K_STEADY_FROST.to_bits(), 8.0f32.to_bits());
}

/// agsl :230-245 / :247-262 / :264-279 的 ray 推进:ray0=(1,0),
/// turn=(cos kGoldenAngle, sin kGoldenAngle) 用 f32 三角函数,旋转在 f32 累乘。
fn agsl_ray_sequence(n: usize) -> Vec<[f32; 2]> {
    let turn = [K_GOLDEN_ANGLE.cos(), K_GOLDEN_ANGLE.sin()];
    let mut ray = [1.0f32, 0.0f32];
    let mut out = Vec::with_capacity(n);
    for _ in 0..n {
        out.push(ray);
        ray = [
            ray[0] * turn[0] - ray[1] * turn[1],
            ray[0] * turn[1] + ray[1] * turn[0],
        ];
    }
    out
}

/// 独立锚:f64 黄金角解析旋转再按 f32 提升,与逐次 f32 累乘差在 1 ULP 内。
fn analytic_ray(i: usize) -> [f32; 2] {
    let a = (K_GOLDEN_ANGLE as f64) * (i as f64);
    [a.cos() as f32, a.sin() as f32]
}

#[test]
fn vogel_disc_ray_directions_follow_golden_angle() {
    for &n in &[16usize, 32, 64] {
        let taps = frost_taps(n, [1.0, 1.0]);
        assert_eq!(taps.len(), n);
        let seq = agsl_ray_sequence(n);
        for i in 0..n {
            // 抽头 = ray × reach × spread(reach=1 时乘 1 精确),f32 运算序锁定到位。
            let spread = ((i as f32 + 0.5) / n as f32).sqrt();
            let want = [seq[i][0] * 1.0 * spread, seq[i][1] * 1.0 * spread];
            assert_eq!(taps[i], want, "tap {i}/{n} mismatch");
        }
    }
}

#[test]
fn vogel_disc_spread_is_sqrt_half_step_vogel_radius() {
    let taps = frost_taps(64, [2.0, 2.0]);
    for (i, t) in taps.iter().enumerate() {
        let spread = (((i as f32) + 0.5) / 64.0).sqrt();
        let r = (t[0] * t[0] + t[1] * t[1]).sqrt();
        let expected = 2.0f32 * spread;
        // ray 由 f32 复数旋转累乘,|ray| 每步漂 ~1 ULP;64 步累积界 64×eps(相对)。
        assert!(
            (r - expected).abs() <= 64.0 * f32::EPSILON * expected.max(1.0),
            "tap {i} radius {r} != {expected}"
        );
    }
    // 首末半径显式锁(Vogel 半开区间 (i+0.5)/N)。
    let r0 = (taps[0][0].powi(2) + taps[0][1].powi(2)).sqrt();
    let r63 = (taps[63][0].powi(2) + taps[63][1].powi(2)).sqrt();
    assert!((r0 - 2.0 * (0.5f32 / 64.0).sqrt()).abs() < 1e-6);
    // r63 经 63 步 f32 复数旋转,漂移界与主循环一致(64×eps 相对)。
    assert!((r63 - 2.0 * (63.5f32 / 64.0).sqrt()).abs() <= 64.0 * f32::EPSILON * 2.0);
}

#[test]
fn vogel_direction_tracks_analytic_golden_angle_within_ulp_accumulation() {
    // 解析锚:递推累乘的 f32 漂移有界(64 步),每步方向与 f64 解析值夹角极小。
    let taps = frost_taps(64, [1.0, 1.0]);
    for (i, tap) in taps[..64].iter().enumerate() {
        let want = analytic_ray(i);
        // taps 含 spread 半径缩放,先归一化再与解析单位方向点积。
        let len = (tap[0] * tap[0] + tap[1] * tap[1]).sqrt();
        let dot = (tap[0] * want[0] + tap[1] * want[1]) / len;
        assert!(
            dot > 1.0 - 1e-5,
            "tap {i} drifted from analytic golden angle: dot={dot}"
        );
    }
}

#[test]
fn frost_disc_weight_decay_matches_agsl() {
    // decay=exp(−falloff/N),weight0=sqrt(decay),几何级数。
    // 权重序列只依赖 falloff/N,由 frost_taps 的 reach=0 退化分支外的独立函数暴露。
    let w = sleepy_glass::shader::reference::frost_weights(16, 4.0);
    let decay = (-4.0f32 / 16.0).exp();
    assert_eq!(w.len(), 16);
    assert_eq!(w[0].to_bits(), decay.sqrt().to_bits());
    let mut acc = decay.sqrt();
    for (i, wi) in w.iter().enumerate().skip(1) {
        acc *= decay;
        assert_eq!(wi.to_bits(), acc.to_bits(), "weight {i}");
    }
}

#[test]
fn rounded_box_distance_known_points() {
    // agsl :331-334。q=abs(p)−half+radius;d=length(max(q,0))+min(max(qx,qy),0)−radius。
    let half = [20.0, 10.0];
    let r = 4.0;
    // 中心:d=−(half−r) 的最小分量−r → min 分支。
    assert_eq!(rounded_box_distance([0.0, 0.0], half, r), -10.0);
    // 面中心外侧:x 面 p=(25,0):q=(9,−6)→d=9−4=5。
    assert_eq!(rounded_box_distance([25.0, 0.0], half, r), 5.0);
    // 面上:p=(20,0):q=(4,−6)→d=4−4=0。
    assert_eq!(rounded_box_distance([20.0, 0.0], half, r), 0.0);
    // 角弧上:p=(16+4/√2,6+4/√2):q=(4/√2,4/√2)→length=4,d=0。
    let d = 4.0f32 / 2.0f32.sqrt();
    assert!(rounded_box_distance([16.0 + d, 6.0 + d], half, r).abs() < 1e-5);
    // 角外 1px:沿 45° 再 +1。
    let e = 5.0f32 / 2.0f32.sqrt();
    let got = rounded_box_distance([16.0 + e, 6.0 + e], half, r);
    assert!((got - 1.0).abs() < 1e-5, "corner outside: {got}");
    // 对称性。
    assert_eq!(
        rounded_box_distance([-25.0, 0.0], half, r),
        rounded_box_distance([25.0, 0.0], half, r)
    );
}

#[test]
fn rounded_box_normal_known_points() {
    // agsl :336-342。面法线取主导轴,角部 normalize(q),符号随象限。
    let half = [20.0, 10.0];
    let r = 4.0;
    assert_eq!(rounded_box_normal([25.0, 0.0], half, r), [1.0, 0.0]);
    assert_eq!(rounded_box_normal([-25.0, 0.0], half, r), [-1.0, 0.0]);
    assert_eq!(rounded_box_normal([0.0, 15.0], half, r), [0.0, 1.0]);
    assert_eq!(rounded_box_normal([0.0, -15.0], half, r), [0.0, -1.0]);
    let d = 1.0f32 / 2.0f32.sqrt();
    let n = rounded_box_normal([16.0 + d, 6.0 + d], half, r);
    assert!(
        (n[0] - d).abs() < 1e-6 && (n[1] - d).abs() < 1e-6,
        "corner normal {n:?}"
    );
    let n = rounded_box_normal([-16.0 - d, -6.0 - d], half, r);
    assert!((n[0] + d).abs() < 1e-6 && (n[1] + d).abs() < 1e-6);
    // 面内中心:q 双负,取 q.x>q.y 轴(agsl 三分支第二支)。
    let n = rounded_box_normal([0.0, 0.0], half, r);
    assert_eq!(n, [0.0, 1.0]); // q=(−16,−6):q.y 大 → y 轴;p.y=0 不取负。
}

#[test]
fn frost_sigma_true_mode_subtracts_held_blur() {
    // agsl :284-292,true sigma 模式(非 HWUI radius)。
    let s = frost_sigma(4.0, [1.0, 1.0], 1.0, FrostMode::TrueSigma);
    assert!((s[0] - (16.0f32 - 1.0).sqrt()).abs() < 1e-6);
    assert!((s[1] - (16.0f32 - 1.0).sqrt()).abs() < 1e-6);
    // held > frost:钳 0。
    let s = frost_sigma(1.0, [1.0, 1.0], 2.0, FrostMode::TrueSigma);
    assert_eq!(s, [0.0, 0.0]);
}

#[test]
fn frost_sigma_hwui_radius_mode_matches_agsl_conversion() {
    // agsl :285-290:sigma 先除 uSample.zw,再 0.57735σ+0.5(>0 时),最后扣 held。
    let s = frost_sigma(4.0, [2.0, 2.0], 0.0, FrostMode::HwuiRadius);
    let pre = 0.57735f32 * 2.0 + 0.5;
    assert!((s[0] - pre).abs() < 1e-6, "{}", s[0]);
    // 零 frost 不加 0.5(条件分支)。
    let s = frost_sigma(0.0, [1.0, 1.0], 0.0, FrostMode::HwuiRadius);
    assert_eq!(s, [0.0, 0.0]);
}

#[test]
fn frost_reach_and_tap_count_tiers() {
    // agsl :292 reach=max(σ−0.5,0)*kFrostReach;:300-306 分档。
    assert_eq!(frost_reach([0.4, 0.4]), [0.0, 0.0]);
    let r = frost_reach([2.0, 3.0]);
    assert!((r[0] - 1.5 * K_FROST_REACH).abs() < 1e-6);
    assert!((r[1] - 2.5 * K_FROST_REACH).abs() < 1e-6);
    assert_eq!(frost_tap_count([2.0, 1.0]), 16);
    assert_eq!(frost_tap_count([2.0, 2.0]), 16);
    assert_eq!(frost_tap_count([2.5, 1.0]), 32);
    assert_eq!(frost_tap_count([3.5, 3.5]), 32);
    assert_eq!(frost_tap_count([3.5000005, 1.0]), 64);
    assert_eq!(frost_tap_count([8.0, 8.0]), 64);
}

#[test]
fn frost_falloff_is_half_ratio_product() {
    // agsl :296-297 ratio=reach/σ,falloff=0.5*ratio.x*ratio.y。
    let f = sleepy_glass::shader::reference::frost_falloff([2.0, 4.0], frost_reach([2.0, 4.0]));
    let rx = 1.5f32 * K_FROST_REACH / 2.0;
    let ry = 3.5f32 * K_FROST_REACH / 4.0;
    assert!((f - 0.5 * rx * ry).abs() < 1e-5);
}

#[test]
fn sample_behind_offsets_are_four_diagonal_taps() {
    // agsl :324-328 spread=(w,−w),四点 (w,w)/(−w,−w)/(w,−w)/(−w,w) 各 0.25。
    let pts = sleepy_glass::shader::reference::sample_behind_offsets(3.0);
    assert_eq!(pts, [[3.0, 3.0], [-3.0, -3.0], [3.0, -3.0], [-3.0, 3.0]]);
}
