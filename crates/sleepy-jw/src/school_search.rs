//! 学校搜索索引 (SchoolSearchIndex 移植)。
//! Android parity: com/lingion/sleepy/data/jw/SchoolSearchIndex.kt (baseline
//! b356e2349)。检索词在构造时一次性算好, 而不是每次按键都重新计算拼音。

use crate::catalog::School;
use crate::pinyin;

struct Entry {
    school: School,
    terms: Vec<String>,
    aliases: Vec<String>,
}

/// SchoolSearchIndex 直译: 每所学校预计算 [name, sortKeyFull, 拼音简码] + 别名
/// (全部小写)作为检索词集合; 别名单独保留一份(小写), 用于排序时把别名命中
/// 的结果排到前面。
pub struct SchoolSearchIndex {
    entries: Vec<Entry>,
    schools: Vec<School>,
}

impl SchoolSearchIndex {
    pub fn new(schools: &[School]) -> Self {
        let entries = schools
            .iter()
            .map(|school| {
                let aliases: Vec<String> =
                    school.aliases.iter().map(|a| a.to_lowercase()).collect();
                let mut terms: Vec<String> = vec![
                    school.name.to_lowercase(),
                    school.sort_key_full.to_lowercase(),
                    pinyin::name_pinyin_short(&school.name, &school.sort_key).to_lowercase(),
                ];
                terms.extend(aliases.iter().cloned());
                Entry {
                    school: school.clone(),
                    terms,
                    aliases,
                }
            })
            .collect();
        Self {
            entries,
            schools: schools.to_vec(),
        }
    }

    /// SchoolSearchIndex.search 直译: 空白查询原样返回全部学校(不排序、不
    /// 过滤); 否则按检索词包含过滤, 再按 "命中别名" 降序稳定排序(别名命中
    /// 的排在前面, 组内保持原有相对顺序)。
    pub fn search(&self, query: &str) -> Vec<School> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return self.schools.clone();
        }
        let q = trimmed.to_lowercase();
        let mut matched: Vec<&Entry> = self
            .entries
            .iter()
            .filter(|entry| entry.terms.iter().any(|term| term.contains(&q)))
            .collect();
        // sortedByDescending(stable): true(命中别名) 排在 false 前面, 同组保序。
        matched.sort_by_key(|entry| !entry.aliases.iter().any(|a| a.contains(&q)));
        matched
            .into_iter()
            .map(|entry| entry.school.clone())
            .collect()
    }
}
