//! M3 形状 tokens (task app-font P0-2),与 Android v1.1.0 SleepyShapes 1:1
//! (冻结参照树 b356e2349 `ui/theme/Theme.kt:340-347`)。
//! dp→pt 按 1:1 数值换算;none=0 未设 token,与 Compose Shapes 一致。

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ShapeToken {
    ExtraSmall,
    Small,
    Medium,
    Large,
    ExtraLarge,
}

/// 圆角半径(pt)。extraLarge=28 为官方 M3 值(dialog/bottom sheet)。
pub fn corner_radius(token: ShapeToken) -> f32 {
    match token {
        ShapeToken::ExtraSmall => 4.0,
        ShapeToken::Small => 8.0,
        ShapeToken::Medium => 12.0,
        ShapeToken::Large => 16.0,
        ShapeToken::ExtraLarge => 28.0,
    }
}
