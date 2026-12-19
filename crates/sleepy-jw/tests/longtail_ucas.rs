//! jw-5 长尾 UCAS 组: JwUcasParser.kt(458 行, b356e2349)直译回归。
//! 基线 JwUcasParserTest 20 例 + JwUcasExplicitPeriodTest 4 例 +
//! JwUcasOccurrenceTest 6 例 + UcasDetailFetchIntegrityTest 4 例逐字搬入。
//! UcasDetailFetch 的 HTTP fetchOne/enrich(Dispatchers.IO) 宿主层记档;
//! enrichWith 注入 fetch 的纯编排(上限/完整性校验/combine)以
//! ucas::enrich_with 对位; parseHtmlStatic 宿主层以 parser_for 替代。
//! ucas 在 TYPE_PRIORITY(142)。

use sleepy_jw::course::Course;
use sleepy_jw::parsers::ucas;
use sleepy_jw::registry::{parser_for, select_best};

fn res(name: &str) -> String {
    std::fs::read_to_string(format!(
        "{}/../../tests/fixtures/android/jw/fixtures/ucas/{name}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .expect("fixture")
}

fn html_fixture() -> String {
    res("person-schedule.sample.html")
}

fn json_fixture() -> String {
    res("course-time-list.sample.json")
}

fn ucas_parse(source: &str) -> Vec<Course> {
    parser_for("ucas", source).unwrap().courses
}

fn detail_section(url: &str, html: &str) -> String {
    format!(
        "{}{url}-->\n{html}\n{}\n",
        ucas::DETAIL_MARKER_OPEN,
        ucas::DETAIL_MARKER_CLOSE
    )
}

fn typed(mut c: Course, ty: i32) -> Course {
    c.course_type = ty;
    c
}

/// 基线 occurrences(:22-27): 课 → 名|师|室|日|节|周 全展开排序。
fn occurrences(rows: &[Course]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for r in rows {
        for week in r.start_week..=r.end_week {
            if r.course_type != 0 && week % 2 != r.course_type % 2 {
                continue;
            }
            for node in r.start_node..=r.end_node {
                out.push(format!(
                    "{}|{}|{}|{}|{node}|{week}",
                    r.name, r.teacher, r.room, r.day
                ));
            }
        }
    }
    out.sort();
    out
}

// ══ JwUcasParserTest 20 例 ══

// 基线: UCAS grid without explicit weeks does not create provisional courses。
#[test]
fn ucas_grid_no_provisional_courses() {
    let courses = ucas_parse(&html_fixture());
    assert!(courses.is_empty());
    // declared 路由与 draft 往返一致性(接线核验, 用 JSON 样本非空面)。
    let fixture = json_fixture();
    let json_courses = ucas_parse(&fixture);
    assert_eq!(json_courses, select_best(&fixture, Some("ucas")).0);
    let school = sleepy_jw::catalog::School::new("T", "协议回归", "", Some("ucas"));
    let snapshot = sleepy_jw::draft::JwImportDraftSnapshot {
        school,
        courses: json_courses.clone(),
        ..Default::default()
    };
    let restored = sleepy_jw::draft::JwImportDraftCodec::from_json(
        &sleepy_jw::draft::JwImportDraftCodec::to_json(&snapshot),
    )
    .unwrap();
    assert_eq!(json_courses, restored.courses);
}

// 基线: UCAS HTML parser identifies captured page shape。
#[test]
fn ucas_html_page_shape() {
    let out = parser_for("ucas", &html_fixture()).unwrap();
    assert!(out.confidence >= 90);
    assert!(out
        .matched_features
        .contains(&"href:/course/coursetime/".to_string()));
}

// 基线: parses UCAS JSON courseTimeList with bitmap weeks and nodes。
#[test]
fn ucas_json_bitmap_weeks_nodes() {
    let out = parser_for("ucas", &json_fixture()).unwrap();
    assert_eq!(95, out.confidence);
    assert!(out
        .matched_features
        .contains(&"json:courseTimeList".to_string()));
    assert!(out
        .matched_features
        .contains(&"json:selectedCourse".to_string()));
    let courses = out.courses;
    assert_eq!(3, courses.len());
    let theory = courses
        .iter()
        .find(|c| c.name == "新时代中国特色社会主义理论与实践")
        .expect("理论");
    assert_eq!(1, theory.day);
    assert_eq!(1, theory.start_node);
    assert_eq!(2, theory.end_node);
    assert_eq!(1, theory.start_week);
    assert_eq!(16, theory.end_week);
    assert_eq!(0, theory.course_type);
    assert_eq!("教学楼A101", theory.room);
    let arch = courses
        .iter()
        .find(|c| c.name == "计算机体系结构")
        .expect("体系结构");
    assert_eq!(3, arch.day);
    assert_eq!(10, arch.start_node);
    assert_eq!(11, arch.end_node);
    assert_eq!(1, arch.start_week);
    assert_eq!(15, arch.end_week);
    assert_eq!(1, arch.course_type);
    let badminton = courses.iter().find(|c| c.name == "羽毛球").expect("羽毛球");
    assert_eq!(5, badminton.day);
    assert_eq!(5, badminton.start_node);
    assert_eq!(5, badminton.end_node);
    assert_eq!(2, badminton.start_week);
    assert_eq!(16, badminton.end_week);
    assert_eq!(2, badminton.course_type);
}

// 基线: UCAS JSON parser skips courseTimeList entries with invalid bitmap。
#[test]
fn ucas_json_invalid_bitmap_skipped() {
    assert!(ucas_parse(&json_fixture())
        .iter()
        .all(|c| c.name != "无效条目"));
}

// 基线: UCAS parser decodes dayBits to day per ldiex dictionary。
#[test]
fn ucas_daybits_dictionary_full_coverage() {
    let samples = [
        ("周一", "10"),
        ("周二", "100"),
        ("周三", "110"),
        ("周四", "1000"),
        ("周五", "1010"),
        ("周六", "1100"),
        ("周日", "1110"),
    ];
    for (i, (label, day_bits)) in samples.iter().enumerate() {
        let time_int = i32::from_str_radix(&format!("{day_bits}000000000001"), 2).unwrap();
        let json = format!("{{\"courseTimeList\":[{{\"courseName\":\"x\",\"coursePlace\":\"\",\"courseWeek\":1,\"courseTime\":{time_int}}}]}}");
        let courses = ucas_parse(&json);
        assert_eq!(1, courses.len(), "{label}");
        assert_eq!(i as i32 + 1, courses[0].day, "{label}");
    }
}

// 基线: UCAS parser returns empty list when source has neither JSON nor HTML anchor。
#[test]
fn ucas_neither_anchor_empty() {
    assert_eq!(0, ucas_parse("nothing relevant").len());
    assert_eq!(
        0,
        parser_for("ucas", "nothing relevant").unwrap().confidence
    );
}

// 基线: UCAS parser handles malformed JSON gracefully and falls back。
#[test]
fn ucas_malformed_json_fallback() {
    let malformed = "{\"selectedCourse\":{\"list\":[]},\"courseTimeList\":\"not-an-array\"}";
    assert_eq!(0, ucas_parse(malformed).len());
}

// 基线: combined grid and detail sections give exact weeks for holey lists。
#[test]
fn ucas_combined_holey_weeks() {
    let combined = format!(
        "{}{}",
        html_fixture(),
        detail_section(
            "https://xkcts.ucas.ac.cn:8443/course/coursetime/313611",
            &res("coursetime-multi.sample.html")
        )
    );
    let courses = ucas_parse(&combined);
    let tue: Vec<&Course> = courses
        .iter()
        .filter(|c| c.name == "网络攻防基础" && c.day == 2)
        .collect();
    assert_eq!(2, tue.len());
    assert_eq!(10, tue[0].start_node);
    assert_eq!(11, tue[0].end_node);
    assert_eq!(2, tue[0].start_week);
    assert_eq!(5, tue[0].end_week);
    assert_eq!(0, tue[0].course_type);
    assert_eq!(7, tue[1].start_week);
    assert_eq!(12, tue[1].end_week);
    assert_eq!(0, tue[1].course_type);
    assert_eq!("实验楼207", tue[0].room);
    assert_eq!("实验楼207", tue[1].room);
    let sun: Vec<&Course> = courses
        .iter()
        .filter(|c| c.name == "网络攻防基础" && c.day == 7)
        .collect();
    assert_eq!(1, sun.len());
    assert_eq!(10, sun[0].start_node);
    assert_eq!(11, sun[0].end_node);
    assert_eq!(3, sun[0].start_week);
    assert_eq!(3, sun[0].end_week);
    assert_eq!("实验楼207", sun[0].room);
    assert!(courses
        .iter()
        .all(|c| !(c.name == "网络攻防基础" && c.day == 4)));
    assert!(courses.iter().all(|c| c.name != "羽毛球"));
}

// 基线: continuous weeks stay single course and room is enriched。
#[test]
fn ucas_continuous_weeks_room_enriched() {
    let combined = format!(
        "{}{}",
        html_fixture(),
        detail_section(
            "https://xkcts.ucas.ac.cn:8443/course/coursetime/315751",
            &res("coursetime-continuous.sample.html")
        )
    );
    let courses = ucas_parse(&combined);
    let theory: Vec<&Course> = courses
        .iter()
        .filter(|c| c.name == "新时代中国特色社会主义理论与实践" && c.day == 1)
        .collect();
    assert_eq!(1, theory.len());
    assert_eq!(1, theory[0].start_node);
    assert_eq!(2, theory[0].end_node);
    assert_eq!(2, theory[0].start_week);
    assert_eq!(10, theory[0].end_week);
    assert_eq!(0, theory[0].course_type);
    assert_eq!("教一楼107", theory[0].room);
    assert!(courses
        .iter()
        .all(|c| !(c.name == "计算机体系结构" && c.day == 6)));
}

// 基线: parity week runs collapse to a single odd or even course。
#[test]
fn ucas_parity_runs_collapse() {
    let grid = "<html><body><table><thead><tr><th>节次/星期</th>\
        <th>星期一</th><th>星期二</th><th>星期三</th><th>星期四</th><th>星期五</th><th>星期六</th><th>星期日</th></tr></thead><tbody>\
        <tr><th>1</th><td><a href='https://xkcts.ucas.ac.cn:8443/course/coursetime/1'>甲</a></td><td></td><td></td><td></td><td></td><td></td><td></td></tr>\
        </tbody></table></body></html>";
    let detail = |weeks: &str| {
        detail_section(
            "https://xw.ucas.ac.cn:8443/course/coursetime/1",
            &format!(
                "<html><body><table><tbody>\
                 <tr><th>课程名称</th><td>甲</td></tr>\
                 <tr><th>上课时间</th><td>星期一： 第1、2节。</td></tr>\
                 <tr><th>上课地点</th><td>教室A</td></tr>\
                 <tr><th>上课周次</th><td>{weeks}</td></tr>\
                 </tbody></table></body></html>"
            ),
        )
    };
    let even = ucas_parse(&format!("{grid}{}", detail("2、4、6、8")));
    assert_eq!(1, even.len());
    assert_eq!(2, even[0].start_week);
    assert_eq!(8, even[0].end_week);
    assert_eq!(2, even[0].course_type);
    let odd = ucas_parse(&format!("{grid}{}", detail("13、15")));
    assert_eq!(1, odd.len());
    assert_eq!(13, odd[0].start_week);
    assert_eq!(15, odd[0].end_week);
    assert_eq!(1, odd[0].course_type);
}

// 基线: malformed detail section does not create placeholder courses。
#[test]
fn ucas_malformed_detail_no_placeholder() {
    let combined = format!(
        "{}{}",
        html_fixture(),
        detail_section(
            "https://xkcts.ucas.ac.cn:8443/course/coursetime/999999",
            "<html><body>无标签内容</body></html>"
        )
    );
    assert!(ucas_parse(&combined).is_empty());
}

// 基线: detail section for unknown course is ignored。
#[test]
fn ucas_unknown_course_detail_ignored() {
    let detail = "<html><body><table><tbody>\
        <tr><th>课程名称</th><td>不存在的课</td></tr>\
        <tr><th>上课时间</th><td>星期一： 第1、2节。</td></tr>\
        <tr><th>上课地点</th><td>教室A</td></tr>\
        <tr><th>上课周次</th><td>1、2、3</td></tr>\
        </tbody></table></body></html>";
    let combined = format!(
        "{}{}",
        html_fixture(),
        detail_section("https://xkcts.ucas.ac.cn:8443/course/coursetime/1", detail)
    );
    assert!(ucas_parse(&combined).is_empty());
}

// 基线: extractDetailUrls dedupes and absolutizes relative forms。
#[test]
fn ucas_extract_detail_urls() {
    let urls = ucas::extract_detail_urls(&html_fixture());
    assert!(!urls.is_empty());
    assert!(urls
        .iter()
        .all(|u| u.starts_with("https://xkcts.ucas.ac.cn:8443/course/coursetime/")));
    let mut dedup = urls.clone();
    dedup.sort();
    dedup.dedup();
    assert_eq!(urls.len(), dedup.len());
    let relative = ucas::extract_detail_urls(
        "<a href='/course/coursetime/315751'>x</a><a href=\"/course/coursetime/315751\">y</a>",
    );
    assert_eq!(
        vec!["https://xkcts.ucas.ac.cn:8443/course/coursetime/315751".to_string()],
        relative
    );
}

// 基线: splitWeekRuns covers parity gaps and mixed steps。
#[test]
fn ucas_split_week_runs_table() {
    type WeekRuns = Vec<(i32, i32, i32)>;
    let cases: Vec<(Vec<i32>, WeekRuns)> = vec![
        (
            vec![2, 3, 4, 5, 7, 8, 9, 10, 11, 12],
            vec![(2, 5, 0), (7, 12, 0)],
        ),
        (vec![2, 4, 6, 8], vec![(2, 8, 2)]),
        (vec![1, 3, 5], vec![(1, 5, 1)]),
        (vec![3], vec![(3, 3, 0)]),
        (vec![2, 4, 8], vec![(2, 4, 2), (8, 8, 0)]),
        (vec![2, 3, 5, 6], vec![(2, 3, 0), (5, 6, 0)]),
        ((1..=16).collect(), vec![(1, 16, 0)]),
    ];
    for (weeks, expected) in cases {
        assert_eq!(expected, ucas::split_week_runs(&weeks), "weeks={weeks:?}");
    }
}

// 基线: parseNumberList handles enum comma ascii comma and ranges。
#[test]
fn ucas_parse_number_list_forms() {
    assert_eq!(vec![2, 3, 4], ucas::parse_number_list("2、3、4"));
    assert_eq!(vec![1, 3], ucas::parse_number_list("1，3"));
    assert_eq!(
        (1..=16).collect::<Vec<i32>>(),
        ucas::parse_number_list("1-16")
    );
    assert_eq!(
        (1..=16).collect::<Vec<i32>>(),
        ucas::parse_number_list("1~16")
    );
    assert_eq!(vec![3], ucas::parse_number_list("3"));
    assert!(ucas::parse_number_list("无周次").is_empty());
}

// 基线: JSON path splits non-contiguous bitmap weeks into runs。
#[test]
fn ucas_json_holey_bitmap_runs() {
    let time_int = i32::from_str_radix("10000000000001", 2).unwrap();
    let json = format!(
        "{{\"selectedCourse\":{{}},\"courseTimeList\":[{{\"courseName\":\"x\",\"coursePlace\":\"R\",\"courseWeek\":94,\"courseTime\":{time_int}}}]}}"
    );
    let courses = ucas_parse(&json);
    assert_eq!(2, courses.len());
    assert_eq!((2, 5), (courses[0].start_week, courses[0].end_week));
    assert_eq!(0, courses[0].course_type);
    assert_eq!((7, 7), (courses[1].start_week, courses[1].end_week));
}

// 基线: real 0906 grid is recognized but does not provide course weeks。
#[test]
fn ucas_real_0906_recognized_no_weeks() {
    let html = res("person-schedule.real-0906.html");
    let out = parser_for("ucas", &html).unwrap();
    assert!(
        out.confidence >= 90,
        "confidence 应 >=90, got {}",
        out.confidence
    );
    assert!(out.courses.is_empty());
}

// 基线: real 0908 grid plus 11 real detail pages gives exact weeks。
#[test]
fn ucas_real_0908_combined_exact_weeks() {
    let grid = res("person-schedule.real-0908.html");
    let urls = ucas::extract_detail_urls(&grid);
    assert_eq!(11, urls.len());
    let mut combined = grid.clone();
    for url in &urls {
        let id = url.rsplit('/').next().unwrap();
        combined.push('\n');
        combined.push_str(&format!("{}{url}-->\n", ucas::DETAIL_MARKER_OPEN));
        combined.push_str(&res(&format!("real-detail-0908/coursetime_{id}.html")));
        combined.push('\n');
        combined.push_str(ucas::DETAIL_MARKER_CLOSE);
        combined.push('\n');
    }
    let out = parser_for("ucas", &combined).unwrap();
    assert!(
        out.confidence >= 90,
        "confidence 应 >=90, got {}",
        out.confidence
    );
    let courses = out.courses;
    assert!(courses.len() >= 11, "课程数应 >=11, got {}", courses.len());
    let web_sec: Vec<&Course> = courses.iter().filter(|c| c.name == "Web安全技术").collect();
    assert!(
        web_sec.len() >= 4,
        "Web安全技术 应有多段: {}",
        web_sec.len()
    );
    let mut tue_runs: Vec<i32> = web_sec
        .iter()
        .filter(|c| c.day == 2)
        .map(|c| c.start_week * 100 + c.end_week)
        .collect();
    tue_runs.sort();
    assert_eq!(vec![205, 712], tue_runs);
    let mut thu_runs: Vec<i32> = web_sec
        .iter()
        .filter(|c| c.day == 4)
        .map(|c| c.start_week * 100 + c.end_week)
        .collect();
    thu_runs.sort();
    assert_eq!(vec![204, 611], thu_runs);
    let sun = web_sec.iter().find(|c| c.day == 7).expect("周日");
    assert_eq!(3, sun.start_week);
    assert_eq!(3, sun.end_week);
    let arch = courses
        .iter()
        .find(|c| c.name == "计算机体系结构")
        .expect("体系结构");
    assert_eq!(1, arch.day);
    assert_eq!(2, arch.start_week);
    assert_eq!(20, arch.end_week);
    let provisional: Vec<&Course> = courses
        .iter()
        .filter(|c| c.start_week == 1 && c.end_week == 16)
        .collect();
    assert!(
        provisional.is_empty(),
        "不应有占位周次课: {:?}",
        provisional.iter().map(|c| &c.name).collect::<Vec<_>>()
    );
}

// 基线: real 0908 grid alone requires its detail pages。
#[test]
fn ucas_real_0908_alone_empty() {
    assert!(ucas_parse(&res("person-schedule.real-0908.html")).is_empty());
}

// 基线: real 0906 grid detail urls match expected course ids。
#[test]
fn ucas_real_0906_urls_match_ids() {
    let urls = ucas::extract_detail_urls(&res("person-schedule.real-0906.html"));
    assert_eq!(12, urls.len());
    assert!(urls.iter().any(|u| u.ends_with("/coursetime/313611")));
    assert!(urls
        .iter()
        .all(|u| u.starts_with("https://xkcts.ucas.ac.cn:8443/course/coursetime/")));
}

// ══ JwUcasExplicitPeriodTest 4 例 ══

fn explicit_detail(nodes: &str) -> String {
    format!(
        "<div class='mc-body'><p>课程名称：专题</p><table>\
         <tr><th>上课时间</th><td>星期一： 第{nodes}节。</td></tr>\
         <tr><th>上课地点</th><td>A101</td></tr><tr><th>上课周次</th><td>1、3</td></tr>\
         </table></div>"
    )
}

fn explicit_grid(nodes: &[i32]) -> String {
    format!(
        "<table><thead><tr><th>节次/星期</th></tr></thead><tbody>{}</tbody></table>",
        nodes
            .iter()
            .map(|n| format!(
                "<tr><th>{n}</th><td><a href='/course/coursetime/1'>专题</a></td></tr>"
            ))
            .collect::<String>()
    )
}

fn explicit_combined(nodes: &[i32], declared_nodes: &str) -> String {
    format!(
        "{}{}{}/course/coursetime/1-->{}{}",
        explicit_grid(nodes),
        ucas::DETAIL_MARKER_OPEN,
        ucas::DETAIL_HOST,
        explicit_detail(declared_nodes),
        ucas::DETAIL_MARKER_CLOSE
    )
}

// 基线: standalone details preserve sparse high lessons without filling holes。
#[test]
fn ucas_standalone_sparse_high_lessons() {
    assert_eq!(
        vec![
            typed(Course::new("专题", "A101", "", 1, 35, 35, 1, 3), 1),
            typed(Course::new("专题", "A101", "", 1, 37, 37, 1, 3), 1),
        ],
        ucas_parse(&explicit_detail("35、37"))
    );
}

// 基线: grid retains only its explicit high lessons within detail range。
#[test]
fn ucas_grid_explicit_high_lessons_within_range() {
    assert_eq!(
        vec![
            typed(Course::new("专题", "A101", "", 1, 35, 35, 1, 3), 1),
            typed(Course::new("专题", "A101", "", 1, 37, 37, 1, 3), 1),
        ],
        ucas_parse(&explicit_combined(&[35, 37], "35-37"))
    );
}

// 基线: both HTML paths accept resource boundary。
#[test]
fn ucas_resource_boundary_accepted() {
    let expected = vec![typed(Course::new("专题", "A101", "", 1, 366, 366, 1, 3), 1)];
    assert_eq!(expected, ucas_parse(&explicit_detail("366")));
    assert_eq!(expected, ucas_parse(&explicit_combined(&[366], "366")));
}

// 基线: invalid details cannot supply provisional grid weeks。
#[test]
fn ucas_invalid_details_no_provisional_weeks() {
    for nodes in ["0", "-1", "367", "35-34", "2147483648", "35、待定"] {
        assert!(ucas_parse(&explicit_detail(nodes)).is_empty(), "{nodes}");
        assert!(
            ucas_parse(&explicit_combined(&[35], nodes)).is_empty(),
            "{nodes}"
        );
    }
}

// ══ JwUcasOccurrenceTest 6 例 ══

fn occ_block(nodes: &str, room: &str, weeks: &str, day: &str) -> String {
    format!(
        "<tr><th>上课时间</th><td>星期{day}： 第{nodes}节。</td></tr>\
         <tr><th>上课地点</th><td>{room}</td></tr><tr><th>上课周次</th><td>{weeks}</td></tr>"
    )
}

fn occ_detail(name: &str, blocks: &str) -> String {
    format!("<div class=\"mc-body\"><p>课程名称：{name}</p><table>{blocks}</table></div>")
}

fn occ_grid(rows: &[(i32, Vec<(i32, &str)>)]) -> String {
    format!(
        "<title>个人课表</title><table><thead><tr><th>节次/星期</th></tr></thead><tbody>{}</tbody></table>",
        rows.iter()
            .map(|(node, lessons)| {
                format!(
                    "<tr><th>{node}</th><td>{}</td></tr>",
                    lessons
                        .iter()
                        .map(|(id, name)| format!("<a href=\"https://xkcts.ucas.ac.cn:8443/course/coursetime/{id}\">{name}</a>"))
                        .collect::<String>()
                )
            })
            .collect::<String>()
    )
}

// 基线: UCAS JSON preserves every sparse node and week combination。
#[test]
fn ucas_json_sparse_node_week_combinations() {
    let source = "{\"selectedCourse\":{},\"courseTimeList\":[{\"courseName\":\"甲\",\"coursePlace\":\"A\",\"courseWeek\":5,\"courseTime\":8205}]}";
    let mut expected: Vec<String> = Vec::new();
    for w in [1, 3] {
        for n in [1, 3, 4] {
            expected.push(format!("甲||A|1|{n}|{w}"));
        }
    }
    expected.sort();
    assert_eq!(expected, occurrences(&ucas_parse(source)));
    assert_eq!(expected, occurrences(&select_best(source, Some("ucas")).0));
}

// 基线: UCAS standalone native detail panels preserve names sparse nodes and repeated blocks。
#[test]
fn ucas_standalone_panels_names_sparse_repeated() {
    let source = format!(
        "{}{}",
        occ_detail(
            "甲&amp;乙",
            &format!(
                "{}{}",
                occ_block("1、3、4", "A", "1、3", "一"),
                occ_block("1、3、4", "B", "8、10", "一")
            )
        ),
        occ_detail("丙", &occ_block("2", "C", "6", "日"))
    );
    let mut expected: Vec<String> = Vec::new();
    for w in [1, 3] {
        for n in [1, 3, 4] {
            expected.push(format!("甲&乙||A|1|{n}|{w}"));
        }
    }
    for w in [8, 10] {
        for n in [1, 3, 4] {
            expected.push(format!("甲&乙||B|1|{n}|{w}"));
        }
    }
    expected.push("丙||C|7|2|6".to_string());
    expected.sort();
    // parseHtmlStatic 宿主层记档, parser_for 替代。
    assert_eq!(expected, occurrences(&ucas_parse(&source)));
}

// 基线: UCAS detail identity includes link id and all matching arrangements。
#[test]
fn ucas_detail_identity_link_id_arrangements() {
    let source = ucas::combine(
        &occ_grid(&[(1, vec![(1, "同名"), (2, "同名")]), (2, vec![(1, "同名")])]),
        &[
            (
                "https://xkcts.ucas.ac.cn:8443/course/coursetime/1".to_string(),
                occ_detail(
                    "同名",
                    &format!(
                        "{}{}",
                        occ_block("1", "A", "1", "一"),
                        occ_block("1", "B", "3", "一")
                    ),
                ),
            ),
            (
                "https://xkcts.ucas.ac.cn:8443/course/coursetime/2".to_string(),
                occ_detail("同名", &occ_block("1", "C", "5", "一")),
            ),
        ],
    );
    assert_eq!(
        vec![
            "同名||A|1|1|1".to_string(),
            "同名||B|1|1|3".to_string(),
            "同名||C|1|1|5".to_string()
        ],
        occurrences(&ucas_parse(&source))
    );
}

// 基线: UCAS grid or malformed detail cannot manufacture provisional weeks。
#[test]
fn ucas_malformed_no_manufactured_weeks() {
    let html = occ_grid(&[(1, vec![(1, "甲")])]);
    assert!(ucas_parse(&html).is_empty());
    assert!(select_best(&html, Some("ucas")).0.is_empty());
    for (nodes, weeks) in [
        ("-1、2", "1"),
        ("1", "-1、2"),
        ("1", "2、待定"),
        ("1", "1-367"),
    ] {
        let combined = ucas::combine(
            &html,
            &[(
                "https://xkcts.ucas.ac.cn:8443/course/coursetime/1".to_string(),
                occ_detail("甲", &occ_block(nodes, "A", weeks, "一")),
            )],
        );
        assert!(ucas_parse(&combined).is_empty(), "{nodes} {weeks}");
    }
}

// 基线: UCAS bitmaps require integers and standalone JSON arrays keep every item。
#[test]
fn ucas_bitmaps_integers_only_array_items() {
    let valid =
        "{\"courseName\":\"甲\",\"coursePlace\":\"A\",\"courseWeek\":1,\"courseTime\":8193}";
    assert_eq!(
        vec!["甲||A|1|1|1".to_string()],
        occurrences(&ucas_parse(&format!("[{valid}]")))
    );
    for bad in [
        valid.replace("8193", "8193.5"),
        valid.replace("8193", "4294975489"),
    ] {
        assert!(
            ucas_parse(&format!("{{\"courseTimeList\":[{bad}]}}")).is_empty(),
            "{bad}"
        );
    }
}

// 基线: all eleven captured UCAS detail pages match complete independent occurrences。
#[test]
fn ucas_eleven_real_pages_complete_occurrences() {
    struct Expected {
        id: &'static str,
        name: &'static str,
        room: &'static str,
        nodes: (i32, i32),
        days: Vec<(i32, Vec<i32>)>,
    }
    let range = |a: i32, b: i32| (a..=b).collect::<Vec<i32>>();
    let concat = |mut a: Vec<i32>, b: Vec<i32>| {
        a.extend(b);
        a
    };
    let expected = vec![
        Expected {
            id: "313613",
            name: "Web安全技术",
            room: "教一楼009",
            nodes: (3, 4),
            days: vec![
                (2, concat(vec![2, 3, 4, 5], range(7, 12))),
                (4, concat(vec![2, 3, 4], range(6, 11))),
                (7, vec![3]),
            ],
        },
        Expected {
            id: "313853",
            name: "操作系统高级教程",
            room: "教一楼107",
            nodes: (7, 8),
            days: vec![
                (1, range(2, 18)),
                (3, concat(vec![2, 3, 4, 5], range(7, 18))),
                (6, vec![6]),
            ],
        },
        Expected {
            id: "314215",
            name: "计算机体系结构",
            room: "教一楼107",
            nodes: (10, 12),
            days: vec![(1, range(2, 20))],
        },
        Expected {
            id: "315574",
            name: "学术道德与学术写作规范-分论",
            room: "教一楼002",
            nodes: (10, 11),
            days: vec![(5, vec![2, 3, 6, 7, 8])],
        },
        Expected {
            id: "315601",
            name: "婚姻与继承法",
            room: "教一楼417",
            nodes: (10, 12),
            days: vec![(3, concat(vec![2, 3, 4, 5], range(7, 12)))],
        },
        Expected {
            id: "315625",
            name: "学术道德与学术写作规范-通论",
            room: "教一楼208",
            nodes: (5, 6),
            days: vec![(2, range(13, 17))],
        },
        Expected {
            id: "315663",
            name: "羽毛球",
            room: "运动场东区体育馆-篮球",
            nodes: (1, 2),
            days: vec![(5, range(2, 16))],
        },
        Expected {
            id: "315751",
            name: "新时代中国特色社会主义理论与实践",
            room: "教一楼002",
            nodes: (1, 4),
            days: vec![(1, range(2, 10))],
        },
        Expected {
            id: "315821",
            name: "自然辩证法概论",
            room: "教一楼002",
            nodes: (10, 13),
            days: vec![(4, range(2, 11))],
        },
        Expected {
            id: "316019",
            name: "机器学习",
            room: "教一楼207",
            nodes: (5, 7),
            days: vec![(5, range(2, 20))],
        },
        Expected {
            id: "319037",
            name: "生成式模型与科学智能应用",
            room: "教二楼204",
            nodes: (7, 8),
            days: vec![
                (2, concat(vec![2, 3, 4, 5], range(7, 12))),
                (4, concat(vec![2, 3, 4], range(6, 11))),
                (7, vec![3]),
            ],
        },
    ];
    let mut all_expected: Vec<String> = Vec::new();
    let mut detail_pages: Vec<(String, String)> = Vec::new();
    for e in &expected {
        let html = res(&format!("real-detail-0908/coursetime_{}.html", e.id));
        let mut rows: Vec<String> = Vec::new();
        for (day, weeks) in &e.days {
            for week in weeks {
                for node in e.nodes.0..=e.nodes.1 {
                    rows.push(format!("{}||{}|{day}|{node}|{week}", e.name, e.room));
                }
            }
        }
        rows.sort();
        assert_eq!(rows, occurrences(&ucas_parse(&html)), "{}", e.id);
        all_expected.extend(rows);
        detail_pages.push((
            format!("https://xkcts.ucas.ac.cn:8443/course/coursetime/{}", e.id),
            html,
        ));
    }
    let grid = res("person-schedule.real-0908.html");
    all_expected.sort();
    assert_eq!(
        all_expected,
        occurrences(&ucas_parse(&ucas::combine(&grid, &detail_pages)))
    );
}

// ══ UcasDetailFetchIntegrityTest 4 例(enrichWith 纯编排面) ══

fn fetch_grid(count: i32) -> String {
    (1..=count)
        .map(|i| format!("<a href=\"https://xkcts.ucas.ac.cn:8443/course/coursetime/{i}\">甲</a>"))
        .collect::<String>()
}

fn fetch_detail() -> String {
    "<div class=\"mc-body\"><p>课程名称：甲</p><table>\
     <tr><th>上课时间</th><td>星期一：第1节。</td></tr><tr><th>上课地点</th><td>A</td></tr>\
     <tr><th>上课周次</th><td>1、3</td></tr></table></div>"
        .to_string()
}

// 基线: UCAS all details must succeed before combined input is returned。
#[test]
fn ucas_fetch_all_details_required() {
    let success = ucas::enrich_with(&fetch_grid(2), |_| Ok(fetch_detail())).expect("成功组合");
    assert_eq!(2, ucas::detail_sections(&success).len());
    let failed = ucas::enrich_with(&fetch_grid(2), |url| {
        if url.ends_with("/2") {
            Err("offline".to_string())
        } else {
            Ok(fetch_detail())
        }
    });
    assert!(failed.is_err(), "Partial collection must fail");
}

// 基线: UCAS login response and empty detail are failures even when HTTP succeeded。
#[test]
fn ucas_fetch_login_empty_are_failures() {
    for bad in [
        "<html><form>登录</form></html>",
        "<div class=\"mc-body\"><p>课程名称：甲</p></div>",
    ] {
        assert!(
            ucas::enrich_with(&fetch_grid(1), |_| Ok(bad.to_string())).is_err(),
            "{bad}"
        );
    }
}

// 基线: UCAS detail limit cannot silently truncate the schedule。
#[test]
fn ucas_fetch_limit_no_silent_truncation() {
    let requests = std::cell::Cell::new(0);
    let result = ucas::enrich_with(&fetch_grid(51), |_| {
        requests.set(requests.get() + 1);
        Ok(fetch_detail())
    });
    assert!(result.is_err());
    assert_eq!(0, requests.get());
}

// 基线: UCAS cancellation propagates to stop remaining requests。
#[test]
fn ucas_fetch_cancellation_propagates() {
    let requests = std::cell::Cell::new(0);
    let result = ucas::enrich_with(&fetch_grid(2), |_| {
        requests.set(requests.get() + 1);
        Err("cancelled".to_string())
    });
    assert!(result.is_err());
    assert_eq!(1, requests.get());
}
