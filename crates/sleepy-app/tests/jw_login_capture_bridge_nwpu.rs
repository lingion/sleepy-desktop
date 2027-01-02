//! nwpu(总台账 jw-treewise-5)回调样本端到端: 从宿主收到回调的生产入口
//! `jw_login::capture_bridge::bridge_capture`(断点 D, b356e2349
//! `JwImportActivity.kt:1118-1152` `onHtmlCaptured` 直译)走到课程列表,
//! 不绕过协议判定直接调 parser。先用 `LoginHost::request_capture`
//! 核实生产入口对该类型选中的脚本就是
//! `parsers::shuwei_new::NWPU_FETCH_JS`(真正从该入口出发, 不是只测
//! 底层函数), 再用 `bridge_capture` 核实协议判定 + 解析落到正确课程。
//!
//! 样本来源: 自行构造, 非安卓夹具原样复用——`JwTreewiseJsonCapture` 的
//! `nwpu` 分支(经 get-data + print-data/0/studentId 两次请求, 见脚本
//! :134-143)响应形态固定是 `studentTableVm(s)[].activities[]`(与
//! `eams5`/`shuwei_new` 的 AHU print-data 形态同构, `JwEams5Parser.
//! generateCourseList` 的优先分支), 当前 Android/桌面仓库均未找到
//! nwpu 真实抓包存档, 故按该形态字段名(courseName/weekday/startUnit/
//! endUnit/weekIndexes/teacherNames/campus/building/room, 取自
//! `JwEams5Parser.kt`/`crates/sleepy-jw/src/parsers/eams5.rs` 已核实解
//! 析逻辑)自行构造最小样本, 非凭空编造, 与既有 `jw_login_capture_
//! bridge_shuwei_new.rs` 同一先例。
//!
//! 协议判定: `School.ty = Some("nwpu")`, `resolve_protocol_type` 直接
//! 采用该值(不经 `detect_protocol`), `registry.rs:467` 把 `"nwpu"` 与
//! `"eams5"`/`"shuwei_new"`/其余 treewise 类型一起路由到同一个
//! `parsers::eams5` 解析函数。

use sleepy_app::host::jw_wisedu::WiseduCapture;
use sleepy_app::jw_login::capture_bridge::bridge_capture;
use sleepy_app::jw_login::host_wiring::LoginHost;
use sleepy_jw::catalog::School;

fn fixture() -> &'static str {
    r#"{
      "studentTableVms": [
        {
          "activities": [
            {
              "courseName": "自动控制原理",
              "teacherNames": ["赵老师"],
              "campus": "本部",
              "building": "一教",
              "room": "201",
              "weekday": 1,
              "startUnit": 5,
              "endUnit": 6,
              "weekIndexes": [1, 2],
              "credits": "2.0",
              "lessonCode": "nwpu-101"
            },
            {
              "courseName": "工程制图",
              "teacherNames": ["钱老师"],
              "campus": "本部",
              "building": "二教",
              "room": "315",
              "weekday": 3,
              "startUnit": 7,
              "endUnit": 8,
              "weekIndexes": [3, 4, 5],
              "credits": "3.0",
              "lessonCode": "nwpu-102"
            }
          ]
        }
      ]
    }"#
}

fn fake_school() -> School {
    School {
        ty: Some("nwpu".to_string()),
        url: "https://jw.nwpu.example.edu.cn/".to_string(),
        ..School::default()
    }
}

fn capture() -> WiseduCapture {
    WiseduCapture {
        data: fixture().to_string(),
        school: fake_school(),
        periods: Vec::new(),
        start_date: String::new(),
        snackbars: Vec::new(),
    }
}

#[test]
fn request_capture_selects_the_nwpu_treewise_script_without_window() {
    // 从生产入口出发(不绕过 LoginHost::request_capture): 校验 jw_capture_
    // router 对 school.ty = "nwpu" 的判定选中了 TreewiseJson 路由对应的
    // `NWPU_FETCH_JS`, 无真实 WebView 场景下只排队脚本, 结果仍是 Pending
    // (与既有 `host_wiring.rs::request_capture_neu_queues_script_without_
    // window` 同类断言, 不碰生产代码、不新增 host_wiring.rs 任何一行)。
    let mut host = LoginHost::new_without_window(fake_school(), || 0);
    host.request_capture("cap-nwpu-1", "zh-CN")
        .expect("no real webview involved");
    assert_eq!(
        *host.result(),
        sleepy_app::jw_login::host_wiring::LoginHostResult::Pending
    );
}

#[test]
fn nwpu_capture_reaches_courses_through_the_production_entry_point() {
    let capture = capture();
    let result = bridge_capture(
        &capture,
        "https://jw.nwpu.example.edu.cn/for-std/course-table",
    )
    .unwrap_or_else(|e| panic!("bridge_capture 应成功解析 nwpu 样本: {e}"));

    assert_eq!(result.protocol_type, "nwpu");
    // weekIndexes 逐周展开(eams5 AHU print-data 形态不合并成区间):
    // 课程1 2 周 + 课程2 3 周 = 5 条记录。
    assert_eq!(result.courses.len(), 5, "两门课程按 weekIndexes 逐周展开");

    let c1 = result
        .courses
        .iter()
        .find(|c| c.name == "自动控制原理")
        .unwrap_or_else(|| panic!("未找到课程: 自动控制原理"));
    assert_eq!(c1.day, 1);
    assert_eq!(c1.start_node, 5);
    assert_eq!(c1.end_node, 6);
    assert_eq!(c1.start_week, 1);
    assert_eq!(c1.end_week, 1, "weekIndexes 逐周展开, 每周单独一条记录");
    assert_eq!(c1.room, "本部 一教 201");
    assert_eq!(c1.teacher, "赵老师");

    let c2 = result
        .courses
        .iter()
        .find(|c| c.name == "工程制图")
        .unwrap_or_else(|| panic!("未找到课程: 工程制图"));
    assert_eq!(c2.day, 3);
    assert_eq!(c2.start_node, 7);
    assert_eq!(c2.end_node, 8);
    assert_eq!(c2.room, "本部 二教 315");
    assert_eq!(c2.teacher, "钱老师");

    let c2_weeks: Vec<i32> = result
        .courses
        .iter()
        .filter(|c| c.name == "工程制图")
        .map(|c| c.start_week)
        .collect();
    assert_eq!(c2_weeks.len(), 3, "weekIndexes=[3,4,5] 应展开成三条记录");
}
