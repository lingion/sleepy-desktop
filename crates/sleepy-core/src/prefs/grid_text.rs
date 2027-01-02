//! 网格卡片文字与节次栏尺寸的偏好类型 (grid-text)。
//! 安卓源: app/src/main/java/com/lingion/sleepy/util/GridCardTextSpec.kt 与 AppPrefs.kt 的网格卡片文字段 (v1.1.3, 6def7b5)。
//! 夹紧规则对齐 AppPrefs.kt 的 coerced: 字号 0.7 到 1.6, 行数按段落量程, 位置 0 到 1。
//! 非有限浮点 (NaN、无穷) 回落为该项默认值。

pub const GRID_CARD_TEXT_SCALE_MIN: f32 = 0.7;
pub const GRID_CARD_TEXT_SCALE_MAX: f32 = 1.6;
pub const GRID_NAME_LINES_MIN: i32 = 1;
pub const GRID_NAME_LINES_MAX: i32 = 10;
pub const GRID_SUB_LINES_MIN: i32 = 1;
pub const GRID_SUB_LINES_MAX: i32 = 6;
pub const PERIOD_HEADER_SIZE_MIN: f32 = 0.7;
pub const PERIOD_HEADER_SIZE_MAX: f32 = 1.5;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GridTextSpec {
    pub scale: f32,
    pub max_lines: i32,
    pub x: f32,
    pub y: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GridCardTextSpec {
    pub name: GridTextSpec,
    pub sub: GridTextSpec,
}

const NAME_DEFAULT: GridTextSpec = GridTextSpec {
    scale: 1.0,
    max_lines: 6,
    x: 0.5,
    y: 0.5,
};

const SUB_DEFAULT: GridTextSpec = GridTextSpec {
    scale: 1.0,
    max_lines: 2,
    x: 0.5,
    y: 1.0,
};

impl Default for GridCardTextSpec {
    fn default() -> Self {
        Self {
            name: NAME_DEFAULT,
            sub: SUB_DEFAULT,
        }
    }
}

impl GridCardTextSpec {
    pub fn clamped(&self) -> Self {
        Self {
            name: clamp_text(
                self.name,
                NAME_DEFAULT,
                GRID_NAME_LINES_MIN,
                GRID_NAME_LINES_MAX,
            ),
            sub: clamp_text(
                self.sub,
                SUB_DEFAULT,
                GRID_SUB_LINES_MIN,
                GRID_SUB_LINES_MAX,
            ),
        }
    }
}

pub fn clamp_period_header_scale(value: f32) -> f32 {
    finite_or(value, 1.0).clamp(PERIOD_HEADER_SIZE_MIN, PERIOD_HEADER_SIZE_MAX)
}

fn finite_or(value: f32, default: f32) -> f32 {
    if value.is_finite() {
        value
    } else {
        default
    }
}

fn clamp_text(
    spec: GridTextSpec,
    default: GridTextSpec,
    lines_min: i32,
    lines_max: i32,
) -> GridTextSpec {
    GridTextSpec {
        scale: finite_or(spec.scale, default.scale)
            .clamp(GRID_CARD_TEXT_SCALE_MIN, GRID_CARD_TEXT_SCALE_MAX),
        max_lines: spec.max_lines.clamp(lines_min, lines_max),
        x: finite_or(spec.x, default.x).clamp(0.0, 1.0),
        y: finite_or(spec.y, default.y).clamp(0.0, 1.0),
    }
}
