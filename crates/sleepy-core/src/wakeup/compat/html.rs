//! Jsoup 语义 DOM 助手(scraper 承载)。与 sleepy-jw/src/html.rs 的差异:
//! text() 按 Jsoup Element.text() 语义实现 — 文本节点空白折叠, br 与块级元素
//! 前后补空格(jw-0 的 scraper 原生拼接对含 br 的单元格会丢分隔空格, 本批
//! 兼容解析大量按空格切字段, 必须保 Jsoup 口径)。html() 用 inner_html()
//! (Jsoup prettyPrint 的换行差异被消费侧 trim/text 归一吸收)。

use scraper::{ElementRef, Html, Selector};

pub fn select_first<'a>(doc: &'a Html, selector: &str) -> Option<ElementRef<'a>> {
    let sel = Selector::parse(selector).ok()?;
    doc.select(&sel).next()
}

pub fn select<'a>(doc: &'a Html, selector: &str) -> Vec<ElementRef<'a>> {
    match Selector::parse(selector) {
        Ok(sel) => doc.select(&sel).collect(),
        Err(_) => Vec::new(),
    }
}

pub fn element_select<'a>(el: ElementRef<'a>, selector: &str) -> Vec<ElementRef<'a>> {
    match Selector::parse(selector) {
        Ok(sel) => el.select(&sel).collect(),
        Err(_) => Vec::new(),
    }
}

pub fn element_select_first<'a>(el: ElementRef<'a>, selector: &str) -> Option<ElementRef<'a>> {
    element_select(el, selector).into_iter().next()
}

/// Jsoup Tag.isBlock 的解析相关子集(其余块标签对本批页面无影响)。
fn is_block(tag: &str) -> bool {
    matches!(
        tag,
        "html"
            | "head"
            | "body"
            | "section"
            | "nav"
            | "aside"
            | "header"
            | "footer"
            | "p"
            | "h1"
            | "h2"
            | "h3"
            | "h4"
            | "h5"
            | "h6"
            | "ul"
            | "ol"
            | "pre"
            | "div"
            | "blockquote"
            | "hr"
            | "address"
            | "figure"
            | "figcaption"
            | "form"
            | "fieldset"
            | "dl"
            | "dt"
            | "dd"
            | "li"
            | "table"
            | "caption"
            | "thead"
            | "tfoot"
            | "tbody"
            | "colgroup"
            | "col"
            | "tr"
            | "th"
            | "td"
            | "details"
            | "menu"
            | "article"
            | "main"
            | "center"
            | "dir"
            | "listing"
            | "script"
            | "style"
            | "title"
            | "noscript"
    )
}

fn last_char_is_whitespace(accum: &str) -> bool {
    accum
        .chars()
        .last()
        .map(char::is_whitespace)
        .unwrap_or(false)
}

/// Jsoup StringUtil.appendNormalisedWhitespace: 空白串折叠为单空格,
/// stripLeading 时剥前导空白。
fn append_normalised(accum: &mut String, text: &str, strip_leading: bool) {
    let mut last_was_white = false;
    let mut reached_non_white = false;
    for c in text.chars() {
        if c.is_whitespace() {
            if !(last_was_white || (strip_leading && !reached_non_white)) {
                accum.push(' ');
            }
            last_was_white = true;
        } else {
            accum.push(c);
            last_was_white = false;
            reached_non_white = true;
        }
    }
}

/// Jsoup Element.text(): 文本节点归一空白 + br/块级元素边界补空格。
pub fn text(el: ElementRef<'_>) -> String {
    let mut accum = String::new();
    let mut traverse = el.traverse();
    // traverse 首个边是 Edge::Open(el 自身); Jsoup text() 同样含自身(head 时 accum 为空不补)。
    while let Some(edge) = traverse.next() {
        match edge {
            ego_tree::iter::Edge::Open(node) => match node.value() {
                scraper::node::Node::Text(t) => {
                    let strip = last_char_is_whitespace(&accum);
                    append_normalised(&mut accum, &t.text, strip);
                }
                scraper::node::Node::Element(e) => {
                    let tag = e.name();
                    if !accum.is_empty()
                        && (is_block(tag) || tag == "br")
                        && !last_char_is_whitespace(&accum)
                    {
                        accum.push(' ');
                    }
                }
                _ => {}
            },
            ego_tree::iter::Edge::Close(_) => {}
        }
    }
    // Jsoup 尾部块级收口: 末尾非空白时块级结束补空格的行为在 trim 消费侧不可见,
    // 此处保持 accum 原样(消费侧全部 trim)。
    accum
}

/// Jsoup Element.ownText(): 仅直接文本子节点(归一空白)。
pub fn own_text(el: ElementRef<'_>) -> String {
    let mut accum = String::new();
    for child in el.children() {
        if let scraper::node::Node::Text(t) = child.value() {
            let strip = last_char_is_whitespace(&accum);
            append_normalised(&mut accum, &t.text, strip);
        }
    }
    accum
}

/// Jsoup Element.html(): 内部 HTML 序列化。
pub fn inner_html(el: ElementRef<'_>) -> String {
    el.inner_html()
}

/// Jsoup Element.children(): 直接元素子节点。
pub fn children(el: ElementRef<'_>) -> Vec<ElementRef<'_>> {
    el.children().filter_map(ElementRef::wrap).collect()
}

pub fn children_tagged<'a>(el: ElementRef<'a>, tags: &[&str]) -> Vec<ElementRef<'a>> {
    children(el)
        .into_iter()
        .filter(|c| tags.contains(&c.value().name()))
        .collect()
}

/// Jsoup Element.parents() 从近到远。
pub fn parents(el: ElementRef<'_>) -> Vec<ElementRef<'_>> {
    let mut out = Vec::new();
    let mut cur = el.parent();
    while let Some(node) = cur {
        if let Some(er) = ElementRef::wrap(node) {
            out.push(er);
        }
        cur = node.parent();
    }
    out
}

pub fn attr(el: ElementRef<'_>, name: &str) -> String {
    el.value().attr(name).unwrap_or("").to_string()
}

pub fn has_attr(el: ElementRef<'_>, name: &str) -> bool {
    el.value().attr(name).is_some()
}

pub fn has_class(el: ElementRef<'_>, class: &str) -> bool {
    el.value().classes().any(|c| c == class)
}

pub fn id(el: ElementRef<'_>) -> String {
    el.value().id().unwrap_or("").to_string()
}

/// Jsoup.parse(fragment).text().trim() — stripMarkup 消费口径。
pub fn parse_text(fragment: &str) -> String {
    let doc = Html::parse_fragment(fragment);
    let root = doc.root_element();
    crate::format::kotlin_trim(&text(root)).to_string()
}

/// Jsoup Element.wholeText() 的 kbDiv 变体: br/hr → 换行, div/p/li 尾部追加换行,
/// 文本节点原样(不折叠空白)。对位 parseKingoSuperHtml 中 clone+replaceWith 后的 wholeText。
pub fn whole_text_with_breaks(el: ElementRef<'_>) -> String {
    fn walk(node: ego_tree::NodeRef<'_, scraper::node::Node>, out: &mut String) {
        match node.value() {
            scraper::node::Node::Text(t) => out.push_str(&t.text),
            scraper::node::Node::Element(e) => {
                let tag = e.name();
                if tag == "br" || tag == "hr" {
                    out.push('\n');
                    return;
                }
                for child in node.children() {
                    walk(child, out);
                }
                if matches!(tag, "div" | "p" | "li") {
                    out.push('\n');
                }
            }
            _ => {}
        }
    }
    let mut out = String::new();
    for child in el.children() {
        walk(child, &mut out);
    }
    out
}
