//! JwZfVariantHtml.kt(99 行, b356e2349)直译: table_tb 嵌套五段 p →
//! QZ convert; table1 纯位置 p 补 title → JwNewZfParser; Table6/table6
//! 重写 → JwOldZfParser(jw-4 接缝)。scraper 树可变(NodeMut)对位 Jsoup
//! attr/text/html 写操作; prettyPrint(false) 对位 inner_html 序列化。
//! QualName 键从微片段探取(scraper 0.29 未再导出 html5ever 类型)。

use ego_tree::NodeId;
use scraper::node::Node;
use scraper::{ElementRef, Html};

use crate::course::Course;

use super::common as c;

/// 从微片段解析器元素上摘取带目标属性的 attrs 容器(类型名不可达:
/// QualName/Attributes 未从 scraper 0.29 再导出, 经 std::mem::take 取得值)。
fn probe_attrs(name: &str) -> scraper::node::Attributes {
    let mut frag = Html::parse_fragment(&format!("<i {name}=\"\"></i>"));
    let el = c::element_select_first(frag.root_element(), "i").expect("probe element");
    let mut node = frag.tree.get_mut(el.id()).expect("probe node");
    if let Node::Element(e) = node.value() {
        return std::mem::take(&mut e.attrs);
    }
    unreachable!("probe element")
}

/// 可写 DOM: 持有 Html 树, 按 NodeId 定位后以 NodeMut 修改。
/// qz 变体钩子(Fspt/Ustb)复用: fragment 模式 + 属性定位 + 删除/追加。
pub(crate) struct Dom {
    html: Html,
}

impl Dom {
    fn parse(source: &str) -> Self {
        Self {
            html: Html::parse_document(source),
        }
    }

    /// Jsoup.parseBodyFragment 对位: 根 html 直接挂内容节点。
    pub(crate) fn parse_fragment(source: &str) -> Self {
        Self {
            html: Html::parse_fragment(source),
        }
    }

    pub(crate) fn root_el(&self) -> ElementRef<'_> {
        self.html.root_element()
    }

    /// getElementsByAttributeValue(...).firstOrNull()(含根自身)。
    pub(crate) fn first_by_attr(&self, key: &str, value: &str) -> Option<NodeId> {
        c::by_attr_value(self.root_el(), key, value)
            .first()
            .map(|el| el.id())
    }

    pub(crate) fn all_by_attr(&self, key: &str, value: &str) -> Vec<NodeId> {
        c::by_attr_value(self.root_el(), key, value)
            .iter()
            .map(|el| el.id())
            .collect()
    }

    /// Elements.remove() 单节点。
    pub(crate) fn remove(&mut self, id: NodeId) {
        if let Some(mut node) = self.html.tree.get_mut(id) {
            node.detach();
        }
    }

    pub(crate) fn element_html(&self, id: NodeId) -> String {
        self.el(id).inner_html()
    }

    /// body.html() 对位(fragment 模式): 根内容序列化。
    pub(crate) fn inner_html(&self) -> String {
        self.html.root_element().inner_html()
    }

    /// appendElement/append(html) 对位: fragment 内容并入目标尾部, 空壳移除。
    /// reparent_from_id_append(from) 语义 = 把 from 的全部子节点移入 self 尾部
    /// (不是移动 from 本身); 对 merged_root 调用一次即可搬空。
    pub(crate) fn append_fragment(&mut self, id: NodeId, fragment: &str) {
        let frag = Html::parse_fragment(fragment);
        let merged_root = {
            let mut node = self.html.tree.get_mut(id).expect("node");
            let _ = node.append_subtree(frag.tree);
            node.last_child().expect("merged root").id()
        };
        {
            let mut node = self.html.tree.get_mut(id).expect("node");
            node.reparent_from_id_append(merged_root);
        }
        if let Some(mut node) = self.html.tree.get_mut(merged_root) {
            node.detach();
        }
    }

    fn by_id(&self, id: &str) -> Option<NodeId> {
        c::by_id(self.html.root_element(), id).map(|el| el.id())
    }

    pub(crate) fn el(&self, id: NodeId) -> ElementRef<'_> {
        ElementRef::wrap(self.html.tree.get(id).expect("node")).expect("element")
    }

    fn set_attr(&mut self, id: NodeId, key: &str, value: &str) {
        let mut probe = probe_attrs(key);
        let pos = probe
            .iter()
            .position(|(k, _)| AsRef::<str>::as_ref(&k.local) == key)
            .expect("probe attr");
        let (qname, _) = probe.remove(pos);
        let mut node = self.html.tree.get_mut(id).expect("node");
        if let Node::Element(el) = node.value() {
            match el.attrs.iter_mut().find(|(k, _)| k.local == qname.local) {
                Some((_, v)) => *v = value.into(),
                None => el.attrs.push((qname, value.into())),
            }
        }
    }

    /// Jsoup Element.text(v): 清空子节点后放一个文本节点。
    pub(crate) fn set_text(&mut self, id: NodeId, value: &str) {
        let mut node = self.html.tree.get_mut(id).expect("node");
        while let Some(mut child) = node.first_child() {
            child.detach();
        }
        node.append(Node::Text(scraper::node::Text { text: value.into() }));
    }

    /// Jsoup Element.html(v): fragment 解析后把整棵 fragment 树并入,
    /// reparent body(或 fragment 根)的子节点到目标, 并入根保持孤儿。
    fn set_inner_html(&mut self, id: NodeId, fragment: &str) {
        let frag = Html::parse_fragment(fragment);
        {
            let mut node = self.html.tree.get_mut(id).expect("node");
            while let Some(mut child) = node.first_child() {
                child.detach();
            }
        }
        let donor = frag.root_element().id();
        // html 容器 → 其 body(无 body 时 html 自身)的子节点即 fragment 内容。
        let source_parent = self.find_body(&frag, donor);
        {
            let mut node = self.html.tree.get_mut(id).expect("node");
            let _ = node.append_subtree(frag.tree);
        }
        // append_subtree 后 frag 的 NodeId 被 offset 平移: 由并入根重定位。
        let merged_root = {
            let mut node = self.html.tree.get_mut(id).expect("node");
            node.last_child().expect("merged root").id()
        };
        let body = self.find_body_by_offset(merged_root, source_parent);
        let mut node = self.html.tree.get_mut(id).expect("node");
        node.reparent_from_id_append(body);
        node.reparent_from_id_append(merged_root);
    }

    fn find_body(&self, frag: &Html, root: NodeId) -> Option<&'static str> {
        let el = ElementRef::wrap(frag.tree.get(root).expect("root"))?;
        if el.value().name() == "html" && c::element_select_first(el, "body").is_some() {
            return Some("body");
        }
        None
    }

    fn find_body_by_offset(&self, merged_root: NodeId, want_body: Option<&'static str>) -> NodeId {
        if want_body == Some("body") {
            if let Some(el) = ElementRef::wrap(self.html.tree.get(merged_root).expect("root")) {
                if let Some(body) = c::element_select_first(el, "body") {
                    return body.id();
                }
            }
        }
        merged_root
    }

    /// outerHtml(prettyPrint=false): 根元素序列化。
    fn outer_html(&self) -> String {
        self.html.root_element().html()
    }
}

pub fn parse(source: &str) -> Option<Vec<Course>> {
    parse_result(source).unwrap_or_default()
}

/// table_tb 坐标转换和 Table6/table6 重写通路保留基线异常上抛。
/// 异常经 Result 传播到 registry exception 字段, 不返回部分课程或继续回退。
/// Ok(None) 表示没有变体产物; Err 表示当前候选解析失败。
pub fn parse_result(source: &str) -> Result<Option<Vec<Course>>, String> {
    let mut dom = Dom::parse(source);
    if let Some(table_tb) = dom.by_id("table_tb") {
        let courses = parse_nested(dom.el(table_tb))?;
        if !courses.is_empty() {
            return Ok(Some(courses));
        }
    }
    if let Some(new_table) = dom.by_id("table1") {
        let has_title = c::element_select_first(dom.el(new_table), "td[id] .title").is_some();
        if has_title {
            let cells: Vec<NodeId> = c::element_select(dom.el(new_table), "td[id]")
                .iter()
                .map(|e| e.id())
                .collect();
            for cell in cells {
                let records: Vec<NodeId> = c::by_tag(dom.el(cell), "div")
                    .iter()
                    .map(|d| d.id())
                    .collect();
                for record in records {
                    if c::by_class(dom.el(record), "title").is_empty() {
                        continue;
                    }
                    let paragraphs: Vec<NodeId> = c::by_tag(dom.el(record), "p")
                        .iter()
                        .map(|p| p.id())
                        .collect();
                    if paragraphs.is_empty()
                        || paragraphs
                            .iter()
                            .any(|p| !c::by_attr(dom.el(*p), "title").is_empty())
                    {
                        continue;
                    }
                    if let Some(p0) = paragraphs.first() {
                        dom.set_attr(*p0, "title", "节/周");
                    }
                    if let Some(p1) = paragraphs.get(1) {
                        dom.set_attr(*p1, "title", "上课地点");
                    }
                    if let Some(p2) = paragraphs.get(2) {
                        dom.set_attr(*p2, "title", "教师");
                    }
                }
            }
            let courses = super::zf_new::generate(&dom.outer_html());
            if !courses.is_empty() {
                return Ok(Some(courses));
            }
        }
    }
    let Some(class_table) = dom.by_id("Table6").or_else(|| dom.by_id("table6")) else {
        return Ok(None);
    };
    parse_class_table(&mut dom, class_table).map(Some)
}

pub fn parse_class(source: &str) -> Vec<Course> {
    parse_class_result(source).unwrap_or_default()
}

/// zf_cls 通路的 Result 入口(fix2 F6): 无 Table6/table6 为空表 Ok,
/// 重写后老正方异常为 Err, 由 registry exception 字段输出。
pub fn parse_class_result(source: &str) -> Result<Vec<Course>, String> {
    let mut dom = Dom::parse(source);
    let Some(table) = dom.by_id("Table6").or_else(|| dom.by_id("table6")) else {
        return Ok(Vec::new());
    };
    parse_class_table(&mut dom, table)
}

fn parse_class_table(dom: &mut Dom, class_table: NodeId) -> Result<Vec<Course>, String> {
    dom.set_attr(class_table, "id", "Table1");
    let cells: Vec<NodeId> = c::element_select(dom.el(class_table), "td")
        .iter()
        .map(|t| t.id())
        .collect();
    for cell in cells {
        let festival = c::by_class(dom.el(cell), "festival")
            .into_iter()
            .next()
            .and_then(|f| c::to_int(c::trim(&c::text(f))));
        if let Some(festival) = festival {
            if c::trim(&c::text(dom.el(cell))) == festival.to_string() {
                dom.set_text(cell, &format!("第{festival}节"));
                continue;
            }
        }
        let text = dom.el(cell).inner_html();
        let pieces = split_br(&text);
        if pieces.len() < 3 {
            continue;
        }
        let rewritten = pieces
            .iter()
            .map(|p| normalize_class_time(p))
            .collect::<Vec<_>>()
            .join("<br>");
        dom.set_inner_html(cell, &rewritten);
    }
    super::old_zf_generate(&dom.outer_html())
}

/// Kotlin split(Regex("<br\\s*/?>", IGNORE_CASE))。
fn split_br(html: &str) -> Vec<String> {
    let re = c::java_regex(r"(?i)<br\s*/?>");
    re.split(html).flatten().map(str::to_string).collect()
}

fn normalize_class_time(value: &str) -> String {
    if value.contains('{') {
        return value.to_string();
    }
    let normalized = value.replace('（', "(").replace('）', ")");
    if let Some((whole, groups, _, _)) =
        c::regex_find(r"[0-9]+节/([单双]?)周\(([^)]*)\)", &normalized)
    {
        let Some((count, _, _, _)) = c::regex_find("[0-9]+", &whole) else {
            return value.to_string();
        };
        let parity = match groups[1].as_str() {
            "单" => "单周",
            "双" => "双周",
            _ => "",
        };
        return format!("{{第{}周}}{parity}{count}节/", groups[2]);
    }
    let before_sections = c::trim(normalized.split('(').next().unwrap_or("")).to_string();
    let Some(weeks) = c::match_entire("([0-9]+)(?:-([0-9]+))?([单双]?)", &before_sections) else {
        return value.to_string();
    };
    let end = if weeks[2].is_empty() {
        weeks[1].clone()
    } else {
        weeks[2].clone()
    };
    let parity = match weeks[3].as_str() {
        "单" => "单周",
        "双" => "双周",
        _ => "",
    };
    let after = normalized
        .split_once(&before_sections)
        .map(|(_, rest)| rest)
        .unwrap_or("");
    format!("{{第{}-{end}周}}{parity}{after}", weeks[1])
}

fn parse_nested(table: ElementRef<'_>) -> Result<Vec<Course>, String> {
    let mut out = Vec::new();
    for cell in c::element_select(table, "td[id^=td_][rowspan]") {
        let id = cell.value().attr("id").unwrap_or("");
        let Some(coords) = c::match_entire("td_([1-7])-([0-9]+)", id) else {
            continue;
        };
        // JwZfVariantHtml.kt:74-75 的 toInt 溢出终止当前候选, 不跳格或回退。
        let parse_coordinate = |value: &str| {
            c::to_int(value)
                .ok_or_else(|| format!("NumberFormatException: For input string: \"{value}\""))
        };
        let day = parse_coordinate(&coords[1])?;
        let start = parse_coordinate(&coords[2])?;
        let Some(span) = c::to_int(cell.value().attr("rowspan").unwrap_or("")) else {
            continue;
        };
        if start <= 0 || span <= 0 {
            continue;
        }
        for record in c::element_select(cell, "table") {
            let paragraphs = c::element_select(record, "p");
            if paragraphs.len() < 5 {
                continue;
            }
            let name = c::trim(&c::text(paragraphs[0])).to_string();
            let room = c::trim(&c::text(paragraphs[2])).to_string();
            let teacher = c::trim(&c::text(paragraphs[3])).to_string();
            let weeks = c::trim(&c::text(paragraphs[4])).to_string();
            // Kotlin Int 运算按 32 位回绕, 极值节次不能在 Rust debug 下 panic。
            let end = start.wrapping_add(span).wrapping_sub(1);
            // Jsoup Element("div") 合成: name<br>教师 font<br>教室 font<br>周次(节次) font
            let field_html = format!(
                "{}<br><font title=\"教师\">{}</font><br><font title=\"教室\">{}</font><br><font title=\"周次(节次)\">{}[{}-{}节]</font>",
                escape_text(&name), escape_text(&teacher), escape_text(&room), escape_text(&weeks),
                start, end,
            );
            out.extend(super::qz_convert(day, 1, &field_html));
        }
    }
    Ok(out)
}

/// Jsoup .text(v) 的实体化输出(& < > 转义; Entities.EscapeMode.base)。
pub(crate) fn escape_text(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
