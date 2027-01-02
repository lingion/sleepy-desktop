//! 学校选校页的字母分组 (SchoolSelectScreen.groupByLetter 移植)。
//! Android parity: com/lingion/sleepy/ui/screen/imports/SchoolSelectScreen.kt
//! 的私有函数 `schoolSortKey` / `groupByLetter` (baseline b356e2349)。纯数据
//! 逻辑, 不含任何 UI: 产出按首字母分组、组内按完整拼音排序的结果, 供选校页
//! 下一批 (C05a) 直接渲染。

use crate::catalog::School;

/// 一个字母分组及其按拼音排序后的学校列表。
pub struct SchoolSection {
    pub letter: String,
    pub schools: Vec<School>,
}

/// groupByLetter 直译: 先按 School::sort_order_key(完整拼音排序键, 形如
/// "字母|拼音") 对全量学校排序; `linkedMapOf` 按首次出现顺序分组——分组字母
/// 直接取 sort_order_key 的 "字母|" 前缀, 与 Kotlin `sortKey[0].uppercase()`/
/// "★" 完全同源(同一函数算出), 避免两套字母判定逻辑产生分歧。排序后同前缀
/// 的学校天然相邻, 因此只需与上一组比较即可正确分组。
pub fn group_by_letter(schools: &[School]) -> Vec<SchoolSection> {
    if schools.is_empty() {
        return Vec::new();
    }
    let mut sorted: Vec<(String, School)> = schools
        .iter()
        .map(|s| (s.sort_order_key(), s.clone()))
        .collect();
    sorted.sort_by(|a, b| a.0.cmp(&b.0));

    let mut sections: Vec<SchoolSection> = Vec::new();
    for (key, school) in sorted {
        let letter = key.split('|').next().unwrap_or("★").to_string();
        match sections.last_mut() {
            Some(last) if last.letter == letter => last.schools.push(school),
            _ => sections.push(SchoolSection {
                letter,
                schools: vec![school],
            }),
        }
    }
    sections
}
