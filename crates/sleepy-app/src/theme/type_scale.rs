//! M3 十五档字阶与四档扩展字号 (task app-font P0-2),与 Android v1.1.0 SleepyTypography
//! 1:1(冻结参照树 b356e2349 `ui/theme/Theme.kt:241-360`)。
//!
//! sp→pt 按 1:1 数值换算,桌面不引入 Compose 的系统字体缩放系数。
//! API 依据 vendored epaint 0.38.0 `text/text_layout_types.rs`:
//! - `FontId { size, family }`(无 weight 轴,Medium 显式选 Name 族);
//! - `TextFormat.extra_letter_spacing` 单位 points,对应 Compose letterSpacing;
//! - `TextFormat.line_height: Option<f32>` 即两行 baseline 间距,
//!   对应 Compose lineHeight;`line_height(token)` 另供布局层按行高排布。

use egui::{FontFamily, FontId, TextFormat};

use super::fonts::medium_family;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TypeToken {
    DisplayLarge,
    DisplayMedium,
    DisplaySmall,
    HeadlineLarge,
    HeadlineMedium,
    HeadlineSmall,
    TitleLarge,
    TitleMedium,
    TitleSmall,
    BodyLarge,
    BodyMedium,
    BodySmall,
    LabelLarge,
    LabelMedium,
    LabelSmall,
    Micro,
    SmallMeta,
    DayLabel,
    SectionHead,
}

/// (size_pt, line_height_pt, letter_spacing_pt, medium),逐档对 M3 baseline。
const fn spec(token: TypeToken) -> (f32, f32, f32, bool) {
    match token {
        TypeToken::DisplayLarge => (57.0, 64.0, -0.25, false),
        TypeToken::DisplayMedium => (45.0, 52.0, 0.0, false),
        TypeToken::DisplaySmall => (36.0, 44.0, 0.0, false),
        TypeToken::HeadlineLarge => (32.0, 40.0, 0.0, false),
        TypeToken::HeadlineMedium => (28.0, 36.0, 0.0, false),
        TypeToken::HeadlineSmall => (24.0, 32.0, 0.0, false),
        TypeToken::TitleLarge => (22.0, 28.0, 0.0, false),
        TypeToken::TitleMedium => (16.0, 24.0, 0.15, true),
        TypeToken::TitleSmall => (14.0, 20.0, 0.1, true),
        TypeToken::BodyLarge => (16.0, 24.0, 0.5, false),
        TypeToken::BodyMedium => (14.0, 20.0, 0.25, false),
        TypeToken::BodySmall => (12.0, 16.0, 0.4, false),
        TypeToken::LabelLarge => (14.0, 20.0, 0.1, true),
        TypeToken::LabelMedium => (12.0, 16.0, 0.5, true),
        TypeToken::LabelSmall => (11.0, 16.0, 0.5, true),
        // SleepyTextStyle。桌面将 DayLabel 的 SemiBold 映射到已有的 Medium 字族。
        TypeToken::Micro => (9.0, 11.0, 0.0, false),
        TypeToken::SmallMeta => (10.0, 14.0, 0.0, false),
        TypeToken::DayLabel => (13.0, 18.0, 0.0, true),
        TypeToken::SectionHead => (15.0, 22.0, 0.0, true),
    }
}

/// weight→family: Normal 走 Proportional 链(NotoSansSC 首选),
/// Medium 显式选 NotoSansSC-Medium 族。
pub fn text_format(token: TypeToken) -> TextFormat {
    let (size, line, tracking, medium) = spec(token);
    TextFormat {
        font_id: FontId::new(
            size,
            if medium {
                medium_family()
            } else {
                FontFamily::Proportional
            },
        ),
        extra_letter_spacing: tracking,
        line_height: Some(line),
        ..Default::default()
    }
}

/// 行高(pt),供布局层按 Compose lineHeight 语义控制 row height。
pub fn line_height(token: TypeToken) -> f32 {
    spec(token).1
}

/// 只取字号，供自行计算基线和字重的小组件使用。
pub const fn font_size(token: TypeToken) -> f32 {
    spec(token).0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extended_styles_match_android() {
        for (token, size, line, family) in [
            (TypeToken::Micro, 9.0, 11.0, FontFamily::Proportional),
            (TypeToken::SmallMeta, 10.0, 14.0, FontFamily::Proportional),
            (TypeToken::DayLabel, 13.0, 18.0, medium_family()),
            (TypeToken::SectionHead, 15.0, 22.0, medium_family()),
        ] {
            let format = text_format(token);
            assert_eq!(font_size(token), size);
            assert_eq!(format.font_id, FontId::new(size, family));
            assert_eq!(line_height(token), line);
            assert_eq!(format.line_height, Some(line));
            assert_eq!(format.extra_letter_spacing, 0.0);
        }
    }
}
