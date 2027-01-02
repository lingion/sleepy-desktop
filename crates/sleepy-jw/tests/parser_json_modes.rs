//! 安卓各协议的 JSON 入口合同，经过生产工厂同时检查课程和诊断。
use sleepy_jw::registry::run_factory;

#[test]
fn lenient_parsers_accept_unquoted_keys() {
    let fixtures = [
        (
            "boya_pp",
            "rows",
            include_str!(
                "../../../tests/fixtures/android/jw/fixtures/boya_pp/ysu-2026-2027-1.json"
            ),
        ),
        (
            "chaoxing",
            "rows",
            r#"{"rows":[{"kcmc":"数学","xingqi":7,"xjc":3,"zcstr":"1"}]}"#,
        ),
        (
            "cqu",
            "classTimetableVOList",
            include_str!("../../../tests/fixtures/android/my_table_cqu.json"),
        ),
        (
            "neu",
            "datas",
            include_str!("../../../tests/fixtures/android/jw/fixtures/neu/courses.sample.json"),
        ),
        (
            "qz_app",
            "weeks",
            r#"{"weeks":[{"data":[{"courses":[{"classWeek":"1-4","classTime":"10304","courseName":"数学"}]}]}]}"#,
        ),
        (
            "scu",
            "dateList",
            include_str!("../../../tests/fixtures/android/jw/fixtures/scu/courses.sample.json"),
        ),
        (
            "seu",
            "datas",
            r#"{"datas":{"xskcb":{"rows":[{"KCM":"物理","SKXQ":2,"KSJC":1,"JSJC":2,"ZCMC":"2-3周"}]}}}"#,
        ),
        (
            "wisedu",
            "datas",
            include_str!("../../../tests/fixtures/android/xskcb_heu.json"),
        ),
        (
            "yethan",
            "data",
            include_str!("../../../tests/fixtures/android/jw_fixtures/yethan-schedule.json"),
        ),
    ];
    for (ty, key, source) in fixtures {
        let bare = source.replacen(&format!(r#""{key}""#), key, 1);
        assert_ne!(bare, source, "{ty}");
        let mut expected = run_factory(ty, source);
        assert!(!expected.courses.is_empty(), "{ty}");
        // JwBoyaPpParser.kt:54-61 按带引号的原文识别静态特征。
        if ty == "boya_pp" {
            expected.confidence = 0;
            expected
                .matched_features
                .retain(|hit| hit != "boya_pp:rows");
        }
        let actual = run_factory(ty, &bare);
        assert_eq!(actual.courses, expected.courses, "{ty}");
        assert_eq!(actual.confidence, expected.confidence, "{ty}");
        assert_eq!(actual.matched_features, expected.matched_features, "{ty}");
        assert_eq!(actual.exception, None, "{ty}");
        assert!(
            run_factory(ty, &format!("{bare}x")).courses.is_empty(),
            "{ty}"
        );
    }
}

const SG: &str = r#"[{"name":"数学","day":3,"startSection":5,"endSection":6,"weeks":[1,3,7]}]"#;

#[test]
fn android_constructors_read_only_the_first_value_and_check_its_type() {
    for (ty, source) in [
        (
            "cf_new",
            include_str!(
                "../../../tests/fixtures/android/jw_fixtures/cf-new/ntss_mixed.synthetic.json"
            ),
        ),
        ("sg_asset", SG),
        (
            "shsmu",
            r#"{"list":[{"Curriculum":"医学基础","Start":"2025-09-21 08:00:00","End":"2025-09-21 09:30:00"}]}"#,
        ),
        (
            "ygu",
            r#"{"data":[{"weekList":[{"kcbVoList":[{"xq":7,"jcs":"3,5","zcs":"1,3,7","dsz":"单","kcmc":"医学","jsmc":"文科楼201"}]}]}]}"#,
        ),
        (
            "sustech",
            r#"[{"KEY":"xq7_jc1","SKSJ":"离散数学[王老师][教学班-01][1-8单周,10周][A][第30-31节]"}]"#,
        ),
    ] {
        let expected = run_factory(ty, source);
        assert!(!expected.courses.is_empty(), "{ty}");
        let actual = run_factory(ty, &format!("{source}x"));
        assert_eq!(actual.courses, expected.courses, "{ty}");
        assert_eq!(actual.confidence, expected.confidence, "{ty}");
        assert_eq!(actual.matched_features, expected.matched_features, "{ty}");
        assert_eq!(actual.exception, None, "{ty}");
        assert!(
            run_factory(ty, &format!("null {source}"))
                .courses
                .is_empty(),
            "{ty}"
        );
    }
}

#[test]
fn sg_asset_reads_string_or_array_and_ignores_both_suffixes() {
    let expected = run_factory("sg_asset", SG);
    for value in [
        serde_json::json!(format!("{SG}x")),
        serde_json::from_str(SG).unwrap(),
    ] {
        let envelope = serde_json::json!({"sleepySgAsset":true,"coursesJson":value});
        let actual = run_factory("sg_asset", &format!("{envelope}x"));
        assert_eq!(actual.courses, expected.courses);
        assert_eq!(actual.confidence, 90);
        assert_eq!(actual.matched_features, ["sg-asset-courses-json"]);
    }
}
