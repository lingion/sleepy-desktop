//! JwOldZfParser.kt(470 行, b356e2349)直译: type 0 先走 JwZfVariantHtml.parse,
//! 表格链 Table1 → kbgrid_table → table1 → table.blacktab → 含"星期一"首个 table;
//! 行头"第N节"首段解析(G6), (N-M节) 写回 startNode(G1), result[1]=step(G12),
//! hasTypeFlag 每课复位(G3) 与末尾 token 边界守卫(G4) 按基线保留。
//! Kotlin 未捕获异常点按基线保留(fix1 F6): 属性分支 size==3 越界读 split[4]
//! (=IndexOutOfBoundsException)与 "节/" 位于串首 substring(-1,0)
//! (=StringIndexOutOfBoundsException)均映射 Err, 由 registry exception 字段
//! 输出; 整次解析异常终止, 已积累部分课程一并丢弃, 不产残缺课表。

use ego_tree::NodeId;
use scraper::{ElementRef, Html};

use crate::course::Course;

use super::common as c;
use super::zf_variant;

const OTHER_HEADER: [&str; 13] = [
    "时间", "星期一", "星期二", "星期三", "星期四", "星期五", "星期六", "星期日",
    "早晨", "上午", "下午", "晚上", "中午",
];

const COURSE_PROPERTY: [&str; 47] = [
    "任选", "限选", "实践选修", "必修课", "选修课", "必修", "选修", "专基", "专选",
    "公必", "公选", "义修", "选", "必", "主干", "专限", "公基", "值班", "通选",
    "思政必", "思政选", "自基必", "自基选", "语技必",
    "语技选", "体育必", "体育选", "专业基础课", "双创必", "双创选",
    "新生必", "新生选", "学科必修", "学科选修",
    "通识必修", "通识选修", "公共基础", "第二课堂",
    "学科实践", "专业实践", "专业必修", "辅修", "专业选修",
    "外语", "方向", "专业必修课", "全选",
];

const CHINESE_WEEK_LIST: [&str; 8] = ["", "周一", "周二", "周三", "周四", "周五", "周六", "周日"];

fn cn_num(value: &str) -> Option<i32> {
    Some(match value {
        "一" => 1, "二" => 2, "三" => 3, "四" => 4, "五" => 5, "六" => 6, "日" => 7,
        "七" => 7, "八" => 8, "九" => 9, "十" => 10, "十一" => 11, "十二" => 12,
        "十三" => 13, "十四" => 14, "十五" => 15, "十六" => 16, "十七" => 17,
        "十八" => 18, "十九" => 19, "二十" => 20,
        _ => return None,
    })
}

fn get_week_from_chinese(chinese_week: &str) -> i32 {
    if let Some(idx) = CHINESE_WEEK_LIST.iter().position(|w| *w == chinese_week) {
        if idx > 0 {
            return idx as i32;
        }
    }
    if chinese_week == "周天" { 7 } else { 0 }
}

fn get_node_str(node: i32) -> &'static str {
    match node {
        1 => "一", 2 => "二", 3 => "三", 4 => "四", 5 => "五", 6 => "六", 7 => "七",
        8 => "八", 9 => "九", 10 => "十", 11 => "十一", 12 => "十二", 13 => "十三",
        14 => "十四", 15 => "十五", 16 => "十六",
        _ => "",
    }
}

fn is_course_property(value: &str) -> bool {
    if COURSE_PROPERTY.contains(&value) {
        return true;
    }
    let count = value.chars().count();
    (1..=2).contains(&count) && value.chars().all(|ch| ch.is_ascii_alphabetic())
}

/// Kotlin substring(1, len-1) 对位: 剥首尾一个 UTF-16 单元(此处字符均 BMP)。
fn strip_first_last(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() < 2 {
        return String::new();
    }
    chars[1..chars.len() - 1].iter().collect()
}

/// Kotlin split(delim) 后 dropLastWhile { isEmpty }。
fn split_literal_drop_trailing(s: &str, delim: &str) -> Vec<String> {
    let mut parts: Vec<String> = if delim.is_empty() {
        vec![s.to_string()]
    } else {
        s.split(delim).map(str::to_string).collect()
    };
    while parts.last().map(|p| p.is_empty()).unwrap_or(false) {
        parts.pop();
    }
    parts
}

fn parse_header_node_string(s: &str) -> i32 {
    if c::match_entire("第.*节", s).is_none() {
        return -1;
    }
    let raw = strip_first_last(s);
    let first_seg = raw
        .split(['-', '—', '~', ','])
        .next()
        .unwrap_or("")
        .to_string();
    let first_seg = c::trim(&first_seg);
    let first_seg = first_seg.strip_prefix("第").unwrap_or(first_seg);
    let first_seg = first_seg.strip_suffix("节").unwrap_or(first_seg);
    if first_seg.is_empty() {
        return -1;
    }
    c::to_int(first_seg).or_else(|| cn_num(first_seg)).unwrap_or(-1)
}

/// Kotlin countStr(str1, str2): 循环口径逐句对位。基线缺陷保留:
/// 空 haystack 时 indexOf 返回 -1 恰等于 length-1(-1), 末段判真计 1。
fn count_str(haystack: &str, needle: &str) -> i32 {
    let chars: Vec<char> = haystack.chars().collect();
    let needle_chars: Vec<char> = needle.chars().collect();
    let len = chars.len() as i64;
    let mut times = 0;
    let mut start_index = 0i64;
    let mut find_index = find_chars(&chars, &needle_chars, start_index);
    while find_index != -1 && find_index != len - 1 {
        times += 1;
        start_index = find_index + 1;
        find_index = find_chars(&chars, &needle_chars, start_index);
    }
    if find_index == len - 1 {
        times += 1;
    }
    times
}

fn find_chars(haystack: &[char], needle: &[char], from: i64) -> i64 {
    if needle.is_empty() {
        return if from >= 0 && from <= haystack.len() as i64 { from } else { -1 };
    }
    if from < 0 || from as usize + needle.len() > haystack.len() {
        return -1;
    }
    ((from as usize)..=haystack.len() - needle.len())
        .find(|&i| haystack[i..i + needle.len()] == *needle)
        .map(|i| i as i64)
        .unwrap_or(-1)
}

fn strip_anchor_tag(s: &str) -> String {
    let mut t = s.to_string();
    if t.starts_with("<a") {
        t = match t.find('>') {
            Some(gt) => t[gt + 1..].to_string(),
            None => t[2..].to_string(),
        };
    }
    t
}

fn substring_before_last(s: &str, delim: &str) -> String {
    match s.rfind(delim) {
        Some(i) => s[..i].to_string(),
        None => s.to_string(),
    }
}

fn substring_after(s: &str, delim: &str) -> String {
    match s.find(delim) {
        Some(i) => s[i + delim.len()..].to_string(),
        None => s.to_string(),
    }
}

#[derive(Debug, Clone)]
struct ImportBean {
    name: String,
    time_info: String,
    teacher: String,
    room: String,
    start_node: i32,
    c_day: i32,
    span: i32,
}

fn parse_import_bean(c_day: i32, html: &str, node: i32) -> Result<Vec<ImportBean>, String> {
    let mut courses = Vec::new();
    let mut is_abnormal = false;
    let inner = substring_before_last(html, "</td>");
    // Kotlin split(字面量) 保留空段(无 dropLastWhile), 逐句对位。
    let course_splits: Vec<String> = if inner.contains("<br><br><br>") {
        is_abnormal = true;
        inner.split("<br><br><br>").map(str::to_string).collect()
    } else {
        inner.split("<br><br>").map(str::to_string).collect()
    };
    for course_str in course_splits {
        let body = substring_after(&course_str, "\">");
        let body = substring_before_last(&body, "</a>");
        let split: Vec<String> = body.split("<br>")
            .map(|p| strip_anchor_tag(c::trim(&p)))
            .collect();
        if split.len() < 3 {
            continue;
        }
        let temp = if is_course_property(&split[1]) {
            if split.len() == 4 {
                ImportBean {
                    start_node: node,
                    name: split[0].clone(),
                    time_info: split[2].clone(),
                    room: split[3].clone(),
                    teacher: String::new(),
                    c_day,
                    span: 1,
                }
            } else {
                // 基线 size==3 时先读 split[4] 抛 IndexOutOfBoundsException;
                // fix1 F6: 映射 Err 终止整次解析, 禁静默跳过。
                if split.len() < 5 {
                    return Err(format!(
                        "IndexOutOfBoundsException: Index 4 out of bounds for length {}",
                        split.len()
                    ));
                }
                ImportBean {
                    start_node: node,
                    name: split[0].clone(),
                    time_info: split[2].clone(),
                    room: split[4].clone(),
                    teacher: split[3].clone(),
                    c_day,
                    span: 1,
                }
            }
        } else if split.len() == 3 {
            if !is_abnormal {
                ImportBean {
                    start_node: node,
                    name: split[0].clone(),
                    time_info: split[1].clone(),
                    room: split[2].clone(),
                    teacher: String::new(),
                    c_day,
                    span: 1,
                }
            } else {
                ImportBean {
                    start_node: node,
                    name: split[0].clone(),
                    time_info: split[1].clone(),
                    room: String::new(),
                    teacher: split[2].clone(),
                    c_day,
                    span: 1,
                }
            }
        } else {
            ImportBean {
                start_node: node,
                name: split[0].clone(),
                time_info: split[1].clone(),
                room: split[3].clone(),
                teacher: split[2].clone(),
                c_day,
                span: 1,
            }
        };
        courses.push(temp);
    }
    Ok(courses)
}

fn parse_import_bean1(c_day: i32, source: &str, node: i32) -> Vec<ImportBean> {
    let mut courses = Vec::new();
    let split = split_literal_drop_trailing(source, " ");
    let mut pre_index: i64 = -1;
    let mut has_type_flag = false;
    let len = split.len();
    for i in 0..len {
        if split[i].contains('{') && split[i].contains('}') {
            if pre_index != -1 {
                let pre = pre_index as usize;
                if pre < 1 {
                    pre_index = i as i64;
                    continue;
                }
                if is_course_property(&split[pre - 1]) {
                    has_type_flag = true;
                }
                let name = if has_type_flag && pre >= 2 { split[pre - 2].clone() } else { split[pre - 1].clone() };
                let mut temp = ImportBean {
                    start_node: node,
                    name,
                    time_info: split[pre].clone(),
                    room: String::new(),
                    teacher: String::new(),
                    c_day,
                    span: 1,
                };
                if i as i64 - pre as i64 - 2 == 1 {
                    if pre + 1 < len {
                        temp.teacher = split[pre + 1].clone();
                    }
                } else {
                    if pre + 1 < len {
                        temp.teacher = split[pre + 1].clone();
                    }
                    if pre + 2 < len {
                        temp.room = split[pre + 2].clone();
                    }
                }
                courses.push(temp);
                has_type_flag = false;
                pre_index = i as i64;
            } else {
                pre_index = i as i64;
            }
        }
        if i == len - 1 {
            if pre_index < 1 {
                continue;
            }
            let pre = pre_index as usize;
            if is_course_property(&split[pre - 1]) {
                has_type_flag = true;
            }
            let name = if has_type_flag && pre >= 2 { split[pre - 2].clone() } else { split[pre - 1].clone() };
            let mut temp = ImportBean {
                start_node: node,
                name,
                time_info: split[pre].clone(),
                room: String::new(),
                teacher: String::new(),
                c_day,
                span: 1,
            };
            if i as i64 - pre as i64 == 1 {
                if pre + 1 < len {
                    temp.teacher = split[pre + 1].clone();
                }
            } else {
                if pre + 1 < len {
                    temp.teacher = split[pre + 1].clone();
                }
                if pre + 2 < len {
                    temp.room = split[pre + 2].clone();
                }
            }
            courses.push(temp);
            has_type_flag = false;
        }
    }
    courses
}

/// 返回 [day, step, startWeek, endWeek, type]; G1 写回 bean.start_node。
fn parse_time(bean: &mut ImportBean, time: &str, source: &str) -> Result<[i32; 5], String> {
    let mut result = [0i32; 5];
    if time.starts_with('周') {
        let head: String = time.chars().take(2).collect();
        let idx = get_week_from_chinese(&head);
        if idx > 0 {
            result[0] = idx;
        }
    }
    if result[0] == 0 {
        let marker = format!(">第{}节</td>", bean.start_node);
        let mut start_index = source.find(&marker);
        if start_index.is_none() {
            let marker = format!(">第{}节</td>", get_node_str(bean.start_node));
            start_index = source.find(&marker);
        }
        if let Some(start) = start_index {
            if let Some(rel) = source[start..].find(&bean.name) {
                let end = start + rel;
                result[0] = count_str(&source[start..end], "Center");
            }
        }
    }

    let mut step = 0i32;
    if time.contains("节/") {
        let num_locate = time.find("节/").unwrap_or(0);
        // 基线 substring(numLocate-1, numLocate): numLocate==0 时 substring(-1,0)
        // 抛 StringIndexOutOfBoundsException(fix1 F6 映射 Err)。
        if num_locate == 0 {
            return Err(format!(
                "StringIndexOutOfBoundsException: begin -1, end 0, length {}",
                time.chars().count()
            ));
        }
        let start = time[..num_locate].chars().next_back().map(|ch| ch.len_utf8()).unwrap_or(0);
        let prev = &time[num_locate - start..num_locate];
        step = c::to_int(prev).unwrap_or(0);
    } else if time.contains(',') {
        step = 1 + time.matches(',').count() as i32;
    } else if time.contains(&format!("第{}节", bean.start_node)) {
        step = 1;
    }
    if step == 0 {
        if let Some((whole, _, _, _)) = c::regex_find(r"\(\d{1,2}[-]*\d*节", time) {
            let nodes = split_literal_drop_trailing(&strip_first_last(&whole), "-");
            if !nodes.is_empty() {
                bean.start_node = c::to_int(&nodes[0]).unwrap_or(bean.start_node);
            }
            if nodes.len() > 1 {
                let s = c::to_int(&nodes[0]).unwrap_or(bean.start_node);
                let e = c::to_int(&nodes[1]).unwrap_or(s);
                step = e - s + 1;
            }
        }
    }
    if step == 0 {
        step = bean.span;
    }
    result[1] = step;

    let mut start_week = 1i32;
    let mut end_week = 20i32;
    let mut found = false;
    if let Some((whole, _, _, _)) = c::regex_find(r"\{第\d{1,2}[-]*\d*周", time) {
        found = true;
        // 基线 substring(2, len-1): 剥掉前导 "{第" 两字与末尾 "周"。
        let chars: Vec<char> = whole.chars().collect();
        let body: String = if chars.len() > 3 { chars[2..chars.len() - 1].iter().collect() } else { String::new() };
        let weeks = split_literal_drop_trailing(&body, "-");
        if !weeks.is_empty() {
            if let Some(v) = c::to_int(&weeks[0]) {
                start_week = v;
                result[2] = v;
                result[3] = v;
            }
        }
        if weeks.len() > 1 {
            if let Some(v) = c::to_int(&weeks[1]) {
                end_week = v;
                result[3] = v;
            }
        }
    }
    if !found {
        result[2] = start_week;
        result[3] = end_week;
    }

    if time.contains("单周") {
        result[4] = 1;
    } else if time.contains("双周") {
        result[4] = 2;
    }
    Ok(result)
}

fn import_list_to_courses(mut beans: Vec<ImportBean>, source: &str) -> Result<Vec<Course>, String> {
    let mut out = Vec::new();
    for i in 0..beans.len() {
        let time_info = beans[i].time_info.clone();
        let bean = &mut beans[i];
        let time = parse_time(bean, &time_info, source)?;
        let head: String = time_info.chars().take(2).collect();
        let day = if time_info.chars().count() >= 2 && get_week_from_chinese(&head) > 0 {
            time[0]
        } else {
            bean.c_day
        };
        let mut course = Course::new(
            &bean.name,
            &bean.room,
            &bean.teacher,
            day,
            bean.start_node,
            bean.start_node + time[1] - 1,
            time[2],
            time[3],
        );
        course.course_type = time[4];
        out.push(course);
    }
    Ok(out)
}

fn closest_table(el: ElementRef<'_>) -> Option<NodeId> {
    let mut current = el.parent();
    while let Some(node) = current {
        if let Some(e) = ElementRef::wrap(node) {
            if e.value().name() == "table" {
                return Some(e.id());
            }
        }
        current = node.parent();
    }
    None
}

fn pick_table_by_monday(root: ElementRef<'_>) -> Option<ElementRef<'_>> {
    c::by_tag(root, "table").into_iter().find(|t| {
        let text = c::text(*t);
        text.contains("星期一")
            && !matches!(t.value().attr("id"), Some("kbtable") | Some("timetable"))
            && c::element_select(*t, ".kbcontent, .kbcontent1").is_empty()
    })
}

/// 兼容接缝(Vec): mod.rs old_zf_generate 与 jw-3 zf_variant 现有签名消费。
/// 异常通道收口在 generate_result; 本包装仅把 Err 收敛为空表, 不产残缺课表。
/// Table6 重写路径要透出异常需 zf_variant 侧签名升级(jw-3 所有), 记 NEEDS_CONTEXT。
pub fn generate(source: &str, ty: i32) -> Vec<Course> {
    generate_result(source, ty).unwrap_or_default()
}

/// 正式入口: 两个基线异常点映射 Err, registry zf 臂输出 exception 字段,
/// 整次解析终止, 已积累部分课程丢弃(cf_new 先例)。
pub fn generate_result(source: &str, ty: i32) -> Result<Vec<Course>, String> {
    if ty == 0 {
        if let Some(courses) = zf_variant::parse(source) {
            return Ok(courses);
        }
    }
    let doc = Html::parse_document(source);
    let root = doc.root_element();
    let table1 = c::by_id(root, "Table1")
        .or_else(|| c::by_id(root, "kbgrid_table"))
        .or_else(|| c::by_id(root, "table1"))
        .or_else(|| c::element_select_first(root, "table.blacktab"))
        .or_else(|| pick_table_by_monday(root));
    let Some(table1) = table1 else { return Ok(Vec::new()) };
    let trs: Vec<ElementRef<'_>> = c::by_tag(table1, "tr").into_iter()
        .filter(|tr| closest_table(*tr) == Some(table1.id()))
        .collect();
    let mut beans: Vec<ImportBean> = Vec::new();
    let mut node = -1i32;
    let mut occupied_through = [-1i32; 8];
    for (row_index, tr) in trs.iter().enumerate() {
        let tds: Vec<ElementRef<'_>> = tr.children().filter_map(ElementRef::wrap)
            .filter(|td| td.value().name() == "td").collect();
        let mut count_flag = false;
        let mut count_day = 0i32;
        for td in tds {
            let course_source = c::trim(&c::text(td)).to_string();
            if OTHER_HEADER.contains(&course_source.as_str()) {
                continue;
            }
            let festival = c::by_class(td, "festival").into_iter().next()
                .and_then(|f| c::to_int(c::trim(&c::text(f))));
            let result = match festival {
                Some(f) if course_source == f.to_string() => f,
                _ => parse_header_node_string(&course_source),
            };
            if result != -1 {
                node = result;
                count_flag = true;
                continue;
            }
            if course_source.chars().count() <= 1 && !count_flag && node <= 0 {
                continue;
            }
            let explicit_day = c::match_entire("([1-7])-[0-9]+", td.value().attr("id").unwrap_or(""))
                .and_then(|g| c::to_int(&g[1]));
            if let Some(day) = explicit_day {
                count_day = day;
            } else {
                count_day += 1;
                while count_day <= 7 && occupied_through[count_day as usize] >= row_index as i32 {
                    count_day += 1;
                }
            }
            if !(1..=7).contains(&count_day) {
                continue;
            }
            let span = c::to_int(td.value().attr("rowspan").unwrap_or(""))
                .filter(|v| *v > 0).unwrap_or(1);
            occupied_through[count_day as usize] = row_index as i32 + span - 1;
            if course_source.chars().count() <= 1 {
                continue;
            }
            let parsed = if ty == 0 {
                parse_import_bean(count_day, &td.inner_html(), node)?
            } else {
                parse_import_bean1(count_day, &course_source, node)
            };
            for mut bean in parsed {
                bean.span = span;
                beans.push(bean);
            }
        }
    }
    let courses = import_list_to_courses(beans, source)?;
    if courses.is_empty() && ty == 0 {
        return generate_result(source, 1);
    }
    Ok(courses)
}

pub fn confidence(source: &str) -> i32 {
    let doc = Html::parse_document(source);
    let root = doc.root_element();
    let table1 = c::by_id(root, "Table1");
    let blacktab = c::element_select_first(root, "table.blacktab");
    let has_week = c::java_regex(r"\{第\d{1,2}[-]*\d*周").is_match(source).unwrap_or(false);
    if (table1.is_some() || blacktab.is_some()) && has_week {
        100
    } else if blacktab.is_some() {
        90
    } else if table1.is_some() {
        70
    } else {
        0
    }
}

pub fn matched_features(source: &str) -> Vec<String> {
    let doc = Html::parse_document(source);
    let root = doc.root_element();
    let mut out = Vec::new();
    if c::by_id(root, "Table1").is_some() {
        out.push("id=Table1".to_string());
    }
    if c::element_select_first(root, "table.blacktab").is_some() {
        out.push("class=blacktab".to_string());
    }
    if source.contains("<a") {
        out.push("<a>课程链接".to_string());
    }
    if c::java_regex(r"\{第\d{1,2}[-]*\d*周").is_match(source).unwrap_or(false) {
        out.push("{第N-M周}".to_string());
    }
    out
}