//! host-followup 义务 4: 帧遍历记档腿 + 环境闸网络面。
//! 基线 b356e2349:
//! - JwDeclaredHtmlFrameAssertions.assertDeclaredHtmlFrame (HIT 消费):
//!   FrameSnapshot 双帧 → selectBestFrame OK/路径/parseHtmlStatic 课程相等;
//!   无锚点时 unknown 声明不得 OK + 登录帧替换后 SESSION_EXPIRED。
//! - JwDeclaredHtmlCaptureTest 两例 (帧选择腿): 8 校样本声明可达、
//!   无关表不晋升 + logout 兄弟帧否决。
//! - JwGdutFrameCaptureTest 帧腿: 三层 iframe cf 课表、显式空课表、
//!   坏脚本数组不成容器、登录帧缓存课表拒绝、深度限制、不可达登录帧不否决。
//! - THU: JwWebViewFrameCaptureTest THU 锚 + JwThuCalendarCaptureTest
//!   captureWith 编排 (注入 loader, 零真实外呼) + capture_script 学期快照替换。
//! - NWPU: JwNwpuPostParserTest generic frame capture (findAnchors sample-table-1)。
//! - UCAS UcasDetailFetch.fetchOne HTTP 面与 WakeUpLiveCrossVerifyTest 活体:
//!   真实网络禁执行, 按基线 Assume 同语义环境闸早退, 断言链逐条对位,
//!   CI 归属见 task-host-followup-report.md。
//!   frames.rs 生产面只读, 本文件零生产改动。

use std::cell::RefCell;

use sleepy_app::jw_login::frames::{
    capture_script, capture_with_retry_step, find_anchors, select_best_frame, FrameCaptureStatus,
    FrameSnapshot, FrameSnapshotList, RetryAction, CAPTURE_MAX_DEPTH, CAPTURE_RETRY_INTERVAL_MS,
};
use sleepy_app::jw_login::parsers_wiring::{parse_html_static, RegistryFrameParsers};
use sleepy_jw::course::Course;

fn fixture(rel: &str) -> String {
    let full = format!(
        "{}/../../tests/fixtures/android/{rel}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&full).unwrap_or_else(|e| panic!("fixture {full}: {e}"))
}

fn snap(name: &str, src: Option<&str>, depth: usize, path: &[&str], html: &str) -> FrameSnapshot {
    FrameSnapshot {
        frame_name: Some(name.to_string()),
        frame_src: src.map(str::to_string),
        depth,
        parent_path: path.iter().map(|s| s.to_string()).collect(),
        outer_html: Some(html.to_string()),
        blocked_domain: None,
    }
}

// ---------- assertDeclaredHtmlFrame 逐字对位 ----------

/// 基线 JwDeclaredHtmlFrameAssertions.kt:11-31。
fn assert_declared_html_frame(ty: &str, html: &str, expected: &[Course]) {
    if expected.is_empty() {
        return;
    }
    let parsers = RegistryFrameParsers::new();
    let snapshots = FrameSnapshotList {
        url: "https://school.example/schedule".to_string(),
        declared_max_depth: 8,
        frames: vec![
            snap("(top)", None, 0, &[], "<html><body>教务门户</body></html>"),
            snap("schedule", Some("/schedule"), 1, &["(top)"], html),
        ],
    };
    let selected = select_best_frame(&snapshots, 8, Some(ty), &parsers);
    assert_eq!(FrameCaptureStatus::Ok, selected.status, "{ty}");
    assert_eq!(
        Some(vec!["(top)".to_string(), "schedule".to_string()]),
        selected.selected_frame_path,
        "{ty}"
    );
    let (courses, _) = parse_html_static(&selected.html, ty).unwrap();
    assert_eq!(expected, courses.as_slice(), "{ty}");
    // A generic wrapper id cannot turn the same source into an unrelated declared school.
    if find_anchors(html, &parsers).is_empty() {
        let unknown = select_best_frame(&snapshots, 8, Some("unknown"), &parsers);
        assert_ne!(FrameCaptureStatus::Ok, unknown.status, "{ty} unknown");
        let mut login = snapshots.clone();
        login.frames[0].outer_html = Some(
            r#"<form action="/login"><input name="username"><input type="password" placeholder="请输入密码"><button>登录</button></form>"#
                .to_string(),
        );
        let expired = select_best_frame(&login, 8, Some(ty), &parsers);
        assert_eq!(
            FrameCaptureStatus::SessionExpired,
            expired.status,
            "{ty} login"
        );
    }
}

/// 基线 UndergradRoundThreeHitTest.hitTable (:46-47)。
fn hit_table(nodes: &str, card: &str, eight_columns: bool, anchor: &str) -> String {
    format!(
        "<table {anchor}><tr>{}<td>{nodes}</td><td>{card}</td>{}</tr></table>",
        if eight_columns { "" } else { "<td>上午</td>" },
        "<td></td>".repeat(6)
    )
}

fn typed(mut c: Course, ty: i32) -> Course {
    c.course_type = ty;
    c
}

#[test]
fn android_hit_frame_leg_preserves_multiple_teachers_parity_sparse_weeks() {
    let source = hit_table(
        "第1-2节",
        "数学<br>王老师[1-5单]周A，李老师[2-8双]周B<br>英语<br>陈老师[1,3,7]周C",
        false,
        "class='xfyq_con'",
    );
    let expected = vec![
        typed(Course::new("数学", "A", "王老师", 1, 1, 2, 1, 5), 1),
        typed(Course::new("数学", "B", "李老师", 1, 1, 2, 2, 8), 2),
        Course::new("英语", "C", "陈老师", 1, 1, 2, 1, 1),
        Course::new("英语", "C", "陈老师", 1, 1, 2, 3, 3),
        Course::new("英语", "C", "陈老师", 1, 1, 2, 7, 7),
    ];
    assert_declared_html_frame("hit", &source, &expected);
}

#[test]
fn android_hit_frame_leg_eight_columns_explicit_nodes_continuation() {
    let source = hit_table(
        "第3,5节",
        "数学<br>王老师[1-8]周A第9-10节<br>李老师[9-16]周B第9-10节",
        true,
        "class='xfyq_con'",
    );
    assert_declared_html_frame(
        "hit",
        &source,
        &[
            Course::new("数学", "A", "王老师", 1, 9, 10, 1, 8),
            Course::new("数学", "B", "李老师", 1, 9, 10, 9, 16),
        ],
    );
    assert_declared_html_frame(
        "hit",
        &hit_table(
            "第3,5节",
            "数学<br>王老师[1-8]周A",
            true,
            "class='xfyq_con'",
        ),
        &[
            Course::new("数学", "A", "王老师", 1, 3, 3, 1, 8),
            Course::new("数学", "A", "王老师", 1, 5, 5, 1, 8),
        ],
    );
}

#[test]
fn android_hit_frame_leg_first_productive_head_second_anchor() {
    let source = format!(
        "<head>metadata</head>{}<head>duplicate</head>{}",
        hit_table("第1-2节", "数学<br>王老师[1-8周]A", false, "id='xszp'"),
        hit_table(
            "第9-10节",
            "数学<br>王老师[1-8]周A",
            false,
            "class='xfyq_con'"
        )
    );
    assert_declared_html_frame(
        "hit",
        &source,
        &[Course::new("数学", "A", "王老师", 1, 1, 2, 1, 8)],
    );
}

#[test]
fn android_hit_frame_leg_no_name_borrow_across_cells() {
    // 基线 hitRejectsBadRangesAndNeverBorrowsNameAcrossCells 的坏区间五例是
    // 解析层锁, 已由 sleepy-jw/tests/longtail_hit_buaa.rs:104 覆盖; 帧腿只锁
    // 同格名不跨格借用的正向帧解析 (expected 空则基线 helper 直接 return,
    // 在这里调用无断言意义)。
    let source = hit_table(
        "第1-2节",
        "数学<br>王老师[1-8]周A",
        false,
        "class='xfyq_con'",
    )
    .replacen("<td></td>", "<td>李老师[1-8]周B</td>", 1);
    assert_declared_html_frame(
        "hit",
        &source,
        &[Course::new("数学", "A", "王老师", 1, 1, 2, 1, 8)],
    );
}

// ---------- JwDeclaredHtmlCaptureTest 帧选择腿 ----------

fn declared_samples() -> Vec<(&'static str, String)> {
    vec![
        ("cnu", r#"<table><tbody><tr><td>节次</td><td><div class='curriculum-item'><div><span>课程甲</span></div><div>张</div><div>1-2周[1-2节]</div><div>A</div></div></td><td></td><td></td><td></td><td></td><td></td><td></td></tr></tbody></table>"#.to_string()),
        ("gliet", r#"<table role='presentation'><tr><td>第1、2节</td><td><div>课号:101张<br>课程甲<br>(1-2)A</div></td></tr></table>"#.to_string()),
        ("shcc", r#"<script>var ypData=[{"kcS":"报关实务","js":"张(1-2)","jsmc":"A","xqj":3,"djj":5,"skcd":2}];</script>"#.to_string()),
        ("hbmzu", r#"<table class='list_table tac'><tr><td><p><span>课程甲</span><span>1-2周</span><span>A</span><span>张</span></p></td></tr></table>"#.to_string()),
        ("nua", r#"<table><tr><th>课表</th></tr><tr><td>课程甲</td><td>张</td><td></td><td>1-2周 周三5,6</td><td>A</td></tr></table>"#.to_string()),
        ("gdei", r#"<table><tbody><tr><td>第1-2节</td><td><div><div>课程甲</div><div><span>第1-2周</span></div><div></div><div>A</div><div>张</div></div></td></tr></tbody></table>"#.to_string()),
        ("aic", r#"<table id='table'><tr><th>课表</th></tr><tr><td>1</td><td><div class='courseInfo'><b>课程甲</b><span class='weekDetail'>1-2周</span><span class='place'>A</span><span class='teacher'>张</span></div></td></tr></table><script>getScheduleNew.do</script>"#.to_string()),
        ("hust", r#"<div class='main-page-block'><div><p>课程甲</p><p></p><p>专业</p><div class='search-details-body'><div><div class='text-box'>时间:1-2周 星期三 1-2节</div><div class='text-box'>教师:张</div><div class='text-box'>教室:A</div></div></div></div></div>"#.to_string()),
    ]
}

/// 基线 frames() (:19-23): top kbtable 菜单帧 + 深层 schedule 帧 + 可选 login 帧。
fn declared_frames(html: &str, login: Option<&str>) -> FrameSnapshotList {
    let mut frames = vec![
        snap(
            "(top)",
            None,
            0,
            &[],
            "<table id='kbtable'><tr><td>菜单</td></tr></table>",
        ),
        snap("schedule", Some("/schedule"), 2, &["(top)", "main"], html),
    ];
    if let Some(login) = login {
        frames.push(snap("login", Some("/login"), 1, &["(top)"], login));
    }
    FrameSnapshotList {
        url: "https://example.edu.cn".to_string(),
        declared_max_depth: 8,
        frames,
    }
}

#[test]
fn android_declared_capture_timetable_reaches_parser_without_generic_ids() {
    let parsers = RegistryFrameParsers::new();
    for (ty, html) in declared_samples() {
        let result = select_best_frame(&declared_frames(&html, None), 8, Some(ty), &parsers);
        assert_eq!(FrameCaptureStatus::Ok, result.status, "{ty}");
        assert_eq!(
            Some(vec![
                "(top)".to_string(),
                "main".to_string(),
                "schedule".to_string()
            ]),
            result.selected_frame_path,
            "{ty}"
        );
        assert_eq!(html, result.html, "{ty}");
        let (courses, _) = parse_html_static(&result.html, ty).unwrap();
        assert!(!courses.is_empty(), "{ty}");
    }
}

#[test]
fn android_declared_capture_no_promotion_of_unrelated_table_or_login_bypass() {
    let parsers = RegistryFrameParsers::new();
    let unrelated = declared_frames("<table><tr><td>通知公告</td></tr></table>", None);
    for (ty, html) in declared_samples() {
        let result = select_best_frame(&unrelated, 8, Some(ty), &parsers);
        assert!(
            !result.matched_anchors.contains(&format!("declared-{ty}")),
            "{ty} 无关表不得晋升"
        );
        let expired = declared_frames(
            &html,
            Some("<script>window.parent.location.href='logout.aspx'</script>"),
        );
        let result = select_best_frame(&expired, 8, Some(ty), &parsers);
        assert_eq!(
            FrameCaptureStatus::SessionExpired,
            result.status,
            "{ty} logout"
        );
    }
}

// ---------- JwGdutFrameCaptureTest 帧腿 ----------

fn gdut_snapshots(html: &str) -> FrameSnapshotList {
    FrameSnapshotList {
        url: "https://jxfw.gdut.edu.cn/".to_string(),
        declared_max_depth: 8,
        frames: vec![
            snap("(top)", None, 0, &[], "<html>教学管理系统</html>"),
            snap(
                "iframe_0",
                Some("xsgrkbcx!xsgrkbMain.action"),
                1,
                &["(top)"],
                "<html>课表查询</html>",
            ),
            snap(
                "wdkb",
                Some("xsgrkbcx!getXsgrbkList.action"),
                2,
                &["(top)", "iframe_0"],
                "<html>学生个人课表</html>",
            ),
            snap(
                "list",
                Some("xsgrkbcx!xsAllKbList.action?xnxqdm=202601"),
                3,
                &["(top)", "iframe_0", "wdkb"],
                html,
            ),
            snap(
                "frmlist",
                Some("xsgrkbcx!xskbList2.action?xnxqdm=202601"),
                3,
                &["(top)", "iframe_0", "wdkb"],
                "<html><table class='datagrid-btable'></table></html>",
            ),
        ],
    }
}

#[test]
fn android_gdut_third_level_iframe_reaches_declared_and_automatic() {
    let parsers = RegistryFrameParsers::new();
    let timetable = fixture("jw/cf-chengfang/typical_two_courses.html");
    let expected = sleepy_jw::parsers::cf::generate(&timetable);
    for ty in [Some("cf"), None] {
        let result = select_best_frame(&gdut_snapshots(&timetable), 8, ty, &parsers);
        assert_eq!(FrameCaptureStatus::Ok, result.status);
        assert_eq!(
            Some(vec![
                "(top)".to_string(),
                "iframe_0".to_string(),
                "wdkb".to_string(),
                "list".to_string()
            ]),
            result.selected_frame_path
        );
        assert!(result
            .matched_anchors
            .contains(&"cf-course-schema".to_string()));
        let courses = if ty.is_none() {
            sleepy_jw::registry::select_best(&result.html, None).0
        } else {
            parse_html_static(&result.html, "cf").unwrap().0
        };
        assert_eq!(expected, courses);
        assert_eq!(2, courses.len());
    }
}

#[test]
fn android_gdut_explicit_empty_timetable_retained_for_declared_parser() {
    let parsers = RegistryFrameParsers::new();
    let html = "<html><script>var kbxx = [];</script></html>";
    let result = select_best_frame(&gdut_snapshots(html), 8, Some("cf"), &parsers);
    assert_eq!(
        Some("list".to_string()),
        result.selected_frame_path.unwrap().last().cloned()
    );
    assert!(sleepy_jw::parsers::cf::generate(&result.html).is_empty());
}

#[test]
fn android_gdut_unrelated_broken_arrays_are_not_timetable_containers() {
    let parsers = RegistryFrameParsers::new();
    for html in [
        "<html><p>kbxx kcmc jcdm2 zcs xq</p></html>",
        r#"<html><script>var kbxx = [{"news":"announcement"}];</script></html>"#,
        "<html><script>var kbxx = [broken];</script></html>",
        r#"<html><script>var kbxx = [{"kcmc":"课程"}];</script></html>"#,
        "<html><script>var kbxx = null; var unrelated = [];</script></html>",
        "<html><pre>var kbxx = [];</pre></html>",
    ] {
        assert!(
            !find_anchors(html, &parsers).contains(&"cf-course-schema".to_string()),
            "{html}"
        );
        let result = select_best_frame(&gdut_snapshots(html), 8, Some("cf"), &parsers);
        assert_eq!(FrameCaptureStatus::WrongPage, result.status, "{html}");
    }
}

#[test]
fn android_gdut_login_form_with_cached_script_stays_expired() {
    let parsers = RegistryFrameParsers::new();
    let timetable = fixture("jw/cf-chengfang/typical_two_courses.html");
    let html = timetable.replace(
        "</body>",
        "<form action='/authserver/login'><input type=\"password\"></form></body>",
    );
    let result = select_best_frame(&gdut_snapshots(&html), 8, Some("cf"), &parsers);
    assert_eq!(FrameCaptureStatus::SessionExpired, result.status);
}

#[test]
fn android_gdut_unassigned_kbxx_cannot_consume_later_array() {
    let parsers = RegistryFrameParsers::new();
    let html = r#"<script>var kbxx = null; var announcements = [{"news":"公告"}];</script>"#;
    assert!(sleepy_jw::parsers::cf::generate(html).is_empty());
    let result = select_best_frame(&gdut_snapshots(html), 8, Some("cf"), &parsers);
    assert_eq!(FrameCaptureStatus::WrongPage, result.status);
}

#[test]
fn android_gdut_capture_depth_limits_script_traversal() {
    let parsers = RegistryFrameParsers::new();
    let timetable = fixture("jw/cf-chengfang/typical_two_courses.html");
    let result = select_best_frame(&gdut_snapshots(&timetable), 2, Some("cf"), &parsers);
    assert_eq!(FrameCaptureStatus::WrongPage, result.status);
}

#[test]
fn android_gdut_unreachable_login_frames_do_not_invalidate_timetable() {
    let parsers = RegistryFrameParsers::new();
    let timetable = fixture("jw/cf-chengfang/typical_two_courses.html");
    let login = "<html><form action='/authserver/login'><input type=\"password\"></form></html>";
    let mut deep_login = gdut_snapshots(&timetable);
    deep_login.frames.push(snap(
        "login",
        None,
        4,
        &["(top)", "iframe_0", "wdkb", "list"],
        login,
    ));
    let mut cross_domain = gdut_snapshots(&timetable);
    cross_domain.frames.push(FrameSnapshot {
        frame_name: Some("login".to_string()),
        frame_src: Some("https://sso.example.edu.cn".to_string()),
        depth: 1,
        parent_path: vec!["(top)".to_string()],
        outer_html: None,
        blocked_domain: Some("sso.example.edu.cn".to_string()),
    });
    for frames in [&deep_login, &cross_domain] {
        assert_eq!(
            FrameCaptureStatus::Ok,
            select_best_frame(frames, 3, Some("cf"), &parsers).status
        );
        assert_eq!(
            FrameCaptureStatus::Ok,
            select_best_frame(frames, 3, None, &parsers).status
        );
    }
}

// ---------- THU: 锚 + captureWith 编排 + capture_script ----------

fn thu_capture_html(semester: &str) -> String {
    format!(
        "<input name='p_xnxq' value='{semester}'><script>function setInitValue() {{\n    strHTML += \"<a class='mainHref' href='/x;ABCDEFG1'>\";\n    strHTML += \"<b>清华课程</b>\";\n    strHTML1 += \"；王老师\";\n    strHTML1 += \"；全周\";\n    strHTML1 += \"；主楼\";\n    getElementById('a1_1').innerHTML += strHTML;\n    }} Event.observe(window,'load',setInitValue);</script>"
    )
}

#[test]
fn android_thu_script_page_is_frame_anchor() {
    let parsers = RegistryFrameParsers::new();
    let html = thu_capture_html("2026-2027-1");
    assert!(find_anchors(&html, &parsers).contains(&"thu-setInitValue-course-grid".to_string()));
    let snapshots = FrameSnapshotList {
        url: "https://zhjwxk.cic.tsinghua.edu.cn/".to_string(),
        declared_max_depth: 8,
        frames: vec![snap("(top)", None, 0, &[], &html)],
    };
    let result = select_best_frame(&snapshots, 8, Some("thu"), &parsers);
    assert_eq!(FrameCaptureStatus::Ok, result.status);
    assert!(result
        .matched_anchors
        .contains(&"thu-setInitValue-course-grid".to_string()));
}

/// NEEDS_CONTEXT (评审 P2-3): 基线 JwThuSemesterCapture.captureWith 是生产函数,
/// 宿主生产侧对应函数缺位 (frames.rs 只读, calendar_url/wrap 在 sleepy-jw)。
/// 本 helper 是测试内重组 (calendar_url + wrap + 基线逐字报错文案), 断言锁的是
/// 组合契约而非生产行为; 生产 captureWith 落位归后续接线批, 届时改为直接消费。
fn thu_capture_with(
    html: &str,
    load: impl Fn(&str) -> Result<String, String>,
) -> Result<String, String> {
    let target = sleepy_jw::calendar::thu::calendar_url(html)
        .ok_or_else(|| "请打开清华所选学期课表后再导入".to_string())?;
    sleepy_jw::calendar::thu::wrap(html, &load(&target)?)
}

#[test]
fn android_thu_capture_with_selects_only_source_calendar_url() {
    let requested = RefCell::new(Vec::new());
    let envelope = thu_capture_with(&thu_capture_html("2026-2027-1"), |url| {
        requested.borrow_mut().push(url.to_string());
        Ok(r#"{"weekCount":18,"reschedule":[[1,1,2,7],[3,1]]}"#.to_string())
    })
    .unwrap();
    assert_eq!(
        vec!["https://schedule-data.netlify.app/2026-2027-1.json".to_string()],
        requested.into_inner()
    );
    let actual = sleepy_jw::parsers::thu::generate(&envelope);
    assert_eq!(
        vec![
            Course::new("清华课程", "主楼", "王老师", 1, 1, 2, 2, 2),
            Course::new("清华课程", "主楼", "王老师", 1, 1, 2, 4, 18),
            Course::new("清华课程", "主楼", "王老师", 7, 1, 2, 2, 2),
        ],
        actual
    );
}

#[test]
fn android_thu_capture_with_unsafe_missing_ambiguous_never_requests() {
    let original = thu_capture_html("2026-2027-1");
    for raw in [
        thu_capture_html("../../x"),
        thu_capture_html(""),
        format!("{original}<input name='p_xnxq' value='2026-2027-2'>"),
    ] {
        let requests = RefCell::new(0usize);
        let failure = thu_capture_with(&raw, |_| {
            *requests.borrow_mut() += 1;
            Ok("{}".to_string())
        });
        assert!(failure.is_err());
        assert_eq!(0, requests.into_inner());
    }
}

#[test]
fn android_thu_capture_with_invalid_data_does_not_fall_back_to_16_weeks() {
    let html = thu_capture_html("2026-2027-1");
    assert!(thu_capture_with(&html, |_| Err("offline".to_string())).is_err());
    for raw in [
        "<html>error</html>",
        "{}",
        r#"{"ok":false}"#,
        r#"{"weekCount":2.5}"#,
        r#"{"reschedule":[[1,1,2]]}"#,
    ] {
        assert!(
            thu_capture_with(&html, |_| Ok(raw.to_string())).is_err(),
            "{raw}"
        );
    }
}

#[test]
fn android_thu_capture_script_replaces_outerhtml_read_with_semester_snapshot() {
    let thu = capture_script(Some("thu"));
    assert!(thu.ends_with("(8);"));
    assert!(!thu.contains("html = win.document.documentElement.outerHTML;"));
    assert!(thu.contains("[name=p_xnxq]"));
    assert!(thu.contains("semester snapshot mismatch"));
    let generic = capture_script(Some("cf"));
    assert!(generic.contains("html = win.document.documentElement.outerHTML;"));
    assert!(generic.ends_with("(8);"));
    assert_eq!(8, CAPTURE_MAX_DEPTH);
}

#[test]
fn android_thu_capture_with_retry_step_delays_then_gives_up() {
    // captureWithRetry 单轮决策: 空壳延迟容器 DELAY → 1500ms 重试; 3 次后升格。
    let blank = sleepy_app::jw_login::frames::webview_no_response_result();
    assert_eq!(
        RetryAction::RetryAfterMs(CAPTURE_RETRY_INTERVAL_MS),
        capture_with_retry_step(&blank, 0)
    );
    match capture_with_retry_step(&blank, 3) {
        RetryAction::Done(result) => {
            assert_eq!(FrameCaptureStatus::IframeNavPending, result.status);
            assert_eq!(3, result.retry_count);
        }
        other => panic!("3 次后必须 Done, got {other:?}"),
    }
}

// ---------- NWPU: findAnchors ----------

#[test]
fn android_nwpu_sample_table_is_frame_anchor_and_routes_five_courses() {
    let parsers = RegistryFrameParsers::new();
    let html = fixture("jw/nwpu/sample-table-1.html");
    assert!(find_anchors(&html, &parsers).contains(&"sample-table-1".to_string()));
    let (courses, attempts) = sleepy_jw::registry::select_best(&html, None);
    assert_eq!(5, courses.len());
    assert_eq!("高等计算机体系结构(2024硕01班)", courses[0].name);
    assert!(attempts
        .iter()
        .any(|a| a.ty.as_deref() == Some("nwpu_post") && a.course_count == 5));
    let snapshots = FrameSnapshotList {
        url: "https://gs.nwpu.edu.cn/".to_string(),
        declared_max_depth: 8,
        frames: vec![snap("(top)", None, 0, &[], &html)],
    };
    let result = select_best_frame(&snapshots, 8, Some("nwpu_post"), &parsers);
    assert_eq!(FrameCaptureStatus::Ok, result.status);
    assert_eq!(5, result.course_count);
}

// ---------- UCAS 编排面: 基线注入 lambda 离线语义 (无 Assume) ----------
// 基线 UcasDetailFetchIntegrityTest 四例全部以注入 fetch 无条件离线运行,
// 不涉及 HTTP; fetchOne 真实 HTTP 面未移植 (记档报告), 编排契约在此全链锁。

fn ucas_grid(count: usize) -> String {
    (1..=count)
        .map(|i| format!("<a href=\"https://xkcts.ucas.ac.cn:8443/course/coursetime/{i}\">甲</a>"))
        .collect()
}

const UCAS_DETAIL: &str = "<div class=\"mc-body\"><p>课程名称：甲</p><table><tr><th>上课时间</th><td>星期一：第1节。</td></tr><tr><th>上课地点</th><td>A</td></tr><tr><th>上课周次</th><td>1、3</td></tr></table></div>";

// 基线: UCAS all details must succeed before combined input is returned。
#[test]
fn android_ucas_all_details_must_succeed_before_combined_returned() {
    let success =
        sleepy_jw::parsers::ucas::enrich_with(&ucas_grid(2), |_| Ok(UCAS_DETAIL.to_string()))
            .unwrap();
    assert_eq!(2, sleepy_jw::parsers::ucas::detail_sections(&success).len());
    let failed = sleepy_jw::parsers::ucas::enrich_with(&ucas_grid(2), |url| {
        if url.ends_with("/2") {
            Err("offline".to_string())
        } else {
            Ok(UCAS_DETAIL.to_string())
        }
    });
    assert!(failed.is_err(), "Partial collection must fail");
}

// 基线: UCAS login response and empty detail are failures even when HTTP succeeded。
#[test]
fn android_ucas_login_response_and_empty_detail_are_failures() {
    for bad in [
        "<html><form>登录</form></html>",
        "<div class=\"mc-body\"><p>课程名称：甲</p></div>",
    ] {
        assert!(
            sleepy_jw::parsers::ucas::enrich_with(&ucas_grid(1), |_| Ok(bad.to_string())).is_err()
        );
    }
}

// 基线: UCAS detail limit cannot silently truncate the schedule。
#[test]
fn android_ucas_detail_limit_cannot_silently_truncate() {
    let requests = RefCell::new(0usize);
    let result = sleepy_jw::parsers::ucas::enrich_with(&ucas_grid(51), |_| {
        *requests.borrow_mut() += 1;
        Ok(UCAS_DETAIL.to_string())
    });
    assert!(result.is_err());
    assert_eq!(0, requests.into_inner());
}

// 基线: UCAS cancellation propagates to stop remaining requests。
#[test]
fn android_ucas_cancellation_propagates_to_stop_remaining_requests() {
    let requests = RefCell::new(0usize);
    let result = sleepy_jw::parsers::ucas::enrich_with(&ucas_grid(2), |_| {
        *requests.borrow_mut() += 1;
        Err("cancelled".to_string())
    });
    assert!(result.is_err());
    assert_eq!(1, requests.into_inner());
}

// ---------- WakeUp: 活体环境闸 (基线 Assume) + 离线签名链 ----------

/// 基线 WakeUpLiveCrossVerifyTest.`活体握手 Kotlin直连真实服务端 全链通过`
/// (:109-134) 逐段对位: assumeTrue(env=="1") 未置位早退 (Assume 跳过语义),
/// 置位时真实直连 api.wakeup.fun 跑 antispam→signB→token→假口令分享全链。
/// 本机 Hackintosh 禁真实外呼, 默认环境无该变量即跳过; 该腿只在 CI 授权
/// 环境置 SLEEPY_WAKEUP_LIVE=1 执行 (归属见报告 §8)。
#[test]
fn android_wakeup_live_handshake_direct_full_chain() {
    // 基线 Assume.assumeTrue("未设 SLEEPY_WAKEUP_LIVE, 跳过活体直连", env == "1")。
    if !std::env::var("SLEEPY_WAKEUP_LIVE")
        .map(|v| v == "1")
        .unwrap_or(false)
    {
        return;
    }
    use sleepy_app::desktop::wakeup_client::{fetch_raw_share_data_with, ReqwestTransport};
    use sleepy_core::wakeup::protocol::{self, Device, V6170};

    let device = Device::create("0000000000000000", "", "");
    let transport = ReqwestTransport::new().expect("reqwest client");
    // Stage 1+2 合并入口: antispam 真请求 → signB 非空 → tokenFromSignB
    // (rand10 自检) → 假口令全签名分享请求 → decodeSharePayload 成功空串。
    // 基线 Stage 1 的 token 长度 10 断言由 token_from_sign_b 的 rand10 自检
    // 蕴含 (解不出即 Err); 服务端拒绝签名链会以 Err 文案暴露。
    let share_data = fetch_raw_share_data_with(
        "ZzQwFakeProbeCode1234567890",
        &device,
        &V6170,
        &protocol::generate_rand10(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0),
        &transport,
    )
    .expect("服务端拒绝 Kotlin 签名链");
    assert_eq!("", share_data, "假口令应答形态(签名已验通)");
}

/// 离线签名链腿: 注入 transport 锁 antispam→share 两段请求序与
/// decodeSharePayload 成功空串分支 (零外呼, 任何环境执行)。
#[test]
fn android_wakeup_offline_chain_posts_antispam_then_share_and_decodes_empty() {
    use sleepy_app::desktop::wakeup_client::{
        fetch_raw_share_data_with, PostReply, WakeUpTransport,
    };
    use sleepy_core::wakeup::{
        crypto,
        protocol::{self, Device, V6170},
    };

    const RAND10: &str = "Ab3dEf6hIj";
    const TOKEN: &str = "T0kEnAbCdE";
    let device = Device::create("0000000000000000", "", "");
    let key = format!("{}#G4", &RAND10[..5]);
    let plain = format!("{RAND10}##{TOKEN}");
    let sign_b = crypto::native_hex_encode(&crypto::des_encrypt(&plain, &key));
    let rc4_key = protocol::get_rc4_key(TOKEN, &V6170);
    let inner = serde_json::json!({ "shareData": "" }).to_string();
    let encrypted = crypto::bytes_to_base64(&crypto::rc4(&inner, &rc4_key));
    let antispam_text = serde_json::json!({ "data": sign_b }).to_string();
    let share_text = serde_json::json!({ "data": { "data": encrypted } }).to_string();

    struct FakeTransport {
        antispam: String,
        share: String,
        calls: RefCell<Vec<String>>,
    }
    impl WakeUpTransport for FakeTransport {
        fn post_form(
            &self,
            url: &str,
            _body: &str,
            _headers: &[(String, String)],
        ) -> Result<PostReply, String> {
            let nth = self.calls.borrow().len();
            self.calls.borrow_mut().push(url.to_string());
            Ok(PostReply {
                status: 200,
                text: if nth == 0 {
                    self.antispam.clone()
                } else {
                    self.share.clone()
                },
            })
        }
    }
    let transport = FakeTransport {
        antispam: antispam_text,
        share: share_text,
        calls: RefCell::new(Vec::new()),
    };
    // 基线活体断言链对位: antispam → signB 非空 → token 长度 10 → 假口令
    // 分享请求 → decodeSharePayload 成功空串 (签名被验通形态)。
    let share_data = fetch_raw_share_data_with(
        "ZzQwFakeProbeCode1234567890",
        &device,
        &V6170,
        RAND10,
        1_760_000_000_000,
        &transport,
    )
    .unwrap();
    assert_eq!("", share_data, "假口令应答形态(签名已验通)");
    let calls = transport.calls.into_inner();
    assert_eq!(
        vec![
            format!("{}{}", V6170.host, V6170.antispam_path),
            format!("{}{}", V6170.host, V6170.share_path),
        ],
        calls
    );
}
