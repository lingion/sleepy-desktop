//! host-runtime 义务 11 (sg-bridge 宿主装配面之三): handleWiseduResult 信封装配。
//! 基线(b356e2349) JwWebViewLoginScreen.kt:285-410:
//! JSONObject 解析失败 → fetch_format_error; budget.complete(captureId) 不匹配
//! 即静默返回; 过门先 cancelSession + sgSessionId=null; ok → rawData 不透明,
//! sg_asset+sgConfig 才包 sleepySgAsset 信封(coursesJson/config/comboSchedule?/
//! adapter? 键序固定); 空白 data → no_response; periods 数组 node 默认 i+1;
//! CQU 空 periods → snackbar; YETHAN termLessonStr 逗号/横线拆槽 + startDate
//! 兜底 + 13 节标准作息兜底; chaoxing-share URL 改判型; sg adapter 改 url;
//! !ok → fetch_failed %1$s(err 空白回 page_not_loaded)。
//! JSONObject.quote/toString 安卓生产面消费 sleepy-jw orgjson 单点。

use std::cell::Cell;
use std::rc::Rc;

use sleepy_app::host::jw_fetch_runtime::JwFetchRuntime;
use sleepy_app::host::jw_wisedu::WiseduOutcome;
use sleepy_app::jw_login::frames::FrameCaptureStatus;
use sleepy_app::render::strings::resolve_string;
use sleepy_jw::catalog::School;
use sleepy_jw::parsers::sg_bridge::SchoolEntry;

fn clock() -> (Rc<Cell<i64>>, impl Fn() -> i64 + Clone) {
    let cell = Rc::new(Cell::new(0_i64));
    let c = cell.clone();
    (cell, move || c.get())
}

fn school(ty: &str) -> School {
    School {
        name: "测试大学".to_owned(),
        url: "https://jw.example.edu.cn/login".to_owned(),
        ty: Some(ty.to_owned()),
        ..School::default()
    }
}

fn adapter() -> SchoolEntry {
    SchoolEntry {
        sg_name: "测试大学".to_owned(),
        js_asset_path: "assets/sg/test.js".to_owned(),
        import_url: "https://jw.example.edu.cn/x".to_owned(),
        adapter_id: "ad1".to_owned(),
        adapter_name: "适配器一".to_owned(),
        category: "undergrad".to_owned(),
        school_id: "s1".to_owned(),
    }
}

fn runtime(ty: &str) -> JwFetchRuntime<impl Fn() -> i64 + Clone> {
    let (_t, now) = clock();
    let mut rt = JwFetchRuntime::new(now, school(ty));
    rt.evaluate_fetch_with_timeout("js", 20_000, "cap", ty == "sg_asset");
    rt
}

#[test]
fn invalid_json_reports_format_error() {
    let mut rt = runtime("wisedu");
    match rt.handle_wisedu_result("not json at all") {
        WiseduOutcome::Error(e) => {
            assert_eq!(e.result.status, FrameCaptureStatus::Unknown);
            assert_eq!(e.hint, resolve_string("jw_fetch_format_error"));
        }
        other => panic!("应格式异常报错, 实际 {other:?}"),
    }
}

#[test]
fn mismatched_capture_id_is_ignored_and_budget_survives() {
    let mut rt = runtime("sg_asset");
    let out = rt.handle_wisedu_result(r#"{"captureId":"stale","ok":true,"data":"[]"}"#);
    assert_eq!(out, WiseduOutcome::Ignored);
    assert_eq!(
        rt.budget().capture_id(),
        Some("cap"),
        "迟到旧结果不得终结预算"
    );
    assert_eq!(rt.sg_session_id(), Some("cap"), "会话不得被旧结果取消");
}

#[test]
fn sg_asset_envelope_is_byte_exact_with_config_combo_adapter() {
    let mut rt = runtime("sg_asset");
    rt.set_sg_adapter_choice(Some(adapter()));
    let json = r#"{"captureId":"cap","ok":true,"data":"[{\"courseName\":\"数学\"}]","sgConfig":{"totalWeeks":18},"comboSchedule":{"a":1}}"#;
    match rt.handle_wisedu_result(json) {
        WiseduOutcome::Captured(c) => {
            assert_eq!(
                c.data,
                "{\"sleepySgAsset\":true,\"coursesJson\":\"[{\\\"courseName\\\":\\\"数学\\\"}]\",\"config\":{\"totalWeeks\":18},\"comboSchedule\":{\"a\":1},\"adapter\":{\"adapterId\":\"ad1\",\"schoolId\":\"s1\",\"category\":\"undergrad\",\"name\":\"适配器一\",\"importUrl\":\"https:\\/\\/jw.example.edu.cn\\/x\"}}"
            );
            assert_eq!(
                c.school.url, "https://jw.example.edu.cn/x",
                "sg adapter 改判 url"
            );
            assert_eq!(c.school.ty.as_deref(), Some("sg_asset"));
            assert!(c.snackbars.is_empty());
        }
        other => panic!("应捕获, 实际 {other:?}"),
    }
    assert_eq!(rt.budget().capture_id(), None, "过门即终结预算");
    assert_eq!(rt.sg_session_id(), None, "过门即清会话");
}

#[test]
fn sg_asset_without_config_passes_raw_data_through() {
    let mut rt = runtime("sg_asset");
    let json = r#"{"captureId":"cap","ok":true,"data":"[1,2]"}"#;
    match rt.handle_wisedu_result(json) {
        WiseduOutcome::Captured(c) => assert_eq!(c.data, "[1,2]"),
        other => panic!("应捕获, 实际 {other:?}"),
    }
}

#[test]
fn non_sg_school_never_wraps_envelope_even_with_config() {
    let mut rt = runtime("wisedu");
    let json = r#"{"captureId":"cap","ok":true,"data":"raw","sgConfig":{"x":1}}"#;
    match rt.handle_wisedu_result(json) {
        WiseduOutcome::Captured(c) => {
            assert_eq!(c.data, "raw");
            assert_eq!(c.school, school("wisedu"), "无 adapter 不改 school");
        }
        other => panic!("应捕获, 实际 {other:?}"),
    }
}

#[test]
fn blank_data_reports_no_response_error() {
    let mut rt = runtime("wisedu");
    let json = r#"{"captureId":"cap","ok":true,"data":"   "}"#;
    match rt.handle_wisedu_result(json) {
        WiseduOutcome::Error(e) => {
            assert_eq!(e.result.status, FrameCaptureStatus::Unknown);
            assert_eq!(e.hint, resolve_string("jw_fetch_failed_no_response"));
        }
        other => panic!("应无响应报错, 实际 {other:?}"),
    }
}

#[test]
fn periods_parse_with_node_default_index_plus_one() {
    let mut rt = runtime("wisedu");
    let json = r#"{"captureId":"cap","ok":true,"data":"d","startDate":"2026-09-01","periods":[{"start":"08:00","end":"08:45"},{"node":7,"start":"09:00","end":"09:45"}]}"#;
    match rt.handle_wisedu_result(json) {
        WiseduOutcome::Captured(c) => {
            assert_eq!(
                c.periods,
                vec![
                    (1, "08:00".to_owned(), "08:45".to_owned()),
                    (7, "09:00".to_owned(), "09:45".to_owned()),
                ]
            );
            assert_eq!(c.start_date, "2026-09-01");
        }
        other => panic!("应捕获, 实际 {other:?}"),
    }
}

#[test]
fn non_object_period_element_reports_format_error() {
    let mut rt = runtime("wisedu");
    let json = r#"{"captureId":"cap","ok":true,"data":"d","periods":[1]}"#;
    match rt.handle_wisedu_result(json) {
        WiseduOutcome::Error(e) => {
            assert_eq!(e.hint, resolve_string("jw_fetch_format_error"));
        }
        other => panic!("getJSONObject 抛异常应落格式报错, 实际 {other:?}"),
    }
}

#[test]
fn cqu_empty_periods_shows_no_courses_snackbar_but_captures() {
    let mut rt = runtime("cqu");
    let json = r#"{"captureId":"cap","ok":true,"data":"d"}"#;
    match rt.handle_wisedu_result(json) {
        WiseduOutcome::Captured(c) => {
            assert!(c.periods.is_empty());
            assert_eq!(c.snackbars, vec![resolve_string("jw_fetch_no_courses")]);
        }
        other => panic!("CQU 空节次仍捕获, 实际 {other:?}"),
    }
}

#[test]
fn yethan_config_lesson_slots_fill_periods_and_start_date() {
    let mut rt = runtime("yethan");
    let json = r#"{"captureId":"cap","ok":true,"data":"d","yethanConfig":{"data":{"termLessonStr":"08:00-08:45, 08:50-09:35 ,nohyphen","termStartDate":"2026-09-07"}}}"#;
    match rt.handle_wisedu_result(json) {
        WiseduOutcome::Captured(c) => {
            assert_eq!(
                c.periods,
                vec![
                    (1, "08:00".to_owned(), "08:45".to_owned()),
                    (2, "08:50".to_owned(), "09:35".to_owned()),
                ],
                "非两段槽 mapNotNull 丢弃"
            );
            assert_eq!(c.start_date, "2026-09-07", "termStartDate 兜底");
            assert!(c.snackbars.is_empty());
        }
        other => panic!("应捕获, 实际 {other:?}"),
    }
}

#[test]
fn yethan_two_part_non_time_slot_is_kept_baseline_defect_locked() {
    // 基线 :368-371 只查 p.size==2, 不校验时间格式: "bad-slot" 原样进 periods。
    let mut rt = runtime("yethan");
    let json = r#"{"captureId":"cap","ok":true,"data":"d","yethanConfig":{"data":{"termLessonStr":"bad-slot"}}}"#;
    match rt.handle_wisedu_result(json) {
        WiseduOutcome::Captured(c) => {
            assert_eq!(c.periods, vec![(1, "bad".to_owned(), "slot".to_owned())]);
            assert!(c.snackbars.is_empty(), "非空即不触发 13 节兜底");
        }
        other => panic!("应捕获, 实际 {other:?}"),
    }
}

#[test]
fn yethan_missing_config_falls_back_to_13_standard_nodes() {
    let mut rt = runtime("yethan");
    let json = r#"{"captureId":"cap","ok":true,"data":"d"}"#;
    match rt.handle_wisedu_result(json) {
        WiseduOutcome::Captured(c) => {
            assert_eq!(c.periods.len(), 13);
            assert_eq!(c.periods[0], (1, "08:00".to_owned(), "08:45".to_owned()));
            assert_eq!(c.periods[5], (6, "14:00".to_owned(), "14:45".to_owned()));
            assert_eq!(c.periods[12], (13, "21:10".to_owned(), "21:55".to_owned()));
            assert_eq!(
                c.snackbars,
                vec![resolve_string("jw_fetch_fallback_periods")]
            );
        }
        other => panic!("应捕获, 实际 {other:?}"),
    }
}

#[test]
fn chaoxing_share_protocol_retypes_school_only_on_share_url() {
    let mut rt = runtime("chaoxing");
    rt.set_current_url("https://kb.chaoxing.com/quiz/test.html?enc=abc");
    let json = r#"{"captureId":"cap","ok":true,"data":"d","protocol":"chaoxing_share"}"#;
    match rt.handle_wisedu_result(json) {
        WiseduOutcome::Captured(c) => {
            assert_eq!(c.school.ty.as_deref(), Some("chaoxing_share"));
        }
        other => panic!("应捕获, 实际 {other:?}"),
    }
    // 非 share URL: 不改判型。
    let mut rt2 = runtime("chaoxing");
    rt2.set_current_url("https://i.chaoxing.com/base");
    match rt2.handle_wisedu_result(json) {
        WiseduOutcome::Captured(c) => assert_eq!(c.school.ty.as_deref(), Some("chaoxing")),
        other => panic!("应捕获, 实际 {other:?}"),
    }
}

#[test]
fn failure_err_formats_fetch_failed_and_blank_falls_back_to_page_not_loaded() {
    let mut rt = runtime("wisedu");
    let json = r#"{"captureId":"cap","ok":false,"err":"登录已过期"}"#;
    let expected = resolve_string("jw_fetch_failed").replace("%1$s", "登录已过期");
    match rt.handle_wisedu_result(json) {
        WiseduOutcome::Error(e) => {
            assert_eq!(e.result.status, FrameCaptureStatus::Unknown);
            assert_eq!(e.hint, expected);
        }
        other => panic!("应报错, 实际 {other:?}"),
    }
    let mut rt2 = runtime("wisedu");
    let json2 = r#"{"captureId":"cap","ok":false,"err":"  "}"#;
    let expected2 =
        resolve_string("jw_fetch_failed").replace("%1$s", &resolve_string("jw_page_not_loaded"));
    match rt2.handle_wisedu_result(json2) {
        WiseduOutcome::Error(e) => assert_eq!(e.hint, expected2),
        other => panic!("应报错, 实际 {other:?}"),
    }
}

#[test]
fn ok_missing_defaults_to_false_and_reports_failure() {
    let mut rt = runtime("wisedu");
    let json = r#"{"captureId":"cap","data":"d"}"#;
    match rt.handle_wisedu_result(json) {
        WiseduOutcome::Error(_) => {}
        other => panic!("ok 缺省 false 走失败分支, 实际 {other:?}"),
    }
}
