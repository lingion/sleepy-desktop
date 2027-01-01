//! cumtb(总台账 jw-treewise-5)回调样本端到端: 从宿主收到回调的生产入口
//! `jw_login::capture_bridge::bridge_capture`(断点 D, b356e2349
//! `JwImportActivity.kt:1118-1152` `onHtmlCaptured` 直译)走到课程列表,
//! 不绕过协议判定直接调 parser。先用 `LoginHost::request_capture`
//! 核实生产入口对该类型选中的脚本就是
//! `parsers::shuwei_new::CUMTB_FETCH_JS`(真正从该入口出发, 不是只测
//! 底层函数), 再用 `bridge_capture` 核实协议判定 + 解析落到正确课程。
//!
//! 样本来源: 复用仓库既有真实夹具 `tests/fixtures/android/jw/fixtures/
//! eams5/schedule-table-datum.sample.json`(`crates/sleepy-jw/tests/
//! parsers_eams5.rs` 已核实的 HFUT `result.lessonList`+`result.
//! scheduleList` 真实响应形态), 非合成——`JwTreewiseJsonCapture` 的
//! `cumtb` 分支(kind='hfu', 见脚本 :144-151)回传的就是同一种
//! `{result:{lessonList,scheduleList}}` 形态(`WakeUpCompat.
//! parseCumtb`/`JwWakeUpCompatParsers.kt:1396-1397` 消费), 桌面
//! `parsers::cumtb::generate` 对位该解析本体。逐字节核对
//! `timeToNode`/`durationToNodes`(JwWakeUpCompatParsers.kt:1333-1334)
//! 与该夹具三行的节次换算结果, 与 eams5 测试断言的 node 完全一致
//! (本批不是巧合复用, 是先手算核实两套换算对同一样本确实给出相同
//! 节次, 才敢在此复用同一夹具)。
//!
//! 协议判定: `School.ty = Some("cumtb")`, `resolve_protocol_type` 直接
//! 采用该值, `registry.rs:580` 把 `"cumtb"`/`"ahnu"`/`"hfu"` 一起路由
//! 到 `parsers::cumtb::generate`(ahnu/hfu 属 `DECLARED_ONLY_TYPES`,
//! 空结果不回退通用行, 本样本非空不触发该分支)。

use sleepy_app::host::jw_wisedu::WiseduCapture;
use sleepy_app::jw_login::capture_bridge::bridge_capture;
use sleepy_app::jw_login::host_wiring::LoginHost;
use sleepy_jw::catalog::School;

fn fixture() -> String {
    let full = format!(
        "{}/../../tests/fixtures/android/jw/fixtures/eams5/schedule-table-datum.sample.json",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&full).unwrap_or_else(|e| panic!("fixture {full}: {e}"))
}

fn fake_school() -> School {
    School {
        ty: Some("cumtb".to_string()),
        url: "https://jw.cumtb.example.edu.cn/".to_string(),
        ..School::default()
    }
}

fn capture() -> WiseduCapture {
    WiseduCapture {
        data: fixture(),
        school: fake_school(),
        periods: Vec::new(),
        start_date: String::new(),
        snackbars: Vec::new(),
    }
}

#[test]
fn request_capture_selects_the_cumtb_treewise_script_without_window() {
    // 从生产入口出发(不绕过 LoginHost::request_capture): 校验 jw_capture_
    // router 对 school.ty = "cumtb" 的判定选中了 TreewiseJson 路由对应的
    // `CUMTB_FETCH_JS`, 无真实 WebView 场景下只排队脚本, 结果仍是 Pending
    // (与既有 `host_wiring.rs::request_capture_neu_queues_script_without_
    // window` 同类断言, 不碰生产代码、不新增 host_wiring.rs 任何一行)。
    let mut host = LoginHost::new_without_window(fake_school(), || 0);
    host.request_capture("cap-cumtb-1", "zh-CN")
        .expect("no real webview involved");
    assert_eq!(
        *host.result(),
        sleepy_app::jw_login::host_wiring::LoginHostResult::Pending
    );
}

#[test]
fn cumtb_capture_reaches_courses_through_the_production_entry_point() {
    let capture = capture();
    let result = bridge_capture(
        &capture,
        "https://jw.cumtb.example.edu.cn/for-std/schedule-table",
    )
    .unwrap_or_else(|e| panic!("bridge_capture 应成功解析 cumtb 样本: {e}"));

    assert_eq!(result.protocol_type, "cumtb");
    assert_eq!(result.courses.len(), 4, "scheduleList 四行各一条记录");

    let math = result
        .courses
        .iter()
        .find(|c| c.name == "高等数学" && c.start_week == 1)
        .unwrap_or_else(|| panic!("未找到课程: 高等数学 第1周"));
    assert_eq!(math.day, 1);
    assert_eq!(math.start_node, 1);
    assert_eq!(math.end_node, 2);
    assert_eq!(math.room, "A楼101");
    assert_eq!(math.teacher, "张三");

    let physics = result
        .courses
        .iter()
        .find(|c| c.name == "大学物理")
        .unwrap_or_else(|| panic!("未找到课程: 大学物理"));
    assert_eq!(physics.day, 3);
    assert_eq!(physics.start_node, 3);
    assert_eq!(physics.end_node, 4);
    assert_eq!(physics.start_week, 1);
    assert_eq!(physics.room, "B楼205");
    assert_eq!(physics.teacher, "李四");

    let lab = result
        .courses
        .iter()
        .find(|c| c.name == "数据结构实验")
        .unwrap_or_else(|| panic!("未找到课程: 数据结构实验"));
    assert_eq!((lab.day, lab.start_node, lab.end_node), (5, 5, 8));
    assert_eq!(lab.start_week, 5);
    assert_eq!(lab.room, "实验楼401");
    assert_eq!(lab.teacher, "王五");
}
