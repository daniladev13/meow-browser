//! HTML → computed styles → retained tree of flow boxes.
use super::*;
use crate::{
    adblock,
    css::Sheet,
    html::{self, Element, Node},
    net,
};

fn svg_number(el:&Element,name:&str,default:f32)->f32{
    el.attr(name).and_then(|v|v.trim().strip_suffix("px").unwrap_or(v.trim()).parse::<f32>().ok())
        .filter(|v|v.is_finite()).map(|v|v.clamp(-8192.,8192.)).unwrap_or(default)
}
fn svg_color(el:&Element,name:&str,inherited:Option<egui::Color32>,current_color:egui::Color32)->Option<egui::Color32>{
    match el.attr(name) {
        Some(v) if v.eq_ignore_ascii_case("none")=>None,
        Some(v) if v.eq_ignore_ascii_case("currentcolor")=>Some(current_color),
        Some(v)=>crate::css::color(&v.to_ascii_lowercase()),
        None=>inherited,
    }
}
#[derive(Copy,Clone)]
enum SvgPathToken{Command(char),Number(f32)}
fn svg_path_tokens(data:&str)->Vec<SvgPathToken>{
    let bytes=data.as_bytes();let mut i=0;let mut out=Vec::new();
    while i<bytes.len()&&out.len()<4096{
        let c=bytes[i] as char;
        if c.is_ascii_whitespace()||c==','{i+=1;continue}
        if c.is_ascii_alphabetic(){out.push(SvgPathToken::Command(c));i+=1;continue}
        let start=i;
        if matches!(bytes[i],b'+'|b'-'){i+=1;}
        while i<bytes.len()&&bytes[i].is_ascii_digit(){i+=1;}
        if i<bytes.len()&&bytes[i]==b'.'{i+=1;while i<bytes.len()&&bytes[i].is_ascii_digit(){i+=1;}}
        if i<bytes.len()&&matches!(bytes[i],b'e'|b'E'){
            let exponent=i;i+=1;if i<bytes.len()&&matches!(bytes[i],b'+'|b'-'){i+=1;}
            let digits=i;while i<bytes.len()&&bytes[i].is_ascii_digit(){i+=1;}
            if digits==i{i=exponent;}
        }
        if start==i{return Vec::new()}
        let Ok(value)=data[start..i].parse::<f32>() else{return Vec::new()};
        if !value.is_finite(){return Vec::new()}
        out.push(SvgPathToken::Number(value.clamp(-8192.,8192.)));
    }
    out
}
fn svg_path_subpaths(data:&str)->Vec<(Vec<[f32;2]>,bool)>{
    let tokens=svg_path_tokens(data);let mut paths=Vec::new();let mut points=Vec::new();
    let(mut index,mut command,mut current,mut start)=(0usize,None,[0f32;2],[0f32;2]);
    let mut quadratic_control=None;let mut cubic_control=None;
    let flush=|points:&mut Vec<[f32;2]>,paths:&mut Vec<(Vec<[f32;2]>,bool)>,closed:bool|{
        if points.len()>=2&&paths.len()<32{paths.push((std::mem::take(points),closed))}else{points.clear()}
    };
    while index<tokens.len()&&paths.len()<32{
        if let SvgPathToken::Command(next)=tokens[index]{
            command=Some(next);index+=1;
            if matches!(next,'Z'|'z'){
                if points.len()>=3{if points.first()!=points.last(){points.push(start)}flush(&mut points,&mut paths,true)}
                current=start;quadratic_control=None;cubic_control=None;command=None;continue;
            }
            if !matches!(next,'M'|'m'|'L'|'l'|'H'|'h'|'V'|'v'|'Q'|'q'|'T'|'t'|'C'|'c'|'S'|'s'|'A'|'a'){
                command=None;continue;
            }
        }
        let Some(cmd)=command else{index+=1;continue};
        let relative=cmd.is_ascii_lowercase();let upper=cmd.to_ascii_uppercase();
        let number=|tokens:&[SvgPathToken],index:&mut usize|->Option<f32>{
            match tokens.get(*index){Some(SvgPathToken::Number(v))=>{*index+=1;Some(*v)},_=>None}
        };
        let old=current;
        match upper{
            'M'|'L'=>{
                let Some(x)=number(&tokens,&mut index)else{command=None;continue};
                let Some(y)=number(&tokens,&mut index)else{command=None;continue};
                current=if relative{[old[0]+x,old[1]+y]}else{[x,y]};
                if upper=='M'{
                    if !points.is_empty(){flush(&mut points,&mut paths,false)}
                    start=current;points.push(current);command=Some(if relative{'l'}else{'L'});
                }else if points.len()<256{points.push(current)}
                quadratic_control=None;cubic_control=None;
            }
            'H'=>{
                let Some(x)=number(&tokens,&mut index)else{command=None;continue};
                current[0]=if relative{old[0]+x}else{x};if points.len()<256{points.push(current)}
                quadratic_control=None;cubic_control=None;
            }
            'V'=>{
                let Some(y)=number(&tokens,&mut index)else{command=None;continue};
                current[1]=if relative{old[1]+y}else{y};if points.len()<256{points.push(current)}
                quadratic_control=None;cubic_control=None;
            }
            'Q'|'T'=>{
                let control=if upper=='Q'{
                    let(Some(x),Some(y))=(number(&tokens,&mut index),number(&tokens,&mut index))else{command=None;continue};
                    if relative{[old[0]+x,old[1]+y]}else{[x,y]}
                }else{quadratic_control.map(|p:[f32;2]|[2.*old[0]-p[0],2.*old[1]-p[1]]).unwrap_or(old)};
                let(Some(x),Some(y))=(number(&tokens,&mut index),number(&tokens,&mut index))else{command=None;continue};
                let end=if relative{[old[0]+x,old[1]+y]}else{[x,y]};
                if points.is_empty(){points.push(old)}
                for step in 1..=6{if points.len()>=256{break}let t=step as f32/6.;let u=1.-t;points.push([u*u*old[0]+2.*u*t*control[0]+t*t*end[0],u*u*old[1]+2.*u*t*control[1]+t*t*end[1]])}
                current=end;quadratic_control=Some(control);cubic_control=None;
            }
            'C'|'S'=>{
                let first=if upper=='C'{
                    let(Some(x),Some(y))=(number(&tokens,&mut index),number(&tokens,&mut index))else{command=None;continue};
                    if relative{[old[0]+x,old[1]+y]}else{[x,y]}
                }else{cubic_control.map(|p:[f32;2]|[2.*old[0]-p[0],2.*old[1]-p[1]]).unwrap_or(old)};
                let(second,end)=if upper=='C'{
                    let(Some(x1),Some(y1),Some(x),Some(y))=(number(&tokens,&mut index),number(&tokens,&mut index),number(&tokens,&mut index),number(&tokens,&mut index))else{command=None;continue};
                    (if relative{[old[0]+x1,old[1]+y1]}else{[x1,y1]},if relative{[old[0]+x,old[1]+y]}else{[x,y]})
                }else{
                    let(Some(x),Some(y),Some(ex),Some(ey))=(number(&tokens,&mut index),number(&tokens,&mut index),number(&tokens,&mut index),number(&tokens,&mut index))else{command=None;continue};
                    (if relative{[old[0]+x,old[1]+y]}else{[x,y]},if relative{[old[0]+ex,old[1]+ey]}else{[ex,ey]})
                };
                if points.is_empty(){points.push(old)}
                for step in 1..=8{if points.len()>=256{break}let t=step as f32/8.;let u=1.-t;points.push([u*u*u*old[0]+3.*u*u*t*first[0]+3.*u*t*t*second[0]+t*t*t*end[0],u*u*u*old[1]+3.*u*u*t*first[1]+3.*u*t*t*second[1]+t*t*t*end[1]])}
                current=end;cubic_control=Some(second);quadratic_control=None;
            }
            'A'=>{
                // Arc flags and rotation are retained as bounded numeric arguments;
                // the current renderer approximates the arc by its endpoint chord.
                let(Some(_rx),Some(_ry),Some(_rotation),Some(_large),Some(_sweep),Some(x),Some(y))=(number(&tokens,&mut index),number(&tokens,&mut index),number(&tokens,&mut index),number(&tokens,&mut index),number(&tokens,&mut index),number(&tokens,&mut index),number(&tokens,&mut index))else{command=None;continue};
                current=if relative{[old[0]+x,old[1]+y]}else{[x,y]};if points.len()<256{points.push(current)}
                quadratic_control=None;cubic_control=None;
            }
            _=>{command=None;}
        }
    }
    if !points.is_empty(){flush(&mut points,&mut paths,false)}
    paths
}
fn svg_triangulate(points:&[[f32;2]])->Vec<Vec<[f32;2]>>{
    if points.len()<3||points.len()>256{return Vec::new()}
    let area:f32=(0..points.len()).map(|i|{
        let a=points[i];let b=points[(i+1)%points.len()];a[0]*b[1]-b[0]*a[1]
    }).sum();
    if area.abs()<0.001{return Vec::new()}
    let orientation=if area>0.{1.}else{-1.};
    let mut indices:Vec<usize>=(0..points.len()).collect();let mut triangles=Vec::new();
    let inside=|p:[f32;2],a:[f32;2],b:[f32;2],c:[f32;2]|{
        let cross=|u:[f32;2],v:[f32;2],w:[f32;2]|(v[0]-u[0])*(w[1]-u[1])-(v[1]-u[1])*(w[0]-u[0]);
        let x=cross(a,b,p)*orientation;let y=cross(b,c,p)*orientation;let z=cross(c,a,p)*orientation;
        x>=-0.001&&y>=-0.001&&z>=-0.001
    };
    let cross=|a:[f32;2],b:[f32;2],c:[f32;2]|(b[0]-a[0])*(c[1]-b[1])-(b[1]-a[1])*(c[0]-b[0]);
    let mut attempts=0;
    while indices.len()>3&&attempts<points.len()*points.len(){
        let mut ear=None;
        for i in 0..indices.len(){
            let a=points[indices[(i+indices.len()-1)%indices.len()]];let b=points[indices[i]];let c=points[indices[(i+1)%indices.len()]];
            if cross(a,b,c)*orientation<=0.001{continue}
            if indices.iter().any(|&j|j!=indices[(i+indices.len()-1)%indices.len()]&&j!=indices[i]&&j!=indices[(i+1)%indices.len()]&&inside(points[j],a,b,c)){continue}
            ear=Some((i,vec![a,b,c]));break;
        }
        if let Some((i,triangle))=ear{triangles.push(triangle);indices.remove(i);}else{return Vec::new()}
        attempts+=1;
    }
    if indices.len()==3{triangles.push(indices.iter().map(|&i|points[i]).collect())}
    triangles
}
fn svg_add_path(el:&Element,fill:Option<egui::Color32>,stroke:Option<egui::Color32>,stroke_width:f32,shapes:&mut Vec<SvgShape>){
    let Some(data)=el.attr("d").filter(|v|v.len()<=16*1024)else{return};
    for (mut points,closed) in svg_path_subpaths(data){
        if points.len()<2{continue}
        // SVG fills implicitly close open subpaths. The outline keeps its authored closure.
        if let Some(color)=fill{
            if points.len()>=3{
                if points.first()!=points.last(){points.push(points[0])}
                let polygon=&points[..points.len()-1];
                for triangle in svg_triangulate(polygon){
                    if shapes.len()>=512{return}
                    shapes.push(SvgShape::Polygon{points:triangle,fill:Some(color),stroke:None,stroke_width,closed:true});
                }
            }
        }
        if let Some(color)=stroke{
            if shapes.len()<512{shapes.push(SvgShape::Polygon{points,fill:None,stroke:Some(color),stroke_width,closed})}
        }
    }
}
fn parse_svg(root:&Element,current_color:egui::Color32)->SvgImage{
    let view_box=root.attr("viewbox").and_then(|v|{
        let nums:Vec<f32>=v.split(|c:char|c.is_ascii_whitespace()||c==',').filter(|v|!v.is_empty())
            .filter_map(|v|v.parse::<f32>().ok()).take(4).collect();
        (nums.len()==4&&nums.iter().all(|v|v.is_finite())&&nums[2]>0.&&nums[3]>0.)
            .then(||[nums[0],nums[1],nums[2].clamp(1.,8192.),nums[3].clamp(1.,8192.)])
    }).unwrap_or([0.,0.,svg_number(root,"width",300.).clamp(1.,4096.),svg_number(root,"height",150.).clamp(1.,4096.)]);
    let width=svg_number(root,"width",view_box[2]).clamp(1.,4096.);
    let height=svg_number(root,"height",view_box[3]).clamp(1.,4096.);
    let mut shapes=Vec::new();
    fn walk(el:&Element,fill:Option<egui::Color32>,stroke:Option<egui::Color32>,current_color:egui::Color32,shapes:&mut Vec<SvgShape>,depth:u8){
        if depth>16||shapes.len()>=512||matches!(el.tag.as_str(),"script"|"foreignobject"|"use"|"image"|"text"|"style") {return}
        let fill=svg_color(el,"fill",fill,current_color);
        let stroke=svg_color(el,"stroke",stroke,current_color);
        let stroke_width=svg_number(el,"stroke-width",1.).clamp(0.,32.);
        let n=|name,default|svg_number(el,name,default);
        match el.tag.as_str(){
            "rect"=>{let w=n("width",0.);let h=n("height",0.);if w>0.&&h>0.{shapes.push(SvgShape::Rect{x:n("x",0.),y:n("y",0.),width:w,height:h,fill,stroke,stroke_width});}}
            "circle"=>{let r=n("r",0.);if r>0.{shapes.push(SvgShape::Circle{x:n("cx",0.),y:n("cy",0.),radius:r,fill,stroke,stroke_width});}}
            "line"=>if let Some(c)=stroke{shapes.push(SvgShape::Line{x1:n("x1",0.),y1:n("y1",0.),x2:n("x2",0.),y2:n("y2",0.),stroke:c,stroke_width});},
            "polygon"|"polyline"=>{
                if let Some(raw)=el.attr("points"){
                    let points:Vec<[f32;2]>=raw.split(|c:char|c.is_ascii_whitespace()||c==',').filter(|v|!v.is_empty())
                        .filter_map(|v|v.parse::<f32>().ok()).take(512).collect::<Vec<_>>().chunks_exact(2)
                        .map(|pair|[pair[0].clamp(-8192.,8192.),pair[1].clamp(-8192.,8192.)]).collect();
                    let closed=el.tag=="polygon";
                    if points.len()>=(if closed{3}else{2}){
                        if closed {
                            if let Some(color)=fill {
                                for triangle in svg_triangulate(&points) {
                                    if shapes.len()>=512{break}
                                    shapes.push(SvgShape::Polygon{points:triangle,fill:Some(color),stroke:None,stroke_width,closed:true});
                                }
                            }
                        }
                        if stroke.is_some()&&shapes.len()<512{shapes.push(SvgShape::Polygon{points,fill:None,stroke,stroke_width,closed});}
                    }
                }
            }
            "path"=>svg_add_path(el,fill,stroke,stroke_width,shapes),
            "svg"|"g"=>{},
            _=>return,
        }
        for node in &el.children {if let Node::Element(child)=node{walk(child,fill,stroke,current_color,shapes,depth+1)}}
    }
    walk(root,Some(current_color),None,current_color,&mut shapes,0);
    SvgImage{width,height,view_box,shapes}
}

fn srcset_choice(raw:&str,viewport_width:f32)->Option<&str>{
    let mut widths=Vec::new();let mut densities=Vec::new();
    for candidate in raw.split(',').take(32){
        let mut parts=candidate.split_ascii_whitespace();
        let Some(url)=parts.next().filter(|value|!value.is_empty()) else{continue};
        let descriptor=parts.next().unwrap_or("1x");
        if parts.next().is_some(){continue}
        if let Some(value)=descriptor.strip_suffix('w').and_then(|v|v.parse::<u32>().ok()).filter(|v|*v>0){
            widths.push((value,url));
        }else if let Some(value)=descriptor.strip_suffix('x').and_then(|v|v.parse::<f32>().ok()).filter(|v|v.is_finite()&&*v>0.){
            densities.push((value,url));
        }else if descriptor=="1x"{densities.push((1.,url));}
    }
    if !widths.is_empty(){
        widths.sort_by_key(|(width,_)|*width);
        let target=viewport_width.max(1.).ceil() as u32;
        return widths.iter().find(|(width,_)|*width>=target).or_else(||widths.last()).map(|(_,url)|*url);
    }
    densities.sort_by(|a,b|a.0.total_cmp(&b.0));
    densities.iter().find(|(density,_)|*density>=1.).or_else(||densities.last()).map(|(_,url)|*url)
}
fn image_source(el:&Element,path:&[&Element],base:&str,viewport:crate::css::Viewport)->Option<String>{
    if let Some(picture)=path.iter().rev().find(|parent|parent.tag=="picture"){
        for node in &picture.children{
            let Node::Element(source)=node else{continue};
            if source.tag!="source"{continue}
            let media=source.attr("media").unwrap_or("");
            if !crate::css::geometry::media_matches(media,viewport){continue}
            let kind=source.attr("type").unwrap_or("").split(';').next().unwrap_or("").trim().to_ascii_lowercase();
            if !kind.is_empty()&&!matches!(kind.as_str(),"image/png"|"image/jpeg"|"image/jpg"|"image/webp"|"image/gif") {continue}
            let raw=source.attr("srcset").and_then(|value|srcset_choice(value,viewport.width)).or_else(||source.attr("src"));
            if let Some(url)=raw.and_then(|value|net::resolve_resource(base,value)){return Some(url)}
        }
    }
    let raw=el.attr("srcset").and_then(|value|srcset_choice(value,viewport.width)).or_else(||el.attr("src"));
    raw.and_then(|value|net::resolve_resource(base,value))
}

struct Builder {
    base: String,
    sheet: Sheet,
    page: Page,
    blocks: Vec<Block>,
    line: Block,
    list: Vec<Option<i64>>,
    run_count: usize,
}
impl Builder {
    fn flush(&mut self) {
        let mut line = std::mem::take(&mut self.line);
        if line.runs.is_empty() {
            if let Some(a) = line.anchor.take() {
                self.line.anchor = Some(a)
            }
            return;
        }
        self.page.text.push('\n');
        self.blocks.push(line);
    }
    fn push(&mut self, t: &str, st: &Style) {
        if self.run_count >= 50_000 {
            return;
        }
        let mut text = String::new();
        if st.pre {
            text.push_str(t)
        } else {
            let mut space = self
                .line
                .runs
                .last()
                .is_none_or(|r| r.text.ends_with([' ', '\n']));
            for c in t.chars() {
                if c.is_ascii_whitespace() {
                    if !space {
                        text.push(' ')
                    }
                    space = true
                } else {
                    text.push(c);
                    space = false
                }
            }
        }
        if text.is_empty() {
            return;
        }
        self.run_count += 1;
        self.page.text.push_str(&text);
        self.line.runs.push(Run {
            text,
            style: st.clone(),
        });
    }
    fn walk<'a>(&mut self, el: &'a Element, parent: &Style, path: &mut Vec<&'a Element>) {
        let tag = el.tag.as_str();
        if el.attr("hidden").is_some()
            || matches!(
                tag,
                "head"
                    | "meta"
                    | "script"
                    | "style"
                    | "title"
                    | "link"
                    | "base"
                    | "template"
                    | "iframe"
                    | "object"
                    | "audio"
                    | "video"
                    | "embed" | "noembed" | "noframes"
            )
            || adblock::is_ad_element(el.attr("id"), el.attr("class"))
        {
            return;
        }
        let mut st = parent.child();
        let block = matches!(
            tag,
            "html"
                | "body"
                | "main"
                | "article"
                | "section"
                | "nav"
                | "address"
                | "header"
                | "footer"
                | "aside"
                | "div"
                | "p"
                | "ul"
                | "ol"
                | "li"
                | "pre"
                | "blockquote"
                | "figure"
                | "figcaption"
                | "dl"
                | "dt"
                | "dd"
                | "table"
                | "tr"
                | "thead" | "tbody" | "tfoot" | "caption" | "fieldset" | "legend" | "menu" | "search"
                | "details"
                | "summary"
                | "form"
                | "hr"
                | "h1"
                | "h2"
                | "h3"
                | "h4"
                | "h5"
                | "h6"
        );
        match tag {
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                st.size = Some([31., 25., 21., 18., 16., 14.][(tag.as_bytes()[1] - b'1') as usize]);
                st.bold = true;
                st.margin = 7.
            }
            "strong" | "b" | "th" => st.bold = true,
            "i" | "em" | "cite" => st.italic = true,
            "u" | "ins" => st.underline = true,
            "s" | "del" => st.strike = true,
            "small" => st.size = Some(12.),
            "code" | "kbd" | "samp" => st.mono = true,
            "pre" => {
                st.pre = true;
                st.mono = true;
                st.size = Some(14.);
                st.padding = 10.;
                st.bg = crate::css::color("#eef1f5");
                st.radius = 6.
            }
            "blockquote" => {
                st.padding = 12.;
                st.italic = true;
                st.bg = crate::css::color("#f2f6fb")
            }
            "tr" => st.columns = 12,
            "mark" => st.bg = crate::css::color("#ffec99"),
            "a" => {
                st.link = el
                    .attr("href")
                    .and_then(|v| net::resolve(&self.base, v))
                    .map(Into::into);
                if st.link.is_some() {
                    st.underline = true;
                    st.fg = crate::css::color("#175dc2")
                }
            }
            "img" => {
                st.width = el
                    .attr("width")
                    .and_then(|v| v.parse::<u16>().ok())
                    .map(f32::from)
            }
            _ => {}
        }
        self.sheet.apply(el, path, &mut st);
        if tag == "html" {
            self.page.canvas_bg = st.bg;
        } else if tag == "body" && self.page.canvas_bg.is_none() {
            // HTML's body background propagates to the canvas when the root is transparent.
            self.page.canvas_bg = st.bg;
        }
        if st.hidden {
            return;
        }
        if tag=="svg" {
            self.flush();
            self.blocks.push(Block{kind:Kind::Svg(parse_svg(el,st.fg.unwrap_or(egui::Color32::BLACK))),style:st,anchor:el.attr("id").map(str::to_owned),..Default::default()});
            return;
        }
        let positioned = st.position != crate::css::Position::Static;
        let flow = parent.columns > 0 || positioned || st.block.unwrap_or(block);
        if flow || el.attr("id").is_some() {
            if flow {
                self.flush()
            }
            if let Some(a) = el.attr("id") {
                self.line.anchor = Some(a.to_owned())
            }
        }
        match tag {
            "button"
                if let Some(id) = el
                    .attr("data-meow-event")
                    .and_then(|n| n.parse::<u32>().ok()) =>
            {
                self.flush();
                self.blocks.push(Block {
                    kind: Kind::Button {
                        id,
                        label: el.text(),
                        disabled: el.attr("disabled").is_some(),
                    },
                    style: st,
                    anchor: self.line.anchor.take(),
                    ..Default::default()
                });
                return;
            }
            "hr" => {
                self.blocks.push(Block {
                    kind: Kind::Rule,
                    ..Default::default()
                });
                return;
            }
            "br" => {
                let mut s = st;
                s.pre = true;
                self.push("\n", &s);
                return;
            }
            "img" => {
                let alt = el.attr("alt").unwrap_or("").to_string();
                if let Some(src) = image_source(el,path,&self.base,self.page.viewport) {
                    self.flush();
                    if self.page.images.len() < 48 && !self.page.images.contains(&src) {
                        self.page.images.push(src.clone())
                    }
                    self.blocks.push(Block {
                        kind: Kind::Image { src, alt },
                        style: st,
                        anchor: self.line.anchor.take(),
                        ..Default::default()
                    });
                } else {
                    self.push(&alt, &st)
                }
                return;
            }
            "tr" => {
                if !self.blocks.is_empty() {
                    self.blocks.push(Block {
                        kind: Kind::Rule,
                        ..Default::default()
                    })
                }
            }
            "td" | "th" if parent.columns == 0 && !self.line.runs.is_empty() => {
                self.push(" │ ", &st)
            }
            "ol" => self.list.push(Some(
                el.attr("start").and_then(|s| s.parse().ok()).unwrap_or(1),
            )),
            "ul" => self.list.push(None),
            "li" => {
                let prefix = if let Some(Some(n)) = self.list.last_mut() {
                    let label = format!("{n}. ");
                    *n = n.saturating_add(1);
                    label
                } else {
                    "• ".to_string()
                };
                self.push(&prefix, &st)
            }
            "form" => {
                if let Some(kind) = form(el, &self.base, &self.page.url) {
                    self.blocks.push(Block {
                        kind,
                        style: st,
                        anchor: self.line.anchor.take(),
                        ..Default::default()
                    });
                    return;
                }
            }
            _ => {}
        }
        let group = path.len() < 18
            && flow
            && (parent.columns > 0
                || st.columns > 0
                || st.bg.is_some()
                || st.width.is_some()
                || st.margin > 0.
                || st.padding > 0. || st.box_model.has_geometry()
                || st.display != crate::css::DisplayMode::Flow
                || st.border_width.iter().any(|w|*w>0.)
                || st.overflow != crate::css::Overflow::Visible
                || positioned);
        let start = self.blocks.len();
        let anchor = if group { self.line.anchor.take() } else { None };
        path.push(el);
        for c in &el.children {
            match c {
                Node::Text(t) => self.push(t, &st),
                Node::Element(e) => self.walk(e, &st, path),
            }
        }
        path.pop();
        if matches!(tag, "ul" | "ol") {
            self.list.pop();
        }
        if flow {
            self.flush()
        }
        if group && (self.blocks.len() > start || st.box_model.height.is_some() || st.box_model.min_height.is_some() || st.bg.is_some() || positioned) {
            let children = self.blocks.split_off(start);
            self.blocks.push(Block {
                kind: Kind::Group(children),
                style: st,
                anchor,
                ..Default::default()
            });
        }
    }
}
fn form(el: &Element, base: &str, url: &str) -> Option<Kind> {
    if !el
        .attr("method")
        .unwrap_or("get")
        .eq_ignore_ascii_case("get")
    {
        return None;
    }
    let action = net::resolve(
        base,
        el.attr("action").filter(|v| !v.is_empty()).unwrap_or(url),
    )?;
    let mut fields = vec![];
    let mut submit = "Отправить".to_owned();
    let mut unsupported = false;
    el.visit(&mut |e| {
        if e.attr("disabled").is_some() {
            return;
        }
        match e.tag.as_str() {
            "button" => {
                let label = e.text();
                if !label.trim().is_empty() {
                    submit = label
                }
            }
            "input" => {
                let ty = e.attr("type").unwrap_or("text").to_ascii_lowercase();
                if ty == "submit" {
                    submit = e.attr("value").unwrap_or("Отправить").to_owned();
                    return;
                }
                if !matches!(
                    ty.as_str(),
                    "text" | "email" | "search" | "url" | "hidden" | "number"
                ) {
                    unsupported = true;
                    return;
                }
                if let Some(key) = e.attr("name") {
                    fields.push(Field {
                        key: key.into(),
                        hint: e
                            .attr("placeholder")
                            .or_else(|| e.attr("aria-label"))
                            .unwrap_or(key)
                            .into(),
                        value: e.attr("value").unwrap_or("").into(),
                        hidden: ty == "hidden",
                        required: e.attr("required").is_some(),
                    })
                }
            }
            "textarea" => {
                if let Some(key) = e.attr("name") {
                    fields.push(Field {
                        key: key.into(),
                        hint: e
                            .attr("placeholder")
                            .or_else(|| e.attr("aria-label"))
                            .unwrap_or(key)
                            .into(),
                        value: e.text(),
                        hidden: false,
                        required: e.attr("required").is_some(),
                    })
                }
            }
            "select" => unsupported = true,
            _ => {}
        }
    });
    if unsupported || !fields.iter().any(|v| !v.hidden) {
        return None;
    }
    Some(Kind::Form {
        action,
        fields,
        submit,
    })
}
/// Retain DOM and bounded, already-loaded CSS to recascade without network on resize.
#[derive(Debug)]
pub struct StyleInput {
    doc: Element,
    base: String,
    sheets: Vec<(String,String)>,
}
pub fn build_page(url:&str,source:&str)->Page{with_resources(url,source,|_|None)}
pub fn with_resources(url:&str,source:&str,fetch:impl FnMut(&str)->Option<String>)->Page{
    collect(url,html::parse(source),fetch)
}
pub fn from_dom(url:&str,doc:&Element,fetch:impl FnMut(&str)->Option<String>)->Page{
    collect(url,doc.clone(),fetch)
}
fn parse_import(statement:&str)->Option<(String,String)>{
    let mut rest=statement.trim().strip_prefix("@import")?.trim();
    let target;
    if let Some(after)=rest.strip_prefix("url("){
        let end=after.find(')')?;
        target=after[..end].trim().trim_matches(['\'', '"']).to_owned();
        rest=after[end+1..].trim();
    }else if let Some(quote)=rest.chars().next().filter(|c|matches!(c,'\''|'"')){
        let end=rest[1..].find(quote)?+1;
        target=rest[1..end].to_owned();
        rest=rest[end+1..].trim();
    }else{return None}
    if target.is_empty(){return None}
    // CSS cascade layers and supports() qualifiers are not implemented yet;
    // fetch the resource and preserve any remaining media condition.
    let mut media=String::new();let mut tail=rest;
    while !tail.is_empty(){
        if tail.starts_with("layer(")||tail.starts_with("supports("){
            let open=tail.find('(')?;let mut depth=0usize;let mut close=None;
            for (i,c) in tail[open..].char_indices(){if c=='('{depth+=1}else if c==')'{depth=depth.saturating_sub(1);if depth==0{close=Some(open+i+1);break}}}
            let Some(close)=close else{return None};
            tail=tail[close..].trim_start();
        }else{media=tail.to_owned();break}
    }
    Some((target,media))
}
fn combined_media(parent:&str,child:&str)->String{
    let parent=parent.trim();let child=child.trim();
    match (parent.is_empty(),child.is_empty()){
        (true,true)=>String::new(),(true,false)=>child.to_owned(),(false,true)=>parent.to_owned(),
        (false,false)=>{
            let parents:Vec<_>=parent.split(',').map(str::trim).filter(|v|!v.is_empty()).collect();
            let children:Vec<_>=child.split(',').map(str::trim).filter(|v|!v.is_empty()).collect();
            let mut combined=Vec::new();
            for parent in parents { for child in &children { combined.push(format!("{parent} and {child}")); } }
            combined.join(", ")
        }
    }
}
fn expand_imports(
    css:&str,base:&str,media:&str,fetch:&mut impl FnMut(&str)->Option<String>,
    out:&mut Vec<(String,String)>,count:&mut usize,bytes:&mut usize,depth:u8,
){
    if depth>=5||*count>=16||*bytes>=2*1024*1024{return}
    let mut rest=css.trim_start();
    loop{
        if rest.starts_with("@charset"){
            let Some(end)=rest.find(';') else{break};rest=rest[end+1..].trim_start();continue;
        }
        if !rest.starts_with("@import"){break}
        let mut quote=None;let mut parens=0usize;let mut end=None;
        for (i,c) in rest.char_indices(){
            if let Some(q)=quote{if c==q{quote=None};continue}
            if matches!(c,'\''|'"'){quote=Some(c)}else if c=='(' {parens+=1}else if c==')'{parens=parens.saturating_sub(1)}else if c==';'&&parens==0{end=Some(i);break}
        }
        let Some(end)=end else{break};
        if let Some((target,condition))=parse_import(&rest[..end]){
            if let Some(url)=net::resolve_resource(base,&target){
                *count+=1;
                if let Some(imported)=fetch(&url){
                    if imported.len()<=2*1024*1024-*bytes{
                        expand_imports(&imported,&url,&combined_media(media,&condition),fetch,out,count,bytes,depth+1);
                    }
                }
            }
        }
        rest=rest[end+1..].trim_start();
        if *count>=16||*bytes>=2*1024*1024{break}
    }
    if !rest.trim().is_empty()&&*bytes<2*1024*1024{
        let remaining=2*1024*1024-*bytes;
        let end=if rest.len()>remaining{rest.char_indices().map(|(i,_)|i).take_while(|i|*i<=remaining).last().unwrap_or(0)}else{rest.len()};
        let value=&rest[..end];
        *bytes+=value.len();
        out.push((media.to_owned(),value.to_owned()));
    }
}
fn collect(url:&str,doc:Element,mut fetch:impl FnMut(&str)->Option<String>)->Page{
    let mut base=None;
    doc.visit_active(&mut |e|{if e.tag=="base"&&base.is_none(){base=e.attr("href").and_then(|v|net::resolve(url,v))}});
    let base=base.unwrap_or_else(||url.into());
    let mut sources=Vec::new();let mut links=0;
    doc.visit_active(&mut |element|{
        if sources.len()>=64{return}
        let media=element.attr("media").unwrap_or("").to_owned();
        if element.tag=="style"{sources.push((media,Some(element.text()),base.clone()));}
        else if element.tag=="link"&&links<24&&element.attr("rel").is_some_and(|v|v.split_ascii_whitespace().any(|r|r.eq_ignore_ascii_case("stylesheet"))){
            if let Some(url)=element.attr("href").and_then(|value|net::resolve_resource(&base,value)){
                links+=1;sources.push((media,None,url));
            }
        }
    });
    let mut sheets=Vec::new();let mut count=0;let mut bytes=0;
    for (media,inline,source_url) in sources{
        if bytes>=2*1024*1024||sheets.len()>=96{break}
        let css=if let Some(inline)=inline{Some(inline)}else{fetch(&source_url)};
        if let Some(css)=css{
            if css.len()>2*1024*1024-bytes{continue}
            expand_imports(&css,&source_url,&media,&mut fetch,&mut sheets,&mut count,&mut bytes,0);
        }
    }
    let input=std::sync::Arc::new(StyleInput{doc,base,sheets});
    build_input(url,input,crate::css::Viewport::default())
}
fn build_input(url:&str,input:std::sync::Arc<StyleInput>,viewport:crate::css::Viewport)->Page{
    let mut sheet=Sheet::for_viewport(viewport);
    for (media,css) in &input.sheets{
        if crate::css::geometry::media_matches(media,viewport){sheet.add(css)}
    }
    let title=html::find_text(&input.doc,"title").filter(|s|!s.is_empty()).unwrap_or_else(||url.into());
    let page=Page{url:url.into(),title,rules:sheet.len(),viewport,..Default::default()};
    let mut b=Builder{base:input.base.clone(),sheet,page,blocks:vec![],line:Block::default(),list:vec![],run_count:0};
    b.walk(&input.doc,&Style::default(),&mut vec![]);b.flush();
    b.page.blocks=b.blocks;
    // A bounded union lets initially hidden responsive images become visible
    // without any new network request on the UI thread.
    fn images<'a>(
        el: &'a Element,
        path: &mut Vec<&'a Element>,
        base: &str,
        viewport: crate::css::Viewport,
        urls: &mut Vec<String>
    ) {
        if urls.len()>=48||matches!(el.tag.as_str(),"template"|"head"|"script"|"iframe"|"object"|"svg")
            ||adblock::is_ad_element(el.attr("id"),el.attr("class")) {return}
        if el.tag=="img"&&!el.attrs.contains_key("hidden")
            && let Some(url)=image_source(el,path,base,viewport)
            && !urls.contains(&url){urls.push(url)}
        path.push(el);
        for n in &el.children{if let Node::Element(child)=n{images(child,path,base,viewport,urls)}}
        path.pop();
    }
    images(&input.doc,&mut Vec::new(),&input.base,viewport,&mut b.page.images);
    b.page.style_input=Some(input);b.page
}
/// Recascade retained styles and DOM; preserve the trusted worker's state/source.
pub fn reflow(page:&mut Page,viewport:crate::css::Viewport){
    if page.viewport==viewport{return}
    if let Some(input)=page.style_input.clone(){
        let mut new=build_input(&page.url,input,viewport);
        new.source=page.source.take();new.scripts_blocked=page.scripts_blocked;
        // Preserve typed form values when their matching fields survive reflow.
        fn visit(blocks:&mut [Block],f:&mut impl FnMut(&mut Kind)){
            for b in blocks{if let Kind::Group(kids)=&mut b.kind{visit(kids,f)}else{f(&mut b.kind)}}
        }
        let mut values=std::collections::HashMap::new();
        visit(&mut page.blocks,&mut |k|{if let Kind::Form{action,fields,..}=k{for f in fields{if !f.hidden&&values.len()<256{values.insert((action.clone(),f.key.clone()),f.value.clone());}}}});
        visit(&mut new.blocks,&mut |k|{if let Kind::Form{action,fields,..}=k{for f in fields{if !f.hidden&&let Some(v)=values.get(&(action.clone(),f.key.clone())){f.value=v.clone()}}}});
        *page=new;
    } else{page.viewport=viewport;}
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn svg_path_supports_relative_commands_and_quadratic_curves(){
        let doc=html::parse(r##"<svg viewBox="0 0 20 20"><path fill="#123456" d="M6 4H3v12q4 0 7 1.5-1-3.5-4-4.5V2q3.5 1 4 3v12.5q3-1.5 7-1.5V4q-4.5-1-7-1"/></svg>"##);
        let mut parsed=None;
        doc.visit(&mut |element|if element.tag=="svg"{parsed=Some(parse_svg(element,egui::Color32::BLACK))});
        let svg=parsed.expect("SVG root");
        assert!(!svg.shapes.is_empty(),"path geometry should be tessellated");
        assert!(svg.shapes.len()<=512);
    }

    #[test]
    fn responsive_images_select_srcset_and_picture_sources(){
        assert_eq!(srcset_choice("/small.png 480w, /medium.png 1024w, /large.png 1600w",1024.),Some("/medium.png"));
        let page=build_page("https://example.org/dir/",r#"
          <picture><source type="image/webp" media="(min-width: 800px)" srcset="/wide.webp 1280w">
          <source type="image/jpeg" srcset="/fallback.jpg 1x"><img src="/default.jpg" srcset="/small.jpg 480w, /large.jpg 1280w" alt="cat"></picture>
        "#);
        assert_eq!(page.images,["https://example.org/wide.webp"]);
        let image=page.blocks.iter().find_map(|block|match &block.kind{Kind::Image{src,..}=>Some(src.as_str()),_=>None}).unwrap();
        assert_eq!(image,"https://example.org/wide.webp");
    }

    #[test]
    fn imported_stylesheets_are_loaded_before_the_parent_sheet(){
        let page=with_resources("https://example.org/css/page.html",r#"<link rel="stylesheet" href="main.css"><p class="target">CSS import</p>"#,|url|{
            if url.ends_with("/main.css"){Some("@import url('theme.css'); .target { color: blue; }".into())}
            else if url.ends_with("/theme.css"){Some(".target { color: red; }".into())}
            else{None}
        });
        assert_eq!(page.blocks[0].runs[0].style.fg,crate::css::color("blue"));
        assert_eq!(page.rules,2);
    }

    #[test]
    fn builds_blocks_and_links() {
        let p = build_page(
            "https://example.com/dir/",
            "<title>T</title><h1>Hi</h1><p>see <a href='/x'>link</a> now</p><script>evil()</script><div class='ad'>BUY</div>",
        );
        assert_eq!(p.title, "T");
        assert_eq!(p.blocks.len(), 2);
        assert_eq!(
            p.blocks[1].runs[1].style.link.as_deref(),
            Some("https://example.com/x")
        );
        assert!(!format!("{:?}", p.blocks).contains("BUY"));
    }
}
#[cfg(test)]
mod regression {
    use super::*;
    #[test]
    fn cascade_and_inheritance() {
        let p = build_page(
            "https://example.org/",
            "<style>section {font-size:20px} section > p em {color:#abc!important} em{color:red} #x{font-weight:600} p > i{display:none}</style><section><p><em id=x style='color:blue;font-size:150%'>YES</em><i>NO</i></p></section>",
        );
        assert_eq!(p.text.trim(), "YES");
        let s = &p.blocks[0].runs[0].style;
        assert_eq!(s.fg, crate::css::color("#aabbcc"));
        assert_eq!(s.size, Some(30.));
        assert!(s.bold)
    }
    #[test]
    fn base_and_form_policy() {
        let p = build_page(
            "https://example.org/",
            "<base href='/a/'><form action='q'><input name=x required></form><form method=post><input name=b></form><form><input type=password name=p></form><img width=32 src='a.png'>",
        );
        assert!(
            matches!(&p.blocks[0].kind,Kind::Form{action,fields,..} if action=="https://example.org/a/q"&&fields[0].required)
        );
        assert_eq!(p.blocks.len(), 2);
        assert_eq!(p.blocks[1].style.width, Some(32.));
        assert_eq!(p.images, ["https://example.org/a/a.png"])
    }
    #[test]
    fn body_respects_author_width_and_auto_margins() {
        let mut page = build_page(
            "https://example.org/",
            r#"<style>body{width:760px;max-width:760px;margin:48px auto}</style>
               <body id="pageBody"><main>Content</main></body>"#,
        );
        fn body(blocks: &[Block]) -> Option<&Style> {
            for block in blocks {
                if block.anchor.as_deref() == Some("pageBody") {
                    return Some(&block.style);
                }
                if let Kind::Group(children) = &block.kind {
                    if let Some(style) = body(children) {
                        return Some(style);
                    }
                }
            }
            None
        }
        let style = body(&page.blocks).expect("body block");
        assert_eq!(style.box_model.width, Some(crate::css::Length { px: 760., fraction: 0. }));
        assert_eq!(style.box_model.max_width, Some(crate::css::Length { px: 760., fraction: 0. }));
        assert_eq!(style.box_model.margin[0], Some(crate::css::Length { px: 48., fraction: 0. }));
        assert!(style.box_model.auto_margin[1] && style.box_model.auto_margin[3]);
        assert_eq!(crate::css::geometry::box_metrics(style, 1280.).content_width, 760.);

        reflow(&mut page, crate::css::Viewport::new(640., 800.));
        assert_eq!(crate::css::geometry::box_metrics(body(&page.blocks).unwrap(), 640.).content_width, 640.);
    }

    #[test]
    fn get_form_accepts_textarea_search_fields() {
        let page = build_page(
            "https://example.org/",
            r#"<form action="/search"><textarea name="q" placeholder="Search">cats</textarea>
               <button type="submit">Search</button></form>"#,
        );
        assert!(matches!(
            &page.blocks[0].kind,
            Kind::Form { fields, .. } if fields.len() == 1 && fields[0].key == "q" && fields[0].value == "cats"
        ));
    }

    #[test]
    fn malformed_html_is_bounded() {
        for s in [
            "<style a='",
            "<script src='",
            "<h1><em>подзаголовок",
            "<p class='x' class='y'>ok",
        ] {
            let _ = build_page("https://example.org/", s);
        }
        let d = html::parse(&"<div>".repeat(4000));
        let mut count = 0;
        d.visit(&mut |_| count += 1);
        assert!(count == 97);
    }
}

#[cfg(test)]
#[test]
fn compatibility_09_document_and_styles() {
    use crate::html::{Node,parse};
    let input=r#"<title>Meow &CounterClockwiseContourIntegral;</title><style>
        :root { --Accent: #2468ac; } body{font-size:20px}
        [data-kind="news item"] > a[href^="/"] { color:var(--Accent);font-weight:700 }
        [hidden] {display:none}
        </style><main><p data-kind="news item"><a href=/news>NEWS &amp test</a><section>Next</section>
        <table><tr><td>one<td>two<tr><td>three</table><template><style>main{display:none}</style></template>
        <div hidden>secret</div><textarea>&lt;tag&gt;</textarea>"#;
    let doc=parse(input);
    let Node::Element(root)=&doc.children[0] else{panic!("documentElement")};
    assert_eq!(root.tag,"html");
    let Node::Element(head)=&root.children[0] else{panic!("head")};
    assert_eq!(head.tag,"head");
    let Node::Element(body)=&root.children[1] else{panic!("body")};
    assert_eq!(body.tag,"body");
    let mut cells=0;let mut tables=0;let mut paragraphs=0;
    doc.visit(&mut|e|{if e.tag=="tbody"{tables+=1}if e.tag=="td"{cells+=1}if e.tag=="p"{paragraphs+=1;assert!(!e.children.iter().any(|n|matches!(n,Node::Element(x) if x.tag=="section"))) }});
    assert_eq!((tables,cells,paragraphs),(1,3,1));
    assert_eq!(crate::html::find_text(&doc,"title").as_deref(),Some("Meow ∳"));
    let p=from_dom("https://example.org/",&doc,|_|None);
    assert!(p.text.contains("NEWS & test")&&p.text.contains("three")&&!p.text.contains("secret"));
    fn styled(b:&Block)->bool{
        b.runs.iter().any(|r|r.text.contains("NEWS")&&r.style.bold&&r.style.size==Some(20.)&&r.style.fg==crate::css::color("#2468ac"))
            ||matches!(&b.kind,Kind::Group(children) if children.iter().any(styled))
    }
    assert!(p.blocks.iter().any(styled));
}

#[cfg(test)]
#[test]
fn compatibility_010_responsive_geometry() {
    use crate::css::{Viewport,geometry::box_metrics};
    let mut requests=0;
    let mut p=with_resources("https://example.org/",r#"<html style="font-size:20px"><head>
    <link rel="stylesheet" href="/site.css" media="screen">
    <style>@media (max-width: 600px) { .wide{display:none} .card{width:calc(100% - 20px);padding:1rem 2vw;max-width:none} }
    @media (min-width:601px) { .narrow{display:none} }
    </style></head><body><div class="card">CARD</div><p class="wide">DESKTOP</p><p class="narrow">PHONE</p></body></html>"#,
    |_|{requests+=1;Some(".card{box-sizing:border-box;width:80%;max-width:640px;margin:10px auto;padding:8px 16px;height:10vh;background:#abc}".into())});
    fn card(blocks:&[Block])->Option<&Style>{
        for b in blocks{
            if b.style.bg==crate::css::color("#abc"){return Some(&b.style)}
            if let Kind::Group(kids)=&b.kind{if let Some(s)=card(kids){return Some(s)}}
        }None
    }
    assert!(p.text.contains("DESKTOP")&&!p.text.contains("PHONE"));
    let m=box_metrics(card(&p.blocks).unwrap(),1000.);
    assert_eq!(m.content_width,608.);assert_eq!(m.margin,[10.,180.,10.,180.]);assert_eq!(m.padding,[8.,16.,8.,16.]);
    reflow(&mut p,Viewport::new(400.,800.));
    assert!(p.text.contains("PHONE")&&!p.text.contains("DESKTOP"));
    let m=box_metrics(card(&p.blocks).unwrap(),400.);
    assert_eq!(m.content_width,364.);assert_eq!(m.padding,[20.,8.,20.,8.]);assert_eq!(m.min_height,40.);
    assert_eq!(requests,1);
}

#[cfg(test)]
#[test]
fn compatibility_012_positioning_styles() {
    use crate::css::{Length, Position};
    let page = build_page(
        "https://example.org/",
        r#"<style>
            .stage{position:relative;width:400px;height:200px}
            .overlay{position:absolute;top:12px;left:10%;width:80px;height:32px;z-index:4}
            .fixed{position:fixed;right:1rem;bottom:2vh}
        </style>
        <div class="stage"><span class="overlay" style="left:24px;z-index:7">Overlay</span></div>
        <div class="fixed">Fixed</div>"#,
    );
    fn groups(blocks: &[Block], found: &mut Vec<Style>) {
        for block in blocks {
            if let Kind::Group(children) = &block.kind {
                found.push(block.style.clone());
                groups(children, found);
            }
        }
    }
    let mut styles = Vec::new();
    groups(&page.blocks, &mut styles);
    let stage = styles.iter().find(|style| style.position == Position::Relative).unwrap();
    assert_eq!(stage.box_model.width, Some(Length { px: 400., fraction: 0. }));
    let overlay = styles.iter().find(|style| style.position == Position::Absolute).unwrap();
    assert_eq!(overlay.inset[0], Some(Length { px: 12., fraction: 0. }));
    assert_eq!(overlay.inset[3], Some(Length { px: 24., fraction: 0. }));
    assert_eq!(overlay.z_index, Some(7));
    let fixed = styles.iter().find(|style| style.position == Position::Fixed).unwrap();
    assert_eq!(fixed.inset[1], Some(Length { px: 16., fraction: 0. }));
    assert_eq!(fixed.inset[2], Some(Length { px: page.viewport.height * 0.02, fraction: 0. }));
}

#[cfg(test)]
#[test]
fn compatibility_011_layout_svg_and_typography() {
    use crate::css::{DisplayMode,Overflow,geometry::box_metrics};
    let page=build_page("https://example.org/",r##"
        <style>
        .flex{display:flex;flex-wrap:wrap;gap:12px;box-sizing:border-box;width:300px;height:120px;padding:4px;border:2px solid red;border-right-width:3px;overflow:hidden}
        .item{flex:1 1 80px;flex-grow:3;font-family:Consolas}
        .grid{display:grid;grid-template-columns:repeat(2,1fr 2fr);gap:8px}
        </style>
        <div class="flex"><div class="item">One</div><div class="item">Two</div></div>
        <div class="grid"><div>A</div><div>B</div><div>C</div></div>
        <svg width="100" height="50" viewBox="0 0 100 50">
          <rect x="2" y="3" width="30" height="20" fill="#f00"/>
          <script><circle cx="50" cy="25" r="20"/></script>
          <circle cx="70" cy="25" r="10" fill="blue"/>
        </svg>
    "##);
    fn groups(blocks:&[Block],out:&mut Vec<Style>,svg:&mut Vec<SvgImage>){
        for b in blocks {
            if let Kind::Group(kids)=&b.kind {out.push(b.style.clone());groups(kids,out,svg);}
            if let Kind::Svg(image)=&b.kind {svg.push(image.clone());}
        }
    }
    fn has_monospace(blocks:&[Block])->bool {
        blocks.iter().any(|b|b.runs.iter().any(|r|r.text.contains("One")&&r.style.mono)
            ||matches!(&b.kind,Kind::Group(kids) if has_monospace(kids)))
    }
    fn item_style(blocks:&[Block])->Option<&Style>{
        for b in blocks{
            if let Some(run)=b.runs.iter().find(|r|r.text.contains("One")){return Some(&run.style);}
            if let Kind::Group(kids)=&b.kind{if let Some(style)=item_style(kids){return Some(style);}}
        }
        None
    }
    let(mut styles,mut svgs)=(Vec::new(),Vec::new());
    groups(&page.blocks,&mut styles,&mut svgs);
    let flex=styles.iter().find(|s|s.display==DisplayMode::Flex).expect("flex container");
    assert_eq!(flex.overflow,Overflow::Hidden);
    assert_eq!(flex.border_width,[2.,3.,2.,2.]);
    assert_eq!(box_metrics(flex,800.).content_width,287.);
    assert_eq!(box_metrics(flex,800.).fixed_height,Some(108.));
    let grid=styles.iter().find(|s|s.display==DisplayMode::Grid).expect("grid container");
    assert_eq!(grid.grid_columns.len(),4);
    assert_eq!(grid.gap,8.);
    assert!(has_monospace(&page.blocks));
    assert_eq!(item_style(&page.blocks).unwrap().flex_grow,3.);
    assert_eq!(svgs.len(),1);
    assert_eq!(svgs[0].shapes.len(),2);
    assert_eq!(svgs[0].width,100.);
    assert!(matches!(svgs[0].shapes[0],SvgShape::Rect{..}));
}
