// 轮廓几何与光学轮廓装配(glass-3 坑位 7 收口)。
// 真源: Sleepy Android v1.1.0(基线 b356e2349)
//   libraries/liquid-glass/runtime/src/androidMain/kotlin/com/lingion/sleepy/ui/component/liquidglass/
//     LiquidGlassGeometry.kt(429 行)
//     LiquidGlassExactContour.kt(257 行)
//     LiquidGlassOutlineProfile.kt / LiquidGlassDualContourShape.kt
//     FlClashGlassShape.kt / DockPlatterShape.kt
//   third-party kyant shapes 1.2.1(Capsule/ContinuousCurvatureRoundedRectangleCornerBuilder,
//   与基线 DockPlatterShape 内联的同一份连续曲率胶囊几何)
// 许可: FLClash = GPL-3.0; 本仓库同许可。
// 行号注释一律指基线 b356e2349 blob。
//
// 精度约定: LiquidGlassGeometry.kt 的 Vec2 是 Double(Dart Offset 语义),
// 只在写 uniform 时降到 f32; 本移植逐字保留。ExactContour 的角度/跨度
// 计算是 Float(Compose Offset 语义), 本移植同样用 f32。
// 弧长度量: 基线用 android.graphics.PathMeasure(Skia); 桌面无 Skia,
// 用等弧长折线度量(tessellate_path 展平后按段长累加 f32 + 线性插值),
// 多边形轮廓逐位一致, 三次曲线轮廓是语义对位点(详见报告)。

use crate::shape::{self, PathOp, Radii, Rect2, Size2, Vec};

/// `uProfile` 的转折数(Geometry.kt:34)。
pub const LIQUID_GLASS_PROFILE_TURNS: usize = 64;
/// `uShineEnds` / `uShineShares` 槽位(Geometry.kt:37)。
pub const LIQUID_GLASS_SHINE_SLOTS: usize = 12;
/// `uPills` 行数(Geometry.kt:40)。
pub const LIQUID_GLASS_GOO_PILLS: usize = 6;
/// 单个 exact contour 的 float 数(ExactContour.kt:19)。
pub const LIQUID_GLASS_EXACT_FLOATS: usize = 144;

// ---------------------------------------------------------------------
// 角的四个半径(Geometry.kt:43-56)
// ---------------------------------------------------------------------

/// 四角半径, 顺序左上、右上、右下、左下(dp)。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LiquidGlassCornerRadii {
    pub top_left: f32,
    pub top_right: f32,
    pub bottom_right: f32,
    pub bottom_left: f32,
}

impl LiquidGlassCornerRadii {
    /// `of(corners: List<CornerRadius>)`(:50-55)的数组形态。
    pub fn from_dp(corners: [f32; 4]) -> Self {
        Self {
            top_left: corners[0],
            top_right: corners[1],
            bottom_right: corners[2],
            bottom_left: corners[3],
        }
    }

    /// 由单一半径生成四角等值。
    pub fn uniform(radius: f32) -> Self {
        Self::from_dp([radius; 4])
    }

    pub fn as_array(self) -> [f32; 4] {
        [
            self.top_left,
            self.top_right,
            self.bottom_right,
            self.bottom_left,
        ]
    }
}

// ---------------------------------------------------------------------
// Java Math.max/min 语义助手(修复轮 1)
// ---------------------------------------------------------------------
// Kotlin kotlin.math.max/min 编译为 Math.max/min: 任一操作数 NaN 即返回 NaN;
// max 对 ±0 取向 +0, min 取向 -0。Rust f32/f64::max/min 吞 NaN 且 ±0 取向不定,
// 基线语义点一律走本助手。coerceIn 对位 clamp 不在此列(NaN 双假返原值, 两语言一致)。

/// Java `Math.max(double, double)`。
pub fn kotlin_max_f64(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        return f64::NAN;
    }
    if a == 0.0 && b == 0.0 {
        // +0 优先: 只要有一个 +0 就返回 +0。
        return if a.to_bits() == 0 || b.to_bits() == 0 {
            0.0
        } else {
            -0.0
        };
    }
    if a >= b {
        a
    } else {
        b
    }
}

/// Java `Math.min(double, double)`。
pub fn kotlin_min_f64(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        return f64::NAN;
    }
    if a == 0.0 && b == 0.0 {
        // -0 优先。
        return if a.to_bits() != 0 || b.to_bits() != 0 {
            -0.0
        } else {
            0.0
        };
    }
    if a <= b {
        a
    } else {
        b
    }
}

/// Java `Math.max(float, float)`。
pub fn kotlin_max_f32(a: f32, b: f32) -> f32 {
    if a.is_nan() || b.is_nan() {
        return f32::NAN;
    }
    if a == 0.0 && b == 0.0 {
        return if a.to_bits() == 0 || b.to_bits() == 0 {
            0.0
        } else {
            -0.0
        };
    }
    if a >= b {
        a
    } else {
        b
    }
}

/// Java `Math.min(float, float)`。
pub fn kotlin_min_f32(a: f32, b: f32) -> f32 {
    if a.is_nan() || b.is_nan() {
        return f32::NAN;
    }
    if a == 0.0 && b == 0.0 {
        return if a.to_bits() != 0 || b.to_bits() != 0 {
            -0.0
        } else {
            0.0
        };
    }
    if a <= b {
        a
    } else {
        b
    }
}

// ---------------------------------------------------------------------
// Double 向量(Geometry.kt:61-66)
// ---------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq)]
struct Vec2d {
    x: f64,
    y: f64,
}

impl Vec2d {
    fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    fn distance(self) -> f64 {
        (self.x * self.x + self.y * self.y).sqrt()
    }

    /// Flutter `Offset.direction` = `atan2(dy, dx)`(:65)。
    fn direction(self) -> f64 {
        self.y.atan2(self.x)
    }
}

// ---------------------------------------------------------------------
// 超椭圆八分弧参数(Geometry.kt:76-162)
// ---------------------------------------------------------------------

/// 一个超椭圆八分弧的参数, 对应 Dart `_Octant`(:76-81)。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LiquidGlassOctant {
    pub n: f64,
    /// 八分弧与直边相接处的点(f32, 基线 Offset 语义)。
    pub joint: Vec,
    /// 八分弧圆心(f32)。
    pub center: Vec,
    pub radius: f64,
}

/// Dart `_noOctant`(:84-89)。
fn no_octant() -> LiquidGlassOctant {
    LiquidGlassOctant {
        n: 0.0,
        joint: Vec::new(0.0, 0.0),
        center: Vec::new(0.0, 0.0),
        radius: 0.0,
    }
}

/// Dart `_octantGap` = `1 - sqrt1_2`(:92)。
// approx_constant: 基线 libraries/liquid-glass/runtime/src/androidMain/kotlin/com/lingion/sleepy/ui/
// component/liquidglass/LiquidGlassGeometry.kt:92 写的是字面量 1.0 - 0.70710678118654752440, 不是常量,
// 按裁决 5 保留字面量(与 FRAC_1_SQRT_2 位模式相同; 位数已按 excessive_precision 截为最短表示, 数值不变)。
#[allow(clippy::approx_constant)]
const OCTANT_GAP: f64 = 1.0 - 0.707_106_781_186_547_6;

/// Dart `_octantFits` 表(:97-109), 每项 (ratio, n, k), k = 1/(1 - xJ/a)。
const OCTANT_FITS: [[f64; 3]; 11] = [
    [2.0, 2.00000000, 1.13276676],
    [2.1, 2.18349805, 1.20311921],
    [2.2, 2.33888662, 1.28698796],
    [2.3, 2.48660575, 1.36351941],
    [2.4, 2.62226596, 1.44717976],
    [2.5, 2.75148990, 1.53385819],
    [3.0, 3.36298265, 1.98288283],
    [3.5, 4.08649929, 2.23811846],
    [4.0, 4.85481134, 2.47563463],
    [4.5, 5.62945551, 2.72948597],
    [5.0, 6.43023796, 2.98020421],
];

/// Dart `_octantFit`(:114-130), 返回 (n, xJ/a)。
/// 插值是 `a * (1 - t) + b * t`(dart:ui lerpDouble 实际语义, :127-129)。
fn octant_fit(ratio: f64) -> (f64, f64) {
    let last = OCTANT_FITS[OCTANT_FITS.len() - 1];
    let (last_ratio, last_n, last_k) = (last[0], last[1], last[2]);
    let past = ratio - last_ratio;
    if past > 0.0 {
        return (
            last_n + 1.559599389 * past,
            1.0 - 1.0 / (last_k + 0.522807185 * past),
        );
    }
    let mut index = 0;
    while index < OCTANT_FITS.len() - 2 && ratio > OCTANT_FITS[index + 1][0] {
        index += 1;
    }
    let [r0, n0, k0] = OCTANT_FITS[index];
    let [r1, n1, k1] = OCTANT_FITS[index + 1];
    let t = kotlin_max_f64(0.0, (ratio - r0) / (r1 - r0));
    (
        n0 * (1.0 - t) + n1 * t,
        1.0 - 1.0 / (k0 * (1.0 - t) + k1 * t),
    )
}

/// Dart `_superellipseOctant`(:139-162)。
/// 引擎八分弧几何, 着色器 `cornerInset` 依此计算内缩。
pub fn superellipse_octant(a: f64, radius: f64) -> LiquidGlassOctant {
    if radius <= 1e-3 {
        return no_octant();
    }
    let (n, joint_at) = octant_fit(a * 2.0 / radius);
    let joint = Vec2d::new(joint_at * a, (1.0 - joint_at.powf(n)).powf(1.0 / n) * a);
    let tangent = (joint.x / joint.y).powf(n - 1.0);
    let diagonal = (joint.x - tangent * joint.y) / (1.0 - tangent);
    let meet = a - OCTANT_GAP * radius;
    let arc = (meet - diagonal) * 2.0f64.sqrt();
    let chord_x = meet - joint.x;
    let chord_y = meet - joint.y;
    let chord_distance = (chord_x * chord_x + chord_y * chord_y).sqrt();
    let reach = kotlin_max_f64(
        0.0,
        arc * arc - (chord_x * chord_x + chord_y * chord_y) / 4.0,
    )
    .sqrt();
    let center_x = (joint.x + meet) / 2.0 + chord_y / chord_distance * reach;
    let center_y = (joint.y + meet) / 2.0 - chord_x / chord_distance * reach;
    LiquidGlassOctant {
        n,
        joint: Vec::new(joint.x as f32, joint.y as f32),
        center: Vec::new(center_x as f32, center_y as f32),
        radius: arc,
    }
}

/// Dart `_cornerCurve`(:168-185): 一个角的十二条参数。
fn corner_curve(half_width: f64, half_height: f64, radius: f64) -> [f32; 12] {
    let along = superellipse_octant(half_width, radius);
    let across = superellipse_octant(half_height, radius);
    [
        along.n as f32,
        along.joint.x,
        along.joint.y,
        along.radius as f32,
        across.n as f32,
        across.joint.x,
        across.joint.y,
        across.radius as f32,
        along.center.x,
        along.center.y,
        across.center.x,
        across.center.y,
    ]
}

/// Dart `liquidGlassCornerCurves`(:191-200): 四角各 12 条, 合计 48 float(`uCurves`)。
pub fn liquid_glass_corner_curves(size: Size2, radii: LiquidGlassCornerRadii) -> [f32; 48] {
    let half_width = size.width as f64 / 2.0;
    let half_height = size.height as f64 / 2.0;
    let mut out = [0.0f32; 48];
    for (i, r) in radii.as_array().iter().enumerate() {
        let curve = corner_curve(half_width, half_height, *r as f64);
        out[i * 12..i * 12 + 12].copy_from_slice(&curve);
    }
    out
}

// ---------------------------------------------------------------------
// 轮廓路径与弧长度量(Geometry.kt:202-290)
// ---------------------------------------------------------------------

/// 桌面轮廓路径: 指令序列 + 稳定 id(基线 Path 的引用身份对位物)。
/// dp 单位; 由 shape::build_path 或 capsule 路径构建。
#[derive(Debug, Clone)]
pub struct OutlinePath {
    pub ops: std::vec::Vec<PathOp>,
    id: u64,
}

impl OutlinePath {
    pub fn new(ops: std::vec::Vec<PathOp>) -> Self {
        Self {
            ops,
            id: next_identity(),
        }
    }

    pub fn id(&self) -> u64 {
        self.id
    }

    /// 基线 `Path.getBounds()`(Skia computeBounds 语义: 含三次控制点的保守包)。
    pub fn bounds(&self) -> Rect2 {
        let mut left = f32::INFINITY;
        let mut top = f32::INFINITY;
        let mut right = f32::NEG_INFINITY;
        let mut bottom = f32::NEG_INFINITY;
        let mut visit = |x: f32, y: f32| {
            left = kotlin_min_f32(left, x);
            top = kotlin_min_f32(top, y);
            right = kotlin_max_f32(right, x);
            bottom = kotlin_max_f32(bottom, y);
        };
        for op in &self.ops {
            match *op {
                PathOp::Move { x, y } | PathOp::Line { x, y } => visit(x, y),
                PathOp::Cubic {
                    c1x,
                    c1y,
                    c2x,
                    c2y,
                    x,
                    y,
                } => {
                    visit(c1x, c1y);
                    visit(c2x, c2y);
                    visit(x, y);
                }
                PathOp::Close => {}
            }
        }
        if left > right {
            Rect2::new(0.0, 0.0, 0.0, 0.0)
        } else {
            Rect2::new(left, top, right, bottom)
        }
    }

    /// 展平为逐轮廓折线(消费 shape::tessellate_path)。
    /// `tolerance` 是三次曲线最大弦偏差(dp); 多边形轮廓与容差无关。
    pub fn polylines(&self, tolerance: f32) -> std::vec::Vec<std::vec::Vec<Vec>> {
        let mut contours = std::vec::Vec::new();
        let mut start = 0usize;
        for (i, op) in self.ops.iter().enumerate() {
            if i > 0 && matches!(op, PathOp::Move { .. }) {
                contours.push(self.contour_polyline(start, i, tolerance));
                start = i;
            }
        }
        if start < self.ops.len() {
            contours.push(self.contour_polyline(start, self.ops.len(), tolerance));
        }
        contours
    }

    fn contour_polyline(&self, from: usize, to: usize, tolerance: f32) -> std::vec::Vec<Vec> {
        let closed = self.ops[to - 1] == PathOp::Close;
        let mut points = shape::tessellate_path(&self.ops[from..to], tolerance);
        // PathMeasure 对闭合轮廓把 Close 当作真实直线段(Geo:186-189 同源语义)。
        if closed {
            if let (Some(first), Some(last)) = (points.first().copied(), points.last().copied()) {
                if first != last {
                    points.push(first);
                }
            }
        }
        points
    }
}

/// Compose `Rect.minDimension` / `maxDimension` 语义(goo 药丸消费)。
/// shape.rs 的固有函数只消费不改, 扩展在本地。
fn rect_min_dimension(rect: Rect2) -> f32 {
    kotlin_min_f32(rect.width(), rect.height())
}

fn rect_max_dimension(rect: Rect2) -> f32 {
    kotlin_max_f32(rect.width(), rect.height())
}

/// 已展平轮廓的等弧长度量(PathMeasure 对位物)。
/// 总长按段长 f32 累加, 取点按剩余弧长线性插值, 与 android PathMeasure 的
/// 直线段行为逐位一致; 三次曲线段取决于展平容差(语义对位点, 见文件头)。
struct ContourMeasure<'a> {
    points: &'a [Vec],
    length: f32,
}

impl<'a> ContourMeasure<'a> {
    fn new(points: &'a [Vec]) -> Self {
        let mut length = 0.0f32;
        for w in points.windows(2) {
            let dx = w[1].x - w[0].x;
            let dy = w[1].y - w[0].y;
            length += (dx * dx + dy * dy).sqrt();
        }
        Self { points, length }
    }

    /// `getPosTan(distance)`(:253-257): 越界钳到首末端点。
    fn position_at(&self, distance: f32) -> Vec {
        let mut remaining = distance;
        let last = self.points.len().saturating_sub(1);
        for i in 0..last {
            let a = self.points[i];
            let b = self.points[i + 1];
            let dx = b.x - a.x;
            let dy = b.y - a.y;
            let len = (dx * dx + dy * dy).sqrt();
            if remaining <= len || i + 1 == last {
                let t = if len > 0.0 {
                    (remaining / len).min(1.0)
                } else {
                    0.0
                };
                return Vec::new(a.x + dx * t, a.y + dy * t);
            }
            remaining -= len;
        }
        self.points.last().copied().unwrap_or(Vec::new(0.0, 0.0))
    }
}

/// 沿一个轮廓向中心投射 64 条射线, 得到轮廓到中心的距离(`uProfile`, :202-267)。
fn profile_contour(
    contour: &[Vec],
    center: Vec2d,
    profile: &mut [f32; LIQUID_GLASS_PROFILE_TURNS],
) {
    let step = 2.0 * std::f64::consts::PI / LIQUID_GLASS_PROFILE_TURNS as f64;
    let measure = ContourMeasure::new(contour);
    let length = measure.length as f64;
    // 基线是 Int max(TURNS*4, ceil(length).toInt())(:249): NaN ceil→toInt=0,
    // Int max 取 256; Rust f64::max 吞 NaN 返回 256 恰好同值, 故此处不用助手。
    let samples = (LIQUID_GLASS_PROFILE_TURNS as f64 * 4.0).max(length.ceil()) as usize;

    let point_at = |index: usize| -> Vec2d {
        // `(length * index / samples).toFloat()`(:254)逐字: f64 乘除后降 f32。
        let distance = (length * index as f64 / samples as f64) as f32;
        let p = measure.position_at(distance);
        Vec2d::new(p.x as f64 - center.x, p.y as f64 - center.y)
    };

    let mut previous = point_at(0);
    for index in 1..=samples {
        let next = point_at(index);
        cross_ray(previous, next, step, profile);
        previous = next;
    }
}

/// 相邻采样点构成的边对每个转折槽位求交(:220-244)。
fn cross_ray(from: Vec2d, to: Vec2d, step: f64, profile: &mut [f32; LIQUID_GLASS_PROFILE_TURNS]) {
    let start = from.direction();
    let mut span = to.direction() - start;
    if span > std::f64::consts::PI {
        span -= 2.0 * std::f64::consts::PI;
    } else if span <= -std::f64::consts::PI {
        span += 2.0 * std::f64::consts::PI;
    }
    let edge_x = to.x - from.x;
    let edge_y = to.y - from.y;
    let first = (kotlin_min_f64(start, start + span) / step).ceil() as i64;
    let last = (kotlin_max_f64(start, start + span) / step).floor() as i64;
    for turn in first..=last {
        let ray_x = (turn as f64 * step).cos();
        let ray_y = (turn as f64 * step).sin();
        let facing = ray_x * edge_y - ray_y * edge_x;
        // Dart 的 `%` 恒为非负(:236-237)。
        let slot = turn.rem_euclid(LIQUID_GLASS_PROFILE_TURNS as i64) as usize;
        profile[slot] = if facing.abs() < 1e-9 {
            kotlin_max_f64(from.distance(), to.distance()) as f32
        } else {
            ((from.x * edge_y - from.y * edge_x) / facing) as f32
        };
    }
}

/// 折线轮廓集合上的 `liquidGlassProfile`(:214-267)。
pub fn liquid_glass_profile(
    contours: &[std::vec::Vec<Vec>],
    center: Vec,
) -> [f32; LIQUID_GLASS_PROFILE_TURNS] {
    let mut profile = [0.0f32; LIQUID_GLASS_PROFILE_TURNS];
    let center = Vec2d::new(center.x as f64, center.y as f64);
    for contour in contours {
        // 单点轮廓: 基线 PathMeasure 长度 0, getPosTan 恒返该点,
        // cross 的 facing<1e-9 分支仍写入正对槽位(修复轮 1, 基线 :247-265)。
        // 空轮廓(无 Move)跳过: 基线空路径 measure 的 position 残留语义不复制。
        if !contour.is_empty() {
            profile_contour(contour, center, &mut profile);
        }
    }
    profile
}

/// 一个凸轮廓的自身中心与径向剖面(:270)。
#[derive(Debug, Clone, PartialEq)]
pub struct LiquidGlassContourProfile {
    pub center: Vec,
    pub radii: [f32; LIQUID_GLASS_PROFILE_TURNS],
}

/// Compose `Rect.center` 语义: `left + width / 2`。
fn compose_rect_center(rect: Rect2) -> Vec {
    Vec::new(
        rect.left + rect.width() / 2.0,
        rect.top + rect.height() / 2.0,
    )
}

/// `liquidGlassContourProfile`(:272-280): 轮廓包围盒中心 + 64 转折剖面。
/// 基线 require 条件以 panic 表达(有限且非空包围盒)。
pub fn liquid_glass_contour_profile(
    outline: &OutlinePath,
    tolerance: f32,
) -> LiquidGlassContourProfile {
    let bounds = outline.bounds();
    assert!(
        bounds.width() > 0.0
            && bounds.height() > 0.0
            && bounds.left.is_finite()
            && bounds.top.is_finite()
            && bounds.right.is_finite()
            && bounds.bottom.is_finite(),
        "An optical contour must have finite, nonempty bounds"
    );
    let center = compose_rect_center(bounds);
    let contours = outline.polylines(tolerance);
    LiquidGlassContourProfile {
        center,
        radii: liquid_glass_profile(&contours, center),
    }
}

// ---------------------------------------------------------------------
// 高光表(Geometry.kt:292-359)
// ---------------------------------------------------------------------

/// Dart `_shineAround`: 沿圆角周边的高光角度表(:293-300)。
const SHINE_AROUND: [[f64; 3]; 6] = [
    [1.53, 0.0, 0.68],
    [1.0, 0.0, 0.48],
    [0.3, 0.3, 0.38],
    [0.0, 1.0, 0.17],
    [0.0, 1.5, 0.07],
    [0.0, 2.0, 0.03],
];

/// Dart `_shineBands`: 由深及宽的高光环带(:303-313), 每项 (depth, width, share)。
const SHINE_BANDS: [[f64; 3]; 9] = [
    [0.0, 1.0 / 3.0, 1.0],
    [1.0 / 3.0, 1.0 / 3.0, 0.7],
    [2.0 / 3.0, 1.0 / 3.0, 0.47],
    [1.0, 2.0 / 3.0, 0.18],
    [5.0 / 3.0, 2.0 / 3.0, 0.12],
    [7.0 / 3.0, 2.0 / 3.0, 0.085],
    [3.0, 2.0 / 3.0, 0.065],
    [11.0 / 3.0, 2.0 / 3.0, 0.045],
    [13.0 / 3.0, 2.0 / 3.0, 0.035],
];

/// Dart `LiquidGlassRim._roundOf`(:316-317): 圆角半径不超过短边一半。
pub fn liquid_glass_round_of(size: Size2, radius: f32) -> f32 {
    kotlin_min_f32(
        kotlin_max_f32(0.0, radius),
        kotlin_min_f32(size.width, size.height) / 2.0,
    )
}

/// Dart `LiquidGlassRim._turns`(:323-336): 从 +x 到 +y 的高光转折表。
pub fn liquid_glass_shine_turns(size: Size2, round: f32) -> std::vec::Vec<(f64, f64)> {
    let half_width = size.width as f64 / 2.0;
    let half_height = size.height as f64 / 2.0;
    let mut turns: std::vec::Vec<(f64, f64)> =
        std::vec::Vec::with_capacity(1 + SHINE_AROUND.len() + 1);
    turns.push((0.0, 1.0));
    for entry in SHINE_AROUND {
        let along = entry[0];
        let down = entry[1];
        let lit = entry[2];
        let turn = (half_width - kotlin_min_f64(along * round as f64, half_width))
            .atan2(half_height - kotlin_min_f64(down * round as f64, half_height));
        let last = turns.last().unwrap().0;
        turns.push((kotlin_max_f64(last, turn), lit));
    }
    turns.push((std::f64::consts::PI / 2.0, 0.0));
    turns
}

/// Dart `LiquidGlassRim._uniforms`(:345-359): 40 float
/// (uShineTurns 8 / uShineLit 8 / uShineEnds 12 / uShineShares 12)。
pub fn liquid_glass_shine_uniforms(size: Size2, shine: f32, radius: f32) -> [f32; 40] {
    let round = liquid_glass_round_of(size, radius);
    let turns = liquid_glass_shine_turns(size, round);
    let ends: std::vec::Vec<f64> = SHINE_BANDS.iter().map(|band| band[0] + band[1]).collect();
    let mut values = std::vec::Vec::with_capacity(turns.len() * 2 + LIQUID_GLASS_SHINE_SLOTS * 2);
    for (turn, _) in &turns {
        values.push(*turn as f32);
    }
    for (_, lit) in &turns {
        values.push((shine as f64 * lit) as f32);
    }
    for index in 0..LIQUID_GLASS_SHINE_SLOTS {
        values.push(ends[index.min(ends.len() - 1)] as f32);
    }
    for index in 0..LIQUID_GLASS_SHINE_SLOTS {
        values.push(if index < SHINE_BANDS.len() {
            SHINE_BANDS[index][2] as f32
        } else {
            0.0
        });
    }
    let mut out = [0.0f32; 40];
    out.copy_from_slice(&values);
    out
}

// ---------------------------------------------------------------------
// goo 药丸(Geometry.kt:361-409)
// ---------------------------------------------------------------------

/// Flutter `GooSurface` 的药丸布局(LiquidGlassShader.kt:201-206)。
#[derive(Debug, Clone, PartialEq)]
pub struct Goo {
    pub pills: std::vec::Vec<Rect2>,
    pub blends: std::vec::Vec<f64>,
    pub first_radius: Option<f64>,
}

/// Dart `LiquidGlassGoo._uniforms`(:369-409): 68 float
/// (uPills 24 / uGoo 8 / uPillCurves 24 / uPillCenters 12)。
pub fn liquid_glass_goo_uniforms(
    pills: &[Rect2],
    blends: &[f64],
    first_radius: Option<f64>,
) -> [f32; 68] {
    let octants: std::vec::Vec<LiquidGlassOctant> = (0..LIQUID_GLASS_GOO_PILLS)
        .map(|index| {
            if index < pills.len() {
                let pill = pills[index];
                superellipse_octant(
                    rect_max_dimension(pill) as f64 / 2.0,
                    rect_min_dimension(pill) as f64 / 2.0,
                )
            } else {
                no_octant()
            }
        })
        .collect();
    let mut values: std::vec::Vec<f32> =
        std::vec::Vec::with_capacity(LIQUID_GLASS_GOO_PILLS * 10 + 8);
    for index in 0..LIQUID_GLASS_GOO_PILLS {
        if index < pills.len() {
            let pill = pills[index];
            let center = compose_rect_center(pill);
            values.push(center.x);
            values.push(center.y);
            values.push(pill.width() / 2.0);
            values.push(pill.height() / 2.0);
        } else {
            values.extend_from_slice(&[0.0, 0.0, 0.0, 0.0]);
        }
    }
    values.push(pills.len() as f32);
    for index in 1..LIQUID_GLASS_GOO_PILLS {
        values.push(if index < pills.len() {
            blends[index - 1] as f32
        } else {
            0.0
        });
    }
    values.push(first_radius.unwrap_or(0.0) as f32);
    values.push(0.0);
    for octant in &octants {
        values.push(octant.n as f32);
        values.push(octant.joint.x);
        values.push(octant.joint.y);
        values.push(octant.radius as f32);
    }
    for octant in &octants {
        values.push(octant.center.x);
        values.push(octant.center.y);
    }
    let mut out = [0.0f32; 68];
    out.copy_from_slice(&values);
    out
}

// ---------------------------------------------------------------------
// 降级光学矩阵(Geometry.kt:411-429)
// ---------------------------------------------------------------------

/// Dart `_optics`: 饱和度与亮度合成的 4x5 色彩矩阵(20 float)。
pub fn liquid_glass_optics_matrix(saturation: f64, brightness: f64) -> [f32; 20] {
    let red = 0.2126 * brightness;
    let green = 0.7152 * brightness;
    let blue = 0.0722 * brightness;
    let rest = 1.0 - saturation;
    let kept = saturation * brightness;
    [
        (red * rest + kept) as f32,
        (green * rest) as f32,
        (blue * rest) as f32,
        0.0,
        0.0,
        (red * rest) as f32,
        (green * rest + kept) as f32,
        (blue * rest) as f32,
        0.0,
        0.0,
        (red * rest) as f32,
        (green * rest) as f32,
        (blue * rest + kept) as f32,
        0.0,
        0.0,
        0.0,
        0.0,
        0.0,
        1.0,
        0.0,
    ]
}
// ---------------------------------------------------------------------
// 精确轮廓描述符(LiquidGlassExactContour.kt)
// ---------------------------------------------------------------------

/// 路径身份分配器: 基线用对象引用(`===`)判定轮廓/描述符同一性,
/// 桌面用单调递增 id 对位(Clone 保留 id, 新建分配新 id)。
fn next_identity() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// 实际 Float 路径命令的描述符(ExactContour.kt:26-45)。
/// format 1: buildPath 的 16 三次 + 收尾直线; format 2: 单闭合 Path 的
/// 至多 17 段混合三次/直线, 每段绕中心单调。
#[derive(Debug, Clone)]
pub struct LiquidGlassExactContour {
    pub operations: std::vec::Vec<PathOp>,
    pub center_px: Vec,
    pixels: [f32; LIQUID_GLASS_EXACT_FLOATS],
    id: u64,
}

impl LiquidGlassExactContour {
    pub fn id(&self) -> u64 {
        self.id
    }

    /// `pack(density)`(:31-45): 像素折 dp。slot 1(中心与格式头)只折前两位,
    /// slot 0 与偶数 slot 折满四位, 其余奇数 slot 只折前两位。
    pub fn pack(&self, density: f32) -> Option<[f32; LIQUID_GLASS_EXACT_FLOATS]> {
        if !density.is_finite() || density <= 0.0 {
            return None;
        }
        let mut packed = self.pixels;
        for slot in 0..36 {
            let base = slot * 4;
            if slot == 1 {
                continue;
            }
            packed[base] /= density;
            packed[base + 1] /= density;
            if slot == 0 || slot % 2 == 0 {
                packed[base + 2] /= density;
                packed[base + 3] /= density;
            }
        }
        if packed.iter().all(|v| v.is_finite()) {
            Some(packed)
        } else {
            None
        }
    }

    /// `fromPath`(:49-90): 读实际路径, 拒绝多轮廓/未闭合/不连续/超 19 指令。
    /// 桌面路径本身就是指令序列, PathIterator 回放语义直接内联。
    pub fn from_path(path: &OutlinePath) -> Option<Self> {
        let mut operations: std::vec::Vec<PathOp> = std::vec::Vec::new();
        let mut move_pt: Option<Vec> = None;
        let mut previous: Option<Vec> = None;
        let mut closed = false;
        for op in &path.ops {
            match *op {
                PathOp::Move { x, y } => {
                    if move_pt.is_some() || closed {
                        return None;
                    }
                    move_pt = Some(Vec::new(x, y));
                    previous = move_pt;
                    operations.push(PathOp::Move { x, y });
                }
                PathOp::Line { x, y } => {
                    // 基线 :65 检查 previous 缺失/已闭合/previous != 段起点;
                    // 指令序列构建的路径里迭代器回放段起点恒等 previous,
                    // 前两条是唯一可失败条件。
                    if previous.is_none() || closed {
                        return None;
                    }
                    previous = Some(Vec::new(x, y));
                    operations.push(PathOp::Line { x, y });
                }
                PathOp::Cubic {
                    c1x,
                    c1y,
                    c2x,
                    c2y,
                    x,
                    y,
                } => {
                    if previous.is_none() || closed {
                        return None;
                    }
                    previous = Some(Vec::new(x, y));
                    operations.push(PathOp::Cubic {
                        c1x,
                        c1y,
                        c2x,
                        c2y,
                        x,
                        y,
                    });
                }
                PathOp::Close => {
                    let start = move_pt?;
                    if previous.is_none() || closed {
                        return None;
                    }
                    // Close 在终点不等于 Move 时是一条真实直边(:78-79)。
                    if previous != Some(start) {
                        operations.push(PathOp::Line {
                            x: start.x,
                            y: start.y,
                        });
                    }
                    operations.push(PathOp::Close);
                    closed = true;
                }
            }
            if operations.len() > 19 {
                return None;
            }
        }
        if !closed {
            return None;
        }
        Self::from_mixed_operations(&operations, compose_rect_center(path.bounds()))
    }

    /// `fromMixedOperations`(:92-149): format 2, 至多 17 段混合命令。
    fn from_mixed_operations(operations: &[PathOp], center: Vec) -> Option<Self> {
        let move_op = match operations.first() {
            Some(PathOp::Move { x, y }) => Vec::new(*x, *y),
            _ => return None,
        };
        if operations.len() < 3 {
            return None;
        }
        let segments = &operations[1..operations.len() - 1];
        if operations.last() != Some(&PathOp::Close)
            || !(1..=17).contains(&segments.len())
            || !center.x.is_finite()
            || !center.y.is_finite()
        {
            return None;
        }
        let mut packed = [0.0f32; LIQUID_GLASS_EXACT_FLOATS];
        packed[0] = move_op.x;
        packed[1] = move_op.y;
        packed[2] = center.x;
        packed[3] = center.y;
        packed[4] = segments.len() as f32;
        packed[5] = -1.0; // v1 的收尾直线索引对 v2 无意义(:104)。
        packed[6] = 2.0;
        let mut line_mask: i32 = 0;
        let mut previous = move_op;
        let mut total_span = 0.0f64;
        for (index, operation) in segments.iter().enumerate() {
            let end;
            let controls: [Vec; 4];
            match *operation {
                PathOp::Cubic {
                    c1x,
                    c1y,
                    c2x,
                    c2y,
                    x,
                    y,
                } => {
                    end = Vec::new(x, y);
                    controls = [previous, Vec::new(c1x, c1y), Vec::new(c2x, c2y), end];
                    if !monotone_ray(&controls, center) {
                        return None;
                    }
                }
                PathOp::Line { x, y } => {
                    end = Vec::new(x, y);
                    controls = [previous, previous, end, end];
                    line_mask |= 1 << index;
                    if previous != end {
                        let x0 = previous.x as f64 - center.x as f64;
                        let y0 = previous.y as f64 - center.y as f64;
                        let cross = x0 * (end.y as f64 - previous.y as f64)
                            - y0 * (end.x as f64 - previous.x as f64);
                        if !cross.is_finite() || cross <= 0.0 {
                            return None;
                        }
                    }
                }
                _ => return None,
            }
            let (start_angle, span) = segment_span(previous, end, center);
            if !span.is_finite() || span < -1e-6f32 || span > std::f32::consts::PI {
                return None;
            }
            total_span += span as f64;
            let base = 8 + index * 8;
            packed[base] = controls[1].x;
            packed[base + 1] = controls[1].y;
            packed[base + 2] = controls[2].x;
            packed[base + 3] = controls[2].y;
            packed[base + 4] = end.x;
            packed[base + 5] = end.y;
            packed[base + 6] = start_angle;
            packed[base + 7] = start_angle + span;
            previous = end;
        }
        if previous != move_op || (total_span - 2.0 * std::f64::consts::PI).abs() > 1e-4 {
            return None;
        }
        // 17 个 mask 位全部可被 Float 精确表示(:146)。
        packed[7] = line_mask as f32;
        if packed.iter().any(|v| !v.is_finite()) {
            return None;
        }
        Some(Self {
            operations: operations.to_vec(),
            center_px: center,
            pixels: packed,
            id: next_identity(),
        })
    }

    /// `from`(:151-205): format 1(buildPath 的 19 指令), 否则退回混合。
    pub fn from(operations: &[PathOp], center: Vec) -> Option<Self> {
        let move_op = match operations.first() {
            Some(PathOp::Move { x, y }) => Vec::new(*x, *y),
            _ => return None,
        };
        let format1_shape = operations.len() == 19
            && operations.last() == Some(&PathOp::Close)
            && operations[1..17]
                .iter()
                .all(|op| matches!(op, PathOp::Cubic { .. }))
            && matches!(operations[17], PathOp::Line { .. });
        if !format1_shape || !center.x.is_finite() || !center.y.is_finite() {
            return Self::from_mixed_operations(operations, center);
        }
        let closing = match operations[17] {
            PathOp::Line { x, y } => Vec::new(x, y),
            _ => unreachable!(),
        };
        if closing.x != move_op.x || closing.y != move_op.y {
            return None;
        }
        let mut packed = [0.0f32; LIQUID_GLASS_EXACT_FLOATS];
        packed[0] = move_op.x;
        packed[1] = move_op.y;
        packed[2] = center.x;
        packed[3] = center.y;
        packed[4] = 17.0;
        packed[5] = 16.0; // 末段是真实 Line, 不是补造的三次(:167)。
        packed[6] = 1.0;
        let mut previous = move_op;
        for index in 0..17 {
            let op = operations[index + 1];
            let end;
            let controls: [Vec; 4];
            match op {
                PathOp::Cubic {
                    c1x,
                    c1y,
                    c2x,
                    c2y,
                    x,
                    y,
                } => {
                    end = Vec::new(x, y);
                    controls = [previous, Vec::new(c1x, c1y), Vec::new(c2x, c2y), end];
                    if !monotone_ray(&controls, center) {
                        return None;
                    }
                }
                PathOp::Line { x, y } => {
                    end = Vec::new(x, y);
                    controls = [previous, previous, end, end];
                }
                _ => return None,
            }
            let (start_angle, span) = segment_span(previous, end, center);
            // 微小的反向收尾修正保留; 反向三次不支持(:190-191)。
            if index < 16 && (span < -1e-6f32 || span > std::f32::consts::PI) {
                return None;
            }
            let base = 8 + index * 8;
            packed[base] = controls[1].x;
            packed[base + 1] = controls[1].y;
            packed[base + 2] = controls[2].x;
            packed[base + 3] = controls[2].y;
            packed[base + 4] = end.x;
            packed[base + 5] = end.y;
            packed[base + 6] = start_angle;
            packed[base + 7] = start_angle + span;
            previous = end;
        }
        if packed.iter().any(|v| !v.is_finite()) {
            return None;
        }
        Some(Self {
            operations: operations.to_vec(),
            center_px: center,
            pixels: packed,
            id: next_identity(),
        })
    }
}

/// 段的起始角与绕中心张角(:132-136 / :186-189), Float 运算序逐字。
fn segment_span(previous: Vec, end: Vec, center: Vec) -> (f32, f32) {
    let start_angle = (previous.y - center.y).atan2(previous.x - center.x);
    let mut span = (end.y - center.y).atan2(end.x - center.x) - start_angle;
    if span > std::f32::consts::PI {
        span -= (2.0 * std::f64::consts::PI) as f32;
    }
    if span < -std::f32::consts::PI {
        span += (2.0 * std::f64::consts::PI) as f32;
    }
    (start_angle, span)
}

/// cross(B-center, B') 在整个三次区间上的 Bernstein 充分界(:208-227)。
/// 基线 private; 桌面公开供契约测试直接锁负例(brief 义务 4②)。
pub fn monotone_ray(points: &[Vec; 4], center: Vec) -> bool {
    let choose3 = [1.0f64, 3.0, 3.0, 1.0];
    let choose2 = [1.0f64, 2.0, 1.0];
    let choose5 = [1.0f64, 5.0, 10.0, 10.0, 5.0, 1.0];
    let mut coefficients = [0.0f64; 6];
    let mut scale = 1.0f64;
    for i in 0..4 {
        let x = points[i].x as f64 - center.x as f64;
        let y = points[i].y as f64 - center.y as f64;
        scale = kotlin_max_f64(scale, x * x + y * y);
        for j in 0..3 {
            let dx = 3.0 * (points[j + 1].x as f64 - points[j].x as f64);
            let dy = 3.0 * (points[j + 1].y as f64 - points[j].y as f64);
            coefficients[i + j] += (x * dy - y * dx) * choose3[i] * choose2[j] / choose5[i + j];
        }
    }
    // 只吸收 Float 构造舍入, 不吸收有意义的角度反转(:224-226)。
    coefficients
        .iter()
        .all(|c| c.is_finite() && *c >= -scale * 1e-7)
        && coefficients.iter().any(|c| c.abs() > scale * 1e-10)
}

// ---------------------------------------------------------------------
// 轮廓缓存与描述符身份(LiquidGlassExactContour.kt:231-257)
// ---------------------------------------------------------------------

/// 一份原始指令列表同时创建 CPU 路径与可选光学描述符(:232-237)。
#[derive(Debug, Clone)]
pub struct LiquidGlassContourOutline {
    pub operations: std::vec::Vec<PathOp>,
    pub path: OutlinePath,
    pub exact: Option<LiquidGlassExactContour>,
}

impl LiquidGlassContourOutline {
    pub fn new(operations: std::vec::Vec<PathOp>) -> Self {
        let path = OutlinePath::new(operations.clone());
        let exact = LiquidGlassExactContour::from(&operations, compose_rect_center(path.bounds()));
        Self {
            operations,
            path,
            exact,
        }
    }
}

/// 每形状小缓存(:240-257): 布局与效果请求同一份已解析几何。
/// 基线 @Synchronized + 引用相等; 桌面单线程消费 + id 相等。
#[derive(Debug, Default)]
pub struct LiquidGlassContourCache {
    entries: std::vec::Vec<(Rect2, Radii, LiquidGlassContourOutline)>,
}

impl LiquidGlassContourCache {
    /// `obtain`(:245-252): 命中即复用, 容量 4, 逐出最旧。
    pub fn obtain(&mut self, bounds: Rect2, radii: Radii) -> &LiquidGlassContourOutline {
        if let Some(index) = self
            .entries
            .iter()
            .position(|(b, r, _)| boxed_rect_eq(*b, bounds) && radii_eq(r, &radii))
        {
            return &self.entries[index].2;
        }
        let result = LiquidGlassContourOutline::new(shape::build_path(bounds, radii));
        if self.entries.len() == 4 {
            self.entries.remove(0);
        }
        self.entries.push((bounds, radii, result));
        &self.entries.last().unwrap().2
    }

    /// `exactContoursFor`(:255-256): 只对本缓存产出的同一 outline 生效。
    pub fn exact_contours_for(
        &self,
        path: &OutlinePath,
    ) -> Option<std::vec::Vec<LiquidGlassExactContour>> {
        self.entries
            .iter()
            .find(|(_, _, outline)| outline.path.id() == path.id())
            .and_then(|(_, _, outline)| outline.exact.clone())
            .map(|exact| vec![exact])
    }
}

/// Kotlin 装箱 `Float.equals` 语义(data class 生成的 equals 走此路):
/// NaN==NaN 为真(floatToIntBits 归一化 NaN), +0.0 与 -0.0 不等。
/// Rust PartialEq 恰好相反, 缓存键必须走本式(修复轮 1)。
fn boxed_float_eq(a: f32, b: f32) -> bool {
    if a.is_nan() && b.is_nan() {
        return true;
    }
    a.to_bits() == b.to_bits()
}

/// Rect2 的 data class 相等(LiquidGlassSuperellipse.Rect2 四 Float 字段)。
fn boxed_rect_eq(a: Rect2, b: Rect2) -> bool {
    boxed_float_eq(a.left, b.left)
        && boxed_float_eq(a.top, b.top)
        && boxed_float_eq(a.right, b.right)
        && boxed_float_eq(a.bottom, b.bottom)
}

/// Compose `Size` 相等: value class 把 width/height 各以原始位(toRawBits)
/// 打包进 Long 比较 → 同载荷 NaN 相等、异载荷 NaN 不等、±0 不等。
/// 注意与装箱 Float.equals(归一化 NaN)不同口径(修复轮 2)。
fn compose_size_eq(a: Size2, b: Size2) -> bool {
    a.width.to_bits() == b.width.to_bits() && a.height.to_bits() == b.height.to_bits()
}

/// DockPlatterShape.Key(size, layoutDirection, density) 的相等
/// (DockPlatterShape.kt:18): size 走 Compose Size 原始位;
/// density 是 data class 的 Float 属性, 走装箱 Float.equals
/// (NaN==NaN 真, ±0 不等); layoutDirection 桌面对称布局省略(已记档)。
fn platter_key_eq(a: (Size2, f32), b: (Size2, f32)) -> bool {
    compose_size_eq(a.0, b.0) && boxed_float_eq(a.1, b.1)
}

/// Radii 的 data class 相等(ExactContour.kt:241 键语义, 八 Float 字段装箱比较)。
fn radii_eq(a: &Radii, b: &Radii) -> bool {
    boxed_float_eq(a.top_left.width, b.top_left.width)
        && boxed_float_eq(a.top_left.height, b.top_left.height)
        && boxed_float_eq(a.top_right.width, b.top_right.width)
        && boxed_float_eq(a.top_right.height, b.top_right.height)
        && boxed_float_eq(a.bottom_right.width, b.bottom_right.width)
        && boxed_float_eq(a.bottom_right.height, b.bottom_right.height)
        && boxed_float_eq(a.bottom_left.width, b.bottom_left.width)
        && boxed_float_eq(a.bottom_left.height, b.bottom_left.height)
}

// ---------------------------------------------------------------------
// 保留剖面(LiquidGlassOutlineProfile.kt:5-15)
// ---------------------------------------------------------------------

/// 保留形状条目持有的 dp 路径剖面; 描述符身份把缓存剖面与产出它的
/// 实际 CPU 轮廓绑定(:12-14)。lazy 语义用 OnceCell 对位。
#[derive(Debug)]
pub struct LiquidGlassCachedOutlineProfile {
    pub path: OutlinePath,
    exact_contour_id: Option<u64>,
    tolerance: f32,
    profile: std::cell::OnceCell<LiquidGlassContourProfile>,
}

impl LiquidGlassCachedOutlineProfile {
    /// `exactContour` 闭包以已解析的 id 快照传入(基线 lazy 引用同一 exact)。
    pub fn new(path: OutlinePath, exact_contour_id: Option<u64>, tolerance: f32) -> Self {
        Self {
            path,
            exact_contour_id,
            tolerance,
            profile: std::cell::OnceCell::new(),
        }
    }

    fn profile(&self) -> &LiquidGlassContourProfile {
        self.profile
            .get_or_init(|| liquid_glass_contour_profile(&self.path, self.tolerance))
    }

    /// `matchingProfile`(:13-14): outline 与 contour 双身份都命中才复用。
    pub fn matching_profile(
        &self,
        outline: &OutlinePath,
        contour: Option<&LiquidGlassExactContour>,
    ) -> Option<&LiquidGlassContourProfile> {
        if outline.id() == self.path.id() {
            if let (Some(contour), Some(expected)) = (contour, self.exact_contour_id) {
                if contour.id() == expected {
                    return Some(self.profile());
                }
            }
        }
        None
    }
}

// ---------------------------------------------------------------------
// 双凸轮廓形状接口(LiquidGlassDualContourShape.kt:14-20)
// ---------------------------------------------------------------------

/// 两条凸光学轮廓, 各自节点局部像素; morph 期间可能断开,
/// 不共享单一中心/径向剖面。CPU 裁剪仍由 create_outline 负责。
/// 基线 Compose Shape 接口的桌面形态: 布局方向对光学轮廓无影响
/// (Dock 语言菜单双胶囊为对称布局), 保留参数以对齐签名语义。
pub trait LiquidGlassDualContourShape {
    /// 返回 (first, second) 两条像素路径。
    fn create_optical_contours(&self, size: Size2, density: f32) -> (OutlinePath, OutlinePath);
}

// ---------------------------------------------------------------------
// FlClashGlassShape(FlClashGlassShape.kt:10-22)
// ---------------------------------------------------------------------

/// 菜单/警告载体参照 AppRadius/RSuperellipse, 不是普通圆角盒。
#[derive(Debug, Default)]
pub struct FlClashGlassShape {
    pub radius_dp: f32,
    contours: LiquidGlassContourCache,
}

impl FlClashGlassShape {
    pub fn new(radius_dp: f32) -> Self {
        Self {
            radius_dp,
            contours: LiquidGlassContourCache::default(),
        }
    }

    /// `createOutline`(:13-19): radius=(radiusDp*density).coerceIn(0, minDim/2),
    /// 路径在像素域, 经缓存与光学描述符同源。
    pub fn create_outline(&mut self, size: Size2, density: f32) -> &LiquidGlassContourOutline {
        let radius = (self.radius_dp * density).clamp(0.0, size.min_dimension() / 2.0);
        self.contours.obtain(
            Rect2::new(0.0, 0.0, size.width, size.height),
            Radii::make_radius(radius),
        )
    }

    pub fn exact_contours_for(
        &self,
        path: &OutlinePath,
    ) -> Option<std::vec::Vec<LiquidGlassExactContour>> {
        self.contours.exact_contours_for(path)
    }
}

// ---------------------------------------------------------------------
// kyant 连续曲率胶囊(third-party io.github.kyant0:shapes:1.2.1,
// Capsule.kt + RoundedRectangleOutline.kt + ContinuousCurvatureRoundedRectangleCornerBuilder.kt)
// ---------------------------------------------------------------------

// 常量逐字对 KyantCornerBuilder.kt:172-174(十进制字面量, 非 sqrt 表达式)。
// approx_constant: 基线依赖 io.github.kyant0:shapes:1.2.1 在上述位置写的是十进制字面量, 按裁决 5 保留;
// 三者与 std::f64::consts 的 SQRT_2、FRAC_PI_4、FRAC_1_SQRT_2 位模式相同, 两种写法数值无差别。
#[allow(clippy::approx_constant)]
const KYANT_SQRT_2: f64 = 1.4142135623730951;
#[allow(clippy::approx_constant)]
const KYANT_FRAC_PI_4: f64 = 0.7853981633974483;
#[allow(clippy::approx_constant)]
const KYANT_FRAC_1_SQRT_2: f64 = 0.7071067811865476;

/// ContinuousCurvatureRoundedRectangleCornerBuilder(:10-148)。
/// extendedFraction=2/3, arcFraction=0.5 的 Default 实例。
struct KyantCornerBuilder {
    theta_cos: f64,
    theta_sin: f64,
    cot: f64,
    cos2: f64,
    sin2: f64,
    sin3: f64,
    k0: f64,
    k1: f64,
    k2: f64,
    k3: f64,
    extended_fraction: f64,
}

impl KyantCornerBuilder {
    fn default_instance() -> Self {
        let extended_fraction = 2.0 / 3.0;
        let arc_fraction = 0.5;
        let theta = (1.0 - arc_fraction) * KYANT_FRAC_PI_4;
        let cos = theta.cos();
        let sin = theta.sin();
        let cot = 1.0 / theta.tan();
        let cos2 = cos * cos;
        let sin2 = sin * sin;
        let cos3 = cos2 * cos;
        let sin3 = sin2 * sin;
        let k0 = 27.0 * (KYANT_SQRT_2 - 6.0 * cos + 6.0 * KYANT_SQRT_2 * cos2 - 4.0 * cos3) * cot
            + 2.0
                * sin
                * (-9.0
                    + 2.0 * (KYANT_SQRT_2 - 2.0 * sin) * sin3
                    + 2.0 * KYANT_SQRT_2 * cos * (9.0 + sin2)
                    - 2.0 * cos2 * (9.0 + 2.0 * sin2));
        let k1 = -81.0
            * (-2.0
                + KYANT_SQRT_2
                + 4.0 * (-1.0 + KYANT_SQRT_2) * cos
                + 2.0 * (-2.0 + KYANT_SQRT_2) * cos2)
            * cot
            - 4.0
                * sin
                * (-9.0
                    + 9.0 * KYANT_SQRT_2
                    + KYANT_SQRT_2 * sin3
                    + (-2.0 + KYANT_SQRT_2) * cos * (9.0 + sin2));
        let k2 = 9.0
            * (9.0 * (-4.0 + 3.0 * KYANT_SQRT_2 + (-6.0 + 4.0 * KYANT_SQRT_2) * cos) * cot
                + (-6.0 + 4.0 * KYANT_SQRT_2) * sin);
        let k3 = 27.0 * (10.0 - 7.0 * KYANT_SQRT_2) * cot;
        Self {
            theta_cos: cos,
            theta_sin: sin,
            cot,
            cos2,
            sin2,
            sin3,
            k0,
            k1,
            k2,
            k3,
            extended_fraction,
        }
    }

    /// `getCornerBezierPoints(tH, tV)`(:49-58): 端点组合走缓存, 其余现算。
    /// 桌面每次构建缓存代价可忽略, 但语义分支保留。
    fn corner_bezier_points(&self, t_h: f64, t_v: f64) -> [f64; 20] {
        if t_h == t_v {
            self.build_even(t_h)
        } else {
            self.build_uneven(t_h, t_v)
        }
    }

    /// `buildEvenCornerBezierPoints`(:68-98)。
    fn build_even(&self, t: f64) -> [f64; 20] {
        let k = self.extended_fraction * t;
        let kappa = solve_cubic_single(
            self.k3,
            self.k2,
            self.k1 + 8.0 * (-k) * self.sin3 * self.theta_sin,
            self.k0,
        );
        let x3 = KYANT_FRAC_1_SQRT_2 + (-KYANT_FRAC_1_SQRT_2 + self.theta_sin) / kappa;
        let y3 = 1.0 - KYANT_FRAC_1_SQRT_2 + (KYANT_FRAC_1_SQRT_2 - self.theta_cos) / kappa;
        let x2 = x3 - y3 * self.cot;
        let x1 = x2 - 1.5 * kappa * y3 * y3 / self.sin3;
        let x0 = -k;
        let x6 = 1.0 - y3;
        let y6 = 1.0 - x3;
        let y7 = 1.0 - x2;
        let y8 = 1.0 - x1;
        let y9 = 1.0 - x0;
        let a = 1.5 * kappa;
        let g = self.cos2 - self.sin2;
        let x36 = x6 - x3;
        let y36 = y6 - y3;
        let c = -(self.theta_cos * y36 - self.theta_sin * x36);
        let lambda = (-g + (g * g - 4.0 * a * c).sqrt()) / (2.0 * a);
        let x4 = x3 + lambda * self.theta_cos;
        let y4 = y3 + lambda * self.theta_sin;
        let x5 = x6 - lambda * self.theta_sin;
        let y5 = y6 - lambda * self.theta_cos;
        [
            x0, 0.0, x1, 0.0, x2, 0.0, x3, y3, x4, y4, x5, y5, x6, y6, 1.0, y7, 1.0, y8, 1.0, y9,
        ]
    }

    /// `buildUnevenCornerBezierPoints`(:100-142)。
    fn build_uneven(&self, t_h: f64, t_v: f64) -> [f64; 20] {
        let k_h = self.extended_fraction * t_h;
        let k_v = self.extended_fraction * t_v;
        let kappa3 = solve_cubic_single(
            self.k3,
            self.k2,
            self.k1 + 8.0 * (-k_h) * self.sin3 * self.theta_sin,
            self.k0,
        );
        let kappa6 = solve_cubic_single(
            self.k3,
            self.k2,
            self.k1 + 8.0 * (-k_v) * self.sin3 * self.theta_sin,
            self.k0,
        );
        let x3 = KYANT_FRAC_1_SQRT_2 + (-KYANT_FRAC_1_SQRT_2 + self.theta_sin) / kappa3;
        let y3 = 1.0 - KYANT_FRAC_1_SQRT_2 + (KYANT_FRAC_1_SQRT_2 - self.theta_cos) / kappa3;
        let x2 = x3 - y3 * self.cot;
        let x1 = x2 - 1.5 * kappa3 * y3 * y3 / self.sin3;
        let x0 = -k_h;
        let x3p = KYANT_FRAC_1_SQRT_2 + (-KYANT_FRAC_1_SQRT_2 + self.theta_sin) / kappa6;
        let y3p = 1.0 - KYANT_FRAC_1_SQRT_2 + (KYANT_FRAC_1_SQRT_2 - self.theta_cos) / kappa6;
        let x2p = x3p - y3p * self.cot;
        let x1p = x2p - 1.5 * kappa6 * y3p * y3p / self.sin3;
        let x0p = -k_v;
        let x6 = 1.0 - y3p;
        let y6 = 1.0 - x3p;
        let y7 = 1.0 - x2p;
        let y8 = 1.0 - x1p;
        let y9 = 1.0 - x0p;
        let a = 1.5 * kappa3;
        let b = 1.5 * kappa6;
        let g = self.cos2 - self.sin2;
        let x36 = x6 - x3;
        let y36 = y6 - y3;
        let c = -(self.theta_cos * y36 - self.theta_sin * x36);
        let d = self.theta_sin * y36 - self.theta_cos * x36;
        let p = 2.0 * (d / b);
        let q = g * g * g / (a * b * b);
        let r = (a * d * d + c * g * g) / (a * b * b);
        let lambda6 = solve_depressed_quartic_single(p, q, r);
        let lambda3 = (-d - b * lambda6 * lambda6) / g;
        let x4 = x3 + lambda3 * self.theta_cos;
        let y4 = y3 + lambda3 * self.theta_sin;
        let x5 = x6 - lambda6 * self.theta_sin;
        let y5 = y6 - lambda6 * self.theta_cos;
        [
            x0, 0.0, x1, 0.0, x2, 0.0, x3, y3, x4, y4, x5, y5, x6, y6, 1.0, y7, 1.0, y8, 1.0, y9,
        ]
    }
}

/// `solveCubicSingle`(:150-156)。
fn solve_cubic_single(a: f64, b: f64, c: f64, d: f64) -> f64 {
    let f = ((3.0 * c / a) - (b * b) / (a * a)) / 3.0;
    let g = ((2.0 * b * b * b) / (a * a * a) - (9.0 * b * c) / (a * a) + (27.0 * d) / a) / 27.0;
    let h = g * g / 4.0 + f * f * f / 27.0;
    let sqrt_h = h.sqrt();
    (-g / 2.0 + sqrt_h).cbrt() + (-g / 2.0 - sqrt_h).cbrt() - b / (3.0 * a)
}

/// `solveDepressedQuarticSingle`(:158-170)。
fn solve_depressed_quartic_single(p: f64, q: f64, r: f64) -> f64 {
    let b = -p / 2.0;
    let c = -r;
    let d = r * p / 2.0 - q * q / 8.0;
    let f = ((3.0 * c) - (b * b)) / 3.0;
    let g = ((2.0 * b * b * b) - (9.0 * b * c) + (27.0 * d)) / 27.0;
    let r = (-f * f * f / 27.0).sqrt();
    let phi = (-g / (2.0 * r)).acos();
    let y = 2.0 * (-f / 3.0).sqrt() * (phi / 3.0).cos();
    let z = y - b / 3.0;
    let u = (2.0 * z - p).sqrt();
    (u - (u * u - 4.0 * (z + q / (2.0 * u))).sqrt()) / 2.0
}

/// kyant Capsule(Continuous) 的 createOutline 三分支
/// (Capsule.kt:29-37 + RoundedRectangleOutline.kt:13-46)。
/// radius=0 → Rectangle; 正方形满圆角或 Circular → Rounded;
/// 其余 → Generic 连续曲率路径。Dock platter 实际消费 Generic 分支
/// (宽>高), 桌面返回像素指令序列; Rectangle/Rounded 分支返回 None
/// 表示非 Generic(调用方走圆形 SDF/矩形路径, 对位 circularGlassCornerRadii)。
pub fn capsule_continuous_path(size: Size2) -> Option<std::vec::Vec<PathOp>> {
    let width = size.width;
    let height = size.height;
    let radius = size.min_dimension() * 0.5;
    let max_radius = size.min_dimension() * 0.5;
    if radius == 0.0 || (width == height && radius >= max_radius) {
        return None;
    }
    Some(continuous_curvature_rounded_rectangle_ops(
        width, height, radius,
    ))
}

/// `continuousCurvatureRoundedRectanglePath`(RoundedRectangleOutline.kt:88-186),
/// 12 三次 + 3 直线 + Close, Double 中间量 + Float 写入逐字。
fn continuous_curvature_rounded_rectangle_ops(
    width: f32,
    height: f32,
    radius: f32,
) -> std::vec::Vec<PathOp> {
    let builder = KyantCornerBuilder::default_instance();
    let w = width as f64;
    let h = height as f64;
    let r = radius as f64;
    // Kotlin `width * 0.5` 的 0.5 是 Double 字面量, 整条表达式 Double 域。
    let t_w = ((width as f64 * 0.5 - r) / r).clamp(0.0, 1.0);
    let t_h = ((height as f64 * 0.5 - r) / r).clamp(0.0, 1.0);
    let p = builder.corner_bezier_points(t_w, t_h);
    let mut ops = std::vec::Vec::with_capacity(17);
    let f = |v: f64| v as f32;
    // 右上角(起点在顶边右端附近)。
    let x = w - r;
    let y = 0.0;
    ops.push(PathOp::Move {
        x: f(x + p[0] * r),
        y: f(y + p[1] * r),
    });
    ops.push(PathOp::Cubic {
        c1x: f(x + p[2] * r),
        c1y: f(y + p[3] * r),
        c2x: f(x + p[4] * r),
        c2y: f(y + p[5] * r),
        x: f(x + p[6] * r),
        y: f(y + p[7] * r),
    });
    ops.push(PathOp::Cubic {
        c1x: f(x + p[8] * r),
        c1y: f(y + p[9] * r),
        c2x: f(x + p[10] * r),
        c2y: f(y + p[11] * r),
        x: f(x + p[12] * r),
        y: f(y + p[13] * r),
    });
    ops.push(PathOp::Cubic {
        c1x: f(x + p[14] * r),
        c1y: f(y + p[15] * r),
        c2x: f(x + p[16] * r),
        c2y: f(y + p[17] * r),
        x: f(x + p[18] * r),
        y: f(y + p[19] * r),
    });
    // 右下角。
    let x = w - r;
    let y = h;
    ops.push(PathOp::Line {
        x: f(x + p[18] * r),
        y: f(y - p[19] * r),
    });
    ops.push(PathOp::Cubic {
        c1x: f(x + p[16] * r),
        c1y: f(y - p[17] * r),
        c2x: f(x + p[14] * r),
        c2y: f(y - p[15] * r),
        x: f(x + p[12] * r),
        y: f(y - p[13] * r),
    });
    ops.push(PathOp::Cubic {
        c1x: f(x + p[10] * r),
        c1y: f(y - p[11] * r),
        c2x: f(x + p[8] * r),
        c2y: f(y - p[9] * r),
        x: f(x + p[6] * r),
        y: f(y - p[7] * r),
    });
    ops.push(PathOp::Cubic {
        c1x: f(x + p[4] * r),
        c1y: f(y - p[5] * r),
        c2x: f(x + p[2] * r),
        c2y: f(y - p[3] * r),
        x: f(x + p[0] * r),
        y: f(y - p[1] * r),
    });
    // 左下角。
    let x = r;
    let y = h;
    ops.push(PathOp::Line {
        x: f(x - p[0] * r),
        y: f(y - p[1] * r),
    });
    ops.push(PathOp::Cubic {
        c1x: f(x - p[2] * r),
        c1y: f(y - p[3] * r),
        c2x: f(x - p[4] * r),
        c2y: f(y - p[5] * r),
        x: f(x - p[6] * r),
        y: f(y - p[7] * r),
    });
    ops.push(PathOp::Cubic {
        c1x: f(x - p[8] * r),
        c1y: f(y - p[9] * r),
        c2x: f(x - p[10] * r),
        c2y: f(y - p[11] * r),
        x: f(x - p[12] * r),
        y: f(y - p[13] * r),
    });
    ops.push(PathOp::Cubic {
        c1x: f(x - p[14] * r),
        c1y: f(y - p[15] * r),
        c2x: f(x - p[16] * r),
        c2y: f(y - p[17] * r),
        x: f(x - p[18] * r),
        y: f(y - p[19] * r),
    });
    // 左上角。
    let x = r;
    let y = 0.0;
    ops.push(PathOp::Line {
        x: f(x - p[18] * r),
        y: f(y + p[19] * r),
    });
    ops.push(PathOp::Cubic {
        c1x: f(x - p[16] * r),
        c1y: f(y + p[17] * r),
        c2x: f(x - p[14] * r),
        c2y: f(y + p[15] * r),
        x: f(x - p[12] * r),
        y: f(y + p[13] * r),
    });
    ops.push(PathOp::Cubic {
        c1x: f(x - p[10] * r),
        c1y: f(y + p[11] * r),
        c2x: f(x - p[8] * r),
        c2y: f(y + p[9] * r),
        x: f(x - p[6] * r),
        y: f(y + p[7] * r),
    });
    ops.push(PathOp::Cubic {
        c1x: f(x - p[4] * r),
        c1y: f(y + p[5] * r),
        c2x: f(x - p[2] * r),
        c2y: f(y + p[3] * r),
        x: f(x - p[0] * r),
        y: f(y + p[1] * r),
    });
    ops.push(PathOp::Close);
    ops
}

// ---------------------------------------------------------------------
// DockPlatterShape(DockPlatterShape.kt:13-67)
// ---------------------------------------------------------------------

/// kyant 实际 Continuous Capsule 裁剪与光学命令绑定同一 outline。
/// 桌面把 px outline 与 dp 剖面一并保留, lazy 语义用 OnceCell 对位。
#[derive(Debug)]
struct PlatterEntry {
    key: (Size2, f32),
    /// None = 非 Generic(正方形满圆角走 Rounded / 零尺寸走 Rectangle)。
    path_px: Option<OutlinePath>,
    exact: std::cell::OnceCell<Option<LiquidGlassExactContour>>,
    optical_profile: std::cell::OnceCell<Option<LiquidGlassCachedOutlineProfile>>,
    tolerance: f32,
}

#[derive(Debug, Default)]
pub struct DockPlatterShape {
    entries: std::vec::Vec<PlatterEntry>,
    tolerance: f32,
}

impl DockPlatterShape {
    pub fn new(tolerance: f32) -> Self {
        Self {
            entries: std::vec::Vec::new(),
            tolerance,
        }
    }

    /// `createOutline`(:38-45): 键 (size, density) 命中即复用, 容量 4。
    /// 返回像素路径; None = 非 Generic 分支。
    pub fn create_outline(&mut self, size: Size2, density: f32) -> Option<&OutlinePath> {
        let key = (size, density);
        let index = if let Some(i) = self.entries.iter().position(|e| platter_key_eq(e.key, key)) {
            i
        } else {
            let path_px = capsule_continuous_path(size).map(OutlinePath::new);
            if self.entries.len() == 4 {
                self.entries.remove(0);
            }
            self.entries.push(PlatterEntry {
                key,
                path_px,
                exact: std::cell::OnceCell::new(),
                optical_profile: std::cell::OnceCell::new(),
                tolerance: self.tolerance,
            });
            self.entries.len() - 1
        };
        self.entries[index].path_px.as_ref()
    }

    fn entry_for(&self, path: &OutlinePath) -> Option<&PlatterEntry> {
        self.entries
            .iter()
            .find(|e| e.path_px.as_ref().map(|p| p.id()) == Some(path.id()))
    }

    /// Entry.exact(:22-24): 仅当 shader 请求描述符时才解析光学命令。
    fn exact_of(entry: &PlatterEntry) -> Option<&LiquidGlassExactContour> {
        entry
            .exact
            .get_or_init(|| {
                entry
                    .path_px
                    .as_ref()
                    .and_then(LiquidGlassExactContour::from_path)
            })
            .as_ref()
    }

    /// Entry.opticalProfile(:25-33): px 路径折 dp(scale 1/density)。
    fn optical_profile_of(entry: &PlatterEntry) -> Option<&LiquidGlassCachedOutlineProfile> {
        entry
            .optical_profile
            .get_or_init(|| {
                let source = entry.path_px.as_ref()?;
                let scale = 1.0 / entry.key.1;
                let ops: std::vec::Vec<PathOp> =
                    source.ops.iter().map(|op| scale_op(*op, scale)).collect();
                let path_dp = OutlinePath::new(ops);
                let exact_id = Self::exact_of(entry).map(|e| e.id());
                Some(LiquidGlassCachedOutlineProfile::new(
                    path_dp,
                    exact_id,
                    entry.tolerance,
                ))
            })
            .as_ref()
    }

    /// `exactContoursFor`(:47-49)。
    pub fn exact_contours_for(
        &self,
        path: &OutlinePath,
    ) -> Option<std::vec::Vec<LiquidGlassExactContour>> {
        self.entry_for(path)
            .and_then(Self::exact_of)
            .map(|exact| vec![exact.clone()])
    }

    /// `opticalProfile`(:51-62): density/尺寸合法性门槛逐字。
    pub fn optical_profile(
        &mut self,
        size_px: Size2,
        density: f32,
    ) -> Option<&LiquidGlassCachedOutlineProfile> {
        let pixels_per_dp = density;
        if !pixels_per_dp.is_finite()
            || pixels_per_dp <= 0.0
            || !size_px.width.is_finite()
            || !size_px.height.is_finite()
            || size_px.width <= 0.0
            || size_px.height <= 0.0
        {
            return None;
        }
        self.create_outline(size_px, density)?;
        let entry = self
            .entries
            .iter()
            .find(|e| platter_key_eq(e.key, (size_px, density)))?;
        Self::optical_profile_of(entry)
    }

    /// `opticalPath`(:65-66): 返回的 dp 路径属于保留条目, 调用方不得改写。
    pub fn optical_path(&mut self, size_px: Size2, density: f32) -> Option<&OutlinePath> {
        self.optical_profile(size_px, density).map(|p| &p.path)
    }
}

/// Compose `Path.transform(Matrix.scale(s, s))` 的指令级对位(仅缩放)。
fn scale_op(op: PathOp, scale: f32) -> PathOp {
    match op {
        PathOp::Move { x, y } => PathOp::Move {
            x: x * scale,
            y: y * scale,
        },
        PathOp::Line { x, y } => PathOp::Line {
            x: x * scale,
            y: y * scale,
        },
        PathOp::Cubic {
            c1x,
            c1y,
            c2x,
            c2y,
            x,
            y,
        } => PathOp::Cubic {
            c1x: c1x * scale,
            c1y: c1y * scale,
            c2x: c2x * scale,
            c2y: c2y * scale,
            x: x * scale,
            y: y * scale,
        },
        PathOp::Close => PathOp::Close,
    }
}
