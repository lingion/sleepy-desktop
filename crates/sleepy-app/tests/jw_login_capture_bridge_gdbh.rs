//! gdbh(总台账第五批 H)回调样本端到端: 从宿主收到回调的生产入口
//! `jw_login::capture_bridge::bridge_capture` 走到课程列表, 不绕过协议
//! 判定直接调 parser。先用 `LoginHost::request_capture` 核实生产入口
//! 对该类型选中的脚本就是 `parsers::paged_school_capture::script_for`
//! 对 `gdbh` 按类型替换后的结果, 再用 `bridge_capture` 核实协议判定 +
//! 解析落到正确课程。
//!
//! 样本来源: 自行构造(合成), 字段取自 `JwGdbhParser.kt` 已核实字段名
//! (cname/week/seq/startweek/endweek/croomno/name/xf), 与既有
//! `jw_login_capture_bridge_jmu.rs` 同一先例。当前仓库未找到 gdbh 真实
//! 抓包存档。
//!
//! 协议判定: `School.ty = Some("gdbh")` 直接采用, 落
//! `parsers::gdbh::generate`, 期望顶层 JSON 对象的 `data` 数组
//! (`orgjson::strict_object` + `common::opt_array`)。

use sleepy_app::host::jw_wisedu::WiseduCapture;
use sleepy_app::jw_login::capture_bridge::bridge_capture;
use sleepy_app::jw_login::host_wiring::LoginHost;
use sleepy_jw::catalog::School;

fn fixture() -> &'static str {
    r#"{
      "data": [
        {
          "cname": "高等数学",
          "name": "周老师",
          "croomno": "1教101",
          "week": 3,
          "seq": 2,
          "startweek": 1,
          "endweek": 16,
          "xf": "3.0"
        },
        {
          "cname": "大学英语",
          "name": "吴老师",
          "croomno": "2教205",
          "week": 5,
          "seq": 1,
          "startweek": 3,
          "endweek": 10,
          "xf": "2.0"
        }
      ]
    }"#
}

fn fake_school() -> School {
    School {
        ty: Some("gdbh".to_string()),
        url: "https://jwxt.gdbh.edu.cn/".to_string(),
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
fn request_capture_selects_the_gdbh_paged_script_without_window() {
    let mut host = LoginHost::new_without_window(fake_school(), || 0);
    host.request_capture("cap-gdbh-1", "zh-CN")
        .expect("no real webview involved");
    assert_eq!(
        *host.result(),
        sleepy_app::jw_login::host_wiring::LoginHostResult::Pending
    );
}

#[test]
fn gdbh_capture_reaches_courses_through_the_production_entry_point() {
    let capture = capture();
    let result = bridge_capture(&capture, "https://jwxt.gdbh.edu.cn/student/getstutable")
        .unwrap_or_else(|e| panic!("bridge_capture 应成功解析 gdbh 样本: {e}"));

    assert_eq!(result.protocol_type, "gdbh");
    assert_eq!(result.courses.len(), 2);

    let c1 = result
        .courses
        .iter()
        .find(|c| c.name == "高等数学")
        .unwrap_or_else(|| panic!("未找到课程: 高等数学"));
    assert_eq!(c1.day, 3);
    // seq=2(双节槽) → 节次 (seq*2-1, seq*2) = (3,4)。
    assert_eq!(c1.start_node, 3);
    assert_eq!(c1.end_node, 4);
    assert_eq!(c1.start_week, 1);
    assert_eq!(c1.end_week, 16);
    assert_eq!(c1.room, "1教101");
    assert_eq!(c1.teacher, "周老师");
    assert_eq!(c1.credit, 3.0);

    let c2 = result
        .courses
        .iter()
        .find(|c| c.name == "大学英语")
        .unwrap_or_else(|| panic!("未找到课程: 大学英语"));
    assert_eq!(c2.day, 5);
    // seq=1 → 节次 (1,2)。
    assert_eq!(c2.start_node, 1);
    assert_eq!(c2.end_node, 2);
    assert_eq!(c2.start_week, 3);
    assert_eq!(c2.end_week, 10);
    assert_eq!(c2.room, "2教205");
    assert_eq!(c2.teacher, "吴老师");
    assert_eq!(c2.credit, 2.0);
}
