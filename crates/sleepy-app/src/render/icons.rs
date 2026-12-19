//! 图标矢量库 + 极简 SVG path 渲染器(资源批义务1/2)。
//!
//! 真源(冻结锚定, 全量 96 实体 = 98 名去重归并, 禁手削):
//! - Material icons: google/material-design-icons 仓库 commit
//!   10ecc14790612ca8fd164e3f4ffe9c16fc50d5b7, src/<category>/<symbol>/
//!   materialicons{,outlined,round}/24px.svg, Apache-2.0(许可证全文见
//!   assets/icons/LICENSE)。取数通道: gh.qdp.qzz.io 镜像 404、gitclone.com
//!   传输断连(两路失败证据见资源批报告), 经控制器批准改走 gh api 逐 blob
//!   取同仓同 commit 官方 SVG, 真源不变。
//! - 自绘 20 矢量: 基线 android-v110-reference(b356e2349)
//!   app/src/main/res/drawable/ic_*.xml, pathData 逐字转录(与 SVG path
//!   语法兼容), viewport 保留原值。基线仓许可证 GPL-3.0, 文本同落
//!   assets/icons/LICENSE-BASELINE。
//! - AutoMirrored 变体 = 原图标水平镜像(RTL 语义); 桌面恒 LTR, 直接用
//!   原形, 不镜像(基线 import 行核实, 报告归并表记档)。
//! - OutlinedArrowBack/RoundedArrowBack 是基线 import 别名
//!   (CourseSelectionSheet.kt:17-18), 实体即 ArrowBack, 已归并。
//!
//! 渲染约束: 零新 crate 依赖。epaint 0.38 tessellate_path 仅支持凸多边形
//! 扇形三角化, Material 图标含凹多边形/孔洞/嵌套岛, 故本层自行扫描线
//! 梯形分解(顶点 y 分带 + 带中线求交 + 填充规则取 span), 产 epaint::Mesh
//! (Shape::Mesh), 单色 tint。fill-rule 按 SVG 属性(本库 96 实体全部
//! nonzero 缺省, 解析器同时支持 evenodd)。
//! 弧线 A/a 命令已实现(端点→中心参数化→贝塞尔近似)。含弧线实体共 6:
//! Material 2(location_on/palette outlined, circle 转 A) + 自绘 4
//! (ic_edit/ic_launcher_monochrome/ic_notification_location/ic_notification_time),
//! 偏差以采样点最大径向距离实测记档(报告弧线表, r=10 半圆 <0.003 单位)。

use std::sync::Arc;

use egui::epaint::{Mesh, Tessellator};
use egui::{Color32, Pos2, Rect, Shape, Vec2};

/// 单个填充路径: d 为 SVG path 数据, fill_rule 为 "nonzero"/"evenodd",
/// alpha 为路径级不透明度(ic_launcher_monochrome 右列 0.45, 其余 1.0)。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IconPath {
    pub d: &'static str,
    pub fill_rule: &'static str,
    pub alpha: f32,
}

/// 图标实体: 稳定命名身份 + viewport 宽高 + 可选 group 变换(scaleX, scaleY,
/// pivotX, pivotY, 仅 ic_launcher_monochrome 的 theme_scale 组 0.7/256/256)
/// + 路径组(绘制序)。name 随实体携带, 用于区分真源同几何孪生(const
///   引用/路径数组指针会被编译器合并, 不能作身份)。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Icon {
    pub name: &'static str,
    pub viewport_width: f32,
    pub viewport_height: f32,
    pub transform: Option<(f32, f32, f32, f32)>,
    pub paths: &'static [IconPath],
}

const fn p(d: &'static str) -> IconPath {
    IconPath {
        d,
        fill_rule: "nonzero",
        alpha: 1.0,
    }
}

const fn pa(d: &'static str, alpha: f32) -> IconPath {
    IconPath {
        d,
        fill_rule: "nonzero",
        alpha,
    }
}

// 生成数据: 96 Material 实体 + 20 自绘矢量常量与全表(离线脚本产物,
// 真源 commit/风格目录/blob 逐条注释在文件内)。
include!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/assets/icons/icons_data.rs"
));

/// 96 个 Material 实体全表(存在性锁遍历用), 名 = 常量名。
pub fn material_icons() -> &'static [(&'static str, &'static Icon)] {
    MATERIAL_ICON_TABLE
}

/// 20 个基线自绘矢量全表。
pub fn custom_icons() -> &'static [(&'static str, &'static Icon)] {
    CUSTOM_ICON_TABLE
}

/// 课表 tab 的静止图标: 框体与两个孔同 Material CalendarMonth, 中间六个日期格
/// 带 0.35 单位圆角(基线 NavIconParts.kt 的 calFrameAndHoles 与 calDot1..6)。
/// 只用于底栏/侧栏 tab; 其余消费点仍用 Material 原图标。
pub const CALENDAR_MONTH_TAB: Icon = Icon {
    name: "CALENDAR_MONTH_TAB",
    viewport_width: 24.0,
    viewport_height: 24.0,
    transform: None,
    paths: &[
        p("M19,4h-1V2h-2v2H8V2H6v2H5C3.89,4 3.01,4.9 3.01,6L3,20c0,1.1 0.89,2 2,2h14c1.1,0 2,-0.9 2,-2V6C21,4.9 20.1,4 19,4zM19,20H5V10h14V20zM19,8H5V6h14V8z"),
        p("M7.35,12h1.3c.19,0 .35,.16 .35,.35v1.3c0,.19-.16,.35-.35,.35h-1.3c-.19,0-.35-.16-.35-.35v-1.3c0-.19,.16-.35,.35-.35z"),
        p("M11.35,12h1.3c.19,0 .35,.16 .35,.35v1.3c0,.19-.16,.35-.35,.35h-1.3c-.19,0-.35-.16-.35-.35v-1.3c0-.19,.16-.35,.35-.35z"),
        p("M15.35,12h1.3c.19,0 .35,.16 .35,.35v1.3c0,.19-.16,.35-.35,.35h-1.3c-.19,0-.35-.16-.35-.35v-1.3c0-.19,.16-.35,.35-.35z"),
        p("M7.35,16h1.3c.19,0 .35,.16 .35,.35v1.3c0,.19-.16,.35-.35,.35h-1.3c-.19,0-.35-.16-.35-.35v-1.3c0-.19,.16-.35,.35-.35z"),
        p("M11.35,16h1.3c.19,0 .35,.16 .35,.35v1.3c0,.19-.16,.35-.35,.35h-1.3c-.19,0-.35-.16-.35-.35v-1.3c0-.19,.16-.35,.35-.35z"),
        p("M15.35,16h1.3c.19,0 .35,.16 .35,.35v1.3c0,.19-.16,.35-.35,.35h-1.3c-.19,0-.35-.16-.35-.35v-1.3c0-.19,.16-.35,.35-.35z"),
    ],
};

// ==================== path 解析 ====================

/// 解析后的绝对坐标子路径(曲线已折线化)。
#[derive(Debug, Clone, PartialEq)]
pub struct Subpath {
    pub points: Vec<Pos2>,
    pub closed: bool,
}

/// 曲线折线化步长(24 viewport 单位)。0.05 单位在 22dp 消费尺寸下
/// 小于 1/20 物理像素, 视觉不可辨; 偏差记档见报告。
const FLATTEN_STEP: f32 = 0.05;

#[derive(Debug, Clone, Copy)]
struct Tokenizer<'a> {
    s: &'a [u8],
    i: usize,
}

impl<'a> Tokenizer<'a> {
    fn new(s: &'a str) -> Self {
        Self {
            s: s.as_bytes(),
            i: 0,
        }
    }
    fn skip_sep(&mut self) {
        while self.i < self.s.len() && matches!(self.s[self.i], b' ' | b',' | b'\t' | b'\n' | b'\r')
        {
            self.i += 1;
        }
    }
    fn peek_cmd(&mut self) -> Option<u8> {
        self.skip_sep();
        match self.s.get(self.i) {
            Some(&c) if c.is_ascii_alphabetic() => Some(c),
            _ => None,
        }
    }
    fn num(&mut self) -> Option<f32> {
        self.skip_sep();
        let start = self.i;
        if self.i < self.s.len() && matches!(self.s[self.i], b'+' | b'-') {
            self.i += 1;
        }
        let mut saw_digit = false;
        while self.i < self.s.len() && self.s[self.i].is_ascii_digit() {
            self.i += 1;
            saw_digit = true;
        }
        if self.i < self.s.len() && self.s[self.i] == b'.' {
            self.i += 1;
            while self.i < self.s.len() && self.s[self.i].is_ascii_digit() {
                self.i += 1;
                saw_digit = true;
            }
        }
        if !saw_digit {
            self.i = start;
            return None;
        }
        if self.i < self.s.len() && matches!(self.s[self.i], b'e' | b'E') {
            let save = self.i;
            self.i += 1;
            if self.i < self.s.len() && matches!(self.s[self.i], b'+' | b'-') {
                self.i += 1;
            }
            let mut exp_digit = false;
            while self.i < self.s.len() && self.s[self.i].is_ascii_digit() {
                self.i += 1;
                exp_digit = true;
            }
            if !exp_digit {
                self.i = save;
            }
        }
        std::str::from_utf8(&self.s[start..self.i])
            .ok()?
            .parse()
            .ok()
    }
    /// 弧线 flag: 单字符 0/1, 允许与后续数字粘连(SVG 语法)。
    fn flag(&mut self) -> Option<f32> {
        self.skip_sep();
        match self.s.get(self.i) {
            Some(&c @ (b'0' | b'1')) => {
                self.i += 1;
                Some((c - b'0') as f32)
            }
            _ => None,
        }
    }
}

fn lerp(a: Pos2, b: Pos2, t: f32) -> Pos2 {
    Pos2::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)
}

/// 自适应折线化三次贝塞尔: 控制多边形总长估计段数, 步长 FLATTEN_STEP。
fn flatten_cubic(out: &mut Vec<Pos2>, p0: Pos2, p1: Pos2, p2: Pos2, p3: Pos2) {
    let len = (p1 - p0).length() + (p2 - p1).length() + (p3 - p2).length();
    let n = ((len / FLATTEN_STEP).ceil() as usize).clamp(4, 512);
    for k in 1..=n {
        let t = k as f32 / n as f32;
        let a = lerp(p0, p1, t);
        let b = lerp(p1, p2, t);
        let c = lerp(p2, p3, t);
        let ab = lerp(a, b, t);
        let bc = lerp(b, c, t);
        out.push(lerp(ab, bc, t));
    }
}

fn flatten_quad(out: &mut Vec<Pos2>, p0: Pos2, p1: Pos2, p2: Pos2) {
    // 二次升三次: c1 = p0 + 2/3(p1-p0), c2 = p2 + 2/3(p1-p2)。
    let c1 = p0 + (p1 - p0) * (2.0 / 3.0);
    let c2 = p2 + (p1 - p2) * (2.0 / 3.0);
    flatten_cubic(out, p0, c1, c2, p2);
}

/// SVG 端点参数化弧线 → 中心参数化 → 分段三次贝塞尔近似。
/// 单段圆心角不超 90 度, 标准 k = 4/3·tan(Δ/4) 手柄, 90 度段最大径向
/// 偏差约 2.7e-4·r(经典结论), 24 viewport 内 r≤13 时 < 0.004 单位。
fn flatten_arc(
    out: &mut Vec<Pos2>,
    p0: Pos2,
    rx: f32,
    ry: f32,
    x_rot_deg: f32,
    fa: f32,
    fs: f32,
    p1: Pos2,
) {
    if rx == 0.0 || ry == 0.0 || p0 == p1 {
        out.push(p1);
        return;
    }
    let (rx, ry) = (rx.abs(), ry.abs());
    let phi = x_rot_deg.to_radians();
    let (sin_p, cos_p) = phi.sin_cos();
    let d = (p0 - p1) * 0.5;
    let x1p = cos_p * d.x + sin_p * d.y;
    let y1p = -sin_p * d.x + cos_p * d.y;
    let mut rx2 = rx * rx;
    let mut ry2 = ry * ry;
    let lambda = x1p * x1p / rx2 + y1p * y1p / ry2;
    let (rx, ry) = if lambda > 1.0 {
        let s = lambda.sqrt();
        (rx * s, ry * s)
    } else {
        (rx, ry)
    };
    rx2 = rx * rx;
    ry2 = ry * ry;
    let num = (rx2 * ry2 - rx2 * y1p * y1p - ry2 * x1p * x1p).max(0.0);
    let den = rx2 * y1p * y1p + ry2 * x1p * x1p;
    let co = if den == 0.0 { 0.0 } else { (num / den).sqrt() };
    let co = if fa == fs { -co } else { co };
    let cxp = co * rx * y1p / ry;
    let cyp = -co * ry * x1p / rx;
    let mid = p0 + (p1 - p0) * 0.5;
    let cx = cos_p * cxp - sin_p * cyp + mid.x;
    let cy = sin_p * cxp + cos_p * cyp + mid.y;
    let angle = |ux: f32, uy: f32, vx: f32, vy: f32| -> f32 {
        let dot = ux * vx + uy * vy;
        let len = ((ux * ux + uy * uy) * (vx * vx + vy * vy)).sqrt();
        let a = if len == 0.0 {
            0.0
        } else {
            (dot / len).clamp(-1.0, 1.0).acos()
        };
        if ux * vy - uy * vx < 0.0 {
            -a
        } else {
            a
        }
    };
    let theta1 = angle(1.0, 0.0, (x1p - cxp) / rx, (y1p - cyp) / ry);
    let mut dtheta = angle(
        (x1p - cxp) / rx,
        (y1p - cyp) / ry,
        (-x1p - cxp) / rx,
        (-y1p - cyp) / ry,
    );
    if fs == 0.0 && dtheta > 0.0 {
        dtheta -= std::f32::consts::TAU;
    } else if fs == 1.0 && dtheta < 0.0 {
        dtheta += std::f32::consts::TAU;
    }
    let segs = (dtheta.abs() / std::f32::consts::FRAC_PI_2).ceil().max(1.0) as usize;
    let delta = dtheta / segs as f32;
    let k = 4.0 / 3.0 * (delta / 4.0).tan();
    let point = |t: f32| -> Pos2 {
        let (s, c) = t.sin_cos();
        Pos2::new(
            cx + cos_p * rx * c - sin_p * ry * s,
            cy + sin_p * rx * c + cos_p * ry * s,
        )
    };
    let deriv = |t: f32| -> Vec2 {
        let (s, c) = t.sin_cos();
        Vec2::new(
            -cos_p * rx * s - sin_p * ry * c,
            -sin_p * rx * s + cos_p * ry * c,
        )
    };
    let mut t = theta1;
    let mut cur = p0;
    for _ in 0..segs {
        let t2 = t + delta;
        let end = if t2 == theta1 + dtheta { p1 } else { point(t2) };
        let c1 = cur + deriv(t) * k;
        let c2 = end - deriv(t2) * k;
        flatten_cubic(out, cur, c1, c2, end);
        cur = end;
        t = t2;
    }
}

/// 解析 SVG path 数据为绝对坐标子路径组。支持 M/m L/l H/h V/v C/c S/s
/// Q/q T/t A/a Z/z 全命令(大小写), 隐式重复命令, 弧线 flag 粘连语法。
pub fn parse_path(d: &str) -> Vec<Subpath> {
    let mut tk = Tokenizer::new(d);
    let mut subs: Vec<Subpath> = Vec::new();
    let mut cur: Vec<Pos2> = Vec::new();
    let mut pos = Pos2::ZERO;
    let mut start = Pos2::ZERO;
    let mut prev_cubic_c2: Option<Pos2> = None;
    let mut prev_quad_c: Option<Pos2> = None;
    let mut cmd: u8 = 0;
    let close = |subs: &mut Vec<Subpath>, cur: &mut Vec<Pos2>| {
        if !cur.is_empty() {
            subs.push(Subpath {
                points: std::mem::take(cur),
                closed: true,
            });
        }
    };
    loop {
        if let Some(c) = tk.peek_cmd() {
            tk.i += 1;
            cmd = c;
            if matches!(c, b'Z' | b'z') {
                close(&mut subs, &mut cur);
                pos = start;
                prev_cubic_c2 = None;
                prev_quad_c = None;
                cmd = 0;
                continue;
            }
        } else if cmd == 0 {
            break;
        }
        let rel = cmd.is_ascii_lowercase();
        let base = if rel { pos } else { Pos2::ZERO };
        let pt = |x: f32, y: f32| Pos2::new(base.x + x, base.y + y);
        match cmd.to_ascii_uppercase() {
            b'M' => {
                let (x, y) = match (tk.num(), tk.num()) {
                    (Some(x), Some(y)) => (x, y),
                    _ => break,
                };
                close(&mut subs, &mut cur);
                // M 后未闭合段(无 Z)也作为开子路径保留(SVG 填充隐含闭合)。
                pos = pt(x, y);
                start = pos;
                cur.push(pos);
                cmd = if rel { b'l' } else { b'L' };
                prev_cubic_c2 = None;
                prev_quad_c = None;
            }
            b'L' => {
                let (x, y) = match (tk.num(), tk.num()) {
                    (Some(x), Some(y)) => (x, y),
                    _ => break,
                };
                pos = pt(x, y);
                cur.push(pos);
                prev_cubic_c2 = None;
                prev_quad_c = None;
            }
            b'H' => {
                let x = match tk.num() {
                    Some(x) => x,
                    None => break,
                };
                pos = Pos2::new(base.x + x, pos.y);
                cur.push(pos);
                prev_cubic_c2 = None;
                prev_quad_c = None;
            }
            b'V' => {
                let y = match tk.num() {
                    Some(y) => y,
                    None => break,
                };
                pos = Pos2::new(pos.x, base.y + y);
                cur.push(pos);
                prev_cubic_c2 = None;
                prev_quad_c = None;
            }
            b'C' => {
                let (x1, y1, x2, y2, x, y) =
                    match (tk.num(), tk.num(), tk.num(), tk.num(), tk.num(), tk.num()) {
                        (Some(a), Some(b), Some(c), Some(d), Some(e), Some(f)) => {
                            (a, b, c, d, e, f)
                        }
                        _ => break,
                    };
                let (c1, c2, end) = (pt(x1, y1), pt(x2, y2), pt(x, y));
                flatten_cubic(&mut cur, pos, c1, c2, end);
                prev_cubic_c2 = Some(c2);
                prev_quad_c = None;
                pos = end;
            }
            b'S' => {
                let (x2, y2, x, y) = match (tk.num(), tk.num(), tk.num(), tk.num()) {
                    (Some(a), Some(b), Some(c), Some(d)) => (a, b, c, d),
                    _ => break,
                };
                let c1 = match prev_cubic_c2 {
                    Some(c2) => pos * 2.0 - c2.to_vec2(),
                    None => pos,
                };
                let (c2, end) = (pt(x2, y2), pt(x, y));
                flatten_cubic(&mut cur, pos, c1, c2, end);
                prev_cubic_c2 = Some(c2);
                prev_quad_c = None;
                pos = end;
            }
            b'Q' => {
                let (x1, y1, x, y) = match (tk.num(), tk.num(), tk.num(), tk.num()) {
                    (Some(a), Some(b), Some(c), Some(d)) => (a, b, c, d),
                    _ => break,
                };
                let (c, end) = (pt(x1, y1), pt(x, y));
                flatten_quad(&mut cur, pos, c, end);
                prev_quad_c = Some(c);
                prev_cubic_c2 = None;
                pos = end;
            }
            b'T' => {
                let (x, y) = match (tk.num(), tk.num()) {
                    (Some(x), Some(y)) => (x, y),
                    _ => break,
                };
                let c = match prev_quad_c {
                    Some(q) => pos * 2.0 - q.to_vec2(),
                    None => pos,
                };
                let end = pt(x, y);
                flatten_quad(&mut cur, pos, c, end);
                prev_quad_c = Some(c);
                prev_cubic_c2 = None;
                pos = end;
            }
            b'A' => {
                let (rx, ry, rot) = match (tk.num(), tk.num(), tk.num()) {
                    (Some(a), Some(b), Some(c)) => (a, b, c),
                    _ => break,
                };
                let (fa, fs) = match (tk.flag(), tk.flag()) {
                    (Some(a), Some(b)) => (a, b),
                    _ => break,
                };
                let (x, y) = match (tk.num(), tk.num()) {
                    (Some(x), Some(y)) => (x, y),
                    _ => break,
                };
                let end = pt(x, y);
                flatten_arc(&mut cur, pos, rx, ry, rot, fa, fs, end);
                pos = end;
                prev_cubic_c2 = None;
                prev_quad_c = None;
            }
            _ => break,
        }
    }
    if !cur.is_empty() {
        subs.push(Subpath {
            points: cur,
            closed: false,
        });
    }
    subs
}

// ==================== 三角化(扫描线梯形分解) ====================
//
// 选择理由: epaint 0.38 tessellate_path 仅凸多边形扇形三角化, Material 图标
// 含凹多边形/孔洞/嵌套岛。耳切+孔洞桥接对桥接可见性与重复桥顶点敏感(资源批
// 红测实测环面积 88≠48), 故改扫描线梯形分解: 以全部顶点 y 为带界, 带中线
// 求交排序, 按填充规则取 span; 梯形四角落在真实边线上, 面积对折线化轮廓
// 精确守恒, nonzero/evenodd 两规则与嵌套岛原生支持, 无桥接无自交风险。

fn signed_area(pts: &[Pos2]) -> f32 {
    let mut a = 0.0;
    for i in 0..pts.len() {
        let p = pts[i];
        let q = pts[(i + 1) % pts.len()];
        a += p.x * q.y - q.x * p.y;
    }
    a * 0.5
}

struct ScanEdge {
    p: Pos2,
    q: Pos2,
    /// y 递增方向(q.y > p.y)为 up; nonzero 绕数累加用。
    up: bool,
}

impl ScanEdge {
    fn x_at(&self, y: f32) -> f32 {
        self.p.x + (self.q.x - self.p.x) * (y - self.p.y) / (self.q.y - self.p.y)
    }
}

/// 闭合轮廓组(视口坐标)→ 三角形组(视口坐标)。`evenodd` 选填充规则;
/// false 为 nonzero(绕数非零填充, 孔洞靠反向轮廓)。
pub fn triangulate(polys: &[Vec<Pos2>], evenodd: bool) -> Vec<[Pos2; 3]> {
    let mut edges: Vec<ScanEdge> = Vec::new();
    let mut ys: Vec<f32> = Vec::new();
    for poly in polys {
        if poly.len() < 3 {
            continue;
        }
        for i in 0..poly.len() {
            let p = poly[i];
            let q = poly[(i + 1) % poly.len()];
            ys.push(p.y);
            if (q.y - p.y).abs() > 1e-7 {
                edges.push(ScanEdge {
                    p,
                    q,
                    up: q.y > p.y,
                });
            }
        }
    }
    let mut tris: Vec<[Pos2; 3]> = Vec::new();
    if edges.len() < 2 {
        return tris;
    }
    ys.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    ys.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
    for band in 0..ys.len().saturating_sub(1) {
        let (y0, y1) = (ys[band], ys[band + 1]);
        let ym = (y0 + y1) * 0.5;
        // 带内与中线求交的边: 半开区间判据保证端点不重复计数。
        let mut xs: Vec<&ScanEdge> = edges
            .iter()
            .filter(|e| (e.p.y <= ym) != (e.q.y <= ym))
            .collect();
        xs.sort_by(|a, b| {
            a.x_at(ym)
                .partial_cmp(&b.x_at(ym))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let mut winding = 0i32;
        let mut parity = 0usize;
        let mut left: Option<&ScanEdge> = None;
        let push_span = |l: &ScanEdge, r: &ScanEdge, out: &mut Vec<[Pos2; 3]>| {
            let (xl0, xl1, xr0, xr1) = (l.x_at(y0), l.x_at(y1), r.x_at(y0), r.x_at(y1));
            let a = Pos2::new(xl0, y0);
            let b = Pos2::new(xr0, y0);
            let c = Pos2::new(xr1, y1);
            let d = Pos2::new(xl1, y1);
            for t in [[a, b, c], [a, c, d]] {
                let area =
                    (t[1].x - t[0].x) * (t[2].y - t[0].y) - (t[2].x - t[0].x) * (t[1].y - t[0].y);
                if area.abs() > 1e-9 {
                    out.push(t);
                }
            }
        };
        for e in xs {
            if evenodd {
                parity ^= 1;
            } else {
                winding += if e.up { 1 } else { -1 };
            }
            let inside = if evenodd { parity == 1 } else { winding != 0 };
            match (left, inside) {
                (None, true) => left = Some(e),
                (Some(l), false) => {
                    push_span(l, e, &mut tris);
                    left = None;
                }
                _ => {}
            }
        }
    }
    tris
}

/// 路径级三角化缓存(视口坐标, 与绘制尺寸/tint 无关)。键 = path d 指针
/// ('static 字面量地址稳定) + 填充规则; 资源库路径总数有限(约 250 条)。
type TriCache = std::collections::HashMap<(usize, bool), Arc<Vec<[Pos2; 3]>>>;
static TRI_CACHE: std::sync::OnceLock<std::sync::Mutex<TriCache>> = std::sync::OnceLock::new();

fn path_triangles(path: &IconPath) -> Arc<Vec<[Pos2; 3]>> {
    let evenodd = path.fill_rule == "evenodd";
    let key = (path.d.as_ptr() as usize, evenodd);
    let cache = TRI_CACHE.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()));
    let mut guard = cache.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(hit) = guard.get(&key) {
        return hit.clone();
    }
    let subs = parse_path(path.d);
    let polys: Vec<Vec<Pos2>> = subs
        .iter()
        .map(|s| {
            // 去重复尾点与相邻重复点, 过短段丢弃。
            let mut pts = s.points.clone();
            pts.dedup_by(|a, b| (*a - *b).length() < 1e-6);
            while pts.len() > 1 && (pts[0] - *pts.last().unwrap()).length() < 1e-6 {
                pts.pop();
            }
            pts
        })
        .filter(|p| p.len() >= 3 && signed_area(p).abs() > 1e-9)
        .collect();
    let tris = Arc::new(triangulate(&polys, evenodd));
    guard.insert(key, tris.clone());
    tris
}

/// 图标 → 单色 Mesh。viewport → rect 等比缩放(短边适配, 居中),
/// fill-rule 按路径属性, alpha 按路径不透明度乘 tint。
pub fn icon_mesh(icon: &Icon, rect: Rect, tint: Color32) -> Mesh {
    let scale = (rect.width() / icon.viewport_width).min(rect.height() / icon.viewport_height);
    let offset =
        rect.center() - Vec2::new(icon.viewport_width, icon.viewport_height) * (scale / 2.0);
    // group 变换(VectorDrawable <group> scale/pivot): 先绕 pivot 缩放再映射。
    let map = |p: Pos2| {
        let q = match icon.transform {
            Some((sx, sy, px, py)) => Pos2::new(px + (p.x - px) * sx, py + (p.y - py) * sy),
            None => p,
        };
        Pos2::new(offset.x + q.x * scale, offset.y + q.y * scale)
    };
    let mut mesh = Mesh::default();
    for path in icon.paths {
        let tris = path_triangles(path);
        let rgba = tint.to_srgba_unmultiplied();
        let color = Color32::from_rgba_unmultiplied(
            rgba[0],
            rgba[1],
            rgba[2],
            (rgba[3] as f32 * path.alpha).round() as u8,
        );
        let base = mesh.vertices.len() as u32;
        for tri in tris.iter() {
            for p in tri {
                mesh.colored_vertex(map(*p), color);
            }
        }
        for k in 0..tris.len() as u32 {
            mesh.add_triangle(base + k * 3, base + k * 3 + 1, base + k * 3 + 2);
        }
    }
    mesh
}

/// 图标 → egui Shape(绘制面消费入口)。
pub fn icon_shape(icon: &Icon, rect: Rect, tint: Color32) -> Shape {
    Shape::mesh(Arc::new(icon_mesh(icon, rect, tint)))
}

/// painter 直绘。
pub fn paint_icon(painter: &egui::Painter, icon: &Icon, rect: Rect, tint: Color32) {
    painter.add(icon_shape(icon, rect, tint));
}

/// 纯几何验证入口: 走 epaint Tessellator::tessellate_mesh 真实路径,
/// 不开窗口不碰 GPU。返回 (三角形数, 顶点包围盒)。
pub fn tessellate_geometry(icon: &Icon, rect: Rect, tint: Color32) -> (usize, Rect) {
    let mesh = icon_mesh(icon, rect, tint);
    let tess = Tessellator::new(
        1.0,
        egui::epaint::TessellationOptions::default(),
        [1; 2],
        Vec::new(),
    );
    let mut out = Mesh::default();
    tess.tessellate_mesh(&mesh, &mut out);
    let bounds = out.calc_bounds();
    (out.indices.len() / 3, bounds)
}
