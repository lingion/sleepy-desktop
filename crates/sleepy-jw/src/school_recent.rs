//! 「最近导入的学校」按目录回填 (RecentJwSchools.resolve 移植)。
//! Android parity: com/lingion/sleepy/data/jw/RecentJwSchools.kt (baseline
//! b356e2349)。`merge`/`sanitize` 已在 sleepy-core 的
//! prefs::store::{record_recent_jw_school, get_recent_jw_school_keys} 里落地
//! (读写键 recent_jw_schools 的持久化层); 本模块只补上目录相关的 `resolve`,
//! 它需要 `School` 列表, 天然属于 sleepy-jw 而非不认识学校类型的 sleepy-core。

use crate::catalog::School;

/// RecentJwSchools.MAX_ENTRIES, 与 sleepy_core::prefs::store::RECENT_JW_MAX_ENTRIES
/// 同值(3), 此处独立声明以免要求调用方总是引入 sleepy-core 的内部常量路径。
pub const MAX_ENTRIES: usize = 3;

/// RecentJwSchools.sanitize 直译(independent copy): 过滤空白/去重(保留先出现
/// 的)/按 limit 截断。`resolve` 在映射前会再跑一次, 与安卓源码的防御性顺序
/// 一致——即便调用方已经传入脏数据也不会越界展示。
fn sanitize(keys: &[String], limit: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for key in keys {
        if key.trim().is_empty() || out.contains(key) {
            continue;
        }
        out.push(key.clone());
        if out.len() == limit {
            break;
        }
    }
    out
}

/// RecentJwSchools.resolve 直译: 先 `sanitize` 收敛 key 列表, 再按 `stable_key`
/// 建立目录索引, 按记录顺序逐个回填; 目录里已下架(找不到)的 key 直接跳过,
/// 不留占位, 不中断后续项。
pub fn resolve(keys: &[String], schools: &[School], limit: usize) -> Vec<School> {
    let by_key: std::collections::HashMap<String, &School> = schools
        .iter()
        .map(|school| (school.stable_key(), school))
        .collect();
    sanitize(keys, limit)
        .into_iter()
        .filter_map(|key| by_key.get(&key).map(|school| (*school).clone()))
        .collect()
}
