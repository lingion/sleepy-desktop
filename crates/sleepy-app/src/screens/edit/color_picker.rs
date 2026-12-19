//! 课程编辑批修复轮 1: ColorPickerDialog 模型面直译
//! (b356e2349 ui/component/ColorPickerDialog.kt:54-152)。
//! HSV 三态 + 幽灵基线(打开时刻色相, 弹窗重建即重算) + #%08X ARGB 确认流。
//! SV 面板/色相滑条的像素绘制归 render/edit_paint.rs(消费本模型);
//! HSV 换算消费 theme::custom::CustomSchemeDeriver 单点(禁第二份)。

use egui::Color32;

use crate::theme::custom::CustomSchemeDeriver;

/// ColorPickerDialog 状态(:62-77)。
#[derive(Debug, Clone)]
pub struct ColorPickerState {
    pub hue: f32,
    pub saturation: f32,
    pub value: f32,
    /// 幽灵基线 = 打开弹窗时刻色相(:71-72), 不随拖动更新。
    pub hue_baseline: f32,
}

fn channels(c: Color32) -> (f32, f32, f32) {
    (
        c.r() as f32 / 255.0,
        c.g() as f32 / 255.0,
        c.b() as f32 / 255.0,
    )
}

impl ColorPickerState {
    /// initialHex 解析(:63-69): 失败回落 0xFF6750A4。
    pub fn new(initial_hex: &str) -> Self {
        let rgb = CustomSchemeDeriver::parse_hex(initial_hex)
            .unwrap_or(Color32::from_rgb(0x67, 0x50, 0xA4));
        let (r, g, b) = channels(rgb);
        let (h, s, v) = CustomSchemeDeriver::rgb_to_hsv(r, g, b);
        Self {
            hue: h,
            saturation: s,
            value: v,
            hue_baseline: h,
        }
    }

    /// currentHex(:77): HSVToColor → "#%08X"(alpha 恒 FF)。
    pub fn current_hex(&self) -> String {
        let c = CustomSchemeDeriver::hsv_to_color(self.hue, self.saturation, self.value);
        format!("#FF{:02X}{:02X}{:02X}", c.r(), c.g(), c.b())
    }

    pub fn current_color(&self) -> Color32 {
        CustomSchemeDeriver::hsv_to_color(self.hue, self.saturation, self.value)
    }

    /// HueSlider onHueChange(:122-124)。
    pub fn set_hue(&mut self, hue: f32) {
        self.hue = CustomSchemeDeriver::normalize_hue(hue as f64);
    }

    /// SVPanel onSVChange(:160-163)。
    pub fn set_sv(&mut self, saturation: f32, value: f32) {
        self.saturation = saturation.clamp(0.0, 1.0);
        self.value = value.clamp(0.0, 1.0);
    }

    /// 色相幽灵可见判据(整数度档 epsilon=0.5, 与仓库滑杆幽灵口径同族)。
    pub fn ghost_visible(&self) -> bool {
        (self.hue - self.hue_baseline).abs() > 0.5
    }
}
