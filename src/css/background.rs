//! Bounded CSS background layers, including gradients and passive image URLs.
use super::{Length, Viewport, color, css_words, length, split_top};
use egui::Color32;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Size {
    Auto,
    Cover,
    Contain,
    Dimensions(Option<Length>, Option<Length>),
}
#[derive(Clone, Debug)]
pub enum Image {
    Url(String),
    Linear { angle: f32, stops: Vec<(f32, Color32)> },
    Radial { center: [f32; 2], stops: Vec<(f32, Color32)> },
}
#[derive(Clone, Debug)]
pub struct Layer {
    pub image: Image,
    pub size: Size,
    pub position: [Length; 2],
    pub repeat: [bool; 2],
    pub fixed: bool,
}

fn url_value(value: &str) -> Option<&str> {
    let value=value.trim();
    if !value.get(..4)?.eq_ignore_ascii_case("url(") || !value.ends_with(')') { return None; }
    Some(value[4..value.len()-1].trim().trim_matches(['\'', '"']))
}

/// Resolve only actual URL function tokens, preserving the case of file names.
pub fn absolute_urls(value: &str, base: &str) -> String {
    let mut output=String::with_capacity(value.len());
    let lower=value.to_ascii_lowercase();
    let mut offset=0;
    while let Some(next)=lower[offset..].find("url(") {
        let start=offset+next;
        output.push_str(&value[offset..start]);
        let tail=&value[start+4..];
        let mut quote=None;let mut escaped=false;let mut end=None;
        for (index,c) in tail.char_indices(){
            if escaped{escaped=false;continue}
            if c=='\\'{escaped=true;continue}
            if let Some(q)=quote{if c==q{quote=None}continue}
            if matches!(c,'\''|'"'){quote=Some(c);continue}
            if c==')'{end=Some(index);break}
        }
        let Some(end)=end else{output.push_str(&value[start..]);return output};
        let raw=tail[..end].trim().trim_matches(['\'', '"']);
        if let Some(resolved)=crate::net::resolve_image(base,raw).filter(|u|!u.contains('"')){
            output.push_str("url(\"");output.push_str(&resolved);output.push_str("\")");
        }else{
            output.push_str("url(");output.push_str(&tail[..=end]);
        }
        offset=start+4+end+1;
    }
    output.push_str(&value[offset..]);output
}
fn repeat(value:&str)->Option<[bool;2]>{
    match value {
        "repeat"=>Some([true,true]),"no-repeat"=>Some([false,false]),
        "repeat-x"=>Some([true,false]),"repeat-y"=>Some([false,true]),
        "repeat no-repeat"=>Some([true,false]),"no-repeat repeat"=>Some([false,true]),
        "repeat repeat"=>Some([true,true]),"no-repeat no-repeat"=>Some([false,false]),
        _=>None,
    }
}
fn pos_value(value:&str,font:f32,root:f32,vp:Viewport)->Option<Length>{
    let fraction=match value{"left"|"top"=>0.,"center"=>0.5,"right"|"bottom"=>1.,_=>return length(value,font,root,vp)};
    Some(Length{px:0.,fraction})
}
fn position(value:&str,font:f32,root:f32,vp:Viewport)->[Length;2]{
    let words=css_words(value);
    let center=Length{px:0.,fraction:0.5};
    match words.as_slice(){
        [a] if matches!(*a,"top"|"bottom")=>[center,pos_value(a,font,root,vp).unwrap_or(center)],
        [a]=>[pos_value(a,font,root,vp).unwrap_or_default(),center],
        [a,b] if matches!(*a,"top"|"bottom")||matches!(*b,"left"|"right")=>[
            pos_value(b,font,root,vp).unwrap_or_default(),pos_value(a,font,root,vp).unwrap_or_default()],
        [a,b,..]=>[pos_value(a,font,root,vp).unwrap_or_default(),pos_value(b,font,root,vp).unwrap_or_default()],
        _=>[Length::default();2],
    }
}
fn size(value:&str,font:f32,root:f32,vp:Viewport)->Size{
    match value.trim(){
        "cover"=>Size::Cover,"contain"=>Size::Contain,"auto"=>Size::Auto,
        value=>{
            let words=css_words(value);
            Size::Dimensions(words.first().and_then(|v|length(v,font,root,vp)),words.get(1).and_then(|v|length(v,font,root,vp)))
        }
    }
}
fn angle(value:&str)->Option<f32>{
    let value=value.trim().to_ascii_lowercase();
    if let Some(direction)=value.strip_prefix("to "){
        let x=f32::from(direction.contains("right"))-f32::from(direction.contains("left"));
        let y=f32::from(direction.contains("bottom"))-f32::from(direction.contains("top"));
        if x==0.&&y==0.{return None}
        return Some(x.atan2(-y).to_degrees());
    }
    for (suffix,scale) in [("deg",1.),("turn",360.),("rad",180./std::f32::consts::PI),("grad",0.9)]{
        if let Some(number)=value.strip_suffix(suffix){return number.trim().parse::<f32>().ok().filter(|v|v.is_finite()).map(|v|v*scale)}
    }
    None
}
fn gradient_stops(parts:&[&str],current:Color32)->Option<Vec<(f32,Color32)>>{
    let mut stops:Vec<(Option<f32>,Color32)>=Vec::new();
    for part in parts.iter().take(16){
        let words=css_words(part);
        let token=words.first()?;
        let c=if token.eq_ignore_ascii_case("currentColor"){current}else{color(token)?};
        let locations:Vec<_>=words.iter().skip(1).filter_map(|v|v.strip_suffix('%')?.parse::<f32>().ok().filter(|v|v.is_finite()).map(|n|n/100.)).collect();
        if locations.is_empty(){stops.push((None,c))}else{for location in locations{stops.push((Some(location),c))}}
    }
    if stops.len()<2{return None}
    stops[0].0=Some(stops[0].0.unwrap_or(0.));
    let last=stops.len()-1;stops[last].0=Some(stops[last].0.unwrap_or(1.));
    let mut anchor=0;
    while anchor<last{
        let next=(anchor+1..=last).find(|&i|stops[i].0.is_some())?;
        let begin=stops[anchor].0?;let end=stops[next].0?.max(begin);
        stops[next].0=Some(end);
        for i in anchor+1..next{stops[i].0=Some(begin+(end-begin)*(i-anchor) as f32/(next-anchor) as f32);}
        anchor=next;
    }
    Some(stops.into_iter().map(|(offset,c)|(offset.unwrap_or(0.),c)).collect())
}
fn image(value:&str,current:Color32)->Option<Image>{
    let value=value.trim();
    if let Some(url)=url_value(value){
        if url.starts_with("https://")||url.starts_with("http://")||url.starts_with("data:image/"){return Some(Image::Url(url.into()))}
        return None;
    }
    let lower=value.to_ascii_lowercase();
    if lower.starts_with("linear-gradient(")&&value.ends_with(')'){
        let parts=split_top(&value[16..value.len()-1],',');
        let direction=angle(parts.first().copied()?);
        return Some(Image::Linear{angle:direction.unwrap_or(180.),stops:gradient_stops(if direction.is_some(){&parts[1..]}else{&parts},current)?})
    }
    if lower.starts_with("radial-gradient(")&&value.ends_with(')'){
        let parts=split_top(&value[16..value.len()-1],',');
        let first=parts.first()?.trim();
        let has_shape=first.starts_with("circle")||first.starts_with("ellipse")||first.starts_with("at ")||first.contains(" at ")||first.contains("corner")||first.contains("side");
        let mut center=[0.5,0.5];
        if let Some((_,tail))=first.split_once("at "){
            let words=css_words(tail);
            for (i,token) in words.iter().take(2).enumerate(){
                if let Some(percent)=token.strip_suffix('%').and_then(|n|n.parse::<f32>().ok()).filter(|v|v.is_finite()){center[i]=percent.clamp(-200.,300.)/100.}
                else {center[i]=match *token{"left"|"top"=>0.,"right"|"bottom"=>1.,_=>0.5};}
            }
        }
        return Some(Image::Radial{center,stops:gradient_stops(if has_shape{&parts[1..]}else{&parts},current)?})
    }
    None
}
fn layer(image:Image)->Layer{
    Layer{image,size:Size::Auto,position:[Length::default();2],repeat:[true,true],fixed:false}
}
pub struct Description{
    pub color:Option<Color32>,
    pub layers:Vec<Layer>,
}
pub fn parse(shorthand:Option<&str>,images:Option<&str>,sizes:Option<&str>,positions:Option<&str>,
    repeats:Option<&str>,attachments:Option<&str>,current:Color32,font:f32,root:f32,vp:Viewport)->Description{
    let mut background=Description{color:None,layers:Vec::new()};
    if let Some(value)=shorthand{
        for part in split_top(value,',').into_iter().take(4){
            let slash=split_top(part,'/');
            let mut tokens=css_words(slash[0]);let mut after=slash.get(1).map(|p|css_words(p)).unwrap_or_default();
            let mut horizontal=Vec::new();let mut size_words=Vec::new();let mut result=None;
            let mut repetitions=None;let mut fixed=false;
            for token in tokens.drain(..){
                if let Some(img)=image(token,current){result=Some(layer(img))}
                else if let Some(c)=if token.eq_ignore_ascii_case("currentColor"){Some(current)}else{color(token)}{background.color=Some(c)}
                else if let Some(r)=repeat(token){repetitions=Some(r)}
                else if token=="fixed"{fixed=true}
                else if pos_value(token,font,root,vp).is_some(){horizontal.push(token);}
            }
            for token in after.drain(..){
                if let Some(img)=image(token,current){result=Some(layer(img))}
                else if let Some(r)=repeat(token){repetitions=Some(r)}
                else if token=="fixed"{fixed=true}
                else if let Some(c)=color(token){background.color=Some(c)}
                else if size_words.len()<2{size_words.push(token);}
            }
            if let Some(mut item)=result{
                if !horizontal.is_empty(){item.position=position(&horizontal.join(" "),font,root,vp);}
                if !size_words.is_empty(){item.size=size(&size_words.join(" "),font,root,vp);}
                if let Some(r)=repetitions{item.repeat=r;}
                item.fixed=fixed;background.layers.push(item);
            }
        }
    }
    if let Some(value)=images{
        background.layers=split_top(value,',').into_iter().take(4).filter_map(|part|image(part,current).map(layer)).collect();
    }
    let properties=[sizes,positions,repeats,attachments].map(|v|v.map(|v|split_top(v,',')));
    for (index,item) in background.layers.iter_mut().enumerate(){
        for (kind,values) in properties.iter().enumerate(){
            if let Some(values)=values{if let Some(value)=values.get(index%values.len().max(1)){
                match kind{
                    0=>item.size=size(value,font,root,vp),
                    1=>item.position=position(value,font,root,vp),
                    2=>if let Some(r)=repeat(value.trim()){item.repeat=r},
                    _=>item.fixed=value.trim()=="fixed",
                }
            }}
        }
    }
    background
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shorthand_image_after_size_keeps_url_and_size(){
        let background=parse(Some(r#"no-repeat center/auto 36px url("https://example.org/logo.svg"),linear-gradient(transparent,transparent)"#),None,None,None,None,None,Color32::BLACK,16.,16.,Viewport::default());
        assert_eq!(background.layers.len(),2);
        assert!(matches!(&background.layers[0].image,Image::Url(url) if url=="https://example.org/logo.svg"));
        assert!(matches!(background.layers[0].size,Size::Dimensions(None,Some(value)) if value.px==36.));
    }
    #[test]
    fn layers_and_relative_urls_keep_their_values(){
        let css=absolute_urls("url(../Logo.SVG) center / contain no-repeat #fff","https://example.org/css/style.css");
        let bg=parse(Some(&css),None,None,None,None,None,Color32::BLACK,16.,16.,Viewport::default());
        assert_eq!(bg.color,Some(Color32::WHITE));
        assert!(matches!(&bg.layers[0].image,Image::Url(url) if url=="https://example.org/Logo.SVG"));
        assert_eq!(bg.layers[0].size,Size::Contain);
        assert_eq!(bg.layers[0].repeat,[false,false]);
    }
    #[test]
    fn modern_gradient_colors(){
        let bg=parse(None,Some("linear-gradient(90deg, rgba(255, 0, 0, .5), hsl(240 100% 50%))"),None,None,None,None,Color32::BLACK,16.,16.,Viewport::default());
        assert!(matches!(&bg.layers[0].image,Image::Linear{angle,stops} if *angle==90.&&stops.len()==2&&stops[0].1.a()==128));
    }
}
