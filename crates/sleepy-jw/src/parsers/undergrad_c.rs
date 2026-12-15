//! JwUndergradCParser.kt(282 行, b356e2349)直译: xhtd/xytc/cidp/sdpei/shu/
//! cqu/jmpt/lngd/vatuu/yzzy 十布局显式协议族。confidence 按布局锚 100/0。
//! nodeRanges 复用 crate::week_ranges::school_node_ranges(同款排序相邻合并,
//! 无 366 边界); weekRanges 在 schoolWeekRanges(trailingParityAppliesToAll=true)
//! 之上加全角括号归一 + 隔①-⑳步进 + 整对括号剥离 + (单)周→周(单)。
//! 输出 Kotlin distinct() = 全序去重(保留首现)。
//! cqu 双路由(trimStart '<' + print-schedule-table)在 registry 工厂处分流。

use scraper::{ElementRef, Html};

use crate::course::Course;
use crate::week_ranges::{school_node_ranges, school_week_ranges};

use super::common as c;
use sleepy_core::wakeup::compat::html as ch;

fn lines(html: &str) -> Vec<String> {
    split_re(r"(?i)<br\s*/?>", html)
        .iter()
        .map(|piece| ch::parse_text(piece))
        .collect()
}

fn split_re(pattern: &'static str, input: &str) -> Vec<String> {
    c::java_regex(pattern)
        .split(input)
        .filter_map(Result::ok)
        .map(str::to_string)
        .collect()
}

/// Kotlin substringBeforeLast(delim): 未命中返回原串。
fn before_last(s: &str, delim: char) -> &str {
    match s.rfind(delim) {
        Some(i) => &s[..i],
        None => s,
    }
}

/// Kotlin substringBefore(delim): 未命中返回原串。
fn before(s: &str, delim: char) -> &str {
    match s.find(delim) {
        Some(i) => &s[..i],
        None => s,
    }
}

fn td_children(row: ElementRef<'_>) -> Vec<ElementRef<'_>> {
    ch::children(row)
        .into_iter()
        .filter(|el| el.value().name() == "td")
        .collect()
}

/// day(:89-92): 去 星期/周 前缀, 数字或 一..日/天。
fn day(raw: &str) -> i32 {
    let value = c::trim(raw);
    let value = value.strip_prefix("星期").unwrap_or(value);
    let value = value.strip_prefix('周').unwrap_or(value);
    if let Some(n) = c::to_int(value) {
        return n;
    }
    match value {
        "一" => 1,
        "二" => 2,
        "三" => 3,
        "四" => 4,
        "五" => 5,
        "六" => 6,
        "七" | "日" | "天" => 7,
        _ => 0,
    }
}

/// weekRanges(:70-85): schoolWeekRanges 单点之上的 C 族包装。
fn week_ranges(raw: &str) -> Vec<(i32, i32, i32)> {
    let mut text = c::trim(raw)
        .replace('（', "(")
        .replace('）', ")")
        .replace('、', ",")
        .replace('\\', ",")
        .replace('~', "-")
        .replace('～', "-");
    if let Some(stepped) = c::match_entire(r"^(.*?)隔([①-⑳])周?$", &text) {
        let base_raw = stepped[1].trim();
        let base_raw = base_raw.strip_suffix('周').unwrap_or(base_raw);
        let base = school_week_ranges(base_raw, false);
        if base.is_empty() || base.iter().any(|r| r.2 != 0) {
            return Vec::new();
        }
        let circled = stepped[2].chars().next().unwrap_or('①');
        let step = (circled as i64 - '①' as i64 + 1) as i32;
        let mut out = Vec::new();
        for (start, end, _) in base {
            let mut w = start;
            while w <= end {
                out.push((w, w, 0));
                match w.checked_add(step) {
                    Some(next) => w = next,
                    None => break,
                }
            }
        }
        return out;
    }
    if text.contains('隔') {
        return Vec::new();
    }
    if text.starts_with('(') && text.ends_with(')') && text.matches('(').count() == 1 {
        text = text[1..text.len() - 1].to_string();
    }
    // Kotlin replace(Regex("\\(([单双])\\)周$"), "周($1)")。
    if let Some(m) = c::regex_find(r"\(([单双])\)周$", &text) {
        let replacement = format!("周({})", m.1[1]);
        text = format!("{}{}", &text[..m.2], replacement);
    }
    school_week_ranges(&text, true)
}

#[allow(clippy::too_many_arguments)]
fn push_slots(
    out: &mut Vec<Course>,
    name: &str,
    room: &str,
    teacher: &str,
    day: i32,
    nodes: &str,
    weeks: &str,
    credit: f32,
    note: &str,
    parity: i32,
) {
    if c::is_blank(name) || !(1..=7).contains(&day) || !credit.is_finite() || credit < 0.0 {
        return;
    }
    let node_ranges = school_node_ranges(nodes);
    let ranges = week_ranges(weeks);
    if node_ranges.is_empty() || ranges.is_empty() {
        return;
    }
    for (start, end, kind) in ranges {
        for (first, last) in node_ranges.iter().copied() {
            if parity != 0 && kind != 0 && parity != kind {
                continue;
            }
            let ty = if parity == 0 { kind } else { parity };
            let any = (start..=end).any(|w| ty == 0 || w % 2 == ty % 2);
            if !any {
                continue;
            }
            let mut course = Course::new(
                c::trim(name),
                c::trim(room),
                c::trim(teacher),
                day,
                first,
                last,
                start,
                end,
            );
            course.course_type = ty;
            course.credit = credit;
            course.note = c::trim(note).to_string();
            out.push(course);
        }
    }
}

/// generateCourseList(:10-22): 布局路由 + distinct() 全序去重。
pub fn generate(source: &str, layout: &str) -> Vec<Course> {
    let doc = Html::parse_document(source);
    let rows = match layout {
        "xhtd" => xhtd(&doc),
        "xytc" => xytc(&doc),
        "cidp" => cidp(&doc),
        "sdpei" => sdpei(&doc),
        "shu" => shu(&doc),
        "cqu" => cqu(source, &doc),
        "jmpt" => jmpt(&doc),
        "lngd" => lngd(&doc),
        "vatuu" => vatuu(&doc),
        "yzzy" => yzzy(&doc),
        _ => Vec::new(),
    };
    let mut out: Vec<Course> = Vec::new();
    for course in rows {
        if !out.contains(&course) {
            out.push(course);
        }
    }
    out
}

/// confidence(:24-36): 每布局一个锚, 命中 100。
pub fn confidence(source: &str, layout: &str) -> i32 {
    let doc = Html::parse_document(source);
    let hit = match layout {
        "xhtd" => crate::html::select_first(&doc, "#kbtable div[id]").is_some(),
        "xytc" => c::by_id(doc.root_element(), "report_tSxsgrkbcx").is_some(),
        "cidp" => crate::html::select_first(&doc, "#scheduleTable .Content").is_some(),
        "sdpei" => c::by_id(doc.root_element(), "tableMain").is_some(),
        "shu" => crate::html::select_first(&doc, "[name=rowclass]").is_some(),
        "cqu" => {
            source.contains("print-schedule-table")
                && crate::html::select_first(&doc, ".item-box").is_some()
        }
        "jmpt" => crate::html::select(&doc, ".admintable").len() > 1,
        "lngd" => crate::html::select_first(
            &doc,
            "#root .kbappTimetableDayColumnRoot___1DlDV, #wdkb-kb .kbappTimetableDayColumnRoot",
        )
        .is_some(),
        "vatuu" => crate::html::select_first(&doc, ".table_border").is_some(),
        "yzzy" => crate::html::select_first(&doc, "#timetable .kbcontent").is_some(),
        _ => false,
    };
    if hit {
        100
    } else {
        0
    }
}

/// matchedFeatures: 基类默认空。
pub fn matched_features(_source: &str) -> Vec<String> {
    Vec::new()
}

/// xhtd(:94-105): div id=块-日; 五字段组, 尾空补齐; block*2-1..block*2。
fn xhtd(doc: &Html) -> Vec<Course> {
    let mut out = Vec::new();
    for cell in crate::html::select(doc, "#kbtable div[id]") {
        let Some(coordinate) = c::match_entire(r"([0-9]+)-([1-7])", &ch::id(cell)) else {
            continue;
        };
        if c::element_select_first(cell, "nobr").is_none() {
            continue;
        }
        let Some(block) = coordinate[1]
            .parse::<i64>()
            .ok()
            .filter(|b| *b > 0 && *b <= i32::MAX as i64 / 2)
        else {
            continue;
        };
        let mut fields = lines(&ch::inner_html(cell));
        if fields.len() % 5 == 1 && fields.last().is_some_and(|f| c::is_blank(f)) {
            fields.pop();
        }
        if fields.len() % 5 != 0 {
            continue;
        }
        let day = c::to_int(&coordinate[2]).unwrap_or(0);
        let nodes = format!("{}-{}", block * 2 - 1, block * 2);
        for part in fields.chunks(5) {
            push_slots(
                &mut out, &part[0], &part[4], &part[2], day, &nodes, &part[3], 0.0, "", 0,
            );
        }
    }
    out
}

/// bridge(:107-115): 2 段直配; 3 段按首两段长度 < 4 粘合方向。
fn bridge(html: &str) -> Option<(String, String)> {
    let pieces = split_re(r"(?i)<br\s*/?>", html);
    match pieces.len() {
        2 => Some((pieces[0].clone(), pieces[1].clone())),
        3 => {
            // Kotlin String.length = UTF-16 码元数; Rust len 是字节数, 中文会放大 3 倍。
            let length = |s: &str| s.encode_utf16().count();
            if length(&pieces[0]) + length(&pieces[1]) < 4 {
                Some((format!("{}{}", pieces[0], pieces[1]), pieces[2].clone()))
            } else {
                Some((pieces[0].clone(), format!("{}{}", pieces[1], pieces[2])))
            }
        }
        _ => None,
    }
}

/// xytc(:117-135): &nbsp; 分 6/7/11/13 段; 11/13 含桥接双课。
fn xytc(doc: &Html) -> Vec<Course> {
    let mut out = Vec::new();
    let Some(table) = c::by_id(doc.root_element(), "report_tSxsgrkbcx") else {
        return Vec::new();
    };
    for cell in c::element_select(table, "td") {
        let tokens: Vec<String> = ch::inner_html(cell)
            .split("&nbsp;")
            .map(str::to_string)
            .collect();
        let mut entries: Vec<Vec<String>> = Vec::new();
        match tokens.len() {
            6 => entries.push(tokens.clone()),
            7 => entries.push(vec![
                tokens[0].clone(),
                tokens[1].clone(),
                tokens[3].clone(),
                tokens[4].clone(),
                tokens[5].clone(),
                tokens[6].clone(),
            ]),
            11 | 13 => {
                let extra = if tokens.len() == 13 { 1 } else { 0 };
                let offset = 5 + extra;
                let Some((first, second)) = bridge(&tokens[offset]) else {
                    continue;
                };
                entries.push(vec![
                    tokens[0].clone(),
                    tokens[1].clone(),
                    tokens[2 + extra].clone(),
                    tokens[3 + extra].clone(),
                    tokens[4 + extra].clone(),
                    first,
                ]);
                entries.push(vec![
                    second,
                    tokens[offset + 1].clone(),
                    tokens[offset + 2 + extra].clone(),
                    tokens[offset + 3 + extra].clone(),
                    tokens[offset + 4 + extra].clone(),
                    tokens[offset + 5 + extra].clone(),
                ]);
            }
            _ => {}
        }
        for entry in entries {
            let weeks = lines(&entry[1])
                .into_iter()
                .rev()
                .find(|l| !l.is_empty())
                .unwrap_or_default();
            let nodes = ch::parse_text(&entry[3]);
            let nodes = nodes.strip_suffix('节').unwrap_or(&nodes).to_string();
            push_slots(
                &mut out,
                &ch::parse_text(&entry[0]),
                &ch::parse_text(&entry[4]),
                &ch::parse_text(&entry[5]),
                day(&ch::parse_text(&entry[2])),
                &nodes,
                &weeks,
                0.0,
                "",
                0,
            );
        }
    }
    out
}

/// spanCourse(:137-141): 《》剥书名; 楼+室拼接。
fn span_course(out: &mut Vec<Course>, item: ElementRef<'_>, weekday: i32, start: i32, end: i32) {
    let raw_name = c::element_select_first(item, ".spLUName")
        .map(ch::text)
        .unwrap_or_default();
    let name = raw_name.strip_prefix('《').unwrap_or(&raw_name);
    let name = name.strip_suffix('》').unwrap_or(name);
    let room = format!(
        "{}{}",
        c::element_select_first(item, ".spBuilding")
            .map(ch::text)
            .unwrap_or_default(),
        c::element_select_first(item, ".spClassroom")
            .map(ch::text)
            .unwrap_or_default()
    );
    let teacher = c::element_select_first(item, ".spTeacherName")
        .map(ch::text)
        .unwrap_or_default();
    let weeks = c::element_select_first(item, ".spWeekInfo")
        .map(ch::text)
        .unwrap_or_default();
    push_slots(
        out,
        name,
        &room,
        &teacher,
        weekday,
        &format!("{start}-{end}"),
        &weeks,
        0.0,
        "",
        0,
    );
}

/// cidp(:143-149): data-class 即首节点, data-week 即周日; 两节跨。
fn cidp(doc: &Html) -> Vec<Course> {
    let mut out = Vec::new();
    for cell in crate::html::select(doc, "#scheduleTable .Content") {
        let Some(start) =
            c::to_int(&ch::attr(cell, "data-class")).filter(|v| *v >= 1 && *v < i32::MAX)
        else {
            continue;
        };
        let Some(weekday) = c::to_int(&ch::attr(cell, "data-week")) else {
            continue;
        };
        for item in c::element_select(cell, ".divOneClass") {
            span_course(&mut out, item, weekday, start, start + 1);
        }
    }
    out
}

/// sdpei(:151-170): th 标签行耗节次; align=center 不占列; rowspan 占位。
fn sdpei(doc: &Html) -> Vec<Course> {
    let mut out = Vec::new();
    let Some(table) = c::by_id(doc.root_element(), "tableMain") else {
        return Vec::new();
    };
    let mut occupied_until = [0i32; 7];
    let mut node = 0i32;
    for row in c::element_select(table, "tr") {
        let header_blank = c::element_select_first(row, "th")
            .map(|th| c::is_blank(&ch::text(th)))
            .unwrap_or(true);
        if header_blank {
            continue;
        }
        node += 1;
        let mut column = 0usize;
        for cell in td_children(row) {
            if ch::attr(cell, "align").eq_ignore_ascii_case("center") {
                continue;
            }
            while column < 7 && occupied_until[column] >= node {
                column += 1;
            }
            if column >= 7 {
                break;
            }
            let raw = ch::attr(cell, "rowspan");
            let raw = if c::is_blank(&raw) {
                "1".to_string()
            } else {
                raw
            };
            let Some(height) = c::to_int(&raw)
                .filter(|h| *h > 0 && *h as i64 + node as i64 - 1 <= i32::MAX as i64)
            else {
                break;
            };
            let end = node + height - 1;
            occupied_until[column] = end;
            for item in c::element_select(cell, ".divOneClass") {
                span_course(&mut out, item, column as i32 + 1, node, end);
            }
            column += 1;
        }
    }
    out
}

/// shu(:172-186): 行八列; 时刻串 (日)(节-节) 逐个匹配, 后缀为周次+奇偶。
fn shu(doc: &Html) -> Vec<Course> {
    let mut out = Vec::new();
    let token = c::java_regex(r"([一二三四五六七日])([0-9]+-[0-9]+)");
    for row in crate::html::select(doc, "[name=rowclass]") {
        let fields: Vec<String> = ch::children(row)
            .iter()
            .map(|el| c::trim(&ch::text(*el)).to_string())
            .collect();
        if fields.len() < 8 {
            continue;
        }
        let credit = c::to_float(&fields[3])
            .filter(|v| v.is_finite() && *v >= 0.0)
            .unwrap_or(0.0);
        let matches: Vec<(usize, usize, String, String)> = token
            .captures_iter(&fields[6])
            .filter_map(Result::ok)
            .map(|caps| {
                let whole = caps.get(0).unwrap();
                (
                    whole.start(),
                    whole.end(),
                    caps.get(1)
                        .map(|m| m.as_str().to_string())
                        .unwrap_or_default(),
                    caps.get(2)
                        .map(|m| m.as_str().to_string())
                        .unwrap_or_default(),
                )
            })
            .collect();
        for (index, (_, end, g1, g2)) in matches.iter().enumerate() {
            let stop = matches
                .get(index + 1)
                .map(|m| m.0)
                .unwrap_or(fields[6].len());
            let suffix = c::trim(&fields[6][*end..stop]);
            let week = suffix.replace('（', "(").replace('）', ")");
            let week = week.strip_prefix('(').unwrap_or(&week);
            let week = week.strip_suffix(')').unwrap_or(week);
            let prefix = match week.chars().next() {
                Some('单') => 1,
                Some('双') => 2,
                _ => 0,
            };
            let week = if prefix == 0 {
                week.to_string()
            } else {
                week.chars().skip(1).collect()
            };
            push_slots(
                &mut out,
                &fields[2],
                &fields[7],
                &fields[5],
                day(g1),
                g2,
                &week,
                credit,
                "",
                prefix,
            );
        }
    }
    out
}

/// cqu(:188-197): print-schedule-table 门; item-time 整配, 无五日兜底。
fn cqu(source: &str, doc: &Html) -> Vec<Course> {
    let mut out = Vec::new();
    if !source.contains("print-schedule-table") {
        return Vec::new();
    }
    for item in crate::html::select(doc, ".item-box") {
        let time = c::element_select_first(item, ".item-time")
            .map(ch::text)
            .unwrap_or_default();
        let time = c::trim(&time);
        let Some(m) = c::match_entire(
            r"^([^\s]+周)\s+([^\s]+)节\s+(星期[一二三四五六七日天1-7])$",
            time,
        ) else {
            continue;
        };
        let name = c::element_select_first(item, ".item-name")
            .map(ch::text)
            .unwrap_or_default();
        let room = c::element_select_first(item, ".item-location")
            .map(ch::text)
            .unwrap_or_default();
        let instr = c::element_select_first(item, ".item-instr")
            .map(ch::text)
            .unwrap_or_default();
        push_slots(
            &mut out,
            before_last(&name, '['),
            &room,
            before(&instr, '-'),
            day(&m[3]),
            &m[2],
            &m[1],
            0.0,
            "",
            0,
        );
    }
    out
}

/// jmpt(:199-219): 第二 admintable; rowspan 领日递减; 不字反转奇偶。
fn jmpt(doc: &Html) -> Vec<Course> {
    let mut out = Vec::new();
    let tables = crate::html::select(doc, ".admintable");
    let Some(table) = tables.get(1).copied() else {
        return Vec::new();
    };
    let mut carried_day = 0i32;
    let mut remaining = 0i32;
    for row in c::element_select(table, "tr") {
        let cells = td_children(row);
        if cells.is_empty() {
            continue;
        }
        let offset: usize;
        if ch::has_attr(cells[0], "rowspan") {
            carried_day = day(&ch::text(cells[0]));
            remaining = c::to_int(&ch::attr(cells[0], "rowspan"))
                .filter(|r| *r > 0)
                .unwrap_or(0);
            offset = 1;
        } else {
            offset = 0;
        }
        if remaining <= 0 || cells.len() < offset + 9 {
            carried_day = 0;
            remaining = 0;
            continue;
        }
        remaining -= 1;
        let f: Vec<String> = cells[offset..]
            .iter()
            .map(|el| c::trim(&ch::text(*el)).to_string())
            .collect();
        let instruction = &f[8];
        let parity = if instruction.contains('双') {
            if instruction.contains('不') {
                1
            } else {
                2
            }
        } else if instruction.contains('单') {
            if instruction.contains('不') {
                2
            } else {
                1
            }
        } else {
            0
        };
        let nodes = format!("{}-{}", f[1], f[2]);
        push_slots(
            &mut out,
            &f[3],
            &f[6],
            &f[5],
            carried_day,
            &nodes,
            &f[0],
            0.0,
            &f[7],
            parity,
        );
    }
    out
}

/// lngd(:221-245): modern/legacy 双类名; 标题携学分, 周次串逗号接, 教师 周X。
fn lngd(doc: &Html) -> Vec<Course> {
    let mut out = Vec::new();
    let modern = c::by_id(doc.root_element(), "root").is_some();
    let columns = if modern {
        crate::html::select(doc, "#root .kbappTimetableDayColumnRoot___1DlDV")
    } else {
        crate::html::select(
            doc,
            "#wdkb-kb .kbappTimetableContentContainer .kbappTimetableDayColumnRoot",
        )
    };
    for (column_index, column) in columns.iter().enumerate() {
        if column_index >= 7 {
            break;
        }
        let courses = c::element_select(
            *column,
            if modern {
                ".kbappTimetableCourseRenderCourseItem___MgPtp"
            } else {
                ".kbappTimetableCourseRenderCourseItemContainer"
            },
        );
        for item in courses {
            let details = c::element_select(
                item,
                if modern {
                    ".kbappTimetableCourseRenderCourseItemInfoText___2Zmwu"
                } else {
                    ".kbappTimetableCourseRenderCourseItemInfoText"
                },
            );
            let title = if modern {
                c::element_select_first(item, ".title___3o2RH")
                    .map(ch::text)
                    .unwrap_or_default()
            } else {
                details.first().map(|el| ch::text(*el)).unwrap_or_default()
            };
            let title_match = c::match_entire(r"^(.+?)\s+([0-9]+(?:\.[0-9]+)?)\s*学分?$", &title)
                .or_else(|| c::match_entire(r"^(.+?)\s+([0-9]+(?:\.[0-9]+)?)$", &title));
            let Some(title_match) = title_match else {
                continue;
            };
            let Some(credit) = c::to_float(&title_match[2]) else {
                continue;
            };
            let body: Vec<ElementRef<'_>> = if modern {
                details
            } else {
                details.into_iter().skip(1).collect()
            };
            for detail in body {
                let content = ch::text(detail);
                let Some((_, node_groups, _, _)) =
                    c::regex_find(r"第([0-9]+)节-第([0-9]+)节", &content)
                else {
                    continue;
                };
                let week_re = c::java_regex(r"[0-9]+(?:-+[0-9]+)?周");
                let week: Vec<String> = week_re
                    .find_iter(&content)
                    .filter_map(Result::ok)
                    .map(|m| {
                        c::java_regex(r"-+")
                            .replace_all(m.as_str(), "-")
                            .to_string()
                    })
                    .collect();
                let week = week.join(",");
                let teacher = c::regex_find(r"周([一-龥]+)", &content)
                    .map(|m| m.1[1].clone())
                    .unwrap_or_default();
                let fields: Vec<&str> = c::trim(&content).split_whitespace().collect();
                let room = if fields.len() > 2 {
                    fields[fields.len() - 1]
                } else {
                    ""
                };
                let nodes = format!("{}-{}", node_groups[1], node_groups[2]);
                push_slots(
                    &mut out,
                    &title_match[1],
                    room,
                    &teacher,
                    column_index as i32 + 1,
                    &nodes,
                    &week,
                    credit,
                    "",
                    0,
                );
            }
        }
    }
    out
}

/// vatuu(:247-265): 表头 星期一 列偏移; &nbsp; 视作换行; 四字段滑动窗。
fn vatuu(doc: &Html) -> Vec<Course> {
    let mut out = Vec::new();
    let Some(table) = crate::html::select_first(doc, ".table_border") else {
        return Vec::new();
    };
    if ch::id(table) == "table3" {
        return Vec::new();
    }
    let rows = c::element_select(table, "tr");
    let start = rows
        .first()
        .map(|row| {
            c::element_select(*row, "td")
                .iter()
                .position(|td| ch::text(*td).contains("星期一"))
                .map(|p| p as i32)
                .unwrap_or(-1)
        })
        .unwrap_or(-1);
    if start < 0 {
        return Vec::new();
    }
    for (row_index, row) in rows.iter().enumerate() {
        if row_index < 1 {
            continue;
        }
        for (column, cell) in td_children(*row).iter().enumerate() {
            let weekday = column as i32 - start + 1;
            if !(1..=7).contains(&weekday) {
                continue;
            }
            let fields = lines(&ch::inner_html(*cell).replace("&nbsp;", "<br>"));
            if fields.len() < 4 {
                continue;
            }
            for index in 0..=fields.len() - 4 {
                let Some(name_teacher) =
                    c::match_entire(r"^(.*)[（(]([^()（）]*)[）)]$", &fields[index])
                else {
                    continue;
                };
                push_slots(
                    &mut out,
                    &name_teacher[1],
                    &fields[index + 2],
                    &name_teacher[2],
                    weekday,
                    &row_index.to_string(),
                    &fields[index + 1],
                    0.0,
                    "",
                    0,
                );
            }
        }
    }
    out
}

/// yzzy(:267-281): 行即节 1..13; kbtc(this) 字体为名; 周次(节次) 整配。
fn yzzy(doc: &Html) -> Vec<Course> {
    let mut out = Vec::new();
    let rows = crate::html::select(doc, "#timetable tr");
    for (node, row) in rows.iter().enumerate() {
        if !(1..=13).contains(&node) {
            continue;
        }
        for (column, cell) in td_children(*row).iter().enumerate() {
            for item in c::element_select(*cell, ".kbcontent") {
                let fonts = c::element_select(item, "font");
                let name = fonts
                    .iter()
                    .find(|font| {
                        let raw = ch::attr(**font, "onmouseover");
                        let raw = raw.strip_suffix(';').unwrap_or(&raw);
                        raw == "kbtc(this)"
                    })
                    .map(|font| ch::text(*font))
                    .unwrap_or_default();
                // Jsoup 宽松接受无引号含括号的属性值; scraper 的 CSS 语法必须加引号,
                // 否则 Selector::parse 直接失败返回空集(等价于不匹配)。
                let raw = c::element_select_first(item, "font[title='周次(节次)']")
                    .map(ch::text)
                    .unwrap_or_default();
                let Some(week_match) = c::match_entire(r"^([^()]+)\(周\)(?:.*)$", &raw) else {
                    continue;
                };
                let room = c::element_select_first(item, "font[title='教室']")
                    .map(ch::text)
                    .unwrap_or_default();
                let teacher = c::element_select_first(item, "font[title='教师']")
                    .map(ch::text)
                    .unwrap_or_default();
                push_slots(
                    &mut out,
                    &name,
                    &room,
                    &teacher,
                    column as i32 + 1,
                    &node.to_string(),
                    &week_match[1],
                    0.0,
                    "",
                    0,
                );
            }
        }
    }
    out
}
