//! 超星综合教务 `onWiseduResult` 回调样本证明:
//! 从宿主生产入口 `jw_login::capture_bridge::bridge_capture`(对位安卓
//! `JwImportActivity.kt:1118-1152` `onHtmlCaptured`)喂入一份该协议回调
//! 格式的样本, 断言(a)按学校类型(`school.ty = "chaoxing"`)直派选中了
//! `chaoxing` 协议而非按内容特征误判, (b)解析真正落到了课程, 课程名/
//! 星期/节次/周次与既有 `parsers_chaoxing.rs` 字节级断言的已知值一致。
//!
//! 样本来源: `tests/fixtures/android/jw/fixtures/chaoxing/jlbtc-grdb.json`,
//! 取自安卓 b356e2349 `app/src/test/resources/jw/fixtures/chaoxing/
//! jlbtc-grdb.json`(真实夹具, 非本批构造), 内容即超星
//! `queryKbForGrdb`/`getZclistByXnxq` 的采集包字段, 与 `CHAOXING_FETCH_JS`
//! `finish(payload)` 回调经 `window.__sleepyBridge.onWiseduResult` 传给
//! 宿主、宿主落到 `WiseduCapture.data` 的字符串形状一致(chaoxing 分支
//! 消费的是该 JSON 原文本身, 不是 HTML)。

use sleepy_app::host::jw_wisedu::WiseduCapture;
use sleepy_app::jw_login::capture_bridge::bridge_capture;
use sleepy_jw::catalog::School;

fn chaoxing_sample_json() -> String {
    let path = format!(
        "{}/../../tests/fixtures/android/jw/fixtures/chaoxing/jlbtc-grdb.json",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("样本 {path}: {e}"))
}

fn capture_with_school_type(data: String) -> WiseduCapture {
    WiseduCapture {
        data,
        school: School {
            ty: Some("chaoxing".to_string()),
            url: "https://jw.jlbtc.edu.cn/".to_string(),
            ..School::default()
        },
        periods: Vec::new(),
        start_date: String::new(),
        snackbars: Vec::new(),
    }
}

#[test]
fn chaoxing_callback_sample_dispatches_chaoxing_parser_and_reaches_courses() {
    let capture = capture_with_school_type(chaoxing_sample_json());
    // 导航到的当前 URL 既不含任何 chaoxing 内容特征关键字也不是分享链接,
    // 如果学校类型没有被优先直派(退化成按内容判定), 这个样本在只有
    // `school.ty` 没有 URL 特征时会被判到别的协议或判无课表——这正是
    // 验证"有类型时按类型直派"的目的。
    let parsed = bridge_capture(&capture, "https://portal.jlbtc.edu.cn/sso/landing")
        .expect("chaoxing 样本应成功解析为课表, 不应因内容判定误判而失败");

    assert_eq!(
        parsed.protocol_type, "chaoxing",
        "应按 school.ty 直派选中 chaoxing 解析器, 而不是内容特征误判的结果"
    );
    assert_eq!(parsed.courses.len(), 11, "jlbtc 样本应合并出 11 门课");

    let c = parsed
        .courses
        .iter()
        .find(|c| c.name == "算法设计与分析" && c.day == 1 && c.start_node == 1)
        .expect("应解出周一第1节起的算法设计与分析");
    assert_eq!(c.end_node, 2, "应与第2节合并为连续块");
    assert_eq!((c.start_week, c.end_week), (1, 12), "应解出周次 1-12");
    assert_eq!(c.course_type, 0, "应为每周课, 非单双周");
    assert_eq!(c.teacher, "王锐");
    assert_eq!(c.room, "三教337");
}

#[test]
fn chaoxing_callback_sample_without_school_type_also_reaches_content_detection_path() {
    // 对照组: 不给 school.ty, 走 resolve_protocol_type 的第二分支
    // detect_protocol(html, url)。这份真实夹具的 `_comment` 字段本身
    // 带有"超星综合教务"字样, 命中 detect_protocol_from_html 的内容
    // 特征表, 因此即使没有类型也能判到 chaoxing——如实记录这一具体
    // 样本的实测结果, 不代表所有裸 JSON 载荷都能被内容判定命中(大多数
    // 生产回调不会在数据里带"超星综合教务"这几个字, 真实场景仍依赖
    // school.ty 直派, 这正是本文件第一个测试要锁的行为)。
    let mut capture = capture_with_school_type(chaoxing_sample_json());
    capture.school.ty = None;
    let parsed = bridge_capture(&capture, "https://portal.jlbtc.edu.cn/sso/landing")
        .expect("本样本的 _comment 字段带有内容特征标记, 应仍可判到 chaoxing");
    assert_eq!(parsed.protocol_type, "chaoxing");
    assert_eq!(parsed.courses.len(), 11);
}
