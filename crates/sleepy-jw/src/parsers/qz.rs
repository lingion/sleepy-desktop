//! JwQzParser.kt(234 行, b356e2349)直译: open class 的继承语义以配置结构
//! 组合复刻(Crazy/Br/WithNode/School/Fspt/Ustb 共享同一引擎)。基线缺陷保留:
//! 不滤 display:none、缺 #kbtable 抛 NO_TABLE_CONTAINER_MARKER、显式节次非法
//! 整体作废且不回退行号。Jsoup 语义经 common 单点(scraper 树)。

use scraper::{ElementRef, Html};

use crate::bounds::EXPLICIT_SCHEDULE_RESOURCE_BOUND;
use crate::course::Course;

use super::common as c;
use super::zf_variant::Dom;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Variant {
    Base,
    Crazy,
    Br,
    WithNode,
    SingleNode,
    Njust,
    Wit,
    Ecust,
    Ahut,
    Bjfu,
    Fspt,
    Ustb,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NameMode {
    Base,
    Br,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ConvertHook {
    None,
    Fspt,
    Ustb,
}

struct Config {
    table_name: &'static str,
    school_mapping: bool,
    school_type: Option<&'static str>,
    name_mode: NameMode,
    hook: ConvertHook,
}

impl Variant {
    fn config(self) -> Config {
        let base = Config {
            table_name: "kbcontent",
            school_mapping: false,
            school_type: None,
            name_mode: NameMode::Base,
            hook: ConvertHook::None,
        };
        match self {
            Variant::Base | Variant::WithNode => base,
            Variant::Crazy => Config {
                table_name: "kbcontent1",
                ..base
            },
            Variant::Br => Config {
                name_mode: NameMode::Br,
                ..base
            },
            Variant::SingleNode => Config {
                school_mapping: true,
                school_type: Some("qz_single_node"),
                ..base
            },
            Variant::Njust => Config {
                school_mapping: true,
                school_type: Some("qz_njust"),
                ..base
            },
            Variant::Wit => Config {
                table_name: "kbcontent1",
                school_mapping: true,
                school_type: Some("qz_wit"),
                ..base
            },
            Variant::Ecust => Config {
                school_mapping: true,
                school_type: Some("qz_ecust"),
                ..base
            },
            Variant::Ahut => Config {
                table_name: "kbcontent1",
                school_mapping: true,
                school_type: Some("qz_ahut"),
                ..base
            },
            Variant::Bjfu => Config {
                school_mapping: true,
                school_type: Some("qz_bjfu"),
                name_mode: NameMode::Br,
                ..base
            },
            Variant::Fspt => Config {
                school_mapping: true,
                hook: ConvertHook::Fspt,
                ..base
            },
            Variant::Ustb => Config {
                school_mapping: true,
                hook: ConvertHook::Ustb,
                ..base
            },
        }
    }
}

/// JwParseException 的桌面侧形态: 缺表时由生成入口返回, registry 映射为
/// attempt.exception = NO_TABLE_CONTAINER_MARKER(基线 attempts[0] 语义)。
#[derive(Debug, Clone, PartialEq)]
pub struct NoTable {
    pub parser_name: &'static str,
    pub ty: Option<&'static str>,
    pub course_count: usize,
    pub confidence: i32,
    pub matched_features: Vec<String>,
    pub exception: Option<&'static str>,
    /// 基线 JwParseException.message(JwQzParser.kt:148-149)逐字。
    pub message: &'static str,
}

/// Kotlin Elements.text: 逐元素 Jsoup text 以单空格连接。
fn field_text(root: ElementRef<'_>, title: &str) -> String {
    c::trim(&c::elements_text(&c::by_attr_value(root, "title", title))).to_string()
}

/// Kotlin String.substringAfterLast(char)。
fn after_last(s: &str, ch: char) -> String {
    match s.rsplit_once(ch) {
        Some((_, tail)) => tail.to_string(),
        None => s.to_string(),
    }
}

/// Kotlin split(regex, limit = 2): 首段。
fn first_part(re: &fancy_regex::Regex, s: &str) -> String {
    match re.find(s) {
        Ok(Some(m)) => s[..m.start()].to_string(),
        _ => s.to_string(),
    }
}

/// Kotlin Regex.replace(Regex, ""): 全局替换。
fn regex_remove(re: &fancy_regex::Regex, s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut last = 0;
    for m in re.find_iter(s).flatten() {
        out.push_str(&s[last..m.start()]);
        last = m.end();
    }
    out.push_str(&s[last..]);
    out
}

/// Kotlin split(Regex)。
fn regex_split(re: &fancy_regex::Regex, s: &str) -> Vec<String> {
    re.split(s).flatten().map(str::to_string).collect()
}

fn parent_elements<'a>(el: ElementRef<'a>) -> Vec<ElementRef<'a>> {
    let mut out = Vec::new();
    let mut cur = el.parent().and_then(ElementRef::wrap);
    while let Some(p) = cur {
        out.push(p);
        cur = p.parent().and_then(ElementRef::wrap);
    }
    out
}

fn closest_table_id(el: ElementRef<'_>) -> Option<ego_tree::NodeId> {
    parent_elements(el)
        .into_iter()
        .find(|p| p.value().name() == "table")
        .map(|p| p.id())
}

/// JwQzParser.parseCourseName: 课名行取第一段(按 title 属性截断, br 拆行)。
fn parse_course_name(cfg: &Config, info_str: &str) -> String {
    if cfg.name_mode == NameMode::Br {
        let head = info_str
            .split_once("<br>")
            .map(|(a, _)| a)
            .unwrap_or(info_str);
        return c::trim(&c::text(Html::parse_fragment(head).root_element())).to_string();
    }
    let cut = super::common::java_regex(r"<(?:font|span)\b[^>]*\btitle\s*=");
    let prefix = first_part(cut, info_str);
    let br = super::common::java_regex(r"(?i)<br\s*/?>");
    let lines: Vec<String> = regex_split(&br, &prefix)
        .iter()
        .map(|part| c::trim(&c::text(Html::parse_fragment(part).root_element())).to_string())
        .filter(|line| !c::is_blank(line))
        .collect();
    let Some(first) = lines.first() else {
        return String::new();
    };
    if first.starts_with("节次:") {
        if let Some(hit) = lines.iter().find(|line| line.contains("学时]")) {
            let before_bracket = hit.split_once('[').map(|(a, _)| a).unwrap_or(hit);
            let before_serial = before_bracket
                .split_once("课序号")
                .map(|(a, _)| a)
                .unwrap_or(before_bracket);
            return c::trim(before_serial).to_string();
        }
        return lines
            .iter()
            .rev()
            .find(|line| !line.starts_with("节次:") && c::match_entire(r"分组\d+", line).is_none())
            .cloned()
            .unwrap_or_default();
    }
    let joined = lines.join(" ");
    c::trim(
        joined
            .split_once("课序号")
            .map(|(a, _)| a)
            .unwrap_or(&joined),
    )
    .to_string()
}

fn row_nodes(cfg: &Config, row: i32) -> (i32, i32) {
    let linear = || (row * 2 - 1, row * 2);
    let Some(school) = cfg.school_type else {
        return linear();
    };
    if school == "qz_single_node" {
        return (row, row);
    }
    let mapping: &[(i32, i32)] = match school {
        "qz_njust" => &[(1, 3), (4, 5), (6, 7), (8, 10), (11, 13)],
        "qz_wit" => &[(1, 2), (3, 4), (6, 7), (8, 9), (10, 12)],
        "qz_ecust" => &[
            (1, 2),
            (3, 4),
            (4, 4),
            (5, 6),
            (7, 8),
            (8, 8),
            (9, 10),
            (11, 12),
        ],
        "qz_ahut" => &[(1, 2), (3, 4), (5, 6), (7, 8), (9, 11), (12, 12)],
        "qz_bjfu" => &[(1, 2), (3, 4), (5, 5), (6, 7), (8, 9), (10, 11), (12, 12)],
        _ => &[],
    };
    if row < 1 {
        return linear();
    }
    mapping
        .get((row - 1) as usize)
        .copied()
        .unwrap_or_else(linear)
}

/// JwQzParser.parseNodes: 紧凑四位数/区间/离散节次, 任一非法整体作废。
fn parse_nodes(text: &str) -> Vec<(i32, i32)> {
    let mut cleaned = c::trim(text).to_string();
    if cleaned.starts_with('[') && cleaned.ends_with(']') && cleaned.len() >= 2 {
        cleaned = cleaned[1..cleaned.len() - 1].to_string();
    }
    if let Some(rest) = cleaned.strip_prefix('第') {
        cleaned = rest.to_string();
    }
    if let Some(rest) = cleaned.strip_suffix('节') {
        cleaned = rest.to_string();
    }
    cleaned = c::trim(&cleaned).to_string();
    let mut values: std::collections::BTreeSet<i32> = std::collections::BTreeSet::new();
    let ws = super::common::java_regex(r"\s+");
    for part in regex_split(&super::common::java_regex(r"[,，、]"), &cleaned) {
        let token = regex_remove(ws, &part);
        let Some(range) = c::match_entire(r"(\d+)(?:-(\d+))?", &token) else {
            return Vec::new();
        };
        let packed = range[2].is_empty() && token.chars().count() == 4;
        let start_text = if packed {
            token.chars().take(2).collect::<String>()
        } else {
            range[1].clone()
        };
        let Some(start) = c::to_int(&start_text) else {
            return Vec::new();
        };
        let end = if packed {
            let tail_text: String = token.chars().skip(token.chars().count() - 2).collect();
            let Some(end) = c::to_int(&tail_text) else {
                return Vec::new();
            };
            end
        } else if range[2].is_empty() {
            start
        } else {
            let Some(end) = c::to_int(&range[2]) else {
                return Vec::new();
            };
            end
        };
        if !(1..=EXPLICIT_SCHEDULE_RESOURCE_BOUND).contains(&start)
            || !(start..=EXPLICIT_SCHEDULE_RESOURCE_BOUND).contains(&end)
        {
            return Vec::new();
        }
        values.extend(start..=end);
    }
    let mut runs: Vec<(i32, i32)> = Vec::new();
    for node in values {
        match runs.last_mut() {
            Some(prev) if prev.1 + 1 == node => prev.1 = node,
            _ => runs.push((node, node)),
        }
    }
    runs
}

/// JwQzParser.courseBlocks: "-----" 分段 + 非字段行开启下一门课。
fn course_blocks(html: &str) -> Vec<String> {
    let dashes = super::common::java_regex(r"-{5,}");
    let br = super::common::java_regex(r"(?i)<br\s*/?>");
    let mut out = Vec::new();
    for part in regex_split(&dashes, html) {
        let mut buffer = String::new();
        let mut has_fields = false;
        for line in regex_split(&br, &part) {
            let fragment = Html::parse_fragment(&line);
            let text = c::trim(&c::text(fragment.root_element())).to_string();
            if buffer.is_empty() && text.is_empty() {
                continue;
            }
            let is_field = c::select_first(&fragment, "[title]").is_some()
                || line.contains("xsks")
                || c::match_entire(r"\d.*\[.+].*", &text).is_some();
            if has_fields && !is_field && !text.is_empty() {
                out.push(std::mem::take(&mut buffer));
                has_fields = false;
            }
            buffer.push_str(&line);
            buffer.push_str("<br>");
            has_fields = has_fields || is_field;
        }
        if has_fields {
            out.push(buffer);
        }
    }
    out
}

fn convert_body(day: i32, node_count: i32, info_str: &str) -> Vec<Course> {
    let cfg = Variant::Base.config();
    convert_core(&cfg, day, node_count, info_str)
}

fn convert_cfg(cfg: &Config, day: i32, node_count: i32, info_str: &str) -> Vec<Course> {
    match cfg.hook {
        ConvertHook::None => convert_core(cfg, day, node_count, info_str),
        ConvertHook::Fspt => {
            let mut dom = Dom::parse_fragment(info_str);
            let Some(time_id) = dom.first_by_attr("title", "周次(节次)") else {
                return Vec::new();
            };
            let time_text = c::text(dom.el(time_id)).to_string();
            let before = time_text
                .split_once('[')
                .map(|(a, _)| a)
                .unwrap_or(&time_text)
                .replace("(周)", "周");
            dom.set_text(time_id, &before);
            for id in dom.all_by_attr("title", "节次") {
                dom.remove(id);
            }
            convert_core(cfg, day, node_count, &dom.inner_html())
        }
        ConvertHook::Ustb => {
            let mut dom = Dom::parse_fragment(info_str);
            let Some(room_id) = dom.first_by_attr("title", "教室") else {
                return Vec::new();
            };
            let nbsp = super::common::java_regex(r"(?:&nbsp;)+");
            let room_html = dom.element_html(room_id);
            // Kotlin split(regex, limit = 2): 首个 &nbsp; 段前后切一刀, 余段原样。
            let parts: Vec<String> = match nbsp.find(&room_html).ok().flatten() {
                Some(m) => vec![
                    room_html[..m.start()].to_string(),
                    room_html[m.end()..].to_string(),
                ],
                None => vec![room_html.clone()],
            };
            let parts: Vec<String> = parts
                .iter()
                .map(|p| c::trim(&c::text(Html::parse_fragment(p).root_element())).to_string())
                .collect();
            if parts.len() != 2 {
                return Vec::new();
            }
            let location = {
                let raw = c::trim(&c::elements_text(&c::by_attr_value(
                    dom.root_el(),
                    "title",
                    "上课地点",
                )))
                .to_string();
                strip_surrounding(&raw, "[", "]")
            };
            dom.set_text(room_id, &format!("{location}{}", parts[0]));
            for id in dom.all_by_attr("title", "节次") {
                dom.remove(id);
            }
            let root_id = dom.root_el().id();
            dom.append_fragment(
                root_id,
                &format!(
                    "<font title=\"周次\">{}</font>",
                    super::zf_variant::escape_text(&parts[1])
                ),
            );
            convert_core(cfg, day, node_count, &dom.inner_html())
        }
    }
}

fn strip_surrounding(value: &str, prefix: &str, suffix: &str) -> String {
    if value.len() >= prefix.len() + suffix.len()
        && value.starts_with(prefix)
        && value.ends_with(suffix)
    {
        value[prefix.len()..value.len() - suffix.len()].to_string()
    } else {
        value.to_string()
    }
}

fn convert_core(cfg: &Config, day: i32, node_count: i32, info_str: &str) -> Vec<Course> {
    let course_html = Html::parse_fragment(info_str);
    let root = course_html.root_element();
    let course_name = parse_course_name(cfg, info_str);
    if c::is_blank(&course_name) || !(1..=7).contains(&day) {
        return Vec::new();
    }
    let teacher = {
        let primary = field_text(root, "老师");
        if primary.is_empty() {
            field_text(root, "教师")
        } else {
            primary
        }
    };
    let room = {
        let merged = format!("{}{}", field_text(root, "教室"), field_text(root, "分组"));
        if merged.is_empty() {
            field_text(root, "上课地点")
        } else {
            merged
        }
    };
    let combined = field_text(root, "周次(节次)");
    let br = super::common::java_regex(r"(?i)<br\s*/?>");
    let enrollment = c::by_attr_value(root, "title", "选课人数")
        .into_iter()
        .next()
        .and_then(|first| regex_split(&br, &first.inner_html()).into_iter().nth(1))
        .map(|line| c::text(Html::parse_fragment(&line).root_element()).to_string())
        .unwrap_or_default();
    let time = if !combined.is_empty() {
        combined
    } else {
        let weekly = field_text(root, "周次");
        if !weekly.is_empty() {
            weekly
        } else {
            enrollment
        }
    }
    .replace('（', "(")
    .replace('）', ")");
    if c::is_blank(&time) {
        return Vec::new();
    }
    let bracket = c::regex_find(r"\[([^]]*)]", &time);
    let tail = if bracket.is_none() {
        c::regex_find_java_dollar(r"(?:\s+|(?<=\)))(第?[0-9][0-9,，、\s-]*节)\s*$", &time)
    } else {
        None
    };
    let week_text = if let Some((_, _, start, _)) = &bracket {
        time[..*start].to_string()
    } else if let Some((_, _, start, _)) = &tail {
        time[..*start].to_string()
    } else {
        time.clone()
    };
    let independent = field_text(root, "节次")
        .replace('（', "(")
        .replace('）', ")");
    let explicit = bracket
        .as_ref()
        .map(|(_, groups, _, _)| groups[1].clone())
        .or_else(|| tail.as_ref().map(|(_, groups, _, _)| groups[1].clone()))
        .or_else(|| {
            if c::is_blank(&independent) {
                None
            } else {
                Some(after_last(&independent, ')'))
            }
        });
    let nodes = match explicit {
        Some(explicit) => parse_nodes(&explicit),
        None => vec![row_nodes(cfg, node_count)],
    };
    if nodes.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for segment in regex_split(&super::common::java_regex(r"[,，、\\]"), &week_text) {
        let ty = if segment.contains('单') {
            1
        } else if segment.contains('双') {
            2
        } else {
            0
        };
        let normalized = regex_remove(&super::common::java_regex(r"[第周单双()\s]"), &segment);
        let Some(range) = c::match_entire(r"(\d+)(?:-(\d+))?", &normalized) else {
            continue;
        };
        let Some(start) = c::to_int(&range[1]) else {
            continue;
        };
        let end = if range[2].is_empty() {
            start
        } else {
            let Some(end) = c::to_int(&range[2]) else {
                continue;
            };
            end
        };
        if start <= 0 || end < start {
            continue;
        }
        for (first, last) in &nodes {
            let mut course = Course::new(
                &course_name,
                &room,
                &teacher,
                day,
                *first,
                *last,
                start,
                end,
            );
            course.course_type = ty;
            out.push(course);
        }
    }
    out
}

fn weekday(text: &str) -> Option<i32> {
    let trimmed = c::trim(text);
    let label = trimmed.strip_prefix("星期").unwrap_or(trimmed);
    let label = label.strip_prefix('周').unwrap_or(label);
    match label {
        "一" => Some(1),
        "二" => Some(2),
        "三" => Some(3),
        "四" => Some(4),
        "五" => Some(5),
        "六" => Some(6),
        "日" | "天" => Some(7),
        _ => None,
    }
}

pub fn generate(variant: Variant, source: &str) -> Result<Vec<Course>, NoTable> {
    let cfg = variant.config();
    let doc = Html::parse_document(source);
    let root = doc.root_element();
    if !cfg.school_mapping && cfg.table_name == "kbcontent" {
        if let Some(courses) = super::qz_modern::parse(source) {
            return Ok(courses);
        }
        if c::by_id(root, "kbtable").is_none()
            && c::select_first(&doc, "table#timetable .kbcontent").is_some()
        {
            return Ok(super::qz_timetable::generate(source));
        }
    }
    let Some(table) = c::by_id(root, "kbtable").or_else(|| c::by_id(root, "timetable")) else {
        return Err(NoTable {
            parser_name: "JwQzParser",
            ty: Some("qz"),
            course_count: 0,
            confidence: confidence(variant, source),
            matched_features: matched_features(variant, source),
            exception: Some("NO_TABLE_CONTAINER_MARKER"),
            message: "页面缺少 #kbtable，可能未到达课表页/选错教务类型",
        });
    };
    let mut courses = Vec::new();
    let mut node_count = 0;
    let mut days: Vec<i32> = (1..=7).collect();
    for tr in c::element_select(table, "tr") {
        if closest_table_id(tr) != Some(table.id()) {
            continue;
        }
        let cells: Vec<ElementRef> = tr
            .children()
            .filter_map(ElementRef::wrap)
            .filter(|e| {
                let name = e.value().name();
                name == "td" || name == "th"
            })
            .collect();
        let header_days: Vec<i32> = cells
            .iter()
            .filter_map(|cell| weekday(&c::text(*cell)))
            .collect();
        if header_days.len() == 7 {
            let mut distinct: Vec<i32> = header_days.clone();
            distinct.sort_unstable();
            distinct.dedup();
            if distinct.len() == 7 {
                days = header_days;
                continue;
            }
        }
        let tds: Vec<ElementRef> = cells
            .iter()
            .copied()
            .filter(|e| e.value().name() == "td")
            .collect();
        if tds.is_empty() {
            continue;
        }
        let day_cells: Vec<ElementRef> = if tds.len() >= 7 {
            tds[tds.len() - 7..].to_vec()
        } else {
            tds.iter()
                .copied()
                .skip_while(|td| {
                    c::by_class(*td, cfg.table_name).is_empty()
                        && c::match_entire(
                            r"第?[一二三四五六七八九十0-9-]+节|上午|下午|晚上",
                            c::trim(&c::text(*td)),
                        )
                        .is_some()
                })
                .collect()
        };
        let spanned = day_cells
            .iter()
            .any(|td| td.value().attr("colspan").and_then(c::to_int).unwrap_or(1) > 1);
        if day_cells.is_empty() || spanned {
            continue;
        }
        node_count += 1;
        for (index, td) in day_cells.iter().enumerate() {
            for content in c::by_class(*td, cfg.table_name) {
                if parent_elements(content).into_iter().any(|p| {
                    p.id() != td.id() && p.value().classes().any(|cls| cls == cfg.table_name)
                }) {
                    continue;
                }
                if c::is_blank(&c::text(content)) {
                    continue;
                }
                let day = days[index];
                for block in course_blocks(&content.inner_html()) {
                    courses.extend(convert_cfg(&cfg, day, node_count, &block));
                }
            }
        }
    }
    Ok(courses)
}

pub fn confidence(variant: Variant, source: &str) -> i32 {
    let cfg = variant.config();
    let doc = Html::parse_document(source);
    let root = doc.root_element();
    let modern = !cfg.school_mapping && cfg.table_name == "kbcontent";
    if modern && !super::qz_modern::features(source).is_empty() {
        return 100;
    }
    if c::by_id(root, "kbtable").is_none()
        && c::select_first(&doc, "table#timetable .kbcontent [title='周次(节次)']").is_some()
    {
        return 100;
    }
    let Some(kb) = c::by_id(root, "kbtable").or_else(|| c::by_id(root, "timetable")) else {
        return 0;
    };
    let hit = c::by_class(kb, cfg.table_name).iter().any(|content| {
        !c::element_select(
            *content,
            "[title='周次(节次)'], [title='周次'], [title='选课人数']",
        )
        .is_empty()
    });
    if hit {
        return 100;
    }
    let font_count = ["老师", "教师", "教室", "周次(节次)"]
        .iter()
        .map(|t| c::by_attr_value(root, "title", t).len())
        .sum::<usize>();
    if font_count >= 3 {
        100
    } else if !c::by_class(kb, cfg.table_name).is_empty() {
        70
    } else {
        30
    }
}

pub fn matched_features(variant: Variant, source: &str) -> Vec<String> {
    let cfg = variant.config();
    let doc = Html::parse_document(source);
    let root = doc.root_element();
    let mut features: Vec<String> = Vec::new();
    if !cfg.school_mapping && cfg.table_name == "kbcontent" {
        features.extend(super::qz_modern::features(source));
    }
    if c::by_id(root, "kbtable").is_some() {
        features.push("id=kbtable".to_string());
    }
    if c::select_first(&doc, &format!("table#timetable .{}", cfg.table_name)).is_some() {
        features.push("id=timetable".to_string());
    }
    if !c::by_class(root, cfg.table_name).is_empty() {
        features.push(format!("class={}", cfg.table_name));
    }
    for title in [
        "老师",
        "教师",
        "教室",
        "上课地点",
        "周次",
        "节次",
        "选课人数",
        "周次(节次)",
    ] {
        if !c::by_attr_value(root, "title", title).is_empty() {
            features.push(format!("title={title}"));
        }
    }
    match variant {
        Variant::Br => features.push("br-not-font".to_string()),
        Variant::WithNode => {
            let with_node = c::by_attr_value(root, "title", "周次(节次)");
            if with_node.iter().any(|el| c::text(*el).contains(' ')) {
                features.push("title=周次(节次)空格".to_string());
            } else if !c::by_attr_value(root, "title", "周次").is_empty() {
                features.push("title=周次独立".to_string());
                features.push("title=节次独立".to_string());
            }
        }
        _ => {
            if let Some(school) = cfg.school_type {
                features.push(format!("declared-row-map={school}"));
            }
        }
    }
    features
}

/// registry 工厂键 → Variant(QZ_HTML_TYPES 14 键; qz/qz_2017/qz_2024 = Base)。
pub fn variant_for_key(ty: &str) -> Option<Variant> {
    Some(match ty {
        "qz" | "qz_2017" | "qz_2024" => Variant::Base,
        "qz_crazy" => Variant::Crazy,
        "qz_br" => Variant::Br,
        "qz_with_node" => Variant::WithNode,
        "qz_single_node" => Variant::SingleNode,
        "qz_njust" => Variant::Njust,
        "qz_wit" => Variant::Wit,
        "qz_ecust" => Variant::Ecust,
        "qz_ahut" => Variant::Ahut,
        "qz_bjfu" => Variant::Bjfu,
        "qz_fspt" => Variant::Fspt,
        "qz_ustb" => Variant::Ustb,
        _ => return None,
    })
}

/// JwQzParser("").convert(day, 1, cellHtml) 对位(zf_variant table_tb 消费)。
pub fn convert_base(day: i32, node_count: i32, cell_html: &str) -> Vec<Course> {
    convert_body(day, node_count, cell_html)
}
