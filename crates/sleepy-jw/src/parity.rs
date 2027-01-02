//! 单/双周端点修正共享工具。Kotlin parity: JwParity.kt (b356e2349)。
//! Sleepy 语义: type 0=每周 1=单周(奇数周) 2=双周(偶数周)。

/// 单/双周起点端点修正: 单周起点须奇数 / 双周起点须偶数。
/// 修正后超出 endWeek (端点相等场景如 "6-6(单)" → 7,6) 时把 end 一并抬到
/// start — 端点倒挂会把课挤到错误周, 让它落回首个合法周。
pub fn adjusted_range(start_week: i32, end_week: i32, parity: i32) -> (i32, i32) {
    if parity != 1 && parity != 2 {
        return (start_week, end_week);
    }
    let start = if parity == 1 {
        if start_week % 2 == 0 {
            start_week + 1
        } else {
            start_week
        }
    } else if start_week % 2 != 0 {
        start_week + 1
    } else {
        start_week
    };
    (start, end_week.max(start))
}
