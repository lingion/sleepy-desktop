//! sg_asset 真实清单学校 → 装配脚本 → 合成回包 → 生产解析入口端到端。
//!
//! 总台账 jw-sg-asset-wire 批次一验收: 用内嵌 manifest 里真实存在的
//! 「三峡大学」(CTGU, 单候选, assets/third_party/shiguang/manifest.json
//! 逐字节原文)跑 `sg_bridge::entries`/`restore_choice`/`bridge_js` 装配,
//! 断言脚本确实把 shim 与该校 vendor 原文拼到了一起; 再构造一条
//! `JwSgAssetParser`(sg_asset.rs)合同形状的合成回包(字段名
//! name/day/startSection/endSection/weeks/teacher/position, 对位
//! shiguang-bridge.d.ts 课程条目), 走生产解析入口
//! `sleepy_jw::parsers::sg_asset::generate`, 断言课程名称、星期、节次、
//! 周次四项都落到了 `Course` 上。

use std::fs;

use sleepy_jw::parsers::sg_bridge;

fn asset_root() -> String {
    format!("{}/assets/third_party", env!("CARGO_MANIFEST_DIR"))
}

/// 测试时读资产走 fs(与 `parsers_secondary_sg_asset_vendor.rs` 同一惯例),
/// 不依赖 `build.rs` 生成的编译期内嵌表(那张表供生产二进制使用,
/// 两者内容逐字节相同, 均来自同一份 `assets/third_party/shiguang/`)。
fn read_asset(path: &str) -> Option<String> {
    let suffix = path.strip_prefix("third_party/")?;
    fs::read_to_string(format!("{}/{suffix}", asset_root())).ok()
}

#[test]
fn ctgu_has_exactly_one_candidate_adapter() {
    let candidates = sg_bridge::entries("test", "三峡大学", &read_asset);
    assert_eq!(candidates.len(), 1, "CTGU manifest 条目应恰好一个适配器");
    assert_eq!(candidates[0].adapter_id, "CTGU");
}

#[test]
fn restore_choice_with_blank_saved_id_auto_selects_single_candidate() {
    let candidates = sg_bridge::entries("test", "三峡大学", &read_asset);
    let selected = sg_bridge::restore_choice(&candidates, "");
    assert_eq!(selected, Some(&candidates[0]));
}

#[test]
fn bridge_js_assembles_shim_plus_real_vendor_script() {
    let candidates = sg_bridge::entries("test", "三峡大学", &read_asset);
    let selected = sg_bridge::restore_choice(&candidates, "").cloned();
    let js = sg_bridge::bridge_js(
        "test",
        "三峡大学",
        "cap-ctgu-1",
        selected.as_ref(),
        &read_asset,
    )
    .expect("CTGU 单候选应能装配出完整脚本");
    // 装配式: SHIM + install + vendorJs + finish(mod.rs assemble_bridge_js)。
    assert!(js.contains("window.SleepySgShim"), "装配脚本须含桥接 shim");
    assert!(
        js.contains("SleepySgShim.install(\"cap-ctgu-1\")"),
        "装配脚本须按 sessionId 调用 install"
    );
    assert!(
        js.contains("SleepySgShim.finish();"),
        "装配脚本须以 finish 收尾"
    );
    let vendor_js = read_asset("third_party/shiguang/js/CTGU/ctgu.js").unwrap();
    assert!(
        js.contains(vendor_js.trim()),
        "装配脚本须原样包含三峡大学 vendor 原文, 不做任何改写"
    );
}

#[test]
fn synthetic_envelope_through_generate_reports_name_day_sections_and_weeks() {
    // 对位 JwSgAssetBridge 的 shim: saveImportedCourses 的课程数组经
    // sgConfig 信封包成 {"sleepySgAsset":true,"coursesJson":[...]}, 唯一
    // 解码落点是本模块 generate()。
    let envelope = r#"{
        "sleepySgAsset": true,
        "coursesJson": [
            {
                "name": "高等数学",
                "day": 3,
                "startSection": 1,
                "endSection": 2,
                "weeks": [1, 2, 3, 4, 5],
                "teacher": "张老师",
                "position": "教1-101"
            }
        ]
    }"#;

    let courses = sleepy_jw::parsers::sg_asset::generate(envelope);
    assert_eq!(courses.len(), 1, "合成回包应解出恰好一门课");
    let course = &courses[0];
    assert_eq!(course.name, "高等数学");
    assert_eq!(course.day, 3, "星期三(day=3)须原样落到 Course.day");
    assert_eq!(course.start_node, 1);
    assert_eq!(course.end_node, 2);
    assert_eq!(course.start_week, 1);
    assert_eq!(course.end_week, 5);
    assert_eq!(
        course.course_type, 0,
        "1..5 连续周须判定为每周(course_type=0)"
    );
    assert_eq!(course.teacher, "张老师");
    assert_eq!(course.room, "教1-101");
}
