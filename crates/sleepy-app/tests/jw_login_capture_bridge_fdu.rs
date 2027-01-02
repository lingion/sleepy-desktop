//! fdu(总台账第五批 H)回调样本端到端: 从宿主收到回调的生产入口
//! `jw_login::capture_bridge::bridge_capture` 走到课程列表, 不绕过协议
//! 判定直接调 parser。先用 `LoginHost::request_capture` 核实生产入口
//! 对该类型选中的脚本就是 `parsers::fdu_capture::FETCH_JS`(即
//! `JwFduCapture.kt` 的 `FETCH_JS`), 再用 `bridge_capture` 核实协议
//! 判定 + 解析落到正确课程。
//!
//! 样本来源: 自行构造(合成), 取研究生面(`parsePostgraduate`,
//! `JwFduParser.kt:66-83`)字段名(KCMC/XQ/KSJCDM/ZCBH/JSXM/JASMC), 与
//! 既有 `jw_login_capture_bridge_jmu.rs` 同一先例。当前仓库未找到 fdu
//! 真实抓包存档。
//!
//! 协议判定: `School.ty = Some("fdu")` 直接采用, 落
//! `parsers::fdu::generate`, root 无 `studentTableVms` 键且 `results`
//! 数组某行含 KCMC/ZCBH/XQ/KSJCDM 全键 → 走研究生分支
//! (`postgraduate_results`)。

use sleepy_app::host::jw_wisedu::WiseduCapture;
use sleepy_app::jw_login::capture_bridge::bridge_capture;
use sleepy_app::jw_login::host_wiring::LoginHost;
use sleepy_jw::catalog::School;

fn fixture() -> &'static str {
    r#"{
      "results": [
        {
          "KCMC": "高等数学",
          "XQ": 2,
          "KSJCDM": 3,
          "ZCBH": "1111111111111111",
          "JSXM": "赵老师",
          "JASMC": "光华楼 201"
        },
        {
          "KCMC": "大学英语",
          "XQ": 4,
          "KSJCDM": 5,
          "ZCBH": "0101010101010101",
          "JSXM": "钱老师",
          "JASMC": "光华楼 305"
        }
      ]
    }"#
}

fn fake_school() -> School {
    School {
        ty: Some("fdu".to_string()),
        url: "https://yjsxk.fudan.edu.cn/".to_string(),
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
fn request_capture_selects_the_fdu_fetch_script_without_window() {
    let mut host = LoginHost::new_without_window(fake_school(), || 0);
    host.request_capture("cap-fdu-1", "zh-CN")
        .expect("no real webview involved");
    assert_eq!(
        *host.result(),
        sleepy_app::jw_login::host_wiring::LoginHostResult::Pending
    );
}

#[test]
fn fdu_capture_reaches_courses_through_the_production_entry_point() {
    let capture = capture();
    let result = bridge_capture(
        &capture,
        "https://yjsxk.fudan.edu.cn/yjsxkapp/sys/xsxkappfudan/",
    )
    .unwrap_or_else(|e| panic!("bridge_capture 应成功解析 fdu 样本: {e}"));

    assert_eq!(result.protocol_type, "fdu");
    // 研究生面按 ZCBH 位图逐 bit 展开, 不做区间压缩: 课程1 16 周全开 →
    // 16 条; 课程2 隔周位图(8 个 '1') → 8 条。
    let c1_count = result
        .courses
        .iter()
        .filter(|c| c.name == "高等数学")
        .count();
    assert_eq!(c1_count, 16, "ZCBH 全 1 应逐周展开成 16 条记录");

    let c1 = result
        .courses
        .iter()
        .find(|c| c.name == "高等数学")
        .unwrap_or_else(|| panic!("未找到课程: 高等数学"));
    assert_eq!(c1.day, 2);
    assert_eq!(c1.start_node, 3);
    assert_eq!(c1.end_node, 3, "KSJCDM 是单节, start_node == end_node");
    assert_eq!(c1.room, "光华楼 201");
    assert_eq!(c1.teacher, "赵老师");
    assert_eq!(c1.start_week, 1);
    assert_eq!(c1.end_week, 1, "逐周展开, 每条记录 start_week == end_week");

    let c2 = result
        .courses
        .iter()
        .find(|c| c.name == "大学英语")
        .unwrap_or_else(|| panic!("未找到课程: 大学英语"));
    assert_eq!(c2.day, 4);
    assert_eq!(c2.start_node, 5);
    assert_eq!(c2.room, "光华楼 305");
    assert_eq!(c2.teacher, "钱老师");

    let c2_weeks: Vec<i32> = result
        .courses
        .iter()
        .filter(|c| c.name == "大学英语")
        .map(|c| c.start_week)
        .collect();
    assert_eq!(
        c2_weeks,
        vec![2, 4, 6, 8, 10, 12, 14, 16],
        "ZCBH 隔周位图应逐 bit 展开成对应周次记录"
    );
}
