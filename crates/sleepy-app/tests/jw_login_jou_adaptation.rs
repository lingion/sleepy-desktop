//! host-runtime 义务 6b: JOU frame/diag 4 例 + schools 1 例宿主落位。
//! 基线 JwJouAdaptationTest.kt (b356e2349):
//! 1. expired capture with Table1 skeleton is SESSION_EXPIRED (:71-85)
//! 2. expiry hard fingerprint outranks parseable inner Table1 frame (:88-98)
//! 3. logout redirect script is a hard login fingerprint (:103-114)
//! 4. classify marks jou expiry SESSION_EXPIRED with logout-redirect (:119-132)
//! 5. schools json JOU entry sorted between jiangsugongcheng and jiangxi (:190-204)
//!    课表形态第 6 例已由 jw-4 parsers_secondary_zf_old 落位, 此处只锁宿主 4+1。

use sleepy_app::jw_login::detect::looks_like_login_page;
use sleepy_app::jw_login::diagnostics::{classify, DiagCategory};
use sleepy_app::jw_login::frames::{
    find_anchors, select_best_frame, FrameCaptureStatus, FrameSnapshotList,
};
use sleepy_app::jw_login::parsers_wiring::RegistryFrameParsers;
use sleepy_jw::catalog::{parse_schools_json, School};

fn res(name: &str) -> String {
    let full = format!(
        "{}/../../tests/fixtures/android/jw/fixtures/jou/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&full).unwrap_or_else(|e| panic!("fixture {full}: {e}"))
}

fn jou() -> School {
    School::new(
        "J",
        "江苏海洋大学",
        "https://zf.jou.edu.cn/login_cas.aspx",
        Some("zf"),
    )
}

/// frame JSON helpers — 基线 snapsJson 六元组构造逐字。
fn snaps_json(frames: &[serde_json::Value]) -> String {
    serde_json::json!({
        "ok": true,
        "url": "https://zf.jou.edu.cn/xskbcx.aspx",
        "depth": 8,
        "frames": frames,
    })
    .to_string()
}

fn frame(name: &str, src: &str, depth: u32, path: &[&str], html: &str) -> serde_json::Value {
    serde_json::json!({
        "name": name, "src": src, "depth": depth, "path": path, "html": html, "blocked": ""
    })
}

// ---- 1. 真机抓包: 过期页(含 Table1 骨架)必须 SESSION_EXPIRED ----

#[test]
fn expired_capture_with_table1_skeleton_is_session_expired() {
    let html = res("jou_zf_expired_top.html");
    assert!(
        html.to_lowercase()
            .contains("parent.location.href='logout.aspx'"),
        "抓包页首行即 logout 跳转脚本"
    );
    let parsers = RegistryFrameParsers::new();
    assert!(
        find_anchors(&html, &parsers).contains(&"Table1".to_string()),
        "抓包页携带真实 Table1 骨架"
    );
    let snaps = FrameSnapshotList::from_json(&snaps_json(&[frame(
        "(top)",
        "https://zf.jou.edu.cn/xskbcx.aspx",
        0,
        &[],
        &html,
    )]));
    let r = select_best_frame(&snaps, 8, Some("zf"), &parsers);
    assert_eq!(r.status, FrameCaptureStatus::SessionExpired);
    assert!(r.diagnostic_hint.contains("重新登录"));
    assert!(!r.diagnostic_hint.contains("__VIEWSTATE"));
}

// ---- 2. 硬指纹先于可解析内层 Table1 帧 ----

#[test]
fn expiry_hard_fingerprint_outranks_parseable_inner_table1_frame() {
    let expired = res("jou_zf_expired_top.html");
    let real = res("jou_zf_kbcx_table.html");
    let snaps = FrameSnapshotList::from_json(&snaps_json(&[
        frame(
            "(top)",
            "https://zf.jou.edu.cn/login_cas.aspx",
            0,
            &[],
            &expired,
        ),
        frame(
            "content",
            "https://zf.jou.edu.cn/xskbcx.aspx",
            1,
            &["(top)"],
            &real,
        ),
    ]));
    let r = select_best_frame(&snaps, 8, Some("zf"), &RegistryFrameParsers::new());
    assert_eq!(r.status, FrameCaptureStatus::SessionExpired);
    assert!(
        r.diagnostic_hint.contains("重新登录"),
        "hint 应提示重新登录"
    );
}

// ---- 3. 硬指纹语义: 单条即判 + 菜单退出按钮不误伤 ----

#[test]
fn logout_redirect_script_is_a_hard_login_fingerprint() {
    let html = res("jou_zf_expired_top.html");
    assert!(looks_like_login_page(&html));
    assert!(
        !looks_like_login_page("<a onclick=\"parent.location.href='logout.aspx'\">退出</a>"),
        "正文/按钮里的 parent.location 不得误伤"
    );
    assert!(
        !looks_like_login_page("<script>var a=1;parent.location.href='logout.aspx'</script>"),
        "script 体含其他语句时不得误伤"
    );
}

// ---- 4. 诊断分类: logout-redirect 特征显式可读 ----

#[test]
fn classify_marks_jou_expiry_session_expired_with_logout_redirect_feature() {
    let html = res("jou_zf_expired_top.html");
    let diag = classify(
        &html,
        "https://zf.jou.edu.cn/xskbcx.aspx",
        Some(&jou()),
        &[],
    );
    assert_eq!(diag.category, DiagCategory::SessionExpired);
    assert!(
        diag.matched_features
            .contains(&"logout-redirect".to_string()),
        "matchedFeatures 应显式含 logout-redirect"
    );
}

// ---- 5. schools.json 条目和排序 ----

#[test]
fn schools_json_jou_entry_sorted_between_jiangsugongcheng_and_jiangxi() {
    let text = include_str!("../../sleepy-jw/assets/schools.json");
    let schools = parse_schools_json(text).expect("asset parses");
    let jou_entries: Vec<&School> = schools
        .iter()
        .filter(|s| s.name == "江苏海洋大学")
        .collect();
    assert_eq!(jou_entries.len(), 1);
    let entry = jou_entries[0];
    assert_eq!(entry.ty.as_deref(), Some("zf"));
    assert_eq!(entry.url, "https://zf.jou.edu.cn/login_cas.aspx");
    assert_eq!(entry.sort_key, "J");
    assert_eq!(entry.sort_key_full, "jiangsuhaiyangdaxue");
    assert!(entry.is_supported());
    let i = schools
        .iter()
        .position(|s| s.name == "江苏工程职业技术学院")
        .unwrap();
    let j = schools
        .iter()
        .position(|s| s.name == "江苏海洋大学")
        .unwrap();
    let k = schools
        .iter()
        .position(|s| s.name == "江西农业大学南昌商学院")
        .unwrap();
    assert!(i < j && j < k, "J 组内排序: {i} < {j} < {k}");
}
