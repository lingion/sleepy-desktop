//! 材质工厂契约锁(对安卓 v1.1.0 基线 b356e2349,LiquidGlassStyle.kt)。
//!
//! 移植源测试: app/src/test/.../LiquidGlassStyleReferenceTest.kt 中
//! 非休眠用例逐条移植;休眠分支(DockToneResponse/brightRim/darkLowTone/
//! dockBaseRimCubicShoulderBlend)按 brief 不移植,对应用例列入报告 dormant 清单。
//!
//! 锁的不变量: 默认值(:147-155)、九个工厂 + rim 工厂 + standard 降级
//! 逐值;scale/lerp 的字段保留语义(哪些随 t 缩放、哪些保持剖面)。

use sleepy_glass::material::{
    Color, ColorScheme, DispersionProfile, FrostBand, LiquidGlassGlow, LiquidGlassRim,
    LiquidGlassStyle, RefractionShoulder,
};

fn close(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() < 1e-12,
        "actual={actual} expected={expected}"
    );
}

fn scheme_dark() -> ColorScheme {
    // LiquidGlassStyleReferenceTest.kt:15-18 的刻意区分色
    ColorScheme {
        surface_container_highest: Color::from_argb(0xFF445566),
    }
}

fn scheme_light() -> ColorScheme {
    ColorScheme {
        surface_container_highest: Color::from_argb(0xFFE6E0E9),
    }
}

fn all_factories(dark: bool) -> Vec<LiquidGlassStyle> {
    let s = if dark { scheme_dark() } else { scheme_light() };
    vec![
        LiquidGlassStyle::regular(&s, dark),
        LiquidGlassStyle::pill(&s, dark),
        LiquidGlassStyle::menu(&s, dark),
        LiquidGlassStyle::alert(&s, dark),
        LiquidGlassStyle::sheet(dark),
        LiquidGlassStyle::tinted(&s, Color::from_argb(0xFFFF0000), dark),
        LiquidGlassStyle::lens(&s, dark),
        LiquidGlassStyle::control_lens(&s, dark),
        LiquidGlassStyle::slider_lens(dark),
        LiquidGlassStyle::range_slider_lens(dark),
        LiquidGlassStyle::lens_content(&s, dark),
        LiquidGlassStyle::control_lens_content(&s, dark),
    ]
}

// ---------------------------------------------------------------------
// 默认值(LiquidGlassStyle.kt:143-191)
// ---------------------------------------------------------------------

#[test]
fn defaults_match_kotlin_constructor() {
    let s = LiquidGlassStyle::new(Color::from_argb(0xFFFFFFFF));
    close(s.contrast, 0.0); // :146
    close(s.blur, 2.5); // :147
    close(s.haze, 0.0); // :149
    close(s.haze_blur, 0.0); // :150
    close(s.refraction, 60.0); // :152
    close(s.bevel, 20.0); // :153
    close(s.saturation, 1.5); // :154
    close(s.brightness, 1.0); // :155
    close(s.rim, 0.6); // :156
    close(s.rim_width, 1.3); // :157
    close(s.rim_tail, 0.0); // :158
    close(s.rim_focus, 0.0); // :160
    close(s.rim_added, 0.0); // :162
    close(s.end_shade, 0.0); // :163
    close(s.dispersion, 0.0); // :164
    assert!(s.dispersion_profile.is_none()); // :166
    close(s.rim_blur, 0.0); // :167
    close(s.hairline, 0.0); // :168
    assert!(s.hairline_side.is_none()); // :169
    close(s.refraction_limit, 1.0); // :171
    close(s.refraction_profile_power, 1.0); // :176
    assert!(s.refraction_shoulder.is_none()); // :178
    assert!(s.frost_band.is_none()); // :180
    close(s.lateral_refraction_gain, 0.0); // :182
    close(s.edge_frost_width, 0.0); // :184
    close(s.edge_frost_blur, 0.0); // :186
                                   // hairlineSideOrHairline(:193)
    close(s.hairline_side_or_hairline(), 0.0);
    let with_side = LiquidGlassStyle {
        hairline_side: Some(0.75),
        ..s
    };
    close(with_side.hairline_side_or_hairline(), 0.75);
}

// ---------------------------------------------------------------------
// 工厂逐值(LiquidGlassStyle.kt:400-618)
// ---------------------------------------------------------------------

#[test]
fn regular_uses_reference_light_and_dark_surfaces() {
    // LiquidGlassStyleReferenceTest.kt:374-391 + Style.kt:400-426
    let l = LiquidGlassStyle::regular(&scheme_light(), false);
    let d = LiquidGlassStyle::regular(&scheme_dark(), true);
    assert_eq!(l.tint, Color::from_argb(0x8AFDFDFD)); // :415
    assert_eq!(
        d.tint,
        scheme_dark().surface_container_highest.with_alpha(0.62)
    ); // :403
    close(l.contrast, 0.4); // :416
    close(d.contrast, -0.4); // :404
    close(l.saturation, 2.08); // :417
    close(d.saturation, 2.84); // :405
    close(l.hairline, 0.25); // :423
    close(d.hairline, 0.0); // 深色未指定,保持默认
    for it in [&l, &d] {
        close(it.rim, 0.28); // :406,418
        close(it.rim_width, 1.2); // :407,419
        close(it.rim_tail, 0.17); // :408,420
        close(it.rim_focus, 1.0); // :409,421
        close(it.rim_added, 0.38); // :410,422
        close(it.hairline_side_or_hairline(), 0.75); // :411,424
    }
}

#[test]
fn pill_keeps_separate_haze_sampling_and_highest_dark_tint() {
    // LiquidGlassStyleReferenceTest.kt:393-401 + Style.kt:433-456
    let d = LiquidGlassStyle::pill(&scheme_dark(), true);
    let l = LiquidGlassStyle::pill(&scheme_light(), false);
    assert_eq!(
        d.tint,
        scheme_dark().surface_container_highest.with_alpha(0.48)
    ); // :436
    assert_eq!(l.tint, Color::from_argb(0x93F4F4F4)); // :447
    close(d.contrast, -0.4); // :437
    close(l.contrast, 0.4); // :448
    close(d.saturation, 1.925); // :442
    close(l.saturation, 2.1); // :453
    close(d.rim, 0.35); // :443
    close(l.hairline, 0.35); // :454
    for it in [&d, &l] {
        close(it.blur, 0.0); // :438,449
        close(it.haze, 0.72); // :439,450
        close(it.haze_blur, 15.6); // :440,451
        close(it.refraction_limit, 1.5); // :441,452
    }
}

#[test]
fn menu_and_alert_match_neutral_presentation_fits() {
    // Style.kt:464-493
    let md = LiquidGlassStyle::menu(&scheme_dark(), true);
    let ml = LiquidGlassStyle::menu(&scheme_light(), false);
    assert_eq!(md.tint, Color::from_argb(0xFF313131).with_alpha(0.747)); // :467
    assert_eq!(ml.tint, Color::from_argb(0xFFF2F2F2).with_alpha(0.743)); // :475
    close(md.blur, 12.0); // :468
    close(md.saturation, 2.16); // :469
    close(md.brightness, 0.82); // :470
    close(ml.saturation, 1.67); // :477
    close(ml.brightness, 1.07); // :478
    close(md.rim, 0.0); // :471
    close(ml.rim, 0.0); // :479

    let ad = LiquidGlassStyle::alert(&scheme_dark(), true);
    let al = LiquidGlassStyle::alert(&scheme_light(), false);
    assert_eq!(ad.tint, Color::from_argb(0xFF313131).with_alpha(0.556)); // :486
    assert_eq!(al.tint, Color::from_argb(0xFFF2F2F2).with_alpha(0.743)); // :490
    close(ad.blur, 16.0); // :487
    close(ad.brightness, 0.281); // :487
    close(ad.saturation, 1.67); // :487
    close(al.brightness, 0.915); // :491
    close(al.saturation, 1.69); // :491
    close(ad.lateral_refraction_gain, 0.45); // :488
    close(al.lateral_refraction_gain, 0.45); // :492
    close(ad.rim, 0.0);
    close(al.rim, 0.0);
}

#[test]
fn sheet_matches_measured_system_sheet_fit() {
    // Style.kt:500-511
    let d = LiquidGlassStyle::sheet(true);
    let l = LiquidGlassStyle::sheet(false);
    assert_eq!(d.tint, Color::from_argb(0xFF313131).with_alpha(0.59)); // :502
    assert_eq!(l.tint, Color::from_argb(0xFFF2F2F2).with_alpha(0.70)); // :507
    close(d.contrast, -0.09); // :503
    close(l.contrast, 0.05); // :508
    close(d.blur, 12.0); // :503
    close(l.blur, 12.0); // :508
    close(d.brightness, 0.315); // :503
    close(l.brightness, 0.88); // :508
    close(d.saturation, 2.50); // :504
    close(l.saturation, 1.90); // :509
    close(d.rim, 0.0); // :504
    close(l.rim, 0.0); // :509
    close(d.lateral_refraction_gain, 0.45); // :505
    close(l.lateral_refraction_gain, 0.45); // :510
}

#[test]
fn tinted_uses_selected_color_at_reference_alpha() {
    // Style.kt:513-524
    let red = Color::from_argb(0xFFFF0000);
    let d = LiquidGlassStyle::tinted(&scheme_dark(), red, true);
    let l = LiquidGlassStyle::tinted(&scheme_light(), red, false);
    assert_eq!(d.tint, red.with_alpha(0.82)); // :515
    assert_eq!(l.tint, red.with_alpha(0.82));
    close(d.saturation, 1.2); // :516
    close(d.rim, 0.14); // :517
    close(l.rim, 0.2); // :517
    close(d.rim_width, 1.2); // :518
    close(d.rim_tail, 0.17); // :519
    close(d.rim_focus, 1.0); // :520
    close(d.rim_added, 0.38); // :521
    close(d.hairline, 0.0); // :522
    close(l.hairline, 0.34); // :522
    close(d.hairline_side.unwrap(), 0.73); // :523
    close(l.hairline_side.unwrap(), 0.5); // :523
}

#[test]
fn lens_matches_reference_optics_in_both_appearances() {
    // LiquidGlassStyleReferenceTest.kt:425-438 + Style.kt:526-540
    for dark in [false, true] {
        let s = if dark { scheme_dark() } else { scheme_light() };
        let lens = LiquidGlassStyle::lens(&s, dark);
        assert_eq!(lens.tint, Color::TRANSPARENT); // :528
        close(lens.blur, 0.0); // :529
        close(lens.refraction, -4.3); // :530
        close(lens.bevel, 5.5); // :531
        close(lens.saturation, 1.0); // :532
        close(lens.brightness, if dark { 1.33 } else { 1.0 }); // :533
        close(lens.rim, if dark { 0.3 } else { 0.6 }); // :534
        close(lens.rim_width, 1.1); // :535
        close(lens.end_shade, 0.045); // :536
        close(lens.dispersion, 6.5); // :537
        close(lens.rim_blur, 1.5); // :538
        close(lens.hairline, 0.42); // :539
                                    // controlLens 与 lens 同值(:543-544)
        assert_eq!(LiquidGlassStyle::control_lens(&s, dark), lens);
    }
}

#[test]
fn slider_lens_overrides_checkpoint_refraction_and_shoulder() {
    // Style.kt:554-582
    for dark in [false, true] {
        let checkpoint = LiquidGlassStyle::range_slider_lens(dark);
        assert_eq!(checkpoint.tint, Color::from_argb(0x21C5C5C3)); // :562
        close(checkpoint.blur, 0.0); // :563
        close(checkpoint.refraction, 2.15); // :564
        assert_eq!(
            checkpoint.frost_band,
            Some(FrostBand::new(1.5, 7.0, 0.5, 1.1))
        ); // :565
        close(checkpoint.bevel, 5.5); // :566
        close(checkpoint.saturation, 1.0); // :567
        close(checkpoint.brightness, 1.0); // :568
        close(checkpoint.rim, if dark { 0.3 } else { 0.6 }); // :569
        close(checkpoint.rim_width, 1.1); // :570
        close(checkpoint.end_shade, 0.045); // :571
        close(checkpoint.dispersion, 5.0); // :572
        assert_eq!(
            checkpoint.dispersion_profile,
            Some(DispersionProfile::new(6.5))
        ); // :573
        close(checkpoint.rim_blur, 1.5); // :574
        close(checkpoint.hairline, 0.42); // :575

        let slider = LiquidGlassStyle::slider_lens(dark);
        close(slider.refraction, 7.8); // :556
        assert_eq!(
            slider.refraction_shoulder,
            Some(RefractionShoulder::new(7.5))
        ); // :557
           // 其余字段保持 checkpoint
        let restored = LiquidGlassStyle {
            refraction: checkpoint.refraction,
            refraction_shoulder: checkpoint.refraction_shoulder,
            ..slider
        };
        assert_eq!(restored, checkpoint);
    }
}

#[test]
fn content_lens_preserves_reference_dispersion() {
    // LiquidGlassStyleReferenceTest.kt:440-449 + Style.kt:593-604
    for dark in [false, true] {
        let s = if dark { scheme_dark() } else { scheme_light() };
        let lens = LiquidGlassStyle::lens_content(&s, dark);
        assert_eq!(lens.tint, Color::TRANSPARENT); // :595
        close(lens.blur, 0.0); // :596
        close(lens.refraction, 14.0); // :597
        close(lens.bevel, 11.2); // :598
        close(lens.saturation, 1.0); // :599
        close(lens.brightness, if dark { 1.33 } else { 1.0 }); // :600
        close(lens.rim, 0.0); // :601
        close(lens.dispersion, 3.6); // :602
        close(lens.rim_blur, 2.5); // :603
        assert_eq!(LiquidGlassStyle::control_lens_content(&s, dark), lens); // :585-586
    }
}

#[test]
fn standard_quality_collapses_haze_and_dispersion() {
    // Style.kt:610-618
    let style = LiquidGlassStyle {
        haze: 0.5,
        haze_blur: 12.0,
        dispersion: 3.0,
        refraction_profile_power: 2.0,
        ..LiquidGlassStyle::new(Color::from_argb(0xFFFFFFFF))
    };
    let std = LiquidGlassStyle::standard(style);
    close(std.blur, 12.0); // haze>0 → blur=hazeBlur
    close(std.haze, 0.0);
    close(std.haze_blur, 0.0);
    close(std.dispersion, 0.0);
    close(std.refraction_profile_power, 2.0); // standardQualityPreservesAnExplicitProfilePower
                                              // haze==0 且 dispersion==0 时原样返回
    let plain = LiquidGlassStyle::new(Color::from_argb(0xFFFFFFFF));
    assert_eq!(LiquidGlassStyle::standard(plain), plain);
    // 只有 dispersion 时 blur 保持原值
    let disp_only = LiquidGlassStyle {
        dispersion: 3.0,
        ..plain
    };
    close(LiquidGlassStyle::standard(disp_only).blur, 2.5);
}

#[test]
fn control_lens_shadow_matches_flclash_lens_shadows() {
    // Style.kt:589-591。alpha 是 f32(Compose Color),期望值在 f32 空间
    // 构造后比较,f32→f64 的表示误差(0.055f32≈0.0549999997)会假红。
    let shadow = LiquidGlassStyle::control_lens_shadow(false, 1.0);
    close(shadow.radius_dp as f64, 5.0);
    close(shadow.offset_x_dp as f64, 0.0);
    close(shadow.offset_y_dp as f64, 8.0);
    close(shadow.color.a as f64, 0.055f32 as f64);
    let dark = LiquidGlassStyle::control_lens_shadow(true, 1.0);
    close(dark.color.a as f64, (0.055f32 * 3.0) as f64);
    let half = LiquidGlassStyle::control_lens_shadow(false, 0.5);
    close(half.color.a as f64, (0.055f32 * 0.5) as f64);
    // lift 钳制 0..1
    let over = LiquidGlassStyle::control_lens_shadow(false, 2.0);
    close(over.color.a as f64, 0.055f32 as f64);
    let under = LiquidGlassStyle::control_lens_shadow(false, -1.0);
    close(under.color.a as f64, 0.0);
}

// ---------------------------------------------------------------------
// rim 工厂(Style.kt:627-670)
// ---------------------------------------------------------------------

#[test]
fn rim_factories_match_ios27_edge_fits() {
    let sheet = LiquidGlassRim::sheet(); // :653-654
    close(sheet.side, 0.0);
    close(sheet.corner, 0.0);
    close(sheet.flat, 0.0);
    close(sheet.shine, 0.24);
    close(sheet.minimum_shine, 0.10);
    assert!(!sheet.screen_minimum_shine);
    assert!(!sheet.analytic_stroke);

    let ad = LiquidGlassRim::alert(true); // :658
    close(ad.side, 0.75);
    close(ad.corner, 0.1);
    close(ad.flat, 0.03);
    close(ad.shine, 0.22);
    let al = LiquidGlassRim::alert(false); // :660
    close(al.side, 0.35);
    close(al.corner, 0.22);
    close(al.flat, 0.12);
    close(al.shine, 0.16);

    let md = LiquidGlassRim::menu(true); // :665
    close(md.side, 0.27);
    close(md.corner, 0.1);
    close(md.flat, 0.02);
    close(md.shine, 0.22);
    let ml = LiquidGlassRim::menu(false); // :667
    close(ml.side, 0.25);
    close(ml.corner, 0.15);
    close(ml.flat, 0.09);
    close(ml.shine, 0.16);

    // scale(:640-649): 五个强度随 t,布尔保持
    let scaled = ad.scale(0.5);
    close(scaled.side, 0.375);
    close(scaled.corner, 0.05);
    close(scaled.flat, 0.015);
    close(scaled.shine, 0.11);
    close(scaled.minimum_shine, 0.0);
}

#[test]
fn glow_none_matches_flclash_default() {
    // Style.kt:683-685
    let none = LiquidGlassGlow::NONE;
    close(none.center.0 as f64, 0.0);
    close(none.center.1 as f64, 0.0);
    close(none.reach, 1.0);
    close(none.strength, 0.0);
    close(none.wash, 0.0);
}

// ---------------------------------------------------------------------
// scale/lerp 语义(LiquidGlassStyleReferenceTest.kt 非休眠用例)
// ---------------------------------------------------------------------

#[test]
fn narrow_dispersion_keeps_its_support_while_strength_fades() {
    // ReferenceTest.kt:20-29
    let style = LiquidGlassStyle {
        dispersion: 5.0,
        dispersion_profile: Some(DispersionProfile::new(6.5)),
        ..LiquidGlassStyle::new(Color::from_argb(0xFFFFFFFF))
    };
    for amount in [-1.0, 0.0, 0.5, 1.0, 2.0] {
        let actual = style.scale(amount);
        assert_eq!(actual.dispersion_profile, style.dispersion_profile);
        close(actual.dispersion, 5.0 * amount.clamp(0.0, 1.0));
    }
    let other = LiquidGlassStyle {
        dispersion_profile: Some(DispersionProfile::new(8.5)),
        ..style
    };
    assert_eq!(
        LiquidGlassStyle::lerp(&style, &other, 0.5).dispersion_profile,
        Some(DispersionProfile::new(7.5))
    );
}

#[test]
fn entering_and_leaving_an_explicit_dispersion_profile_preserves_support() {
    // ReferenceTest.kt:31-40
    let legacy = LiquidGlassStyle {
        dispersion: 5.0,
        ..LiquidGlassStyle::new(Color::from_argb(0xFFFFFFFF))
    };
    let narrow = LiquidGlassStyle {
        dispersion_profile: Some(DispersionProfile::new(6.5)),
        ..legacy
    };
    for t in [0.0, 1e-6, 0.25, 0.5, 0.999999, 1.0] {
        assert_eq!(
            LiquidGlassStyle::lerp(&legacy, &narrow, t).dispersion_profile,
            Some(DispersionProfile {
                width_dp: 6.5,
                blend: t
            })
        );
        assert_eq!(
            LiquidGlassStyle::lerp(&narrow, &legacy, t).dispersion_profile,
            Some(DispersionProfile {
                width_dp: 6.5,
                blend: 1.0 - t
            })
        );
    }
}

#[test]
fn frost_band_keeps_its_support_and_fades_the_replacement_radius_with_lift() {
    // ReferenceTest.kt:42-52
    let band = FrostBand::new(1.5, 7.0, 0.5, 1.1);
    let legacy = LiquidGlassStyle {
        rim_blur: 1.5,
        ..LiquidGlassStyle::new(Color::from_argb(0xFFFFFFFF))
    };
    let style = LiquidGlassStyle {
        frost_band: Some(band),
        ..legacy
    };
    for t in [0.0, 0.25, 0.5, 1.0] {
        assert_eq!(
            style.scale(t).frost_band,
            Some(FrostBand {
                blur_dp: 1.1 * t,
                ..band
            })
        );
        close(style.scale(t).rim_blur, 1.5 * t);
        assert_eq!(
            LiquidGlassStyle::lerp(&legacy, &style, t).frost_band,
            Some(FrostBand { blend: t, ..band })
        );
        assert_eq!(
            LiquidGlassStyle::lerp(&style, &legacy, t).frost_band,
            Some(FrostBand {
                blend: 1.0 - t,
                ..band
            })
        );
    }
}

#[test]
fn non_slider_factories_retain_their_inherited_dispersion_envelope() {
    // ReferenceTest.kt:54-68
    assert!(LiquidGlassStyle::new(Color::TRANSPARENT)
        .dispersion_profile
        .is_none());
    for dark in [false, true] {
        let s = if dark { scheme_dark() } else { scheme_light() };
        for it in [
            LiquidGlassStyle::regular(&s, dark),
            LiquidGlassStyle::pill(&s, dark),
            LiquidGlassStyle::menu(&s, dark),
            LiquidGlassStyle::alert(&s, dark),
            LiquidGlassStyle::sheet(dark),
            LiquidGlassStyle::tinted(&s, Color::from_argb(0xFFFF0000), dark),
            LiquidGlassStyle::lens(&s, dark),
            LiquidGlassStyle::control_lens(&s, dark),
            LiquidGlassStyle::lens_content(&s, dark),
            LiquidGlassStyle::control_lens_content(&s, dark),
        ] {
            assert!(it.dispersion_profile.is_none());
            assert!(it.frost_band.is_none());
        }
    }
}

#[test]
fn refraction_limit_defaults_preserves_and_interpolates() {
    // ReferenceTest.kt:70-88
    close(
        LiquidGlassStyle::new(Color::TRANSPARENT).refraction_limit,
        1.0,
    );
    let style = LiquidGlassStyle {
        refraction_limit: 2.0,
        ..LiquidGlassStyle::new(Color::from_argb(0xFFFFFFFF))
    };
    for amount in [-1.0, 0.0, 0.5, 1.0, 2.0] {
        close(style.scale(amount).refraction_limit, 2.0);
    }
    let a = LiquidGlassStyle {
        refraction_limit: 1.0,
        ..style
    };
    let b = LiquidGlassStyle {
        refraction_limit: 2.0,
        ..style
    };
    close(LiquidGlassStyle::lerp(&a, &b, 0.0).refraction_limit, 1.0);
    close(LiquidGlassStyle::lerp(&a, &b, 0.25).refraction_limit, 1.25);
    close(LiquidGlassStyle::lerp(&a, &b, 0.5).refraction_limit, 1.5);
    close(LiquidGlassStyle::lerp(&a, &b, 1.0).refraction_limit, 2.0);
}

#[test]
fn refraction_profile_power_defaults_preserves_and_interpolates() {
    // ReferenceTest.kt:90-111
    close(
        LiquidGlassStyle::new(Color::TRANSPARENT).refraction_profile_power,
        1.0,
    );
    let style = LiquidGlassStyle {
        refraction_profile_power: 2.0,
        ..LiquidGlassStyle::new(Color::from_argb(0xFFFFFFFF))
    };
    for amount in [-1.0, 0.0, 0.5, 1.0, 2.0] {
        close(style.scale(amount).refraction_profile_power, 2.0);
    }
    let a = LiquidGlassStyle {
        refraction_limit: 1.5,
        refraction_profile_power: 0.5,
        ..style
    };
    let b = LiquidGlassStyle {
        refraction_profile_power: 2.5,
        ..a
    };
    for (t, power) in [(0.0, 0.5), (0.25, 1.0), (0.5, 1.5), (1.0, 2.5)] {
        let actual = LiquidGlassStyle::lerp(&a, &b, t);
        close(actual.refraction_profile_power, power);
        close(actual.refraction, a.refraction);
        close(actual.refraction_limit, a.refraction_limit);
        close(actual.bevel, a.bevel);
    }
}

#[test]
fn every_factory_retains_the_default_profile_until_calibrated() {
    // ReferenceTest.kt:113-140(去掉休眠 dockToneResponse/dockBaseRim 断言)
    for dark in [false, true] {
        for style in all_factories(dark) {
            close(style.refraction_profile_power, 1.0);
            close(
                LiquidGlassStyle::standard(style).refraction_profile_power,
                1.0,
            );
        }
        let s = if dark { scheme_dark() } else { scheme_light() };
        close(LiquidGlassStyle::pill(&s, dark).refraction_limit, 1.5);
    }
}

#[test]
fn lateral_refraction_is_limited_to_panels_and_keeps_its_shape_while_scaling() {
    // ReferenceTest.kt:142-161
    close(
        LiquidGlassStyle::new(Color::TRANSPARENT).lateral_refraction_gain,
        0.0,
    );
    for dark in [false, true] {
        let s = if dark { scheme_dark() } else { scheme_light() };
        for panel in [
            LiquidGlassStyle::alert(&s, dark),
            LiquidGlassStyle::sheet(dark),
        ] {
            close(panel.lateral_refraction_gain, 0.45);
            for amount in [0.0, 0.5, 1.0] {
                close(panel.scale(amount).lateral_refraction_gain, 0.45);
            }
        }
        for it in [
            LiquidGlassStyle::pill(&s, dark),
            LiquidGlassStyle::menu(&s, dark),
            LiquidGlassStyle::tinted(&s, Color::from_argb(0xFFFF0000), dark),
            LiquidGlassStyle::lens(&s, dark),
            LiquidGlassStyle::control_lens(&s, dark),
        ] {
            close(it.lateral_refraction_gain, 0.0);
        }
    }
    let a = LiquidGlassStyle::new(Color::from_argb(0xFFFFFFFF));
    let b = LiquidGlassStyle {
        lateral_refraction_gain: 0.1,
        ..a
    };
    close(
        LiquidGlassStyle::lerp(&a, &b, 0.25).lateral_refraction_gain,
        0.025,
    );
}

#[test]
fn only_pill_factories_relax_the_positive_refraction_cap() {
    // ReferenceTest.kt:354-372
    for dark in [false, true] {
        let s = if dark { scheme_dark() } else { scheme_light() };
        close(LiquidGlassStyle::pill(&s, dark).refraction_limit, 1.5);
        for it in [
            LiquidGlassStyle::regular(&s, dark),
            LiquidGlassStyle::menu(&s, dark),
            LiquidGlassStyle::alert(&s, dark),
            LiquidGlassStyle::sheet(dark),
            LiquidGlassStyle::tinted(&s, Color::from_argb(0xFFFF0000), dark),
            LiquidGlassStyle::lens(&s, dark),
            LiquidGlassStyle::control_lens(&s, dark),
            LiquidGlassStyle::slider_lens(dark),
            LiquidGlassStyle::range_slider_lens(dark),
            LiquidGlassStyle::lens_content(&s, dark),
            LiquidGlassStyle::control_lens_content(&s, dark),
        ] {
            close(it.refraction_limit, 1.0);
        }
    }
}

#[test]
fn neutral_presentations_do_not_borrow_the_theme_surface_or_selected_color() {
    // ReferenceTest.kt:403-423
    for dark in [false, true] {
        let colors = if dark { scheme_dark() } else { scheme_light() };
        let changed = ColorScheme {
            surface_container_highest: Color::from_argb(0xFF0000FF),
        };
        let menu = LiquidGlassStyle::menu(&colors, dark);
        let alert = LiquidGlassStyle::alert(&colors, dark);
        assert_eq!(menu, LiquidGlassStyle::menu(&changed, dark));
        assert_eq!(alert, LiquidGlassStyle::alert(&changed, dark));
        for it in [&menu, &alert] {
            assert_eq!(it.tint.r, it.tint.g);
            assert_eq!(it.tint.g, it.tint.b);
            close(it.contrast, 0.0);
        }
        assert!(alert.blur > menu.blur);
        assert!(alert.brightness < menu.brightness);
        assert_ne!(
            LiquidGlassStyle {
                blur: alert.blur,
                ..menu
            },
            alert
        );
        let red = Color::from_argb(0xFFFF0000);
        assert_eq!(
            LiquidGlassStyle::tinted(&changed, red, dark).tint,
            red.with_alpha(0.82)
        );
    }
}

#[test]
fn scale_fades_strengths_but_keeps_depth_profiles() {
    // Style.kt:196-230 的字段保留语义
    let style = LiquidGlassStyle {
        blur: 4.0,
        bevel: 20.0,
        saturation: 2.0,
        brightness: 0.8,
        rim: 0.6,
        rim_width: 1.3,
        rim_tail: 0.17,
        rim_focus: 1.0,
        rim_added: 0.38,
        end_shade: 0.045,
        edge_frost_width: 2.0,
        edge_frost_blur: 1.0,
        haze_blur: 15.6,
        ..LiquidGlassStyle::new(Color::from_argb(0x8AFDFDFD))
    };
    let half = style.scale(0.5);
    close(half.blur, 2.0);
    close(half.bevel, 20.0); // 保持
    close(half.saturation, 1.5); // 1+(2-1)*.5
    close(half.brightness, 0.9); // 1+(.8-1)*.5
    close(half.rim, 0.3);
    close(half.rim_width, 1.3); // 保持
    close(half.rim_tail, 0.17); // 保持
    close(half.rim_focus, 1.0); // 保持
    close(half.rim_added, 0.38); // 保持
    close(half.end_shade, 0.0225);
    close(half.edge_frost_width, 2.0); // 保持
    close(half.edge_frost_blur, 0.5);
    close(half.haze_blur, 15.6); // 保持
    close(half.tint.a as f64, (0x8A as f32 / 255.0 * 0.5) as f64);
    // 越界 t 钳制
    assert_eq!(style.scale(-1.0), style.scale(0.0));
    assert_eq!(style.scale(2.0), style.scale(1.0));
}

#[test]
fn lerp_hairline_side_falls_back_to_hairline_on_both_ends() {
    // Style.kt:397: lerp 用 hairlineSideOrHairline,结果恒 Some
    let a = LiquidGlassStyle {
        hairline: 0.25,
        ..LiquidGlassStyle::new(Color::TRANSPARENT)
    };
    let b = LiquidGlassStyle {
        hairline_side: Some(0.75),
        ..a
    };
    let mid = LiquidGlassStyle::lerp(&a, &b, 0.5);
    close(mid.hairline_side.unwrap(), 0.5);
}

#[test]
fn material_styles_round_trip_through_serde() {
    for dark in [false, true] {
        for style in all_factories(dark) {
            let json = serde_json::to_string(&style).unwrap();
            let back: LiquidGlassStyle = serde_json::from_str(&json).unwrap();
            assert_eq!(back, style);
        }
    }
    let rim = LiquidGlassRim::alert(true);
    let back: LiquidGlassRim = serde_json::from_str(&serde_json::to_string(&rim).unwrap()).unwrap();
    assert_eq!(back, rim);
}
