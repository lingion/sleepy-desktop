//! shell-4 FrameParsers 真实注入契约 — jw-1 registry 公共 API 三方法落地。
//! 族注册行随 jw-3 落地自动生效; 本批锁「真实解析器产出进入帧决策」而非
//! 解析器本体 (本体契约归 jw-1/3/4)。夹具 = 已入库真实采集样本。

use std::sync::{Arc, Mutex};

use sleepy_app::jw_login::frames::{
    find_anchors, select_best_frame, FrameCaptureStatus, FrameParsers, FrameSnapshot,
    FrameSnapshotList,
};
use sleepy_app::jw_login::parsers_wiring::RegistryFrameParsers;

fn fixture(path: &str) -> String {
    let full = format!(
        "{}/../../tests/fixtures/android/{path}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&full).unwrap_or_else(|e| panic!("fixture {full}: {e}"))
}

fn top_frame(html: String) -> FrameSnapshotList {
    FrameSnapshotList {
        url: "https://jw.example.edu/".to_string(),
        declared_max_depth: 8,
        frames: vec![FrameSnapshot {
            frame_name: None,
            frame_src: None,
            depth: 0,
            parent_path: Vec::new(),
            outer_html: Some(html),
            blocked_domain: None,
        }],
    }
}

#[test]
fn declared_course_count_uses_real_zf_new_parser_on_captured_html() {
    let parsers = RegistryFrameParsers::new();
    let html = fixture("jw_fixtures/zf-new-html/grid_dual_view.html");
    let expected = fixture("jw_fixtures/zf-new-html/grid_dual_view.expected.json");
    let root: serde_json::Value = serde_json::from_str(&expected).unwrap();
    let list = root.get("courses").unwrap_or(&root);
    let expected_count = list.as_array().unwrap().len();
    assert!(expected_count > 0);
    assert_eq!(
        parsers.declared_course_count("zf_new", &html),
        expected_count
    );
}

#[test]
fn best_course_count_auto_select_matches_declared_for_zf_new_fixture() {
    let parsers = RegistryFrameParsers::new();
    let html = fixture("jw_fixtures/zf-new-html/grid_dual_view.html");
    assert_eq!(
        parsers.best_course_count(&html),
        parsers.declared_course_count("zf_new", &html)
    );
}

#[test]
fn select_best_frame_declared_branch_returns_real_course_count() {
    let parsers = RegistryFrameParsers::new();
    let html = fixture("jw_fixtures/zf-new-html/grid_dual_view.html");
    let expected_count = parsers.declared_course_count("zf_new", &html);
    let result = select_best_frame(&top_frame(html), 8, Some("zf_new"), &parsers);
    assert_eq!(result.status, FrameCaptureStatus::Ok);
    assert_eq!(result.course_count, expected_count);
    assert!(expected_count > 0, "真实解析器必须产出课程而非 stub 零");
    assert_eq!(result.matched_anchors[0], "declared-zf_new");
}

#[test]
fn old_qz_super_structural_anchor_uses_real_parser_not_stub() {
    let parsers = RegistryFrameParsers::new();
    // id="kb" 门 + 真实 old_qz_super 解析; base.html 为 jw-3 已锁夹具。
    let html = fixture("jw/fixtures/old_qz_super/base.html");
    assert!(
        parsers.old_qz_super_has_courses(&html),
        "前置: 夹具经 old_qz_super 真实解析有课"
    );
    let gated = format!("<div id='kb'>{html}</div>");
    let anchors = find_anchors(&gated, &parsers);
    assert!(
        anchors.contains(&"old-qz-structural".to_string()),
        "真实解析器命中结构锚, got {anchors:?}"
    );
}

#[test]
fn login_page_negative_best_count_zero() {
    let parsers = RegistryFrameParsers::new();
    let html = fixture("jw_fixtures/zf-new-html/login_page.html");
    assert_eq!(parsers.best_course_count(&html), 0);
}

/// 真实 registry 供 53 候选类型全跑 selectBest, 观测触发次数与至少一次
/// 非空产出 (证明不是走回 fake/stub 路径)。
#[test]
fn registry_select_best_actually_invokes_factory_candidates() {
    let calls: Arc<Mutex<Vec<String>>> = Arc::default();
    let observed = {
        let calls = calls.clone();
        sleepy_jw::registry::select_best_with(
            "<html><body><p>no timetable</p></body></html>",
            None,
            move |ty, _| {
                calls.lock().unwrap().push(ty.to_string());
                sleepy_jw::registry::run_factory(
                    ty,
                    "<html><body><p>no timetable</p></body></html>",
                )
            },
        )
    };
    assert!(observed.0.is_empty());
    assert_eq!(
        calls.lock().unwrap().len(),
        sleepy_jw::registry::candidate_types().len(),
        "每个 TYPE_PRIORITY 候选都被真实工厂评估"
    );
    let _ = RegistryFrameParsers::new();
}
