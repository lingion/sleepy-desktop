//! jw-5 携带补落: JwJsonDataResilienceTest.kt(b356e2349)NUIT 4 例 +
//! Wisedu 2 例逐字搬入(KUST 4/ZJU 2 在 longtail_simc_kust_zju,
//! SCU 3 在 longtail_ustc_scu, YETHAN 2 在 longtail_yethan_pku)。
//! 坏行/坏标量不得抹掉后续好行; 显式坏区间不得回退猜测。

use serde_json::{json, Value};
use sleepy_jw::course::Course;
use sleepy_jw::registry::parser_for;

fn parse(ty: &str, source: &Value) -> Vec<Course> {
    parser_for(ty, &source.to_string())
        .expect("parserFor")
        .courses
}

fn nuit(detail: &str) -> Value {
    json!({"datas":[{"courseName":"专题","classDateAndPlace":detail}]})
}

// 基线: NUIT commas inside a week list remain part of that arrangement。
#[test]
fn nuit_commas_inside_week_list_remain_one_arrangement() {
    let source = nuit("1,3,5周/星期三/第1节-第2节/甲[主讲]/A");
    let expected: Vec<Course> = [1, 3, 5]
        .iter()
        .map(|&w| Course::new("专题", "A", "甲", 3, 1, 2, w, w))
        .collect();
    assert_eq!(expected, parse("nuit", &source));
}

// 基线: NUIT separates full appointments without cutting week or room commas。
#[test]
fn nuit_separates_full_appointments_without_cutting_commas() {
    let source =
        nuit("1,3周/星期三/第1节-第2节/甲[主讲]/A,东楼，4周/星期日/第5节-第5节/乙[主讲]/B");
    let mut expected: Vec<Course> = [1, 3]
        .iter()
        .map(|&w| Course::new("专题", "A,东楼", "甲", 3, 1, 2, w, w))
        .collect();
    expected.push(Course::new("专题", "B", "乙", 7, 5, 5, 4, 4));
    assert_eq!(expected, parse("nuit", &source));
}

// 基线: NUIT malformed scalar row does not erase a good following row。
#[test]
fn nuit_malformed_scalar_row_keeps_following_good_row() {
    let source = json!({"datas":[
        {"courseName":[],"classDateAndPlace":"bad"},
        {"courseName":"专题","classDateAndPlace":"1周/星期三/第1节-第2节/甲[主讲]/A"}
    ]});
    assert_eq!(
        vec![Course::new("专题", "A", "甲", 3, 1, 2, 1, 1)],
        parse("nuit", &source)
    );
}

// 基线: NUIT malformed explicit week and node bounds are not guessed。
#[test]
fn nuit_malformed_week_node_bounds_not_guessed() {
    for detail in [
        "1-x周/星期三/第1节-第2节/甲[主讲]/A",
        "1-367周/星期三/第1节-第2节/甲[主讲]/A",
        "1周/星期三/第5节-第2节/甲[主讲]/A",
    ] {
        assert!(parse("nuit", &nuit(detail)).is_empty(), "detail={detail}");
    }
}

fn wisedu_row() -> Value {
    json!({"KCM":"专题","SKJS":"甲","JASMC":"A","SKXQ":3,"KSJC":1,"JSJC":2,"SKZC":"101"})
}

fn wisedu(rows: Vec<Value>) -> Value {
    json!({"datas":{"xskcb":{"rows":rows}}})
}

// 基线: Wisedu bad row type cannot erase later valid rows。
#[test]
fn wisedu_bad_row_type_keeps_later_valid_rows() {
    let mut expected = Course::new("专题", "A", "甲", 3, 1, 2, 1, 3);
    expected.course_type = 1;
    assert_eq!(
        vec![expected],
        parse("wisedu", &wisedu(vec![json!("broken"), wisedu_row()]))
    );
}

// 基线: Wisedu explicit malformed end cannot become the start。
#[test]
fn wisedu_malformed_end_cannot_become_start() {
    let mut bad_end = wisedu_row();
    bad_end["JSJC"] = json!("broken");
    assert!(parse("wisedu", &wisedu(vec![bad_end])).is_empty());
    let mut bad_day = wisedu_row();
    bad_day["SKXQ"] = json!(8);
    assert!(parse("wisedu", &wisedu(vec![bad_day])).is_empty());
}
