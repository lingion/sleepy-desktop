//! 网格卡片文字的几何 (grid-text)。
//! 安卓源: app/src/main/java/com/lingion/sleepy/ui/component/GridCardText.kt 的 GridCardTextLayout (v1.1.3, 6def7b5)。
//! 单位 i32 像素, 比例 f32; roundToInt 按 (x + 0.5).floor() 折算。

use egui::Align;

const GUARANTEED_SUB_LINES: i32 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tops {
    pub name: i32,
    pub sub: i32,
}

fn round_to_int(value: f32) -> i32 {
    (value + 0.5).floor() as i32
}

pub fn sub_max_height(
    height: i32,
    max_lines: i32,
    name_line_height: f32,
    sub_line_height: f32,
) -> i32 {
    if max_lines <= GUARANTEED_SUB_LINES {
        return height;
    }
    let leaving_name = height - name_line_height.ceil() as i32;
    let guaranteed = sub_line_height.ceil() as i32 * GUARANTEED_SUB_LINES;
    leaving_name.max(guaranteed).clamp(0, height)
}

pub fn tops(height: i32, name_height: i32, sub_height: i32, name_y: f32, sub_y: f32) -> Tops {
    let slack = (height - name_height - sub_height).max(0);
    let name_offset = round_to_int(slack as f32 * name_y);
    let sub_offset = round_to_int(slack as f32 * sub_y);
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

pub fn left(width: i32, box_width: i32, ink_left: f32, ink_right: f32, x: f32) -> i32 {
    if x == 0.5 {
        return round_to_int((width - box_width) as f32 * 0.5);
    }
    let ink_width = (ink_right - ink_left).clamp(0.0, width as f32);
    round_to_int((width as f32 - ink_width) * x - ink_left)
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
