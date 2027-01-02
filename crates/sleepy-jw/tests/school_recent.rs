//! RecentJwSchools.resolve 直译契约测试。测试数据取自安卓真实目录条目
//! (schools.json, baseline b356e2349); merge/sanitize 已在
//! sleepy_core::prefs::store 落地, 此处验证 jw 层 resolve 与之组合可用。

use sleepy_jw::catalog;
use sleepy_jw::school_recent::{resolve, MAX_ENTRIES};

const SCHOOLS_JSON: &str = include_str!("../assets/schools.json");

fn real_schools() -> Vec<sleepy_jw::catalog::School> {
    catalog::parse_schools_json(SCHOOLS_JSON).expect("schools.json parses")
}

#[test]
fn resolve_restores_schools_in_recorded_order() {
    let schools = real_schools();
    let hrbeu = schools
        .iter()
        .find(|s| s.name == "哈尔滨工程大学")
        .unwrap()
        .stable_key();
    let ahyz = schools
        .iter()
        .find(|s| s.name == "安徽第二医学院")
        .unwrap()
        .stable_key();
    let keys = vec![ahyz.clone(), hrbeu.clone()];
    let resolved = resolve(&keys, &schools, MAX_ENTRIES);
    assert_eq!(resolved.len(), 2);
    assert_eq!(resolved[0].stable_key(), ahyz);
    assert_eq!(resolved[1].stable_key(), hrbeu);
}

#[test]
fn resolve_skips_delisted_keys_without_leaving_gaps() {
    let schools = real_schools();
    let hrbeu = schools
        .iter()
        .find(|s| s.name == "哈尔滨工程大学")
        .unwrap()
        .stable_key();
    let keys = vec!["moe:does_not_exist_anymore".to_string(), hrbeu.clone()];
    let resolved = resolve(&keys, &schools, MAX_ENTRIES);
    assert_eq!(resolved.len(), 1);
    assert_eq!(resolved[0].stable_key(), hrbeu);
}

#[test]
fn resolve_sanitizes_blank_and_duplicate_keys_before_mapping() {
    let schools = real_schools();
    let hrbeu = schools
        .iter()
        .find(|s| s.name == "哈尔滨工程大学")
        .unwrap()
        .stable_key();
    let keys = vec![
        "".to_string(),
        hrbeu.clone(),
        hrbeu.clone(),
        "  ".to_string(),
    ];
    let resolved = resolve(&keys, &schools, MAX_ENTRIES);
    assert_eq!(resolved.len(), 1);
    assert_eq!(resolved[0].stable_key(), hrbeu);
}

#[test]
fn resolve_respects_limit() {
    let schools = real_schools();
    let keys: Vec<String> = schools.iter().take(5).map(|s| s.stable_key()).collect();
    let resolved = resolve(&keys, &schools, 3);
    assert_eq!(resolved.len(), 3);
}

#[test]
fn resolve_works_with_core_prefs_store_round_trip() {
    // merge/sanitize 已在 sleepy-core 落地, 这里验证组合链路(记录 -> 读回
    // -> jw 层按目录回填)与安卓 RecentJwSchools 的使用方式一致。
    use sleepy_core::prefs::store::{AppPrefs, JsonFilePrefs};

    let mut prefs = AppPrefs::new(JsonFilePrefs::in_memory());
    let schools = real_schools();
    let hrbeu = schools
        .iter()
        .find(|s| s.name == "哈尔滨工程大学")
        .unwrap()
        .stable_key();
    let ahyz = schools
        .iter()
        .find(|s| s.name == "安徽第二医学院")
        .unwrap()
        .stable_key();
    prefs.record_recent_jw_school(&ahyz);
    prefs.record_recent_jw_school(&hrbeu);
    let keys = prefs.get_recent_jw_school_keys();
    let resolved = resolve(
        &keys,
        &schools,
        sleepy_core::prefs::store::RECENT_JW_MAX_ENTRIES,
    );
    assert_eq!(resolved.len(), 2);
    assert_eq!(resolved[0].stable_key(), hrbeu, "最近一次导入置顶");
    assert_eq!(resolved[1].stable_key(), ahyz);
}
