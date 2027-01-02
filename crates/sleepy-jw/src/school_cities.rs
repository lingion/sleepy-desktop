//! 学校城市元数据 (SchoolCityIndex 移植)。
//! Android parity: com/lingion/sleepy/data/jw/SchoolCityIndex.kt + 调用方
//! JwImportViewModel 对学校列表附加城市字段的逻辑 (baseline b356e2349)。
//! 城市元数据与教务目录分离, 因此不能改变 URL 或协议——这里只产出/消费
//! `School.cities`, 从不触碰 school 的其它字段。

use std::collections::HashMap;

use serde_json::Value;

use crate::catalog::School;
use crate::orgjson;
use crate::script::grammar;

/// SchoolCityIndex.parse 直译: `{"schools": {校名: [城市...]}}`, 对每所学校的
/// 城市数组过滤掉空白项; `_` 前缀的旁路元数据键(_source/_sourceDate/...)
/// 不是 "schools" 本身, 因此天然被 `getJSONObject("schools")` 排除在外。
pub fn parse_school_cities(text: &str) -> Option<HashMap<String, Vec<String>>> {
    let root = orgjson::strict_object(text)?;
    let schools = match root.get("schools") {
        Some(Value::Object(map)) => map,
        _ => return None,
    };
    let mut out = HashMap::with_capacity(schools.len());
    for (name, value) in schools {
        let Value::Array(items) = value else {
            return None;
        };
        let mut cities = Vec::with_capacity(items.len());
        for item in items {
            let Value::String(city) = item else {
                return None;
            };
            if !city.trim().is_empty() {
                cities.push(city.clone());
            }
        }
        out.insert(name.clone(), cities);
    }
    Some(out)
}

/// SchoolCityIndex.normalizeCity 直译: 去 "市" 后缀后两条硬编码特例——
/// "临夏州"→"临夏回族自治州"(全称归一), "昆山"→"苏州"(业务决策: 昆山并入
/// 苏州地级市的招生/落户统计口径, 不是字符串噪音)。
pub fn normalize_city(city: &str) -> String {
    let trimmed = grammar::kotlin_trim(city);
    let name = trimmed.strip_suffix('市').unwrap_or(trimmed);
    match name {
        "临夏州" => "临夏回族自治州".to_string(),
        "昆山" => "苏州".to_string(),
        other => other.to_string(),
    }
}

/// JwImportViewModel 对 schools 列表附加城市字段: `cities = cityIndex[name]`,
/// 按学校名精确匹配(非归一化名), 未命中则为空列表。
pub fn apply_cities(schools: &[School], city_index: &HashMap<String, Vec<String>>) -> Vec<School> {
    schools
        .iter()
        .map(|school| {
            let mut next = school.clone();
            next.cities = city_index.get(&school.name).cloned().unwrap_or_default();
            next
        })
        .collect()
}

/// SchoolCityIndex.schoolsInCity 直译: 按归一化城市名过滤(任一已声明城市
/// 归一化后相等即命中), 按 `stable_key` 去重(保留先出现的一条), 再按
/// `sort_order_key` 排序、同键按名称排序。城市为空白时直接返回空列表。
pub fn schools_in_city(schools: &[School], city: &str) -> Vec<School> {
    let normalized = normalize_city(city);
    if grammar::kotlin_trim(&normalized).is_empty() {
        return Vec::new();
    }
    let mut seen = std::collections::HashSet::new();
    let mut matched: Vec<School> = schools
        .iter()
        .filter(|school| {
            school
                .cities
                .iter()
                .any(|c| normalize_city(c) == normalized)
        })
        .filter(|school| seen.insert(school.stable_key()))
        .cloned()
        .collect();
    matched.sort_by(|a, b| {
        a.sort_order_key()
            .cmp(&b.sort_order_key())
            .then_with(|| a.name.cmp(&b.name))
    });
    matched
}
