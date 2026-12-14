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
//! 扇形三角化, Material 图标含凹多边形/孔洞, 故本层自行耳切三角化 +
//! 孔洞桥接, 产 epaint::Mesh(Shape::Mesh), 单色 tint。fill-rule 按 SVG
//! 属性(本库 96 实体全部 nonzero 缺省, 解析器同时支持 evenodd)。
//! 弧线 A/a 命令已实现(端点→中心参数化→贝塞尔近似), 96 Material 实体
//! 与 20 自绘矢量中仅 ic_notification_location/ic_notification_time 含
//! 弧线, 偏差以采样点最大距离实测记档(报告弧线表)。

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

/// 图标实体: viewport 宽高 + 可选 group 变换(scaleX, scaleY, pivotX, pivotY,
/// 仅 ic_launcher_monochrome 的 theme_scale 组 0.7/256/256) + 路径组(绘制序)。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Icon {
    pub viewport_width: f32,
    pub viewport_height: f32,
    pub transform: Option<(f32, f32, f32, f32)>,
    pub paths: &'static [IconPath],
}

const fn p(d: &'static str) -> IconPath {
    IconPath { d, fill_rule: "nonzero", alpha: 1.0 }
}

const fn pa(d: &'static str, alpha: f32) -> IconPath {
    IconPath { d, fill_rule: "nonzero", alpha }
}

// 生成数据: 96 Material 实体 + 20 自绘矢量常量与全表(离线脚本产物,
// 真源 commit/风格目录/blob 逐条注释在文件内)。
include!(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/icons/icons_data.rs"));

/// 96 个 Material 实体全表(存在性锁遍历用), 名 = 常量名。
pub fn material_icons() -> &'static [(&'static str, &'static Icon)] {
    MATERIAL_ICON_TABLE
}

/// 20 个基线自绘矢量全表。
pub fn custom_icons() -> &'static [(&'static str, &'static Icon)] {
    CUSTOM_ICON_TABLE
}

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
        Self { s: s.as_bytes(), i: 0 }
    }
    fn skip_sep(&mut self) {
        while self.i < self.s.len() && matches!(self.s[self.i], b' ' | b',' | b'\t' | b'\n' | b'\r') {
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
        std::str::from_utf8(&self.s[start..self.i]).ok()?.parse().ok()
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
fn flatten_arc(out: &mut Vec<Pos2>, p0: Pos2, rx: f32, ry: f32, x_rot_deg: f32, fa: f32, fs: f32, p1: Pos2) {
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
        let a = if len == 0.0 { 0.0 } else { (dot / len).clamp(-1.0, 1.0).acos() };
        if ux * vy - uy * vx < 0.0 { -a } else { a }
    };
    let theta1 = angle(1.0, 0.0, (x1p - cxp) / rx, (y1p - cyp) / ry);
    let mut dtheta = angle(
        (x1p - cxp) / rx, (y1p - cyp) / ry,
        (-x1p - cxp) / rx, (-y1p - cyp) / ry,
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
        Pos2::new(cx + cos_p * rx * c - sin_p * ry * s, cy + sin_p * rx * c + cos_p * ry * s)
    };
    let deriv = |t: f32| -> Vec2 {
        let (s, c) = t.sin_cos();
        Vec2::new(-cos_p * rx * s - sin_p * ry * c, -sin_p * rx * s + cos_p * ry * c)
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
            subs.push(Subpath { points: std::mem::take(cur), closed: true });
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
                let x = match tk.num() { Some(x) => x, None => break };
                pos = Pos2::new(base.x + x, pos.y);
                cur.push(pos);
                prev_cubic_c2 = None;
                prev_quad_c = None;
            }
            b'V' => {
                let y = match tk.num() { Some(y) => y, None => break };
                pos = Pos2::new(pos.x, base.y + y);
                cur.push(pos);
                prev_cubic_c2 = None;
                prev_quad_c = None;
            }
            b'C' => {
                let (x1, y1, x2, y2, x, y) =
                    match (tk.num(), tk.num(), tk.num(), tk.num(), tk.num(), tk.num()) {
                        (Some(a), Some(b), Some(c), Some(d), Some(e), Some(f)) => (a, b, c, d, e, f),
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
        subs.push(Subpath { points: cur, closed: false });
    }
    subs
}

// ==================== 三角化 ====================

fn signed_area(pts: &[Pos2]) -> f32 {
    let mut a = 0.0;
    for i in 0..pts.len() {
        let p = pts[i];
        let q = pts[(i + 1) % pts.len()];
        a += p.x * q.y - q.x * p.y;
    }
    a * 0.5
}

fn point_in_tri(p: Pos2, a: Pos2, b: Pos2, c: Pos2) -> bool {
    let d1 = (p.x - b.x) * (a.y - b.y) - (a.x - b.x) * (p.y - b.y);
    let d2 = (p.x - c.x) * (b.y - c.y) - (b.x - c.x) * (p.y - c.y);
    let d3 = (p.x - a.x) * (c.y - a.y) - (c.x - a.x) * (p.y - a.y);
    let neg = d1 < 0.0 || d2 < 0.0 || d3 < 0.0;
    let pos = d1 > 0.0 || d2 > 0.0 || d3 > 0.0;
    !(neg && pos)
}

fn point_in_poly(p: Pos2, pts: &[Pos2]) -> bool {
    let mut inside = false;
    let n = pts.len();
    for i in 0..n {
        let a = pts[i];
        let b = pts[(i + 1) % n];
        if (a.y > p.y) != (b.y > p.y) {
            let x = a.x + (p.y - a.y) * (b.x - a.x) / (b.y - a.y);
            if p.x < x {
                inside = !inside;
            }
        }
    }
    inside
}

/// 耳切三角化(输入须为简单多边形, 顺/逆时针均可), 返回索引三元组。
fn ear_clip(pts: &[Pos2]) -> Vec<[usize; 3]> {
    let n = pts.len();
    if n < 3 {
        return Vec::new();
    }
    let ccw = signed_area(pts) > 0.0;
    let mut idx: Vec<usize> = (0..n).collect();
    if !ccw {
        idx.reverse();
    }
    let mut tris = Vec::with_capacity(n - 2);
    let mut guard = 0usize;
    while idx.len() > 3 && guard < n * n {
        let m = idx.len();
        let mut cut = None;
        for i in 0..m {
            let (ia, ib, ic) = (idx[(i + m - 1) % m], idx[i], idx[(i + 1) % m]);
            let (a, b, c) = (pts[ia], pts[ib], pts[ic]);
            let cross = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
            if cross <= 0.0 {
                continue; // 反射角或共线, 非耳
            }
            let mut contains = false;
            for &j in &idx {
                if j == ia || j == ib || j == ic {
                    continue;
                }
                if point_in_tri(pts[j], a, b, c) {
                    contains = true;
                    break;
                }
            }
            if !contains {
                cut = Some(i);
                break;
            }
        }
        match cut {
            Some(i) => {
                let m = idx.len();
                tris.push([idx[(i + m - 1) % m], idx[i], idx[(i + 1) % m]]);
                idx.remove(i);
            }
            None => {
                // 数值退化兜底: 直接切当前顶点, 保证终止。
                let m = idx.len();
                tris.push([idx[m - 1], idx[0], idx[1]]);
                idx.remove(0);
            }
        }
        guard += 1;
    }
    if idx.len() == 3 {
        tris.push([idx[0], idx[1], idx[2]]);
    }
    tris
}

/// 填充规则归一: 把子路径组转成互不嵌套、方向已定的简单多边形组。
/// nonzero: 外环 CCW, 孔 CW, 孔桥接进外环; evenodd: 按嵌套深度奇偶,
/// 偶数层实体(桥接其奇数层子孔), 奇数层跳过。
fn normalize_fill(subs: &[Subpath], evenodd: bool) -> Vec<Vec<Pos2>> {
    // 去掉重复尾点与过短段。
    let polys: Vec<Vec<Pos2>> = subs
        .iter()
        .map(|s| {
            let mut pts = s.points.clone();
            while pts.len() > 1 && (pts[0] - *pts.last().unwrap()).length() < 1e-6 {
                pts.pop();
            }
            pts
        })
        .filter(|p| p.len() >= 3 && signed_area(p).abs() > 1e-9)
        .collect();
    if polys.is_empty() {
        return Vec::new();
    }
    // 嵌套深度: 用首点对其余多边形做射线计数。
    let n = polys.len();
    let mut depth = vec![0usize; n];
    for i in 0..n {
        for j in 0..n {
            if i != j && point_in_poly(polys[i][0], &polys[j]) {
                depth[i] += 1;
            }
        }
    }
    let mut out: Vec<Vec<Pos2>> = Vec::new();
    for i in 0..n {
        let solid = if evenodd { depth[i] % 2 == 0 } else { depth[i] == 0 || signed_area(&polys[i]) * outer_sign(&polys, &depth, i) > 0.0 };
        if !solid {
            continue;
        }
        // 直接子孔: depth = depth[i]+1 且首点落在本多边形内。
        let mut holes: Vec<usize> = (0..n)
            .filter(|&j| j != i && depth[j] == depth[i] + 1 && point_in_poly(polys[j][0], &polys[i]))
            .collect();
        let mut poly = polys[i].clone();
        if !evenodd {
            // nonzero: 外环统一 CCW。
            if signed_area(&poly) < 0.0 {
                poly.reverse();
            }
        } else if signed_area(&poly) < 0.0 {
            poly.reverse();
        }
        // 孔按最右点 x 降序桥接(经典 earcut 序, 降低桥接交叉概率)。
        holes.sort_by(|&a, &b| {
            let ax = polys[a].iter().map(|p| p.x).fold(f32::MIN, f32::max);
            let bx = polys[b].iter().map(|p| p.x).fold(f32::MIN, f32::max);
            bx.partial_cmp(&ax).unwrap_or(std::cmp::Ordering::Equal)
        });
        for h in holes {
            let mut hole = polys[h].clone();
            if signed_area(&hole) > 0.0 {
                hole.reverse(); // 孔 CW(与外环反向)
            }
            poly = bridge_hole(poly, hole);
        }
        out.push(poly);
    }
    out
}

/// nonzero 嵌套符号判定: 同层实体面积符号应一致, 取最外层符号。
fn outer_sign(polys: &[Vec<Pos2>], depth: &[usize], i: usize) -> f32 {
    // 找到包含 i 的最外层(depth 0)多边形符号。
    for j in 0..polys.len() {
        if depth[j] == 0 && (j == i || point_in_poly(polys[i][0], &polys[j])) {
            return signed_area(&polys[j]).signum();
        }
    }
    signed_area(&polys[i]).signum()
}

/// 孔洞桥接: 从孔最右顶点向外环引可见桥, 展开为单一弱简单多边形。
fn bridge_hole(mut outer: Vec<Pos2>, hole: Vec<Pos2>) -> Vec<Pos2> {
    // 孔最右点。
    let hi = hole
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.x.partial_cmp(&b.1.x).unwrap_or(std::cmp::Ordering::Equal))
        .map(|(i, _)| i)
        .unwrap_or(0);
    let hp = hole[hi];
    // 外环上 x >= hp.x 的最近可见顶点; 退化时取全环最近点。
    let mut best: Option<(usize, f32)> = None;
    for (oi, op) in outer.iter().enumerate() {
        let d = (*op - hp).length_sq();
        let visible = !outer.iter().enumerate().any(|(k, q)| {
            k != oi && point_in_tri(*q, hp, *op, outer[(oi + 1) % outer.len()])
        });
        if visible && best.map(|(_, bd)| d < bd).unwrap_or(true) {
            best = Some((oi, d));
        }
    }
    let oi = best.map(|(i, _)| i).unwrap_or_else(|| {
        outer
            .iter()
            .enumerate()
            .min_by(|a, b| {
                (*a.1 - hp).length_sq().partial_cmp(&(*b.1 - hp).length_sq()).unwrap()
            })
            .map(|(i, _)| i)
            .unwrap_or(0)
    });
    let mut merged = Vec::with_capacity(outer.len() + hole.len() + 2);
    merged.extend_from_slice(&outer[..=oi]);
    for k in 0..=hole.len() {
        merged.push(hole[(hi + k) % hole.len()]);
    }
    merged.extend_from_slice(&outer[oi..]);
    // 去重复相邻点(桥接缝)。
    merged.dedup_by(|a, b| (*a - *b).length() < 1e-6);
    merged
}

/// 图标 → 单色 Mesh。viewport → rect 等比缩放(短边适配, 居中),
/// fill-rule 按路径属性, alpha 按路径不透明度乘 tint。
pub fn icon_mesh(icon: &Icon, rect: Rect, tint: Color32) -> Mesh {
    let scale = (rect.width() / icon.viewport_width).min(rect.height() / icon.viewport_height);
    let offset = rect.center() - Vec2::new(icon.viewport_width, icon.viewport_height) * (scale / 2.0);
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
        let subs = parse_path(path.d);
        let evenodd = path.fill_rule == "evenodd";
        let polys = normalize_fill(&subs, evenodd);
        let rgba = tint.to_srgba_unmultiplied();
        let color = Color32::from_rgba_unmultiplied(
            rgba[0], rgba[1], rgba[2],
            (rgba[3] as f32 * path.alpha).round() as u8,
        );
        for poly in polys {
            let pts: Vec<Pos2> = poly.iter().map(|&p| map(p)).collect();
            let tris = ear_clip(&pts);
            let base = mesh.vertices.len() as u32;
            for p in &pts {
                mesh.colored_vertex(*p, color);
            }
            for [a, b, c] in tris {
                mesh.add_triangle(base + a as u32, base + b as u32, base + c as u32);
            }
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