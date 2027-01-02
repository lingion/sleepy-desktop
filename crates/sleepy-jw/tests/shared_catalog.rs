//! Contract tests for the schools.json catalog loader and JwSchoolInfo
//! semantics. Kotlin parity: JwSchoolInfo.kt + JwImportViewModel.parseSchoolsJson
//! + JwParserRegistry.supports (b356e2349).
//!   Cases ported from JwSchoolInfoTest (10 cases) plus catalog integrity checks
//!   and the declared-school identity cases from JwCcibeCppuShccOccurrenceTest.

use sleepy_jw::catalog::{
    normalize_status, parse_schools_json, supports, School, STATUS_GRAD_PENDING,
    STATUS_GRAD_SUPPORTED, STATUS_GRAD_UNVERIFIED, STATUS_LEGACY, STATUS_PENDING, STATUS_SUPPORTED,
    STATUS_UNVERIFIED,
};

const SCHOOLS_JSON: &[u8] = include_bytes!("../assets/schools.json");

fn school(status: &str, url: &str) -> School {
    School {
        sort_key: "T".into(),
        name: "测试大学".into(),
        url: url.into(),
        ty: Some("zf_new".into()),
        status: status.into(),
        sort_key_full: "ceshidaxue".into(),
        ..School::default()
    }
}

// ---- JwSchoolInfoTest ----

#[test]
fn supported_status_is_supported_and_clickable() {
    let s = school(STATUS_SUPPORTED, "https://jw.example.edu.cn");
    assert!(s.is_supported());
    assert!(!s.is_grad());
    assert!(!s.is_pending());
    assert!(s.has_url());
}

#[test]
fn pending_status_is_not_supported() {
    let s = school(STATUS_PENDING, "https://jw.example.edu.cn");
    assert!(!s.is_supported());
    assert!(!s.is_grad());
    assert!(s.is_pending());
}

#[test]
fn grad_supported_is_supported_and_grad() {
    let s = school(STATUS_GRAD_SUPPORTED, "https://jw.example.edu.cn");
    assert!(s.is_supported());
    assert!(s.is_grad());
    assert!(!s.is_pending());
}

#[test]
fn grad_pending_is_pending_and_grad() {
    let s = school(STATUS_GRAD_PENDING, "https://jw.example.edu.cn");
    assert!(!s.is_supported());
    assert!(s.is_grad());
    assert!(s.is_pending());
}

#[test]
fn legacy_status_is_not_supported() {
    let s = school(STATUS_LEGACY, "https://jw.example.edu.cn");
    assert!(!s.is_supported());
    assert!(!s.is_grad());
    assert!(!s.is_pending());
}

#[test]
fn blank_url_means_not_clickable() {
    let s = school(STATUS_SUPPORTED, "");
    assert!(!s.has_url(), "URL 为空的学校不可点");
    assert!(s.is_supported(), "但 status 仍是 supported");
}

/// `java.net.URI` 端口写法判定(JwSchoolInfo.hasUrl 依赖的
/// `java.net.URI` 解析规则): 冒号后为空合法; 全是数字且不超过
/// `i32::MAX` 合法(可以大于 65535, 也可以带前导 `[::1]` 的 IPv6 主
/// 机); 含非数字字符或数值超出范围整体非法。
#[test]
fn has_url_follows_java_net_uri_port_rules() {
    for url in [
        "https://jw.example.edu.cn:/",
        "https://jw.example.edu.cn:70000/",
        "http://[::1]:/",
    ] {
        let s = school(STATUS_SUPPORTED, url);
        assert!(s.has_url(), "{url} 的端口写法应合法");
    }

    for url in [
        "https://jw.example.edu.cn:abc/",
        "https://jw.example.edu.cn:+80/",
        "https://jw.example.edu.cn:99999999999/",
    ] {
        let s = school(STATUS_SUPPORTED, url);
        assert!(!s.has_url(), "{url} 的端口写法应非法");
    }
}

#[test]
fn status_constants_match_lifecycle_vocabulary() {
    let mut actual = vec![
        STATUS_SUPPORTED,
        STATUS_PENDING,
        STATUS_GRAD_SUPPORTED,
        STATUS_GRAD_PENDING,
        STATUS_LEGACY,
        STATUS_UNVERIFIED,
        STATUS_GRAD_UNVERIFIED,
    ];
    actual.sort_unstable();
    actual.dedup();
    assert_eq!(
        actual,
        vec![
            "grad_pending",
            "grad_supported",
            "grad_unverified",
            "legacy",
            "pending",
            "supported",
            "unverified"
        ]
    );
}

#[test]
fn enable_fetch_defaults_false_and_copies_preserve_it() {
    let s = School::new("T", "测试", "https://a.edu", Some("zf_new"));
    assert!(!s.enable_fetch, "enableFetch 默认 false");
    let enabled = School {
        enable_fetch: true,
        ..s.clone()
    };
    assert!(enabled.enable_fetch);
    assert!(!School::default().enable_fetch);
}

#[test]
fn unverified_admission_requires_a_web_url_and_declared_protocol() {
    let candidate = school(STATUS_UNVERIFIED, "https://jw.example.edu.cn");
    assert!(candidate.can_import());
    assert!(!candidate.is_supported());
    assert!(!School {
        ty: None,
        ..candidate.clone()
    }
    .can_import());
    assert!(!School {
        ty: Some("unknown_future_protocol".into()),
        ..candidate.clone()
    }
    .can_import());
    for url in [
        "",
        "javascript:alert(1)",
        "file:///tmp/page",
        "https:///missing-host",
        "https://user@school.edu/",
    ] {
        assert!(
            !School {
                url: url.into(),
                ..candidate.clone()
            }
            .can_import(),
            "{url}"
        );
    }
    assert!(!school(STATUS_PENDING, "https://jw.example.edu.cn").can_import());
    assert!(!school("future_status", "https://jw.example.edu.cn").can_import());
    assert!(School {
        status: STATUS_GRAD_UNVERIFIED.into(),
        ..candidate
    }
    .is_grad());
}

#[test]
fn stable_keys_preserve_legacy_identity_and_survive_metadata_edits() {
    let original = school(STATUS_SUPPORTED, "https://jw.example.edu.cn");
    assert_eq!(original.stable_key(), "T_测试大学");
    let identified = School {
        catalog_id: "moe:123".into(),
        ..original
    };
    assert_eq!(
        identified.stable_key(),
        School {
            name: "新校名".into(),
            url: "https://new.edu/".into(),
            ..identified
        }
        .stable_key()
    );
    assert_eq!(
        School {
            catalog_id: "  ".into(),
            ..school(STATUS_SUPPORTED, "")
        }
        .stable_key(),
        "T_测试大学",
        "blank catalogId falls back to the legacy key"
    );
}

// ---- catalog loader and asset integrity ----

#[test]
fn vendored_asset_is_byte_identical_to_the_reference_file() {
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(SCHOOLS_JSON);
    assert_eq!(
        format!("{digest:x}"),
        "9aa159358037c18b1ef2df9bc1da429ce964832402b2449ec873debad4e5aacb"
    );
    assert_eq!(SCHOOLS_JSON.len(), 864863);
}

#[test]
fn loader_preserves_asset_order_and_catalog_facts() {
    let text = std::str::from_utf8(SCHOOLS_JSON).unwrap();
    let schools = parse_schools_json(text).expect("asset parses");
    assert_eq!(schools.len(), 2890);
    let first = &schools[0];
    assert_eq!(first.sort_key, "G");
    assert_eq!(first.name, "广东东软学院");
    assert_eq!(first.ty.as_deref(), Some("nuit"));
    assert_eq!(
        first.status, STATUS_SUPPORTED,
        "missing status keeps old assets compatible"
    );
    let mut types: Vec<&str> = schools.iter().filter_map(|s| s.ty.as_deref()).collect();
    types.sort_unstable();
    types.dedup();
    assert_eq!(types.len(), 116);
    let fetching: Vec<&str> = schools
        .iter()
        .filter(|s| s.enable_fetch)
        .map(|s| s.name.as_str())
        .collect();
    assert_eq!(
        fetching,
        vec![
            "广东东软学院",
            "安徽第二医学院",
            "昆明理工大学",
            "南开大学",
            "宁波城市职业技术学院"
        ]
    );
    let mut keys: Vec<String> = schools.iter().map(School::stable_key).collect();
    keys.sort();
    keys.dedup();
    assert_eq!(keys.len(), 2890, "stable keys are unique");
    // Order must be the file's array order, not a sorted view.
    let names: Vec<&str> = schools.iter().take(3).map(|s| s.name.as_str()).collect();
    assert_eq!(
        names,
        vec!["广东东软学院", "安徽第二医学院", "昆明理工大学"]
    );
}

#[test]
fn three_declared_schools_are_unverified_and_importable_through_their_protocols() {
    let text = std::str::from_utf8(SCHOOLS_JSON).unwrap();
    let schools = parse_schools_json(text).expect("asset parses");
    for (name, ty) in [
        ("重庆对外经贸学院", "ccibe"),
        ("中国人民警察大学", "cppu"),
        ("上海海关学院", "shcc"),
    ] {
        let entry = schools.iter().find(|s| s.name == name).expect(name);
        assert_eq!(entry.ty.as_deref(), Some(ty), "{name}");
        assert_eq!(entry.status, STATUS_UNVERIFIED, "{name}");
        assert!(entry.is_unverified(), "{name}");
        assert!(entry.can_import(), "{name}");
    }
}

#[test]
fn loader_skips_underscore_metadata_and_matches_org_json_accessors() {
    let text = r#"[
        {"_audit": "generated", "count": 1},
        {"sortKey":"A","name":"甲大学","url":"https://a.edu","type":"zf_new"},
        {"sortKey":"B","name":"乙大学","url":"","type":null,"status":"unverified","enableFetch":"true",
         "aliases":["b","乙"],"sortKeyFull":"yidaxue","catalogId":"moe:1"},
        {"sortKey":"C","name":"丙大学","status":"future_status","enableFetch":false}
    ]"#;
    let schools = parse_schools_json(text).expect("synthetic catalog parses");
    assert_eq!(schools.len(), 3, "metadata object skipped");
    let b = &schools[1];
    assert_eq!(b.status, STATUS_UNVERIFIED);
    assert!(
        b.enable_fetch,
        "org.json optBoolean accepts the string \"true\""
    );
    assert_eq!(b.aliases, vec!["b".to_string(), "乙".to_string()]);
    assert_eq!(b.stable_key(), "moe:1");
    assert_eq!(schools[2].status, STATUS_PENDING);
    assert_eq!(schools[2].status, normalize_status(Some("future_status")));
    assert_eq!(
        schools[0].status, STATUS_SUPPORTED,
        "missing status keeps old assets compatible"
    );
    assert_eq!(schools[0].ty.as_deref(), Some("zf_new"));
    assert!(schools[0].catalog_id.is_empty());
}

#[test]
fn loader_rejects_malformed_catalogs_instead_of_partial_results() {
    for text in [
        "[] trailing",
        "[{\"sortKey\":\"A\",\"name\":\"甲\"},",
        "[42]",
        "[{\"sortKey\":\"A\",\"name\":\"甲\",\"aliases\":\"not-an-array\",\"catalogId\":\"x\"}] trailing",
        "{\"sortKey\":\"A\"}",
        // 安卓 getString 对嵌套容器同样 toString 不抛, 只有非数组元素才
        // 走 getString 抛路径(本表 aliases 恒为数组, 容器元素安卓口径接受)。
    ] {
        assert!(parse_schools_json(text).is_none(), "{text}");
    }
    assert!(parse_schools_json("[]").unwrap().is_empty());
    // optJSONArray returns null for a non-array, which yields no aliases.
    let text = "[{\"sortKey\":\"A\",\"name\":\"甲\",\"aliases\":\"not-an-array\"}]";
    assert!(parse_schools_json(text).unwrap()[0].aliases.is_empty());
    // getString coerces numbers and booleans in org.json (JSON-java, the version
    // the JVM tests use), unlike a String-only serde extraction.
    let text = "[{\"sortKey\":\"A\",\"aliases\":[1,true]}]";
    assert_eq!(
        parse_schools_json(text).unwrap()[0].aliases,
        vec!["1", "true"]
    );
}

// ---- optstring-microfix 断言重写: 嵌套容器别名从整表拒收改为安卓 toString ----
// 原断言(JVM 测试面): aliases=[{}] 在 loader_rejects 表内断言 parse=None,
// 依据 JVM getString 对容器抛 JSONException; 新断言按安卓 API35 getString
// 对容器 toString 不抛(jsonarray_null_android_sdk35.txt object-elem 行),
// 对位 JwImportViewModel.kt:188 getString。null 元素行为锁见下方 android_ 测试。
#[test]
fn android_catalog_aliases_nested_container_coerces_to_json_text() {
    let text = "[{\"sortKey\":\"A\",\"name\":\"甲\",\"aliases\":[{}]}]";
    let schools = parse_schools_json(text).expect("容器别名安卓口径 toString 不废表");
    assert_eq!(vec!["{}".to_string()], schools[0].aliases);
}

#[test]
fn normalize_status_follows_the_lifecycle_vocabulary() {
    for raw in [None, Some(""), Some("supported")] {
        assert_eq!(normalize_status(raw), STATUS_SUPPORTED, "{raw:?}");
    }
    for known in [
        STATUS_GRAD_SUPPORTED,
        STATUS_GRAD_PENDING,
        STATUS_UNVERIFIED,
        STATUS_GRAD_UNVERIFIED,
        STATUS_LEGACY,
    ] {
        assert_eq!(normalize_status(Some(known)), known);
    }
    assert_eq!(normalize_status(Some("future_status")), STATUS_PENDING);
}

#[test]
fn registry_supports_only_resolvable_factory_keys() {
    assert_eq!(sleepy_jw::catalog::FACTORY_KEYS.len(), 182);
    assert!(supports(Some("zf_new")));
    assert!(supports(Some("ecupl_super")));
    assert!(supports(Some("jw_home")));
    assert!(!supports(Some("unknown_future_protocol")));
    assert!(!supports(None));
}

#[test]
fn sort_order_key_uses_first_letter_and_full_pinyin() {
    let s = School {
        sort_key: "G".into(),
        sort_key_full: "guangdong".into(),
        ..School::default()
    };
    assert_eq!(s.sort_order_key(), "G|guangdong");
    let lower = School {
        sort_key: "t".into(),
        ..s.clone()
    };
    assert_eq!(lower.sort_order_key(), "T|guangdong");
    let symbol = School {
        sort_key: "#".into(),
        ..s.clone()
    };
    assert_eq!(symbol.sort_order_key(), "★|guangdong");
    let missing_full = School {
        sort_key_full: "  ".into(),
        name: "通识".into(),
        ..symbol
    };
    assert_eq!(missing_full.sort_order_key(), "★|通识");
    let chinese = School {
        sort_key: "通".into(),
        ..s
    };
    assert_eq!(chinese.sort_order_key(), "通|guangdong");
}
// ---- optstring-microfix: catalog 安卓 API35 生产面 ----
// 安卓 getString(null) 返回 "null" 不抛(双 oracle
// /tmp/optstring_audit/jsonarray_null_android_sdk35.txt);
// 对位 JwImportViewModel.kt:188 aliases getString / :190-200 optString。

#[test]
fn android_catalog_aliases_null_element_becomes_literal_null_alias() {
    let text = "[{\"sortKey\":\"A\",\"name\":\"甲\",\"aliases\":[null]}]";
    let schools = parse_schools_json(text).expect("null 别名安卓口径不废表");
    assert_eq!(vec!["null".to_string()], schools[0].aliases);
}

#[test]
fn android_catalog_null_string_fields_become_literal_null_text() {
    let text = "[{\"sortKey\":\"A\",\"name\":\"甲\",\"url\":null}]";
    let schools = parse_schools_json(text).expect("url=null 不废表");
    assert_eq!(
        "null", schools[0].url,
        "optString 对显式 null 返回 \"null\""
    );
}
