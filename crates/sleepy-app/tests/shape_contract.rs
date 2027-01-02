//! M3 形状 tokens 契约锁 (task app-font P0-2)。
//! 源: 冻结参照树 b356e2349 Theme.kt:340-347 SleepyShapes。
//! 锁的不变量: 五档圆角半径 dp→pt 1:1 (4/8/12/16/28)。任何漂移即红。

use sleepy_app::theme::shape::{corner_radius, ShapeToken};

#[test]
fn five_shape_radii_match_compose_dp_1to1() {
    let table = [
        (ShapeToken::ExtraSmall, 4.0_f32),
        (ShapeToken::Small, 8.0),
        (ShapeToken::Medium, 12.0),
        (ShapeToken::Large, 16.0),
        (ShapeToken::ExtraLarge, 28.0),
    ];
    for (token, radius) in table {
        assert_eq!(
            corner_radius(token).to_bits(),
            radius.to_bits(),
            "{token:?} 半径应 {radius}"
        );
    }
}

#[test]
fn five_distinct_tokens() {
    let tokens: std::collections::BTreeSet<_> = [
        ShapeToken::ExtraSmall,
        ShapeToken::Small,
        ShapeToken::Medium,
        ShapeToken::Large,
        ShapeToken::ExtraLarge,
    ]
    .into_iter()
    .collect();
    assert_eq!(tokens.len(), 5);
}
