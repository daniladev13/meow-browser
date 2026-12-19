//! Servo HTML5 parsing with a bounded owned DOM for CatEngine.

use std::collections::HashMap;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub enum Node {
    Element(Element),
    Text(String),
    Comment(String),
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
        if matches!(self.tag.as_str(),"template"|"noscript") { return; }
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
                Node::Comment(_) => {},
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

/// Servo's html5ever tree builder (via dom_query) handles HTML5 insertion modes,
/// foster parenting, formatting element recovery, entities, and foreign content.
/// The native representation remains a bounded, owned tree for layout and IPC.
pub fn parse(src: &str) -> Element {
    use dom_query::Document;
    const MAX_BYTES:usize=5*1024*1024;
    const MAX_MARKUP_STARTS:usize=100_000;

    let mut end=src.len().min(MAX_BYTES);
    while !src.is_char_boundary(end){end-=1;}
    let mut starts=0;
    for (i,byte) in src.as_bytes()[..end].iter().enumerate(){
        if *byte==b'<' {starts+=1;if starts>MAX_MARKUP_STARTS{end=i;break}}
    }
    let document=Document::from(&src[..end]);
    let mut children=Vec::new();
    convert(document.root(),0,&mut 0,&mut children,false);
    Element{tag:"#document".into(),attrs:HashMap::new(),children}
}

fn convert(node:dom_query::NodeRef<'_>,depth:usize,count:&mut usize,out:&mut Vec<Node>,comments:bool){
        use dom_query::NodeData;
        const MAX_NODES:usize=50_000;
        const MAX_DEPTH:usize=96;
        if *count>=MAX_NODES{return}
        *count+=1;
        // The parser's arena can recover from deeply nested input without using
        // our layout tree's stack. Omit only the over-budget branch, not later siblings.
        if depth>=MAX_DEPTH{return}
        let Some(data)=node.query(|node|node.data.clone())else{return};
        match data{
            NodeData::Element(element)=>{
                let tag=element.name.local.to_string().to_ascii_lowercase();
                let mut attrs=HashMap::new();
                for attr in element.attrs.into_iter().take(96){
                    let local=attr.name.local.to_string().to_ascii_lowercase();
                    let key=if let Some(prefix)=attr.name.prefix.as_ref(){format!("{prefix}:{local}")}else{local};
                    if key.len()<=128{attrs.entry(key).or_insert_with(||attr.value.to_string());}
                }
                let mut children=Vec::new();
                let parent=element.template_contents.map(|id|node.tree.get_unchecked(&id)).unwrap_or(node);
                for child in parent.children_it(false){
                    if *count>=MAX_NODES{break}
                    convert(child,depth+1,count,&mut children,comments);
                }
                out.push(Node::Element(Element{tag,attrs,children}));
            }
            NodeData::Text{contents}=>{
                if !contents.is_empty(){out.push(Node::Text(contents.to_string()))}
            }
            NodeData::Comment{contents} if comments=>out.push(Node::Comment(contents.to_string())),
            NodeData::Document|NodeData::Fragment=>{
                for child in node.children_it(false){
                    if *count>=MAX_NODES{break}
                    convert(child,depth,count,out,comments);
                }
            }
            _=>{}
        }
    }

/// Context-sensitive parsing for script-created HTML, using the same HTML5 tree builder.
pub fn parse_fragment(src:&str, context:&str, svg:bool)->Vec<Node>{
    use html5ever::{QualName,LocalName,ns,ParseOpts,parse_fragment,tendril::TendrilSink};
    const MAX_FRAGMENT_BYTES:usize=128*1024;
    if src.len()>MAX_FRAGMENT_BYTES || context.len()>128{return Vec::new()}
    let namespace=if svg{ns!(svg)}else{ns!(html)};
    let context=QualName::new(None,namespace,LocalName::from(context));
    let doc=parse_fragment(dom_query::Document::fragment_sink(),ParseOpts::default(),context,Vec::new(),false).one(src);
    let mut children=Vec::new();
    let mut count=0;
    for node in doc.html_root().children_it(false){
        convert(node,0,&mut count,&mut children,true);
    }
    children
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
    fn fragments_obey_the_context_element(){
        let nodes=parse_fragment("<tr><td>A &NotEqualTilde;</td></tr><!--test-->","table",false);
        let Node::Element(tbody)=&nodes[0] else{panic!("tbody")};
        assert_eq!(tbody.tag,"tbody");
        assert_eq!(tbody.text(),"A ≂̸");
        assert!(matches!(nodes.last(),Some(Node::Comment(text)) if text=="test")||matches!(tbody.children.last(),Some(Node::Comment(text)) if text=="test"));
    }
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
    fn html5_foster_parenting_and_formatting_recovery() {
        let doc=parse("<table>outside<tr><td>A<td>B</table><p><b>bold<i>both</b>italic</i>");
        let mut table=None;let mut body_text=String::new();
        doc.visit(&mut |element|{
            if element.tag=="table"{table=Some(element.text());}
            if element.tag=="body"{body_text=element.text();}
        });
        assert_eq!(table.as_deref(),Some("AB"));
        assert!(body_text.starts_with("outsideAB"));
        let mut formatting=0;doc.visit(&mut |element|{
            if element.tag=="i"{formatting+=1}
        });
        assert_eq!(formatting,2);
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
