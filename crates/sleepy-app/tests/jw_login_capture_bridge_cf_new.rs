//! cf_new(新青果 NTSS)回调样本端到端: 从宿主收到回调的生产入口
//! `jw_login::capture_bridge::bridge_capture`(断点 D, b356e2349
//! `JwImportActivity.kt:1118-1152` `onHtmlCaptured` 直译)走到课程列表,
//! 不绕过协议判定直接调 parser。
//!
//! 样本来源: `tests/fixtures/android/jw_fixtures/cf-new/ntss_mixed.synthetic.json`,
//! 取自安卓 `JwCfNewParserTest.kt`(`fixture()` 同一资源文件名
//! `jw_fixtures/cf-new/ntss_mixed.synthetic.json`); 安卓原仓库该文件头部
//! 注释已自述"原采集包未归档, 当前用合成响应验证"——样本本身是安卓侧的
//! 合成样本, 非自行构造, 此处原样复用同一份 JSON 字节。

use sleepy_app::host::jw_wisedu::WiseduCapture;
use sleepy_app::jw_login::capture_bridge::bridge_capture;
use sleepy_jw::catalog::School;

fn fixture() -> String {
    let full = format!(
        "{}/../../tests/fixtures/android/jw_fixtures/cf-new/ntss_mixed.synthetic.json",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&full).unwrap_or_else(|e| panic!("fixture {full}: {e}"))
}

fn cf_new_capture() -> WiseduCapture {
    WiseduCapture {
        data: fixture(),
        school: School {
            ty: Some("cf_new".to_string()),
            ..School::default()
        },
        periods: Vec::new(),
        start_date: String::new(),
        snackbars: Vec::new(),
    }
}

#[test]
fn cf_new_capture_reaches_courses_through_the_production_entry_point() {
    let capture = cf_new_capture();
    let result = bridge_capture(
        &capture,
        "https://jw.jxutcm.edu.cn/new/student/xsgrkb/week.page",
    )
    .unwrap_or_else(|e| panic!("bridge_capture 应成功解析 cf_new 样本: {e}"));

    assert_eq!(result.protocol_type, "cf_new");

    // 高等数学: xq=1(星期一) ps=01 pe=02(第1-2节), zc 行自身 1/2/3 → 周1-3。
    let math = result
        .courses
        .iter()
        .find(|c| c.name == "高等数学")
        .unwrap_or_else(|| panic!("未找到课程: 高等数学"));
    assert_eq!(math.day, 1, "高等数学应为星期一");
    assert_eq!(math.start_node, 1, "高等数学应从第1节开始");
    assert_eq!(math.end_node, 2, "高等数学应到第2节结束");
    assert_eq!(math.start_week, 1, "高等数学起始周应为1");
    assert_eq!(math.end_week, 3, "高等数学结束周应为3");

    // 逐周回退: zc 为空的行回退到所在请求 bucket 的周(week=4), xq=5(星期五)。
    let fallback = result
        .courses
        .iter()
        .find(|c| c.name == "逐周回退")
        .unwrap_or_else(|| panic!("未找到课程: 逐周回退"));
    assert_eq!(fallback.day, 5, "逐周回退应为星期五");
    assert_eq!(fallback.start_week, 4, "逐周回退应回退到请求桶周次4");
    assert_eq!(fallback.end_week, 4);
    assert_eq!(fallback.start_node, 4);

    // 体育: jxcdmc 空且 bapjxcd='1' → 不用场地标记; xq=3(星期三)。
    let sport = result
        .courses
        .iter()
        .find(|c| c.name == "体育")
        .unwrap_or_else(|| panic!("未找到课程: 体育"));
    assert_eq!(sport.day, 3);
    assert_eq!(sport.room, "不用场地");

    // 非法输入行(空课名/非法星期/无法反推节点)不得混入课程列表。
    assert!(result
        .courses
        .iter()
        .all(|c| !["", "非法星期", "无时间映射"].contains(&c.name.as_str())));
}
