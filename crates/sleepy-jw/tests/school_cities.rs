//! SchoolCityIndex 直译契约测试。测试数据取自安卓真实资产 schools.json /
//! school_cities.json (baseline b356e2349)。

use sleepy_jw::catalog::{self, School};
use sleepy_jw::school_cities::{
    apply_cities, normalize_city, parse_school_cities, schools_in_city,
};

const SCHOOLS_JSON: &str = include_str!("../assets/schools.json");
const SCHOOL_CITIES_JSON: &str = include_str!("../assets/school_cities.json");

#[test]
fn parse_school_cities_loads_real_vendored_asset() {
    let index = parse_school_cities(SCHOOL_CITIES_JSON).expect("school_cities.json parses");
    // 真实条目: 三峡大学 -> ["宜昌市"], 上海交通大学 -> ["上海市"]。
    assert_eq!(
        index.get("三峡大学").map(Vec::as_slice),
        Some(["宜昌市".to_string()].as_slice())
    );
    assert_eq!(
        index.get("上海交通大学").map(Vec::as_slice),
        Some(["上海市".to_string()].as_slice())
    );
}

#[test]
fn normalize_city_strips_shi_suffix() {
    assert_eq!(normalize_city("宜昌市"), "宜昌");
    assert_eq!(normalize_city("上海市"), "上海");
}

#[test]
fn normalize_city_applies_linxia_special_case() {
    // 临夏现代职业学院的真实城市声明是 "临夏州"(无 "市" 后缀)。
    assert_eq!(normalize_city("临夏州"), "临夏回族自治州");
}

#[test]
fn normalize_city_applies_kunshan_special_case() {
    // 昆山杜克大学的真实城市声明是 "昆山市"。
    assert_eq!(normalize_city("昆山市"), "苏州");
    assert_eq!(normalize_city("昆山"), "苏州");
}

#[test]
fn apply_cities_matches_by_exact_school_name() {
    let schools = catalog::parse_schools_json(SCHOOLS_JSON).expect("schools.json parses");
    let index = parse_school_cities(SCHOOL_CITIES_JSON).expect("school_cities.json parses");
    let with_cities = apply_cities(&schools, &index);

    let ahyz = with_cities
        .iter()
        .find(|s| s.name == "安徽第二医学院")
        .expect("安徽第二医学院 present");
    assert_eq!(ahyz.cities, vec!["合肥市".to_string()]);

    let gdnuit = with_cities
        .iter()
        .find(|s| s.name == "广东东软学院")
        .expect("广东东软学院 present");
    assert_eq!(gdnuit.cities, vec!["佛山市".to_string()]);
}

#[test]
fn apply_cities_leaves_unmatched_schools_empty() {
    let school = School::new("Z", "不存在的学校占位", "https://example.com", None);
    let index = parse_school_cities(SCHOOL_CITIES_JSON).expect("school_cities.json parses");
    let result = apply_cities(std::slice::from_ref(&school), &index);
    assert!(result[0].cities.is_empty());
}

#[test]
fn schools_in_city_normalizes_before_matching_and_handles_special_cases() {
    let mut linxia = School::new(
        "L",
        "临夏现代职业学院",
        "https://lxxdzy.com/user/login",
        Some("jw_home"),
    );
    linxia.cities = vec!["临夏州".to_string()];
    let mut kunshan = School::new(
        "K",
        "昆山杜克大学",
        "https://shib.oit.duke.edu/idp/authn/external",
        Some("jw_home"),
    );
    kunshan.cities = vec!["昆山市".to_string()];
    let schools = vec![linxia.clone(), kunshan.clone()];

    // 用户输入 "临夏回族自治州"(全称)应命中声明为 "临夏州" 的学校。
    let found = schools_in_city(&schools, "临夏回族自治州");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].name, "临夏现代职业学院");

    // 用户输入 "苏州" 应命中声明城市为 "昆山市" 的学校(业务并入规则)。
    let found = schools_in_city(&schools, "苏州");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].name, "昆山杜克大学");
}

#[test]
fn schools_in_city_dedupes_by_stable_key_and_sorts_by_order_key_then_name() {
    let mut a = School::new(
        "H",
        "哈尔滨工程大学",
        "https://jwgl.hrbeu.edu.cn/",
        Some("wisedu"),
    );
    a.cities = vec!["哈尔滨市".to_string()];
    a.sort_key_full = "haerbingongchengdaxue".to_string();
    let mut dup = a.clone();
    dup.catalog_id = a.catalog_id.clone(); // 同 stable_key(sortKey_name 相同)
    let mut b = School::new(
        "H",
        "哈尔滨工业大学",
        "https://jwb.hit.edu.cn/",
        Some("hit"),
    );
    b.cities = vec!["哈尔滨市".to_string()];
    b.sort_key_full = "haerbingongyedaxue".to_string();

    let schools = vec![a.clone(), dup, b.clone()];
    let found = schools_in_city(&schools, "哈尔滨");
    // 重复的 a 条目(同 stable_key)只保留一条; 组内按完整拼音排序,
    // "haerbingongchengdaxue" < "haerbingongyedaxue"。
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].name, "哈尔滨工程大学");
    assert_eq!(found[1].name, "哈尔滨工业大学");
}

#[test]
fn schools_in_city_blank_city_returns_empty() {
    let schools = vec![School::new(
        "H",
        "哈尔滨工程大学",
        "https://jwgl.hrbeu.edu.cn/",
        Some("wisedu"),
    )];
    assert!(schools_in_city(&schools, "   ").is_empty());
    assert!(schools_in_city(&schools, "市").is_empty());
}
