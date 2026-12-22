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
    let mut cleaned=Vec::with_capacity(points.len());
    for &point in points{if cleaned.last()!=Some(&point){cleaned.push(point)}}
    if cleaned.first()==cleaned.last(){cleaned.pop();}
    let points=&cleaned[..];
    if points.len()<3{return Vec::new()}
    let area:f32=(0..points.len()).map(|i|{
        let a=points[i];let b=points[(i+1)%points.len()];a[0]*b[1]-b[0]*a[1]
    }).sum();
    if area.abs()<0.001{return Vec::new()}
    let orientation=if area>0.{1.}else{-1.};
    let mut indices:Vec<usize>=(0..points.len()).collect();let mut triangles=Vec::new();
    let inside=|p:[f32;2],a:[f32;2],b:[f32;2],c:[f32;2]|{
        let cross=|u:[f32;2],v:[f32;2],w:[f32;2]|(v[0]-u[0])*(w[1]-u[1])-(v[1]-u[1])*(w[0]-u[0]);
        let x=cross(a,b,p)*orientation;let y=cross(b,c,p)*orientation;let z=cross(c,a,p)*orientation;
        x>0.001&&y>0.001&&z>0.001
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
        if let Some((i,triangle))=ear{triangles.push(triangle);indices.remove(i);}else{break}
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
type SvgTransform=[f32;6];
const SVG_IDENTITY:SvgTransform=[1.,0.,0.,1.,0.,0.];
fn svg_multiply(a:SvgTransform,b:SvgTransform)->SvgTransform {
    [a[0]*b[0]+a[2]*b[1],a[1]*b[0]+a[3]*b[1],a[0]*b[2]+a[2]*b[3],a[1]*b[2]+a[3]*b[3],
     a[0]*b[4]+a[2]*b[5]+a[4],a[1]*b[4]+a[3]*b[5]+a[5]]
}
fn svg_transform(raw:&str)->SvgTransform {
    let mut current=SVG_IDENTITY;let mut remaining=raw.trim();
    for _ in 0..16 {
        let Some((name,tail))=remaining.split_once('(')else{break};
        let Some((values,next))=tail.split_once(')')else{break};
        remaining=next.trim_start_matches(|c:char|c.is_ascii_whitespace()||c==',');
        let numbers:Vec<f32>=svg_path_tokens(values).into_iter().filter_map(|token|match token{SvgPathToken::Number(v)=>Some(v),_=>None}).collect();
        let transform=match(name.trim(),numbers.as_slice()){
            ("matrix",[a,b,c,d,e,f])=>[*a,*b,*c,*d,*e,*f],
            ("translate",[x])=>[1.,0.,0.,1.,*x,0.],
            ("translate",[x,y])=>[1.,0.,0.,1.,*x,*y],
            ("scale",[value])=>[*value,0.,0.,*value,0.,0.],
            ("scale",[x,y])=>[*x,0.,0.,*y,0.,0.],
            ("rotate",[angle])|("rotate",[angle,_,_])=>{
                let(sin,cos)=angle.to_radians().sin_cos();
                let(x,y)=(numbers.get(1).copied().unwrap_or(0.),numbers.get(2).copied().unwrap_or(0.));
                [cos,sin,-sin,cos,x-cos*x+sin*y,y-sin*x-cos*y]
            }
            ("skewX",[angle])=>[1.,0.,angle.to_radians().tan(),1.,0.,0.],
            ("skewY",[angle])=>[1.,angle.to_radians().tan(),0.,1.,0.,0.],
            _=>SVG_IDENTITY,
        };
        current=svg_multiply(current,transform);
        if current.iter().any(|v|!v.is_finite()||v.abs()>1_000_000.){return SVG_IDENTITY}
    }
    current
}
fn transform_shape(shape:&mut SvgShape,matrix:SvgTransform){
    if matrix==SVG_IDENTITY{return}
    let point=|x:f32,y:f32|[(matrix[0]*x+matrix[2]*y+matrix[4]).clamp(-8192.,8192.),
                            (matrix[1]*x+matrix[3]*y+matrix[5]).clamp(-8192.,8192.)];
    let scale=(matrix[0].hypot(matrix[1])+matrix[2].hypot(matrix[3]))*0.5;
    match shape{
        SvgShape::Rect{x,y,width,height,fill,stroke,stroke_width}=>{
            let points=vec![point(*x,*y),point(*x+*width,*y),point(*x+*width,*y+*height),point(*x,*y+*height)];
            *shape=SvgShape::Polygon{points,fill:*fill,stroke:*stroke,stroke_width:(*stroke_width*scale).clamp(0.,96.),closed:true};
        }
        SvgShape::Circle{x,y,radius,fill,stroke,stroke_width}=>{
            let points=(0..32).map(|i|{let a=i as f32*std::f32::consts::TAU/32.;point(*x+*radius*a.cos(),*y+*radius*a.sin())}).collect();
            *shape=SvgShape::Polygon{points,fill:*fill,stroke:*stroke,stroke_width:(*stroke_width*scale).clamp(0.,96.),closed:true};
        }
        SvgShape::Line{x1,y1,x2,y2,stroke_width,..}=>{
            [*x1,*y1]=point(*x1,*y1);[*x2,*y2]=point(*x2,*y2);*stroke_width=(*stroke_width*scale).clamp(0.,96.);
        }
        SvgShape::Polygon{points,stroke_width,..}=>{
            for p in points{*p=point(p[0],p[1]);}
            *stroke_width=(*stroke_width*scale).clamp(0.,96.);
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
    fn walk<'a>(el:&'a Element,fill:Option<egui::Color32>,stroke:Option<egui::Color32>,inherited_width:f32,current_color:egui::Color32,shapes:&mut Vec<SvgShape>,depth:u8,matrix:SvgTransform,ids:&std::collections::HashMap<String,&'a Element>){
        if depth>16||shapes.len()>=512||matches!(el.tag.as_str(),"script"|"foreignobject"|"image"|"text"|"style"|"defs") {return}
        let matrix=svg_multiply(matrix,svg_transform(el.attr("transform").unwrap_or("")));
        let start=shapes.len();
        let fill=svg_color(el,"fill",fill,current_color);
        let stroke=svg_color(el,"stroke",stroke,current_color);
        let stroke_width=svg_number(el,"stroke-width",inherited_width).clamp(0.,32.);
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
            "use"=>{
                if let Some(target)=el.attr("href").or_else(||el.attr("xlink:href")).and_then(|href|href.strip_prefix('#')).and_then(|id|ids.get(id)){
                    let translated=svg_multiply(matrix,[1.,0.,0.,1.,n("x",0.),n("y",0.)]);
                    walk(target,fill,stroke,stroke_width,current_color,shapes,depth+1,translated,ids);
                }
                return;
            }
            "svg"|"g"|"symbol"=>{},
            _=>return,
        }
        for shape in &mut shapes[start..]{transform_shape(shape,matrix);}
        for node in &el.children {if let Node::Element(child)=node{walk(child,fill,stroke,stroke_width,current_color,shapes,depth+1,matrix,ids)}}
    }
    fn index_ids<'a>(el:&'a Element,ids:&mut std::collections::HashMap<String,&'a Element>){
        if ids.len()>=512{return}
        if let Some(id)=el.attr("id"){ids.entry(id.to_owned()).or_insert(el);}
        for node in &el.children {if let Node::Element(child)=node{index_ids(child,ids)}}
    }
    let mut ids=std::collections::HashMap::new();index_ids(root,&mut ids);
    walk(root,Some(current_color),None,1.,current_color,&mut shapes,0,SVG_IDENTITY,&ids);
    SvgImage{width,height,view_box,shapes,raster:None,texture:None}
}

fn svg_markup(root:&Element,color:egui::Color32)->Option<String>{
    fn escape(value:&str,out:&mut String){
        for c in value.chars(){match c{'&'=>out.push_str("&amp;"),'<'=>out.push_str("&lt;"),'>'=>out.push_str("&gt;"),'"'=>out.push_str("&quot;"),_=>out.push(c)}}
    }
    fn write(el:&Element,out:&mut String,depth:u8)->Option<()>{
        if depth>32||out.len()>128*1024{return None}
        let tag=match el.tag.as_str(){
            "script"|"foreignobject"|"image"|"animate"|"animatetransform"|"animatemotion"|"set"|"filter"=>return Some(()),
            "lineargradient"=>"linearGradient","radialgradient"=>"radialGradient","clippath"=>"clipPath",
            "textpath"=>"textPath",name=>name
        };
        if tag.chars().any(|c|!c.is_ascii_alphanumeric()&&!matches!(c,'-'|'_'|':')){return None}
        out.push('<');out.push_str(tag);
        for (key,value) in &el.attrs{
            if key.starts_with("on")||depth==0&&matches!(key.as_str(),"xmlns"|"xmlns:xlink"|"color"){continue}
            if matches!(key.as_str(),"href"|"xlink:href")&&!value.starts_with('#'){continue}
            let name=match key.as_str(){
                "viewbox"=>"viewBox","preserveaspectratio"=>"preserveAspectRatio","gradientunits"=>"gradientUnits",
                "gradienttransform"=>"gradientTransform","spreadmethod"=>"spreadMethod","patternunits"=>"patternUnits",
                "patterncontentunits"=>"patternContentUnits","patterntransform"=>"patternTransform","clippathunits"=>"clipPathUnits",
                "maskunits"=>"maskUnits","maskcontentunits"=>"maskContentUnits",name=>name
            };
            if name.chars().any(|c|!c.is_ascii_alphanumeric()&&!matches!(c,'-'|'_'|':')){continue}
            out.push(' ');out.push_str(name);out.push_str("=\"");escape(value,out);out.push('"');
        }
        if depth==0{out.push_str(" xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\"");}
        out.push('>');
        for node in &el.children{match node{Node::Element(child)=>write(child,out,depth+1)?,Node::Text(text)=>escape(text,out),Node::Comment(_)=>{}}}
        out.push_str("</");out.push_str(tag);out.push('>');Some(())
    }
    let mut out=String::new();write(root,&mut out,0)?;
    if out.len()>128*1024{return None}
    let [r,g,b,_]=color.to_srgba_unmultiplied();
    Some(out.replacen("<svg",&format!("<svg color=\"#{r:02x}{g:02x}{b:02x}\""),1))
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
            if let Some(url)=raw.and_then(|value|net::resolve_image(base,value)){return Some(url)}
        }
    }
    let raw=el.attr("srcset").and_then(|value|srcset_choice(value,viewport.width));
    raw.and_then(|value|net::resolve_image(base,value)).or_else(||el.attr("src").and_then(|value|net::resolve_image(base,value)))
}

struct Builder {
    base: String,
    sheet: Sheet,
    page: Page,
    blocks: Vec<Block>,
    line: Block,
    list: Vec<Option<i64>>,
    run_count: usize,
    svg_pixels:usize,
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
        let white_space = st.white_space;
        let mut space = self
            .line
            .runs
            .last()
            .is_none_or(|r| r.text.ends_with([' ', '\n']));
        for c in t.chars() {
            if c == '\n' && white_space.preserves_newlines() {
                text.push(c);
                space = true;
            } else if c.is_ascii_whitespace() {
                if white_space.preserves_spaces() {
                    text.push(c);
                    space = true;
                } else if !space {
                    text.push(' ');
                    space = true;
                }
            } else {
                text.push(c);
                space = false;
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
                | "center"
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
        if tag=="center"||el.attr("align").is_some_and(|v|v.eq_ignore_ascii_case("center")){st.align=1;}
        match tag {
            "p" => { let em=st.size.unwrap_or(16.);st.box_model.margin[0]=Some(crate::css::Length{px:em,fraction:0.});st.box_model.margin[2]=Some(crate::css::Length{px:em,fraction:0.}); }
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
                st.white_space = crate::css::WhiteSpace::Pre;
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
        for layer in &st.backgrounds{
            if let crate::css::background::Image::Url(url)=&layer.image{
                if self.page.images.len()<48&&!self.page.images.contains(url){self.page.images.push(url.clone())}
            }
        }
        if tag=="html" || tag=="body"&&self.page.canvas_bg.is_none()&&self.page.canvas_background.is_empty(){
            self.page.canvas_bg=st.bg;
            self.page.canvas_background=std::mem::take(&mut st.backgrounds);
        }
        if st.hidden {
            return;
        }
        if tag=="svg" {
            self.flush();
            let font=st.size.unwrap_or(16.);let root=st.root_size.unwrap_or(16.);
            if st.box_model.width.is_none(){st.box_model.width=el.attr("width").and_then(|v|crate::css::geometry::length(v,font,root,self.page.viewport));}
            if st.box_model.height.is_none(){st.box_model.height=el.attr("height").and_then(|v|crate::css::geometry::length(v,font,root,self.page.viewport));}
            if let Some(height)=st.box_model.height.filter(|v|v.fraction!=0.)&&let Some(container)=parent.box_model.height.filter(|v|v.fraction==0.){
                st.box_model.height=Some(crate::css::Length{px:height.resolve(container.px),fraction:0.});
            }
            let color=st.fg.unwrap_or(egui::Color32::BLACK);
            let mut svg=parse_svg(el,color);
            if self.svg_pixels<2_000_000{if let Some(markup)=svg_markup(el,color){
                if let Ok(picture)=net::svg_picture(markup.as_bytes(),512){
                    let pixels=picture.pixels().len();if pixels<=2_000_000-self.svg_pixels{
                        self.svg_pixels+=pixels;svg.raster=Some(std::sync::Arc::new(picture));
                    }
                }
            }}
            self.blocks.push(Block{kind:Kind::Svg(svg),style:st,anchor:el.attr("id").map(str::to_owned),..Default::default()});
            return;
        }
        let positioned = matches!(st.position,crate::css::Position::Absolute|crate::css::Position::Fixed);
        let flex_or_grid=parent.display!=crate::css::DisplayMode::Flow;
        let flow = parent.columns > 0 || flex_or_grid || positioned || st.block.unwrap_or(block);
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
                s.white_space = crate::css::WhiteSpace::PreLine;
                self.push("\n", &s);
                return;
            }
            "video"|"audio"=>{
                self.flush();
                let video=tag=="video";
                let source=el.attr("data-meow-media-source").and_then(|value|value.parse::<u32>().ok()).filter(|id|*id>0).map(|id|format!("meow-media:{id}")).or_else(||el.attr("src").and_then(|raw|net::resolve_resource(&self.base,raw))).or_else(||el.children.iter().find_map(|node|{
                    if let Node::Element(child)=node
                        && child.tag=="source"
                        && let Some(raw)=child.attr("src")
                    {net::resolve_resource(&self.base,raw)}else{None}
                }));
                let poster=if video{el.attr("poster").and_then(|raw|net::resolve_image(&self.base,raw))}else{None};
                if let Some(url)=&poster&&self.page.images.len()<48&&!self.page.images.contains(url){self.page.images.push(url.clone());}
                if st.box_model.width.is_none(){st.box_model.width=el.attr("width").and_then(|v|v.parse::<f32>().ok()).map(|px|crate::css::Length{px,fraction:0.});}
                if st.box_model.height.is_none(){st.box_model.height=el.attr("height").and_then(|v|v.parse::<f32>().ok()).map(|px|crate::css::Length{px,fraction:0.});}
                self.blocks.push(Block{kind:Kind::Media{source,poster,video},style:st,anchor:self.line.anchor.take(),..Default::default()});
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
                if !st.list_marker_hidden{self.push(&prefix,&st)}
            }
            "form" => {
                if st.align==0 {
                    let mut centered=false;
                    el.visit_active(&mut |element|{
                        if element.tag=="center"
                            || matches!(element.tag.as_str(),"td"|"th")
                                && element.attr("align").is_some_and(|value|value.eq_ignore_ascii_case("center"))
                        {
                            centered=true;
                        }
                    });
                    if centered {st.align=1;}
                }
                if let Some(kind) = form(el, &self.base, &self.page.url,&mut self.sheet,&st,path) {
                    if let Kind::Form{fields,buttons,rows,..}=&kind{
                        for style in fields.iter().map(|f|&f.style).chain(buttons.iter().map(|b|&b.style)).chain(rows.iter().map(|r|&r.style)){
                            for layer in &style.backgrounds{
                                if let crate::css::background::Image::Url(url)=&layer.image
                                    &&self.page.images.len()<48&&!self.page.images.contains(url){self.page.images.push(url.clone())}
                            }
                        }
                    }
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
                || flex_or_grid
                || st.columns > 0
                || st.bg.is_some()
                || !st.backgrounds.is_empty()
                || st.opacity.is_some()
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
                Node::Comment(_) => {},
            }
        }
        path.pop();
        if matches!(tag, "ul" | "ol") {
            self.list.pop();
        }
        if flow {
            self.flush()
        }
        if group && (self.blocks.len() > start || st.box_model.height.is_some() || st.box_model.min_height.is_some() || st.bg.is_some() || !st.backgrounds.is_empty() || positioned) {
            let children = self.blocks.split_off(start);
            // Replaced inline elements participate in the same line as text.
            // Keep this bounded approximation for runs consisting of text and images.
            if st.display==crate::css::DisplayMode::Flow && st.columns==0
                && children.iter().any(|child|matches!(child.kind,Kind::Image{..}))
                && children.iter().all(|child|matches!(child.kind,Kind::Text|Kind::Image{..})&&child.style.block!=Some(true))
            {
                st.display=crate::css::DisplayMode::Flex;
                st.align_items=1;
                st.flex_wrap=st.white_space.wraps();
                st.gap=4.;
            }
            self.blocks.push(Block {
                kind: Kind::Group(children),
                style: st,
                anchor,
                ..Default::default()
            });
        }
    }
}
fn form(el: &Element, base: &str, url: &str,sheet:&mut Sheet,form_style:&Style,path:&[&Element]) -> Option<Kind> {
    let action = net::resolve(base,el.attr("action").filter(|v|!v.is_empty()).unwrap_or(url))?;
    let method=el.attr("method").unwrap_or("get").to_ascii_lowercase();
    // DuckDuckGo publishes a GET-compatible HTML search endpoint. Keep generic
    // POST forms disabled until the native network broker supports POST.
    let ddg_search=method=="post" && url::Url::parse(&action).is_ok_and(|u|
        u.scheme()=="https"&&u.host_str()==Some("html.duckduckgo.com")&&u.path()=="/html/")
        && url::Url::parse(url).is_ok_and(|u|u.host_str()==Some("html.duckduckgo.com"));
    let mut can_submit=method=="get"||ddg_search;
    let mut fields=Vec::new();let mut buttons=Vec::new();
    fn collect<'a>(el:&'a Element,fields:&mut Vec<Field>,buttons:&mut Vec<SubmitButton>,can_submit:&mut bool,sheet:&mut Sheet,parent:&Style,path:&mut Vec<&'a Element>){
        if fields.len()>=128||el.attr("disabled").is_some()||el.attr("hidden").is_some()||matches!(el.tag.as_str(),"script"|"template"|"style"){return}
        let mut style=parent.child();sheet.apply(el,path,&mut style);
        let hidden=style.hidden||style.opacity==Some(0.)||el.attr("type").is_some_and(|v|v.eq_ignore_ascii_case("hidden"));
        let key=el.attr("name").unwrap_or("").to_owned();
        let hint=el.attr("placeholder").or_else(||el.attr("aria-label")).or_else(||el.attr("title")).unwrap_or(&key).to_owned();
        let required=el.attr("required").is_some();
        let mut value=el.attr("value").unwrap_or("").to_owned();
        let control=match el.tag.as_str(){
            "button"=>{
                if !hidden&&el.attr("type").unwrap_or("submit").eq_ignore_ascii_case("submit"){
                    let label=el.text();let label=if label.trim().is_empty(){"Search".into()}else{label};
                    buttons.push(SubmitButton{key,value,label,style:style.clone(),icon_only:false});
                }
                return;
            }
            "input"=>{
                match el.attr("type").unwrap_or("text").to_ascii_lowercase().as_str(){
                    "submit"|"image"=>{
                        let label=if value.is_empty(){el.attr("alt").unwrap_or("Search").to_owned()}else{value.clone()};
                        if !hidden{
                            let icon_only=value.is_empty()&&(!style.backgrounds.is_empty()||el.attr("value")==Some(""));
                            buttons.push(SubmitButton{key,value,label,style:style.clone(),icon_only});
                        }return;
                    }
                    "button"|"reset"=>return,
                    "checkbox"=>{if el.attr("value").is_none(){value="on".into()}FieldControl::Checkbox}
                    "radio"=>{if el.attr("value").is_none(){value="on".into()}FieldControl::Radio}
                    "password"=>{*can_submit=false;FieldControl::Password}
                    "file"=>{*can_submit=false;return}
                    _=>FieldControl::Text,
                }
            }
            "textarea"=>{value=el.text();FieldControl::Text}
            "select"=>{
                if el.attr("multiple").is_some(){*can_submit=false;}
                let mut options=Vec::new();let mut selected=None;
                el.visit(&mut |node|{
                    if node.tag=="option"&&node.attr("disabled").is_none()&&options.len()<256{
                        let label=node.text();let v=node.attr("value").unwrap_or(&label).to_owned();
                        if node.attr("selected").is_some(){selected=Some(v.clone())}
                        options.push((v,label));
                    }
                });
                value=selected.or_else(||options.first().map(|(value,_)|value.clone())).unwrap_or_default();
                FieldControl::Select(options)
            }
            _=>{
                if !hidden{path.push(el);for node in &el.children{if let Node::Element(child)=node{collect(child,fields,buttons,can_submit,sheet,&style,path)}}path.pop();}
                return;
            }
        };
        let width=style.box_model.width.filter(|v|v.fraction==0.).map(|value|value.px).or_else(||el.attr("size").and_then(|v|v.parse::<f32>().ok()).map(|v|(v*8.+16.).clamp(80.,720.)))
            .or_else(||parent.box_model.width.filter(|v|v.fraction==0.).map(|v|v.px))
            .unwrap_or(if key=="q"{420.}else{200.});
        fields.push(Field{key,hint,value,hidden,required,control,checked:el.attr("checked").is_some(),edited:false,width,style});
    }
    let mut ancestry=path.to_vec();ancestry.push(el);
    let mut rows=Vec::new();
    let mut start=(0,0);
    for node in &el.children{
        let Node::Element(child)=node else{continue};
        let mut style=form_style.child();
        sheet.apply(child,&ancestry,&mut style);
        let wrapper=!matches!(child.tag.as_str(),"input"|"button"|"textarea"|"select");
        let block=wrapper&&style.block.unwrap_or(matches!(child.tag.as_str(),"div"|"p"|"fieldset"|"section"));
        if block&&(start.0!=fields.len()||start.1!=buttons.len()){
            rows.push(FormRow{style:Style::default(),fields:start.0..fields.len(),buttons:start.1..buttons.len()});
            start=(fields.len(),buttons.len());
        }
        collect(child,&mut fields,&mut buttons,&mut can_submit,sheet,form_style,&mut ancestry);
        if block&&(start.0!=fields.len()||start.1!=buttons.len()){
            rows.push(FormRow{style,fields:start.0..fields.len(),buttons:start.1..buttons.len()});
            start=(fields.len(),buttons.len());
        }
    }
    if fields.iter().all(|f|f.hidden)&&buttons.is_empty(){return None}
    if buttons.is_empty()&&fields.iter().any(|f|!f.hidden){
        buttons.push(SubmitButton{key:String::new(),value:String::new(),label:"Search".into(),style:Style::default(),icon_only:false});
        if start.0==fields.len()&&let Some(row)=rows.last_mut(){row.buttons.end=buttons.len();start.1=buttons.len();}
    }
    if start.0!=fields.len()||start.1!=buttons.len(){
        rows.push(FormRow{style:Style::default(),fields:start.0..fields.len(),buttons:start.1..buttons.len()});
    }
    Some(Kind::Form{action,fields,buttons,rows,can_submit})
}
/// Retain DOM and bounded, already-loaded CSS to recascade without network on resize.
#[derive(Debug)]
pub struct StyleInput {
    doc: Element,
    base: String,
    sheets: Vec<(String,String,String)>,
}
pub fn build_page(url:&str,source:&str)->Page{with_resources(url,source,|_|None)}
pub fn with_resources(url:&str,source:&str,fetch:impl FnMut(&str)->Option<String>)->Page{
    collect(url,html::parse(source),fetch)
}
/// Адреса таблиц стилей из `<link rel=stylesheet>` в том порядке и с теми же лимитами, что и в `collect`.
/// Загрузчик скачивает их заранее параллельно, чтобы раскладка не ждала сеть по одному файлу.
pub fn stylesheet_urls(url:&str,doc:&Element)->Vec<String>{
    let mut base=None;
    doc.visit_active(&mut |e|{if e.tag=="base"&&base.is_none(){base=e.attr("href").and_then(|v|net::resolve(url,v))}});
    let base=base.unwrap_or_else(||url.into());
    let mut urls:Vec<String>=Vec::new();
    doc.visit_active(&mut |element|{
        if urls.len()>=24{return}
        if element.tag=="link"&&element.attr("rel").is_some_and(|v|v.split_ascii_whitespace().any(|r|r.eq_ignore_ascii_case("stylesheet"))){
            if let Some(found)=element.attr("href").and_then(|value|net::resolve_resource(&base,value)){
                if !urls.contains(&found){urls.push(found)}
            }
        }
    });
    urls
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
    out:&mut Vec<(String,String,String)>,count:&mut usize,bytes:&mut usize,depth:u8,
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
        out.push((media.to_owned(),value.to_owned(),base.to_owned()));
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
        if element.tag=="style"{let text=element.text();let css=element.attr("data-meow-shadow-style").map_or(text.clone(),|id|crate::css::scope_shadow_styles(&text,id));sources.push((media,Some(css),base.clone()));}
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
    sheet.set_base(&input.base);
    for (media,css,base) in &input.sheets{
        if crate::css::geometry::media_matches(media,viewport){sheet.add_from(css,base)}
    }
    let title=html::find_text(&input.doc,"title").filter(|s|!s.is_empty()).unwrap_or_else(||url.into());
    let page=Page{url:url.into(),title,rules:sheet.len(),viewport,..Default::default()};
    let mut b=Builder{base:input.base.clone(),sheet,page,blocks:vec![],line:Block::default(),list:vec![],run_count:0,svg_pixels:0};
    b.walk(&input.doc,&Style{fg:Some(egui::Color32::BLACK),..Default::default()},&mut vec![]);b.flush();
    b.page.blocks=b.blocks;
    // Script-driven applications sometimes return only a loading skeleton.
    // Their standard Open Graph metadata supplies a readable document preview
    // until executable page code creates actual content.
    if b.page.text.trim().chars().take(80).count()<80{
        let mut metadata=std::collections::HashMap::new();
        input.doc.visit_active(&mut |element|{
            if element.tag=="meta"&&let Some(name)=element.attr("property")&&name.starts_with("og:")
                &&let Some(content)=element.attr("content")&&content.len()<=4096
            {metadata.entry(name.to_owned()).or_insert_with(||content.to_owned());}
        });
        if let Some(title)=metadata.get("og:title").filter(|title|!title.trim().is_empty()){
            let description=metadata.get("og:description").filter(|text|!text.trim().is_empty());
            let poster=metadata.get("og:image").and_then(|raw|net::resolve_image(&input.base,raw));
            if description.is_some()||poster.is_some(){
                let mut preview=vec![Block{runs:vec![Run{text:title.clone(),style:Style{size:Some(24.),bold:true,..Default::default()}}],..Default::default()}];
                if let Some(url)=&poster&&b.page.images.len()<48&&!b.page.images.contains(url){b.page.images.push(url.clone());}
                if metadata.get("og:type").is_some_and(|kind|kind.starts_with("video")){
                    let source=metadata.get("og:video:type").filter(|kind|kind.starts_with("video/")).and_then(|_|metadata.get("og:video:secure_url").or_else(||metadata.get("og:video:url")).or_else(||metadata.get("og:video"))).and_then(|url|net::resolve_resource(&input.base,url));
                    preview.push(Block{kind:Kind::Media{source,poster,video:true},style:Style{width:Some(480.),..Default::default()},..Default::default()});
                }else if let Some(url)=poster{
                    preview.push(Block{kind:Kind::Image{src:url,alt:title.clone()},style:Style{width:Some(480.),..Default::default()},..Default::default()});
                }
                if let Some(text)=description{preview.push(Block{runs:vec![Run{text:text.clone(),style:Style{size:Some(16.),..Default::default()}}],..Default::default()});b.page.text.push_str(text);}
                b.page.text.insert_str(0,title);
                b.page.blocks.splice(0..0,preview);
            }
        }
    }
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
/// Preserve edits across DOM recascades and asynchronous worker snapshots.
pub fn preserve_form_values(previous:&mut Page,next:&mut Page,only_edited:bool){
    fn visit(blocks:&mut [Block],f:&mut impl FnMut(&mut Kind)){
        for block in blocks{
            if let Kind::Group(children)=&mut block.kind{visit(children,f)}else{f(&mut block.kind)}
        }
    }
    let mut values=std::collections::HashMap::new();
    visit(&mut previous.blocks,&mut |kind|{
        if let Kind::Form{action,fields,..}=kind{
            for field in fields{
                if !field.hidden&&(!only_edited||field.edited)&&values.len()<256{
                    let option=if matches!(field.control,FieldControl::Checkbox|FieldControl::Radio){field.value.clone()}else{String::new()};
                    values.insert((action.clone(),field.key.clone(),option),(field.value.clone(),field.checked,field.edited));
                }
            }
        }
    });
    visit(&mut next.blocks,&mut |kind|{
        if let Kind::Form{action,fields,..}=kind{
            for field in fields{
                let option=if matches!(field.control,FieldControl::Checkbox|FieldControl::Radio){field.value.clone()}else{String::new()};
                if !field.hidden&&let Some((value,checked,edited))=values.get(&(action.clone(),field.key.clone(),option)){
                    field.value=value.clone();field.checked=*checked;field.edited=*edited;
                }
            }
        }
    });
}
/// Recascade retained styles and DOM; preserve the trusted worker's state/source.
pub fn reflow(page:&mut Page,viewport:crate::css::Viewport){
    if page.viewport==viewport{return}
    if let Some(input)=page.style_input.clone(){
        let mut new=build_input(&page.url,input,viewport);
        new.source=page.source.take();new.scripts_blocked=page.scripts_blocked;new.media_csp=std::mem::take(&mut page.media_csp);new.media_assets=page.media_assets.clone();
        preserve_form_values(page,&mut new,false);
        *page=new;
    } else{page.viewport=viewport;}
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn video_poster_and_source_are_retained(){
        let page=build_page("https://example.org/watch",r#"<video poster="/preview.png" width="480" height="270"><source src="/movie.mp4" type="video/mp4"></video>"#);
        assert!(matches!(&page.blocks[0].kind,Kind::Media{source:Some(url),poster:Some(poster),video:true} if url=="https://example.org/movie.mp4"&&poster=="https://example.org/preview.png"));
        assert!(page.images.iter().any(|url|url.ends_with("preview.png")));
    }
    #[test]
    fn skeleton_metadata_has_readable_preview(){
        let page=build_page("https://example.org/watch",r#"<meta property="og:title" content="Video title"><meta property="og:image" content="/preview.png"><meta property="og:description" content="Description"><meta property="og:type" content="video.other"><meta property="og:video:type" content="text/html"><meta property="og:video:url" content="/embed"><div></div>"#);
        assert!(page.text.contains("Video title"));
        assert!(matches!(&page.blocks[1].kind,Kind::Media{source:None,poster:Some(_),video:true}));
    }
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
    fn white_space_modes_collapse_and_preserve_text_correctly(){
        let cases=[
            (crate::css::WhiteSpace::Normal,"first second third"),
            (crate::css::WhiteSpace::Nowrap,"first second third"),
            (crate::css::WhiteSpace::Pre,"first  second\n  third"),
            (crate::css::WhiteSpace::PreWrap,"first  second\n  third"),
            (crate::css::WhiteSpace::PreLine,"first second\nthird"),
            (crate::css::WhiteSpace::BreakSpaces,"first  second\n  third"),
        ];
        for (white_space,expected) in cases{
            let mut builder=Builder{
                base:"https://example.org/".into(),
                sheet:Sheet::default(),
                page:Page::default(),
                blocks:Vec::new(),
                line:Block::default(),
                list:Vec::new(),
                run_count:0,
                svg_pixels:0,
            };
            builder.push("first  second\n  third",&Style{white_space,..Default::default()});
            assert_eq!(builder.line.runs[0].text,expected,"{white_space:?}");
        }
    }

    #[test]
    fn white_space_property_is_inherited_and_reset_by_normal(){
        let page=build_page("https://example.org/",r#"
          <style>.nowrap{white-space:nowrap}.normal{white-space:normal}</style>
          <div class="nowrap">a  <span id="inherited">b</span><span class="normal" id="reset">c</span></div>
        "#);
        fn run_for<'a>(blocks:&'a [Block],text:&str)->Option<&'a Run>{
            for block in blocks{
                if let Some(run)=block.runs.iter().find(|run|run.text==text){return Some(run)}
                if let Kind::Group(children)=&block.kind{
                    if let Some(run)=run_for(children,text){return Some(run)}
                }
            }
            None
        }
        let inherited=run_for(&page.blocks,"b").expect("inherited span text");
        let reset=run_for(&page.blocks,"c").expect("reset span text");
        assert_eq!(inherited.style.white_space,crate::css::WhiteSpace::Nowrap);
        assert_eq!(reset.style.white_space,crate::css::WhiteSpace::Normal);
    }

    #[test]
    fn prefers_color_scheme_recascades_when_viewport_theme_changes(){
        let mut page=build_page("https://example.org/",r#"
            <style>
                @media (prefers-color-scheme: light) { body { background:#f8f8f8; color:#111; } }
                @media (prefers-color-scheme: dark) { body { background:#111; color:#eee; } }
            </style>
            <p>theme test</p>
        "#);
        assert_eq!(page.canvas_bg,crate::css::color("#f8f8f8"));
        reflow(&mut page,crate::css::Viewport::new(1024.,720.).with_color_scheme(crate::css::ColorScheme::Dark));
        assert_eq!(page.canvas_bg,crate::css::color("#111"));
    }

    #[test]
    fn stylesheet_urls_use_base_keep_order_and_skip_duplicates(){
        let doc=html::parse(r#"<head><base href="https://cdn.example.org/a/"><link rel="stylesheet" href="x.css"><link rel="preload" href="no.css"><link rel="STYLESHEET" href="/y.css"><link rel="stylesheet" href="x.css"></head><p>t</p>"#);
        assert_eq!(stylesheet_urls("https://example.org/",&doc),vec!["https://cdn.example.org/a/x.css".to_string(),"https://cdn.example.org/y.css".to_string()]);
    }
    #[test]
    fn imported_stylesheets_are_loaded_before_the_parent_sheet(){
        let page=with_resources("https://example.org/css/page.html",r#"<link rel="stylesheet" href="main.css"><p class="target">CSS import</p>"#,|url|{
            if url.ends_with("/main.css"){Some("@import url('theme.css'); .target { color: blue; }".into())}
            else if url.ends_with("/theme.css"){Some(".target { color: red; }".into())}
            else{None}
        });
        assert_eq!(page.blocks[0].text_runs()[0].style.fg,crate::css::color("blue"));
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
            p.blocks[1].text_runs()[1].style.link.as_deref(),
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
        let s = &p.blocks[0].text_runs()[0].style;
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
        assert_eq!(p.blocks.len(), 4);
        assert!(matches!(&p.blocks[1].kind,Kind::Form{can_submit:false,..}));
        assert!(matches!(&p.blocks[2].kind,Kind::Form{can_submit:false,..}));
        assert_eq!(p.blocks[3].style.width, Some(32.));
        assert_eq!(p.images, ["https://example.org/a/a.png"])
    }
    #[test]
    fn centered_table_cell_centers_google_style_form() {
        let page=build_page(
            "https://www.google.com/",
            r#"<form action="/search"><table><tr><td width="25%">&nbsp;</td><td align="center">
                <input name="q" size="57"><input type="submit" value="Search">
            </td></tr></table></form>"#,
        );
        let form=page.blocks.iter().find(|block|matches!(block.kind,Kind::Form{..})).unwrap();
        assert_eq!(form.style.align,1);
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
    fn form_rows_preserve_block_wrapper_geometry(){
        let page=build_page("https://example.org/",r#"<form><div style="width:590px;height:44px;border:1px solid black"><input name="q" style="width:100%"><input type="submit" value="Search"></div><span><select name="region"><option>All</option></select></span></form>"#);
        let Kind::Form{rows,fields,buttons,..}=&page.blocks[0].kind else{panic!("form")};
        assert_eq!(rows.len(),2);
        assert_eq!(rows[0].fields,0..1);
        assert_eq!(rows[0].buttons,0..1);
        assert_eq!(rows[0].style.box_model.width.unwrap().px,590.);
        assert_eq!(rows[1].fields,1..2);
        assert_eq!(fields.len(),2);
        assert_eq!(buttons.len(),1);
    }
    #[test]
    fn public_html_search_controls_and_hidden_fields() {
        let source=r#"<style>#state_hidden{display:none}</style>
          <form method="post" action="/html/"><input name="state_hidden" id="state_hidden"></form>
          <form method="post" action="/html/"><input name="q" value="cats">
          <select name="kl"><option value="">All Regions</option><option value="ru" selected>Russia</option></select>
          <input type="hidden" name="page" value="2"><button>Search</button></form>"#;
        let page=build_page("https://html.duckduckgo.com/html/",source);
        assert!(matches!(&page.blocks[0].kind,Kind::Form{fields,can_submit:true,..}
            if fields[0].value=="cats"&&fields[1].value=="ru"&&fields[2].hidden));
        let ordinary=build_page("https://example.org/",source);
        assert!(matches!(&ordinary.blocks[0].kind,Kind::Form{can_submit:false,..}));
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
        assert!(count <= 100);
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
