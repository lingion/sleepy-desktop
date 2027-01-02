//! jw-5 oracle: JwProtocolAllTypesTest.kt(3 例)+ SchoolsJsonConsistencyTest.kt
//! (10 例)逐字搬入(b356e2349)。protocol_category 为 JwProtocol.category
//! (:682-709)新译入 draft.rs; 其余为既有实现回归锁。
//! loader 一致性: catalog::parse_schools_json 消费 crate assets/schools.json
//! (与 shared_catalog vendored byte-identical 测试互锁)。

use std::collections::BTreeSet;

use sleepy_jw::catalog::{self, School, FACTORY_KEYS};
use sleepy_jw::draft::{protocol_category, protocol_display_name, ALL_TYPES, WAKEUP_COMPAT_TYPES};
use sleepy_jw::registry::parser_for;

fn schools() -> Vec<School> {
    catalog::parse_schools_json(include_str!("../assets/schools.json")).expect("schools.json")
}

// ══ JwProtocolAllTypesTest ══

// 基线: ALL_TYPES contains cf_new。
#[test]
fn all_types_contains_cf_new() {
    assert!(ALL_TYPES.contains(&"cf_new"));
    assert_eq!("青果教务（新版）", protocol_display_name(Some("cf_new")));
    assert_eq!("cf", protocol_category(Some("cf_new")));
}

// 基线: hunan protocols keep their catalog IDs and category。
#[test]
fn hunan_protocols_keep_catalog_ids_and_category() {
    for ty in ["hnust", "hniu"] {
        assert!(ALL_TYPES.contains(&ty), "{ty}");
        assert_eq!("hnust", protocol_category(Some(ty)), "{ty}");
    }
}

// 基线: ALL_TYPES has consistent displayName for every entry。
#[test]
fn all_types_consistent_display_name_and_category() {
    let known: BTreeSet<&str> = [
        "qz", "zf", "urp", "wisedu", "cqu", "chaoxing", "eams5", "hnust", "cf", "other",
    ]
    .into_iter()
    .collect();
    for t in ALL_TYPES {
        assert!(
            !protocol_display_name(Some(t)).trim().is_empty(),
            "type {t} displayName 必须非空"
        );
        assert!(
            known.contains(protocol_category(Some(t)).as_str()),
            "type {t} category 必须落到已知档位之一"
        );
    }
}

// ══ SchoolsJsonConsistencyTest ══

// 基线: every school type is a declared protocol constant。
#[test]
fn every_school_type_is_declared_protocol_constant() {
    let declared: BTreeSet<&str> = [
        "zf",
        "zf_1",
        "zf_new",
        "urp",
        "urp_new",
        "qz",
        "qz_old",
        "qz_crazy",
        "qz_br",
        "qz_with_node",
        "qz_ieas",
        "qz_app",
        "ucas",
        "cf",
        "cf_new",
        "pku",
        "bnuz",
        "hnust",
        "hniu",
        "wisedu",
        "cqu",
        "chaoxing",
        "boya_pp",
        "eams5",
        "seu",
        "zju",
        "ustc",
        "scu",
        "neu",
        "whut",
        "classic_eams",
        "bjtu",
        "yethan",
        "xju_post",
        "kust",
        "nuit",
        "thu",
        "sg_asset",
        "jw_home",
    ]
    .into_iter()
    .collect();
    let bad: Vec<(String, String)> = schools()
        .into_iter()
        .filter(|s| {
            s.ty.as_deref()
                .map(|t| !declared.contains(t) && !WAKEUP_COMPAT_TYPES.contains(&t))
                .unwrap_or(false)
        })
        .map(|s| (s.name, s.ty.unwrap()))
        .collect();
    assert_eq!(0, bad.len(), "type 未在 JwProtocol 声明的条目: {bad:?}");
}

// 基线: every school type is routable to a parser (isRoutable = 工厂键存在)。
#[test]
fn every_school_type_is_routable_to_parser() {
    let unrouted: Vec<(String, String)> = schools()
        .into_iter()
        .filter(|s| {
            s.ty.as_deref()
                .map(|t| !FACTORY_KEYS.contains(&t))
                .unwrap_or(false)
        })
        .map(|s| (s.name, s.ty.unwrap()))
        .collect();
    assert_eq!(0, unrouted.len(), "无法路由的条目: {unrouted:?}");
}

// 基线: every school type exposes displayName and category。
#[test]
fn every_school_type_exposes_display_name_and_category() {
    let bad: Vec<String> = schools()
        .into_iter()
        .filter(|s| {
            s.ty.as_deref()
                .map(|t| {
                    protocol_display_name(Some(t)).trim().is_empty()
                        || protocol_category(Some(t)).trim().is_empty()
                })
                .unwrap_or(false)
        })
        .filter_map(|s| s.ty)
        .collect();
    assert_eq!(0, bad.len(), "displayName/category 缺失的 type: {bad:?}");
}

// 基线: supported and unverified entries have valid import configuration。
#[test]
fn supported_and_unverified_entries_have_valid_import_configuration() {
    let entries = schools();
    let bad: Vec<String> = entries
        .iter()
        .filter(|s| (s.is_supported() || s.is_unverified()) && !s.can_import())
        .map(|s| s.name.clone())
        .collect();
    assert_eq!(0, bad.len(), "Invalid import entries: {bad:?}");
    assert!(entries
        .iter()
        .filter(|s| s.is_pending())
        .all(|s| !s.can_import()));
}

// 基线: catalogue keys are unique and expanded entries have explicit identities。
#[test]
fn catalogue_keys_unique_and_expanded_entries_have_identities() {
    let entries = schools();
    let keys: BTreeSet<String> = entries.iter().map(|s| s.stable_key()).collect();
    assert_eq!(entries.len(), keys.len(), "stableKey 必须唯一");
    assert!(
        entries
            .iter()
            .filter(|s| !s.is_supported())
            .all(|s| !s.catalog_id.trim().is_empty()),
        "非 supported 条目必须有显式 catalogId"
    );
}

// 基线: at least 14 protocol types are exercised by the school list。
#[test]
fn at_least_14_protocol_types_exercised() {
    let used: BTreeSet<String> = schools().into_iter().filter_map(|s| s.ty).collect();
    let exercised = ALL_TYPES.iter().filter(|t| used.contains(**t)).count();
    assert!(
        exercised >= 14,
        "schools.json 至少覆盖 14 个 type, 实际 {used:?} (exercised={exercised})"
    );
}

// 基线: all routable types can actually parse a trivial source without crashing。
// qz_crazy 在清单 0 校使用但 Registry 必须能造它 — 防枚举漂移回潮。
#[test]
fn all_routable_types_parse_trivial_source_without_crashing() {
    for t in ALL_TYPES {
        if !FACTORY_KEYS.contains(&t) {
            continue;
        }
        let out = parser_for(t, "<html><body></body></html>");
        assert!(out.is_ok(), "type={t} 应产出 parser 输出, got {out:?}");
    }
}

// 基线: explicitly listed drift-prone types have live entries。
#[test]
fn drift_prone_types_have_live_entries() {
    let entries = schools();
    let types: Vec<&str> = entries.iter().filter_map(|s| s.ty.as_deref()).collect();
    for t in ["hnust", "cf", "pku", "bnuz"] {
        assert!(
            types.iter().filter(|&&x| x == t).count() >= 1,
            "type={t} 应至少有 1 所学校"
        );
    }
    // 湖南科技大学 / 潇湘学院 / 东北石油大学
    let hnust = entries
        .iter()
        .filter(|s| s.is_supported() && s.ty.as_deref() == Some("hnust"))
        .count();
    assert_eq!(3, hnust);
}

// 基线: B-batch first wave (seu zju ustc scu) has at least one live entry each。
#[test]
fn b_batch_first_wave_has_live_entries() {
    let types: Vec<String> = schools().into_iter().filter_map(|s| s.ty).collect();
    for t in ["seu", "zju", "ustc", "scu", "neu"] {
        assert!(
            types.iter().filter(|x| x.as_str() == t).count() >= 1,
            "B档第一波 type={t} 应至少有 1 所学校"
        );
    }
}

// 基线: status field if present is one of the known lifecycle values。
#[test]
fn status_field_is_known_lifecycle_value() {
    let known: BTreeSet<&str> = [
        "supported",
        "pending",
        "grad_supported",
        "grad_pending",
        "legacy",
        "unverified",
        "grad_unverified",
    ]
    .into_iter()
    .collect();
    let arr: serde_json::Value =
        serde_json::from_str(include_str!("../assets/schools.json")).expect("json");
    let mut bad: Vec<String> = Vec::new();
    for s in arr.as_array().expect("array") {
        let status = s.get("status").and_then(|v| v.as_str()).unwrap_or("");
        if !status.trim().is_empty() && !known.contains(status) {
            bad.push(format!(
                "{}={status}",
                s.get("name").and_then(|v| v.as_str()).unwrap_or("")
            ));
        }
    }
    assert_eq!(0, bad.len(), "非法 status 值: {bad:?}");
}
