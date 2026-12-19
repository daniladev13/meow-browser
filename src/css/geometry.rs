//! CSS lengths and bounded box geometry, independent of the paint backend.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport { pub width:f32, pub height:f32 }
impl Default for Viewport {fn default()->Self{Self{width:1024.,height:720.}}}
impl Viewport {pub fn new(w:f32,h:f32)->Self {Self{width:w.clamp(1.,2560.).round(),height:h.clamp(1.,1600.).round()}}}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Length {pub px:f32,pub fraction:f32}
impl Length {
    pub fn resolve(self, reference:f32)->f32{(self.px+reference*self.fraction).clamp(-8192.,8192.)}
}
pub fn length(raw:&str,font:f32,root:f32,vp:Viewport)->Option<Length>{
    let raw=raw.trim();
    if let Some(calc)=raw.strip_prefix("calc(").and_then(|s|s.strip_suffix(')')){
        // A bounded linear sum, including mixed percentages and pixels.
        let mut words=calc.split_ascii_whitespace();
        let mut result=length_atom(words.next()?,font,root,vp)?;
        for _ in 0..12 {
            let Some(op)=words.next() else{return Some(result)};
            let sign=match op{"+"=>1.,"-"=>-1.,_=>return None};
            let rhs=length_atom(words.next()?,font,root,vp)?;
            result.px+=sign*rhs.px;result.fraction+=sign*rhs.fraction;
        }
        return None
    }
    for (name, clamp) in [("min(",false),("max(",false),("clamp(",true)] {
        if let Some(inner)=raw.strip_prefix(name).and_then(|s|s.strip_suffix(')')) {
            let parts=super::split_top(inner,',');
            if parts.len()>12 || (clamp && parts.len()!=3) { return None; }
            let terms:Vec<_>=parts.iter().map(|part|length(part,font,root,vp)).collect::<Option<_>>()?;
            let first=*terms.first()?;
            // Linear expressions with an equal percentage coefficient can be
            // compared before the containing block is known.
            if terms.iter().any(|v|v.fraction!=first.fraction) { return None; }
            let px=if clamp { terms[1].px.min(terms[2].px).max(terms[0].px) }
                else if name=="min(" { terms.iter().map(|v|v.px).fold(first.px,f32::min) }
                else { terms.iter().map(|v|v.px).fold(first.px,f32::max) };
            return Some(Length{px,fraction:first.fraction});
        }
    }
    length_atom(raw,font,root,vp)
}
fn length_atom(raw:&str,font:f32,root:f32,vp:Viewport)->Option<Length>{
    let parse=|n:&str|n.parse::<f32>().ok().filter(|v|v.is_finite()).map(|v|v.clamp(-8192.,8192.));
    if let Some(n)=raw.strip_suffix('%'){return Some(Length{px:0.,fraction:parse(n)?/100.})}
    for (suffix,multiplier) in [("rem",root),("px",1.),("em",font),("vw",vp.width/100.),("vh",vp.height/100.),("vmin",vp.width.min(vp.height)/100.),("vmax",vp.width.max(vp.height)/100.),("ch",font*0.5),("pt",4./3.)]{
        if let Some(n)=raw.strip_suffix(suffix){return Some(Length{px:(parse(n)?*multiplier).clamp(-8192.,8192.),fraction:0.})}
    }
    (parse(raw)?==0.).then_some(Length::default())
}
#[derive(Clone,Copy,Debug,Default,PartialEq)]
pub struct BoxModel {
    pub width:Option<Length>,pub min_width:Option<Length>,pub max_width:Option<Length>,
    pub height:Option<Length>,pub min_height:Option<Length>,pub max_height:Option<Length>,
    // Top/right/bottom/left.
    pub padding:[Option<Length>;4],pub margin:[Option<Length>;4],pub auto_margin:[bool;4],
    pub border_box:bool,
}
impl BoxModel {pub fn has_geometry(&self)->bool{
    self.width.is_some()||self.min_width.is_some()||self.max_width.is_some()||self.height.is_some()||self.min_height.is_some()||self.max_height.is_some()||self.padding.iter().any(Option::is_some)||self.margin.iter().any(Option::is_some)||self.auto_margin.iter().any(|v|*v)
}}
#[derive(Clone,Copy,Debug)]
pub struct BoxMetrics {pub content_width:f32,pub min_height:f32,pub fixed_height:Option<f32>,pub padding:[f32;4],pub margin:[f32;4],pub border:[f32;4]}
pub fn box_metrics(style:&super::Style,available:f32)->BoxMetrics {
    let b=&style.box_model;let available=available.max(1.);
    let mut padding=[0.;4];let mut margin=[0.;4];
    let border=style.border_width.map(|v|v.clamp(0.,32.));
    for i in 0..4 {
        padding[i]=b.padding[i].map(|v|v.resolve(available)).unwrap_or(style.padding).clamp(0.,4096.);
        margin[i]=if b.auto_margin[i]{0.}else{b.margin[i].map(|v|v.resolve(available)).unwrap_or(style.margin).clamp(-4096.,4096.)};
    }
    let pad=padding[1]+padding[3];
    let border_x=border[1]+border[3];
    let room=(available-margin[1]-margin[3]-pad-border_x).max(1.);
    let adjustment=if b.border_box{pad+border_x}else{0.};
    let mut width=b.width.map(|v|v.resolve(available)-adjustment).or(style.width).unwrap_or(room);
    if let Some(max)=b.max_width{width=width.min(max.resolve(available)-adjustment)}
    if let Some(min)=b.min_width{width=width.max(min.resolve(available)-adjustment)}
    width=width.clamp(1.,room);
    let excess=(available-width-pad-border_x-margin[1]-margin[3]).max(0.);
    let auto_count=u8::from(b.auto_margin[1])+u8::from(b.auto_margin[3]);
    if auto_count>0{for i in [1,3]{if b.auto_margin[i]{margin[i]=excess/f32::from(auto_count)}}}
    // Percent heights need a definite containing height: leave unsupported percentages auto.
    let height=|v:Length|if v.fraction==0.{Some(v.px)}else{None};
    let hpad=if b.border_box{padding[0]+padding[2]+border[0]+border[2]}else{0.};
    let declared_height=b.height.and_then(height);
    let mut h=declared_height.unwrap_or(0.);
    if let Some(max)=b.max_height.and_then(height){h=h.min(max)}
    if let Some(min)=b.min_height.and_then(height){h=h.max(min)}
    let content_height=(h-hpad).clamp(0.,4096.);
    BoxMetrics{content_width:width,min_height:content_height,fixed_height:declared_height.map(|_|content_height),padding,margin,border}
}
/// Supported screen media queries; unsupported conditions are not applied.
pub fn media_matches(query:&str,vp:Viewport)->bool{
    let query=query.trim().to_ascii_lowercase();
    if query.is_empty(){return true}
    super::split_top(&query,',').into_iter().any(|q|{
        let mut q=q.trim();let mut negate=false;
        if let Some(v)=q.strip_prefix("not "){negate=true;q=v.trim()}
        if let Some(v)=q.strip_prefix("only "){q=v.trim()}
        let mut result=true;
        for part in q.split(" and "){
            let part=part.trim();
            let current=match part {
                "screen"|"all"=>Some(true),"print"|"speech"=>Some(false),
                _=>media_feature(part,vp)
            };
            let Some(current)=current else{return false};
            result &= current;
        }
        if negate{!result}else{result}
    })
}
fn media_feature(part:&str,vp:Viewport)->Option<bool>{
    let inner=part.strip_prefix('(')?.strip_suffix(')')?.trim();
    if let Some((key,val))=inner.split_once(':'){
        let key=key.trim();let val=val.trim();
        if key=="prefers-color-scheme"{return match val{"light"=>Some(true),"dark"=>Some(false),_=>None}}
        if key=="prefers-reduced-motion"{return match val{"no-preference"=>Some(true),"reduce"=>Some(false),_=>None}}
        if key=="hover"{return match val{"hover"=>Some(true),"none"=>Some(false),_=>None}}
        if key=="pointer"{return match val{"fine"=>Some(true),"coarse"|"none"=>Some(false),_=>None}}
        if key=="orientation"{return match val{"landscape"=>Some(vp.width>vp.height),"portrait"=>Some(vp.height>=vp.width),_=>None}}
        let (op,axis)=if let Some(axis)=key.strip_prefix("min-"){(">=",axis)}else if let Some(axis)=key.strip_prefix("max-"){("<=",axis)}else{("=",key)};
        return compare(axis,op,val,vp)
    }
    for op in [">=","<=",">","<","="]{
        if let Some((a,b))=inner.split_once(op){
            if matches!(a.trim(),"width"|"height"){return compare(a.trim(),op,b.trim(),vp)}
            if matches!(b.trim(),"width"|"height"){
                let inverted=match op{">="=>"<=","<="=>">=",">"=>"<","<"=>">",v=>v};
                return compare(b.trim(),inverted,a.trim(),vp)
            }
        }
    }
    None
}
fn compare(axis:&str,op:&str,value:&str,vp:Viewport)->Option<bool>{
    let actual=match axis{"width"=>vp.width,"height"=>vp.height,_=>return None};
    let value=length(value,16.,16.,vp)?;
    if value.fraction!=0.{return None}
    Some(match op{">="=>actual>=value.px,"<="=>actual<=value.px,">"=>actual>value.px,"<"=>actual<value.px,"="=>(actual-value.px).abs()<0.01,_=>false})
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn modern_lengths_and_page_padding() {
        let viewport=Viewport::new(1280.,800.);
        assert_eq!(length("clamp(20px, 25vh, 240px)",16.,16.,viewport).unwrap().px,200.);
        let mut style=super::super::Style::default();
        style.box_model.padding[0]=length("25vh",16.,16.,viewport);
        style.box_model.margin[0]=length("-2.75em",16.,16.,viewport);
        let result=box_metrics(&style,1280.);
        assert_eq!(result.padding[0],200.);
        assert_eq!(result.margin[0],-44.);
        assert!(media_matches("(prefers-color-scheme: light)",viewport));
        assert!(!media_matches("(prefers-color-scheme: dark)",viewport));
    }
}
