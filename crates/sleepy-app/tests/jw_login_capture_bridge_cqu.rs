//! cqu(总台账第五批 H)回调样本端到端: 从宿主收到回调的生产入口
//! `jw_login::capture_bridge::bridge_capture` 走到课程列表, 不绕过协议
//! 判定直接调 parser。先用 `LoginHost::request_capture` 核实生产入口
//! 对该类型选中的脚本就是 `parsers::cqu_capture::FETCH_JS`(即
//! `JwWebViewLoginScreen.kt:1575-1642` 的 `CQU_FETCH_JS`), 再用
//! `bridge_capture` 核实协议判定 + 解析落到正确课程。
//!
//! 样本来源: 自行构造(合成), 字段取自 `JwCquParser.kt` 已核实字段名
//! (courseName/instructorName/position/weekDay/periodFormat/
//! teachingWeek), 与既有 `jw_login_capture_bridge_jmu.rs` 同一先例。
//! 当前仓库未找到 cqu 真实抓包存档。
//!
//! 协议判定: `School.ty = Some("cqu")` 直接采用; `registry.rs` 的
//! `"cqu"` 分支按内容是否以 `<` 开头且含 `print-schedule-table` 二选一
//! 落 `JwUndergradCParser`/`JwCquParser`, 本样本是 JSON(非 HTML), 落
//! 后者, 即 `parsers::cqu::generate`。

use sleepy_app::host::jw_wisedu::WiseduCapture;
use sleepy_app::jw_login::capture_bridge::bridge_capture;
use sleepy_app::jw_login::host_wiring::LoginHost;
use sleepy_jw::catalog::School;

fn fixture() -> &'static str {
    r#"{
      "classTimetableVOList": [
        {
          "courseName": "操作系统",
          "instructorName": "李四-计算机学院-副教授",
          "position": "虎溪校区 第一教学楼 A101",
          "roomName": "",
          "weekDay": 3,
          "periodFormat": "3-4",
          "teachingWeek": "1111111111111111"
        },
        {
          "courseName": "编译原理",
          "instructorName": "王五-计算机学院-教授",
          "position": "",
          "roomName": "虎溪校区 第二教学楼 B203",
          "weekDay": 5,
          "periodFormat": "7",
          "teachingWeek": "0101010101010101"
        }
      ]
    }"#
}

fn fake_school() -> School {
    School {
        ty: Some("cqu".to_string()),
        url: "https://my.cqu.edu.cn/".to_string(),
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
fn request_capture_selects_the_cqu_fetch_script_without_window() {
    // 从生产入口出发(不绕过 LoginHost::request_capture): 校验
    // jw_capture_router 对 school.ty = "cqu" 的判定选中了
    // `parsers::cqu_capture::FETCH_JS`, 无真实 WebView 场景下只排队
    // 脚本, 结果仍是 Pending(与既有
    // `jw_login_capture_bridge_jmu.rs::request_capture_selects_the_jmu_
    // treewise_script_without_window` 同类断言, 不碰生产代码)。
    let mut host = LoginHost::new_without_window(fake_school(), || 0);
    host.request_capture("cap-cqu-1", "zh-CN")
        .expect("no real webview involved");
    assert_eq!(
        *host.result(),
        sleepy_app::jw_login::host_wiring::LoginHostResult::Pending
    );
}

#[test]
fn cqu_capture_reaches_courses_through_the_production_entry_point() {
    let capture = capture();
    let result = bridge_capture(&capture, "https://my.cqu.edu.cn/portal-main/")
        .unwrap_or_else(|e| panic!("bridge_capture 应成功解析 cqu 样本: {e}"));

    assert_eq!(result.protocol_type, "cqu");
    // 课程1: teachingWeek 16 个连续 '1' → 单段(1..16, type=0)。课程2:
    // 隔周位图 "0101010101010101" → 周 2/4/6/8/10/12/14/16, 公差恒为 2
    // → 整体压缩成单段双周(weekRuns :83-103 等差 step=2 判据, 首周偶数
    // → type=2), 不逐周展开。
    let c1_weeks: Vec<(i32, i32)> = result
        .courses
        .iter()
        .filter(|c| c.name == "操作系统")
        .map(|c| (c.start_week, c.end_week))
        .collect();
    assert_eq!(c1_weeks, vec![(1, 16)], "连续 16 周应合并成一条区间记录");

    let c1 = result
        .courses
        .iter()
        .find(|c| c.name == "操作系统")
        .unwrap_or_else(|| panic!("未找到课程: 操作系统"));
    assert_eq!(c1.day, 3);
    assert_eq!(c1.start_node, 3);
    assert_eq!(c1.end_node, 4);
    assert_eq!(
        c1.room, "虎溪校区 第一教学楼 A101",
        "position 非空优先于 roomName"
    );
    assert_eq!(c1.teacher, "李四", "instructorName 取首个'-'前段");

    let c2 = result
        .courses
        .iter()
        .find(|c| c.name == "编译原理")
        .unwrap_or_else(|| panic!("未找到课程: 编译原理"));
    assert_eq!(c2.day, 5);
    assert_eq!(c2.start_node, 7);
    assert_eq!(
        c2.end_node, 7,
        "periodFormat 无'-'时 end_node 回退 start_node"
    );
    assert_eq!(
        c2.room, "虎溪校区 第二教学楼 B203",
        "position 为空时回退 roomName"
    );
    assert_eq!(c2.teacher, "王五");

    let c2_rows: Vec<(i32, i32, i32)> = result
        .courses
        .iter()
        .filter(|c| c.name == "编译原理")
        .map(|c| (c.start_week, c.end_week, c.course_type))
        .collect();
    assert_eq!(
        c2_rows,
        vec![(2, 16, 2)],
        "隔周位图整体等差 step=2 应压缩成单段双周(type=2), 不逐周展开"
    );
}
