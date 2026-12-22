//! Bounded author stylesheet cascade for the native Meow renderer.
use crate::html::Element;
#[cfg(test)] use crate::html::Node;
use egui::Color32;
use std::collections::HashMap;
const MAX_SELECTOR_CHECKS: usize = 2_000_000;
const MAX_SELECTOR_CHECKS_PER_ELEMENT: usize = 256;
pub mod geometry;
pub mod background;
mod servo_selectors;
mod syntax;
pub use geometry::{BoxModel,ColorScheme,Length,Viewport,length};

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
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WhiteSpace {
    #[default]
    Normal,
    Nowrap,
    Pre,
    PreWrap,
    PreLine,
    BreakSpaces,
}
impl WhiteSpace {
    pub fn preserves_spaces(self) -> bool {
        matches!(self, Self::Pre | Self::PreWrap | Self::BreakSpaces)
    }

    pub fn preserves_newlines(self) -> bool {
        matches!(self, Self::Pre | Self::PreWrap | Self::PreLine | Self::BreakSpaces)
    }

    pub fn wraps(self) -> bool {
        matches!(self, Self::Normal | Self::PreWrap | Self::PreLine | Self::BreakSpaces)
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GridTrack {
    Auto,
    Fixed(Length),
    Fraction(f32),
    MinFraction(Length,f32),
    AutoRepeat(Length,f32,bool),
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum ObjectFit { Fill, Contain, Cover, None, ScaleDown }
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
    pub white_space: WhiteSpace,
    pub hidden: bool,
    pub list_marker_hidden: bool,
    pub block: Option<bool>,
    pub align: i8,
    pub padding: f32,
    pub margin: f32,
    pub width: Option<f32>,
    pub aspect_ratio: Option<f32>,
    pub object_fit: Option<ObjectFit>,
    pub object_position: Option<[f32;2]>,
    pub radius: f32,
    pub shadow: egui::epaint::Shadow,
    pub appearance_none: bool,
    pub author_border: bool,
    pub author_background: bool,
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
    pub grid_areas: Vec<Vec<String>>,
    pub grid_area: Option<String>,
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
            grid_areas: Vec::new(),
            grid_area: None,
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
            aspect_ratio: None,
            object_fit: None,
            object_position: None,
            radius: 0.,
            shadow: egui::epaint::Shadow::NONE,
            appearance_none:false,
            author_border:false,
            author_background:false,
            ..self.clone()
        }
    }
}
#[derive(Debug)]
struct Rule {
    text:String,
    selector: servo_selectors::Compiled,
    priority: (u16,u16,u16),
    props: Vec<(String,String,bool)>,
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
fn declarations(s:&str)->Vec<(String,String,bool)>{syntax::declarations(s)}
fn supports_matches(query: &str) -> bool {
    let q = query.trim().to_ascii_lowercase();
    if let Some(selector)=q.strip_prefix("selector(").and_then(|s|s.strip_suffix(')')){return servo_selectors::Compiled::new(selector).is_some()}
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
    fn new(selector:&str,props:&[(String,String,bool)])->Option<Self>{
        let text=selector.to_owned();
        let selector=servo_selectors::Compiled::new(selector)?;
        let priority=selector.specificity;
        Some(Self{text,selector,priority,props:props.to_vec()})
    }
    #[cfg(test)]
    fn matches(&self,el:&Element,anc:&[&Element])->bool{
        self.selector.matches(el,anc,&std::cell::Cell::new(4096))
    }
}
/// CSSOM shares CatEngine's Servo parser, rule nesting and selector
/// specificity instead of reparsing CSS independently in JavaScript.
/// Scope styles originating inside a serialized shadow root to its host.
pub(crate) fn scope_shadow_styles(source:&str,id:&str)->String{
    if id.is_empty()||id.len()>20||!id.bytes().all(|b|b.is_ascii_digit()){return String::new()}
    let scope=format!("[data-meow-shadow-host=\"{id}\"]");
    fn scope_items(source:&str,scope:&str,depth:usize)->String{
        if depth>8{return String::new()}
        let mut result=String::new();
        for item in syntax::stylesheet(source){
            match item{
                syntax::Item::Style{selector,body}=>{
                    let selectors:Vec<_>=split_top(&selector,',').into_iter().map(str::trim).filter_map(|selector|{
                        if selector.starts_with(":host-context")||selector.contains("::slotted"){return None}
                        if let Some(rest)=selector.strip_prefix(":host("){
                            let (condition,tail)=rest.split_once(')')?;
                            return Some(format!("{scope}{condition}{tail}"))
                        }
                        if let Some(rest)=selector.strip_prefix(":host"){return Some(format!("{scope}{rest}"))}
                        Some(format!(":where({scope}) {selector}"))
                    }).collect();
                    if !selectors.is_empty(){result.push_str(&format!("{}{{{body}}}",selectors.join(",")));}
                }
                syntax::Item::At{name,prelude,body:Some(body)} if matches!(name.as_str(),"media"|"supports"|"layer"|"container")=>{
                    let nested=scope_items(&body,scope,depth+1);
                    result.push_str(&format!("@{name} {prelude}{{{nested}}}"));
                }
                _=>{}
            }
        }
        result
    }
    scope_items(source,&scope,0)
}
/// Servo selector matching for complex DOM queries. The worker supplies a
/// bounded snapshot and receives preorder indices, not host object handles.
pub(crate) fn web_query(source:&str,selector:&str)->Option<Vec<usize>>{
    if source.len()>2*1024*1024||selector.len()>512{return None}
    let root:crate::html::Element=serde_json::from_str(source).ok()?;
    let compiled=servo_selectors::Compiled::new(selector)?;
    let mut result=Vec::new();
    let mut index=0usize;
    let mut budget=2_000_000usize;
    fn walk<'a>(el:&'a Element,anc:&mut Vec<&'a Element>,compiled:&servo_selectors::Compiled,index:&mut usize,budget:&mut usize,result:&mut Vec<usize>){
        let current=*index;*index+=1;
        if *budget==0||current>=30_000{return}
        let limit=(*budget).min(4096);
        let available=std::cell::Cell::new(limit);
        if compiled.matches(el,anc,&available){result.push(current);}
        *budget=budget.saturating_sub(limit-available.get());
        anc.push(el);
        for node in &el.children{if let crate::html::Node::Element(child)=node{walk(child,anc,compiled,index,budget,result)}}
        anc.pop();
    }
    walk(&root,&mut Vec::new(),&compiled,&mut index,&mut budget,&mut result);
    Some(result)
}
pub(crate) fn web_declarations(source:&str)->String{
    if source.len()>128*1024{return "[]".into()}
    serde_json::to_string(&syntax::declarations(source)).unwrap_or_else(|_|"[]".into())
}
pub(crate) fn web_rules(source:&str,base:&str,viewport:Viewport)->String{
    if source.len()>2*1024*1024{return "[]".into()}
    let mut sheet=Sheet::for_viewport(viewport);
    sheet.add_from(source,base);
    serde_json::to_string(&sheet.rules.iter().map(|rule|(&rule.text,&rule.props,rule.priority)).collect::<Vec<_>>()).unwrap_or_else(|_|"[]".into())
}
impl Sheet {
    pub fn for_viewport(viewport:Viewport)->Self{Self{viewport,..Default::default()}}
    pub fn len(&self) -> usize {
        self.rules.len()
    }
    pub fn set_base(&mut self,base:&str){self.document_base=base.to_owned();}
    pub fn add(&mut self,src:&str){let base=self.document_base.clone();self.add_from(src,&base)}
    pub fn add_from(&mut self,src:&str,base:&str){self.add_inner(src,0,base)}
    fn condition(&self,name:&str,query:&str)->bool{
        match name{
            "media"=>geometry::media_matches(query,self.viewport),
            "supports"=>supports_matches(query),
            "container"=>query.find('(').is_some_and(|start|geometry::media_matches(&query[start..],self.viewport)),
            "layer"=>true,
            _=>false,
        }
    }
    fn add_inner(&mut self,css:&str,level:u8,base:&str){
        if level>=8||self.rules.len()>=4096{return}
        for item in syntax::stylesheet(css){
            match item{
                syntax::Item::Style{selector,body}=>self.add_style(&selector,&body,level,base),
                syntax::Item::At{name,prelude,body:Some(body)} if self.condition(&name,&prelude)=>self.add_inner(&body,level+1,base),
                _=>{}
            }
        }
    }
    fn add_style(&mut self,selector:&str,body:&str,level:u8,base:&str){
        if level>=8||self.rules.len()>=4096{return}
        let mut props=Vec::new();
        for item in syntax::body(body,true){
            match item{
                syntax::Item::Declaration(mut property)=>{
                    if props.len()>=160{continue}
                    if property.0.starts_with("background")||property.0.starts_with("--"){property.1=background::absolute_urls(&property.1,base);}
                    props.push(property);
                }
                other=>{
                    self.add_rules(selector,&props);props.clear();
                    match other{
                        syntax::Item::Style{selector:nested,body}=>{
                            let parent=format!(":is({selector})");
                            for child in split_top(&nested,',').into_iter().take(24){
                                let child=child.trim();
                                let combined=if child.contains('&'){child.replace('&',&parent)}else{format!("{parent} {child}")};
                                if combined.len()<=512{self.add_style(&combined,&body,level+1,base)}
                            }
                        }
                        syntax::Item::At{name,prelude,body:Some(body)} if self.condition(&name,&prelude)=>self.add_style(selector,&body,level+1,base),
                        _=>{}
                    }
                }
            }
        }
        self.add_rules(selector,&props);
    }
    fn add_rules(&mut self,selector:&str,props:&[(String,String,bool)]){
        if props.is_empty(){return}
        let mut parsed=Vec::new();
        // Invalid selector lists fail as a whole; :is()/:where() use Servo's
        // own forgiving parsing rules.
        for selector in split_top(selector,',').into_iter().take(24){
            let Some(rule)=Rule::new(selector.trim(),props)else{return};
            parsed.push(rule);
        }
        for rule in parsed{
            if self.rules.len()>=4096{return}
            self.index.entry(rule.selector.key.clone()).or_default().push(self.rules.len());
            self.rules.push(rule);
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
        let mut element_budget=MAX_SELECTOR_CHECKS_PER_ELEMENT;
        for idx in candidates {
            let rule = &self.rules[idx];
            if self.checks >= MAX_SELECTOR_CHECKS||element_budget==0 {
                break;
            }
            let limit=element_budget.min(MAX_SELECTOR_CHECKS-self.checks);
            let budget=std::cell::Cell::new(limit);
            let matched=rule.selector.matches(el,anc,&budget);
            let used=limit-budget.get();
            if used==0{break}
            element_budget-=used;
            self.checks+=used;
            if matched {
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
        s.author_background=best.keys().any(|key|matches!(key.as_str(),"background"|"background-color"|"background-image"));
        s.appearance_none=get("appearance").or_else(||get("-webkit-appearance")).is_some_and(|v|v=="none");
        s.author_border=best.keys().any(|key|key=="border"||key.starts_with("border-")&&!key.starts_with("border-radius"));
        if let Some(value)=get("box-shadow"){
            for shadow in split_top(value,',').into_iter().take(4){
                let tokens=css_words(shadow);
                if tokens.contains(&"inset"){continue}
                let lengths:Vec<_>=tokens.iter().filter_map(|part|parse(part).filter(|v|v.fraction==0.).map(|v|v.px)).collect();
                if lengths.len()>=2{
                    let c=tokens.iter().find_map(|part|color(part)).unwrap_or(current);
                    s.shadow=egui::epaint::Shadow{offset:[lengths[0].clamp(-127.,127.) as i8,lengths[1].clamp(-127.,127.) as i8],blur:lengths.get(2).copied().unwrap_or(0.).clamp(0.,255.) as u8,spread:lengths.get(3).copied().unwrap_or(0.).clamp(0.,255.) as u8,color:c};
                    break;
                }
            }
        }
        match get("display") {
            Some("none") => s.hidden = true,
            Some("flex" | "inline-flex") => { s.display = DisplayMode::Flex; s.block = Some(true); }
            Some("grid" | "inline-grid") => { s.display = DisplayMode::Grid; s.block = Some(true); }
            Some("block" | "list-item") => { s.display = DisplayMode::Flow; s.block = Some(true); }
            Some("inline" | "inline-block") => s.block = Some(false),
            _ => {}
        }
        if let Some(value)=get("list-style-type").or_else(||get("list-style")){s.list_marker_hidden=value.split_ascii_whitespace().any(|v|v=="none");}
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
            match v {
                "normal" | "initial" => s.white_space = WhiteSpace::Normal,
                "nowrap" => s.white_space = WhiteSpace::Nowrap,
                "pre" => s.white_space = WhiteSpace::Pre,
                "pre-wrap" => s.white_space = WhiteSpace::PreWrap,
                "pre-line" => s.white_space = WhiteSpace::PreLine,
                "break-spaces" => s.white_space = WhiteSpace::BreakSpaces,
                _ => {}
            }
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
            "center"=>1,"flex-end"|"end"|"self-end"=>2,"stretch"=>3,
            "flex-start"|"start"|"self-start"=>4,_=>0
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
        let template=get("grid-template");
        let columns=get("grid-template-columns").or_else(||template.and_then(|v|v.split_once('/').map(|(_,columns)|columns)));
        if let Some(v)=columns{s.grid_columns=grid_tracks(v,font,root,self.viewport);}
        let areas=get("grid-template-areas").or_else(||template.map(|v|v.split_once('/').map_or(v,|(rows,_)|rows)));
        if let Some(v)=areas{s.grid_areas=grid_areas(v);}
        s.grid_area=get("grid-area").and_then(|v|{
            let name=v.trim();
            (!name.is_empty()&&name.len()<=80&&name.chars().all(|c|c.is_alphanumeric()||matches!(c,'_'|'-'))&&name!="auto").then(||name.to_owned())
        });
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
        if let Some(value)=get("aspect-ratio"){
            let value=value.trim().strip_prefix("auto").unwrap_or(value).trim();
            let ratio=if let Some((width,height))=value.split_once('/'){
                width.trim().parse::<f32>().ok().zip(height.trim().parse::<f32>().ok()).map(|(w,h)|w/h)
            }else{value.parse::<f32>().ok()};
            s.aspect_ratio=ratio.filter(|r|r.is_finite()&&*r>=0.01&&*r<=100.);
        }
        s.object_fit=match get("object-fit"){Some("fill")=>Some(ObjectFit::Fill),Some("contain")=>Some(ObjectFit::Contain),Some("cover")=>Some(ObjectFit::Cover),Some("none")=>Some(ObjectFit::None),Some("scale-down")=>Some(ObjectFit::ScaleDown),_=>None};
        if let Some(value)=get("object-position"){
            let mut position=[0.5,0.5];let mut axis=0;
            for token in value.split_whitespace().take(2){match token{
                "left"=>{position[0]=0.;axis=1},"right"=>{position[0]=1.;axis=1},"top"=>{position[1]=0.},"bottom"=>{position[1]=1.},
                "center"=>{position[axis.min(1)]=0.5;axis+=1},
                _=>if let Some(percent)=token.strip_suffix('%').and_then(|v|v.parse::<f32>().ok()).filter(|v|v.is_finite()){position[axis.min(1)]=(percent/100.).clamp(0.,1.);axis+=1},
            }}s.object_position=Some(position);
        }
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
            let side_style=format!("{side_name}-style");
            for key in ["border-style",side_style.as_str()]{
                if let Some((score,_))=best.get(key)&&width_score.is_none_or(|old|*score>=old){
                    let values=css_words(get(key).unwrap_or(""));
                    let value=if key=="border-style"{match values.as_slice(){[a]=>*a,[a,b]=>[*a,*b,*a,*b][i],[a,b,c]=>[*a,*b,*c,*b][i],[a,b,c,d]=>[*a,*b,*c,*d][i],_=>""}}else{values.first().copied().unwrap_or("")};
                    if matches!(value,"none"|"hidden"){s.border_width[i]=0.;}
                }
            }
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
fn grid_areas(value:&str)->Vec<Vec<String>>{
    use cssparser::{Parser,Token};
    let mut parser=Parser::new(value);
    let mut rows=Vec::new();
    while let Ok(token)=parser.next(){
        if let Token::QuotedString(row)=token{
            let cells:Vec<_>=row.split_ascii_whitespace().take(12).map(|cell|if cell.chars().all(|c|c=='.'){String::new()}else{cell.to_owned()}).collect();
            if cells.is_empty()||rows.first().is_some_and(|old:&Vec<String>|old.len()!=cells.len()){return Vec::new()}
            rows.push(cells);
            if rows.len()>=64{break}
        }
    }
    rows
}
fn grid_tracks(template:&str,font:f32,root:f32,vp:Viewport)->Vec<GridTrack>{
    fn track(part:&str,font:f32,root:f32,vp:Viewport)->Option<GridTrack>{
        let length=|value:&str|geometry::length(value,font,root,vp);
        if matches!(part,"auto"|"min-content"|"max-content"){return Some(GridTrack::Auto)}
        if let Some(fr)=part.strip_suffix("fr").and_then(number){return Some(GridTrack::Fraction(fr.clamp(0.,100.)))}
        if let Some(inner)=part.strip_prefix("minmax(").and_then(|v|v.strip_suffix(')')){
            let (min,max)=inner.split_once(',')?;
            let min=if matches!(min.trim(),"auto"|"min-content"|"max-content"){Length::default()}else{length(min.trim())?};
            if let Some(fr)=max.trim().strip_suffix("fr").and_then(number){return Some(GridTrack::MinFraction(min,fr.clamp(0.,100.)))}
            return length(max.trim()).map(GridTrack::Fixed);
        }
        length(part).map(GridTrack::Fixed)
    }
    let mut result=Vec::new();
    for part in css_words(template).into_iter().take(12){
        if let Some((count,body))=part.strip_prefix("repeat(").and_then(|v|v.strip_suffix(')')).and_then(|v|v.split_once(',')){
            let tracks:Vec<_>=css_words(body).into_iter().filter_map(|v|track(v,font,root,vp)).take(12).collect();
            match count.trim(){
                "auto-fit"|"auto-fill"=>{
                    if let [GridTrack::MinFraction(min,fr)]=tracks.as_slice(){result.push(GridTrack::AutoRepeat(*min,*fr,count.trim()=="auto-fit"))}
                    else if let [GridTrack::Fixed(min)]=tracks.as_slice(){result.push(GridTrack::AutoRepeat(*min,0.,count.trim()=="auto-fit"))}
                }
                n=>if let Ok(count)=n.parse::<usize>(){for _ in 0..count.min(12){result.extend(tracks.iter().copied());if result.len()>=12{break}}}
            }
        }else if let Some(track)=track(part,font,root,vp){result.push(track)}
        if result.len()>=12{break}
    }
    result.truncate(12);
    result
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
    fn selector_budget_is_distributed_across_elements() {
        let mut css = String::from(".late{grid-area:footer}");
        for _ in 0..MAX_SELECTOR_CHECKS_PER_ELEMENT * 2 {
            css.push_str("*{color:red}");
        }
        let mut sheet = Sheet::default();
        sheet.add(&css);

        let early_doc = crate::html::parse("<div class='early'></div>");
        let early_html = element(&early_doc.children, "html").unwrap();
        let early_body = element(&early_html.children, "body").unwrap();
        let early = element(&early_body.children, "div").unwrap();
        let early_ancestors = [&early_doc, early_html, early_body];
        for _ in 0..6_000 {
            sheet.apply(early, &early_ancestors, &mut Style::default());
        }

        let late_doc = crate::html::parse("<div class='late'></div>");
        let late_html = element(&late_doc.children, "html").unwrap();
        let late_body = element(&late_html.children, "body").unwrap();
        let late = element(&late_body.children, "div").unwrap();
        let late_ancestors = [&late_doc, late_html, late_body];
        let mut late_style = Style::default();
        sheet.apply(late, &late_ancestors, &mut late_style);

        assert_eq!(late_style.grid_area.as_deref(), Some("footer"));
        assert!(sheet.checks < MAX_SELECTOR_CHECKS);
    }

    #[test]
    fn selector_budget_reaches_specific_rules_after_common_selectors() {
        let mut css = String::new();
        for _ in 0..48 {
            css.push_str("*{color:red}");
        }
        css.push_str("#late{display:none}");

        let mut sheet = Sheet::default();
        sheet.add(&css);
        let doc = crate::html::parse("<input id='late'>");
        let html = element(&doc.children, "html").unwrap();
        let body = element(&html.children, "body").unwrap();
        let input = element(&body.children, "input").unwrap();
        let ancestors = [&doc, html, body];
        let mut style = Style::default();

        sheet.apply(input, &ancestors, &mut style);

        assert!(style.hidden);
    }

    #[test]
    fn relational_selectors_and_nested_rules(){
        let doc=crate::html::parse("<main><div class='card'><p class='active'>one</p><span></span><p class='active'>two</p></div></main>");
        let html=element(&doc.children,"html").unwrap();
        let body=element(&html.children,"body").unwrap();
        let main=element(&body.children,"main").unwrap();
        let card=element(&main.children,"div").unwrap();
        let paragraphs:Vec<_>=card.children.iter().filter_map(|node|match node{Node::Element(e) if e.tag=="p"=>Some(e),_=>None}).collect();
        let ancestors=[&doc,html,body,main,card];
        let rule=Rule::new(".card:has(> span) > p:nth-child(2 of .active)",&[("color".into(),"blue".into(),false)]).unwrap();
        assert!(!rule.matches(paragraphs[0],&ancestors));
        assert!(rule.matches(paragraphs[1],&ancestors));
        let mut sheet=Sheet::default();
        sheet.add(".card { & > p { color: red; } } p, p::before { background-color: blue; }");
        let mut style=Style::default();
        sheet.apply(paragraphs[0],&ancestors,&mut style);
        assert_eq!(style.fg,color("red"));
        assert_eq!(style.bg,color("blue"));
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
