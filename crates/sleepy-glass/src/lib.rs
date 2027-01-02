//! Liquid glass rendering primitives, ported from Sleepy Android v1.1.0
//! libraries/liquid-glass/runtime (FLClash 1:1 AGSL port, GPL-3.0).
//! 玻璃域批 1(A 级直译): 超椭圆路径、弹簧/jelly 物理、材质工厂、dp 几何契约。
//! WGSL shader translation and wgpu backdrop pipeline land in later glass batches.

/// 冻结参照基线 commit(release: Sleepy v1.1.0)。
pub const BASELINE: &str = "b356e2349";

pub mod contour;
pub mod control;
pub mod fallback;
pub mod geometry;
pub mod material;
pub mod physics;
pub mod pipeline;
pub mod shader;
pub mod shape;
pub mod vertical;
