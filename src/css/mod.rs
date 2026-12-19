//! Bounded author stylesheet cascade for the native Meow renderer.
use crate::html::{Element, Node};
use egui::Color32;
use std::collections::HashMap;
pub mod geometry;
pub mod background;
pub use geometry::{BoxModel,Length,Viewport,length};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DisplayMode {
    #[default]
    Flow,
    Flex,
    Grid,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FlexDirection {
    #[default]
    Row,
    Column,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Overflow {
    #[default]
    Visible,
    Hidden,
    Scroll,
    Auto,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Position {
    #[default]
    Static,
    Relative,
    Absolute,
    Fixed,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GridTrack {
    Auto,
    Fixed(Length),
    Fraction(f32),
}
#[derive(Clone, Debug, Default)]
pub struct Style {
    pub fg: Option<Color32>,
    pub bg: Option<Color32>,
    pub backgrounds: Vec<background::Layer>,
    pub size: Option<f32>,
    pub parent_size: Option<f32>,
    pub line_height: Option<Length>,
    pub opacity: Option<f32>,
    pub bold: bool,
    pub italic: bool,
    pub mono: bool,
    pub underline: bool,
    pub strike: bool,
    pub pre: bool,
    pub hidden: bool,
    pub block: Option<bool>,
    pub align: i8,
    pub padding: f32,
    pub margin: f32,
    pub width: Option<f32>,
    pub radius: f32,
    pub link: Option<std::sync::Arc<str>>,
    pub columns: usize,
    pub gap: f32,
    pub display: DisplayMode,
    pub flex_direction: FlexDirection,
    pub flex_wrap: bool,
    pub flex_grow: f32,
    pub flex_shrink: f32,
    pub flex_basis: Option<Length>,
    pub justify_content: i8,
    pub align_items: i8,
    pub grid_columns: Vec<GridTrack>,
    pub overflow: Overflow,
    pub position: Position,
    pub inset: [Option<Length>; 4],
    pub z_index: Option<i32>,
    pub border_width: [f32; 4],
    pub border_color: [Option<Color32>; 4],
    pub box_model: BoxModel,
    pub root_size: Option<f32>,
    pub vars: std::sync::Arc<HashMap<String,String>>,
}
impl Style {
    pub fn child(&self) -> Self {
        Self {
            box_model: BoxModel::default(),
            parent_size: Some(self.size.unwrap_or(16.)),
            bg: None,
            backgrounds: Vec::new(),
            opacity: None,
            columns: 0,
            gap: 0.,
            display: DisplayMode::Flow,
            flex_direction: FlexDirection::Row,
            flex_wrap: false,
            flex_grow: 0.,
            flex_shrink: 1.,
            flex_basis: None,
            justify_content: 0,
            align_items: 0,
            grid_columns: Vec::new(),
            overflow: Overflow::Visible,
            position: Position::Static,
            inset: [None; 4],
            z_index: None,
            border_width: [0.; 4],
            border_color: [None; 4],
            // These properties are not inherited.
            block: None,
            padding: 0.,
            margin: 0.,
            width: None,
            radius: 0.,
            ..self.clone()
        }
    }
}
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
enum Combinator {
    #[default]
    Descendant,
    Child,
    Adjacent,
    Sibling,
}
#[derive(Debug)]
struct Rule {
    parts: Vec<(String, Combinator)>,
    priority: (u16, u16, u16),
    props: Vec<(String, String, bool)>,
}
#[derive(Default)]
pub struct Sheet {
    rules: Vec<Rule>,
    viewport: Viewport,
    checks: usize,
    document_base: String,
    // Each rule has exactly one key from its rightmost compound selector.
    index: HashMap<String, Vec<usize>>,
}
/// Split CSS outside strings, attribute selectors and function values.
fn split_top(s: &str, delimiter: char) -> Vec<&str> {
    let (mut begin, mut depth, mut quote, mut escaped) = (0, 0usize, None, false);
    let mut output = Vec::new();
    for (i, c) in s.char_indices() {
        if escaped { escaped = false; continue; }
        if c == '\\' { escaped = true; continue; }
        if let Some(q) = quote { if c == q { quote = None; } continue; }
        if matches!(c, '\'' | '"') { quote = Some(c); continue; }
        if matches!(c, '[' | '(') { depth += 1; }
        if matches!(c, ']' | ')') { depth = depth.saturating_sub(1); }
        if depth == 0 && c == delimiter {
            output.push(&s[begin..i]); begin = i + c.len_utf8();
        }
    }
    output.push(&s[begin..]); output
}
fn declarations(s: &str) -> Vec<(String, String, bool)> {
    split_top(s, ';').into_iter().take(160).filter_map(|pair| {
        let (k, v) = pair.split_once(':')?;
        let k = k.trim();
        if k.is_empty() || k.len() > 80 || v.len() > if k.starts_with("background")||k.starts_with("--"){64*1024}else{512} { return None; }
        let mut v = v.trim().to_owned();
        let imp = v.to_ascii_lowercase().ends_with("!important");
        if imp { v.truncate(v.len()-10); }
        Some((if k.starts_with("--") { k.to_owned() } else { k.to_ascii_lowercase() }, v.trim().to_owned(), imp))
    }).collect()
}
fn attribute(s: &str, el: &Element) -> bool {
    let s = s.trim();
    let Some(i) = s.find('=') else { return el.attr(&s.to_ascii_lowercase()).is_some(); };
    let left = s[..i].trim_end();
    let mut right = s[i+1..].trim();
    let flag = right.ends_with(" i") || right.ends_with(" I");
    if flag || right.ends_with(" s") || right.ends_with(" S") { right = right[..right.len()-2].trim_end(); }
    let right = right.strip_prefix('"').and_then(|v|v.strip_suffix('"'))
        .or_else(||right.strip_prefix('\'').and_then(|v|v.strip_suffix('\''))).unwrap_or(right);
    let op = left.chars().last().filter(|c|matches!(c,'~'|'|'|'^'|'$'|'*'));
    let name = if op.is_some() {left[..left.len()-1].trim_end()}else{left};
    let Some(value)=el.attr(&name.to_ascii_lowercase()) else{return false};
    let (value,right)=if flag{(value.to_ascii_lowercase(),right.to_ascii_lowercase())}else{(value.to_owned(),right.to_owned())};
    match op {
        Some('~')=>!right.is_empty()&&value.split_ascii_whitespace().any(|v|v==right),
        Some('|')=>value==right||value.strip_prefix(&right).is_some_and(|v|v.starts_with('-')),
        Some('^')=>!right.is_empty()&&value.starts_with(&right),
        Some('$')=>!right.is_empty()&&value.ends_with(&right),
        Some('*')=>!right.is_empty()&&value.contains(&right),
        _=>value==right
    }
}
fn nth_matches(expression: &str, position: usize) -> bool {
    if position == 0 { return false; }
    let expression = expression.chars().filter(|c| !c.is_ascii_whitespace()).collect::<String>().to_ascii_lowercase();
    if expression == "odd" { return position % 2 == 1; }
    if expression == "even" { return position % 2 == 0; }
    if let Ok(value) = expression.parse::<i64>() { return value == position as i64; }
    let Some((a, b)) = expression.split_once('n') else { return false; };
    let a = match a {
        "" | "+" => 1,
        "-" => -1,
        value => match value.parse::<i64>() { Ok(value) => value, Err(_) => return false },
    };
    let b = if b.is_empty() { 0 } else { match b.parse::<i64>() { Ok(value) => value, Err(_) => return false } };
    let difference = position as i64 - b;
    if a == 0 { difference == 0 } else { difference % a == 0 && difference / a >= 0 }
}

fn simple(selector: &str, el: &Element, siblings: &[Node]) -> bool {
    if selector.len() > 256 { return false; }
    let mut s=selector;
    while !s.is_empty() {
        let prefix=s.as_bytes()[0];
        if prefix==b'[' {
            let Some(end)=s.find(']') else{return false};
            if !attribute(&s[1..end],el){return false}
            s=&s[end+1..];continue
        }
        if prefix==b':' {
            let tail=&s[1..];
            let name_end=tail.find(|c:char|!c.is_ascii_alphanumeric()&&c!='-').unwrap_or(tail.len());
            let name=&tail[..name_end];
            if matches!(name,"not"|"is"|"where"|"nth-child"|"nth-last-child"|"nth-of-type"|"nth-last-of-type")&&tail.as_bytes().get(name_end)==Some(&b'(') {
                let body=&tail[name_end+1..];let(mut depth,mut quote,mut escaped)=(1usize,None,false);let mut end=None;
                for (index,ch) in body.char_indices(){
                    if escaped{escaped=false;continue}
                    if ch=='\\'{escaped=true;continue}
                    if let Some(q)=quote{if ch==q{quote=None}continue}
                    if matches!(ch,'\''|'"'){quote=Some(ch);continue}
                    if ch=='('{depth+=1}else if ch==')'{depth-=1;if depth==0{end=Some(index);break}}
                }
                let Some(end)=end else{return false};
                let argument=body[..end].trim();if argument.is_empty(){return false}
                if name.starts_with("nth-") {
                    let (mut element_index,mut element_total,mut type_index,mut type_total)=(0usize,0usize,0usize,0usize);
                    for node in siblings {
                        if let Node::Element(sibling)=node {
                            element_total+=1;
                            if sibling.tag.eq_ignore_ascii_case(&el.tag) { type_total+=1; }
                            if std::ptr::eq(sibling,el) { element_index=element_total;type_index=type_total; }
                        }
                    }
                    if element_index==0 { return false; }
                    let position=match name {
                        "nth-child"=>element_index,
                        "nth-last-child"=>element_total-element_index+1,
                        "nth-of-type"=>type_index,
                        _=>type_total-type_index+1,
                    };
                    if !nth_matches(argument,position){return false}
                } else {
                    let matched=split_top(argument,',').iter().any(|part|simple(part.trim(),el,siblings));
                    if (name=="not"&&matched)||(name!="not"&&!matched){return false}
                }
                s=&tail[name_end+2+end..];continue
            }
        }
        let start=usize::from(matches!(prefix,b'.'|b'#'|b':'));
        let next=s[start..].find(['.','#','[',':']).map_or(s.len(),|p|p+start);
        let token=&s[start..next];
        if token.is_empty() || !match prefix {
            b'#'=>el.attr("id")==Some(token),
            b'.'=>el.attr("class").is_some_and(|c|c.split_ascii_whitespace().any(|v|v==token)),
            b':'=>match token {
                "root"=>el.tag=="html",
                "link"|"any-link"=>matches!(el.tag.as_str(),"a"|"area")&&el.attr("href").is_some(),
                "disabled"=>el.attr("disabled").is_some(),
                "enabled"=>el.attr("disabled").is_none(),
                "required"=>el.attr("required").is_some(),
                "optional"=>el.attr("required").is_none(),
                "checked"=>el.attr("checked").is_some()||el.attr("selected").is_some(),
                "empty"=>el.children.is_empty(),
                "first-child"=>siblings.iter().filter_map(|node|match node{Node::Element(sibling)=>Some(sibling),_=>None}).next().is_some_and(|first|std::ptr::eq(first,el)),
                "last-child"=>siblings.iter().filter_map(|node|match node{Node::Element(sibling)=>Some(sibling),_=>None}).last().is_some_and(|last|std::ptr::eq(last,el)),
                "only-child"=>siblings.iter().filter(|node|matches!(node,Node::Element(_))).count()==1&&siblings.iter().any(|node|matches!(node,Node::Element(sibling) if std::ptr::eq(sibling,el))),
                "first-of-type"=>siblings.iter().filter_map(|node|match node{Node::Element(sibling) if sibling.tag.eq_ignore_ascii_case(&el.tag)=>Some(sibling),_=>None}).next().is_some_and(|first|std::ptr::eq(first,el)),
                "last-of-type"=>siblings.iter().filter_map(|node|match node{Node::Element(sibling) if sibling.tag.eq_ignore_ascii_case(&el.tag)=>Some(sibling),_=>None}).last().is_some_and(|last|std::ptr::eq(last,el)),
                "only-of-type"=>siblings.iter().filter(|node|matches!(node,Node::Element(sibling) if sibling.tag.eq_ignore_ascii_case(&el.tag))).count()==1&&siblings.iter().any(|node|matches!(node,Node::Element(sibling) if std::ptr::eq(sibling,el))),
                _=>false
            },
            _=>token=="*"||el.tag.eq_ignore_ascii_case(token)
        } {return false}
        s=&s[next..];
    }
    true
}
fn compounds(s: &str) -> Option<Vec<(String, Combinator)>> {
    if s.len() > 256 { return None; }
    let (mut parts, mut token, mut depth, mut quote, mut relation) =
        (Vec::new(), String::new(), 0usize, None, Combinator::Descendant);
    let flush = |token: &mut String, parts: &mut Vec<(String, Combinator)>, relation: &mut Combinator| {
        if !token.is_empty() {
            parts.push((std::mem::take(token), *relation));
            *relation = Combinator::Descendant;
        }
    };
    for c in s.chars() {
        if let Some(q) = quote {
            token.push(c);
            if c == q { quote = None; }
            continue;
        }
        if depth > 0 && matches!(c, '\'' | '"') {
            quote = Some(c);
            token.push(c);
            continue;
        }
        match c {
            '[' | '(' => { depth += 1; token.push(c); }
            ']' | ')' if depth > 0 => { depth -= 1; token.push(c); }
            '>' | '+' | '~' if depth == 0 => {
                flush(&mut token, &mut parts, &mut relation);
                if parts.is_empty() || relation != Combinator::Descendant { return None; }
                relation = match c {
                    '>' => Combinator::Child,
                    '+' => Combinator::Adjacent,
                    _ => Combinator::Sibling,
                };
            }
            c if c.is_whitespace() && depth == 0 => flush(&mut token, &mut parts, &mut relation),
            c if depth > 0 || c.is_alphanumeric() || ".#-_*:$%".contains(c) => token.push(c),
            _ => return None,
        }
    }
    flush(&mut token, &mut parts, &mut relation);
    if depth != 0 || quote.is_some() || relation != Combinator::Descendant || parts.is_empty() || parts.len() > 12 {
        None
    } else {
        Some(parts)
    }
}

fn supports_matches(query: &str) -> bool {
    let q = query.trim().to_ascii_lowercase();
    if let Some(rest) = q.strip_prefix("not ") { return !supports_matches(rest); }
    if let Some(parts) = q.split_once(" and ") { return supports_matches(parts.0) && supports_matches(parts.1); }
    if let Some(parts) = q.split_once(" or ") { return supports_matches(parts.0) || supports_matches(parts.1); }
    let inner = q.trim().strip_prefix('(').and_then(|v| v.strip_suffix(')')).unwrap_or(q.trim());
    let Some((property, value)) = inner.split_once(':') else { return false; };
    let property = property.trim(); let value = value.trim();
    match property {
        "display" => matches!(value, "block" | "inline" | "inline-block" | "flex" | "inline-flex" | "grid" | "inline-grid" | "none"),
        "position" => matches!(value, "static" | "relative" | "absolute" | "fixed" | "sticky"),
        "color" | "background-color" | "font" | "font-size" | "font-weight" | "font-family" |
        "width" | "height" | "min-width" | "max-width" | "min-height" | "max-height" |
        "margin" | "padding" | "gap" | "border" | "border-radius" | "box-sizing" |
        "overflow" | "text-align" | "white-space" | "opacity" | "visibility" |
        "flex" | "flex-direction" | "flex-wrap" | "flex-grow" | "flex-shrink" |
        "justify-content" | "align-items" | "grid-template-columns" => !value.is_empty(),
        _ => false,
    }
}

fn resolve_vars(value:&str,vars:&HashMap<String,String>,depth:u8)->Option<String>{
    if depth>=8||value.len()>64*1024{return None}
    let Some(start)=value.find("var(") else{return Some(value.to_owned())};
    let tail=&value[start+4..];let mut level=0;
    let end=tail.char_indices().find_map(|(i,c)|match c{'('=>{level+=1;None},')' if level==0=>Some(i),')'=>{level-=1;None},_=>None})?;
    let args=split_top(&tail[..end],',');let key=args.first()?.trim();
    let resolved=vars.get(key).and_then(|v|resolve_vars(v,vars,depth+1)).or_else(||args.get(1).and_then(|v|resolve_vars(v.trim(),vars,depth+1)))?;
    let joined=format!("{}{resolved}{}",&value[..start],&tail[end+1..]);
    resolve_vars(&joined,vars,depth+1)
}
impl Rule {
    fn new(s: &str, props: &[(String, String, bool)]) -> Option<Self> {
        let parts=compounds(s)?;
        let mut rank=(0,0,0);
        for (p,_) in &parts {
            let (mut inside,mut quote)=(false,None);
            for c in p.chars(){
                if let Some(q)=quote {if c==q{quote=None}continue}
                if inside && matches!(c,'\''|'"'){quote=Some(c);continue}
                match c{'['=>{rank.1+=1;inside=true},']'=>inside=false,'#' if !inside=>rank.0+=1,'.'|':' if !inside=>rank.1+=1,_=>{}}
            }
            rank.2+=u16::from(!p.starts_with(['.','#','*','[',':']));
        }
        Some(Self {
            parts,
            priority: rank,
            props: props.to_vec(),
        })
    }
    fn matches(&self, el: &Element, anc: &[&Element]) -> bool {
        fn previous<'a>(el: &'a Element, anc: &[&'a Element]) -> Vec<&'a Element> {
            let Some(parent) = anc.last() else { return Vec::new() };
            let mut found = Vec::new();
            for node in &parent.children {
                if let Node::Element(sibling) = node {
                    if std::ptr::eq(sibling, el) { break; }
                    found.push(sibling);
                }
            }
            found
        }
        fn visit(parts: &[(String, Combinator)], index: usize, el: &Element, anc: &[&Element]) -> bool {
            let siblings = anc.last().map_or(&[][..], |parent| parent.children.as_slice());
            if !simple(&parts[index].0, el, siblings) { return false; }
            if index == 0 { return true; }
            match parts[index].1 {
                Combinator::Child => anc.last().is_some_and(|parent| visit(parts, index - 1, parent, &anc[..anc.len() - 1])),
                Combinator::Descendant => (0..anc.len()).rev().any(|i| visit(parts, index - 1, anc[i], &anc[..i])),
                Combinator::Adjacent => previous(el, anc).last().is_some_and(|sibling| visit(parts, index - 1, sibling, anc)),
                Combinator::Sibling => previous(el, anc).iter().rev().any(|sibling| visit(parts, index - 1, sibling, anc)),
            }
        }
        visit(&self.parts, self.parts.len() - 1, el, anc)
    }
}
impl Sheet {
    pub fn for_viewport(viewport:Viewport)->Self{Self{viewport,..Default::default()}}
    pub fn len(&self) -> usize {
        self.rules.len()
    }
    pub fn set_base(&mut self,base:&str){self.document_base=base.to_owned();}
    pub fn add(&mut self,src:&str){let base=self.document_base.clone();self.add_from(src,&base)}
    pub fn add_from(&mut self, src: &str, base:&str) {
        let mut clean = String::new();
        let mut rest = src;
        while let Some((before, after)) = rest.split_once("/*") {
            clean.push_str(before);
            rest = after.split_once("*/").map(|(_, tail)| tail).unwrap_or("");
        }
        clean.push_str(rest);
        self.add_inner(&clean,0,base);
    }
    fn add_inner(&mut self,clean:&str,level:u8,base:&str){
        if level>=8||self.rules.len()>=2048{return}
        let mut quote=None;let mut escaped=false;
        let mut cursor = 0;
        let mut depth = 0;
        let mut begin = 0;
        let mut header = "";
        for (i,c) in clean.char_indices(){
            if escaped {escaped=false;continue}
            if c=='\\'{escaped=true;continue}
            if let Some(q)=quote{if c==q{quote=None}continue}
            if matches!(c,'\''|'"'){quote=Some(c);continue}
            match c {
                ';' if depth == 0 => cursor = i + 1,
                '{' => {
                    if depth == 0 {
                        header = clean[cursor..i].trim();
                        begin = i + 1
                    }
                    depth += 1
                }
                '}' if depth > 0 => {
                    depth -= 1;
                    if depth == 0 {
                        cursor = i + 1;
                        let at_rule=header.to_ascii_lowercase();
                        if let Some(query)=at_rule.strip_prefix("@media") {
                            if geometry::media_matches(query,self.viewport){self.add_inner(&clean[begin..i],level+1,base)}
                            continue;
                        }
                        if let Some(query)=at_rule.strip_prefix("@supports") {
                            if supports_matches(query){self.add_inner(&clean[begin..i],level+1,base)}
                            continue;
                        }
                        if let Some(query)=at_rule.strip_prefix("@container") {
                            // Container geometry is not part of the current layout tree;
                            // viewport width is the least surprising bounded approximation.
                            if let Some(start)=query.find('(') {
                                if geometry::media_matches(&query[start..],self.viewport){self.add_inner(&clean[begin..i],level+1,base)}
                            }
                            continue;
                        }
                        if at_rule.starts_with("@layer") {
                            self.add_inner(&clean[begin..i],level+1,base);
                            continue;
                        }
                        if header.starts_with('@') {continue;}
                        let mut props = declarations(&clean[begin..i]);
                        for (key,value,_) in &mut props{if key.starts_with("background")||key.starts_with("--"){*value=background::absolute_urls(value,base);}}
                        if props.is_empty() {
                            continue;
                        }
                        for sel in split_top(header,',').into_iter().take(24) {
                            if self.rules.len() >= 2048 {
                                return;
                            }
                            if let Some(r) = Rule::new(sel.trim(), &props) {
                                let tail = &r.parts.last().unwrap().0;
                                let key = if tail.contains(['[',':']) { "*".into() } else if let Some((_, id)) = tail.split_once('#') {
                                    format!("#{}", id.split(['.', '#']).next().unwrap())
                                } else if let Some((_, class)) = tail.split_once('.') {
                                    format!(".{}", class.split('.').next().unwrap())
                                } else {
                                    tail.to_ascii_lowercase()
                                };
                                self.index.entry(key).or_default().push(self.rules.len());
                                self.rules.push(r)
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }
    pub fn apply(&mut self, el: &Element, anc: &[&Element], s: &mut Style) {
        let mut best = HashMap::new();
        let mut order=0u32;
        let mut insert = |props: &[(String, String, bool)], inline, rank| {
            for (key, val, imp) in props {
                order=order.saturating_add(1);
                let score = (*imp, inline, rank,order);
                if best.get(key).is_none_or(|(old, _)| score >= *old) {
                    best.insert(key.clone(), (score, val.clone()));
                }
            }
        };
        let mut candidates = Vec::new();
        let mut include = |key: &str| {
            if let Some(indices) = self.index.get(key) {
                candidates.extend_from_slice(indices)
            }
        };
        include("*");
        include(&el.tag);
        if let Some(id) = el.attr("id").filter(|id| id.len() <= 160) {
            include(&format!("#{id}"))
        }
        if let Some(classes) = el.attr("class") {
            for class in classes
                .split_ascii_whitespace()
                .take(64)
                .filter(|c| c.len() <= 160)
            {
                include(&format!(".{class}"))
            }
        }
        // Restore source order before resolving ties in specificity.
        candidates.sort_unstable();
        candidates.dedup();
        for idx in candidates {
            let rule = &self.rules[idx];
            if self.checks >= 2_000_000 {
                break;
            }
            self.checks += 1;
            if rule.matches(el, anc) {
                insert(&rule.props, false, rule.priority)
            }
        }
        if let Some(v) = el.attr("style") {
            let mut props=declarations(v);
            for (key,value,_) in &mut props{if key.starts_with("background")||key.starts_with("--"){*value=background::absolute_urls(value,&self.document_base);}}
            insert(&props, true, (0, 0, 0))
        }
        if best.keys().any(|k|k.starts_with("--")){
            let mut vars=(*s.vars).clone();
            for (k,(_,v)) in &best{if k.starts_with("--")&&(vars.len()<128||vars.contains_key(k)){vars.insert(k.clone(),v.clone());}}
            s.vars=std::sync::Arc::new(vars);
        }
        let resolved:HashMap<_,_>=best.iter().filter(|(k,_)|!k.starts_with("--")).filter_map(|(k,(_,v))|
            resolve_vars(v,&s.vars,0).map(|v|(k.clone(),if matches!(k.as_str(),"background"|"background-image"){v.trim().to_owned()}else{v.trim().to_ascii_lowercase()}))).collect();
        let get = |k: &str| resolved.get(k).map(String::as_str);
        let old=s.parent_size.or(s.size).unwrap_or(16.);
        let root=s.root_size.unwrap_or(16.);
        let font_short = get("font").and_then(font_shorthand);
        let font_wins = |property: &str| best.get("font").is_some_and(|(font_score, _)| {
            best.get(property).is_none_or(|(long_score, _)| font_score >= long_score)
        });
        if let Some((size, style, weight, family, _)) = &font_short {
            if font_wins("font-size") {
                if let Some(v)=length(size,old,root,self.viewport) {
                    let val=v.resolve(old);if val>=0.{s.size=Some(val.clamp(1.,192.));}
                }
            }
            if font_wins("font-style") { s.italic = style.as_deref().is_some_and(|v| matches!(v,"italic"|"oblique")); }
            if font_wins("font-weight") { s.bold = weight.as_deref().is_some_and(|v| v=="bold"||v=="bolder"||v.parse::<u16>().is_ok_and(|n|n>=600)); }
            if font_wins("font-family") {
                if !family.is_empty() {
                    let v=family.as_str();
                    let primary=v.split(',').next().unwrap_or("").trim().trim_matches(['\'', '"']);
                    s.mono=matches!(primary,"monospace"|"ui-monospace"|"consolas"|"cascadia code"|"courier"|"courier new");
                }
            }
        }
        if let Some(v)=get("font-size").filter(|_| !font_wins("font-size")).and_then(|v|length(v,old,root,self.viewport)){
            let val=v.resolve(old);if val>=0.{s.size=Some(val.clamp(1.,192.));}
        }
        if el.tag=="html"{s.root_size=Some(s.size.unwrap_or(16.))}
        let font=s.size.unwrap_or(16.);
        let root=s.root_size.unwrap_or(16.);
        let parse=|v:&str|length(v,font,root,self.viewport);
        let line_height = if font_wins("line-height") {
            font_short.as_ref().and_then(|(_,_,_,_,height)|height.as_deref()).or(Some("normal"))
        } else { get("line-height") };
        if let Some(value)=line_height {
            s.line_height=if value=="normal" { None }
            else if let Ok(multiplier)=value.parse::<f32>() {
                multiplier.is_finite().then(||Length{px:0.,fraction:multiplier.clamp(0.5,8.)})
            } else { parse(value) };
        }
        if let Some(value)=get("opacity").and_then(number) { s.opacity=Some(value.clamp(0.,1.)); }

        if let Some(c) = get("color").and_then(color) {
            s.fg = Some(c)
        }
        let background_property=|key:&str|best.get(key).is_some_and(|(score,_)|best.get("background").is_none_or(|(shorthand,_)|score>=shorthand)).then(||get(key)).flatten();
        let current=s.fg.unwrap_or(Color32::BLACK);
        let description=background::parse(get("background"),background_property("background-image"),background_property("background-size"),background_property("background-position"),background_property("background-repeat"),background_property("background-attachment"),current,font,root,self.viewport);
        s.bg=background_property("background-color").and_then(|value|if value=="currentcolor"{Some(current)}else{color(value)}).or(description.color).or(s.bg);
        s.backgrounds=description.layers;
        match get("display") {
            Some("none") => s.hidden = true,
            Some("flex" | "inline-flex") => { s.display = DisplayMode::Flex; s.block = Some(true); }
            Some("grid" | "inline-grid") => { s.display = DisplayMode::Grid; s.block = Some(true); }
            Some("block" | "list-item") => { s.display = DisplayMode::Flow; s.block = Some(true); }
            Some("inline" | "inline-block") => s.block = Some(false),
            _ => {}
        }
        if matches!(get("visibility"), Some("hidden" | "collapse")) {
            s.hidden = true
        }
        if let Some(v) = get("font-weight") {
            s.bold = v == "bold" || v == "bolder" || v.parse::<u16>().is_ok_and(|n| n >= 600)
        }
        if let Some(v) = get("font-style") {
            s.italic = matches!(v, "italic" | "oblique")
        }
        if let Some(v) = get("font-family") {
            let primary=v.split(',').next().unwrap_or("").trim().trim_matches(['\'','"']);
            s.mono=matches!(primary,"monospace"|"ui-monospace"|"consolas"|"cascadia code"|"courier"|"courier new");
        }
        if let Some(v) = get("text-decoration") {
            s.underline = v.contains("underline");
            s.strike = v.contains("line-through")
        }
        if let Some(v) = get("white-space") {
            s.pre = v.starts_with("pre")
        }
        if let Some(v) = get("text-align") {
            s.align = match v {
                "center" => 1,
                "right" | "end" => 2,
                _ => 0,
            }
        }
        s.gap = get("gap").or_else(||get("row-gap")).or_else(||get("column-gap")).and_then(|v|v.split_ascii_whitespace().next().and_then(parse)).map(|v|v.resolve(font).clamp(0.,96.))
            .unwrap_or(if matches!(s.display,DisplayMode::Flex|DisplayMode::Grid){0.}else{8.});
        if let Some(v)=get("flex-direction") {
            s.flex_direction=if v.starts_with("column"){FlexDirection::Column}else{FlexDirection::Row};
        }
        if let Some(v)=get("flex-wrap") { s.flex_wrap=matches!(v,"wrap"|"wrap-reverse"); }
        if let Some(v)=get("justify-content") { s.justify_content=match v {
            "center"=>1,"flex-end"|"end"=>2,"space-between"=>3,"space-around"=>4,"space-evenly"=>5,_=>0
        }; }
        if let Some(v)=get("align-items").or_else(|| get("place-items")) { s.align_items=match v {
            "center"=>1,"flex-end"|"end"=>2,"stretch"=>3,_=>0
        }; }
        if let Some(v)=get("place-content") {
            s.justify_content=match v {"center"=>1,"end"|"flex-end"=>2,"space-between"=>3,"space-around"=>4,"space-evenly"=>5,_=>s.justify_content};
            if v=="center" { s.align_items=1; }
        }
        let flex_shorthand=get("flex").and_then(|v| {
            if v=="none" {return Some((0.,0.,None))}
            if v=="auto" {return Some((1.,1.,None))}
            if v=="initial" {return Some((0.,1.,None))}
            let parts=css_words(v);
            match parts.as_slice() {
                [grow]=>Some((number(grow)?,1.,Some(geometry::Length::default()))),
                [grow,second]=>Some((number(grow)?,number(second).unwrap_or(1.),number(second).is_none().then(||parse(second)).flatten())),
                [grow,shrink,basis]=>Some((number(grow)?,number(shrink)?,parse(basis))),
                _=>None,
            }
        });
        let newer_than_shorthand=|key:&str|match (best.get(key),best.get("flex")){
            (Some((long,_)),Some((short,_)))=>long>=short,
            (Some(_),None)=>true,_=>false,
        };
        let long_grow=get("flex-grow").and_then(number);
        let long_shrink=get("flex-shrink").and_then(number);
        let long_basis=get("flex-basis").and_then(parse);
        if let Some(short)=flex_shorthand {
            s.flex_grow=if newer_than_shorthand("flex-grow"){long_grow.unwrap_or(short.0)}else{short.0}.clamp(0.,100.);
            s.flex_shrink=if newer_than_shorthand("flex-shrink"){long_shrink.unwrap_or(short.1)}else{short.1}.clamp(0.,100.);
            s.flex_basis=if newer_than_shorthand("flex-basis"){long_basis.or(short.2)}else{short.2};
        }else{
            if let Some(v)=long_grow{s.flex_grow=v.clamp(0.,100.);}
            if let Some(v)=long_shrink{s.flex_shrink=v.clamp(0.,100.);}
            if let Some(v)=long_basis{s.flex_basis=Some(v);}
        }
        if let Some(v)=get("grid-template-columns") { s.grid_columns=grid_tracks(v,font,root,self.viewport); }
        if let Some(v)=get("overflow").or_else(||get("overflow-x")).or_else(||get("overflow-y")) {
            s.overflow=match v {"hidden"|"clip"=>Overflow::Hidden,"scroll"=>Overflow::Scroll,"auto"=>Overflow::Auto,_=>Overflow::Visible};
        }
        if let Some(v)=get("position") {
            match v {
                "static"=>s.position=Position::Static,
                "relative" | "sticky"=>s.position=Position::Relative,
                "absolute"=>s.position=Position::Absolute,
                "fixed"=>s.position=Position::Fixed,
                _=>{}
            }
        }
        for (i,side) in ["top","right","bottom","left"].iter().enumerate() {
            s.inset[i]=get(side).filter(|v|*v!="auto").and_then(parse);
        }
        s.z_index=get("z-index").and_then(|v|v.parse::<i32>().ok()).map(|v|v.clamp(-10_000,10_000));
        s.radius = get("border-radius").and_then(|v|parse(v.split_whitespace().next()?)).map(|v|v.resolve(font).clamp(0.,96.)).unwrap_or(s.radius);
        s.box_model.border_box=get("box-sizing")==Some("border-box");
        s.box_model.width=get("width").and_then(parse);
        s.box_model.min_width=get("min-width").and_then(parse);
        s.box_model.max_width=get("max-width").and_then(parse);
        s.box_model.height=get("height").and_then(parse);
        s.box_model.min_height=get("min-height").and_then(parse);
        s.box_model.max_height=get("max-height").and_then(parse);
        if matches!(el.tag.as_str(),"html"|"body") {
            for value in [&mut s.box_model.height,&mut s.box_model.min_height,&mut s.box_model.max_height] {
                if let Some(height)=value { if height.fraction!=0. { *height=Length{px:height.resolve(self.viewport.height),fraction:0.}; } }
            }
        }
        // Preserve fixed-width legacy metadata, but do not conflate max-width with width.
        if let Some(w)=s.box_model.width.filter(|w|w.fraction==0.){s.width=Some(w.px.clamp(1.,4096.))}
        let parse_border=|v:&str| {
            let mut width=None; let mut color=None;
            for part in css_words(v) {
                if matches!(part,"none"|"hidden") { width=Some(0.); }
                else if matches!(part,"solid"|"dashed"|"dotted"|"double") {}
                else if let Some(n)=parse(part) {width=Some(n.resolve(font).clamp(0.,32.));}
                else if let Some(c)=color_fn(part) {color=Some(c);}
            }
            (width,color)
        };
        for (i,side) in ["top","right","bottom","left"].iter().enumerate() {
            let side_name=format!("border-{side}");
            let side_width=format!("{side_name}-width");
            let side_color=format!("{side_name}-color");
            let mut width_score=None;
            let mut width_value=None;
            for key in ["border",side_name.as_str(),"border-width",side_width.as_str()] {
                if let Some((score,_))=best.get(key) {
                    let value=get(key).unwrap_or("");
                    let candidate=match key {
                        "border"|"border-top"|"border-right"|"border-bottom"|"border-left"=>parse_border(value).0,
                        "border-width"=>{
                            let values=css_words(value);
                            let sides=match values.as_slice(){[a]=>[*a,*a,*a,*a],[a,b]=>[*a,*b,*a,*b],[a,b,c]=>[*a,*b,*c,*b],[a,b,c,d]=>[*a,*b,*c,*d],_=>["";4]};
                            parse(sides[i]).map(|v|v.resolve(font).clamp(0.,32.))
                        }
                        _=>parse(value).map(|v|v.resolve(font).clamp(0.,32.)),
                    };
                    if candidate.is_some()&&width_score.is_none_or(|old|*score>=old) {
                        width_score=Some(*score);width_value=candidate;
                    }
                }
            }
            if let Some(value)=width_value{s.border_width[i]=value;}
            let mut color_score=None;
            let mut color_value=None;
            for key in ["border",side_name.as_str(),"border-color",side_color.as_str()] {
                if let Some((score,_))=best.get(key) {
                    let value=get(key).unwrap_or("");
                    let candidate=match key {
                        "border"|"border-top"|"border-right"|"border-bottom"|"border-left"=>parse_border(value).1,
                        "border-color"=>{
                            let values=css_words(value);
                            let sides=match values.as_slice(){[a]=>[*a,*a,*a,*a],[a,b]=>[*a,*b,*a,*b],[a,b,c]=>[*a,*b,*c,*b],[a,b,c,d]=>[*a,*b,*c,*d],_=>["";4]};
                            color_fn(sides[i])
                        }
                        _=>color_fn(value),
                    };
                    if candidate.is_some()&&color_score.is_none_or(|old|*score>=old) {
                        color_score=Some(*score);color_value=candidate;
                    }
                }
            }
            if let Some(value)=color_value{s.border_color[i]=Some(value);}
        }
        let names=["top","right","bottom","left"];
        for property in ["margin","padding"] {
            let shorthand=get(property).map(css_words).unwrap_or_default();
            let expanded=match shorthand.as_slice(){
                [a]=>[*a,*a,*a,*a], [a,b]=>[*a,*b,*a,*b],
                [a,b,c]=>[*a,*b,*c,*b], [a,b,c,d]=>[*a,*b,*c,*d], _=>["";4]
            };
            for i in 0..4 {
                let long=format!("{property}-{}",names[i]);
                let prefer_long=best.get(&long).is_some_and(|(score,_)|best.get(property).is_none_or(|(other,_)|score>=other));
                if !prefer_long&&shorthand.is_empty(){continue}
                let v=if prefer_long{get(&long).unwrap_or("")}else{expanded[i]};
                if property=="margin"{s.box_model.auto_margin[i]=v=="auto";s.box_model.margin[i]=parse(v);}
                else{s.box_model.padding[i]=parse(v);}
            }
        }
    }
}
fn font_shorthand(value: &str) -> Option<(String, Option<String>, Option<String>, String, Option<String>)> {
    let words = css_words(value);
    let is_size = |word: &str| {
        let token = word.split('/').next().unwrap_or(word).trim();
        matches!(token, "xx-small"|"x-small"|"small"|"medium"|"large"|"x-large"|"xx-large"|"xxx-large"|"smaller"|"larger")
            || ["px","em","rem","%","pt","pc","vw","vh","vmin","vmax","ch","ex"].iter().any(|unit| token.ends_with(unit))
            || token.starts_with("calc(")
    };
    let index = words.iter().position(|word| is_size(word))?;
    let size = words[index].split('/').next()?.to_owned();
    let mut style = None;
    let mut weight = None;
    for token in &words[..index] {
        let token = token.to_ascii_lowercase();
        if matches!(token.as_str(), "italic"|"oblique") { style=Some(token); }
        else if token=="bold"||token=="bolder"||token=="lighter"||token.parse::<u16>().is_ok_and(|n|(100..=900).contains(&n)) { weight=Some(token); }
    }
    let mut family_start=index+1;
    let mut height=words[index].split_once('/').map(|(_,v)|v.to_owned());
    if height.as_deref()==Some("") { height=words.get(family_start).map(|word|(*word).to_owned());family_start+=1; }
    else if height.is_none()&&words.get(family_start)==Some(&"/") {
        height=words.get(family_start+1).map(|word|(*word).to_owned());family_start+=2;
    }
    let family=words.get(family_start..)?.join(" ");
    if family.is_empty() { return None; }
    Some((size,style,weight,family,height))
}

fn css_words(s:&str)->Vec<&str>{
    let mut out=Vec::new();let mut start=None;let mut depth=0usize;
    for (i,c) in s.char_indices(){
        if c=='(' {depth+=1}
        if c==')' {depth=depth.saturating_sub(1)}
        if c.is_ascii_whitespace()&&depth==0{if let Some(a)=start.take(){out.push(&s[a..i])}}else if start.is_none(){start=Some(i)}
    }
    if let Some(a)=start{out.push(&s[a..])}out
}
fn grid_tracks(template: &str,font:f32,root:f32,vp:Viewport) -> Vec<GridTrack> {
    let template=template.trim();
    if let Some(spec)=template.strip_prefix("repeat(").and_then(|s|s.strip_suffix(')')).and_then(|s|s.split_once(',')) {
        let count=spec.0.trim().parse::<usize>().unwrap_or(1).clamp(1,12);
        let tracks=grid_tracks(spec.1,font,root,vp);
        return (0..count).flat_map(|_|tracks.iter().copied()).take(12).collect();
    }
    css_words(template).into_iter().take(12).filter_map(|part| {
        if part=="auto" {Some(GridTrack::Auto)}
        else if let Some(fr)=part.strip_suffix("fr").and_then(number) {Some(GridTrack::Fraction(fr.clamp(0.01,100.)))}
        else {geometry::length(part,font,root,vp).map(GridTrack::Fixed)}
    }).collect()
}
fn number(s: &str) -> Option<f32> {
    s.trim().parse::<f32>().ok().filter(|v| v.is_finite())
}
pub fn color(v: &str) -> Option<Color32> {
    let v=v.trim().to_ascii_lowercase();
    if let Some(body)=v.strip_prefix("light-dark(").and_then(|s|s.strip_suffix(')')){
        return split_top(body,',').first().and_then(|value|color(value));
    }
    if let Some(body)=v.strip_prefix("color-mix(in srgb,").and_then(|s|s.strip_suffix(')')){
        let parts=split_top(body,',');
        if parts.len()!=2{return None}
        let parse=|part:&str|{
            let words=css_words(part);let color=color(words.first()?)?;
            let weight=words.get(1).and_then(|value|value.strip_suffix('%')).and_then(|value|number(value));
            Some((color,weight))
        };
        let (a,aw)=parse(parts[0])?;let(b,bw)=parse(parts[1])?;
        let (aw,bw)=match(aw,bw){(None,None)=>(50.,50.),(Some(a),None)=>(a,100.-a),(None,Some(b))=>(100.-b,b),(Some(a),Some(b))=>(a,b)};
        if aw<0.||bw<0.||aw+bw<=0.{return None}
        let opacity=((aw+bw)/100.).min(1.);
        let a=a.to_array();let b=b.to_array();let mut out=[0;4];
        for i in 0..4{out[i]=((f32::from(a[i])*aw+f32::from(b[i])*bw)/(aw+bw)*opacity).round() as u8;}
        return Some(Color32::from_rgba_premultiplied(out[0],out[1],out[2],out[3]));
    }
    let [r,g,b,a]=csscolorparser::parse(&v).ok()?.to_rgba8();
    Some(Color32::from_rgba_unmultiplied(r,g,b,a))
}
fn color_fn(v:&str)->Option<Color32>{color(v)}

#[cfg(test)]
mod modern_color_tests {
    use super::*;

    #[test]
    fn light_dark_color_uses_the_light_branch_in_light_renderer_mode() {
        assert_eq!(color("light-dark(#eee, #222)"), color("#eee"));
        assert_eq!(color("light-dark(rgb(238, 238, 238), #222)"), color("rgb(238, 238, 238)"));
    }
}

#[cfg(test)]
mod at_rule_tests {
    use super::*;

    #[test]
    fn supports_and_container_rules_are_kept_when_conditions_match() {
        let viewport = Viewport::new(1024.0, 768.0);
        let mut sheet = Sheet::for_viewport(viewport);
        sheet.add("@supports (display: grid) { .grid { display: grid; } }\n@container card (min-width: 800px) { .card { gap: 12px; } }");
        assert_eq!(sheet.len(), 2);
    }

    #[test]
    fn unsupported_container_condition_is_not_applied() {
        let mut sheet = Sheet::for_viewport(Viewport::new(640.0, 768.0));
        sheet.add("@container card (min-width: 800px) { .card { gap: 12px; } }");
        assert_eq!(sheet.len(), 0);
    }
}

#[cfg(test)]
mod modern_selector_tests {
    use super::*;

    fn element<'a>(nodes: &'a [Node], tag: &str) -> Option<&'a Element> {
        nodes.iter().find_map(|node| match node {
            Node::Element(el) if el.tag == tag => Some(el),
            _ => None,
        })
    }

    #[test]
    fn adjacent_and_general_sibling_combinators_match_document_order() {
        let doc = crate::html::parse("<p id='first'>one</p><p id='second'>two</p><div></div><p id='third'>three</p>");
        let html = element(&doc.children, "html").unwrap();
        let body = element(&html.children, "body").unwrap();
        let paragraphs: Vec<_> = body.children.iter().filter_map(|node| match node {
            Node::Element(el) if el.tag == "p" => Some(el),
            _ => None,
        }).collect();
        let ancestors = [&doc, html, body];
        let adjacent = Rule::new("p + p", &[("color".into(), "red".into(), false)]).unwrap();
        let general = Rule::new("#first ~ p", &[("color".into(), "blue".into(), false)]).unwrap();
        assert!(!adjacent.matches(paragraphs[0], &ancestors));
        assert!(adjacent.matches(paragraphs[1], &ancestors));
        assert!(!adjacent.matches(paragraphs[2], &ancestors));
        assert!(!general.matches(paragraphs[0], &ancestors));
        assert!(general.matches(paragraphs[1], &ancestors));
        assert!(general.matches(paragraphs[2], &ancestors));
    }

    #[test]
    fn not_is_and_where_pseudo_classes_match_compound_selectors() {
        let doc = crate::html::parse("<div class='card primary'><p id='active'>one</p><p class='muted'>two</p></div>");
        let html = element(&doc.children, "html").unwrap();
        let body = element(&html.children, "body").unwrap();
        let card = element(&body.children, "div").unwrap();
        let paragraphs: Vec<_> = card.children.iter().filter_map(|node| match node {
            Node::Element(el) if el.tag == "p" => Some(el),
            _ => None,
        }).collect();
        let ancestors = [&doc, html, body, card];
        let not = Rule::new("p:not(.muted)", &[("color".into(), "red".into(), false)]).unwrap();
        let is = Rule::new(".card:is(.primary, .secondary) > p", &[("font-weight".into(), "700".into(), false)]).unwrap();
        let where_rule = Rule::new("p:where(#active, .muted)", &[("font-style".into(), "italic".into(), false)]).unwrap();
        assert!(not.matches(paragraphs[0], &ancestors));
        assert!(!not.matches(paragraphs[1], &ancestors));
        assert!(is.matches(paragraphs[0], &ancestors));
        assert!(is.matches(paragraphs[1], &ancestors));
        assert!(where_rule.matches(paragraphs[0], &ancestors));
        assert!(where_rule.matches(paragraphs[1], &ancestors));
    }

    #[test]
    fn structural_child_and_nth_selectors_match_element_siblings() {
        let doc = crate::html::parse("<div><p id='one'>one</p><span>gap</span><p id='two'>two</p><p id='three'>three</p></div>");
        let html = element(&doc.children, "html").unwrap();
        let body = element(&html.children, "body").unwrap();
        let parent = element(&body.children, "div").unwrap();
        let paragraphs: Vec<_> = parent.children.iter().filter_map(|node| match node {
            Node::Element(el) if el.tag == "p" => Some(el),
            _ => None,
        }).collect();
        let ancestors = [&doc, html, body, parent];
        let even_child = Rule::new("p:nth-child(2n)", &[]).unwrap();
        let third_type = Rule::new("p:nth-of-type(3)", &[]).unwrap();
        let last_child = Rule::new("p:last-child", &[]).unwrap();
        let first_type = Rule::new("p:first-of-type", &[]).unwrap();
        assert!(!even_child.matches(paragraphs[0], &ancestors));
        assert!(!even_child.matches(paragraphs[1], &ancestors));
        assert!(even_child.matches(paragraphs[2], &ancestors));
        assert!(third_type.matches(paragraphs[2], &ancestors));
        assert!(last_child.matches(paragraphs[2], &ancestors));
        assert!(first_type.matches(paragraphs[0], &ancestors));
    }

    #[test]
    fn font_shorthand_and_adjacent_paragraph_style_are_applied() {
        let doc = crate::html::parse("<p>first</p><p>second</p>");
        let html = element(&doc.children, "html").unwrap();
        let body = element(&html.children, "body").unwrap();
        let paragraphs: Vec<_> = body.children.iter().filter_map(|node| match node {
            Node::Element(el) if el.tag == "p" => Some(el),
            _ => None,
        }).collect();
        let ancestors = [&doc, html, body];
        let mut sheet = Sheet::default();
        sheet.add("p + p { font: italic 700 16px/1.6 system-ui, sans-serif; }");
        let mut first = Style::default();
        let mut second = Style::default();
        sheet.apply(paragraphs[0], &ancestors, &mut first);
        sheet.apply(paragraphs[1], &ancestors, &mut second);
        assert_eq!(first.size, None);
        assert_eq!(second.size, Some(16.));
        assert!(second.bold);
        assert!(second.italic);
    }
}
