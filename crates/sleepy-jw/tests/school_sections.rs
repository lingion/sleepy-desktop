//! groupByLetter 直译契约测试。测试数据取自安卓真实目录条目
//! (schools.json, baseline b356e2349)。

use sleepy_jw::catalog::{self, School};
use sleepy_jw::school_sections::group_by_letter;

const SCHOOLS_JSON: &str = include_str!("../assets/schools.json");

#[test]
fn group_by_letter_groups_real_catalog_by_first_letter_sorted_within_group() {
    let schools = catalog::parse_schools_json(SCHOOLS_JSON).expect("schools.json parses");
    let sections = group_by_letter(&schools);
    assert!(!sections.is_empty());
    // schools.json(2890 所)目前全部 sortKey 以字母开头, 不应产生 "★" 组。
    assert!(sections.iter().all(|s| s.letter != "★"));
    // 组内必须严格按 sort_order_key 升序(字典序), 组间顺序随排序后的首次
    // 出现顺序而定(linkedMapOf 语义)。
    for section in &sections {
        let keys: Vec<String> = section.schools.iter().map(|s| s.sort_order_key()).collect();
        let mut sorted_keys = keys.clone();
        sorted_keys.sort();
        assert_eq!(keys, sorted_keys, "组 {} 内部未按拼音排序", section.letter);
    }
    // 总数守恒: 分组不丢项、不重复项。
    let total: usize = sections.iter().map(|s| s.schools.len()).sum();
    assert_eq!(total, schools.len());
}

#[test]
fn group_by_letter_falls_back_to_star_for_non_letter_sort_key() {
    // 真实目录当前没有非字母 sortKey 的条目, 这里用最小构造锁定该分支行为
    // (安卓源码明确保留了该兜底, 一旦目录出现 "#"/"通" 类分组就不会崩溃)。
    let starred = School::new("#", "我的学校占位", "https://example.com", None);
    let lettered = School::new(
        "H",
        "哈尔滨工程大学",
        "https://jwgl.hrbeu.edu.cn/",
        Some("wisedu"),
    );
    let sections = group_by_letter(&[starred, lettered]);
    let star = sections
        .iter()
        .find(|s| s.letter == "★")
        .expect("★ 分组存在");
    assert_eq!(star.schools.len(), 1);
    assert_eq!(star.schools[0].name, "我的学校占位");
}

#[test]
fn group_by_letter_empty_input_returns_empty() {
    assert!(group_by_letter(&[]).is_empty());
}
