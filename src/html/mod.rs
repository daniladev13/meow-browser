//! Свой HTML-движок: токенайзер + построение DOM-дерева.
//! Ограниченный HTML5-совместимый tokenizer/tree builder (не полный стандарт).

mod entities;

use std::collections::HashMap;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub enum Node {
    Element(Element),
    Text(String),
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Element {
    pub tag: String,
    pub attrs: HashMap<String, String>,
    pub children: Vec<Node>,
}

impl Element {
    pub fn visit(&self, f: &mut impl FnMut(&Element)) {
        f(self);
        for n in &self.children {
            if let Node::Element(e) = n {
                e.visit(f)
            }
        }
    }
    /// Resource discovery must not walk inert template contents.
    pub fn visit_active(&self, f: &mut impl FnMut(&Element)) {
        f(self);
        if self.tag == "template" { return; }
        for n in &self.children {
            if let Node::Element(e) = n { e.visit_active(f); }
        }
    }
    pub fn text(&self) -> String {
        let mut out = String::new();
        for n in &self.children {
            match n {
                Node::Text(t) => out.push_str(t),
                Node::Element(e) => out.push_str(&e.text()),
            }
        }
        out
    }
    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attrs.get(name).map(|s| s.as_str())
    }
}

pub fn document_base(doc:&Element,url:&str)->String {
    let mut base=None;
    doc.visit_active(&mut |el|{
        if base.is_none()&&el.tag=="base"{base=el.attr("href").and_then(|href|crate::net::resolve(url,href))}
    });
    base.unwrap_or_else(||url.to_owned())
}

const VOID: &[&str] = &[
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track", "param",
    "wbr",
];
const RAW_TEXT: &[&str] = &["script", "style", "textarea", "title", "xmp", "iframe", "noembed", "noframes", "plaintext"];
const HEAD: &[&str] = &["base", "link", "meta", "title", "style", "script", "template", "noscript", "noframes"];
fn space(c: char) -> bool { matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0c') }
fn element(tag: &str) -> Element {
    Element { tag: tag.into(), attrs: HashMap::new(), children: Vec::new() }
}
fn merge_attrs(into: &mut Element, other: HashMap<String,String>) {
    for (k,v) in other { if into.attrs.len()<96 { into.attrs.entry(k).or_insert(v); } }
}
/// Construct implicit html/head/body for fragments and imperfect documents.
/// The bounded parser below implements common optional end tags, not all
/// adoption-agency or foster-parenting insertion modes.
fn documentize(root: Element) -> Element {
    let mut html = element("html");
    let mut head = element("head");
    let mut body = element("body");
    let mut started = false;
    let mut pending = std::collections::VecDeque::from(root.children);
    while let Some(node) = pending.pop_front() {
        match node {
            Node::Element(e) if e.tag == "html" => {
                merge_attrs(&mut html,e.attrs);
                for n in e.children.into_iter().rev() { pending.push_front(n); }
            }
            Node::Element(e) if e.tag == "head" && !started => {
                merge_attrs(&mut head,e.attrs);head.children.extend(e.children);
            }
            Node::Element(e) if e.tag == "body" => {
                merge_attrs(&mut body,e.attrs);body.children.extend(e.children);started=true;
            }
            Node::Element(e) if !started && HEAD.contains(&e.tag.as_str()) => head.children.push(Node::Element(e)),
            Node::Text(t) if !started && t.chars().all(space) => {},
            n => { started=true;body.children.push(n); }
        }
    }
    html.children = vec![Node::Element(head),Node::Element(body)];
    let mut root=element("#document");root.children.push(Node::Element(html));root
}

/// Теги, которые автоматически закрывают открытый `<p>` / `<li>` и т.п.
fn auto_closes(open: &str, new: &str) -> bool {
    match open {
        "p" => matches!(
            new,
            "p" | "div"
                | "ul"
                | "ol"
                | "h1"
                | "h2"
                | "h3"
                | "h4"
                | "h5"
                | "h6"
                | "pre"
                | "table"
                | "blockquote"
                | "hr"
                | "li" | "section" | "article" | "main" | "aside" | "header" | "footer" | "nav" | "address" | "figure" | "figcaption" | "details" | "form" | "dl" | "fieldset" | "menu" | "search"
        ),
        "li" => new == "li",
        "dt" | "dd" => matches!(new, "dt" | "dd"),
        "tr" => matches!(new, "tr" | "tbody" | "thead" | "tfoot"),
        "td" | "th" => matches!(new, "td" | "th" | "tr" | "tbody" | "thead" | "tfoot"),
        "tbody" | "thead" | "tfoot" => matches!(new, "tbody" | "thead" | "tfoot"),
        "option" => matches!(new, "option" | "optgroup"),
        "optgroup" => new == "optgroup",
        "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => matches!(new,"h1"|"h2"|"h3"|"h4"|"h5"|"h6"),
        "colgroup" => new != "col",
        "head" => !HEAD.contains(&new) && new != "html",
        "a" => new == "a",
        _ => false,
    }
}

pub fn parse(src: &str) -> Element {
    // HTML input stream normalization: CRLF/CR → LF and NUL → replacement.
    let normalized = src.replace("\r\n","\n").replace('\r',"\n").replace('\0',"\u{fffd}");
    let chars: Vec<char> = normalized.chars().collect();
    let mut i = 0;
    let mut root = Element {
        tag: "#document".into(),
        attrs: HashMap::new(),
        children: vec![],
    };
    // стек открытых элементов; root лежит на дне
    let mut stack: Vec<Element> = vec![];
    let mut tags = 0;
    let mut text = String::new();

    macro_rules! top {
        () => {
            stack.last_mut().unwrap_or(&mut root)
        };
    }
    macro_rules! flush_text {
        () => {
            if !text.is_empty() {
                let t = entities::decode(&text);
                top!().children.push(Node::Text(t));
                text.clear();
            }
        };
    }

    while i < chars.len() {
        if chars[i] != '<' {
            if stack.last().is_some_and(|e| e.tag == "head") && !space(chars[i]) {
                flush_text!();
                let done=stack.pop().unwrap();top!().children.push(Node::Element(done));
            }
            text.push(chars[i]);
            i += 1;
            continue;
        }
        // комментарий
        if starts_with(&chars, i, "<!--") {
            flush_text!();
            i = find(&chars, i + 4, "-->")
                .map(|p| p + 3)
                .unwrap_or(chars.len());
            continue;
        }
        // doctype / <! / <?
        if matches!(chars.get(i + 1), Some('!') | Some('?')) {
            flush_text!();
            i = chars[i..]
                .iter()
                .position(|&c| c == '>')
                .map(|p| i + p + 1)
                .unwrap_or(chars.len());
            continue;
        }
        // закрывающий тег
        if chars.get(i + 1) == Some(&'/') {
            let mut j = i + 2;
            let mut name = String::new();
            while j < chars.len() && chars[j] != '>' && !space(chars[j]) {
                name.push(chars[j].to_ascii_lowercase());
                j += 1;
            }
            while j < chars.len() && chars[j] != '>' {
                j += 1;
            }
            i = (j + 1).min(chars.len());
            flush_text!();
            if let Some(pos) = stack.iter().rposition(|e| e.tag == name) {
                while stack.len() > pos {
                    let done = stack.pop().unwrap();
                    top!().children.push(Node::Element(done));
                }
            }
            continue;
        }
        // открывающий тег
        if !chars.get(i + 1).is_some_and(|c| c.is_ascii_alphabetic()) {
            text.push('<');
            i += 1;
            continue;
        }
        flush_text!();
        tags += 1;
        if tags > 50_000 { break; }
        let (tag, attrs, self_closing, next) = read_tag(&chars, i + 1);
        i = next.min(chars.len());

        // неявное закрытие <p>, <li> ...
        let scope: &[&str] = match tag.as_str() {
            "li" => &["ul", "ol"],
            "td" | "th" => &["tr", "table"],
            "tr" | "tbody" | "thead" | "tfoot" => &["table"],
            "option" | "optgroup" => &["select", "datalist"],
            "dt" | "dd" => &["dl"],
            _ => &["table", "body", "html"],
        };
        if let Some(n) = stack
            .iter()
            .rev()
            .take_while(|e| !scope.contains(&e.tag.as_str()))
            .position(|e| auto_closes(&e.tag, &tag))
        {
            for _ in 0..=n {
                let done = stack.pop().unwrap();
                top!().children.push(Node::Element(done));
            }
        }
        while let Some(open) = stack.last() {
            if auto_closes(&open.tag, &tag) {
                let done = stack.pop().unwrap();
                top!().children.push(Node::Element(done));
            } else {
                break;
            }
        }

        // A table row/cell in an omitted section gets standard implied boxes.
        if matches!(tag.as_str(),"tr"|"td"|"th")
            && stack.last().is_some_and(|e| e.tag=="table") {
            stack.push(element("tbody"));
        }
        if matches!(tag.as_str(),"td"|"th")
            && stack.last().is_some_and(|e| matches!(e.tag.as_str(),"tbody"|"thead"|"tfoot")) {
            stack.push(element("tr"));
        }
        if tag=="col" && stack.last().is_some_and(|e| e.tag=="table") {
            stack.push(element("colgroup"));
        }
        let el = Element {
            tag: tag.clone(),
            attrs,
            children: vec![],
        };
        if VOID.contains(&tag.as_str()) || (self_closing &&
            (matches!(tag.as_str(),"svg"|"math") || stack.iter().any(|e| matches!(e.tag.as_str(),"svg"|"math")))) {
            top!().children.push(Node::Element(el));
        } else if RAW_TEXT.contains(&tag.as_str()) {
            let close = format!("</{tag}");
            let end = if tag=="plaintext" {chars.len()} else {find_ci(&chars, i, &close).unwrap_or(chars.len())};
            let raw: String = chars[i..end].iter().collect();
            let mut el = el;
            if !raw.is_empty() {
                let content = if matches!(tag.as_str(),"title"|"textarea") {
                    let raw = if tag=="textarea" {raw.strip_prefix('\n').unwrap_or(&raw)} else {&raw};
                    entities::decode(raw)
                } else { raw };
                el.children.push(Node::Text(content));
            }
            top!().children.push(Node::Element(el));
            i = chars[end..]
                .iter()
                .position(|&c| c == '>')
                .map(|p| end + p + 1)
                .unwrap_or(chars.len());
        } else {
            if stack.len()>=96 {
                // Keep reading the rest of a malformed/deep document instead of
                // dropping every following sibling after the nesting budget.
                continue;
            }
            if matches!(tag.as_str(),"pre"|"listing") && chars.get(i)==Some(&'\n') { i+=1; }
            stack.push(el);
        }
    }
    flush_text!();
    while let Some(done) = stack.pop() {
        top!().children.push(Node::Element(done));
    }
    documentize(root)
}

fn read_tag(c: &[char], mut i: usize) -> (String, HashMap<String, String>, bool, usize) {
    let mut name = String::new();
    while i < c.len() && !space(c[i]) && c[i] != '>' && c[i] != '/' {
        name.push(c[i].to_ascii_lowercase());
        i += 1;
    }
    let mut attrs = HashMap::new();
    let mut self_closing = false;
    loop {
        while i < c.len() && space(c[i]) {
            i += 1;
        }
        if i >= c.len() {
            break;
        }
        match c[i] {
            '>' => {
                i += 1;
                break;
            }
            '/' => {
                self_closing = true;
                i += 1;
                continue;
            }
            _ => {}
        }
        self_closing = false;
        let mut key = String::new();
        while i < c.len() && !space(c[i]) && !matches!(c[i], '=' | '>' | '/') {
            key.push(c[i].to_ascii_lowercase());
            i += 1;
        }
        while i < c.len() && space(c[i]) {
            i += 1;
        }
        let mut val = String::new();
        if i < c.len() && c[i] == '=' {
            i += 1;
            while i < c.len() && space(c[i]) {
                i += 1;
            }
            if i < c.len() && (c[i] == '"' || c[i] == '\'') {
                let q = c[i];
                i += 1;
                while i < c.len() && c[i] != q {
                    val.push(c[i]);
                    i += 1;
                }
                i += 1;
            } else {
                while i < c.len() && !space(c[i]) && c[i] != '>' {
                    val.push(c[i]);
                    i += 1;
                }
            }
        }
        if !key.is_empty() && attrs.len() < 96 && key.len() <= 128 {
            attrs.entry(key).or_insert_with(|| entities::decode_attr(&val));
        }
    }
    (name, attrs, self_closing, i)
}

fn starts_with(c: &[char], i: usize, s: &str) -> bool {
    s.chars()
        .enumerate()
        .all(|(k, ch)| c.get(i + k) == Some(&ch))
}

fn find(c: &[char], from: usize, s: &str) -> Option<usize> {
    (from..c.len()).find(|&i| starts_with(c, i, s))
}

fn find_ci(c: &[char], from: usize, s: &str) -> Option<usize> {
    let pat: Vec<char> = s.chars().collect();
    (from..c.len()).find(|&i| {
        pat.iter()
            .enumerate()
            .all(|(k, p)| c.get(i + k).is_some_and(|x| x.to_ascii_lowercase() == *p))
            && c.get(i + pat.len())
                .is_none_or(|x| space(*x) || matches!(x, '>' | '/'))
    })
}

/// Текст внутри первого найденного элемента с заданным тегом.
pub fn find_text(el: &Element, tag: &str) -> Option<String> {
    for n in &el.children {
        if let Node::Element(e) = n {
            if e.tag == tag {
                let mut s = String::new();
                for c in &e.children {
                    if let Node::Text(t) = c {
                        s.push_str(t);
                    }
                }
                return Some(s.split_whitespace().collect::<Vec<_>>().join(" "));
            }
            if let Some(r) = find_text(e, tag) {
                return Some(r);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_basic() {
        let d = parse(
            "<!doctype html><html><head><title>Hi &amp; bye</title></head><body><p>a<p>b <b>c</b></body></html>",
        );
        assert_eq!(find_text(&d, "title").as_deref(), Some("Hi & bye"));
    }

    #[test]
    fn script_is_raw() {
        let d = parse("<script>if (a<b) {}</script><p>x</p>");
        assert_eq!(find_text(&d,"script").as_deref(), Some("if (a<b) {}"));
        assert_eq!(find_text(&d,"p").as_deref(),Some("x"));
    }

    #[test]
    fn li_autoclose() {
        let d = parse("<ul><li>a<li>b</ul>");
        let mut count=0;d.visit(&mut |e|{if e.tag=="ul"{count=e.children.len()}});assert_eq!(count,2);
    }
}

#[cfg(test)]
#[test]
fn deeply_nested_markup_keeps_following_content() {
    let source=format!("{}deep{}<p id='tail'>TAIL</p>","<div>".repeat(110),"</div>".repeat(110));
    let doc=parse(&source);
    let mut found=false;doc.visit(&mut |el|found|=el.attr("id")==Some("tail"));
    assert!(found);
}
