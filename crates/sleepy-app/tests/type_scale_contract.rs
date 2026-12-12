//! M3 十五档字阶契约锁 (task app-font P0-2)。
//! 源: 冻结参照树 b356e2349 Theme.kt:241-332 SleepyTypography。
//! 锁的不变量: 每档 size_pt/line_height_pt/tracking_pt 与 Compose sp 值
//! 1:1 f32 位相等, weight→family 映射 (Normal→Proportional,
//! Medium→Name("NotoSansSC-Medium"))。任何一档数值漂移即红。

use egui::{FontFamily, FontId};
use sleepy_app::theme::type_scale::{line_height, text_format, TypeToken};

/// (token, size_pt, line_height_pt, tracking_pt, 是否 Medium)
const TABLE: [(TypeToken, f32, f32, f32, bool); 15] = [
    (TypeToken::DisplayLarge, 57.0, 64.0, -0.25, false),
    (TypeToken::DisplayMedium, 45.0, 52.0, 0.0, false),
    (TypeToken::DisplaySmall, 36.0, 44.0, 0.0, false),
    (TypeToken::HeadlineLarge, 32.0, 40.0, 0.0, false),
    (TypeToken::HeadlineMedium, 28.0, 36.0, 0.0, false),
    (TypeToken::HeadlineSmall, 24.0, 32.0, 0.0, false),
    (TypeToken::TitleLarge, 22.0, 28.0, 0.0, false),
    (TypeToken::TitleMedium, 16.0, 24.0, 0.15, true),
    (TypeToken::TitleSmall, 14.0, 20.0, 0.1, true),
    (TypeToken::BodyLarge, 16.0, 24.0, 0.5, false),
    (TypeToken::BodyMedium, 14.0, 20.0, 0.25, false),
    (TypeToken::BodySmall, 12.0, 16.0, 0.4, false),
    (TypeToken::LabelLarge, 14.0, 20.0, 0.1, true),
    (TypeToken::LabelMedium, 12.0, 16.0, 0.5, true),
    (TypeToken::LabelSmall, 11.0, 16.0, 0.5, true),
];

#[test]
fn every_token_size_matches_compose_sp_1to1() {
    for (token, size, _, _, _) in TABLE {
        let format = text_format(token);
        assert_eq!(
            format.font_id.size.to_bits(),
            size.to_bits(),
            "{token:?} size_pt 应 {size}"
        );
    }
}

#[test]
fn every_token_line_height_matches_compose_sp_1to1() {
    for (token, _, line, _, _) in TABLE {
        assert_eq!(
            line_height(token).to_bits(),
            line.to_bits(),
            "{token:?} line_height_pt 应 {line}"
        );
        assert_eq!(
            text_format(token).line_height.map(f32::to_bits),
            Some(line.to_bits()),
            "{token:?} TextFormat.line_height 应 Some({line})"
        );
    }
}

#[test]
fn every_token_tracking_matches_compose_sp_1to1() {
    for (token, _, _, tracking, _) in TABLE {
        assert_eq!(
            text_format(token).extra_letter_spacing.to_bits(),
            tracking.to_bits(),
            "{token:?} extra_letter_spacing 应 {tracking}"
        );
    }
}

#[test]
fn weight_maps_to_font_family() {
    for (token, size, _, _, medium) in TABLE {
        let expected_family = if medium {
            FontFamily::Name("NotoSansSC-Medium".into())
        } else {
            FontFamily::Proportional
        };
        assert_eq!(
            text_format(token).font_id,
            FontId::new(size, expected_family),
            "{token:?} weight→family 映射错误"
        );
    }
}

#[test]
fn fifteen_distinct_tokens() {
    let tokens: std::collections::BTreeSet<_> = TABLE.iter().map(|(t, ..)| *t).collect();
    assert_eq!(tokens.len(), 15);
}
