//! 契约测试: 教务登录页玻璃抓取条弹簧消费层(批四)。
//! 真源: `JwImportGlassChrome.kt:232-236`(liftScale)、`:414-418`(expandProgress),
//! 基线 b356e2349f2faa35fb760a9d76a66e573ba207dc。

use sleepy_app::render::jw_glass_motion_host::{
    lift_spring_description, toolbar_spring_description, JwGlassLiftMotion, JwGlassToolbarMotion,
};

#[test]
fn lift_spring_description_matches_android() {
    let sp = lift_spring_description();
    assert_eq!(sp.mass, 1.0);
    assert_eq!(sp.stiffness, 420.0);
    let expected = 0.72 * 2.0 * (420.0_f64).sqrt();
    assert!((sp.damping - expected).abs() < 1e-9);
}

#[test]
fn toolbar_spring_description_matches_android() {
    let sp = toolbar_spring_description();
    assert_eq!(sp.mass, 1.0);
    assert_eq!(sp.stiffness, 380.0);
    let expected = 0.68 * 2.0 * (380.0_f64).sqrt();
    assert!((sp.damping - expected).abs() < 1e-9);
}

#[test]
fn lift_motion_converges_under_fixed_frame_sequence() {
    let mut m = JwGlassLiftMotion::new();
    for _ in 0..600 {
        m.advance(true, 1.0 / 60.0);
    }
    assert!((m.value() - 1.08).abs() < 1e-3);
    for _ in 0..600 {
        m.advance(false, 1.0 / 60.0);
    }
    assert!((m.value() - 1.0).abs() < 1e-3);
}

#[test]
fn lift_motion_does_not_snap_on_mid_flight_reversal() {
    let mut m = JwGlassLiftMotion::new();
    for _ in 0..4 {
        m.advance(true, 1.0 / 60.0);
    }
    let before = m.value();
    assert!(before > 1.0 && before < 1.08);
    m.advance(false, 0.0);
    assert_eq!(m.value(), before);
}

#[test]
fn toolbar_motion_converges_under_fixed_frame_sequence() {
    let mut m = JwGlassToolbarMotion::new();
    for _ in 0..600 {
        m.advance(false, 1.0 / 60.0);
    }
    assert!((m.value() - 1.0).abs() < 1e-3);
    for _ in 0..600 {
        m.advance(true, 1.0 / 60.0);
    }
    assert!((m.value() - 0.0).abs() < 1e-3);
}

#[test]
fn toolbar_motion_does_not_snap_on_mid_flight_reversal() {
    let mut m = JwGlassToolbarMotion::new();
    for _ in 0..4 {
        m.advance(false, 1.0 / 60.0);
    }
    let before = m.value();
    assert!(before > 0.0 && before < 1.0);
    m.advance(true, 0.0);
    assert_eq!(m.value(), before);
}
