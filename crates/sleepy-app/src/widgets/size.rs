//! WidgetSizeCore.kt(b356e2349)逐字直译: 尺寸候选定向选择 + 回退语义。
//! 判定序: 镜像对(宽差 <=2dp, 恰两份)取矮; 有 hint 取两边差之和最小(同距取面积小);
//! 无 hint 默认竖放(h>=w 优先, 宽度降序, 高度升序)。Kotlin minWithOrNull 稳定取首,
//! Rust min_by 同语义(相等取先出现者), sortedByDescending 稳定排序同口径。

/// MIRROR_TOLERANCE_DP(WidgetSizeCore.kt:21)。
const MIRROR_TOLERANCE_DP: f32 = 2.0;

/// pickSizeDp(:25-56)。sizes = (宽, 高) dp 候选; hint = 当前 cell (宽, 高), 缺省 None。
pub fn pick_size_dp(sizes: &[(f32, f32)], hint: Option<(f32, f32)>) -> Option<(f32, f32)> {
    let valid: Vec<(f32, f32)> = sizes
        .iter()
        .copied()
        .filter(|&(w, h)| w > 0.0 && h > 0.0)
        .collect();
    if valid.is_empty() {
        return None;
    }
    if valid.len() == 1 {
        return Some(valid[0]);
    }
    // 镜像判据用宽度接近的两份(排序仅用于取最宽 vs 次宽作对参照; 稳定降序)。
    let mut sorted_by_width = valid.clone();
    sorted_by_width.sort_by(|a, b| b.0.total_cmp(&a.0));
    let widest = sorted_by_width[0];
    let second = sorted_by_width[1];
    let mirror_pair = valid.len() == 2 && (widest.0 - second.0).abs() <= MIRROR_TOLERANCE_DP;
    if mirror_pair {
        // 同方向 OEM 镜像 → 高度小者, 高度不足滚动分支兜底。
        return Some(if widest.1 <= second.1 { widest } else { second });
    }
    let hint_dp = hint.filter(|&(w, h)| w > 0.0 && h > 0.0);
    match hint_dp {
        Some((hw, hh)) => valid.into_iter().min_by(|a, b| {
            let da = (a.0 - hw).abs() + (a.1 - hh).abs();
            let db = (b.0 - hw).abs() + (b.1 - hh).abs();
            da.total_cmp(&db)
                .then_with(|| (a.0 * a.1).total_cmp(&(b.0 * b.1)))
        }),
        None => valid.into_iter().min_by(|a, b| {
            let ka = i32::from(a.1 < a.0);
            let kb = i32::from(b.1 < b.0);
            ka.cmp(&kb)
                .then_with(|| b.0.total_cmp(&a.0))
                .then_with(|| a.1.total_cmp(&b.1))
        }),
    }
}

/// fallbackSizeDp(:64-68): MIN 在用 MIN, MIN 缺失退 MAX, 全缺安全默认 250x100(逐轴独立)。
pub fn fallback_size_dp(min_w: i32, min_h: i32, max_w: i32, max_h: i32) -> (i32, i32) {
    let w = if min_w > 0 {
        min_w
    } else if max_w > 0 {
        max_w
    } else {
        250
    };
    let h = if min_h > 0 {
        min_h
    } else if max_h > 0 {
        max_h
    } else {
        100
    };
    (w, h)
}
