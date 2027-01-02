//! JwNewZfParser.kt(652 行, b356e2349)1:1 直译: 嵌入式 kbList JSON +
//! 五路 HTML 容器(festival/grid/list/kbcontent/QZ 兜底)。
//! CF 字段防御 / xqj 显式非法禁文本修复 / 366 显式课次资源边界全保留。

use serde_json::{Map, Value};

use crate::course::Course;
use crate::script::json as script_json;

use super::common::{self as c, KeyOrder};

/// `JwZfNewFetchJs.kt` `ZF_NEW_FETCH_JS`(Kotlin 三引号原文, 逐字节移植,
/// 夹具锁)。T5 新版正方兜底(`jw_capture_router::should_use_zf_new_fetch`/
/// `CaptureRoute::ZfNew`) 命中后 evaluate 本常量。脚本在页面内 fetch 课表
/// 接口 JSON, 成功时回传 `{ok:true,data,xnm,xqm,emptySemester,format:'zf_new'}`,
/// `data` 为 `JSON.stringify({kbList:[...]})`——桌面 `generate` 对该形状的
/// 消费与既有嵌入式 `kbList` JSON 路径(`script_json::find` + 对象分支
/// `find_kb_list_array`)完全复用, 不需要任何专属分支: `data` 本身即一个
/// 裸 JSON 对象字符串, `script_json::find` 对非 HTML 输入把整段源文本当
/// 单一脚本扫描, 能直接命中顶层 `kbList` 键; 空课表(`emptySemester:true`
/// 对应 `kbList:[]`)按既有逻辑产出空列表, 与安卓侧"空学期与 OK 同交付"
/// 语义一致。失败分支(`NOT_ON_TIMETABLE`/`SESSION_EXPIRED`/
/// `FORMAT_ERROR`)均走 `{ok:false,kind,err,format:'zf_new'}`, 宿主侧
/// `JwFetchRuntime::handle_wisedu_result` 对 `!ok` 分支只消费 `err`
/// (`kind` 字段安卓侧同样不读, 仅供前端/日志旁证), 不需要新增 `kind`
/// 分支即可对齐(`jw_fetch_failed` 文案套 `err`)。
pub const FETCH_JS: &str =
    include_str!("../../../../tests/fixtures/android/jw/fixtures/zf_new_fetch.js");

pub fn generate(source: &str) -> Vec<Course> {
    if let Some(literal) = script_json::find(source, |l| {
        if !matches!(l.value, Value::Array(_) | Value::Object(_)) {
            return false;
        }
        !parse_course_json_array(&l.json).is_empty()
    }) {
        let courses = parse_course_json_array(&literal.json);
        if !courses.is_empty() {
            return courses;
        }
    }
    parse_html_table(source)
}

// ─── JSON 提取 ────────────────────────────────────────────

fn parse_course_json_array(json_str: &str) -> Vec<Course> {
    // jsonStr[0]: Kotlin 首 UTF-16 char; 空串基线抛越界被 catch 吞为空。
    let first = json_str.encode_utf16().next();
    let arr: Vec<Value> = match first {
        Some(u) if u == u16::from(b'[') => match crate::orgjson::strict_array(json_str) {
            Some(a) => a,
            None => return Vec::new(),
        },
        Some(u) if u == u16::from(b'{') => {
            let Some((value, order)) = c::strict_value_ordered(json_str) else {
                return Vec::new();
            };
            let Value::Object(map) = &value else {
                return Vec::new();
            };
            match find_kb_list_array(map, &order, 0) {
                Some(a) => a.clone(),
                None => return Vec::new(),
            }
        }
        _ => return Vec::new(),
    };

    let mut result = Vec::new();
    for item in &arr {
        let Some(o) = item.as_object() else { continue };
        // CF(青果) 字段防御: 任一 CF 独有字段 → 整条跳过。
        if c::has_any(o, &["teaxms", "jxcdmcs", "jcdm2", "zcs"]) {
            continue;
        }
        let name = c::first_str(
            o,
            &["kcmc", "kcm", "kc_mc", "courseName", "rlkcmc", "jxbmc"],
        );
        if c::is_blank(&name) {
            continue;
        }
        let teacher = c::first_str(o, &["xm", "jsxm", "teacher", "attendClassTeacher", "skjs"]);
        let room = c::first_str(
            o,
            &["cdmc", "classroomName", "jxcd", "jsmc", "jxlh", "jasdm"],
        );
        let numeric_day = c::first_str(o, &["xqj", "kcxq", "xq", "classDay", "skxq"]);
        let day = if !numeric_day.is_empty() {
            c::to_int(&numeric_day)
        } else {
            xqjmc_to_int(o)
        };
        let Some(day) = day else { continue };
        if !(1..=7).contains(&day) {
            continue;
        }
        let jc_str = c::first_str(o, &["jcs", "jc", "classSessions", "ksjcsd", "ksjc"]);
        if c::is_blank(&jc_str) {
            continue;
        }
        let zc_str = c::first_str(o, &["zcd", "kkzc", "zc", "classWeek", "skzc"]);
        let ranges = parse_week_str(&zc_str);
        for (sn, en) in parse_section_ranges(&jc_str) {
            for &(sw, ew, ty) in &ranges {
                let mut course = Course::new(&name, &room, &teacher, day, sn, en, sw, ew);
                course.course_type = ty;
                result.push(course);
            }
        }
    }
    result
}

/// findKbListArray(:125-147): kbList/kbxx/tmp_list 优先, 再按 JSONObject.keys()
/// (Java HashMap 桶序)递归下钻, 深度上限 4。
fn find_kb_list_array<'a>(
    obj: &'a Map<String, Value>,
    order: &KeyOrder,
    depth: i32,
) -> Option<&'a Vec<Value>> {
    if depth > 4 {
        return None;
    }
    for key in ["kbList", "kbxx", "tmp_list"] {
        if let Some(v) = c::opt_array(obj, key) {
            if is_course_array(v) {
                return Some(v);
            }
        }
    }
    let inserted: Vec<String> = order
        .object_entries()
        .iter()
        .map(|(k, _)| k.clone())
        .collect();
    for key in c::java_hash_order(obj, &inserted) {
        if let Some(v) = c::opt_object(obj, &key) {
            let sub = order.child(&[&key]).cloned().unwrap_or(KeyOrder::Leaf);
            if let Some(found) = find_kb_list_array(v, &sub, depth + 1) {
                return Some(found);
            }
            continue;
        }
        if let Some(arr) = c::opt_array(obj, &key) {
            if is_course_array(arr) {
                return Some(arr);
            }
            for (i, inner) in arr.iter().enumerate() {
                let Some(inner_obj) = inner.as_object() else {
                    continue;
                };
                let sub = order
                    .child(&[&key, &i.to_string()])
                    .cloned()
                    .unwrap_or(KeyOrder::Leaf);
                if let Some(found) = find_kb_list_array(inner_obj, &sub, depth + 1) {
                    return Some(found);
                }
            }
        }
    }
    None
}

fn is_course_array(array: &[Value]) -> bool {
    array.iter().any(|row| {
        let Some(row) = row.as_object() else {
            return false;
        };
        if c::has_any(row, &["teaxms", "jxcdmcs", "jcdm2", "zcs"]) {
            return false;
        }
        [
            &["kcmc", "kcm", "kc_mc", "courseName", "rlkcmc", "jxbmc"][..],
            &["xqj", "kcxq", "xq", "classDay", "skxq", "xqjmc"][..],
            &["jcs", "jc", "classSessions", "ksjcsd", "ksjc"][..],
            &["zcd", "kkzc", "zc", "classWeek", "skzc"][..],
        ]
        .iter()
        .all(|keys| c::has_any(row, keys))
    })
}

/// parseSectionRanges(:168-220): 剥「节」→ 逗号/分号分段 →
/// 范围串 / 偶数长度补零串 / 纯数字单节, 显式坐标 1..=366。
pub(crate) fn parse_section_ranges(s0: &str) -> Vec<(i32, i32)> {
    let s = c::trim(&s0.replace('节', "")).to_string();
    if c::is_blank(&s) {
        return Vec::new();
    }
    let mut out = Vec::new();
    for seg in c::split_chars(&s, &[',', '，', ';', '；']) {
        let t = c::trim(&seg).to_string();
        if t.is_empty() {
            continue;
        }
        if t.contains('-') {
            let parts = c::split_limit2(&t, '-');
            let a = c::to_int(c::trim(&parts[0]));
            let b = parts.get(1).and_then(|p| c::to_int(c::trim(p)));
            if let (Some(a), Some(b)) = (a, b) {
                if (1..=c::BOUND).contains(&a) && (a..=c::BOUND).contains(&b) {
                    out.push((a, b));
                }
            }
            continue;
        }
        let digits = c::filter_java_digits(&t);
        if digits.is_empty() {
            continue;
        }
        let dlen = digits.encode_utf16().count();
        if dlen >= 2 && dlen.is_multiple_of(2) && digits.starts_with('0') {
            let du: Vec<u16> = digits.encode_utf16().collect();
            let mut i = 0;
            let mut ok = true;
            let mut nums = Vec::new();
            while i + 1 < du.len() {
                let piece = String::from_utf16_lossy(&du[i..i + 2]);
                match c::to_int(&piece) {
                    Some(v) if (1..=c::BOUND).contains(&v) => nums.push(v),
                    _ => {
                        ok = false;
                        break;
                    }
                }
                i += 2;
            }
            if ok && nums.len() >= 2 {
                let mut k = 0;
                while k + 1 < nums.len() {
                    if nums[k + 1] >= nums[k] {
                        out.push((nums[k], nums[k + 1]));
                    }
                    k += 2;
                }
            } else if ok && nums.len() == 1 {
                out.push((nums[0], nums[0]));
            }
            continue;
        }
        if let Some(v) = c::to_int(&digits) {
            if (1..=c::BOUND).contains(&v) {
                out.push((v, v));
            }
        }
    }
    out
}

fn xqjmc_to_int(o: &Map<String, Value>) -> Option<i32> {
    let s = c::trim(&c::opt_string(o, "xqjmc")).to_string();
    let groups = c::match_entire("(?:星期|周)([一二三四五六日天])", &s)?;
    let day = groups.get(1)?.clone();
    let ch = day.chars().next()?;
    let idx = "一二三四五六日天".chars().position(|x| x == ch)? as i32;
    Some(if idx >= 6 { 7 } else { idx + 1 })
}

/// parseWeekStr(:243-271): 完整外层 {} 剥除 / 全角括号归一 / 位图 /
/// 分段全串匹配, 任一段非法即整体为空(禁造默认学期)。
pub(crate) fn parse_week_str(s0: &str) -> Vec<(i32, i32, i32)> {
    let raw = c::trim(s0);
    // 递延边缘差异(审查 F6): UTF-16 长度 >= 2 守卫使单字符 "{" 走原串路径;
    // 基线 Kotlin substring(1, length-1) 在单字符时抛 IndexOutOfBounds,
    // registry 捕获后整页为空。病态输入下行为不同, 本轮只记档不改行为。
    let stripped = if raw.starts_with('{') && raw.ends_with('}') && raw.encode_utf16().count() >= 2
    {
        let u: Vec<u16> = raw.encode_utf16().collect();
        String::from_utf16_lossy(&u[1..u.len() - 1])
    } else {
        raw.to_string()
    };
    let s = c::trim(&stripped.replace('（', "(").replace('）', ")")).to_string();
    if c::is_blank(&s) {
        return Vec::new();
    }
    let slen = s.encode_utf16().count();
    if slen >= 10 && s.chars().all(|ch| ch == '0' || ch == '1') {
        if slen > c::BOUND as usize {
            return Vec::new();
        }
        let weeks: Vec<i32> = s
            .chars()
            .enumerate()
            .filter(|(_, ch)| *ch == '1')
            .map(|(i, _)| i as i32 + 1)
            .collect();
        return bits_to_ranges(&weeks);
    }
    let pattern = r"(?:第\s*)?(\d+)\s*(?:-\s*(\d+))?\s*(?:周\s*)?(?:(?:\(([单双])(?:周)?\)|([单双])(?:周)?)\s*)?(?:周)?";
    let mut result = Vec::new();
    for part in c::split_chars(&s, &[',', '，', ';', '；']) {
        let groups = match c::match_entire(pattern, c::trim(&part)) {
            Some(g) => g,
            None => return Vec::new(),
        };
        let Some(start) = c::to_int(&groups[1]) else {
            return Vec::new();
        };
        let end_text = &groups[2];
        let end = if end_text.is_empty() {
            start
        } else {
            match c::to_int(end_text) {
                Some(v) => v,
                None => return Vec::new(),
            }
        };
        if !(1..=c::BOUND).contains(&start) || !(start..=c::BOUND).contains(&end) {
            return Vec::new();
        }
        let parity = if groups[3].is_empty() {
            groups[4].clone()
        } else {
            groups[3].clone()
        };
        let ty = match parity.as_str() {
            "单" => 1,
            "双" => 2,
            _ => 0,
        };
        result.push((start, end, ty));
    }
    result
}

fn bits_to_ranges(weeks: &[i32]) -> Vec<(i32, i32, i32)> {
    if weeks.is_empty() {
        return Vec::new();
    }
    let mut result = Vec::new();
    let mut i = 0;
    while i < weeks.len() {
        let start = weeks[i];
        let mut end = start;
        if i + 1 < weeks.len() && weeks[i + 1] - start == 2 {
            end = weeks[i + 1];
            let mut k = i + 1;
            while k + 1 < weeks.len() && weeks[k + 1] - weeks[k] == 2 {
                k += 1;
                end = weeks[k];
            }
            let ty = if start % 2 == 1 { 1 } else { 2 };
            result.push((start, end, ty));
            i = k + 1;
        } else if i + 1 < weeks.len() && weeks[i + 1] - start == 1 {
            end = weeks[i + 1];
            let mut k = i + 1;
            while k + 1 < weeks.len() && weeks[k + 1] - weeks[k] == 1 {
                k += 1;
                end = weeks[k];
            }
            result.push((start, end, 0));
            i = k + 1;
        } else {
            result.push((start, end, 0));
            i += 1;
        }
    }
    result
}

// ─── HTML 表格解析(兜底) ─────────────────────────────────

const NODE_PATTERN: &str = r"\(\d+(?:-\d+)?节\)";

fn parse_html_table(source: &str) -> Vec<Course> {
    let doc = scraper::Html::parse_document(source);
    let root = doc.root_element();

    if let Some(table1) = c::by_id(root, "table1") {
        let result = parse_table1_festival_view(table1);
        if !result.is_empty() {
            return result;
        }
    }
    if let Some(grid) = c::by_id(root, "kbgrid_table_0") {
        let result = parse_kbgrid_table0(grid);
        if !result.is_empty() {
            return result;
        }
    }
    if let Some(list) = c::by_id(root, "kblist_table") {
        let result = parse_kblist_table(list);
        if !result.is_empty() {
            return result;
        }
    }
    let container = c::by_id(root, "kbtable")
        .or_else(|| c::by_id(root, "kbgrid"))
        .or_else(|| c::element_select_first(root, "table.el-table__body"))
        .or_else(|| c::element_select_first(root, ".kbcapi-table"))
        .or_else(|| c::element_select_first(root, "[id*=kb]"));
    if let Some(container) = container {
        let result = parse_kbcontent_container(container);
        if !result.is_empty() {
            return result;
        }
    }
    super::qz_generate_total(source)
}

fn parse_table1_festival_view(table: scraper::ElementRef<'_>) -> Vec<Course> {
    let mut result = Vec::new();
    for tr in c::by_tag(table, "tr") {
        for td in c::by_tag(tr, "td") {
            let td_id = td.value().attr("id").unwrap_or("");
            if td_id.is_empty() {
                continue;
            }
            let first = td_id
                .encode_utf16()
                .next()
                .map(|u| String::from_utf16_lossy(&[u]))
                .unwrap_or_default();
            let Some(day) = c::to_int(&first) else {
                continue;
            };
            if !(1..=7).contains(&day) {
                continue;
            }
            for div in c::by_tag(td, "div") {
                let course_text = c::trim(&c::text(div)).to_string();
                if course_text.encode_utf16().count() <= 1 {
                    continue;
                }
                let course_name =
                    c::trim(&c::elements_text(&c::by_class(div, "title"))).to_string();
                if course_name.is_empty() {
                    continue;
                }
                let mut teacher = String::new();
                let mut room = String::new();
                let mut time_str = String::new();
                let mut credit = 0f32;
                let mut note = String::new();
                for p in c::by_tag(div, "p") {
                    let title_element = c::by_attr(p, "title").into_iter().next();
                    let mut label = title_element
                        .map(|t| c::trim(t.value().attr("title").unwrap_or("")).to_string())
                        .unwrap_or_default();
                    if label.is_empty() {
                        label = title_element
                            .map(|t| {
                                c::trim(t.value().attr("data-original-title").unwrap_or(""))
                                    .to_string()
                            })
                            .unwrap_or_default();
                    }
                    let ptext = || c::trim(&c::text(p)).to_string();
                    match label.as_str() {
                        "教师" => teacher = ptext(),
                        "上课地点" => room = ptext(),
                        "节/周" | "周/节" => time_str = ptext(),
                        "学分" => {
                            credit = c::to_float(&ptext())
                                .filter(|v| v.is_finite() && *v >= 0.0)
                                .unwrap_or(0.0);
                        }
                        "选课备注" => note = ptext(),
                        _ => {}
                    }
                }
                if time_str.is_empty() {
                    continue;
                }
                let schedule = time_str.replace('（', "(").replace('）', ")");
                let Some((_, groups, _, end)) = c::regex_find(r"\(([^()]*)节\)", &schedule) else {
                    continue;
                };
                let nodes = parse_section_ranges(&groups[1]);
                if nodes.is_empty() {
                    continue;
                }
                let week_text = &schedule[end..];
                let ranges = parse_week_str(week_text);
                for &(sw, ew, ty) in &ranges {
                    for &(sn, en) in &nodes {
                        let mut course =
                            Course::new(&course_name, &room, &teacher, day, sn, en, sw, ew);
                        course.course_type = ty;
                        course.credit = credit;
                        course.note = note.clone();
                        result.push(course);
                    }
                }
            }
        }
    }
    result
}

fn parse_kbgrid_table0(table: scraper::ElementRef<'_>) -> Vec<Course> {
    let mut result = Vec::new();
    for tr in c::by_tag(table, "tr") {
        for td in c::by_tag(tr, "td") {
            let td_id = td.value().attr("id").unwrap_or("");
            if td_id.is_empty() {
                continue;
            }
            let Some(day) = c::to_int(td_id.split('-').next().unwrap_or("")) else {
                continue;
            };
            if !(1..=7).contains(&day) {
                continue;
            }
            for tc in c::by_class(td, "timetable_con") {
                let name = c::by_class(tc, "title")
                    .into_iter()
                    .next()
                    .map(|t| c::trim(&c::text(t)).to_string())
                    .unwrap_or_default();
                if name.is_empty() {
                    continue;
                }
                let p_list = c::by_tag(tc, "p");
                if p_list.len() < 3 {
                    continue;
                }
                let info_fonts = c::by_tag(p_list[0], "font");
                let info_str = c::trim(
                    &info_fonts
                        .get(1)
                        .map(|f| c::text(*f))
                        .unwrap_or_else(|| c::text(p_list[0])),
                )
                .to_string();
                let position = c::trim(&c::text(p_list[1])).to_string();
                let teacher = c::trim(&c::text(p_list[2])).to_string();

                let Some((whole, _, _, _)) = c::regex_find(NODE_PATTERN, &info_str) else {
                    continue;
                };
                let inner = whole[1..].strip_suffix("节)").unwrap_or("");
                let nodes: Vec<&str> = inner.split('-').collect();
                let Some(start_node) = c::to_int(nodes[0]) else {
                    continue;
                };
                let end_node = if nodes.len() == 1 {
                    start_node
                } else {
                    match c::to_int(nodes[1]) {
                        Some(v) => v,
                        None => continue,
                    }
                };
                if !(1..=c::BOUND).contains(&start_node)
                    || !(start_node..=c::BOUND).contains(&end_node)
                {
                    continue;
                }
                let re = c::java_regex(NODE_PATTERN);
                let week_str = c::trim(&re.replace_all(&info_str, "")).to_string();
                let ranges = parse_week_str(&week_str);
                if ranges.is_empty() {
                    continue;
                }
                for &(sw, ew, ty) in &ranges {
                    let mut course = Course::new(
                        &name, &position, &teacher, day, start_node, end_node, sw, ew,
                    );
                    course.course_type = ty;
                    result.push(course);
                }
            }
        }
    }
    result
}

fn parse_kblist_table(table: scraper::ElementRef<'_>) -> Vec<Course> {
    let mut result = Vec::new();
    for (index, tbody) in c::by_tag(table, "tbody").into_iter().enumerate() {
        if index == 0 {
            continue;
        }
        if index > 7 {
            break;
        }
        let day = index as i32;
        for tr in c::by_tag(tbody, "tr") {
            let tds = c::by_tag(tr, "td");
            if tds.len() < 2 {
                continue;
            }
            let section_str = c::trim(&c::text(tds[0])).to_string();
            if section_str.is_empty() {
                continue;
            }
            let nodes = c::split_limit2(&section_str, '-');
            let Some(start_node) = c::to_int(c::trim(&nodes[0])) else {
                continue;
            };
            let end_node = if nodes.len() == 1 {
                start_node
            } else {
                match c::to_int(c::trim(&nodes[1])) {
                    Some(v) => v,
                    None => continue,
                }
            };
            if !(1..=c::BOUND).contains(&start_node) || !(start_node..=c::BOUND).contains(&end_node)
            {
                continue;
            }
            let name = c::by_class(tds[1], "title")
                .into_iter()
                .next()
                .map(|t| c::trim(&c::text(t)).to_string())
                .unwrap_or_default();
            if name.is_empty() {
                continue;
            }
            let all_text = c::text(tds[1]);
            let week_str =
                c::regex_find_java_dollar(r"周数\s*[：:]\s*(.+?)(?=上课地点|教师|$)", &all_text)
                    .map(|(_, g, _, _)| c::trim(&g[1]).to_string())
                    .unwrap_or_default();
            let room = c::regex_find_java_dollar(r"上课地点\s*[：:]\s*(.+?)(?=教师|$)", &all_text)
                .map(|(_, g, _, _)| c::trim(&g[1]).to_string())
                .unwrap_or_default();
            let teacher = c::regex_find_java_dollar(r"教师[\s　]*[：:]\s*(.+?)$", &all_text)
                .map(|(_, g, _, _)| c::trim(&g[1]).to_string())
                .unwrap_or_default();
            if week_str.is_empty() {
                continue;
            }
            let ranges = parse_week_str(&week_str);
            if ranges.is_empty() {
                continue;
            }
            for &(sw, ew, ty) in &ranges {
                let mut course =
                    Course::new(&name, &room, &teacher, day, start_node, end_node, sw, ew);
                course.course_type = ty;
                result.push(course);
            }
        }
    }
    result
}

fn parse_kbcontent_container(container: scraper::ElementRef<'_>) -> Vec<Course> {
    let mut result = Vec::new();
    let mut node_count = 0i32;
    for tr in c::by_tag(container, "tr") {
        let tds = c::by_tag(tr, "td");
        if tds.is_empty() {
            continue;
        }
        let first_cell_text = c::trim(&c::text(tds[0])).to_string();
        let is_section_header = first_cell_text.contains('节')
            && tds
                .iter()
                .all(|td| c::by_class(*td, "kbcontent").is_empty());
        if is_section_header {
            continue;
        }
        node_count += 1;
        let mut day = 0;
        for td in &tds {
            day += 1;
            for cell in c::by_class(*td, "kbcontent") {
                let html = cell.inner_html();
                if c::is_blank(&html) {
                    continue;
                }
                for part in html.split("-----") {
                    result.extend(parse_cell(c::trim(part), day, node_count));
                }
            }
        }
    }
    result
}

fn parse_cell(html: &str, day: i32, node_count: i32) -> Vec<Course> {
    let before_font = html.split("<font").next().unwrap_or("");
    let name = sleepy_core::wakeup::compat::html::parse_text(c::trim(before_font));
    if c::is_blank(&name) {
        return Vec::new();
    }
    let cell_doc = scraper::Html::parse_document(html);
    let root = cell_doc.root_element();
    let teacher = c::trim(&c::elements_text(&c::by_attr_value(root, "title", "老师"))).to_string();
    let room = c::trim(&c::elements_text(&c::by_attr_value(root, "title", "教室"))).to_string();
    let week_full = c::elements_text(&c::by_attr_value(root, "title", "周次(节次)"));
    let week_str = week_full.split("(周)").next().unwrap_or("").to_string();
    let ranges = parse_week_str(&week_str);
    let node = node_count * 2 - 1;
    ranges
        .iter()
        .map(|&(sw, ew, ty)| {
            let mut course = Course::new(&name, &room, &teacher, day, node, node + 1, sw, ew);
            course.course_type = ty;
            course
        })
        .collect()
}

/// confidence(:634-642): 静态锚, 禁调 generate。
pub fn confidence(source: &str) -> i32 {
    let lower = c::lowercase(source);
    if lower.contains("zftal-ui-") || lower.contains("\"kblist\"") {
        100
    } else if lower.contains("kblist_table") {
        80
    } else if lower.contains("kbtable") || lower.contains("kbgrid") {
        70
    } else {
        0
    }
}

pub fn matched_features(source: &str) -> Vec<String> {
    let lower = c::lowercase(source);
    let mut out = Vec::new();
    if lower.contains("\"kblist\"") {
        out.push("kbList".to_string());
    }
    if lower.contains("kbgrid_table_0") {
        out.push("kbgrid_table_0".to_string());
    }
    if lower.contains("kblist_table") {
        out.push("kblist_table".to_string());
    }
    out
}
