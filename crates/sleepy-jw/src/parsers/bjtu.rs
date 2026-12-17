//! JwBjtuParser.kt(402 行, b356e2349)直译: 北交大 AA 教学支撑平台课表。
//! 组合源 DOC_MARKER 切段独立解析取课程数最多者(并列 schedule 优先);
//! 周次文法锚定形态 第..周(单/双), 形态内数字 token 展开 1..30,
//! 步长切段(1 连续每周/2 连续单双/缺口断段); 表头星期列定位,
//! 行首 第N节, 课程格 div 块(ellipsis title 单 part), 名|周文|室|师|日
//! 分组合并相邻节次; 异族协议/登录页守卫; 无表头兜底 undergrad_legacy。

use std::collections::BTreeSet;

use indexmap::IndexMap;
use scraper::{ElementRef, Html};

use sleepy_core::wakeup::compat::html as ch;

use crate::course::Course;

use super::common as c;

/// JwCourse.type 契约(:38-40)。
pub const TYPE_DEFAULT: i32 = 0;
pub const TYPE_ODD: i32 = 1;
pub const TYPE_EVEN: i32 = 2;

/// 组合源分段标记(:43)。
pub const DOC_MARKER_PREFIX: &str = "<!--sleepy-bjtu-doc:";

/// AA 课表数据端点(:46-47)。
pub const PATH_STUSCHEDULE: &str = "/course_selection/courseselect/stuschedule/";
pub const PATH_SCHEDULE: &str = "/course_selection/courseselecttask/schedule/";

/// host 锚点(:50)。
pub const HOST_SUFFIX: &str = "bjtu.edu.cn";

/// 跨语言 invariant 源码常量(:57-58): BJTU_FETCH_JS 的 JS 字符串字面量
/// 解析后与此逐字符相等。
pub const PERIOD_LABEL_RE_SRC: &str = r"第\s*(\d+)\s*节";
pub const PERIOD_TIME_RE_SRC: &str = r"(\d{1,2}:\d{2})\s*[-–—~至]\s*(\d{1,2}:\d{2})";

const WEEK_FORM_RE: &str = r"第[\d,，、\s\-~—–－至到]+?周(?:\s*[（(]\s*(单|双)\s*[）)])?";
const WEEK_NUM_RE: &str = r"(\d{1,2})(?:\s*[-~—–－至到]\s*(\d{1,2}))?";
const FOREIGN_ANCHOR_RE: &str = r"jwglxt|xskbcx|zftal|default2\.aspx|xs_main|jqGrid";
const LOGIN_PAGE_RE: &str = r"/client/login/|csrfmiddlewaretoken";
const DAY_ANCHOR: &str = "星期一";
const MAX_WEEK: i32 = 30;

/// sections(:96-111): 无标记整体一段 plain; 有标记逐段 (label, body)。
pub(crate) fn sections(source: &str) -> Vec<(String, String)> {
    if !source.contains(DOC_MARKER_PREFIX) {
        return vec![("plain".to_string(), source.to_string())];
    }
    let mut out = Vec::new();
    let mut idx = source.find(DOC_MARKER_PREFIX);
    while let Some(i) = idx {
        let label_start = i + DOC_MARKER_PREFIX.len();
        let Some(arrow_rel) = source[label_start..].find("-->") else {
            break;
        };
        let arrow = label_start + arrow_rel;
        let label = c::trim(&source[label_start..arrow]).to_string();
        let body_start = arrow + 3;
        let next = source[body_start..]
            .find(DOC_MARKER_PREFIX)
            .map(|r| body_start + r);
        let body_end = next.unwrap_or(source.len());
        out.push((label, source[body_start..body_end].to_string()));
        idx = next;
    }
    out
}

/// parseWeekRuns(:126-165): 逐形态展开+步长切段+distinct。
pub fn parse_week_runs(text: &str) -> Vec<(i32, i32, i32)> {
    let form_re = c::java_regex(WEEK_FORM_RE);
    let num_re = c::java_regex(WEEK_NUM_RE);
    let mut out: Vec<(i32, i32, i32)> = Vec::new();
    for form in form_re.find_iter(text).filter_map(|m| m.ok()) {
        let form_text = form.as_str();
        let mut nums: Vec<(i32, Option<i32>)> = Vec::new();
        for m in num_re.captures_iter(form_text).filter_map(|m| m.ok()) {
            let Some(a) = c::to_int(&m[1]) else { continue };
            let b = m
                .get(2)
                .filter(|g| !g.as_str().is_empty())
                .and_then(|g| c::to_int(g.as_str()));
            nums.push((a, b));
        }
        if nums.is_empty() {
            continue;
        }
        let captures = form_re.captures(form_text).ok().flatten();
        let parity = match captures
            .as_ref()
            .and_then(|cp| cp.get(1))
            .map(|g| g.as_str())
        {
            Some("单") => 1,
            Some("双") => 0,
            _ => -1,
        };
        let mut weeks: BTreeSet<i32> = BTreeSet::new();
        for (a, b) in nums {
            for c_week in a..=b.unwrap_or(a) {
                if (1..=MAX_WEEK).contains(&c_week) {
                    weeks.insert(c_week);
                }
            }
        }
        let filtered: Vec<i32> = if parity >= 0 {
            weeks.into_iter().filter(|it| it % 2 == parity).collect()
        } else {
            weeks.into_iter().collect()
        };
        if filtered.is_empty() {
            continue;
        }
        let mut run_start = 0;
        let mut prev = 0;
        let mut step = 0;
        for w in filtered {
            if run_start == 0 {
                run_start = w;
                prev = w;
                step = 0;
            } else if w == prev + 1 && step != 2 {
                prev = w;
                step = 1;
            } else if w == prev + 2 && step != 1 {
                prev = w;
                step = 2;
            } else {
                out.push(mk_run(run_start, prev, step));
                run_start = w;
                prev = w;
                step = 0;
            }
        }
        out.push(mk_run(run_start, prev, step));
    }
    let mut distinct: Vec<(i32, i32, i32)> = Vec::new();
    for run in out {
        if !distinct.contains(&run) {
            distinct.push(run);
        }
    }
    distinct
}

/// mkRun(:168-175)。
fn mk_run(start_week: i32, end_week: i32, step: i32) -> (i32, i32, i32) {
    let ty = if step == 2 && start_week % 2 == 1 {
        TYPE_ODD
    } else if step == 2 {
        TYPE_EVEN
    } else {
        TYPE_DEFAULT
    };
    (start_week, end_week, ty)
}

/// dayOfWeek(:178-185): 星期X/礼拜X/周X → 1..7。
fn day_of_week(text: &str) -> i32 {
    let t = c::trim(text);
    if t.is_empty() || t.chars().count() > 4 {
        return 0;
    }
    for (suffix, day) in [
        ("一", 1),
        ("二", 2),
        ("三", 3),
        ("四", 4),
        ("五", 5),
        ("六", 6),
        ("日", 7),
        ("天", 7),
    ] {
        if t == format!("星期{suffix}")
            || t == format!("礼拜{suffix}")
            || t == format!("周{suffix}")
        {
            return day;
        }
    }
    0
}

/// hasTableAnchors(:191-195)。
fn has_table_anchors(s: &str) -> bool {
    s.contains(DAY_ANCHOR)
        && c::java_regex(PERIOD_LABEL_RE_SRC)
            .is_match(s)
            .unwrap_or(false)
        && s.contains('周')
        && !c::java_regex(FOREIGN_ANCHOR_RE)
            .is_match(s)
            .unwrap_or(false)
}

/// isLoginLike(:201-202)。
fn is_login_like(body: &str) -> bool {
    c::java_regex(LOGIN_PAGE_RE).is_match(body).unwrap_or(false) && !body.contains(DAY_ANCHOR)
}

/// sectionPriority(:250-254)。
fn section_priority(label: &str) -> i32 {
    match label {
        "schedule" => 2,
        "stuschedule" => 1,
        _ => 0,
    }
}

/// generateCourseList(:216-233)。
pub fn generate(source: &str) -> Vec<Course> {
    if !source.contains(DOC_MARKER_PREFIX)
        && c::java_regex(FOREIGN_ANCHOR_RE)
            .is_match(source)
            .unwrap_or(false)
    {
        return Vec::new();
    }
    let mut best: Option<(usize, i32, Vec<Course>)> = None;
    for (label, body) in sections(source) {
        if is_login_like(&body) {
            continue;
        }
        let Some(courses) = parse_table(&body) else {
            continue;
        };
        if courses.is_empty() {
            continue;
        }
        let key = (courses.len(), section_priority(&label));
        let better = match &best {
            None => true,
            Some((n, p, _)) => key > (*n, *p),
        };
        if better {
            best = Some((key.0, key.1, courses));
        }
    }
    match best {
        Some((_, _, courses)) => courses,
        None => super::undergrad_legacy::generate(source, "bjtu"),
    }
}

/// confidence(:235-239)。
pub fn confidence(source: &str) -> i32 {
    if source.contains(DOC_MARKER_PREFIX) {
        95
    } else if has_table_anchors(source) {
        92
    } else {
        0
    }
}

/// matchedFeatures(:241-253)。
pub fn matched_features(source: &str) -> Vec<String> {
    let mut hits = Vec::new();
    if source.contains(DOC_MARKER_PREFIX) {
        hits.push("bjtu:combined-doc".to_string());
    }
    for (label, _) in sections(source) {
        if label == "stuschedule" {
            hits.push("path:stuschedule".to_string());
        }
        if label == "schedule" {
            hits.push("path:schedule".to_string());
        }
    }
    if source.contains(DAY_ANCHOR) {
        hits.push("th:星期一".to_string());
    }
    if c::java_regex(PERIOD_LABEL_RE_SRC)
        .is_match(source)
        .unwrap_or(false)
    {
        hits.push("cell:第N节".to_string());
    }
    if c::java_regex(PERIOD_TIME_RE_SRC)
        .is_match(source)
        .unwrap_or(false)
    {
        hits.push("cell:[HH:MM-HH:MM]".to_string());
    }
    if c::java_regex(LOGIN_PAGE_RE)
        .is_match(source)
        .unwrap_or(false)
    {
        hits.push("guard:login-page".to_string());
    }
    if !source.contains(DOC_MARKER_PREFIX)
        && c::java_regex(FOREIGN_ANCHOR_RE)
            .is_match(source)
            .unwrap_or(false)
    {
        hits.push("guard:foreign-anchor".to_string());
    }
    hits
}

/// 课程格块解析中间态(:210-217 BlockInfo)。
struct BlockInfo {
    name: String,
    day: i32,
    node: i32,
    weeks_text: String,
    teacher: String,
    room: String,
}

/// parseTable(:261-330): None = 找不到表头。
fn parse_table(html: &str) -> Option<Vec<Course>> {
    let doc = Html::parse_document(html);
    let rows = ch::select(&doc, "tr");
    let mut day_start_col: i32 = -1;
    for tr in &rows {
        let cells = table_cells(*tr);
        let first_day_col = cells
            .iter()
            .position(|cell| day_of_week(&ch::text(*cell)) > 0);
        let idx = first_day_col.unwrap_or(cells.len());
        if cells.len() - idx >= 5 && first_day_col.is_some() {
            day_start_col = idx as i32;
            break;
        }
    }
    if day_start_col < 0 {
        return None;
    }
    let label_re = c::java_regex(PERIOD_LABEL_RE_SRC);
    let mut infos: Vec<BlockInfo> = Vec::new();
    for tr in &rows {
        let cells = table_cells(*tr);
        if cells.is_empty() {
            continue;
        }
        let first_text = ch::text(cells[0]);
        let Some(node) = label_re
            .captures(&first_text)
            .ok()
            .flatten()
            .and_then(|m| c::to_int(&m[1]))
        else {
            continue;
        };
        let end = (day_start_col as usize + 7).min(cells.len());
        for (col, &cell) in cells
            .iter()
            .enumerate()
            .take(end)
            .skip(day_start_col as usize)
        {
            let day = (col as i32) - day_start_col + 1;
            for block in cell_blocks(cell) {
                let name = course_name_of(block);
                if c::is_blank(&name) {
                    continue;
                }
                for (weeks_text, teacher) in parts_of(block) {
                    infos.push(BlockInfo {
                        name: name.clone(),
                        day,
                        node,
                        weeks_text,
                        teacher,
                        room: room_of(block),
                    });
                }
            }
        }
    }
    let mut groups: IndexMap<String, Vec<BlockInfo>> = IndexMap::new();
    for b in infos {
        let key = format!(
            "{}|{}|{}|{}|{}",
            b.name, b.weeks_text, b.room, b.teacher, b.day
        );
        groups.entry(key).or_default().push(b);
    }
    let mut courses: Vec<Course> = Vec::new();
    for members in groups.values() {
        let first = &members[0];
        let runs = parse_week_runs(&first.weeks_text);
        if runs.is_empty() {
            continue;
        }
        let nodes: Vec<i32> = members
            .iter()
            .map(|m| m.node)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let mut segments: Vec<(i32, i32)> = Vec::new();
        for n in nodes {
            match segments.last_mut() {
                Some(last) if n == last.1 + 1 => last.1 = n,
                _ => segments.push((n, n)),
            }
        }
        for (sn, en) in segments {
            for &(sw, ew, ty) in &runs {
                let mut course = Course::new(
                    &first.name,
                    &first.room,
                    &first.teacher,
                    first.day,
                    sn,
                    en,
                    sw,
                    ew,
                );
                course.course_type = ty;
                courses.push(course);
            }
        }
    }
    Some(courses)
}

/// tableCells(:333-334): 直接子 th/td 保序。
fn table_cells(tr: ElementRef<'_>) -> Vec<ElementRef<'_>> {
    ch::children(tr)
        .into_iter()
        .filter(|it| it.value().name() == "th" || it.value().name() == "td")
        .collect()
}

/// cellBlocks(:340-341): 直接子 div 非空; 空则整格一个块。
fn cell_blocks(cell: ElementRef<'_>) -> Vec<ElementRef<'_>> {
    let divs: Vec<ElementRef<'_>> = ch::children(cell)
        .into_iter()
        .filter(|it| it.value().name() == "div" && !c::is_blank(&ch::text(*it)))
        .collect();
    if divs.is_empty() {
        vec![cell]
    } else {
        divs
    }
}

/// courseNameOf(:344-352): 首个非 text-muted span; 兜底 ] 后文本。
fn course_name_of(block: ElementRef<'_>) -> String {
    let span = ch::element_select(block, "span")
        .into_iter()
        .find(|it| !ch::has_class(*it, "text-muted") && !c::is_blank(&ch::text(*it)));
    if let Some(span) = span {
        return c::trim(&ch::text(span)).to_string();
    }
    let text = c::trim(&ch::text(block)).to_string();
    let char_len = text.chars().count();
    if let Some((byte_idx, char_idx)) = text
        .char_indices()
        .enumerate()
        .find(|(_, (_, ch_))| *ch_ == ']')
        .map(|(ci, (bi, _))| (bi, ci))
    {
        if char_len > 0 && char_idx < char_len - 1 {
            return c::trim(&text[byte_idx + 1..]).to_string();
        }
    }
    text
}

/// partsOf(:360-376): ellipsis title 单 part; 否则直接子 div 含周各一 part。
fn parts_of(block: ElementRef<'_>) -> Vec<(String, String)> {
    let title = ch::attr(block, "title");
    if title.contains('周') {
        return vec![(title, teacher_of(block))];
    }
    let mut parts: Vec<(String, String)> = Vec::new();
    for d in ch::children(block) {
        if d.value().name() != "div" {
            continue;
        }
        let t = ch::text(d);
        if t.contains('周') {
            let teacher = distinct_join(ch::element_select(d, "i"));
            parts.push((t, teacher));
        }
    }
    let mut distinct: Vec<(String, String)> = Vec::new();
    for p in parts {
        if !distinct.contains(&p) {
            distinct.push(p);
        }
    }
    distinct
}

/// teacherOf(:379-381)。
fn teacher_of(block: ElementRef<'_>) -> String {
    distinct_join(ch::element_select(block, "i"))
}

fn distinct_join(els: Vec<ElementRef<'_>>) -> String {
    let mut names: Vec<String> = Vec::new();
    for el in els {
        let t = c::trim(&ch::text(el)).to_string();
        if !t.is_empty() && !names.contains(&t) {
            names.push(t);
        }
    }
    names.join(",")
}

/// roomOf(:384-386)。
fn room_of(block: ElementRef<'_>) -> String {
    ch::element_select(block, "span.text-muted")
        .into_iter()
        .map(|it| c::trim(&ch::text(it)).to_string())
        .find(|it| !it.is_empty())
        .unwrap_or_default()
}
