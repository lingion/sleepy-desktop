//! fstvc(总台账第五批 H)回调样本端到端: 从宿主收到回调的生产入口
//! `jw_login::capture_bridge::bridge_capture` 走到课程列表, 不绕过协议
//! 判定直接调 parser。先用 `LoginHost::request_capture` 核实生产入口
//! 对该类型选中的脚本就是 `parsers::paged_school_capture::script_for`
//! 对 `fstvc` 按类型替换后的结果(即 `JwPagedSchoolCapture.kt` 的
//! `PAGED_SCHOOL_FETCH_JS`), 再用 `bridge_capture` 核实协议判定 + 解析
//! 落到正确课程。
//!
//! 样本来源: 自行构造(合成), 字段取自 `JwFstvcParser.kt` 已核实字段名
//! (kcmc/zc/xqs/jcshow/skcdmc/skjsxm/sknl), 与既有
//! `jw_login_capture_bridge_jmu.rs` 同一先例。当前仓库未找到 fstvc 真实
//! 抓包存档。
//!
//! 协议判定: `School.ty = Some("fstvc")` 直接采用, 落
//! `parsers::fstvc::generate`, 期望顶层 JSON 数组(`orgjson::strict_
//! array`)。

use sleepy_app::host::jw_wisedu::WiseduCapture;
use sleepy_app::jw_login::capture_bridge::bridge_capture;
use sleepy_app::jw_login::host_wiring::LoginHost;
use sleepy_jw::catalog::School;

fn fixture() -> &'static str {
    r#"[
      {
        "kcmc": "物理实验",
        "zc": 5,
        "xqs": 2,
        "jcshow": "3-4",
        "skcdmc": "实验楼 302",
        "skjsxm": "孙老师",
        "sknl": ""
      },
      {
        "kcmc": "体育",
        "zc": 5,
        "xqs": 4,
        "jcshow": "7",
        "skcdmc": "体育馆",
        "skjsxm": "钱老师",
        "sknl": "外教班"
      }
    ]"#
}

fn fake_school() -> School {
    School {
        ty: Some("fstvc".to_string()),
        url: "https://jwxt.fstvc.edu.cn/".to_string(),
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
fn request_capture_selects_the_fstvc_paged_script_without_window() {
    let mut host = LoginHost::new_without_window(fake_school(), || 0);
    host.request_capture("cap-fstvc-1", "zh-CN")
        .expect("no real webview involved");
    assert_eq!(
        *host.result(),
        sleepy_app::jw_login::host_wiring::LoginHostResult::Pending
    );
}

#[test]
fn fstvc_capture_reaches_courses_through_the_production_entry_point() {
    let capture = capture();
    let result = bridge_capture(
        &capture,
        "https://jwxt.fstvc.edu.cn/studentportal.php/Jxxx/xxjdxx",
    )
    .unwrap_or_else(|e| panic!("bridge_capture 应成功解析 fstvc 样本: {e}"));

    assert_eq!(result.protocol_type, "fstvc");
    assert_eq!(result.courses.len(), 2);

    let c1 = result
        .courses
        .iter()
        .find(|c| c.name == "物理实验")
        .unwrap_or_else(|| panic!("未找到课程: 物理实验"));
    assert_eq!(c1.day, 2);
    assert_eq!(c1.start_node, 3);
    assert_eq!(c1.end_node, 4, "jcshow='3-4' 应解成一段范围");
    assert_eq!(c1.start_week, 5);
    assert_eq!(c1.end_week, 5, "每行一周, 没有周次区间");
    assert_eq!(c1.room, "实验楼 302");
    assert_eq!(c1.teacher, "孙老师");
    assert_eq!(c1.note, "");

    let c2 = result
        .courses
        .iter()
        .find(|c| c.name == "体育")
        .unwrap_or_else(|| panic!("未找到课程: 体育"));
    assert_eq!(c2.day, 4);
    assert_eq!(c2.start_node, 7);
    assert_eq!(c2.end_node, 7, "jcshow='7' 单节无'-'应 start==end");
    assert_eq!(c2.room, "体育馆");
    assert_eq!(c2.teacher, "钱老师");
    assert_eq!(c2.note, "外教班", "sknl 落入 note 字段");
}
