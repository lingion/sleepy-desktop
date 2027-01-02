//! 网格卡片文字的几何 (grid-text)。
//! 安卓源: app/src/main/java/com/lingion/sleepy/ui/component/GridCardText.kt 的 GridCardTextLayout (v1.1.3, 6def7b5)。
//! 单位为逻辑点，绘制时不取整。

use egui::Align;

const GUARANTEED_SUB_LINES: i32 = 2;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tops {
    pub name: f32,
    pub sub: f32,
}

pub fn sub_max_height(
    height: f32,
    max_lines: i32,
    name_line_height: f32,
    sub_line_height: f32,
) -> f32 {
    if max_lines <= GUARANTEED_SUB_LINES {
        return height;
    }
    let leaving_name = height - name_line_height;
    let guaranteed = sub_line_height * GUARANTEED_SUB_LINES as f32;
    leaving_name.max(guaranteed).clamp(0.0, height)
}

pub fn tops(height: f32, name_height: f32, sub_height: f32, name_y: f32, sub_y: f32) -> Tops {
    let slack = (height - name_height - sub_height).max(0.0);
    let name_offset = slack * name_y;
    let sub_offset = slack * sub_y;
    if sub_y >= name_y {
        Tops {
            name: name_offset,
            sub: sub_offset + name_height,
        }
    } else {
        Tops {
            name: name_offset + sub_height,
            sub: sub_offset,
        }
    }
}

pub fn line_left(width: f32, ink_width: f32, line_width: f32, x: f32) -> f32 {
    if x == 0.5 {
        return (width - line_width) / 2.0;
    }
    let block_left = (width - ink_width.min(width)) * x;
    let inside = match align(x) {
        Align::Min => 0.0,
        Align::Center => (ink_width - line_width) / 2.0,
        Align::Max => ink_width - line_width,
    };
    block_left + inside
}

pub fn align(x: f32) -> Align {
    if x < 0.25 {
        Align::Min
    } else if x > 0.75 {
        Align::Max
    } else {
        Align::Center
    }
}
