// Copyright 2013 The Flutter Authors. All rights reserved.
// Kotlin adaptation Copyright 2026 The Sleepy Authors.
// Rust port Copyright 2026 The Sleepy Authors.
// Derived from Flutter rounded-superellipse geometry (FLClash GPL-3.0 lineage).
// Source revision: adc901062556672b4138e18a4dc62a4be8f4b3c2.
// 真源: Sleepy Android v1.1.0(基线 b356e2349)
//   libraries/liquid-glass/runtime/.../LiquidGlassSuperellipse.kt(945 行)
//   正圆胶囊门槛: LiquidGlassEffect.kt:230-241
//   内缩上限 kCornerGap: liquid_glass.agsl:195-197
// 许可: FLClash = GPL-3.0; 本仓库同许可(参照树 agsl 头注 1-4 行的写法);
//   Flutter BSD-3-Clause 原文在参照树 assets/third_party/notices/Flutter-BSD-3-Clause.txt。

//! 圆角超椭圆(rounded superellipse)路径构建器,逐行移植 Kotlin 版
//! (其本身逐行移植 Flutter impeller `round_superellipse_param.cc` 与
//! `rounding_radii.cc`)。
//!
//! 精度约定(Kotlin 头注 :33-44):引擎 `Scalar` 是 float,本移植全程 f32;
//! 只有 `R = (a - d - g) * sqrt(2)` 一处因整型字面量保留 f64 中间量;
//! `Vec::distance_squared` 中间量 f64 收敛回 f32。引擎 -O2 的 FMA 缩约用
//! [`f32::mul_add`] 对位(Kotlin 在 API 33+ 用 `Math.fma`,:653-664)。
//! 引擎为溢出半径输出 NaN 坐标,本移植同样不做净化。
//!
//! Kotlin 行号注释一律指基线 b356e2349 blob。

// ---------------------------------------------------------------------
// 常量表(LiquidGlassSuperellipse.kt:48-140)
// ---------------------------------------------------------------------

/// `ComputeNAndXj` 的查表数据(:57-80)。第 0 列为 n,第 1 列为 k_xJ,
/// 其定义是 `1 / (1 - xJ / a)`。11 档,ratio=2.00..5.00。
pub const K_PRECOMPUTED_VARIABLES: [f32; 22] = [
    // ratio=2.00 (:59)
    2.00000000,
    1.132_766_7, // ratio=2.10 (:61)
    2.183_498_1,
    1.203_119_2, // ratio=2.20 (:63)
    2.338_886_7,
    1.286_987_9, // ratio=2.30 (:65)
    2.486_605_6,
    1.363_519_4, // ratio=2.40 (:67)
    2.622_266,
    1.447_179_8, // ratio=2.50 (:69)
    2.751_489_9,
    1.533_858_2, // ratio=3.00 (:71)
    3.362_982_7,
    1.982_882_9, // ratio=3.50 (:73)
    4.086_499,
    2.238_118_4, // ratio=4.00 (:75)
    4.854_811,
    2.475_634_6, // ratio=4.50 (:77)
    5.629_455_6,
    2.729_486, // ratio=5.00 (:79)
    6.430_238,
    2.980_204,
];

const K_MIN_RATIO: f32 = 2.00; // :82
const K_FIRST_STEP_INVERSE: f32 = 10.0; // :83 = 1/0.10
const K_FIRST_MAX_RATIO: f32 = 2.50; // :84
const K_FIRST_NUM_RECORDS: usize = 6; // :85
const K_SECOND_STEP_INVERSE: f32 = 2.0; // :86 = 1/0.50
const K_SECOND_MAX_RATIO: f32 = 5.00; // :87
const K_THIRD_N_SLOPE: f32 = 1.559_599_4; // :88
const K_THIRD_KXJ_SLOPE: f32 = 0.522_807_2; // :89
const K_NUM_RECORDS: usize = 11; // :90

/// `SuperellipseBezierFactors` 的查表数据(:96-125)。
/// 第 0 列为起始切线因子,第 1 列为结束切线因子;n=2..15 共 14 档。
pub const K_BEZIER_FACTORS: [f32; 28] = [
    // n=2.0 (:98)
    0.01339448,
    0.05994973, // n=3.0 (:100)
    0.13664115,
    0.13592082, // n=4.0 (:102)
    0.24545546,
    0.14099516, // n=5.0 (:104)
    0.323_531_5,
    0.128_080_2, // n=6.0 (:106)
    0.39093068,
    0.11726264, // n=7.0 (:108)
    0.448_478,
    0.10808278, // n=8.0 (:110)
    0.49817452,
    0.10026175, // n=9.0 (:112)
    0.54105583,
    0.09344429, // n=10.0 (:114)
    0.578_125_8,
    0.08748984, // n=11.0 (:116)
    0.61050961,
    0.08224722, // n=12.0 (:118)
    0.639_039_9,
    0.07759639, // n=13.0 (:120)
    0.66416338,
    0.073_465_3, // n=14.0 (:122)
    0.686_753_4,
    0.06974996, // n=15.0 (:124)
    0.706_780_3,
    0.06529512,
];

const K_BEZIER_NUM_RECORDS: usize = 14; // :127
const K_BEZIER_STEP: f32 = 1.00; // :128
const K_BEZIER_MIN_N: f32 = 2.00; // :129
const K_BEZIER_MAX_N: f32 = K_BEZIER_MIN_N + (K_BEZIER_NUM_RECORDS as f32 - 1.0) * K_BEZIER_STEP; // :130

/// 曲角中点到边界框最近边的距离系数,等于 `1 - cos(pi/4)`(:135)。
pub const K_GAP_FACTOR: f32 = 0.292_893_23;

/// 引擎 `ScalarNearlyEqual` 的默认容差(:140)。
pub const K_EH_CLOSE_ENOUGH: f32 = 1e-3;

/// 超椭圆角相对圆弧角的最大内缩(半径占比),liquid_glass.agsl:197。
/// 引擎实际到达约 1.8%,0.03 留有余量。
pub const K_CORNER_GAP: f32 = 0.03;

// 查表插值常数的只读访问(契约测试逐值断言用)。
pub fn k_min_ratio() -> f32 {
    K_MIN_RATIO
}
pub fn k_first_step_inverse() -> f32 {
    K_FIRST_STEP_INVERSE
}
pub fn k_first_max_ratio() -> f32 {
    K_FIRST_MAX_RATIO
}
pub fn k_first_num_records() -> usize {
    K_FIRST_NUM_RECORDS
}
pub fn k_second_step_inverse() -> f32 {
    K_SECOND_STEP_INVERSE
}
pub fn k_second_max_ratio() -> f32 {
    K_SECOND_MAX_RATIO
}
pub fn k_third_n_slope() -> f32 {
    K_THIRD_N_SLOPE
}
pub fn k_third_kxj_slope() -> f32 {
    K_THIRD_KXJ_SLOPE
}
pub fn k_num_records() -> usize {
    K_NUM_RECORDS
}
pub fn k_bezier_num_records() -> usize {
    K_BEZIER_NUM_RECORDS
}
pub fn k_bezier_step() -> f32 {
    K_BEZIER_STEP
}
pub fn k_bezier_min_n() -> f32 {
    K_BEZIER_MIN_N
}
pub fn k_bezier_max_n() -> f32 {
    K_BEZIER_MAX_N
}

// ---------------------------------------------------------------------
// 基础几何类型(对应引擎的 TPoint / TSize / TRect / Matrix,:142-364)
// ---------------------------------------------------------------------

/// 对应引擎的 `impeller::Point`(Kotlin `Vec`,:147-202)。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vec {
    pub x: f32,
    pub y: f32,
}

impl Vec {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    pub fn abs(self) -> Self {
        Self::new(self.x.abs(), self.y.abs())
    }

    /// `Point::GetDistanceSquared`:中间量用 double,结果收敛到 float(:169-173)。
    pub fn distance_squared(self, other: Self) -> f32 {
        let dx = (other.x - self.x) as f64;
        let dy = (other.y - self.y) as f64;
        (dx * dx + dy * dy) as f32
    }

    /// `Point::GetLength`(:176)。
    pub fn length(self) -> f32 {
        self.distance_squared(Self::new(0.0, 0.0)).sqrt()
    }

    /// `Point::Normalize`:长度为 0 时返回 {1, 0}(:179-183)。
    pub fn normalize(self) -> Self {
        let length = self.length();
        if length == 0.0 {
            return Self::new(1.0, 0.0);
        }
        Self::new(self.x / length, self.y / length)
    }

    pub fn cross(self, other: Self) -> f32 {
        self.x * other.y - self.y * other.x
    }

    pub fn dot(self, other: Self) -> f32 {
        self.x * other.x + self.y * other.y
    }

    /// `Point::Rotate`:单精度 cosf/sinf(:192-196)。
    pub fn rotate(self, radians: f32) -> Self {
        let cos_a = radians.cos();
        let sin_a = radians.sin();
        Self::new(
            self.x * cos_a - self.y * sin_a,
            self.x * sin_a + self.y * cos_a,
        )
    }

    /// `Point::AngleTo`:atan2(Cross, Dot) 单精度(:201)。
    pub fn angle_to(self, other: Self) -> f32 {
        self.cross(other).atan2(self.dot(other))
    }
}

impl std::ops::Add for Vec {
    type Output = Self;
    fn add(self, o: Self) -> Self {
        Self::new(self.x + o.x, self.y + o.y)
    }
}
impl std::ops::Sub for Vec {
    type Output = Self;
    fn sub(self, o: Self) -> Self {
        Self::new(self.x - o.x, self.y - o.y)
    }
}
impl std::ops::Mul for Vec {
    type Output = Self;
    fn mul(self, o: Self) -> Self {
        Self::new(self.x * o.x, self.y * o.y)
    }
}
impl std::ops::Mul<f32> for Vec {
    type Output = Self;
    fn mul(self, s: f32) -> Self {
        Self::new(self.x * s, self.y * s)
    }
}
impl std::ops::Div for Vec {
    type Output = Self;
    fn div(self, o: Self) -> Self {
        Self::new(self.x / o.x, self.y / o.y)
    }
}
impl std::ops::Div<Size2> for Vec {
    type Output = Self;
    fn div(self, o: Size2) -> Self {
        Self::new(self.x / o.width, self.y / o.height)
    }
}
impl std::ops::Div<f32> for Vec {
    type Output = Self;
    fn div(self, s: f32) -> Self {
        Self::new(self.x / s, self.y / s)
    }
}

/// 对应引擎的 `impeller::Size`(Kotlin `Size2`,:205-234)。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Size2 {
    pub width: f32,
    pub height: f32,
}

impl Size2 {
    pub const fn new(width: f32, height: f32) -> Self {
        Self { width, height }
    }

    pub fn min_dimension(self) -> f32 {
        self.width.min(self.height)
    }

    pub fn abs(self) -> Self {
        Self::new(self.width.abs(), self.height.abs())
    }

    /// dart:ui `Size.inflate`:max(0, dimension + delta)(:224-225)。
    pub fn inflate(self, delta: f32) -> Self {
        Self::new(
            (self.width + delta).max(0.0),
            (self.height + delta).max(0.0),
        )
    }

    /// dart:ui `Size.deflate` = inflate(-delta)(:228)。
    pub fn deflate(self, delta: f32) -> Self {
        self.inflate(-delta)
    }

    /// `Size::IsEmpty`:!(width > 0 && height > 0)(:231)。
    pub fn is_empty(self) -> bool {
        !(self.width > 0.0 && self.height > 0.0)
    }

    pub fn is_finite(self) -> bool {
        self.width.is_finite() && self.height.is_finite()
    }
}

impl std::ops::Mul<f32> for Size2 {
    type Output = Self;
    fn mul(self, s: f32) -> Self {
        Self::new(self.width * s, self.height * s)
    }
}
impl std::ops::Div for Size2 {
    type Output = Self;
    fn div(self, o: Self) -> Self {
        Self::new(self.width / o.width, self.height / o.height)
    }
}
impl std::ops::Div<f32> for Size2 {
    type Output = Self;
    fn div(self, s: f32) -> Self {
        Self::new(self.width / s, self.height / s)
    }
}

/// 对应引擎的 `impeller::Rect`(Kotlin `Rect2`,:237-295)。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect2 {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl Rect2 {
    pub const fn new(left: f32, top: f32, right: f32, bottom: f32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    /// `Rect::IsEmpty`:!(left < right && top < bottom)(:244)。
    pub fn is_empty(self) -> bool {
        !(self.left < self.right && self.top < self.bottom)
    }

    pub fn is_finite(self) -> bool {
        self.left.is_finite()
            && self.top.is_finite()
            && self.right.is_finite()
            && self.bottom.is_finite()
    }

    pub fn width(self) -> f32 {
        self.right - self.left
    }
    pub fn height(self) -> f32 {
        self.bottom - self.top
    }
    pub fn size(self) -> Size2 {
        Size2::new(self.width(), self.height())
    }

    pub fn center(self) -> Vec {
        Vec::new(
            self.left * 0.5 + self.right * 0.5,
            self.top * 0.5 + self.bottom * 0.5,
        )
    }

    pub fn left_top(self) -> Vec {
        Vec::new(self.left, self.top)
    }
    pub fn right_top(self) -> Vec {
        Vec::new(self.right, self.top)
    }
    pub fn left_bottom(self) -> Vec {
        Vec::new(self.left, self.bottom)
    }
    pub fn right_bottom(self) -> Vec {
        Vec::new(self.right, self.bottom)
    }

    /// `Rect::GetPositive`:只对空矩形做规范化(:271-281)。
    pub fn get_positive(self) -> Self {
        if !self.is_empty() {
            self
        } else {
            Self::new(
                self.left.min(self.right),
                self.top.min(self.bottom),
                self.left.max(self.right),
                self.top.max(self.bottom),
            )
        }
    }
}

/// 对应引擎的 `impeller::Matrix`(列主序 4x4,Kotlin `Mat4`,:298-364)。
/// 本移植只用到 translate-scale 与 kFlip 的复合,矩阵乘法按 Kotlin 逐式展开。
#[derive(Debug, Clone, Copy)]
struct Mat4 {
    m: [f32; 16],
}

impl Mat4 {
    fn mul_mat(self, other: Self) -> Self {
        let a = self.m;
        let o = other.m;
        let mut m = [0.0f32; 16];
        for col in 0..4 {
            for row in 0..4 {
                m[col * 4 + row] = a[row] * o[col * 4]
                    + a[4 + row] * o[col * 4 + 1]
                    + a[8 + row] * o[col * 4 + 2]
                    + a[12 + row] * o[col * 4 + 3];
            }
        }
        Self { m }
    }

    /// `Matrix::operator*(Point)`(:325-333):w 非零取倒数,为零保持原值。
    fn transform(self, v: Vec) -> Vec {
        let m = self.m;
        let mut w = v.x * m[3] + v.y * m[7] + m[15];
        let result = Vec::new(
            v.x * m[0] + v.y * m[4] + m[12],
            v.x * m[1] + v.y * m[5] + m[13],
        );
        if w != 0.0 {
            w = 1.0 / w;
        }
        result * w
    }

    fn make_translation(t: Vec) -> Self {
        Self {
            m: [
                1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, t.x, t.y, 0.0, 1.0,
            ],
        }
    }

    fn make_translate_scale(s: Vec, t: Vec) -> Self {
        Self {
            m: [
                s.x, 0.0, 0.0, 0.0, 0.0, s.y, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, t.x, t.y, 0.0, 1.0,
            ],
        }
    }

    /// 交换 x 与 y 的矩阵(:355-362)。
    const K_FLIP: Self = Self {
        m: [
            0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
        ],
    };
}

// ---------------------------------------------------------------------
// 圆角半径(对应引擎的 impeller::RoundingRadii,:366-465)
// ---------------------------------------------------------------------

/// 对应引擎的 `impeller::RoundingRadii`(:371-462)。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Radii {
    pub top_left: Size2,
    pub top_right: Size2,
    pub bottom_right: Size2,
    pub bottom_left: Size2,
}

impl Radii {
    pub fn is_finite(self) -> bool {
        self.top_left.is_finite()
            && self.top_right.is_finite()
            && self.bottom_right.is_finite()
            && self.bottom_left.is_finite()
    }

    pub fn are_all_corners_empty(self) -> bool {
        self.top_left.is_empty()
            && self.top_right.is_empty()
            && self.bottom_right.is_empty()
            && self.bottom_left.is_empty()
    }

    /// `RoundingRadii::AreAllCornersSame`(:386-392)。
    pub fn are_all_corners_same(self) -> bool {
        scalar_nearly_equal(self.top_left.width, self.top_right.width)
            && scalar_nearly_equal(self.top_left.width, self.bottom_right.width)
            && scalar_nearly_equal(self.top_left.width, self.bottom_left.width)
            && scalar_nearly_equal(self.top_left.height, self.top_right.height)
            && scalar_nearly_equal(self.top_left.height, self.bottom_right.height)
            && scalar_nearly_equal(self.top_left.height, self.bottom_left.height)
    }

    pub fn scale(self, s: f32) -> Self {
        Self {
            top_left: self.top_left * s,
            top_right: self.top_right * s,
            bottom_right: self.bottom_right * s,
            bottom_left: self.bottom_left * s,
        }
    }

    /// dart:ui `_RRectLike.inflate`:八个角半径同时 max(0, r + delta)(:405-410)。
    pub fn inflate(self, delta: f32) -> Self {
        Self {
            top_left: self.top_left.inflate(delta),
            top_right: self.top_right.inflate(delta),
            bottom_right: self.bottom_right.inflate(delta),
            bottom_left: self.bottom_left.inflate(delta),
        }
    }

    /// `_RRectLike.deflate` = inflate(-delta)(:413)。
    pub fn deflate(self, delta: f32) -> Self {
        self.inflate(-delta)
    }

    pub fn make_radius(radius: f32) -> Self {
        Self::make_radii(Size2::new(radius, radius))
    }

    pub fn make_radii(radii: Size2) -> Self {
        Self {
            top_left: radii,
            top_right: radii,
            bottom_right: radii,
            bottom_left: radii,
        }
    }

    /// `RoundingRadii::Scaled`:在给定矩形内按比例缩小半径,
    /// 保证相邻两角的半径之和不超过对应边长(:429-450)。
    pub fn scaled(bounds: Rect2, radii: Self) -> Self {
        let positive = bounds.get_positive();
        if positive.is_empty() || radii.are_all_corners_empty() || !radii.is_finite() {
            return Self::make_radius(0.0);
        }
        let mut working = Self {
            top_left: normalize_empty_to_zero(radii.top_left),
            top_right: normalize_empty_to_zero(radii.top_right),
            bottom_right: normalize_empty_to_zero(radii.bottom_right),
            bottom_left: normalize_empty_to_zero(radii.bottom_left),
        };
        let size = positive.size();
        let mut scale = 1.0f32;
        scale = adjust_scale(
            working.top_left.width,
            working.top_right.width,
            size.width,
            scale,
        );
        scale = adjust_scale(
            working.bottom_left.width,
            working.bottom_right.width,
            size.width,
            scale,
        );
        scale = adjust_scale(
            working.top_left.height,
            working.bottom_left.height,
            size.height,
            scale,
        );
        scale = adjust_scale(
            working.top_right.height,
            working.bottom_right.height,
            size.height,
            scale,
        );
        if scale < 1.0 {
            working = working.scale(scale);
        }
        working
    }
}

fn normalize_empty_to_zero(radii: Size2) -> Size2 {
    if radii.is_empty() {
        Size2::new(0.0, 0.0)
    } else {
        radii
    }
}

fn adjust_scale(radius1: f32, radius2: f32, dimension: f32, scale: f32) -> f32 {
    if radius1 + radius2 > dimension {
        scale.min(dimension / (radius1 + radius2))
    } else {
        scale
    }
}

/// 引擎 `ScalarNearlyEqual`(:464-465)。
pub fn scalar_nearly_equal(a: f32, b: f32) -> bool {
    (a - b).abs() <= K_EH_CLOSE_ENOUGH
}

// ---------------------------------------------------------------------
// 超椭圆参数(:467-497)
// ---------------------------------------------------------------------

/// 对应引擎的 `RoundSuperellipseParam::Octant`(:472-480)。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Octant {
    pub offset: Vec,
    pub se_a: f32,
    pub se_n: f32,
    pub se_max_theta: f32,
    pub circle_start: Vec,
    pub circle_center: Vec,
    pub circle_max_angle: f32,
}

/// 对应引擎的 `RoundSuperellipseParam::Quadrant`(:483-488)。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Quadrant {
    pub offset: Vec,
    pub signed_scale: Vec,
    pub top: Octant,
    pub right: Octant,
}

/// 对应引擎的 `RoundSuperellipseParam`(:491-497)。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SuperellipseParam {
    pub top_right: Quadrant,
    pub bottom_right: Quadrant,
    pub bottom_left: Quadrant,
    pub top_left: Quadrant,
    pub all_corners_same: bool,
}

// ---------------------------------------------------------------------
// 路径指令(:499-519)
// ---------------------------------------------------------------------

/// 路径的一条指令,与引擎的 `PathReceiver` 一一对应(:504-519)。
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PathOp {
    Move {
        x: f32,
        y: f32,
    },
    Line {
        x: f32,
        y: f32,
    },
    Cubic {
        c1x: f32,
        c1y: f32,
        c2x: f32,
        c2y: f32,
        x: f32,
        y: f32,
    },
    Close,
}

// ---------------------------------------------------------------------
// 入口(:521-555)
// ---------------------------------------------------------------------

/// `RoundSuperellipse::MakeRectRadii` + `MakeBoundsRadii`,即真实渲染路径:
/// 先按矩形缩放半径,再用缩放后的半径构建参数(:529-533)。
pub fn build_path(bounds: Rect2, radii: Radii) -> std::vec::Vec<PathOp> {
    let positive = if !bounds.is_finite() {
        Rect2::new(0.0, 0.0, 0.0, 0.0)
    } else {
        bounds.get_positive()
    };
    let scaled = Radii::scaled(positive, radii);
    dispatch(make_bounds_radii(positive, scaled))
}

/// `RoundSuperellipseParam::MakeBoundsRadii` + `Dispatch`,
/// 即 `RoundSuperellipse::Contains` 使用的未缩放半径路径(:539-540)。
pub fn build_unscaled_path(bounds: Rect2, radii: Radii) -> std::vec::Vec<PathOp> {
    dispatch(make_bounds_radii(bounds.get_positive(), radii))
}

/// `RoundSuperellipseParam::Contains`(:545-555)。
pub fn contains(bounds: Rect2, radii: Radii, point: Vec) -> bool {
    let param = make_bounds_radii(bounds.get_positive(), radii);
    if param.all_corners_same {
        corner_contains(param.top_right, point, false)
    } else {
        corner_contains(param.top_right, point, true)
            && corner_contains(param.bottom_right, point, true)
            && corner_contains(param.bottom_left, point, true)
            && corner_contains(param.top_left, point, true)
    }
}

// ---------------------------------------------------------------------
// 参数构建(:557-732)
// ---------------------------------------------------------------------

/// `RoundSuperellipseParam::MakeBoundsRadii`(:562-584)。
pub fn make_bounds_radii(bounds: Rect2, radii: Radii) -> SuperellipseParam {
    if radii.are_all_corners_same() && !radii.top_left.is_empty() {
        let q = compute_quadrant(
            bounds.center(),
            bounds.right_top(),
            radii.top_right,
            Vec::new(-1.0, 1.0),
        );
        return SuperellipseParam {
            top_right: q,
            bottom_right: q,
            bottom_left: q,
            top_left: q,
            all_corners_same: true,
        };
    }
    let top_split = split(
        bounds.left,
        bounds.right,
        radii.top_left.width,
        radii.top_right.width,
    );
    let right_split = split(
        bounds.top,
        bounds.bottom,
        radii.top_right.height,
        radii.bottom_right.height,
    );
    let bottom_split = split(
        bounds.left,
        bounds.right,
        radii.bottom_left.width,
        radii.bottom_right.width,
    );
    let left_split = split(
        bounds.top,
        bounds.bottom,
        radii.top_left.height,
        radii.bottom_left.height,
    );

    SuperellipseParam {
        top_right: compute_quadrant(
            Vec::new(top_split, right_split),
            bounds.right_top(),
            radii.top_right,
            Vec::new(1.0, -1.0),
        ),
        bottom_right: compute_quadrant(
            Vec::new(bottom_split, right_split),
            bounds.right_bottom(),
            radii.bottom_right,
            Vec::new(1.0, 1.0),
        ),
        bottom_left: compute_quadrant(
            Vec::new(bottom_split, left_split),
            bounds.left_bottom(),
            radii.bottom_left,
            Vec::new(-1.0, 1.0),
        ),
        top_left: compute_quadrant(
            Vec::new(top_split, left_split),
            bounds.left_top(),
            radii.top_left,
            Vec::new(-1.0, -1.0),
        ),
        all_corners_same: false,
    }
}

/// `Split`(:587-592)。
fn split(left: f32, right: f32, ratio_left: f32, ratio_right: f32) -> f32 {
    if ratio_left == 0.0 && ratio_right == 0.0 {
        return (left + right) / 2.0;
    }
    (left * ratio_right + right * ratio_left) / (ratio_left + ratio_right)
}

/// `ReplanceNaNWithDefault`(:601-604;引擎原拼写如此)。
fn replance_nan_with_default(input: Vec, default_size: Vec) -> Vec {
    Vec::new(
        if input.x.is_nan() {
            default_size.x
        } else {
            input.x
        },
        if input.y.is_nan() {
            default_size.y
        } else {
            input.y
        },
    )
}

/// `Flip`(:607)。
fn flip(a: Vec) -> Vec {
    Vec::new(a.y, a.x)
}

/// `ComputeNAndXj`(:610-632),返回 [n, xJ/a]。
fn compute_n_and_xj(ratio: f32) -> [f32; 2] {
    if ratio > K_SECOND_MAX_RATIO {
        let n = K_THIRD_N_SLOPE * (ratio - K_SECOND_MAX_RATIO)
            + K_PRECOMPUTED_VARIABLES[(K_NUM_RECORDS - 1) * 2];
        let k_xj = K_THIRD_KXJ_SLOPE * (ratio - K_SECOND_MAX_RATIO)
            + K_PRECOMPUTED_VARIABLES[(K_NUM_RECORDS - 1) * 2 + 1];
        return [n, 1.0 - 1.0 / k_xj];
    }
    let clamped = clamp(ratio, K_MIN_RATIO, K_SECOND_MAX_RATIO);
    let steps = if clamped < K_FIRST_MAX_RATIO {
        (clamped - K_MIN_RATIO) * K_FIRST_STEP_INVERSE
    } else {
        (clamped - K_FIRST_MAX_RATIO) * K_SECOND_STEP_INVERSE + K_FIRST_NUM_RECORDS as f32 - 1.0
    };
    let left = clamp(steps.floor(), 0.0, (K_NUM_RECORDS - 2) as f32) as usize;
    let frac = steps - left as f32;

    let n = (1.0 - frac) * K_PRECOMPUTED_VARIABLES[left * 2]
        + frac * K_PRECOMPUTED_VARIABLES[(left + 1) * 2];
    let k_xj = (1.0 - frac) * K_PRECOMPUTED_VARIABLES[left * 2 + 1]
        + frac * K_PRECOMPUTED_VARIABLES[(left + 1) * 2 + 1];
    [n, 1.0 - 1.0 / k_xj]
}

/// C++ `std::clamp`:NaN 输入返回下界(:637-641)。
fn clamp(value: f32, low: f32, high: f32) -> f32 {
    if value < low {
        low
    } else if value > high {
        high
    } else {
        value
    }
}

/// `FindCircleCenter`(:653-664)。
/// 引擎 -O2 把 `r*r - distanceAm*distanceAm` 缩约为一次 FMA;
/// Kotlin 在 API 33+ 用 `Math.fma(-d, d, r*r)` 对准,本移植用 `mul_add`
/// 无条件对位引擎默认 -O2 行为(桌面端无 API 级别分档)。
fn find_circle_center(a: Vec, b: Vec, r: f32) -> Vec {
    let a_to_b = b - a;
    let m = (a + b) * 0.5;
    let c_to_m = Vec::new(-a_to_b.y, a_to_b.x);
    let distance_am = a_to_b.length() / 2.0;
    let distance_cm = (-distance_am).mul_add(distance_am, r * r).sqrt();
    m - c_to_m.normalize() * distance_cm
}

/// `ComputeOctant`(:667-712)。
fn compute_octant(center: Vec, a: f32, radius: f32) -> Octant {
    if radius <= 0.0 {
        return Octant {
            offset: center,
            se_a: a,
            se_n: 0.0,
            se_max_theta: 0.0,
            circle_start: Vec::new(a, a),
            circle_center: Vec::new(0.0, 0.0),
            circle_max_angle: 0.0,
        };
    }
    let ratio = a * 2.0 / radius;
    let g = K_GAP_FACTOR * radius;

    let precomputed = compute_n_and_xj(ratio);
    let n = precomputed[0];
    let x_j = precomputed[1] * a;
    // 引擎整条表达式都是 float(:685-687)。
    let y_j = (1.0 - precomputed[1].powf(n)).powf(1.0 / n) * a;
    let max_theta = precomputed[1].powf(n / 2.0).asin();
    let tan_phi_j = (x_j / y_j).powf(n - 1.0);
    let d = (x_j - tan_phi_j * y_j) / (1.0 - tan_phi_j);
    // sqrt(2) 是整型字面量,引擎提升到 double 后只收敛一次(:691-692)。
    let r = ((a - d - g) as f64 * 2.0f64.sqrt()) as f32;

    let point_m = Vec::new(a - g, a - g);
    let point_j = Vec::new(x_j, y_j);
    let circle_center = if radius == 0.0 {
        point_m
    } else {
        find_circle_center(point_j, point_m, r)
    };
    let circle_max_angle = if radius == 0.0 {
        0.0
    } else {
        (point_m - circle_center).angle_to(point_j - circle_center)
    };

    Octant {
        offset: center,
        se_a: a,
        se_n: n,
        se_max_theta: max_theta,
        circle_start: point_j,
        circle_center,
        circle_max_angle,
    }
}

/// `ComputeQuadrant`(:715-732)。
fn compute_quadrant(center: Vec, corner: Vec, in_radii: Size2, sign: Vec) -> Quadrant {
    let corner_vector = corner - center;
    let radii = in_radii.abs();

    let norm_radius = radii.min_dimension();
    let forward_scale = if norm_radius == 0.0 {
        Size2::new(1.0, 1.0)
    } else {
        radii / norm_radius
    };
    let norm_half_size = corner_vector.abs() / forward_scale;
    let signed_scale = replance_nan_with_default(corner_vector / norm_half_size, sign);

    let c = norm_half_size.x - norm_half_size.y;

    Quadrant {
        offset: center,
        signed_scale,
        top: compute_octant(Vec::new(0.0, -c), norm_half_size.x, norm_radius),
        right: compute_octant(Vec::new(c, 0.0), norm_half_size.y, norm_radius),
    }
}

// ---------------------------------------------------------------------
// 命中测试(:734-771)
// ---------------------------------------------------------------------

/// `OctantContains`(:739-750)。
fn octant_contains(param: Octant, p: Vec) -> bool {
    if p.x < 0.0 || p.y < 0.0 || p.y < p.x {
        return true;
    }
    if p.x <= param.circle_start.x {
        let p_se = p / param.se_a;
        return p_se.x.powf(param.se_n) + p_se.y.powf(param.se_n) <= 1.0;
    }
    let circle_radius = param.circle_start.distance_squared(param.circle_center);
    let p_circle = p - param.circle_center;
    p_circle.distance_squared(Vec::new(0.0, 0.0)) < circle_radius
}

/// `CornerContains`(:753-771)。
fn corner_contains(param: Quadrant, p: Vec, check_quadrant: bool) -> bool {
    let mut norm_point = (p - param.offset) / param.signed_scale;
    if check_quadrant {
        if norm_point.x < 0.0 || norm_point.y < 0.0 {
            return true;
        }
    } else {
        norm_point = norm_point.abs();
    }
    if param.top.se_n < 2.0 || param.right.se_n < 2.0 {
        let x_delta = param.right.offset.x + param.right.se_a - norm_point.x;
        let y_delta = param.top.offset.y + param.top.se_a - norm_point.y;
        let x_within = x_delta > 0.0 || (x_delta == 0.0 && param.signed_scale.x < 0.0);
        let y_within = y_delta > 0.0 || (y_delta == 0.0 && param.signed_scale.y < 0.0);
        return x_within && y_within;
    }
    octant_contains(param.top, norm_point - param.top.offset)
        && octant_contains(param.right, flip(norm_point - param.right.offset))
}

// ---------------------------------------------------------------------
// 路径输出(:773-926)
// ---------------------------------------------------------------------

/// `RoundSuperellipseParam::Dispatch`(:778-800)。
fn dispatch(param: SuperellipseParam) -> std::vec::Vec<PathOp> {
    let mut ops = std::vec::Vec::new();
    let start = param.top_right.offset
        + param.top_right.signed_scale
            * (param.top_right.top.offset + Vec::new(0.0, param.top_right.top.se_a));
    ops.push(PathOp::Move {
        x: start.x,
        y: start.y,
    });

    if param.all_corners_same {
        add_quadrant(&mut ops, param.top_right, false, Vec::new(1.0, 1.0));
        add_quadrant(&mut ops, param.top_right, true, Vec::new(1.0, -1.0));
        add_quadrant(&mut ops, param.top_right, false, Vec::new(-1.0, -1.0));
        add_quadrant(&mut ops, param.top_right, true, Vec::new(-1.0, 1.0));
    } else {
        add_quadrant(&mut ops, param.top_right, false, Vec::new(1.0, 1.0));
        add_quadrant(&mut ops, param.bottom_right, true, Vec::new(1.0, 1.0));
        add_quadrant(&mut ops, param.bottom_left, false, Vec::new(1.0, 1.0));
        add_quadrant(&mut ops, param.top_left, true, Vec::new(1.0, 1.0));
    }

    ops.push(PathOp::Line {
        x: start.x,
        y: start.y,
    });
    ops.push(PathOp::Close);
    ops
}

/// `RoundSuperellipseBuilder::AddQuadrant`(:803-831)。
fn add_quadrant(ops: &mut std::vec::Vec<PathOp>, param: Quadrant, reverse: bool, scale_sign: Vec) {
    let transform = Mat4::make_translate_scale(param.signed_scale * scale_sign, param.offset);
    if param.top.se_n < 2.0 || param.right.se_n < 2.0 {
        let corner =
            transform.transform(param.top.offset + Vec::new(param.top.se_a, param.top.se_a));
        ops.push(PathOp::Line {
            x: corner.x,
            y: corner.y,
        });
        let p = if !reverse {
            transform.transform(param.right.offset + Vec::new(param.right.se_a, 0.0))
        } else {
            transform.transform(param.top.offset + Vec::new(0.0, param.top.se_a))
        };
        ops.push(PathOp::Line { x: p.x, y: p.y });
        return;
    }
    if !reverse {
        add_octant(ops, param.top, false, false, transform);
        add_octant(ops, param.right, true, true, transform);
    } else {
        add_octant(ops, param.right, false, true, transform);
        add_octant(ops, param.top, true, false, transform);
    }
}

/// `RoundSuperellipseBuilder::AddOctant`(:834-872)。
fn add_octant(
    ops: &mut std::vec::Vec<PathOp>,
    param: Octant,
    reverse: bool,
    do_flip: bool,
    external_transform: Mat4,
) {
    let mut transform = external_transform.mul_mat(Mat4::make_translation(param.offset));
    if do_flip {
        transform = transform.mul_mat(Mat4::K_FLIP);
    }

    let circle_points = circular_arc_points(param);
    let se_points = superellipse_arc_points(param);

    let cubic = |p1: Vec, p2: Vec, p3: Vec| {
        let a = transform.transform(p1);
        let b = transform.transform(p2);
        let c = transform.transform(p3);
        PathOp::Cubic {
            c1x: a.x,
            c1y: a.y,
            c2x: b.x,
            c2y: b.y,
            x: c.x,
            y: c.y,
        }
    };
    if !reverse {
        ops.push(cubic(se_points[1], se_points[2], se_points[3]));
        ops.push(cubic(circle_points[1], circle_points[2], circle_points[3]));
    } else {
        ops.push(cubic(circle_points[2], circle_points[1], circle_points[0]));
        ops.push(cubic(se_points[2], se_points[1], se_points[0]));
    }
}

/// `SuperellipseArcPoints`(:875-890)。
fn superellipse_arc_points(param: Octant) -> [Vec; 4] {
    let start = Vec::new(0.0, param.se_a);
    let end = param.circle_start;
    let start_tangent = Vec::new(1.0, 0.0);
    let circle_start_vector = param.circle_start - param.circle_center;
    let end_tangent = Vec::new(-circle_start_vector.y, circle_start_vector.x).normalize();

    let factors = superellipse_bezier_factors(param.se_n);

    [
        start,
        start + start_tangent * factors[0] * param.se_a,
        end + end_tangent * factors[1] * param.se_a,
        end,
    ]
}

/// `CircularArcPoints`(:893-908)。
fn circular_arc_points(param: Octant) -> [Vec; 4] {
    let start_vector = param.circle_start - param.circle_center;
    let end_vector = start_vector.rotate(-param.circle_max_angle);
    let circle_end = param.circle_center + end_vector;
    let start_tangent = Vec::new(start_vector.y, -start_vector.x).normalize();
    let end_tangent = Vec::new(-end_vector.y, end_vector.x).normalize();
    let bezier_factor = (param.circle_max_angle / 4.0).tan() * 4.0 / 3.0;
    let radius = start_vector.length();

    [
        param.circle_start,
        param.circle_start + start_tangent * bezier_factor * radius,
        circle_end + end_tangent * bezier_factor * radius,
        circle_end,
    ]
}

/// `SuperellipseBezierFactors`(:911-926),返回 [起始因子, 结束因子]。
fn superellipse_bezier_factors(n: f32) -> [f32; 2] {
    if n >= K_BEZIER_MAX_N {
        return [
            1.07 - 1.307_649_9_f32.exp() * n.powf(-0.856_851_7),
            -0.01 + (-0.928_769_05_f32).exp() * n.powf(-0.612_090_1),
        ];
    }
    let steps = clamp(
        (n - K_BEZIER_MIN_N) / K_BEZIER_STEP,
        0.0,
        (K_BEZIER_NUM_RECORDS - 1) as f32,
    );
    let left = clamp(steps.floor(), 0.0, (K_BEZIER_NUM_RECORDS - 2) as f32) as usize;
    let frac = steps - left as f32;

    [
        (1.0 - frac) * K_BEZIER_FACTORS[left * 2] + frac * K_BEZIER_FACTORS[(left + 1) * 2],
        (1.0 - frac) * K_BEZIER_FACTORS[left * 2 + 1] + frac * K_BEZIER_FACTORS[(left + 1) * 2 + 1],
    ]
}

// ---------------------------------------------------------------------
// tessellation 与正圆胶囊精确圆弧分支(桌面消费端)
// ---------------------------------------------------------------------

/// 把路径指令展平成可供 egui tessellate 的路径点(逆/顺时针与指令序一致)。
/// `tolerance` 是三次曲线的最大弦偏差(dp);直线段只保留端点。
/// 三次曲线按控制多边形长度估计步数(n = ceil(sqrt(L / (2*tol)))),
/// 保证弦偏差量级不超过 tolerance。
pub fn tessellate_path(ops: &[PathOp], tolerance: f32) -> std::vec::Vec<Vec> {
    let tol = tolerance.max(1e-4);
    let mut points = std::vec::Vec::new();
    let mut current = Vec::new(0.0, 0.0);
    for op in ops {
        match *op {
            PathOp::Move { x, y } => {
                current = Vec::new(x, y);
                points.push(current);
            }
            PathOp::Line { x, y } => {
                current = Vec::new(x, y);
                points.push(current);
            }
            PathOp::Cubic {
                c1x,
                c1y,
                c2x,
                c2y,
                x,
                y,
            } => {
                let p0 = current;
                let p1 = Vec::new(c1x, c1y);
                let p2 = Vec::new(c2x, c2y);
                let p3 = Vec::new(x, y);
                let poly_len = (p1 - p0).length() + (p2 - p1).length() + (p3 - p2).length();
                let n = ((poly_len / (2.0 * tol)).sqrt().ceil() as usize).max(2);
                for i in 1..=n {
                    let t = i as f32 / n as f32;
                    points.push(cubic_at(p0, p1, p2, p3, t));
                }
                current = p3;
            }
            PathOp::Close => {}
        }
    }
    points
}

fn cubic_at(p0: Vec, p1: Vec, p2: Vec, p3: Vec, t: f32) -> Vec {
    let u = 1.0 - t;
    p0 * (u * u * u) + p1 * (3.0 * u * u * t) + p2 * (3.0 * u * t * t) + p3 * (t * t * t)
}

/// 正圆胶囊/圆盘的精确圆弧分支门槛,对位 LiquidGlassEffect.kt:230-241
/// (`circularGlassCornerRadii`):四角同半径、x==y、有限非负、矩形与
/// density 合法才走圆弧 SDF;返回 dp 半径 = min(r, w/2, h/2)/density。
/// 非均匀/椭圆圆角返回 None,保留超椭圆独立轮廓。
pub fn circular_glass_corner_radii(rect: Rect2, radii: Radii, density: f32) -> Option<f32> {
    let corners = [
        radii.top_left,
        radii.top_right,
        radii.bottom_right,
        radii.bottom_left,
    ];
    let radius = corners[0].width;
    if density <= 0.0
        || !density.is_finite()
        || rect.width() <= 0.0
        || rect.height() <= 0.0
        || corners.iter().any(|c| {
            !c.width.is_finite()
                || !c.height.is_finite()
                || c.width < 0.0
                || c.width != c.height
                || c.width != radius
        })
    {
        return None;
    }
    Some(radius.min(rect.width() / 2.0).min(rect.height() / 2.0) / density)
}

/// 正圆胶囊的精确圆弧路径点(桌面消费端,对位 uCircularCorners 的圆弧 SDF 语义):
/// 两端半圆按角度精确采样,直边只保留端点。radius 先钳到 min(w/2, h/2)
/// (圆弧门取 min 短边/2,与朝向无关,CircularGlassCornerTest.kt 语义)。
/// 胶囊沿矩形长轴构建: w>=h 为横胶囊(上下直边+左右半圆),
/// h>w 为竖胶囊(左右直边+上下半圆);两者均顺时针,首尾闭合。
pub fn circular_path_points(rect: Rect2, radius: f32, tolerance: f32) -> std::vec::Vec<Vec> {
    let r = radius
        .max(0.0)
        .min(rect.width() / 2.0)
        .min(rect.height() / 2.0);
    let tol = tolerance.max(1e-4);
    // 弦偏差 = r*(1-cos(dtheta/2)) <= tol → dtheta <= 2*acos(1-tol/r)。
    let dtheta = if r > tol {
        2.0 * (1.0 - tol / r).acos()
    } else {
        std::f32::consts::PI
    };
    let steps = (std::f32::consts::PI / dtheta).ceil().max(2.0) as usize;
    let mut points = std::vec::Vec::new();
    if rect.width() >= rect.height() {
        let cy = rect.top + rect.height() / 2.0;
        let left_cx = rect.left + r;
        let right_cx = rect.right - r;
        // 上边: 左端弧顶 → 右端弧顶
        points.push(Vec::new(left_cx, rect.top));
        points.push(Vec::new(right_cx, rect.top));
        // 右半圆: 从顶部(-pi/2)顺时针到(pi/2)
        for i in 1..=steps {
            let theta =
                -std::f32::consts::FRAC_PI_2 + std::f32::consts::PI * (i as f32 / steps as f32);
            points.push(Vec::new(right_cx + r * theta.cos(), cy + r * theta.sin()));
        }
        // 下边: 右端弧底 → 左端弧底
        points.push(Vec::new(left_cx, rect.bottom));
        // 左半圆: 从底部(pi/2)顺时针到(3pi/2)
        for i in 1..=steps {
            let theta =
                std::f32::consts::FRAC_PI_2 + std::f32::consts::PI * (i as f32 / steps as f32);
            points.push(Vec::new(left_cx + r * theta.cos(), cy + r * theta.sin()));
        }
    } else {
        let cx = rect.left + rect.width() / 2.0;
        let top_cy = rect.top + r;
        let bottom_cy = rect.bottom - r;
        // 右边: 上半圆右端 → 下半圆右端
        points.push(Vec::new(rect.right, top_cy));
        points.push(Vec::new(rect.right, bottom_cy));
        // 下半圆: 从右端(0)顺时针到左端(pi)
        for i in 1..=steps {
            let theta = std::f32::consts::PI * (i as f32 / steps as f32);
            points.push(Vec::new(cx + r * theta.cos(), bottom_cy + r * theta.sin()));
        }
        // 左边: 下半圆左端 → 上半圆左端
        points.push(Vec::new(rect.left, top_cy));
        // 上半圆: 从左端(pi)顺时针到右端(2pi)
        for i in 1..=steps {
            let theta = std::f32::consts::PI + std::f32::consts::PI * (i as f32 / steps as f32);
            points.push(Vec::new(cx + r * theta.cos(), top_cy + r * theta.sin()));
        }
    }
    points
}
