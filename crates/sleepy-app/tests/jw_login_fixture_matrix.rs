//! host-followup 义务 2: JwProtocolFixtureMatrixTest.kt (基线 b356e2349) 2 例
//! 逐字对位 — detection-pages 21 个 *.expected.json 的 _fingerprint 驱动遍历。
//!
//! 例 1: expectedProtocol 非空的 fixture (unknown 记 null) 必须与
//! detectProtocolFromHtml 一致, 断言计数下限 10 (基线 assertTrue asserted >= 10)。
//! 例 2: expectedProtocol 非空且 expectedConfidence >= 60 的 fixture, htmlMarkers
//! 至少一个与 detectProtocolHitFeatures 命中特征双向子串匹配 (小写化后
//! marker in hit 或 hit in marker, 与基线 any{} 同语义)。
//! 夹具与 expected.json 只读; 无 _fingerprint 的文件 continue, 与基线一致。

use std::path::{Path, PathBuf};

use sleepy_app::jw_login::protocol_detect::{
    detect_protocol_from_html, detect_protocol_hit_features,
};

fn detection_pages() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/android/jw_fixtures/detection-pages")
}

fn read_json(path: &Path) -> serde_json::Value {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn expected_files_sorted() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = std::fs::read_dir(detection_pages())
        .expect("detection-pages 目录")
        .map(|entry| entry.expect("dir entry").path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .map(|n| n.ends_with(".expected.json"))
                .unwrap_or(false)
        })
        .collect();
    out.sort();
    out
}

fn html_of(expected_file: &Path) -> String {
    let name = expected_file.file_name().unwrap().to_string_lossy();
    let html_name = name.strip_suffix(".expected.json").unwrap().to_string() + ".html";
    let path = expected_file.with_file_name(html_name);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

// 基线: 所有 expected_json 的 expectedProtocol 与 detectProtocolFromHtml 一致。
#[test]
fn android_fixture_matrix_expected_protocol_matches_detect_from_html() {
    let files = expected_files_sorted();
    assert_eq!(21, files.len(), "expected.json 21 个");
    let mut asserted = 0usize;
    for ef in &files {
        let expected = read_json(ef);
        let Some(fp) = expected.get("_fingerprint").and_then(|v| v.as_object()) else {
            continue;
        };
        let raw = fp
            .get("expectedProtocol")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        if raw.trim().is_empty() {
            continue;
        }
        let html = html_of(ef);
        let actual = detect_protocol_from_html(&html);
        let expected_value = if raw == "unknown" {
            None
        } else {
            Some(raw.to_string())
        };
        assert_eq!(
            expected_value,
            actual,
            "[{}] expectedProtocol={raw}",
            ef.file_name().unwrap().to_string_lossy()
        );
        asserted += 1;
    }
    // 必须至少断言 10 个 (基线注释: 9 正样本 + CAS unknown; 缺一 = expected.json 被删)。
    assert!(asserted >= 10, "expected fixture count too low: {asserted}");
}

// 基线: expected_json 的 htmlMarkers 每个都被 detectProtocolHitFeatures 命中。
#[test]
fn android_fixture_matrix_html_markers_hit_features() {
    for ef in expected_files_sorted() {
        let expected = read_json(&ef);
        let Some(fp) = expected.get("_fingerprint").and_then(|v| v.as_object()) else {
            continue;
        };
        let Some(markers) = fp.get("htmlMarkers").and_then(|v| v.as_array()) else {
            continue;
        };
        let html = html_of(&ef);
        let hits = detect_protocol_hit_features(&html);
        // 只对 expectedProtocol 非空 + confidence>=60 的 fixture 严格断言;
        // 弱锚点 fixture 允许命中不全 (基线注释逐字)。
        let raw_protocol = fp
            .get("expectedProtocol")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let confidence = fp
            .get("expectedConfidence")
            .and_then(|v| v.as_i64())
            .unwrap_or(0);
        if !raw_protocol.trim().is_empty() && confidence >= 60 {
            let marker_strs: Vec<String> = markers
                .iter()
                .filter_map(|m| m.as_str().map(str::to_string))
                .collect();
            let hit_count = marker_strs
                .iter()
                .filter(|marker| {
                    let marker = marker.to_lowercase();
                    hits.iter().any(|h| {
                        let h = h.to_lowercase();
                        h.contains(&marker) || marker.contains(&h)
                    })
                })
                .count();
            assert!(
                hit_count >= 1,
                "[{}] htmlMarker mismatch: hits={hits:?} markers={}",
                ef.file_name().unwrap().to_string_lossy(),
                marker_strs.join(",")
            );
        }
    }
}
