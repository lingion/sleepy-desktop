//! SchoolSearchIndex 直译契约测试。测试数据取自安卓真实目录条目
//! (schools.json, baseline b356e2349)。

use sleepy_jw::catalog;
use sleepy_jw::school_search::SchoolSearchIndex;

const SCHOOLS_JSON: &str = include_str!("../assets/schools.json");

fn real_schools() -> Vec<sleepy_jw::catalog::School> {
    catalog::parse_schools_json(SCHOOLS_JSON).expect("schools.json parses")
}

#[test]
fn search_blank_query_returns_all_schools_in_original_order() {
    let schools = real_schools();
    let index = SchoolSearchIndex::new(&schools);
    let all = index.search("");
    assert_eq!(all.len(), schools.len());
    assert_eq!(all[0].catalog_id, schools[0].catalog_id);
}

#[test]
fn search_matches_by_name_substring_case_insensitively() {
    let schools = real_schools();
    let index = SchoolSearchIndex::new(&schools);
    let found = index.search("哈尔滨工程");
    assert!(found.iter().any(|s| s.name == "哈尔滨工程大学"));
}

#[test]
fn search_matches_by_pinyin_short_code() {
    let schools = real_schools();
    let index = SchoolSearchIndex::new(&schools);
    // 哈尔滨工程大学 的拼音简码是 "hhebgcdx"(sortKey="H" 单字母前置)。
    let found = index.search("hhebgcdx");
    assert!(found.iter().any(|s| s.name == "哈尔滨工程大学"));
}

#[test]
fn search_matches_by_sort_key_full() {
    let schools = real_schools();
    let index = SchoolSearchIndex::new(&schools);
    let found = index.search("haerbingongchengdaxue");
    assert!(found.iter().any(|s| s.name == "哈尔滨工程大学"));
}

#[test]
fn search_matches_by_alias_and_ranks_alias_hits_first() {
    let schools = real_schools();
    let index = SchoolSearchIndex::new(&schools);
    // 真实数据: "安徽医科大学" 是 安徽第二医学院 的别名(alias 命中), 同时也是
    // 另外三所学校名称本身的子串(名称命中, 非别名命中)。别名命中应排最前,
    // 其余按目录原有相对顺序保留(稳定排序)。
    let found = index.search("安徽医科大学");
    let names: Vec<&str> = found.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(
        names,
        vec![
            "安徽第二医学院",
            "安徽医科大学",
            "安徽医科大学临床医学院",
            "安徽医科大学 - 研究生",
        ]
    );
}

#[test]
fn search_empty_result_for_unmatched_query() {
    let schools = real_schools();
    let index = SchoolSearchIndex::new(&schools);
    assert!(index.search("这所学校绝对不存在于目录里zzz999").is_empty());
}
