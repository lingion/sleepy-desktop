//! JwPostgradSchoolParser.kt(622 行, b356e2349)直译: 研究生院 14 协议
//! (xjtu_post/uestc_post/bfa_post/gdbyxy/cupl_post/ysu_post/whu_post/
//! hrbeu_post/shtu_post/ustc_post/xauat_post/zju_post/csv/shuwei_old)。
//! readCourses 分发后 .distinct() 保序去重; confidence: htmlTypes 11 键
//! 非空即 100, 否则各协议特征探测; matchedFeatures = postgrad/{protocol}。
//! 候选表多重集一致性走 table_candidates 单点; 周/节走 week_ranges 单点;
//! zju 显式节次上界走 bounds::explicit_schedule_end。

use std::collections::HashMap;

use scraper::{ElementRef, Html};

use crate::bounds::explicit_schedule_end;
use crate::course::Course;
use crate::orgjson;
use crate::script::grammar;
use crate::script::source::ScriptSource;
use crate::table_candidates::course_table_candidates;
use crate::week_ranges::{school_node_ranges, school_week_ranges};

use super::common as c;
use sleepy_core::wakeup::compat::html as ch;

/// htmlTypes(:12): 11 键, 非空课程即置信 100。
const HTML_TYPES: [&str; 11] = [
    "xjtu_post",
    "uestc_post",
    "bfa_post",
    "gdbyxy",
    "cupl_post",
    "ysu_post",
    "whu_post",
    "hrbeu_post",
    "shtu_post",
    "ustc_post",
    "zju_post",
];

/// readCourses(:17-33): 协议分发 + distinct() 保序去重。
pub fn generate(source: &str, protocol: &str) -> Vec<Course> {
    let raw = match protocol {
        "xjtu_post" => xjtu(source),
        "uestc_post" => uestc(source),
        "bfa_post" => bfa(source),
        "gdbyxy" => gdbyxy(source),
        "cupl_post" => cupl(source),
        "ysu_post" => ysu(source),
        "whu_post" => whu(source),
        "hrbeu_post" => hrbeu(source),
        "shtu_post" => shtu(source),
        "ustc_post" => ustc(source),
        "xauat_post" => xauat(source),
        "zju_post" => zju(source),
        "csv" => csv(source),
        "shuwei_old" => shuwei_old(source),
        _ => Vec::new(),
    };
    let mut out: Vec<Course> = Vec::new();
    for course in raw {
        if !out.contains(&course) {
            out.push(course);
        }
    }
    out
}

/// confidence(:35-51)。
pub fn confidence(source: &str, protocol: &str) -> i32 {
    if HTML_TYPES.contains(&protocol) && !generate(source, protocol).is_empty() {
        return 100;
    }
    let doc = Html::parse_document(source);
    let root = doc.root_element();
    let hit = match protocol {
        "xjtu_post" => ch::select(&doc, "#tbl td[id]").iter().any(|e| ch::text(*e).contains("课程")),
        "uestc_post" => ch::select(&doc, "#tbl td")
            .iter()
            .any(|e| ch::text(*e).chars().filter(|&ch| ch == '/').count() >= 7),
        "bfa_post" => !ch::select(
            &doc,
            "#table .pages-sec-student-scheme-pages-student-timetable-query-timetable-index-tableContent td[_nk]",
        )
        .is_empty(),
        "gdbyxy" => c::by_id(root, "pageRpt").is_some(),
        "cupl_post" => c::by_id(root, "tabCT").is_some(),
        "ysu_post" => !ch::select(&doc, "#DataGrid1, #MainWork_DataGrid1").is_empty(),
        "whu_post" => !ch::select(&doc, ".table_con").is_empty(),
        "hrbeu_post" => !ch::select(&doc, "#StuCul_TimetableQry_TimeTable .WtbodyZlistS").is_empty(),
        "shtu_post" => c::by_id(root, "div-table").is_some(),
        "ustc_post" => c::by_id(root, "tablexskbcx-index-table").is_some(),
        "xauat_post" => !xauat(source).is_empty(),
        "zju_post" => source.contains("kcbForm") && orgjson::strict_array(source).is_some(),
        "csv" => first_line(source).map(|l| l.contains("课程名称") && l.contains("开始节数")).unwrap_or(false),
        "shuwei_old" => !shuwei_old(source).is_empty() || has_shuwei_old_structure(source),
        _ => false,
    };
    if hit {
        100
    } else {
        0
    }
}

/// matchedFeatures(:53)。
pub fn matched_features(source: &str, protocol: &str) -> Vec<String> {
    if confidence(source, protocol) > 0 {
        vec![format!("postgrad/{protocol}")]
    } else {
        Vec::new()
    }
}

/// Kotlin lineSequence().firstOrNull(): 首行(\r\n|\n|\r 切分)。
fn first_line(source: &str) -> Option<String> {
    source.split(['\n', '\r']).next().map(str::to_string)
}

/// Kotlin split(Regex, limit=0): 保留全部空串(含尾空)。
/// 与 Java String.split 不同, Kotlin Regex.split 不剔尾空;
/// hrbeu 的 dropLastWhile(isBlank) 与 zju 的 split.last() 依赖此语义。
fn split_regex(re: &fancy_regex::Regex, text: &str) -> Vec<String> {
    re.split(text)
        .filter_map(Result::ok)
        .map(str::to_string)
        .collect()
}

/// Kotlin substringBefore(char): 未命中返回原串。
fn before(s: &str, delim: char) -> String {
    match s.find(delim) {
        Some(pos) => s[..pos].to_string(),
        None => s.to_string(),
    }
}

/// Kotlin substringAfter(char): 未命中返回原串(missingDelimiterValue = this)。
fn after(s: &str, delim: char) -> String {
    match s.find(delim) {
        Some(pos) => s[pos + delim.len_utf8()..].to_string(),
        None => s.to_string(),
    }
}

/// Kotlin substringAfter(String): 未命中返回原串。
fn after_str(s: &str, delim: &str) -> String {
    match s.find(delim) {
        Some(pos) => s[pos + delim.len()..].to_string(),
        None => s.to_string(),
    }
}

/// afterLabel(:617): substringAfter('：', substringAfter(':', value)).trim()。
fn after_label(value: &str) -> String {
    let out = match value.find('：') {
        Some(pos) => value[pos + '：'.len_utf8()..].to_string(),
        None => after(value, ':'),
    };
    c::trim(&out).to_string()
}

/// weeks(:606-607): 标点归一后 schoolWeekRanges(raw, true)。
fn weeks(raw: &str) -> Vec<(i32, i32, i32)> {
    school_week_ranges(
        &raw.replace(['、', ';', '；'], ",")
            .replace(['~', '～'], "-"),
        true,
    )
}

/// nodes(:609-611): 标点归一 + 剥第/节 trim 后 schoolNodeRanges。
fn nodes(raw: &str) -> Vec<(i32, i32)> {
    let normalized = raw
        .replace('、', ",")
        .replace(['~', '～'], "-")
        .replace("至", "-")
        .replace("到", "-");
    let stripped = normalized.strip_prefix('第').unwrap_or(&normalized);
    let stripped = stripped.strip_suffix('节').unwrap_or(stripped);
    school_node_ranges(c::trim(stripped))
}

/// lines(:613-614): <br> 切段(忽略大小写, 剔尾空), 每段 fragment text trim。
fn lines(html: &str) -> Vec<String> {
    split_regex(c::java_regex(r"(?i)<br\s*/?>"), html)
        .into_iter()
        .map(|piece| ch::parse_text(&piece))
        .collect()
}

/// blocks(:616): 双 <br> 切块(剔尾空)。
fn blocks(html: &str) -> Vec<String> {
    split_regex(c::java_regex(r"(?i)<br\s*/?>\s*<br\s*/?>"), html)
}

/// addSlots(:595-604): name 非 blank、day 1..7; 周×节叉积; 三字段 trim。
fn add_slots(
    out: &mut Vec<Course>,
    name: &str,
    room: &str,
    teacher: &str,
    day: i32,
    node_text: &str,
    week_text: &str,
    credit: f32,
    note: &str,
) {
    if c::is_blank(name) || !(1..=7).contains(&day) {
        return;
    }
    let week_list = weeks(week_text);
    let node_list = nodes(node_text);
    for (first_week, last_week, parity) in week_list {
        for &(first_node, last_node) in &node_list {
            let mut course = Course::new(
                c::trim(name),
                c::trim(room),
                c::trim(teacher),
                day,
                first_node,
                last_node,
                first_week,
                last_week,
            );
            course.course_type = parity;
            course.credit = credit;
            course.note = c::trim(note).to_string();
            out.push(course);
        }
    }
}

/// chineseDay(:618-621): 剥星期/周前缀后映射, 未识别 0。
fn chinese_day(text: &str) -> i32 {
    let trimmed = c::trim(text);
    let stripped = trimmed.strip_prefix("星期").unwrap_or(trimmed);
    let stripped = stripped.strip_prefix('周').unwrap_or(stripped);
    match stripped {
        "一" => 1,
        "二" => 2,
        "三" => 3,
        "四" => 4,
        "五" => 5,
        "六" => 6,
        "日" | "天" | "七" => 7,
        _ => 0,
    }
}

/// chineseNumber(:550-559): 阿拉伯直读; 单字十/一..九; 十位拆分。
fn chinese_number(text: &str) -> Option<i32> {
    if let Some(n) = c::to_int(text) {
        return Some(n);
    }
    let digit = |ch: char| -> Option<i32> {
        match ch {
            '一' => Some(1),
            '二' => Some(2),
            '三' => Some(3),
            '四' => Some(4),
            '五' => Some(5),
            '六' => Some(6),
            '七' => Some(7),
            '八' => Some(8),
            '九' => Some(9),
            _ => None,
        }
    };
    let chars: Vec<char> = text.chars().collect();
    if chars.len() == 1 {
        return if text == "十" {
            Some(10)
        } else {
            digit(chars[0])
        };
    }
    // Kotlin split('十') 保留尾空串: "二十" -> ["二", ""]。
    let split = c::split_chars(text, &['十']);
    if split.len() != 2 {
        return None;
    }
    let tens = if split[0].is_empty() {
        1
    } else {
        let mut it = split[0].chars();
        let single = it.next()?;
        if it.next().is_some() {
            return None;
        }
        digit(single)?
    };
    let ones = if split[1].is_empty() {
        0
    } else {
        let mut it = split[1].chars();
        let single = it.next()?;
        if it.next().is_some() {
            return None;
        }
        digit(single)?
    };
    Some(tens * 10 + ones)
}

/// minute(:543-548): HH:MM matchEntire, 时 0..23 分 0..59。
fn minute(time: &str) -> Option<i32> {
    let groups = c::match_entire(r"([0-9]{1,2}):([0-9]{2})", time)?;
    let hour = c::to_int(&groups[1]).filter(|h| (0..=23).contains(h))?;
    let minute = c::to_int(&groups[2]).filter(|m| (0..=59).contains(m))?;
    Some(hour * 60 + minute)
}

/// expandedWeeks(:539-541): 按奇偶展开, 去重排序。
fn expanded_weeks(ranges: &[(i32, i32, i32)]) -> Vec<i32> {
    let mut out: Vec<i32> = Vec::new();
    for &(start, end, parity) in ranges {
        for week in start..=end {
            if parity == 0 || week % 2 == parity % 2 {
                out.push(week);
            }
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

/// closest("table"): 最近 table 祖先(含自身)的节点身份。
fn nearest_table(el: ElementRef<'_>) -> Option<ego_tree::NodeId> {
    ch::parents(el)
        .into_iter()
        .find(|p| p.value().name() == "table")
        .map(|p| p.id())
}

/// grid(:563-584): tr 直属本表; colspan/rowspan 1..128; 越界/重叠拒整表;
/// rowspan 占位图。GridCell.cell 以 NodeId 承载, 消费时 wrap 回 ElementRef。
struct GridCell {
    cell: ego_tree::NodeId,
    row: usize,
    column: usize,
    width: usize,
    height: usize,
}

fn grid<'a>(table: ElementRef<'a>) -> Option<Vec<GridCell>> {
    let rows: Vec<ElementRef<'a>> = c::by_tag(table, "tr")
        .into_iter()
        .filter(|r| {
            ch::parents(*r)
                .into_iter()
                .find(|p| p.value().name() == "table")
                .map(|p| p.id())
                == Some(table.id())
        })
        .collect();
    let mut occupied: HashMap<usize, Vec<usize>> = HashMap::new();
    let mut result: Vec<GridCell> = Vec::new();
    for (row_index, row) in rows.iter().enumerate() {
        let mut column = 0usize;
        for cell in ch::children_tagged(*row, &["td", "th"]) {
            while occupied
                .get(&row_index)
                .map(|o| o.contains(&column))
                .unwrap_or(false)
            {
                column += 1;
            }
            let span = |key: &str| -> Option<usize> {
                if !ch::has_attr(cell, key) {
                    return Some(1);
                }
                c::to_int(c::trim(&ch::attr(cell, key)))
                    .filter(|n| (1..=128).contains(n))
                    .map(|n| n as usize)
            };
            let width = span("colspan")?;
            let height = span("rowspan")?;
            if column + width > 128 || row_index + height > 128 {
                return None;
            }
            let columns: Vec<usize> = (column..column + width).collect();
            if let Some(occupied_row) = occupied.get(&row_index) {
                if columns.iter().any(|col| occupied_row.contains(col)) {
                    return None;
                }
            }
            for covered in row_index + 1..row_index + height {
                occupied
                    .entry(covered)
                    .or_default()
                    .extend(columns.iter().copied());
            }
            result.push(GridCell {
                cell: cell.id(),
                row: row_index,
                column,
                width,
                height,
            });
            column += width;
        }
    }
    Some(result)
}

/// periodRows(:586-590): 有 td 且无 星期X 格的行按序 1 起编号。
fn period_rows(doc: &Html, cells: &[GridCell]) -> HashMap<usize, i32> {
    let mut rows: Vec<usize> = Vec::new();
    for item in cells {
        if !rows.contains(&item.row) {
            rows.push(item.row);
        }
    }
    let mut out = HashMap::new();
    let mut node = 1;
    for row in rows {
        let group: Vec<&GridCell> = cells.iter().filter(|it| it.row == row).collect();
        let has_td = group
            .iter()
            .any(|it| wrap(doc, it.cell).value().name() == "td");
        let has_day = group.iter().any(|it| {
            let text = ch::text(wrap(doc, it.cell));
            c::match_entire(r"^(?:星期|周)[一二三四五六日天]$", c::trim(&text)).is_some()
        });
        if has_td && !has_day {
            out.insert(row, node);
            node += 1;
        }
    }
    out
}

/// headerDays(:592-593): th 或父 align=center 的格, chineseDay 1..7,
/// 列→日后写覆盖。
fn header_days(doc: &Html, cells: &[GridCell]) -> HashMap<usize, i32> {
    let mut out = HashMap::new();
    for item in cells {
        let el = wrap(doc, item.cell);
        let parent_center = el
            .parent()
            .and_then(ElementRef::wrap)
            .map(|p| c::lowercase(&ch::attr(p, "align")) == "center")
            .unwrap_or(false);
        if el.value().name() != "th" && !parent_center {
            continue;
        }
        let day = chinese_day(&ch::text(el));
        if (1..=7).contains(&day) {
            out.insert(item.column, day);
        }
    }
    out
}

/// GridCell.cell NodeId 回 ElementRef(grid 消费点统一)。
fn wrap<'a>(doc: &'a Html, id: ego_tree::NodeId) -> ElementRef<'a> {
    ElementRef::wrap(doc.tree.get(id).expect("grid cell node")).expect("grid cell element")
}

/// xjtu(:55-68): td[id] 第 4 字符为星期, 双 br 分块, 六行字段。
fn xjtu(source: &str) -> Vec<Course> {
    let doc = Html::parse_document(source);
    course_table_candidates(doc.root_element(), Some("#tbl"), |table| xjtu_table(table))
}

fn xjtu_table(table: ElementRef<'_>) -> Vec<Course> {
    let mut out = Vec::new();
    for cell in ch::element_select(table, "td[id]") {
        if nearest_table(cell) != Some(table.id()) {
            continue;
        }
        let id = ch::id(cell);
        let Some(day) = id
            .chars()
            .nth(3)
            .and_then(|ch| ch.to_digit(10))
            .map(|d| d as i32)
            .filter(|d| (1..=7).contains(d))
        else {
            continue;
        };
        for block in blocks(&ch::inner_html(cell)) {
            let fields: Vec<String> = lines(&block)
                .into_iter()
                .skip_while(|f| c::is_blank(f))
                .collect();
            if fields.len() < 6 || !fields[0].contains("课程") {
                continue;
            }
            let name = format!("{}{}", after_label(&fields[0]), after_label(&fields[1]));
            add_slots(
                &mut out,
                &name,
                &after_label(&fields[3]),
                &after_label(&fields[2]),
                day,
                &after_label(&fields[4]),
                &after_label(&fields[5]),
                0.0,
                "",
            );
        }
    }
    out
}

/// uestc(:70-81): td 列即星期(0 起跳过), 全角逗号分会面, 8 斜杠字段。
fn uestc(source: &str) -> Vec<Course> {
    let doc = Html::parse_document(source);
    course_table_candidates(doc.root_element(), Some("#tbl"), |table| uestc_table(table))
}

fn uestc_table(table: ElementRef<'_>) -> Vec<Course> {
    let mut out = Vec::new();
    for row in ch::element_select(table, "tr") {
        if nearest_table(row) != Some(table.id()) {
            continue;
        }
        for (day, cell) in ch::children_tagged(row, &["td"]).into_iter().enumerate() {
            let day = day as i32;
            if !(1..=7).contains(&day) {
                continue;
            }
            let text = ch::text(cell);
            for entry in split_regex(c::java_regex(r"，\s*"), &text) {
                let fields = c::split_chars(&entry, &['/']);
                if fields.len() < 8 || c::is_blank(&fields[1]) {
                    continue;
                }
                let Some((_, groups, _, _)) = c::regex_find(r"[（(]([^()（）]+)[）)]", &fields[6])
                else {
                    continue;
                };
                let node_text = groups[1].replace('~', "-");
                add_slots(
                    &mut out, &fields[1], &fields[7], &fields[4], day, &node_text, &fields[5], 0.0,
                    "",
                );
            }
        }
    }
    out
}

/// bfa(:86-121): _nk 空格也占星期列; 声明端点节次; 派生工作量 credit。
fn bfa(source: &str) -> Vec<Course> {
    let doc = Html::parse_document(source);
    course_table_candidates(
        doc.root_element(),
        Some("#table .pages-sec-student-scheme-pages-student-timetable-query-timetable-index-tableContent"),
        |table| bfa_table(table),
    )
}

fn bfa_table(table: ElementRef<'_>) -> Vec<Course> {
    let mut out = Vec::new();
    for row in ch::element_select(table, "tr") {
        if nearest_table(row) != Some(table.id()) {
            continue;
        }
        // 空 _nk 格同样占一个星期列, 先过滤会错位后续课程(:90)。
        let cells: Vec<ElementRef<'_>> = ch::children_tagged(row, &["td"])
            .into_iter()
            .filter(|cell| ch::has_attr(*cell, "_nk"))
            .collect();
        for (column, cell) in cells.into_iter().enumerate() {
            let day = column as i32 + 1;
            if !(1..=7).contains(&day) || c::is_blank(&ch::attr(cell, "_nk")) {
                continue;
            }
            let kids = ch::children(cell);
            let Some(&body) = kids.first() else { continue };
            let fields: Vec<String> = ch::children(body)
                .into_iter()
                .map(|el| ch::text(el))
                .collect();
            if fields.len() < 5 {
                continue;
            }
            let Some(room_weeks) = c::match_entire(r"^(.*?)\[([^]]+)]\s*$", &fields[4]) else {
                continue;
            };
            let Some(&node_cell) = kids.get(1) else {
                continue;
            };
            let node_label = ch::text(node_cell);
            let numbers: Vec<i32> = c::java_regex(r"[0-9]+")
                .find_iter(&node_label)
                .filter_map(Result::ok)
                .filter_map(|m| c::to_int(m.as_str()))
                .collect();
            if numbers.is_empty() {
                continue;
            }
            // 该源只声明端点, 任意稀疏标签不当区间(:102)。
            let node_text =
                if c::match_entire(r"\s*[0-9]+\s*(?:[-~至到]\s*[0-9]+\s*)?(?:节)?", &node_label)
                    .is_some()
                {
                    format!("{}-{}", numbers[0], numbers[numbers.len() - 1])
                } else {
                    node_label
                        .strip_suffix('节')
                        .unwrap_or(&node_label)
                        .to_string()
                };
            let week_text = &room_weeks[2];
            let week_ranges = weeks(week_text);
            let node_ranges = nodes(&node_text);
            // 保留基线声明的派生工作量, 非学分声称(:111)。
            let credit = if week_ranges.len() == 1 && node_ranges.len() == 1 {
                let (first, last, _) = week_ranges[0];
                let (start, end) = node_ranges[0];
                (((last - first + 1) * (end - start + 1)) / 16) as f32
            } else {
                0.0
            };
            add_slots(
                &mut out,
                &fields[1],
                &room_weeks[1],
                &fields[3],
                day,
                &node_text,
                week_text,
                credit,
                &fields[2],
            );
        }
    }
    out
}

/// source.split(Regex("(?i)</?head[^>]*>")): 头标签切段(剔尾空)。
fn split_head_fragments(source: &str) -> Vec<String> {
    split_regex(c::java_regex(r"(?i)</?head[^>]*>"), source)
}

/// gdbyxy(:123-155): head 切段各自解析, 声明布局只认最后一张 pageRpt 表。
fn gdbyxy(source: &str) -> Vec<Course> {
    for fragment in split_head_fragments(source) {
        let doc = Html::parse_document(&fragment);
        let last = c::by_id(doc.root_element(), "pageRpt")
            .and_then(|page| ch::element_select(page, "table").into_iter().last());
        let last_id = last.map(|t| t.id());
        let result = course_table_candidates(doc.root_element(), None, |table| {
            if last_id.is_some() && Some(table.id()) != last_id {
                Vec::new()
            } else {
                gdbyxy_table(table)
            }
        });
        if !result.is_empty() {
            return result;
        }
    }
    Vec::new()
}

fn gdbyxy_table(table: ElementRef<'_>) -> Vec<Course> {
    let mut out = Vec::new();
    for cell in ch::element_select(table, "td") {
        if nearest_table(cell) != Some(table.id()) {
            continue;
        }
        let fields = lines(&ch::inner_html(cell));
        for index in 0..fields.len() {
            let Some(title) = c::match_entire(r"^\[[A-Z][0-9]+](.+)$", &fields[index]) else {
                continue;
            };
            let Some(timing) = fields.get(index + 2).and_then(|it| {
                c::match_entire(r"^\[(.+)周]([一二三四五六日天])\[(.+)节]([单双]?)$", it)
            }) else {
                continue;
            };
            let room_part = fields.get(index + 3).cloned().unwrap_or_default();
            let room = if c::is_blank(&room_part) {
                String::new()
            } else if room_part.contains('_') {
                c::split_chars(&room_part, &['_'])
                    .into_iter()
                    .take(2)
                    .collect::<Vec<_>>()
                    .join("-")
            } else {
                format!(
                    "{}{}",
                    room_part,
                    fields.get(index + 4).cloned().unwrap_or_default()
                )
            };
            let teacher = fields.get(index + 1).cloned().unwrap_or_default();
            let week_text = format!("{}{}", timing[1], timing[4]);
            add_slots(
                &mut out,
                &title[1],
                &room,
                &teacher,
                chinese_day(&timing[2]),
                &timing[3],
                &week_text,
                0.0,
                "",
            );
        }
    }
    out
}

/// cupl(:157-180): grid + 表头星期 + 节次行; <b> 分面; 周次行定位;
/// 可选校区行; 教室/教师前缀剥离。
fn cupl(source: &str) -> Vec<Course> {
    let doc = Html::parse_document(source);
    course_table_candidates(doc.root_element(), Some("#tabCT"), |table| {
        cupl_table(&doc, table)
    })
}

fn cupl_table(doc: &Html, table: ElementRef<'_>) -> Vec<Course> {
    let mut out = Vec::new();
    let Some(cells) = grid(table) else { return out };
    let days = header_days(doc, &cells);
    let rows = period_rows(doc, &cells);
    for item in &cells {
        let cell = wrap(doc, item.cell);
        if item.width != 1 || cell.value().name() != "td" {
            continue;
        }
        let Some(&node) = rows.get(&item.row) else {
            continue;
        };
        let day = days
            .get(&item.column)
            .copied()
            .unwrap_or(item.column as i32);
        for block in split_regex(c::java_regex(r"(?i)<b(?:\s[^>]*)?>"), &ch::inner_html(cell)) {
            let fields = lines(&block);
            let name = c::trim(fields.first().map(String::as_str).unwrap_or("")).to_string();
            for (index, line) in fields.iter().enumerate() {
                if !line.starts_with("周次：") && c::match_entire(r"^第.+周$", line).is_none()
                {
                    continue;
                }
                let campus = fields
                    .get(index + 1)
                    .map(|f| f.starts_with("校区"))
                    .unwrap_or(false);
                let room = fields
                    .get(index + if campus { 2 } else { 1 })
                    .cloned()
                    .unwrap_or_default();
                let room = room.strip_prefix("教室：").unwrap_or(&room).to_string();
                let teacher = fields
                    .get(index + if campus { 3 } else { 2 })
                    .cloned()
                    .unwrap_or_default();
                let teacher = teacher
                    .strip_prefix("教师：")
                    .unwrap_or(&teacher)
                    .to_string();
                let node_text = format!("{}-{}", node, node + item.height as i32 - 1);
                let week_text = line.strip_prefix("周次：").unwrap_or(line);
                add_slots(
                    &mut out, &name, &room, &teacher, day, &node_text, week_text, 0.0, "",
                );
            }
        }
    }
    out
}

/// ysu(:182-213): head 切段; grid; nodeAtRow 排除父 align=center 行;
/// 格 align=center 跳过; [X周] token; 教室/教师冒号变体。
fn ysu(source: &str) -> Vec<Course> {
    for fragment in split_head_fragments(source) {
        let doc = Html::parse_document(&fragment);
        let result = course_table_candidates(
            doc.root_element(),
            Some("#DataGrid1, #MainWork_DataGrid1"),
            |table| ysu_table(&doc, table),
        );
        if !result.is_empty() {
            return result;
        }
    }
    Vec::new()
}

fn ysu_table(doc: &Html, table: ElementRef<'_>) -> Vec<Course> {
    let mut out = Vec::new();
    let Some(cells) = grid(table) else { return out };
    let days = header_days(doc, &cells);
    let period = period_rows(doc, &cells);
    let mut period_keys: Vec<usize> = period.keys().copied().collect();
    period_keys.sort_unstable();
    let mut node_at_row: HashMap<usize, i32> = HashMap::new();
    let mut node = 1;
    for row in period_keys {
        let parent_center = cells
            .iter()
            .find(|it| it.row == row)
            .and_then(|it| wrap(doc, it.cell).parent().and_then(ElementRef::wrap))
            .map(|p| c::lowercase(&ch::attr(p, "align")) == "center")
            .unwrap_or(false);
        if !parent_center {
            node_at_row.insert(row, node);
            node += 1;
        }
    }
    for item in &cells {
        let cell = wrap(doc, item.cell);
        if item.width != 1
            || cell.value().name() != "td"
            || c::lowercase(&ch::attr(cell, "align")) == "center"
        {
            continue;
        }
        let Some(&node) = node_at_row.get(&item.row) else {
            continue;
        };
        let day = days
            .get(&item.column)
            .copied()
            .unwrap_or(item.column as i32);
        for block in blocks(&ch::inner_html(cell)) {
            let fields = lines(&block);
            for (index, line) in fields.iter().enumerate() {
                let Some((_, token, _, _)) = c::regex_find(r"\[([^]]+)周]", line) else {
                    continue;
                };
                let name = index
                    .checked_sub(1)
                    .and_then(|i| fields.get(i))
                    .cloned()
                    .unwrap_or_default();
                let room = c::regex_find(r"教室[:：]([^)]*)", line)
                    .map(|(_, g, _, _)| g[1].clone())
                    .unwrap_or_default();
                let teacher = c::regex_find(r"教师[:：]([^)]*)", line)
                    .map(|(_, g, _, _)| g[1].clone())
                    .unwrap_or_default();
                let node_text = format!("{}-{}", node, node + item.height as i32 - 1);
                let week_text = token[1].replace("单双", "");
                add_slots(
                    &mut out, &name, &room, &teacher, day, &node_text, &week_text, 0.0, "",
                );
            }
        }
    }
    out
}

/// whu(:215-232): grid; day = column - 1; matchEntire 课程行; extras ≤ 2;
/// 课程名内空格删除(数字后缀保留, :227 基线注释)。
fn whu(source: &str) -> Vec<Course> {
    let doc = Html::parse_document(source);
    course_table_candidates(doc.root_element(), Some(".table_con"), |table| {
        whu_table(&doc, table)
    })
}

fn whu_table(doc: &Html, table: ElementRef<'_>) -> Vec<Course> {
    let mut out = Vec::new();
    for item in grid(table).unwrap_or_default() {
        let cell = wrap(doc, item.cell);
        if item.width != 1 || cell.value().name() != "td" {
            continue;
        }
        let day = item.column as i32 - 1;
        for line in lines(&ch::inner_html(cell)) {
            let Some(groups) =
                c::match_entire(r"^(.+?)\s+([^\s]+周)([^\s]+)节(?:\s+(.*))?$", &line)
            else {
                continue;
            };
            let extras: Vec<String> = split_regex(c::java_regex(r"\s+"), &groups[4])
                .into_iter()
                .filter(|part| !c::is_blank(part))
                .collect();
            if extras.len() > 2 {
                continue;
            }
            let room = if extras.len() == 2 {
                extras[0].replace('，', ",")
            } else {
                String::new()
            };
            let teacher = extras.last().cloned().unwrap_or_default();
            let name = groups[1].replace(' ', "");
            add_slots(
                &mut out, &name, &room, &teacher, day, &groups[3], &groups[2], 0.0, "",
            );
        }
    }
    out
}

/// Java Matcher.appendReplacement 语义: $1 组引用, $$ 字面 $, \ 转义。
fn append_replacement(template: &str, groups: &[String]) -> String {
    let mut out = String::new();
    let mut chars = template.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '$' => {
                let mut digits = String::new();
                while let Some(&next) = chars.peek() {
                    if next.is_ascii_digit() {
                        digits.push(next);
                        chars.next();
                    } else {
                        break;
                    }
                }
                if let Ok(index) = digits.parse::<usize>() {
                    out.push_str(groups.get(index).map(String::as_str).unwrap_or(""));
                }
            }
            '\\' => {
                if let Some(next) = chars.next() {
                    out.push(next);
                }
            }
            _ => out.push(ch),
        }
    }
    out
}

/// Regex.replace(input, replacement): 全量替换(非首匹配)。
fn regex_replace(pattern: &'static str, input: &str, replacement: &str) -> String {
    let re = c::java_regex(pattern);
    let mut out = String::new();
    let mut last = 0usize;
    for caps in re.captures_iter(input).flatten() {
        let Some(whole) = caps.get(0) else { continue };
        out.push_str(&input[last..whole.start()]);
        let groups: Vec<String> = (0..caps.len())
            .map(|i| {
                caps.get(i)
                    .map(|m| m.as_str().to_string())
                    .unwrap_or_default()
            })
            .collect();
        out.push_str(&append_replacement(replacement, &groups));
        last = whole.end();
    }
    out.push_str(&input[last..]);
    out
}

/// hrbeu(:234-265): field 英文星期显式优先, 否则列号(跳第 0 列);
/// br 周边空白收紧; 双换行升双 br; 一班多师分号拆教师枚举。
fn hrbeu(source: &str) -> Vec<Course> {
    let doc = Html::parse_document(source);
    course_table_candidates(
        doc.root_element(),
        Some("#StuCul_TimetableQry_TimeTable .WtbodyZlistS"),
        |table| hrbeu_table(table),
    )
}

fn hrbeu_table(table: ElementRef<'_>) -> Vec<Course> {
    let mut out = Vec::new();
    let english_days = [
        "monday",
        "tuesday",
        "wednesday",
        "thursday",
        "friday",
        "saturday",
        "sunday",
    ];
    for row in ch::element_select(table, "tr") {
        if nearest_table(row) != Some(table.id()) {
            continue;
        }
        let cells = ch::children_tagged(row, &["td"]);
        for (column, cell) in cells.into_iter().enumerate() {
            if column == 0 {
                continue;
            }
            let explicit = english_days
                .iter()
                .position(|d| *d == c::lowercase(&ch::attr(cell, "field")))
                .map(|p| p as i32 + 1)
                .unwrap_or(0);
            let day = if explicit > 0 {
                explicit
            } else {
                column as i32
            };
            let html = regex_replace(
                r"(?i)[ \t\r\n]*(<br\s*/?>)[ \t\r\n]*",
                &ch::inner_html(cell),
                "$1",
            );
            let html = regex_replace(r"\n\s*\n", &html, "<br><br>");
            for block in blocks(&html) {
                let original: Vec<String> = lines(&block.replace('\n', "<br>"))
                    .into_iter()
                    .skip_while(|f| c::is_blank(f))
                    .collect();
                let mut original = original;
                while original.last().map(|f| c::is_blank(f)).unwrap_or(false) {
                    original.pop();
                }
                if original.len() < 5 {
                    continue;
                }
                let fields: Vec<String> = original.iter().map(|f| after_label(f)).collect();
                let class_label =
                    c::regex_find(r"[0-9]+班", &fields[1]).map(|(whole, _, _, _)| whole);
                let name = match &class_label {
                    Some(label) => format!("{}({})", fields[0], label),
                    None => fields[0].clone(),
                };
                let note = original
                    .iter()
                    .skip(5)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(", ");
                if fields[1].contains("一班多师") {
                    for teaching in c::split_chars(&fields[3], &[';', '；']) {
                        let Some((_, groups, _, _)) =
                            c::regex_find(r"[（(]([^()（）]*)[）)]", &teaching)
                        else {
                            continue;
                        };
                        let week_text = before(&before(&teaching, '('), '（');
                        add_slots(
                            &mut out, &name, &fields[4], &groups[1], day, &fields[2], &week_text,
                            0.0, &note,
                        );
                    }
                } else {
                    let teacher =
                        c::trim(&regex_replace(r"\s*[0-9]+班", &fields[1], "")).to_string();
                    add_slots(
                        &mut out, &name, &fields[4], &teacher, day, &fields[2], &fields[3], 0.0,
                        &note,
                    );
                }
            }
        }
    }
    out
}

/// shtu(:267-296): grid; node 1..13、column 1..7、width 1、td;
/// 每 4 行一组(名称/教师/教室/周次); 班号后缀剥离; (除X) 排除周展开。
fn shtu(source: &str) -> Vec<Course> {
    let doc = Html::parse_document(source);
    course_table_candidates(doc.root_element(), Some("#div-table"), |table| {
        shtu_table(&doc, table)
    })
}

fn shtu_table(doc: &Html, table: ElementRef<'_>) -> Vec<Course> {
    let mut out = Vec::new();
    let cells = grid(table).unwrap_or_default();
    let rows = period_rows(doc, &cells);
    for item in &cells {
        let Some(&node) = rows.get(&item.row) else {
            continue;
        };
        let column = item.column as i32;
        if !(1..=13).contains(&node) || !(1..=7).contains(&column) || item.width != 1 {
            continue;
        }
        let cell = wrap(doc, item.cell);
        if cell.value().name() != "td" {
            continue;
        }
        let fields = lines(&ch::inner_html(cell));
        // Kotlin continue 落在本组循环, 不落格外层(:286-288)。
        'groups: for index in 0..fields.len() / 4 {
            let offset = index * 4;
            let teacher = &fields[offset + 1];
            let room = &fields[offset + 2];
            let label = &fields[offset];
            let name = c::match_entire(r"^(.+?)(?:\s+[0-9]+班|[（(][0-9]+班[）)])$", label)
                .map(|g| g[1].clone())
                .unwrap_or_else(|| label.clone());
            let raw_weeks = fields[offset + 3].replace('（', "(").replace('）', ")");
            // substringBefore("(除"): 字面串前缀切分, 未命中返回原串。
            let included = match raw_weeks.find("(除") {
                Some(pos) => raw_weeks[..pos].to_string(),
                None => raw_weeks.clone(),
            };
            let mut excluded: Vec<i32> = Vec::new();
            if raw_weeks.contains("(除") {
                let Some((_, groups, _, _)) = c::regex_find(r"\(除(.+)\)$", &raw_weeks) else {
                    continue 'groups;
                };
                let ranges = weeks(&groups[1]);
                if ranges.is_empty() {
                    continue 'groups;
                }
                excluded = expanded_weeks(&ranges);
            }
            let node_text = format!("{}-{}", node, node + item.height as i32 - 1);
            for week in expanded_weeks(&weeks(&included)) {
                if excluded.contains(&week) {
                    continue;
                }
                add_slots(
                    &mut out,
                    &name,
                    room,
                    teacher,
                    column,
                    &node_text,
                    &week.to_string(),
                    0.0,
                    "",
                );
            }
        }
    }
    out
}

/// ustc(:298-332): 13 节固定钟表; 分号周组/安排对齐; 显式钟表覆盖区间
/// 必须完整落在首末节内; 无钟表走 addSlots 稀疏节次。
fn ustc(source: &str) -> Vec<Course> {
    let doc = Html::parse_document(source);
    course_table_candidates(
        doc.root_element(),
        Some("#tablexskbcx-index-table"),
        |table| ustc_table(table),
    )
}

fn ustc_table(table: ElementRef<'_>) -> Vec<Course> {
    let mut out = Vec::new();
    let starts = [
        "07:50", "08:40", "09:45", "10:35", "11:25", "14:00", "14:50", "15:55", "16:45", "17:35",
        "19:30", "20:20", "21:10",
    ];
    let periods: Vec<(i32, i32)> = starts
        .iter()
        .map(|s| {
            let m = minute(s).expect("fixed clock");
            (m, m + 45)
        })
        .collect();
    for row in ch::element_select(table, "tr") {
        if nearest_table(row) != Some(table.id()) {
            continue;
        }
        let fields: Vec<String> = ch::children_tagged(row, &["td"])
            .into_iter()
            .map(|cell| match ch::element_select_first(cell, "span") {
                Some(span) => ch::text(span),
                None => ch::text(cell),
            })
            .collect();
        if fields.len() < 9 {
            continue;
        }
        let week_groups = c::split_chars(&fields[6], &[';']);
        let arrangements = c::split_chars(&fields[8], &[';']);
        if week_groups.len() != arrangements.len() {
            continue;
        }
        for (index, arrangement) in arrangements.iter().enumerate() {
            let Some(groups) =
                c::match_entire(r"^(.*?):\s*([1-7])\(([^()]*)\)\s*$", c::trim(arrangement))
            else {
                continue;
            };
            let time = c::trim(&groups[3]).to_string();
            let week_text = regex_replace(r"\(([单双])[^)]*\)", &week_groups[index], "($1)");
            let day = c::to_int(&groups[2]).expect("day 1-7");
            let clock =
                c::match_entire(r"^([0-9]{1,2}:[0-9]{2})[~～-]([0-9]{1,2}:[0-9]{2})$", &time);
            match clock {
                None => {
                    add_slots(
                        &mut out, &fields[5], &groups[1], &fields[7], day, &time, &week_text, 0.0,
                        &fields[1],
                    );
                }
                Some(clock) => {
                    let Some(start) = minute(&clock[1]) else {
                        continue;
                    };
                    let Some(end) = minute(&clock[2]) else {
                        continue;
                    };
                    if end <= start {
                        continue;
                    }
                    let covered: Vec<usize> = (0..periods.len())
                        .filter(|&i| periods[i].0 < end && periods[i].1 > start)
                        .collect();
                    if covered.is_empty()
                        || start < periods[0].0
                        || end > periods[periods.len() - 1].1
                    {
                        continue;
                    }
                    let clock_start = format!("{:02}:{:02}", start / 60, start % 60);
                    let clock_end = format!("{:02}:{:02}", end / 60, end % 60);
                    for (first_week, last_week, parity) in weeks(&week_text) {
                        let mut course = Course::new(
                            &fields[5],
                            c::trim(&groups[1]),
                            &fields[7],
                            day,
                            covered[0] as i32 + 1,
                            covered[covered.len() - 1] as i32 + 1,
                            first_week,
                            last_week,
                        );
                        course.course_type = parity;
                        course.start_time = clock_start.clone();
                        course.end_time = clock_end.clone();
                        course.note = fields[1].clone();
                        out.push(course);
                    }
                }
            }
        }
    }
    out
}

/// xauat(:334-359): 静态脚本绑定; getElementById 坐标登记; innerHTML
/// 写入按登记坐标落课; 无效重赋值清除登记。
fn xauat(source: &str) -> Vec<Course> {
    let mut out = Vec::new();
    let script = ScriptSource::new(source);
    let mut cells: HashMap<String, (i32, i32)> = HashMap::new();
    let lookup = r"(?:document\s*\.\s*)?getElementById\s*\(\s*(.+?)\s*\)";
    for assignment in script.assignments() {
        if assignment.target.ends_with(".innerHTML") {
            let key = assignment
                .target
                .strip_suffix(".innerHTML")
                .expect("suffix checked");
            let Some(&coordinate) = cells.get(key) else {
                continue;
            };
            let Some(html) = script.string(&assignment.expression).or_else(|| {
                script.resolve_string(&assignment.expression, assignment.start, assignment.start)
            }) else {
                continue;
            };
            let fields = lines(&html);
            if fields.len() < 4 || !fields[0].starts_with("课程:") {
                continue;
            }
            let Some((_, timing, _, _)) = c::regex_find(r"\(([^)]+)\)", &fields[3]) else {
                continue;
            };
            let Some((_, week, _, _)) = c::regex_find(r"第([^周]+)周", &timing[1]) else {
                continue;
            };
            let parity = if timing[1].contains('单') {
                "单"
            } else if timing[1].contains('双') {
                "双"
            } else {
                ""
            };
            let teacher = fields[2].strip_prefix("主讲教师：").unwrap_or(&fields[2]);
            let teacher = teacher.strip_prefix("教师：").unwrap_or(teacher);
            let teacher = before(teacher, '（');
            let room = after(&before(&fields[3], '('), '-');
            let name = fields[0].strip_prefix("课程:").unwrap_or(&fields[0]);
            let week_text = format!("{}{}", week[1], parity);
            add_slots(
                &mut out,
                name,
                &room,
                &teacher,
                coordinate.0,
                &coordinate.1.to_string(),
                &week_text,
                0.0,
                "",
            );
            continue;
        }
        let id = c::match_entire(lookup, &assignment.expression)
            .and_then(|groups| script.string(&groups[1]));
        let coordinate = id
            .as_deref()
            .and_then(|id| c::match_entire(r"td_([1-7])_([0-9]{2})", id))
            .and_then(|g| Some((c::to_int(&g[1])?, c::to_int(&g[2])? - 40)))
            .or_else(|| cells.get(c::trim(&assignment.expression)).copied());
        match coordinate {
            None => {
                cells.remove(&assignment.target);
            }
            Some(coordinate) => {
                cells.insert(assignment.target.clone(), coordinate);
            }
        }
    }
    out
}

/// zju(:362-404): JSONArray 页面串逐页解析; *:has(> #kcbForm) 首选;
/// rowspan 显式节次上界; 中文周数(每/前X/十位)展开。
fn zju(source: &str) -> Vec<Course> {
    let mut out = Vec::new();
    let Some(pages) = orgjson::strict_array(source) else {
        return out;
    };
    for page in &pages {
        let Some(html) = page.as_str() else { continue };
        let doc = Html::parse_document(html);
        out.extend(course_table_candidates(
            doc.root_element(),
            Some("*:has(> #kcbForm)"),
            |table| zju_table(table),
        ));
    }
    out
}

fn zju_table(table: ElementRef<'_>) -> Vec<Course> {
    let mut out = Vec::new();
    let mut occupied_until = [0i32; 7];
    let mut row_index = 0i32;
    for row in ch::element_select(table, "tr") {
        if nearest_table(row) != Some(table.id()) {
            continue;
        }
        let kids = ch::children(row);
        if kids.iter().any(|k| k.value().name() == "th")
            && !kids.iter().any(|k| k.value().name() == "td")
        {
            continue;
        }
        row_index += 1;
        let mut column = 0usize;
        for cell in kids
            .into_iter()
            .filter(|k| k.value().name() == "td" && c::is_blank(&ch::own_text(*k)))
        {
            while column < 7 && occupied_until[column] > row_index {
                column += 1;
            }
            if column >= 7 {
                break;
            }
            let height = if ch::has_attr(cell, "rowspan") {
                c::to_int(&ch::attr(cell, "rowspan"))
            } else {
                Some(1)
            };
            let Some(end_node) = height.and_then(|h| explicit_schedule_end(row_index, h)) else {
                return out;
            };
            occupied_until[column] = end_node + 1;
            for anchor in c::by_tag(cell, "a") {
                let name = ch::element_select_first(anchor, "strong")
                    .map(|s| ch::text(s))
                    .unwrap_or_default();
                let tail = split_regex(
                    c::java_regex(r"(?i)<br\s*/?>\s*<br\s*/?>"),
                    &ch::inner_html(anchor),
                )
                .last()
                .cloned()
                .unwrap_or_default();
                let fields = lines(&tail);
                let teacher_index = if fields.len() == 4 { 2 } else { 3 };
                if fields.len() <= teacher_index + 1 {
                    continue;
                }
                let week_source = after_str(fields.get(1).map(String::as_str).unwrap_or(""), "||");
                let Some((_, token, _, _)) = c::regex_find(r"\(([^()]*)周\)", &week_source) else {
                    continue;
                };
                let week_text = c::split_chars(&token[1], &[',', '，'])
                    .into_iter()
                    .map(|part| {
                        let trimmed = c::trim(&part);
                        if trimmed == "每" {
                            "1-20".to_string()
                        } else if let Some(rest) = trimmed.strip_prefix('前') {
                            chinese_number(rest)
                                .map(|n| format!("1-{n}"))
                                .unwrap_or_else(|| trimmed.to_string())
                        } else {
                            chinese_number(trimmed)
                                .map(|n| n.to_string())
                                .unwrap_or_else(|| trimmed.to_string())
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(",");
                let node_text = format!("{row_index}-{end_node}");
                add_slots(
                    &mut out,
                    &name,
                    &fields[teacher_index + 1],
                    &fields[teacher_index],
                    column as i32 + 1,
                    &node_text,
                    &week_text,
                    0.0,
                    "",
                );
            }
            column += 1;
        }
    }
    out
}

/// csv(:406-426): 分隔符探测(; / \t / ,); BOM 剥离; 表头四列锁定;
/// 星期数字或中文; 节次 1..60 闭区间。
fn csv(source: &str) -> Vec<Course> {
    let first = first_line(source).unwrap_or_default();
    let delimiter = if first.contains("课程名称;星期") {
        ';'
    } else if first.contains("课程名称\t星期") {
        '\t'
    } else {
        ','
    };
    let Some(rows) = csv_rows(source.strip_prefix('\u{FEFF}').unwrap_or(source), delimiter) else {
        return Vec::new();
    };
    let Some(header) = rows.first() else {
        return Vec::new();
    };
    if header.len() < 7 || header[..4] != ["课程名称", "星期", "开始节数", "结束节数"]
    {
        return Vec::new();
    }
    let mut out = Vec::new();
    for row in rows.iter().skip(1) {
        if row.iter().all(|f| c::is_blank(f)) {
            continue;
        }
        if row.len() < 7 || c::is_blank(&row[0]) {
            continue;
        }
        let day = c::to_int(c::trim(&row[1])).unwrap_or_else(|| chinese_day(&row[1]));
        let Some(start) = c::to_int(c::trim(&row[2])).filter(|n| (1..=60).contains(n)) else {
            continue;
        };
        let Some(end) = c::to_int(c::trim(&row[3])).filter(|n| (start..=60).contains(n)) else {
            continue;
        };
        if !(1..=7).contains(&day) {
            continue;
        }
        for (first_week, last_week, parity) in weeks(&row[6]) {
            let mut course = Course::new(
                &row[0], &row[5], &row[4], day, start, end, first_week, last_week,
            );
            course.course_type = parity;
            out.push(course);
        }
    }
    out
}

/// csvRows(:429-456): RFC 风格引号态机; 非法引号返回 None;
/// \r\n 合一行; 尾行按残留态收尾。Kotlin String 按 UTF-16 索引。
fn csv_rows(text: &str, separator: char) -> Option<Vec<Vec<String>>> {
    let units: Vec<u16> = text.encode_utf16().collect();
    let separator = separator as u16;
    let finish = |field: &Vec<u16>| String::from_utf16_lossy(field);
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut fields: Vec<String> = Vec::new();
    let mut field: Vec<u16> = Vec::new();
    let mut quoted = false;
    let mut closed = false;
    let mut index = 0usize;
    while index < units.len() {
        let character = units[index];
        if quoted {
            if character == u16::from(b'"') {
                if units.get(index + 1) == Some(&u16::from(b'"')) {
                    field.push(u16::from(b'"'));
                    index += 1;
                } else {
                    quoted = false;
                    closed = true;
                }
            } else {
                field.push(character);
            }
        } else if character == u16::from(b'"') {
            if !field.is_empty() || closed {
                return None;
            }
            quoted = true;
        } else if character == separator {
            fields.push(finish(&field));
            field.clear();
            closed = false;
        } else if character == u16::from(b'\n') || character == u16::from(b'\r') {
            fields.push(finish(&field));
            field.clear();
            closed = false;
            rows.push(std::mem::take(&mut fields));
            if character == u16::from(b'\r') && units.get(index + 1) == Some(&u16::from(b'\n')) {
                index += 1;
            }
        } else {
            if closed {
                return None;
            }
            field.push(character);
        }
        index += 1;
    }
    if quoted {
        return None;
    }
    if !field.is_empty() || !fields.is_empty() || closed {
        fields.push(finish(&field));
        rows.push(fields);
    }
    Some(rows)
}

/// shuweiOld(:458-511): new TaskActivity 任务逐个静态求值;
/// bitmap 首位必须 0; 名称占位字面量走近邻字符串累加器;
/// activities 插入决定坐标接收者; marshalTable 截断坐标回退窗。
fn shuwei_old(source: &str) -> Vec<Course> {
    let mut out = Vec::new();
    let script = ScriptSource::new(source);
    let assignments = script.assignments();
    let tasks = script.matches(r"new\s+TaskActivity\s*\(");
    let binding = grammar::js_identifier_path();
    let insertion_pattern = format!(
        r"({binding})\s*\.\s*activities\s*\[\s*({})\s*](?:\s*\[[^]\r\n]*])*\s*=\s*({binding})",
        grammar::js_identifier_path()
    );
    let insertions_all = script.matches(&insertion_pattern);
    let marshal_pattern = format!(r"({binding})\s*\.\s*marshalTable\s*\(");
    let marshals = script.matches(&marshal_pattern);
    let compact = |value: &str| split_regex(c::java_regex(r"\s+"), value).join("");
    let task_pattern = c::java_regex(r"^new\s+TaskActivity\s*\(");
    for (index, task) in tasks.iter().enumerate() {
        let Some((args, close)) = script.arguments(task.range.end - 1) else {
            continue;
        };
        if args.len() < 5 {
            continue;
        }
        let next_task = tasks
            .get(index + 1)
            .map(|t| t.range.start)
            .unwrap_or(script.text_len());
        // clippy 建议把 last() 换成 next_back()。last() 会对每个元素都调用 filter 闭包,
        // next_back() 只从尾部往前调用到第一个命中为止。这里的闭包调 task_pattern.is_match
        // (由 c::java_regex 构造), 换写法前要先证明它对每个元素都没有副作用也不会 panic,
        // 这里没做这个证明, 所以保留 last()。
        #[allow(clippy::double_ended_iterator_last)]
        let receiver = assignments
            .iter()
            .filter(|a| {
                a.start < task.range.start && task_pattern.is_match(&a.expression).unwrap_or(false)
            })
            .last()
            .map(|a| a.target.clone());
        let insertions: Vec<&crate::script::source::ScriptMatch> = insertions_all
            .iter()
            .filter(|m| m.range.start > close && m.range.start < next_task)
            .collect();
        let mut tables: Vec<String> = Vec::new();
        for insertion in &insertions {
            if Some(compact(&insertion.groups[3])) == receiver {
                let table = compact(&insertion.groups[1]);
                if !tables.contains(&table) {
                    tables.push(table);
                }
            }
        }
        let until = marshals
            .iter()
            .find(|m| {
                m.range.start > close
                    && m.range.start < next_task
                    && (tables.is_empty() || tables.contains(&compact(&m.groups[1])))
            })
            .map(|m| m.range.start)
            .unwrap_or(next_task);
        let value = |expression: &str| -> Option<String> {
            script
                .string(expression)
                .or_else(|| script.resolve_string(expression, task.range.start, until))
        };
        let Some(bitmap) = value(&args[4]) else {
            continue;
        };
        let bitmap_chars: Vec<char> = bitmap.chars().collect();
        if bitmap_chars.is_empty()
            || bitmap_chars.iter().any(|&ch| ch != '0' && ch != '1')
            || bitmap_chars[0] == '1'
        {
            continue;
        }
        let week_list: Vec<usize> = (1..bitmap_chars.len())
            .filter(|&i| bitmap_chars[i] == '1')
            .collect();
        // 旧最小捕获传占位字面量, 真名在近邻字符串累加器(:481-487)。
        let declared_name = if script.string(&args[1]).is_none() {
            value(&args[1]).unwrap_or_default()
        } else {
            // (tasks[index-1]?.range?.first ?: -1) + 1: 首任务窗从 0 起。
            let range_start = if index > 0 {
                tasks[index - 1].range.start + 1
            } else {
                0
            };
            legacy_string_accumulator(&script, &assignments, range_start, task.range.start)
                .unwrap_or_default()
        };
        let fallback_name = || value(&args[1]).unwrap_or_default();
        let mut name = if c::is_blank(&declared_name) {
            fallback_name()
        } else {
            declared_name.clone()
        };
        name = before(&before(&name, '('), '[');
        let group = args
            .get(if args.len() == 11 { 8 } else { 6 })
            .and_then(|expression| value(expression))
            .unwrap_or_default();
        if c::is_blank(&declared_name) && !c::is_blank(&group) {
            let stripped = group.strip_suffix('组').unwrap_or(&group);
            name = format!("{name}({stripped}组)");
        }
        let Some(room) = value(&args[3]) else {
            continue;
        };
        // clippy 建议把 last() 换成 next_back()。last() 会对 filter 留下的每个元素都调用
        // filter_map 闭包, next_back() 只从尾部往前调用到第一个返回 Some 为止。这里的闭包
        // 调 orgjson::strict_array 和 c::trim, 换写法前要先证明它对每个元素都没有副作用
        // 也不会 panic, 这里没做这个证明, 所以保留 last()。
        #[allow(clippy::double_ended_iterator_last)]
        let teacher = assignments
            .iter()
            .filter(|a| a.start < task.range.start)
            .filter_map(|assignment| {
                let array = orgjson::strict_array(&assignment.expression)?;
                if array.is_empty() {
                    return None;
                }
                let mut names: Vec<String> = Vec::new();
                for element in &array {
                    let object = element.as_object()?;
                    let name = object.get("name")?.as_str()?;
                    names.push(c::trim(name).to_string());
                }
                Some(names.join(", "))
            })
            .last()
            .unwrap_or_default();
        let mut indices: Vec<String> = Vec::new();
        for insertion in insertions
            .iter()
            .filter(|m| m.range.start < until && Some(compact(&m.groups[3])) == receiver)
        {
            let key = insertion.groups[2].clone();
            if !indices.contains(&key) {
                indices.push(key);
            }
        }
        let coordinate_pattern = format!(
            r"([0-9]+)\s*\*\s*{}\s*\+\s*([0-9]+)",
            grammar::js_identifier_path()
        );
        for assignment in assignments
            .iter()
            .filter(|a| a.start > close && a.start < until)
        {
            if !insertions.is_empty() && !indices.contains(&assignment.target) {
                continue;
            }
            // 旧片段省略 activities 插入但保留显式坐标公式(:503)。
            let Some(coordinate) = c::match_entire(&coordinate_pattern, &assignment.expression)
            else {
                continue;
            };
            let Some(day) = c::to_int(&coordinate[1]).map(|d| d + 1) else {
                continue;
            };
            let Some(node) = c::to_int(&coordinate[2]).map(|n| n + 1) else {
                continue;
            };
            for &week in &week_list {
                add_slots(
                    &mut out,
                    &name,
                    &room,
                    &teacher,
                    day,
                    &node.to_string(),
                    &week.to_string(),
                    0.0,
                    "",
                );
            }
        }
    }
    out
}

/// hasShuweiOldStructure(:513-519)。
fn has_shuwei_old_structure(source: &str) -> bool {
    let script = ScriptSource::new(source);
    if script.matches(r"new\s+TaskActivity\s*\(").is_empty() {
        return false;
    }
    let binding = grammar::js_identifier_path();
    let has_activity_array = !script
        .matches(&format!(r"{binding}\s*\.\s*activities\s*\["))
        .is_empty();
    let has_marshal = !script
        .matches(&format!(r"{binding}\s*\.\s*marshalTable\s*\("))
        .is_empty();
    has_activity_array || has_marshal
}

/// legacyStringAccumulator(:521-537): 窗口内单标识符目标的字符串累加,
/// 恰一个 += 累加目标才返回其值(linkedMap 保序)。
fn legacy_string_accumulator(
    script: &ScriptSource,
    assignments: &[crate::script::source::Assignment],
    range_start: usize,
    range_end: usize,
) -> Option<String> {
    let mut values: Vec<(String, String)> = Vec::new();
    let mut accumulated: Vec<String> = Vec::new();
    let get = |values: &Vec<(String, String)>, target: &str| -> Option<String> {
        values
            .iter()
            .find(|(k, _)| k == target)
            .map(|(_, v)| v.clone())
    };
    for assignment in assignments
        .iter()
        .filter(|a| a.start >= range_start && a.start < range_end)
    {
        // jsIdentifierRegex.matches = matchEntire。
        if c::match_entire(&grammar::js_identifier(), &assignment.target).is_none() {
            continue;
        }
        let Some(part) = script.string(&assignment.expression) else {
            continue;
        };
        let value = if assignment.operator == "+=" {
            match get(&values, &assignment.target) {
                Some(previous) => format!("{previous}{part}"),
                None => continue,
            }
        } else {
            accumulated.retain(|t| t != &assignment.target);
            part
        };
        if let Some(entry) = values.iter_mut().find(|(k, _)| k == &assignment.target) {
            entry.1 = value;
        } else {
            values.push((assignment.target.clone(), value));
        }
        if assignment.operator == "+=" && !accumulated.contains(&assignment.target) {
            accumulated.push(assignment.target.clone());
        }
    }
    if accumulated.len() == 1 {
        get(&values, &accumulated[0])
    } else {
        None
    }
}
