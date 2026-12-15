//! SgAssetVendorInvariantTest(manifest 自洽半) + JwSgAssetManifestTest 的
//! vendored 目录合同对位。基线 b356e2349; shim 方法名/restoreChoice 属 JS 桥
//! 执行批(NEEDS_CONTEXT), 本文件只锁落盘资产事实:
//! schema/来源钉死、落盘 .js 数 = manifest scripts 数、每条 jsPath 在清单且
//! LF 统一换行 sha256 相符、每校适配器 importUrl 非空、目录 sg_asset 校全被
//! manifest 覆盖(基线 NFKC 口径在真实目录上等价精确匹配, python 双侧核过零分歧;
//! unicode-normalization 未入 workspace 依赖, 记档)。

use sha2::{Digest, Sha256};
use sleepy_jw::catalog::{parse_schools_json, STATUS_SUPPORTED};

fn asset_root() -> String {
    format!("{}/assets/third_party", env!("CARGO_MANIFEST_DIR"))
}

fn manifest() -> serde_json::Value {
    let text = std::fs::read_to_string(format!("{}/shiguang/manifest.json", asset_root())).unwrap();
    serde_json::from_str(&text).unwrap()
}

fn lf_sha256(text: &str) -> String {
    let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
    let digest = Sha256::digest(normalized.as_bytes());
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

#[test]
fn manifest_is_internally_consistent_with_vendored_files() {
    let root = manifest();
    assert_eq!(
        "sleepy-sg-asset-manifest-v1",
        root["schema"].as_str().unwrap()
    );
    let source = &root["source"];
    assert_eq!(
        "shiguang_warehouse",
        source["repo"].as_str().unwrap().rsplit('/').next().unwrap()
    );
    assert_eq!("MIT", source["license"].as_str().unwrap());
    let scripts = root["scripts"].as_array().unwrap();
    let js_dir = format!("{}/shiguang/js", asset_root());
    let mut disk = 0usize;
    fn count_js(dir: &std::path::Path, n: &mut usize) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                count_js(&path, n);
            } else if path.extension().map(|e| e == "js").unwrap_or(false) {
                *n += 1;
            }
        }
    }
    count_js(std::path::Path::new(&js_dir), &mut disk);
    assert_eq!(
        scripts.len(),
        disk,
        "落盘 .js 文件数必须等于 manifest scripts 数"
    );

    let by_path: std::collections::HashMap<&str, &serde_json::Value> = scripts
        .iter()
        .map(|s| (s["path"].as_str().unwrap(), s))
        .collect();
    for school in root["schools"].as_array().unwrap() {
        let adapters = school["adapters"].as_array().unwrap();
        assert!(!adapters.is_empty(), "每校至少一个适配器");
        for adapter in adapters {
            let js_path = adapter["jsPath"].as_str().unwrap();
            let rel = js_path.strip_prefix("third_party/shiguang/").unwrap();
            assert!(
                by_path.contains_key(rel),
                "jsPath 必须在 scripts 清单: {js_path}"
            );
            let text = std::fs::read_to_string(format!("{}/shiguang/{rel}", asset_root())).unwrap();
            assert_eq!(
                by_path[rel]["sha256"].as_str().unwrap(),
                lf_sha256(&text),
                "asset 内容漂移 (按 LF 校验): {rel}"
            );
            assert!(
                !adapter["importUrl"].as_str().unwrap().trim().is_empty(),
                "适配器必须声明 importUrl"
            );
        }
    }
}

#[test]
fn every_catalog_sg_asset_entry_has_a_manifest_adapter() {
    let text = std::fs::read_to_string(format!(
        "{}/schools.json",
        format!("{}/assets", env!("CARGO_MANIFEST_DIR"))
    ))
    .unwrap();
    let schools = parse_schools_json(&text).unwrap();
    let root = manifest();
    let keys: Vec<&str> = root["schools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["matchKey"].as_str().unwrap())
        .collect();
    let orphans: Vec<&str> = schools
        .iter()
        .filter(|s| s.ty.as_deref() == Some("sg_asset"))
        .map(|s| s.name.trim())
        .filter(|name| !keys.contains(name))
        .collect();
    assert!(
        orphans.is_empty(),
        "目录 sg_asset 条目缺 manifest 适配器: {orphans:?}"
    );
}

#[test]
fn qingdao_university_uses_its_vendored_adapter_and_https_entry() {
    let text = std::fs::read_to_string(format!(
        "{}/assets/schools.json",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap();
    let schools = parse_schools_json(&text).unwrap();
    let qdu = schools
        .iter()
        .filter(|s| s.name == "青岛大学")
        .collect::<Vec<_>>();
    assert_eq!(1, qdu.len());
    assert_eq!(Some("sg_asset"), qdu[0].ty.as_deref());
    assert_eq!(STATUS_SUPPORTED, qdu[0].status);
    assert!(qdu[0].url.starts_with("https://xjw.qdu.edu.cn/"));
    let root = manifest();
    let matches: Vec<&serde_json::Value> = root["schools"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|s| s["sgName"].as_str() == Some("青岛大学"))
        .collect();
    assert_eq!(1, matches.len());
    let adapter = &matches[0]["adapters"].as_array().unwrap()[0];
    assert!(adapter["jsPath"]
        .as_str()
        .unwrap()
        .ends_with("/QDU/qdu_01.js"));
}

#[test]
fn vendored_file_count_and_top_level_licenses_match_baseline_inventory() {
    let root = asset_root();
    let mut files = 0usize;
    fn walk(dir: &std::path::Path, n: &mut usize) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(&path, n);
            } else {
                *n += 1;
            }
        }
    }
    walk(std::path::Path::new(&root), &mut files);
    assert_eq!(
        292, files,
        "vendored 目录 292 文件(282 js + LICENSE-MIT + manifest + notices 6 + 地理/测绘声明 2)"
    );
    for required in [
        "ChinaGeoJson-LICENSE.txt",
        "NLSC-NOTICE.txt",
        "shiguang/LICENSE-MIT.txt",
        "shiguang/manifest.json",
        "notices/Flutter-BSD-3-Clause.txt",
        "notices/SleepDown-LICENSE.md",
        "notices/FLClash-GPL-3.0.txt",
        "notices/NexioSchedule-AGPL-3.0.txt",
        "notices/SleepDown-THIRD_PARTY_NOTICES.md",
        "notices/Kyant-Backdrop-Apache-2.0.txt",
    ] {
        assert!(
            std::path::Path::new(&format!("{root}/{required}")).is_file(),
            "{required}"
        );
    }
}
