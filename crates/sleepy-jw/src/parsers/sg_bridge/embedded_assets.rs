//! sg_asset vendor 资源的编译期内嵌读取面(总台账 jw-sg-asset-wire 批次一)。
//!
//! 安卓 `context.assets.open(path)` 的桌面对位: 没有 Android assets 目录,
//! `build.rs` 在编译期把 `assets/third_party/shiguang/` 下全部文件内嵌进
//! 二进制(见 crate 根 `build.rs` 文档), 本文件只做"路径 → 内嵌内容"的
//! 查表, 不碰 manifest 解析(见 `super::parse_manifest`/`super::manifest`)。

include!(concat!(env!("OUT_DIR"), "/shiguang_assets.rs"));

/// `SchoolEntry.js_asset_path`/`MANIFEST_ASSET` 用的相对路径(如
/// `"third_party/shiguang/manifest.json"`)→ 内嵌文本; 未命中回 `None`
/// (对位安卓 `runCatching { assets.open(path) }` 的失败面)。
pub fn read_embedded_asset(path: &str) -> Option<&'static str> {
    SHIGUANG_ASSETS
        .iter()
        .find(|(p, _)| *p == path)
        .map(|(_, content)| *content)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_asset_is_embedded() {
        assert!(read_embedded_asset("third_party/shiguang/manifest.json").is_some());
    }

    #[test]
    fn unknown_path_is_none() {
        assert!(read_embedded_asset("third_party/shiguang/does-not-exist.js").is_none());
    }

    #[test]
    fn a_known_vendor_script_is_embedded() {
        // CTGU(三峡大学)单候选条目, host_wiring 集成测试复用同一所学校。
        let text = read_embedded_asset("third_party/shiguang/js/CTGU/ctgu.js")
            .expect("ctgu.js ships in assets/third_party/shiguang/js/CTGU/");
        assert!(!text.is_empty());
    }
}
