//! jw-5 oracle: JwProtocolT3DispatchTest.kt(b356e2349)9 测试逐字搬入。
//! dispatchParser 对位 registry::parser_for(ty, html)(未知协议 Err 含
//! "暂不支持"); tryAllParsersForTest 对位 select_best(html, None)。
//! 基线资源根 jw/(非 jw_fixtures), 桌面仓 tests/fixtures/android/jw/ 同名。
//! displayName/category 断言消费 draft 面(protocol_category 已新译)。

use sleepy_jw::draft::{protocol_category, protocol_display_name};
use sleepy_jw::registry::{parser_for, select_best};

fn res(path: &str) -> String {
    let full = format!(
        "{}/../../tests/fixtures/android/jw/{path}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&full).unwrap_or_else(|e| panic!("fixture {full}: {e}"))
}

// ── dispatchParser: 选学校后不再"协议 xx 暂不支持" ──

// 基线: dispatch_cf。
#[test]
fn dispatch_cf() {
    let courses = parser_for("cf", &res("cf-chengfang/typical_two_courses.html"))
        .expect("cf")
        .courses;
    assert!(!courses.is_empty());
    assert_eq!("高等数学", courses[0].name);
}

// 基线: dispatch_pku。
#[test]
fn dispatch_pku() {
    assert!(!parser_for("pku", &res("pku-bnuz/pku_normal.html"))
        .expect("pku")
        .courses
        .is_empty());
}

// 基线: dispatch_bnuz。
#[test]
fn dispatch_bnuz() {
    assert!(!parser_for("bnuz", &res("pku-bnuz/bnuz_normal.html"))
        .expect("bnuz")
        .courses
        .is_empty());
}

// 基线: dispatch_hnust。
#[test]
fn dispatch_hnust() {
    assert!(
        !parser_for("hnust", &res("hnust-urp/hnust_kbtable_hidden_div.html"))
            .expect("hnust")
            .courses
            .is_empty()
    );
}

// 基线: dispatch_未知协议仍抛暂不支持(IllegalArgumentException → Err)。
#[test]
fn dispatch_unknown_protocol_throws_unsupported() {
    let err = parser_for("nope", "<html/>").err().expect("应 Err");
    assert!(err.contains("暂不支持"), "message={err}");
}

// 基线: protocol_hnust_常量与显示名。
#[test]
fn protocol_hnust_constant_and_display_name() {
    assert_eq!("湖南科大教务", protocol_display_name(Some("hnust")));
    assert_eq!("hnust", protocol_category(Some("hnust")));
    // 原有三协议显示名不被 T3 破坏
    assert_eq!("青果教务", protocol_display_name(Some("cf")));
    assert_eq!("北京大学", protocol_display_name(Some("pku")));
    assert_eq!("北师珠", protocol_display_name(Some("bnuz")));
}

// ── tryAllParsers 兜底: 4 类页面都必须能被兜底解析出课程 ──

// 基线: tryAllParsers_cf_pku_bnuz_hnust_四类页面非空。
#[test]
fn try_all_parsers_four_page_families_non_empty() {
    assert!(
        !select_best(&res("cf-chengfang/typical_two_courses.html"), None)
            .0
            .is_empty()
    );
    assert!(!select_best(&res("pku-bnuz/pku_normal.html"), None)
        .0
        .is_empty());
    assert!(!select_best(&res("pku-bnuz/bnuz_normal.html"), None)
        .0
        .is_empty());
    assert!(
        !select_best(&res("hnust-urp/hnust_kbtable_hidden_div.html"), None)
            .0
            .is_empty()
    );
}

// 基线: tryAllParsers_cf页面_课程数正确_未被JwNewZfParser抢吃。
// 回归: JwNewZfParser 的 "kbxx" marker 不得把 CF 页面解析成空/乱数据后胜出。
#[test]
fn try_all_parsers_cf_page_not_stolen_by_new_zf() {
    let best = select_best(&res("cf-chengfang/typical_two_courses.html"), None).0;
    assert_eq!(2, best.len());
    assert!(best
        .iter()
        .all(|c| c.name == "高等数学" || c.name == "大学英语"));
}

// 基线: tryAllParsers_登录页一律空。
#[test]
fn try_all_parsers_login_page_always_empty() {
    let login = res("adversarial/bnuz_es_default_login.html");
    assert!(select_best(&login, None).0.is_empty());
}
