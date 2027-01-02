//! G02-010.F: JwEcuplScriptParser.kt matchedFeatures 固定顺序输出四类
//! 标记, r6 标注命中的时段数量, 无命中回落占位守卫标签。
//!
//! 基线 RE_NEW_ACTIVITY(JwEcuplScriptParser.kt:29-33)固定取 RE_NEW_ACTIVITY_8,
//! 从不回落到同文件定义但未接线的 RE_NEW_ACTIVITY_5; 8 元形态要求 8 个
//! 逗号分隔实参(末两个分别是 [\d-]+ 字符串与裸数字)。早先夹具用 5 元调用
//! newActivity("张三","高数","A101","0101-1",2), 这对安卓同一颗 RE_NEW_ACTIVITY_8
//! 同样不命中 r7, 故改用真实 8 元调用验证四类标记齐全命中。

use sleepy_jw::ecupl::script as ecupl_script;

#[test]
fn ecupl_script_matched_features_lists_markers_in_order() {
    let source = r#"<script language="JavaScript">
        new CourseTable('2026-02-23', [[800,845],[900,945]]);
        addActivityByTime(newActivity("张三","高数","A101","高数","A101","张三","0101-1",2));
    </script>"#;
    let features = ecupl_script::matched_features(source);
    assert_eq!(
        features,
        vec![
            "ecupl-script:r5-newCourseTable".to_string(),
            "ecupl-script:r6-timePairs(2)".to_string(),
            "ecupl-script:r7-newActivity".to_string(),
            "ecupl-script:script-language-javascript".to_string(),
        ]
    );
}

#[test]
fn ecupl_script_matched_features_falls_back_to_guard() {
    assert_eq!(
        ecupl_script::matched_features("no markers here"),
        vec!["guard:no-ecupl-script-markers".to_string()]
    );
}
