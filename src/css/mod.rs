//! Bounded author stylesheet cascade for the native Meow renderer.
use crate::html::Element;
use egui::Color32;
use std::collections::HashMap;
pub mod geometry;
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
    pub size: Option<f32>,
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
            bg: None,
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
#[derive(Debug)]
struct Rule {
    parts: Vec<(String, bool)>,
    priority: (u16, u16, u16),
    props: Vec<(String, String, bool)>,
}
#[derive(Default)]
pub struct Sheet {
    rules: Vec<Rule>,
    viewport: Viewport,
    checks: usize,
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
        if k.is_empty() || k.len() > 80 || v.len() > 512 { return None; }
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
fn simple(selector: &str, el: &Element) -> bool {
    let mut s=selector;
    while !s.is_empty() {
        let prefix=s.as_bytes()[0];
        if prefix==b'[' {
            let Some(end)=s.find(']') else{return false};
            if !attribute(&s[1..end],el){return false}
            s=&s[end+1..];continue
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
                "checked"=>el.attr("checked").is_some()||el.attr("selected").is_some(),
                "empty"=>el.children.is_empty(),
                _=>false
            },
            _=>token=="*"||el.tag.eq_ignore_ascii_case(token)
        } {return false}
        s=&s[next..];
    }
    true
}
fn compounds(s:&str)->Option<Vec<(String,bool)>> {
    if s.len()>256{return None}
    let (mut parts,mut token,mut depth,mut quote,mut direct)=(Vec::new(),String::new(),0,None,false);
    let flush=|token:&mut String,parts:&mut Vec<(String,bool)>,direct:&mut bool|{
        if !token.is_empty(){parts.push((std::mem::take(token),*direct));*direct=false;}
    };
    for c in s.chars(){
        if let Some(q)=quote {token.push(c);if c==q{quote=None}continue}
        if depth>0&&matches!(c,'\''|'"'){quote=Some(c);token.push(c);continue}
        match c {
            '['=>{depth+=1;token.push(c)},
            ']' if depth>0=>{depth-=1;token.push(c)},
            '>' if depth==0=>{flush(&mut token,&mut parts,&mut direct);if direct||parts.is_empty(){return None}direct=true;},
            c if c.is_whitespace()&&depth==0=>flush(&mut token,&mut parts,&mut direct),
            c if depth>0||c.is_alphanumeric()||".#-_*:".contains(c)=>token.push(c),
            _=>return None
        }
    }
    flush(&mut token,&mut parts,&mut direct);
    if depth!=0||quote.is_some()||direct||parts.is_empty()||parts.len()>12{None}else{Some(parts)}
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
        "color" | "background-color" | "font-size" | "font-weight" | "font-family" |
        "width" | "height" | "min-width" | "max-width" | "min-height" | "max-height" |
        "margin" | "padding" | "gap" | "border" | "border-radius" | "box-sizing" |
        "overflow" | "text-align" | "white-space" | "opacity" | "visibility" |
        "flex" | "flex-direction" | "flex-wrap" | "flex-grow" | "flex-shrink" |
        "justify-content" | "align-items" | "grid-template-columns" => !value.is_empty(),
        _ => false,
    }
}

fn resolve_vars(value:&str,vars:&HashMap<String,String>,depth:u8)->Option<String>{
    if depth>=8||value.len()>4096{return None}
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
        let mut parts = self.parts.iter().rev();
        let &(ref last, mut direct) = parts.next().unwrap();
        if !simple(last, el) {
            return false;
        }
        let mut parents = anc.iter().rev();
        for (sel, next) in parts {
            if direct {
                if !parents.next().is_some_and(|p| simple(sel, p)) {
                    return false;
                }
            } else if !parents.any(|p| simple(sel, p)) {
                return false;
            }
            direct = *next;
        }
        true
    }
}
impl Sheet {
    pub fn for_viewport(viewport:Viewport)->Self{Self{viewport,..Default::default()}}
    pub fn len(&self) -> usize {
        self.rules.len()
    }
    pub fn add(&mut self, src: &str) {
        let mut clean = String::new();
        let mut rest = src;
        while let Some((before, after)) = rest.split_once("/*") {
            clean.push_str(before);
            rest = after.split_once("*/").map(|(_, tail)| tail).unwrap_or("");
        }
        clean.push_str(rest);
        self.add_inner(&clean,0);
    }
    fn add_inner(&mut self,clean:&str,level:u8){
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
                            if geometry::media_matches(query,self.viewport){self.add_inner(&clean[begin..i],level+1)}
                            continue;
                        }
                        if let Some(query)=at_rule.strip_prefix("@supports") {
                            if supports_matches(query){self.add_inner(&clean[begin..i],level+1)}
                            continue;
                        }
                        if let Some(query)=at_rule.strip_prefix("@container") {
                            // Container geometry is not part of the current layout tree;
                            // viewport width is the least surprising bounded approximation.
                            if let Some(start)=query.find('(') {
                                if geometry::media_matches(&query[start..],self.viewport){self.add_inner(&clean[begin..i],level+1)}
                            }
                            continue;
                        }
                        if at_rule.starts_with("@layer") {
                            self.add_inner(&clean[begin..i],level+1);
                            continue;
                        }
                        if header.starts_with('@') {continue;}
                        let props = declarations(&clean[begin..i]);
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
            insert(&declarations(v), true, (0, 0, 0))
        }
        if best.keys().any(|k|k.starts_with("--")){
            let mut vars=(*s.vars).clone();
            for (k,(_,v)) in &best{if k.starts_with("--")&&(vars.len()<128||vars.contains_key(k)){vars.insert(k.clone(),v.clone());}}
            s.vars=std::sync::Arc::new(vars);
        }
        let resolved:HashMap<_,_>=best.iter().filter(|(k,_)|!k.starts_with("--")).filter_map(|(k,(_,v))|
            resolve_vars(v,&s.vars,0).map(|v|(k.clone(),v.trim().to_ascii_lowercase()))).collect();
        let get = |k: &str| resolved.get(k).map(String::as_str);
        let old=s.size.unwrap_or(16.);
        let root=s.root_size.unwrap_or(16.);
        if let Some(v)=get("font-size").and_then(|v|length(v,old,root,self.viewport)){
            let val=v.resolve(old);if val>=0.{s.size=Some(val.clamp(1.,192.));}
        }
        if el.tag=="html"{s.root_size=Some(s.size.unwrap_or(16.))}
        let font=s.size.unwrap_or(16.);
        let root=s.root_size.unwrap_or(16.);
        let parse=|v:&str|length(v,font,root,self.viewport);
        if let Some(c) = get("color").and_then(color) {
            s.fg = Some(c)
        }
        s.bg = get("background-color")
            .or_else(|| get("background"))
            .and_then(color)
            .or(s.bg);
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
        s.gap = get("gap").and_then(parse).map(|v|v.resolve(font).clamp(0.,96.))
            .unwrap_or(if matches!(s.display,DisplayMode::Flex|DisplayMode::Grid){0.}else{8.});
        if let Some(v)=get("flex-direction") {
            s.flex_direction=if v.starts_with("column"){FlexDirection::Column}else{FlexDirection::Row};
        }
        if let Some(v)=get("flex-wrap") { s.flex_wrap=matches!(v,"wrap"|"wrap-reverse"); }
        if let Some(v)=get("justify-content") { s.justify_content=match v {
            "center"=>1,"flex-end"|"end"=>2,"space-between"=>3,"space-around"=>4,"space-evenly"=>5,_=>0
        }; }
        if let Some(v)=get("align-items") { s.align_items=match v {
            "center"=>1,"flex-end"|"end"=>2,"stretch"=>3,_=>0
        }; }
        let flex_shorthand=get("flex").and_then(|v| {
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
                let v=if prefer_long{get(&long).unwrap_or("")}else{expanded[i]};
                if property=="margin"{s.box_model.auto_margin[i]=v=="auto";s.box_model.margin[i]=parse(v);}
                else{s.box_model.padding[i]=parse(v);}
            }
        }
    }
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
    let v = v.trim();
    if let Some(h) = v.strip_prefix('#') {
        if !h.is_ascii() || !matches!(h.len(), 3 | 4 | 6 | 8) {
            return None;
        }
        let step = if h.len() < 5 { 1 } else { 2 };
        let mut channels = [255; 4];
        for (ch, pair) in channels.iter_mut().zip(h.as_bytes().chunks(step)) {
            *ch = u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok()?
                * if step == 1 { 17 } else { 1 };
        }
        let [r, g, b, a] = channels;
        return Some(Color32::from_rgba_unmultiplied(r, g, b, a));
    }
    if let Some(body) = v
        .strip_prefix("rgb(")
        .or_else(|| v.strip_prefix("rgba("))
        .and_then(|t| t.strip_suffix(')'))
    {
        let mut parts = body.split(',').map(number);
        let mut byte = || parts.next().flatten().map(|n| n.clamp(0., 255.) as u8);
        let (r, g, b) = (byte()?, byte()?, byte()?);
        let a = parts.next().unwrap_or(Some(1.))?.clamp(0., 1.);
        return Some(Color32::from_rgba_unmultiplied(
            r,
            g,
            b,
            (a * 255.).round() as u8,
        ));
    }
    let rgb = match v {
        "transparent" => return Some(Color32::TRANSPARENT),
        "white" => 0xffffff,
        "black" => 0,
        "red" => 0xff0000,
        "blue" => 255,
        "green" => 0x008000,
        "lime" => 0xff00,
        "yellow" => 0xffff00,
        "orange" => 0xffa500,
        "silver" => 0xc0c0c0,
        "gray" | "grey" => 0x808080,
        "navy" => 128,
        "purple" => 0x800080,
        "teal" => 0x008080,
        "pink" => 0xffc0cb,
        "rebeccapurple" => 0x663399,
        _ => return None,
    };
    Some(Color32::from_rgb(
        (rgb >> 16) as u8,
        (rgb >> 8) as u8,
        rgb as u8,
    ))
}
fn color_fn(v:&str)->Option<Color32>{color(v)}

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
