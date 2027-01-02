//! sg_asset vendor 资源编译期内嵌(总台账 jw-sg-asset-wire 批次一)。
//!
//! 桌面没有 Android `context.assets` 等价物: `assets/third_party/shiguang/`
//! 下 284 个拾光适配脚本 + `manifest.json` 原样随二进制携带, 不在运行时
//! 下载、不改动该目录任何文件内容。产出单文件
//! `$OUT_DIR/shiguang_assets.rs`(`"third_party/shiguang/<相对路径>"` →
//! `include_str!` 内容的静态数组), 由
//! `parsers/sg_bridge/embedded_assets.rs` 的 `include!` 消费。
//! 非 UTF-8 文件(当前目录下没有)跳过, 不让编译因个别资源失败。

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

fn main() {
    let manifest_dir = env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR is set by cargo");
    let asset_root = PathBuf::from(&manifest_dir).join("assets/third_party/shiguang");
    let out_dir = env::var("OUT_DIR").expect("OUT_DIR is set by cargo");
    let out_path = PathBuf::from(out_dir).join("shiguang_assets.rs");

    let mut entries = Vec::new();
    collect_files(&asset_root, &asset_root, &mut entries);
    entries.sort();

    let mut body = String::from("pub static SHIGUANG_ASSETS: &[(&str, &str)] = &[\n");
    for (rel, abs) in &entries {
        body.push_str(&format!(
            "    (\"third_party/shiguang/{rel}\", include_str!({abs:?})),\n"
        ));
    }
    body.push_str("];\n");
    fs::write(&out_path, body).expect("write generated shiguang asset table");

    println!("cargo:rerun-if-changed={}", asset_root.display());
}

fn collect_files(root: &Path, dir: &Path, out: &mut Vec<(String, String)>) {
    let Ok(read) = fs::read_dir(dir) else {
        return;
    };
    for entry in read.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_files(root, &path, out);
            continue;
        }
        if fs::read_to_string(&path).is_err() {
            continue;
        }
        let rel = path
            .strip_prefix(root)
            .expect("walked path is under root")
            .to_string_lossy()
            .replace('\\', "/");
        out.push((rel, path.to_string_lossy().into_owned()));
    }
}
