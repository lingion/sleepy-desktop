//! 最小容忍 XML 树解析 — Jsoup Parser.xmlParser() 消费面对位。
//! WebDavClient.parseMultiStatus 只用: 全元素遍历 / localName / 直接子元素 / text()。
//! 零新依赖裁决: workspace 无 XML crate, 此处手写覆盖该消费面 (非通用 XML 库)。
//! 声明/注释/CDATA/DOCTYPE 跳过; 实体解码; 自闭合与宽松闭合; 结构坏 → Err。

#[derive(Debug, Clone)]
pub enum Node {
    Element(Element),
    Text(String),
}

#[derive(Debug, Clone)]
pub struct Element {
    pub tag: String,
    pub children: Vec<Node>,
}

impl Element {
    /// tagName 最后一段小写 (Element.localName, WebDavClient.kt:238)。
    pub fn local_name(&self) -> String {
        self.tag
            .rsplit(':')
            .next()
            .unwrap_or(&self.tag)
            .to_lowercase()
    }

    /// 直接子元素 (Element.children())。
    pub fn child_elements(&self) -> impl Iterator<Item = &Element> {
        self.children.iter().filter_map(|n| match n {
            Node::Element(e) => Some(e),
            Node::Text(_) => None,
        })
    }

    /// 含自身的前序全元素遍历 (Element.getAllElements())。
    pub fn all_elements(&self) -> Vec<&Element> {
        let mut out = vec![self];
        for child in self.child_elements() {
            out.extend(child.all_elements());
        }
        out
    }

    /// 后代文本拼接 (Element.text())。
    pub fn text(&self) -> String {
        let mut out = String::new();
        for child in &self.children {
            match child {
                Node::Text(t) => out.push_str(t),
                Node::Element(e) => out.push_str(&e.text()),
            }
        }
        out
    }
}

pub struct Document {
    pub root: Element,
}

/// 解析失败 = 结构不可恢复 (对位 Jsoup.parse 抛异常 → INVALID_RESPONSE)。
pub fn parse(xml: &str) -> Result<Document, &'static str> {
    let bytes = xml.as_bytes();
    let mut pos = 0usize;
    let mut stack: Vec<Element> = vec![Element {
        tag: "#root".into(),
        children: Vec::new(),
    }];
    let mut text = String::new();
    while pos < bytes.len() {
        if bytes[pos] == b'<' {
            if xml[pos..].starts_with("<?") {
                let end = xml[pos..]
                    .find("?>")
                    .ok_or("unterminated processing instruction")?;
                pos += end + 2;
            } else if xml[pos..].starts_with("<!--") {
                let end = xml[pos..].find("-->").ok_or("unterminated comment")?;
                pos += end + 3;
            } else if xml[pos..].starts_with("<![CDATA[") {
                let end = xml[pos..].find("]]>").ok_or("unterminated CDATA")?;
                text.push_str(&xml[pos + 9..pos + end]);
                pos += end + 3;
            } else if xml[pos..].starts_with("<!") {
                let end = find_tag_end(xml, pos).ok_or("unterminated declaration")?;
                pos = end + 1;
            } else if xml[pos..].starts_with("</") {
                let end = find_tag_end(xml, pos).ok_or("unterminated closing tag")?;
                let name = xml[pos + 2..end].trim();
                flush_text(&mut stack, &mut text);
                // 宽松闭合: 弹到同名元素; 无匹配则忽略 (Jsoup xmlParser 容忍)。
                if let Some(depth) = stack.iter().rposition(|e| e.tag.eq_ignore_ascii_case(name)) {
                    while stack.len() > depth + 1 {
                        let done = stack.pop().unwrap();
                        stack.last_mut().unwrap().children.push(Node::Element(done));
                    }
                    if stack.len() > 1 {
                        let done = stack.pop().unwrap();
                        stack.last_mut().unwrap().children.push(Node::Element(done));
                    }
                }
                pos = end + 1;
            } else {
                let end = find_tag_end(xml, pos).ok_or("unterminated tag")?;
                let inner = &xml[pos + 1..end];
                let self_closing = inner.trim_end().ends_with('/');
                let inner = inner.trim_end();
                let inner = if self_closing {
                    &inner[..inner.len() - 1]
                } else {
                    inner
                };
                let tag: String = inner.chars().take_while(|c| !c.is_whitespace()).collect();
                if tag.is_empty() {
                    return Err("empty tag name");
                }
                flush_text(&mut stack, &mut text);
                let element = Element {
                    tag,
                    children: Vec::new(),
                };
                if self_closing {
                    stack
                        .last_mut()
                        .unwrap()
                        .children
                        .push(Node::Element(element));
                } else {
                    stack.push(element);
                }
                pos = end + 1;
            }
        } else {
            let next = xml[pos..].find('<').map(|i| pos + i).unwrap_or(bytes.len());
            text.push_str(&decode_entities(&xml[pos..next]));
            pos = next;
        }
    }
    flush_text(&mut stack, &mut text);
    while stack.len() > 1 {
        let done = stack.pop().unwrap();
        stack.last_mut().unwrap().children.push(Node::Element(done));
    }
    Ok(Document {
        root: stack.pop().unwrap(),
    })
}

fn flush_text(stack: &mut [Element], text: &mut String) {
    if !text.is_empty() {
        stack
            .last_mut()
            .unwrap()
            .children
            .push(Node::Text(std::mem::take(text)));
    }
}

/// 找 '>' 且尊重引号 (属性值里可含 '>')。
fn find_tag_end(xml: &str, start: usize) -> Option<usize> {
    let mut quote: Option<char> = None;
    for (i, c) in xml[start..].char_indices() {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => {}
            None if c == '"' || c == '\'' => quote = Some(c),
            None if c == '>' => return Some(start + i),
            None => {}
        }
    }
    None
}

fn decode_entities(text: &str) -> String {
    if !text.contains('&') {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(idx) = rest.find('&') {
        out.push_str(&rest[..idx]);
        rest = &rest[idx..];
        match rest.find(';') {
            Some(end) if end <= 12 => {
                let entity = &rest[1..end];
                let decoded = match entity {
                    "amp" => Some('&'),
                    "lt" => Some('<'),
                    "gt" => Some('>'),
                    "quot" => Some('"'),
                    "apos" => Some('\''),
                    _ => entity
                        .strip_prefix('#')
                        .and_then(|num| {
                            if let Some(hex) =
                                num.strip_prefix('x').or_else(|| num.strip_prefix('X'))
                            {
                                u32::from_str_radix(hex, 16).ok()
                            } else {
                                num.parse::<u32>().ok()
                            }
                        })
                        .and_then(char::from_u32),
                };
                match decoded {
                    Some(c) => {
                        out.push(c);
                        rest = &rest[end + 1..];
                    }
                    None => {
                        out.push('&');
                        rest = &rest[1..];
                    }
                }
            }
            _ => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}
