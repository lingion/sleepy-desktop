//! shuwei_new(树维新版教务, 总台账 jw-shuwei-new)回调样本端到端: 从宿主
//! 收到回调的生产入口 `jw_login::capture_bridge::bridge_capture`(断点 D,
//! b356e2349 `JwImportActivity.kt:1118-1152` `onHtmlCaptured` 直译)走到
//! 课程列表, 不绕过协议判定直接调 parser。
//!
//! 样本来源: 自行构造, 非安卓夹具原样复用——`JwTreewiseJsonCapture`
//! 的 `shuwei_new` 分支(`snapshot()` 取 `selected.route` 打印课表接口)
//! 响应形态固定是 `studentTableVm(s)[].activities[]`(与 `eams5` 的 AHU
//! print-data 形态同构, 见 `JwEams5Parser.generateCourseList` 的优先分
//! 支), 当前 Android/桌面仓库均未找到 shuwei_new 真实抓包存档, 故按该
//! 形态的字段名(courseName/weekday/startUnit/endUnit/weekIndexes/
//! teacherNames/campus/building/room)自行构造最小样本, 字段名与结构均
//! 取自 `JwEams5Parser.kt`/`crates/sleepy-jw/src/parsers/eams5.rs` 的
//! 已核实解析逻辑, 非凭空编造。
//!
//! 协议判定: `School.ty = Some("shuwei_new")`, `resolve_protocol_type`
//! 直接采用该值(不经 `detect_protocol`), `registry.rs:467` 把
//! `"shuwei_new"` 与 `"eams5"`/`"nwpu"`/`"jmu"` 一起路由到同一个
//! `parsers::eams5` 解析函数——真正走到了课程, 不是只验证路由到了某个
//! 占位符。

use sleepy_app::host::jw_wisedu::WiseduCapture;
use sleepy_app::jw_login::capture_bridge::bridge_capture;
use sleepy_jw::catalog::School;

fn fixture() -> &'static str {
    r#"{
      "studentTableVms": [
        {
          "activities": [
            {
              "courseName": "大学物理",
              "teacherNames": ["王老师"],
              "campus": "本部",
              "building": "一教",
              "room": "101",
              "weekday": 2,
              "startUnit": 3,
              "endUnit": 4,
              "weekIndexes": [1, 2, 3],
              "credits": "3.0",
              "lessonCode": "PHYS101"
            },
            {
              "courseName": "大学英语",
              "teacherNames": ["李老师"],
              "campus": "本部",
              "building": "二教",
              "room": "205",
              "weekday": 5,
              "startUnit": 1,
              "endUnit": 2,
              "weekIndexes": [1, 2, 3, 4],
              "credits": "2.0",
              "lessonCode": "ENG101"
            }
          ]
        }
      ]
    }"#
}

fn shuwei_new_capture() -> WiseduCapture {
    WiseduCapture {
        data: fixture().to_string(),
        school: School {
            ty: Some("shuwei_new".to_string()),
            ..School::default()
        },
        periods: Vec::new(),
        start_date: String::new(),
        snackbars: Vec::new(),
    }
}

#[test]
fn shuwei_new_capture_reaches_courses_through_the_production_entry_point() {
    let capture = shuwei_new_capture();
    let result = bridge_capture(&capture, "https://jwxt.example.edu.cn/for-std/course-table")
        .unwrap_or_else(|e| panic!("bridge_capture 应成功解析 shuwei_new 样本: {e}"));

    assert_eq!(result.protocol_type, "shuwei_new");
    // weekIndexes 逐周展开: 大学物理 3 周 + 大学英语 4 周 = 7 条记录
    // (eams5 AHU print-data 形态按单周拆分, 不合并成区间, 见下方
    // physics_weeks 断言)。
    assert_eq!(result.courses.len(), 7, "两门课程按 weekIndexes 逐周展开");

    let physics = result
        .courses
        .iter()
        .find(|c| c.name == "大学物理")
        .unwrap_or_else(|| panic!("未找到课程: 大学物理"));
    assert_eq!(physics.day, 2, "大学物理应为星期二");
    assert_eq!(physics.start_node, 3);
    assert_eq!(physics.end_node, 4);
    assert_eq!(physics.start_week, 1);
    assert_eq!(
        physics.end_week, 1,
        "weekIndexes 逐周展开, 每周单独一条记录"
    );
    assert_eq!(physics.room, "本部 一教 101");
    assert_eq!(physics.teacher, "王老师");

    let english = result
        .courses
        .iter()
        .find(|c| c.name == "大学英语")
        .unwrap_or_else(|| panic!("未找到课程: 大学英语"));
    assert_eq!(english.day, 5, "大学英语应为星期五");
    assert_eq!(english.start_node, 1);
    assert_eq!(english.end_node, 2);

    // weekIndexes 为 [1,2,3] 时按 eams5 AHU print-data 形态逐周展开成
    // 三条独立记录(每条 start_week == end_week), 不是合并成一个区间。
    let physics_weeks: Vec<i32> = result
        .courses
        .iter()
        .filter(|c| c.name == "大学物理")
        .map(|c| c.start_week)
        .collect();
    assert_eq!(
        physics_weeks.len(),
        3,
        "weekIndexes=[1,2,3] 应展开成三条记录"
    );
}
