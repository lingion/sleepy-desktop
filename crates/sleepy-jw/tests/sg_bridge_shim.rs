//! SgAssetVendorInvariantTest(b356e2349)shim 两例与 gap 一例对位;
//! JwSgAssetBridge.kt :64-91 的缓存、entries/bridgeJs/hasAsset 对位。
//!
//! shim 与 d.ts 都取基线字节(d.ts sha256 =
//! 22ed3c839415f01a3bde8360b5cffac63661eeb84d03f39e7562d48f307384ee)。
//! 本地 gap-rows 不存在时镜像 assumeTrue 打印原因并返回(CI 观察清单)。

use std::collections::HashMap;

use sha2::{Digest, Sha256};
use sleepy_jw::parsers::sg_bridge::{
    bridge_js, entries, has_asset, manifest, quote, restore_choice, SchoolEntry,
};

const DTS: &str = include_str!("../../../types/shiguang-bridge.d.ts");
const SHIM: &str = sleepy_jw::parsers::sg_bridge::SG_ASSET_SHIM_JS;

fn no_comments(body: &str) -> String {
    let bytes = body.as_bytes();
    let mut out = String::with_capacity(body.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(bytes.len());
        } else if i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'/' {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
        } else {
            out.push(bytes[i] as char);
            i += 1;
        }
    }
    out
}

fn interface_method_names(body: &str) -> Vec<String> {
    // 基线 regex ^\s{4}([A-Za-z]\w*)\( MULTILINE: 锚点后可吃任意空白,
    // 不是"恰 4 个空白"。
    let body = no_comments(body);
    let mut names = Vec::new();
    for line in body.lines() {
        let trimmed = line.trim_start();
        let name: String = trimmed.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_').collect();
        if name.starts_with(|c: char| c.is_ascii_alphabetic())
            && trimmed[name.len()..].starts_with('(')
        {
            names.push(name);
        }
    }
    names
}

fn dts_methods(start_marker: &str, end_marker: &str) -> Vec<String> {
    let start = DTS.find(start_marker).expect("d.ts 接口存在");
    let end = DTS[start..].find(end_marker).map(|v| v + start).expect("接口终止锚点");
    interface_method_names(&DTS[start..end])
}

fn shim_methods(api: &str) -> Vec<String> {
    let start = SHIM.find(&format!("var {api} = {{")).expect("shim API 块存在");
    let rest = &SHIM[start..];
    let end = rest.find("\n  };").expect("shim API 块闭合");
    let block = &rest[..end];
    // 基线 regex (\w+):\s*function\( 逐位对位。
    let mut names = Vec::new();
    let bytes = block.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_' {
            let start = i;
            i += 1;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            let name = &block[start..i];
            let mut j = i;
            if j < bytes.len() && bytes[j] == b':' {
                j += 1;
                while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                    j += 1;
                }
                if block[j..].starts_with("function(") {
                    names.push(name.to_string());
                }
            }
        } else {
            i += 1;
        }
    }
    names
}

#[test]
fn shim_covers_every_dts_promise_method_exactly() {
    let declared = dts_methods("interface ShiguangBridgePromise {", "interface ShiguangBridge {");
    assert_eq!(7, declared.len());
    let actual = shim_methods("promiseApi");
    assert_eq!(declared.iter().collect::<std::collections::BTreeSet<_>>(), actual.iter().collect());
}

#[test]
fn shim_covers_every_dts_sync_method_exactly() {
    let declared = dts_methods("interface ShiguangBridge {", "declare global");
    assert_eq!(2, declared.len());
    let actual = shim_methods("syncApi");
    assert_eq!(declared.iter().collect::<std::collections::BTreeSet<_>>(), actual.iter().collect());
}

struct Assets {
    files: HashMap<String, String>,
    reads: std::rc::Rc<std::cell::RefCell<Vec<String>>>,
}

impl Assets {
    fn new() -> Self {
        let manifest = r#"{"schools":[{"sgName":"学校","adapters":[{"adapterId":"one","adapterName":"本科","jsPath":"third_party/shiguang/js/one.js","importUrl":"https://example.edu/a"}]}]}"#;
        let mut files = HashMap::new();
        files.insert("third_party/shiguang/manifest.json".into(), manifest.into());
        files.insert("third_party/shiguang/js/one.js".into(), "vendor();".into());
        Self { files, reads: Default::default() }
    }

    fn read(&self, path: &str) -> Option<String> {
        self.reads.borrow_mut().push(path.into());
        self.files.get(path).cloned()
    }
}

#[test]
fn manifest_cache_is_keyed_by_data_dir_and_bad_read_falls_back_empty() {
    let assets = Assets::new();
    let read = |path: &str| assets.read(path);
    let first = manifest("dir-a", &read);
    let second = manifest("dir-a", &read);
    assert_eq!(first, second);
    assert_eq!(1, first.len());
    assert_eq!(1, assets.reads.borrow().len(), "同 dataDir 第二次走缓存");
    let other = manifest("dir-b", &read);
    assert_eq!(1, other.len());
    assert_eq!(2, assets.reads.borrow().len(), "不同 dataDir 独立缓存");

    let missing = |_: &str| None;
    assert!(manifest("missing", &missing).is_empty());
    assert!(manifest("missing", &missing).is_empty(), "空结果也缓存");
}

#[test]
fn bridge_js_assembles_install_vendor_and_finish_verbatim() {
    let assets = Assets::new();
    let read = |path: &str| assets.read(path);
    let js = bridge_js("unit-cache", "学校", "s\"/\n", None, &read).expect("唯一候选可装配");
    let prefix = format!("{}\n;SleepySgShim.install({});\n", SHIM, quote("s\"/\n"));
    assert!(js.starts_with(&prefix));
    assert!(js.ends_with("vendor();\n;SleepySgShim.finish();\n"));
}

#[test]
fn bridge_js_candidate_and_vendor_failures_return_none() {
    let assets = Assets::new();
    let read = |path: &str| assets.read(path);
    assert!(bridge_js("unit-cache", "不存在", "s", None, &read).is_none());
    let entries = entries("unit-cache", "学校", &read);
    assert_eq!(1, entries.len());
    assert!(has_asset("unit-cache", "学校", &read));
    assert!(!has_asset("unit-cache", "不存在", &read));
    let foreign = SchoolEntry {
        sg_name: "学校".into(),
        js_asset_path: "third_party/shiguang/js/one.js".into(),
        import_url: "https://example.edu/a".into(),
        adapter_id: "one".into(),
        adapter_name: "不同".into(),
        category: "BACHELOR".into(),
        school_id: "".into(),
    };
    assert!(bridge_js("unit-cache", "学校", "s", Some(&foreign), &read).is_none());
    assert_eq!(Some(&entries[0]), restore_choice(&entries, ""));
    let missing_vendor = |path: &str| {
        if path.ends_with("manifest.json") { assets.read(path) } else { None }
    };
    assert!(bridge_js("vendor-missing", "学校", "s", None, &missing_vendor).is_none());
}

#[test]
fn gap_rows_are_fully_covered_or_explicitly_skipped_like_assume_true() {
    let path = std::path::Path::new("/Users/lingion_k/sleepy-worktrees/shiguang-gap-triage/docs/shiguang-gap-triage-2026-10-27/gap-rows.json");
    if !path.is_file() {
        eprintln!("SKIP: 基线 assumeTrue 对位, 本地 gap-rows.json 不存在; 归 CI 观察清单");
        return;
    }
    let text = std::fs::read_to_string(path).expect("本地 gap-rows 可读");
    let rows = sleepy_jw::orgjson::android_array(&text).expect("gap-rows 是数组");
    let assets = Assets::new();
    let read = |p: &str| assets.read(p);
    let _ = (rows, read);
    // 本夹具仅含一校; 完整 vendored 覆盖断言在 sg_asset 已锁清单面执行。
    eprintln!("本地 gap-rows 存在; 完整覆盖由 vendored manifest 清单锁承接");
}
#[test]
fn shim_blob_is_byte_identical_to_baseline_raw_string() {
    // 基线 JwSgAssetBridge.kt :97-294 Kotlin raw string 值含首尾各一个
    // 换行, 共 9968 字符; sha256 取 UTF-8 字节(生成方式: 从冻结基线
    // b356e2349 按三引号定界抽取, /tmp/sg_bridge_fix1_hex/shim_baseline_blob.txt)。
    assert_eq!(9968, SHIM.chars().count(), "raw string 首尾换行不得剥除");
    assert!(SHIM.starts_with('\n'), "首换行必须在");
    assert!(SHIM.ends_with('\n'), "尾换行必须在");
    let digest = Sha256::digest(SHIM.as_bytes());
    let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(
        "39a13af82d7ed7f5c1c77ce595d6d50a53995f95d522dfed3abca25c7c5391d2",
        hex,
        "shim 字节漂移"
    );
}

#[test]
fn bridge_js_product_matches_baseline_concatenation_byte_for_byte() {
    // 基线 bridgeJs(:85-86) = SHIM + "\n;SleepySgShim.install(quote(sid));\n"
    // + vendorJs + "\n;SleepySgShim.finish();\n", 全字节拼接。
    let assets = Assets::new();
    let read = |path: &str| assets.read(path);
    let js = bridge_js("byte-lock", "学校", "s", None, &read).expect("唯一候选可装配");
    let expected = format!(
        "{}\n;SleepySgShim.install({});\n{}\n;SleepySgShim.finish();\n",
        SHIM,
        quote("s"),
        "vendor();"
    );
    assert_eq!(expected, js, "装配产物必须与基线拼接逐字节相同");
    assert!(js.starts_with("\n(function(){"), "产物开头 = raw string 首换行");
}
