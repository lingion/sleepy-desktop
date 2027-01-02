//! render-1 义务1: 磁吸浮卡 peek 外缘直角内缘圆角左右取侧。
//! 真源: float_drag.rs:132 「外缘侧直角、内缘侧圆角 16×scale, 左右取哪侧归渲染层」;
//! 基线 EdgePeek.kt:86-90: onLeft(dir<0) → topStart/bottomStart=0,
//! topEnd/bottomEnd=16×scale; 右侧镜像。

use sleepy_app::render::peek::{peek_corner_radii, PeekCorners};

#[test]
fn left_peek_rounds_inner_right_edge() {
    let c = peek_corner_radii(-1, 1.0);
    assert_eq!(
        c,
        PeekCorners {
            top_left: 0.0,
            top_right: 16.0,
            bottom_right: 16.0,
            bottom_left: 0.0
        }
    );
}

#[test]
fn right_peek_rounds_inner_left_edge() {
    let c = peek_corner_radii(1, 1.0);
    assert_eq!(
        c,
        PeekCorners {
            top_left: 16.0,
            top_right: 0.0,
            bottom_right: 0.0,
            bottom_left: 16.0
        }
    );
}

#[test]
fn corner_radius_scales_with_content_scale() {
    let c = peek_corner_radii(-1, 0.75);
    assert_eq!(c.top_right, 12.0);
    assert_eq!(c.bottom_right, 12.0);
    let c = peek_corner_radii(1, 1.25);
    assert_eq!(c.top_left, 20.0);
    assert_eq!(c.bottom_left, 20.0);
}

#[test]
fn zero_direction_falls_to_right_side_like_origin_x() {
    // float_edge_peek_origin_x: dir<0 → 0 else 1; dir==0 与右侧同分支。
    assert_eq!(peek_corner_radii(0, 1.0), peek_corner_radii(1, 1.0));
}
