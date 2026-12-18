//! Android 字符串键覆盖契约: 桌面已移植界面用到的基线资源键必须在桌面表里有条目,
//! 否则 resolve_string 的兜底分支会把键名原样画到界面上。

use sleepy_app::render::strings::{resolve_string, resolve_string_locale};
use std::path::{Path, PathBuf};

/// (键, 基线 values-zh-rCN/默认 values 中文, 基线 values-en 英文)。
/// 占位符与 `%%` 保持基线原样, 与表里既有 `jw_diag_progress_percent` 同口径。
const REQUIRED: &[(&str, &str, &str)] = &[
    ("loading", "加载中…", "Loading…"),
    ("no_course", "无课", "Free"),
    ("today_no_course", "今日无课程", "No classes today"),
    ("update_downloading", "下载中 %1$d%%", "Downloading %1$d%%"),
    (
        "update_found_title",
        "发现新版本 v%1$s",
        "New version v%1$s available",
    ),
    (
        "update_installing",
        "下载完成，正在打开安装器",
        "Download complete, opening installer",
    ),
];

/// 源码里恰好与基线键同名、但并非资源键的字面量(白名单, 必须写明原因)。
const NOT_RESOURCE_KEYS: &[(&str, &str)] =
    &[("selected", "diag_dump.rs 里的帧文件名兜底, 不是界面文案")];

#[test]
fn required_android_keys_resolve_in_zh_and_en() {
    for (key, zh, en) in REQUIRED {
        assert_eq!(resolve_string(key), *zh, "zh {key}");
        assert_eq!(resolve_string_locale(key, "en"), *en, "en {key}");
    }
}

fn android_res_dir() -> Option<PathBuf> {
    let dir = std::env::var_os("SLEEPY_ANDROID_RES")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/Users/lingion_k/sleepy/app/src/main/res"));
    dir.join("values/strings.xml").exists().then_some(dir)
}

fn string_names(xml: &str) -> Vec<String> {
    xml.split("<string name=\"")
        .skip(1)
        .filter_map(|rest| rest.split('"').next())
        .map(str::to_string)
        .collect()
}

fn rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            rs_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

/// 源码字面量若与基线键同名, 就必须解析成中文而非键名本身。
/// 基线资源目录不存在(例如 CI)时跳过, 键清单由上面的 REQUIRED 兜底。
#[test]
fn every_android_key_literal_in_ported_code_resolves() {
    let Some(res) = android_res_dir() else {
        eprintln!("skip: Android res dir not found (set SLEEPY_ANDROID_RES)");
        return;
    };
    let xml = std::fs::read_to_string(res.join("values/strings.xml")).unwrap();
    let names: std::collections::HashSet<String> = string_names(&xml).into_iter().collect();

    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    rs_files(&src, &mut files);

    let mut unresolved = std::collections::BTreeSet::new();
    for f in files {
        if f.ends_with("render/strings.rs") {
            continue;
        }
        let text = std::fs::read_to_string(&f).unwrap();
        for lit in text.split('"').skip(1).step_by(2) {
            let is_key = !lit.is_empty()
                && lit.starts_with(|c: char| c.is_ascii_lowercase())
                && lit
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
            if is_key
                && names.contains(lit)
                && resolve_string(lit) == lit
                && !NOT_RESOURCE_KEYS.iter().any(|(k, _)| *k == lit)
            {
                unresolved.insert(lit.to_string());
            }
        }
    }
    assert!(
        unresolved.is_empty(),
        "Android 键在桌面表缺席, 界面会显示键名: {unresolved:?}"
    );
}
