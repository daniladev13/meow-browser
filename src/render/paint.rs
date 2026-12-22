use super::*;
use crate::css::{DisplayMode, FlexDirection, GridTrack, ObjectFit, Overflow, Position};
use egui::{self, Color32, RichText, TextureHandle};
use std::collections::HashMap;

fn replaced_size(style:&Style, intrinsic:egui::Vec2, available:f32)->egui::Vec2{
    let b=style.box_model;
    let ratio=style.aspect_ratio.unwrap_or(intrinsic.x.max(1.)/intrinsic.y.max(1.));
    let height=b.height.filter(|v|v.fraction==0.).map(|v|v.px);
    let mut width=b.width.map(|v|v.resolve(available)).or(style.width).or_else(||height.map(|h|h*ratio)).unwrap_or(intrinsic.x);
    if let Some(max)=b.max_width{width=width.min(max.resolve(available))}
    if let Some(min)=b.min_width{width=width.max(min.resolve(available))}
    width=width.clamp(1.,available.max(1.));
    let mut height=height.unwrap_or(width/ratio);
    if let Some(max)=b.max_height.filter(|v|v.fraction==0.){height=height.min(max.px)}
    if let Some(min)=b.min_height.filter(|v|v.fraction==0.){height=height.max(min.px)}
    egui::vec2(width,height.clamp(1.,4096.))
}

fn fitted_image(frame:egui::Rect,intrinsic:egui::Vec2,fit:ObjectFit,position:[f32;2])->(egui::Rect,egui::Rect){
    let intrinsic=intrinsic.max(egui::Vec2::splat(1.));
    let scale=frame.size()/intrinsic;
    let size=match fit{
        ObjectFit::Fill=>frame.size(),
        ObjectFit::Contain=>intrinsic*scale.min_elem(),
        ObjectFit::Cover=>intrinsic*scale.max_elem(),
        ObjectFit::None=>intrinsic,
        ObjectFit::ScaleDown=>intrinsic*scale.min_elem().min(1.),
    };
    let origin=frame.min+(frame.size()-size)*egui::vec2(position[0],position[1]);
    let object=egui::Rect::from_min_size(origin,size);
    let visible=object.intersect(frame);
    let uv=egui::Rect::from_min_max(egui::pos2((visible.min.x-origin.x)/size.x,(visible.min.y-origin.y)/size.y),egui::pos2((visible.max.x-origin.x)/size.x,(visible.max.y-origin.y)/size.y));
    (visible,uv)
}

fn paint_replaced_image(ui:&egui::Ui,texture:&TextureHandle,frame:egui::Rect,style:&Style,default_fit:ObjectFit){
    let (visible,uv)=fitted_image(frame,texture.resolution_vec2(),style.object_fit.unwrap_or(default_fit),style.object_position.unwrap_or([0.5,0.5]));
    if visible.is_positive(){egui::Image::new((texture.id(),visible.size())).uv(uv).corner_radius(style.radius).paint_at(ui,visible);}
}

fn intrinsic_width(ui:&egui::Ui,block:&Block,available:f32,depth:usize)->f32{
    if depth>24{return 0.}
    let style=&block.style;
    if let Some(width)=style.box_model.width{return width.resolve(available).max(0.)}
    let content=match &block.kind{
        Kind::Text=>{
            let mut job=egui::text::LayoutJob::default();
            for run in &block.runs{rich_run(run).append_to(&mut job,ui.style(),egui::FontSelection::Default,egui::Align::Center);}
            ui.fonts_mut(|fonts|fonts.layout_job(job).size().x)
        }
        Kind::Group(children)=>{
            let widths=children.iter().map(|kid|intrinsic_width(ui,kid,available,depth+1));
            if style.display==DisplayMode::Flex&&style.flex_direction==FlexDirection::Row{widths.sum::<f32>()+style.gap*children.len().saturating_sub(1) as f32}
            else{widths.fold(0.,f32::max)}
        }
        Kind::Svg(svg)=>svg.width,
        Kind::Button{label,..}=>ui.fonts_mut(|fonts|fonts.layout_no_wrap(label.clone(),egui::FontId::proportional(style.size.unwrap_or(14.)),Color32::BLACK).size().x)+20.,
        Kind::Image{..}=>style.width.unwrap_or(160.),
        Kind::Media{video,..}=>style.width.unwrap_or(if *video{320.}else{240.}),
        Kind::Form{fields,buttons,..}=>fields.iter().filter(|field|!field.hidden).map(|field|field.width.max(60.)).sum::<f32>()+80.*buttons.len() as f32,
        _=>0.,
    };
    let metrics=crate::css::geometry::box_metrics(style,available);
    let extra=metrics.padding[1]+metrics.padding[3]+metrics.margin[1]+metrics.margin[3]+metrics.border[1]+metrics.border[3];
    (content+extra).max(0.)
}

fn flex_rows(kids:&[Block],available:f32,gap:f32,wrap:bool,mut intrinsic:impl FnMut(&Block)->f32)->Vec<(Vec<usize>,Vec<f32>)>{
    if kids.is_empty(){return Vec::new()}
    let available=available.max(1.);
    let bases:Vec<f32>=kids.iter().map(|kid|kid.style.flex_basis
        .or(kid.style.box_model.width).map(|v|v.resolve(available))
        .unwrap_or_else(||intrinsic(kid)).clamp(0.,8192.)).collect();
    let mut rows:Vec<Vec<usize>>=vec![Vec::new()];
    let mut used=0.;
    for (index,&basis) in bases.iter().enumerate(){
        let needed=basis+if rows.last().is_some_and(|r|!r.is_empty()){gap}else{0.};
        if wrap&&!rows.last().is_some_and(Vec::is_empty)&&used+needed>available{
            rows.push(Vec::new());used=0.;
        }
        used+=basis+if rows.last().is_some_and(|r|!r.is_empty()){gap}else{0.};
        rows.last_mut().expect("flex row exists").push(index);
    }
    let mut output=Vec::with_capacity(rows.len());
    for row in rows{
        let mut widths:Vec<f32>=row.iter().map(|&i|bases[i]).collect();
        let room=available-gap*widths.len().saturating_sub(1) as f32;
        let mut frozen=vec![false;row.len()];
        let growing=room>=widths.iter().sum::<f32>();
        for _ in 0..row.len(){
            let free=room-widths.iter().sum::<f32>();
            let factors:Vec<f32>=row.iter().enumerate().map(|(j,&i)|if frozen[j]{0.}else if growing{kids[i].style.flex_grow}else{kids[i].style.flex_shrink*bases[i]}).collect();
            let total=factors.iter().sum::<f32>();
            if total<=0.{break}
            let mut clamped=false;
            for (j,&i) in row.iter().enumerate(){
                if frozen[j]{continue}
                let model=&kids[i].style.box_model;
                let min=model.min_width.map(|v|v.resolve(available)).unwrap_or(0.).max(0.);
                let max=model.max_width.map(|v|v.resolve(available)).unwrap_or(8192.).max(min);
                let next=widths[j]+free*factors[j]/total;
                let limit=next.clamp(min,max);
                if (next-limit).abs()>0.01{frozen[j]=true;clamped=true;widths[j]=limit}
            }
            if !clamped{
                for (width,factor) in widths.iter_mut().zip(factors){*width=(*width+free*factor/total).max(0.)}
                break
            }
        }
        output.push((row,widths));
    }
    output
}

fn grid_widths(style:&Style,available:f32,items:usize)->Vec<f32>{
    let mut tracks=Vec::new();
    for track in style.grid_columns.iter().copied(){
        if let GridTrack::AutoRepeat(min,fr,fit)=track{
            let min_size=min.resolve(available).max(1.);
            let count=((available+style.gap)/(min_size+style.gap)).floor().clamp(1.,12.) as usize;
            let count=if fit{count.min(items.max(1))}else{count};
            tracks.extend(std::iter::repeat_n(if fr>0.{GridTrack::MinFraction(min,fr)}else{GridTrack::Fixed(min)},count));
        }else{tracks.push(track)}
        if tracks.len()>=12{break}
    }
    tracks.truncate(12);
    if tracks.is_empty(){tracks.push(GridTrack::Fraction(1.))}
    if let Some(row)=style.grid_areas.first(){tracks.resize(tracks.len().max(row.len()),GridTrack::Fraction(1.));}
    let mut widths=vec![0.;tracks.len()];
    let mut flexible=vec![0.;tracks.len()];
    let has_fraction=tracks.iter().any(|t|matches!(t,GridTrack::Fraction(v)|GridTrack::MinFraction(_,v) if *v>0.));
    for (i,track) in tracks.iter().enumerate(){
        match track{
            GridTrack::Fixed(v)=>widths[i]=v.resolve(available).max(0.),
            GridTrack::Fraction(fr)=>flexible[i]=*fr,
            GridTrack::MinFraction(min,fr)=>{widths[i]=min.resolve(available).max(0.);flexible[i]=*fr;},
            GridTrack::Auto if !has_fraction=>flexible[i]=1.,
            _=>{}
        }
    }
    let mut room=(available-style.gap*tracks.len().saturating_sub(1) as f32).max(0.);
    for (width,fr) in widths.iter().zip(&flexible){if *fr==0.{room-=width}}
    // Freeze flexible tracks whose minimum exceeds their fraction of the space.
    for _ in 0..tracks.len(){
        let total=flexible.iter().sum::<f32>();
        if total<=0.{break}
        let unit=room.max(0.)/total.max(1.);
        let mut froze=false;
        for (width,fr) in widths.iter().zip(&mut flexible){
            if *fr>0.&&*width>unit**fr{room-=width;*fr=0.;froze=true}
        }
        if !froze{for (width,fr) in widths.iter_mut().zip(&flexible){if *fr>0.{*width=unit**fr}}break}
    }
    widths
}

/// Place explicitly named grid items in their template cells. Unnamed items
/// fill remaining cells in source order. A wide item occupies its full span.
fn grid_rows(style:&Style,kids:&[Block],columns:usize)->Vec<Vec<(usize,usize,usize)>>{
    let mut occupied=vec![vec![false;columns];style.grid_areas.len().max(1)];
    let mut rows=vec![Vec::new();occupied.len()];
    let mut automatic=Vec::new();
    for (index,kid) in kids.iter().enumerate(){
        let area=kid.style.grid_area.as_deref();
        let location=area.and_then(|name|style.grid_areas.iter().enumerate().find_map(|(r,row)|row.iter().position(|cell|cell==name).map(|c|(r,c))));
        if let Some((r,c))=location.filter(|&(r,c)|r<occupied.len()&&c<columns&&!occupied[r][c]){
            let span=style.grid_areas[r][c..].iter().take_while(|cell|Some(cell.as_str())==area).count().min(columns-c);
            for (row,template) in occupied.iter_mut().zip(&style.grid_areas).skip(r){
                for (slot,name) in row.iter_mut().zip(template){if Some(name.as_str())==area{*slot=true}}
            }
            rows[r].push((index,c,span.max(1)));
        }else{automatic.push(index);}
    }
    for index in automatic{
        let next=occupied.iter().enumerate().find_map(|(r,row)|row.iter().position(|used|!*used).map(|c|(r,c)));
        let (r,c)=next.unwrap_or_else(||{occupied.push(vec![false;columns]);rows.push(Vec::new());(rows.len()-1,0)});
        occupied[r][c]=true;rows[r].push((index,c,1));
    }
    for row in &mut rows{row.sort_by_key(|&(_,c,_)|c);}
    rows
}

fn draw_border(ui: &egui::Ui, rect: egui::Rect, style: &Style) {
    if style.radius>0.&&style.border_width.iter().all(|v|*v==style.border_width[0])
        &&style.border_color.iter().all(|v|*v==style.border_color[0]){
        if style.border_width[0]>0.{
            ui.painter().rect_stroke(rect,style.radius,egui::Stroke::new(style.border_width[0],style.border_color[0].or(style.fg).unwrap_or(Color32::BLACK)),egui::StrokeKind::Inside);
        }
        return;
    }
    let edges=[
        (egui::pos2(rect.left(),rect.top()),egui::pos2(rect.right(),rect.top())),
        (egui::pos2(rect.right(),rect.top()),egui::pos2(rect.right(),rect.bottom())),
        (egui::pos2(rect.right(),rect.bottom()),egui::pos2(rect.left(),rect.bottom())),
        (egui::pos2(rect.left(),rect.bottom()),egui::pos2(rect.left(),rect.top())),
    ];
    for (i,(a,b)) in edges.into_iter().enumerate() {
        let width=style.border_width[i].clamp(0.,32.);
        if width>0. {
            ui.painter().line_segment([a,b],egui::Stroke::new(width,style.border_color[i].or(style.fg).unwrap_or(Color32::BLACK)));
        }
    }
}

fn positioned_rect(containing: egui::Rect, style: &Style) -> egui::Rect {
    let m = crate::css::geometry::box_metrics(style, containing.width());
    let horizontal_extra = m.padding[1] + m.padding[3] + m.border[1] + m.border[3];
    let vertical_extra = m.padding[0] + m.padding[2] + m.border[0] + m.border[2];
    let left = style.inset[3].map(|v| v.resolve(containing.width()).clamp(-8192., 8192.));
    let right = style.inset[1].map(|v| v.resolve(containing.width()).clamp(-8192., 8192.));
    let top = style.inset[0].map(|v| v.resolve(containing.height()).clamp(-8192., 8192.));
    let bottom = style.inset[2].map(|v| v.resolve(containing.height()).clamp(-8192., 8192.));
    let explicit_width = style.box_model.width.is_some() || style.width.is_some();
    let outer_width = if explicit_width {
        m.content_width + horizontal_extra
    } else if let (Some(left), Some(right)) = (left, right) {
        (containing.width() - left - right - m.margin[1] - m.margin[3]).max(horizontal_extra + 1.)
    } else {
        320_f32.min((containing.width() - m.margin[1] - m.margin[3]).max(horizontal_extra + 1.))
    };
    let content_width = (outer_width - horizontal_extra).max(1.);
    let outer_height = m.fixed_height
        .map(|height| height + vertical_extra)
        .unwrap_or_else(|| match (top,bottom) { (Some(t),Some(b))=>(containing.height()-t-b).max(1.), (_,Some(_))=>120., _=>containing.height().max(1.) });
    let x = left.map_or_else(
        || right.map_or(containing.left(), |v| containing.right() - v - outer_width),
        |v| containing.left() + v,
    );
    let y = top.map_or_else(
        || bottom.map_or(containing.top(), |v| containing.bottom() - v - outer_height),
        |v| containing.top() + v,
    );
    egui::Rect::from_min_size(
        egui::pos2(x, y),
        egui::vec2(content_width + horizontal_extra, outer_height.max(1.)),
    )
}

fn layer_color(stops:&[(f32,Color32)],offset:f32)->Color32{
    let first=stops[0];if offset<=first.0{return first.1}
    for pair in stops.windows(2){
        let (a,b)=(pair[0],pair[1]);
        if offset<=b.0{
            let t=((offset-a.0)/(b.0-a.0).max(f32::EPSILON)).clamp(0.,1.);
            let mut channels=[0;4];for i in 0..4{channels[i]=(f32::from(a.1.to_array()[i])*(1.-t)+f32::from(b.1.to_array()[i])*t).round() as u8}
            return Color32::from_rgba_premultiplied(channels[0],channels[1],channels[2],channels[3]);
        }
    }
    stops.last().unwrap().1
}
fn background_shapes(rect:egui::Rect,layers:&[crate::css::background::Layer],textures:&HashMap<String,TextureHandle>,viewport:egui::Rect)->Vec<egui::Shape>{
    use crate::css::background::{Image,Size};
    use egui::{Mesh,Pos2,Rect,Vec2,epaint::{Vertex,WHITE_UV}};
    let mut shapes=Vec::new();if rect.width()<=0.||rect.height()<=0.{return shapes}
    for layer in layers.iter().rev(){
        let area=if layer.fixed{viewport}else{rect};
        if area.width()<=0.||area.height()<=0.{continue}
        if let Image::Url(url)=&layer.image{
            let Some(texture)=textures.get(url)else{continue};
            let intrinsic=texture.resolution_vec2();
            if intrinsic.x<=0.||intrinsic.y<=0.{continue}
            let size=match layer.size{
                Size::Auto=>intrinsic,
                Size::Cover|Size::Contain=>{
                    let x=area.width()/intrinsic.x;let y=area.height()/intrinsic.y;
                    intrinsic*if layer.size==Size::Cover{x.max(y)}else{x.min(y)}
                }
                Size::Dimensions(w,h)=>{
                    let w=w.map(|v|v.resolve(area.width()));let h=h.map(|v|v.resolve(area.height()));
                    Vec2::new(w.or_else(||h.map(|h|h*intrinsic.x/intrinsic.y)).unwrap_or(intrinsic.x),
                        h.unwrap_or_else(||w.map(|w|w*intrinsic.y/intrinsic.x).unwrap_or(intrinsic.y)))
                }
            };
            if size.x<1.||size.y<1.||!size.x.is_finite()||!size.y.is_finite(){continue}
            let mut origin=area.min+Vec2::new(layer.position[0].resolve(area.width()-size.x),layer.position[1].resolve(area.height()-size.y));
            if layer.repeat[0]{origin.x=rect.left()-(rect.left()-origin.x).rem_euclid(size.x)}
            if layer.repeat[1]{origin.y=rect.top()-(rect.top()-origin.y).rem_euclid(size.y)}
            let mut mesh=Mesh::with_texture(texture.id());let mut y=origin.y;let mut count=0;
            while y<rect.bottom()&&count<128{
                let mut x=origin.x;
                while x<rect.right()&&count<128{
                    let tile=Rect::from_min_size(Pos2::new(x,y),size);let visible=tile.intersect(rect);
                    if visible.is_positive(){
                        let uv=Rect::from_min_max(Pos2::new((visible.left()-x)/size.x,(visible.top()-y)/size.y),
                            Pos2::new((visible.right()-x)/size.x,(visible.bottom()-y)/size.y));
                        mesh.add_rect_with_uv(visible,uv,Color32::WHITE);count+=1;
                    }
                    if !layer.repeat[0]{break} x+=size.x;
                }
                if !layer.repeat[1]||!layer.repeat[0]&&origin.x>=rect.right(){break}
                y+=size.y;
            }
            if !mesh.indices.is_empty(){shapes.push(egui::Shape::mesh(mesh));}
        }else{
            let mut mesh=Mesh::default();
            let steps=16u32;
            for row in 0..=steps{
                for col in 0..=steps{
                    let pos=Pos2::new(rect.left()+rect.width()*col as f32/steps as f32,rect.top()+rect.height()*row as f32/steps as f32);
                    let (offset,stops)=match &layer.image{
                        Image::Linear{angle,stops}=>{
                            let angle=angle.to_radians();let direction=Vec2::new(angle.sin(),-angle.cos());
                            let extent=(direction.x.abs()*area.width()+direction.y.abs()*area.height()).max(1.);
                            (0.5+(pos-area.center()).dot(direction)/extent,stops)
                        }
                        Image::Radial{center,stops}=>{
                            let middle=Pos2::new(area.left()+center[0]*area.width(),area.top()+center[1]*area.height());
                            let rx=(middle.x-area.left()).abs().max((area.right()-middle.x).abs()).max(1.);
                            let ry=(middle.y-area.top()).abs().max((area.bottom()-middle.y).abs()).max(1.);
                            (((pos.x-middle.x)/rx).hypot((pos.y-middle.y)/ry)/std::f32::consts::SQRT_2,stops)
                        }
                        _=>unreachable!(),
                    };
                    mesh.vertices.push(Vertex{pos,uv:WHITE_UV,color:layer_color(stops,offset)});
                    if row<steps&&col<steps{
                        let index=row*(steps+1)+col;let bottom=index+steps+1;
                        mesh.indices.extend([index,index+1,bottom,bottom,index+1,bottom+1]);
                    }
                }
            }
            shapes.push(egui::Shape::mesh(mesh));
        }
    }
    shapes
}
fn author_control(style:&Style)->bool{
    style.appearance_none||style.author_background||style.author_border||style.radius>0.||style.shadow!=egui::epaint::Shadow::NONE
}
fn paint_control_background(ui:&egui::Ui,slot:egui::layers::ShapeIdx,rect:egui::Rect,style:&Style,textures:&HashMap<String,TextureHandle>){
    let mut shapes=Vec::new();
    if style.shadow!=egui::epaint::Shadow::NONE{
        shapes.push(egui::Shape::Rect(style.shadow.as_shape(rect,style.radius)));
    }
    if let Some(color)=style.bg{shapes.push(egui::Shape::rect_filled(rect,style.radius,color));}
    shapes.extend(background_shapes(rect,&style.backgrounds,textures,ui.ctx().viewport_rect()));
    ui.painter().set(slot,egui::Shape::Vec(shapes));
    draw_border(ui,rect,style);
}
fn control_size(style:&Style,available:f32,height_reference:f32,default_width:f32,default_height:f32)->egui::Vec2{
    let metrics=crate::css::geometry::box_metrics(style,available);
    let width=if style.box_model.width.is_some()||style.box_model.min_width.is_some()||style.box_model.max_width.is_some(){
        metrics.content_width+metrics.padding[1]+metrics.padding[3]+metrics.border[1]+metrics.border[3]
    }else{default_width+metrics.padding[1]+metrics.padding[3]+metrics.border[1]+metrics.border[3]};
    let extra=metrics.padding[0]+metrics.padding[2]+metrics.border[0]+metrics.border[2];
    let height=style.box_model.height.map(|value|value.resolve(height_reference)+(if style.box_model.border_box{0.}else{extra})).unwrap_or(default_height+extra);
    egui::vec2(width.clamp(1.,available.max(1.)),height.max(metrics.min_height+extra).clamp(1.,900.))
}
fn control_button(ui:&mut egui::Ui,button:&SubmitButton,enabled:bool,available:f32,row_height:f32,textures:&HashMap<String,TextureHandle>)->egui::Response{
    let style=&button.style;
    let custom=author_control(style);
    let font=style.size.unwrap_or(14.);
    let label_width=ui.fonts_mut(|fonts|fonts.layout_no_wrap(button.label.clone(),egui::FontId::proportional(font),Color32::BLACK).size().x);
    let size=control_size(style,available,row_height,if button.icon_only{font}else{label_width+16.},font*1.4);
    let has_image=button.icon_only&&style.backgrounds.iter().any(|layer|matches!(&layer.image,crate::css::background::Image::Url(url) if textures.contains_key(url)));
    let search_icon=button.icon_only&&!has_image&&button.label.eq_ignore_ascii_case("search");
    let label=if button.icon_only{""}else{&button.label};
    let slot=custom.then(||ui.painter().add(egui::Shape::Noop));
    let mut widget=egui::Button::new(egui::RichText::new(label).size(font).color(style.fg.unwrap_or(Color32::BLACK))).min_size(size);
    if custom{widget=widget.frame(false);}
    let response=ui.add_enabled(enabled,widget).on_hover_text(&button.label);
    if let Some(slot)=slot{paint_control_background(ui,slot,response.rect,style,textures);}
    if search_icon{
        let center=response.rect.center()-egui::vec2(1.5,1.5);
        let stroke=egui::Stroke::new(1.75,style.fg.unwrap_or(Color32::GRAY));
        ui.painter().circle_stroke(center,6.0,stroke);
        ui.painter().line_segment([center+egui::vec2(4.,4.),center+egui::vec2(8.,8.)],stroke);
    }
    response
}

fn rich_run(run:&Run)->RichText{
    let style=&run.style;
    let size=style.size.unwrap_or(16.);
    let mut text=RichText::new(&run.text).size(size).line_height(style.line_height.map(|v|v.resolve(size).max(1.)));
    if style.bold{text=text.strong()}
    if style.italic{text=text.italics()}
    if style.mono{text=text.monospace()}
    if style.underline{text=text.underline()}
    if style.strike{text=text.strikethrough()}
    if let Some(color)=style.fg{text=text.color(color)}
    if let Some(color)=style.bg{text=text.background_color(color)}
    text
}

fn run_wrap_mode(white_space: crate::css::WhiteSpace) -> egui::TextWrapMode {
    if white_space.wraps() {
        egui::TextWrapMode::Wrap
    } else {
        egui::TextWrapMode::Extend
    }
}

fn wraps_runs(runs: &[Run]) -> bool {
    runs.iter().any(|run| run.style.white_space.wraps())
}

fn flex_cross_axis(align_items: i8) -> (egui::Align, bool) {
    match align_items {
        1 => (egui::Align::Center, false),
        2 => (egui::Align::Max, false),
        3 => (egui::Align::Min, true),
        4 => (egui::Align::Min, false),
        _ => (egui::Align::Min, true),
    }
}

pub struct View<'a> {
    pub textures: &'a HashMap<String, TextureHandle>,
    pub query: &'a str,
    pub target: Option<String>,
    pub event: Option<u32>,
    pub interactive: bool,
    pub clicked: Option<String>,
    pub media: Option<(String,bool)>,
    pub matches: usize,
    pub selected: usize,
    pub seek: bool,
}
impl View<'_> {
    pub fn show(&mut self, ui: &mut egui::Ui, page: &mut Page) {
        let vp=ui.ctx().viewport_rect().size();
        let viewport=crate::css::Viewport::new(vp.x,vp.y).with_color_scheme(page.viewport.color_scheme);
        super::layout::reflow(page,viewport);
        if let Some(background) = page.canvas_bg {
            ui.painter().rect_filled(ui.clip_rect(), 0., background);
        }
        if !page.canvas_background.is_empty(){
            let rect=ui.clip_rect();
            for shape in background_shapes(rect,&page.canvas_background,self.textures,ui.ctx().viewport_rect()){ui.painter().add(shape);}
        }
        ui.spacing_mut().item_spacing.y = 0.;
        self.draw(ui, &mut page.blocks);
    }
    fn draw(&mut self, ui: &mut egui::Ui, blocks: &mut [Block]) {
        let containing_block = ui.available_rect_before_wrap();
        let mut order: Vec<usize> = (0..blocks.len()).collect();
        order.sort_by_key(|&i| {
            let style = &blocks[i].style;
            let out_of_flow = matches!(style.position, Position::Absolute | Position::Fixed);
            (out_of_flow, if out_of_flow { style.z_index.unwrap_or(0) } else { 0 }, i)
        });
        for i in order {
            let b = &mut blocks[i];
            let old_clip=ui.clip_rect();
            let old_opacity=ui.opacity();
            if self.target.is_some() && self.target == b.anchor {
                ui.scroll_to_cursor(Some(egui::Align::Min));
                self.target = None
            }
            let out_of_flow = matches!(b.style.position, Position::Absolute | Position::Fixed);
            let position = b.style.position;
            let mut draw = |ui: &mut egui::Ui| ui.push_id(i, |ui| {
                let s = &b.style;
                if let Some(opacity)=s.opacity {ui.multiply_opacity(opacity);}
                match &mut b.kind {
                    Kind::Button {
                        id,
                        label,
                        disabled,
                    } => {
                        let mut button = egui::Button::new(
                            egui::RichText::new(&*label)
                                .size(s.size.unwrap_or(15.))
                                .color(s.fg.unwrap_or(Color32::WHITE)),
                        )
                        .fill(s.bg.unwrap_or(Color32::from_rgb(26, 28, 32)))
                        .min_size(egui::vec2(110., 36.));
                        if s.radius > 0. {
                            button = button.corner_radius(s.radius)
                        }
                        if ui
                            .add_enabled(self.interactive && !*disabled, button)
                            .clicked()
                        {
                            self.event = Some(*id)
                        }
                    }

                    Kind::Rule => {
                        ui.separator();
                    }
                    Kind::Group(kids) => {
                        let m=crate::css::geometry::box_metrics(s,ui.available_width());
                        let [top,right,bottom,left]=m.padding;
                        let [bt,br,bb,bl]=m.border;
                        ui.add_space(m.margin[0]);
                        ui.allocate_ui_with_layout(egui::vec2(ui.available_width(),0.),egui::Layout::left_to_right(egui::Align::Min),|ui|{
                            ui.spacing_mut().item_spacing.x=0.;
                            ui.add_space(m.margin[3]);
                            let mut background_slot=None;
                            let response=ui.vertical(|ui| {egui::Frame::new()
                                .fill(s.bg.unwrap_or(Color32::TRANSPARENT))
                                .corner_radius(s.radius).shadow(s.shadow).show(ui,|ui|{
                                    if !s.backgrounds.is_empty(){let painter=ui.painter().clone();let slot=painter.add(egui::Shape::Noop);background_slot=Some((painter,slot));}
                                    let spacing=ui.spacing().item_spacing;
                                    ui.spacing_mut().item_spacing=egui::Vec2::ZERO;
                                    ui.add_space(top+bt);
                                    ui.allocate_ui_with_layout(egui::vec2(ui.available_width(),0.),egui::Layout::left_to_right(egui::Align::Min),|ui|{
                                    ui.add_space(left+bl);
                                    let width=m.content_width.min(ui.available_width()).max(1.);
                                    ui.allocate_ui_with_layout(egui::vec2(width,m.min_height),egui::Layout::top_down(egui::Align::Min),|ui|{
                                    ui.spacing_mut().item_spacing=spacing;
                                    ui.set_width(width);
                                    ui.set_min_height(m.min_height);
                                    let mut draw_children=|ui:&mut egui::Ui| {
                                        if s.display==DisplayMode::Flex && s.flex_direction==FlexDirection::Column {
                                            let count=kids.len();
                                            let (align,stretch)=flex_cross_axis(s.align_items);
                                            for (index,kid) in kids.iter_mut().enumerate() {
                                                let layout=egui::Layout::top_down(align).with_cross_justify(stretch);
                                                ui.allocate_ui_with_layout(egui::vec2(width,0.),layout,|cell| self.draw(cell,std::slice::from_mut(kid)));
                                                if index+1<count{ui.add_space(s.gap);}
                                            }
                                        } else if s.display==DisplayMode::Flex {
                                            let rows=flex_rows(kids,width,s.gap,s.flex_wrap,|kid|intrinsic_width(ui,kid,width,0));
                                            let (align,stretch)=flex_cross_axis(s.align_items);
                                            for (row_index,(indices,widths)) in rows.iter().enumerate() {
                                                let start=widths.iter().map(|w|w+s.gap).sum::<f32>()-s.gap;
                                                let spare=(width-start).max(0.);
                                                let mut between=s.gap;
                                                let lead=match s.justify_content {
                                                    1=>spare/2.,2=>spare,3 if widths.len()>1=>{between+=spare/(widths.len()-1) as f32;0.},
                                                    4 if !widths.is_empty()=>{between+=spare/widths.len() as f32;spare/(2.*widths.len() as f32)},
                                                    5 if !widths.is_empty()=>{let space=spare/(widths.len()+1) as f32;between+=space;space},_=>0.
                                                };
                                                ui.push_id(row_index,|ui|{
                                                    let row_height=if rows.len()==1{m.fixed_height.unwrap_or(0.)}else{0.};
                                                    let cross_stretch=stretch&&rows.len()==1&&m.fixed_height.is_some();
                                                    let layout=egui::Layout::left_to_right(align)
                                                        .with_cross_justify(cross_stretch);
                                                    ui.allocate_ui_with_layout(egui::vec2(width,row_height),layout,|ui|{
                                                        ui.add_space(lead);
                                                        for (item_index,(&child_index,&w)) in indices.iter().zip(widths).enumerate() {
                                                            if item_index>0 {ui.add_space(between);}
                                                            ui.allocate_ui_with_layout(egui::vec2(w.max(1.),0.),egui::Layout::top_down(egui::Align::Min),|cell|self.draw(cell,std::slice::from_mut(&mut kids[child_index])));
                                                        }
                                                    });
                                                });
                                                ui.add_space(s.gap);
                                            }
                                        } else if s.display==DisplayMode::Grid {
                                            let widths=grid_widths(s,width,kids.len());
                                            let cols=widths.len().max(1);
                                            let rows=grid_rows(s,kids,cols);
                                            for (row_index,row) in rows.iter().enumerate(){
                                                if row.is_empty(){continue}
                                                ui.push_id(row_index,|ui|{
                                                    ui.allocate_ui_with_layout(egui::vec2(width,0.),egui::Layout::left_to_right(egui::Align::Min),|ui|{
                                                        let mut cursor=0;
                                                        for &(index,column,span) in row{
                                                            if column>cursor{
                                                                ui.add_space(widths[cursor..column].iter().sum::<f32>()+s.gap*(column-cursor+usize::from(cursor>0)) as f32);
                                                            }else if cursor>0{ui.add_space(s.gap);}
                                                            let cell_width=widths[column..column+span].iter().sum::<f32>()+s.gap*span.saturating_sub(1) as f32;
                                                            ui.allocate_ui_with_layout(egui::vec2(cell_width.max(1.),0.),egui::Layout::top_down(egui::Align::Min),|cell|self.draw(cell,std::slice::from_mut(&mut kids[index])));
                                                            cursor=column+span;
                                                        }
                                                    });
                                                });
                                                ui.add_space(s.gap);
                                            }
                                        } else if s.columns>0 {
                                            let cols=s.columns.min(kids.len()).min((width/(105.+s.gap)) as usize).max(1);
                                            ui.spacing_mut().item_spacing=egui::vec2(s.gap,s.gap);
                                            for (idx,row) in kids.chunks_mut(cols).enumerate(){
                                                ui.push_id(idx,|ui|ui.columns(cols,|cells|{
                                                    for (cell,kid) in cells.iter_mut().zip(row){self.draw(cell,std::slice::from_mut(kid));}
                                                }));
                                            }
                                        } else {self.draw(ui,kids)}
                                    };
                                    match s.overflow {
                                        Overflow::Scroll|Overflow::Auto if m.fixed_height.is_some()||s.box_model.max_height.is_some()=> {
                                            let max_height=m.fixed_height.or_else(||s.box_model.max_height.filter(|v|v.fraction==0.).map(|v|v.px)).unwrap_or(ui.available_height()).max(1.);
                                            let old=ui.clip_rect();
                                            egui::ScrollArea::vertical().max_height(max_height).show(ui,|ui|draw_children(ui));
                                            ui.set_clip_rect(old);
                                        }
                                        Overflow::Hidden if m.fixed_height.is_some()=>{
                                            let height=m.fixed_height.unwrap_or_default();
                                            let (rect,_)=ui.allocate_exact_size(egui::vec2(width,height),egui::Sense::hover());
                                            let old=ui.clip_rect();
                                            let mut clipped=ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(egui::Layout::top_down(egui::Align::Min)));
                                            clipped.set_clip_rect(old.intersect(rect));
                                            draw_children(&mut clipped);
                                            clipped.set_clip_rect(old);
                                            ui.set_clip_rect(old);
                                        }
                                        _=>draw_children(ui)
                                    }
                                    });
                                    ui.add_space(right+br);
                                    });
                                    ui.add_space(bottom+bb);
                                })});
                            if let Some((painter,slot))=background_slot{
                                let shapes=background_shapes(response.inner.response.rect,&s.backgrounds,self.textures,ui.ctx().viewport_rect());
                                painter.set(slot,egui::Shape::Vec(shapes));
                            }
                            draw_border(ui,response.inner.response.rect,s);
                            ui.add_space(m.margin[1]);
                        });
                        ui.add_space(m.margin[2]);
                    }
                    Kind::Image { src, alt } => {
                        if let Some(tex) = self.textures.get(src) {
                            let available=ui.available_width();
                            let size=replaced_size(s,tex.resolution_vec2(),available);
                            let align=match s.align{1=>egui::Align::Center,2=>egui::Align::Max,_=>egui::Align::Min};
                            let response=ui.allocate_ui_with_layout(egui::vec2(available,size.y),egui::Layout::top_down(align),|ui|{
                                let (rect,response)=ui.allocate_exact_size(size,egui::Sense::click());
                                if let Some(bg)=s.bg{ui.painter().rect_filled(rect,s.radius,bg);}
                                paint_replaced_image(ui,tex,rect,s,ObjectFit::Fill);
                                response.on_hover_text(&*alt)
                            }).inner;
                            if response.clicked() {
                                self.clicked = Some(s.link.as_deref().unwrap_or(src).to_string())
                            }
                            draw_border(ui,response.rect,s);
                        } else if !alt.is_empty() {
                            if let Some(u) = &s.link {
                                if ui.link(&*alt).clicked() {
                                    self.clicked = Some(u.to_string())
                                }
                            } else {
                                ui.weak(&*alt);
                            }
                        }
                    }
                    Kind::Media{source,poster,video}=>{
                        let available=ui.available_width();
                        let size=replaced_size(s,if *video{egui::vec2(640.,360.)}else{egui::vec2(320.,48.)},available);
                        let (width,height)=(size.x,size.y.clamp(20.,1000.));
                        let (rect,response)=ui.allocate_exact_size(egui::vec2(width,height),egui::Sense::click());
                        ui.painter().rect_filled(rect,s.radius.max(4.),Color32::from_rgb(30,32,36));
                        if let Some(texture)=poster.as_ref().and_then(|url|self.textures.get(url)){
                            paint_replaced_image(ui,texture,rect,s,ObjectFit::Contain);
                        }
                        let text=if source.is_some(){if *video{"▶ Play video"}else{"▶ Play audio"}}else{"Streaming media requires additional Web APIs"};
                        ui.painter().rect_filled(egui::Rect::from_center_size(rect.center(),egui::vec2((text.len() as f32*7.+20.).min(width),30.)),4.,Color32::from_black_alpha(190));
                        ui.painter().text(rect.center(),egui::Align2::CENTER_CENTER,text,egui::FontId::proportional(14.),Color32::WHITE);
                        if response.clicked()&&let Some(url)=source{self.media=Some((url.clone(),*video));}
                    }
                    Kind::Svg(svg) => {
                        let available=ui.available_width();
                        let size=replaced_size(s,egui::vec2(svg.width,svg.height),available);
                        let (width,height)=(size.x,size.y);
                        ui.add_space(s.box_model.margin[0].map(|v|v.resolve(available)).unwrap_or(s.margin));
                        let alignment=if s.box_model.auto_margin[1]&&s.box_model.auto_margin[3]||s.align==1{egui::Align::Center}else if s.box_model.auto_margin[3]||s.align==2{egui::Align::Max}else{egui::Align::Min};
                        let rect=ui.allocate_ui_with_layout(egui::vec2(available,height),egui::Layout::top_down(alignment),|ui|ui.allocate_exact_size(egui::vec2(width,height),egui::Sense::hover()).0).inner;
                        ui.add_space(s.box_model.margin[2].map(|v|v.resolve(available)).unwrap_or(s.margin));
                        if let Some(raster)=&svg.raster{
                            let texture=svg.texture.get_or_insert_with(||ui.ctx().load_texture("inline-svg",egui::ImageData::Color(raster.clone()),egui::TextureOptions::LINEAR));
                            paint_replaced_image(ui,texture,rect,s,ObjectFit::Contain);
                            return;
                        }
                        let [vx,vy,vw,vh]=svg.view_box;
                        let scale=(rect.width()/vw).min(rect.height()/vh);
                        let map=|x:f32,y:f32|egui::pos2(rect.left()+(x-vx)*rect.width()/vw,rect.top()+(y-vy)*rect.height()/vh);
                        for shape in &svg.shapes {
                            match shape {
                                SvgShape::Rect{x,y,width,height,fill,stroke,stroke_width}=>{
                                    let r=egui::Rect::from_min_max(map(*x,*y),map(*x+*width,*y+*height));
                                    if let Some(c)=fill{ui.painter().rect_filled(r,0.,*c);}
                                    if let Some(c)=stroke{
                                        let points=[r.left_top(),r.right_top(),r.right_bottom(),r.left_bottom(),r.left_top()];
                                        ui.painter().add(egui::Shape::line(points.to_vec(),egui::Stroke::new(*stroke_width*scale,*c)));
                                    }
                                }
                                SvgShape::Circle{x,y,radius,fill,stroke,stroke_width}=>{
                                    let center=map(*x,*y);
                                    let radius=radius*(rect.width()/vw).min(rect.height()/vh);
                                    if let Some(c)=fill{ui.painter().circle_filled(center,radius,*c);}
                                    if let Some(c)=stroke{ui.painter().circle_stroke(center,radius,egui::Stroke::new(*stroke_width*scale,*c));}
                                }
                                SvgShape::Line{x1,y1,x2,y2,stroke,stroke_width}=>{
                                    ui.painter().line_segment([map(*x1,*y1),map(*x2,*y2)],egui::Stroke::new(*stroke_width*scale,*stroke));
                                }
                                SvgShape::Polygon{points,fill,stroke,stroke_width,closed}=>{
                                    let mut mapped:Vec<_>=points.iter().map(|p|map(p[0],p[1])).collect();
                                    if *closed {
                                        if let Some(c)=fill{ui.painter().add(egui::Shape::convex_polygon(mapped.clone(),*c,egui::Stroke::NONE));}
                                        if !mapped.is_empty(){mapped.push(mapped[0]);}
                                    }
                                    if let Some(c)=stroke{ui.painter().add(egui::Shape::line(mapped,egui::Stroke::new(*stroke_width*scale,*c)));}
                                }
                            }
                        }
                    }
                    Kind::Form { action,fields,buttons,rows,can_submit } => {
                        let mut submit=None;let mut enter=false;let mut selected_radio=None;
                        let align=match s.align{1=>egui::Align::Center,2=>egui::Align::Max,_=>egui::Align::Min};
                        let available=ui.available_width();
                        let m=crate::css::geometry::box_metrics(s,available);
                        let [top,right,bottom,left]=m.padding;
                        let [bt,br,bb,bl]=m.border;
                        let outer_width=(m.content_width+left+right+bl+br).min(available).max(1.);
                        ui.add_space(m.margin[0]);
                        ui.allocate_ui_with_layout(egui::vec2(ui.available_width(),0.),egui::Layout::left_to_right(egui::Align::Min),|ui|{
                            ui.spacing_mut().item_spacing.x=0.;
                            ui.add_space(m.margin[3]);
                            let mut background_slot=None;
                            let response=ui.allocate_ui_with_layout(
                                egui::vec2(outer_width,0.),
                                egui::Layout::top_down(egui::Align::Min),
                                |container| {
                                    container.set_width(outer_width);
                                    egui::Frame::new()
                                        .fill(s.bg.unwrap_or(Color32::TRANSPARENT))
                                        .corner_radius(s.radius)
                                        .shadow(s.shadow)
                                        .show(container,|frame|{
                                            if !s.backgrounds.is_empty(){
                                                let painter=frame.painter().clone();
                                                let slot=painter.add(egui::Shape::Noop);
                                                background_slot=Some((painter,slot));
                                            }
                                            frame.spacing_mut().item_spacing=egui::Vec2::ZERO;
                                            frame.add_space(top+bt);
                                            frame.allocate_ui_with_layout(egui::vec2(frame.available_width(),0.),egui::Layout::left_to_right(egui::Align::Min),|frame|{
                                                frame.add_space(left+bl);
                                                frame.allocate_ui_with_layout(
                                                    egui::vec2(m.content_width,0.),
                                                    egui::Layout::left_to_right(egui::Align::Center)
                                                        .with_main_wrap(true)
                                                        .with_main_align(align),
                                                    |ui|{
                                                        let fallback=FormRow{style:Style::default(),fields:0..fields.len(),buttons:0..buttons.len()};
                                                        let rows=if rows.is_empty(){std::slice::from_ref(&fallback)}else{rows.as_slice()};
                                                        let valid=*can_submit&&fields.iter().all(|f|!f.required||match f.control{
                                                            FieldControl::Checkbox=>f.checked,
                                                            FieldControl::Radio=>fields.iter().any(|v|v.key==f.key&&v.checked),
                                                            _=>!f.value.is_empty(),
                                                        });
                                                        ui.vertical(|ui|{
                                                            for (row_index,row) in rows.iter().enumerate(){
                                                                let metrics=crate::css::geometry::box_metrics(&row.style,m.content_width);
                                                                let row_width=metrics.content_width;
                                                                let row_height=metrics.fixed_height.unwrap_or(20.).max(20.);
                                                                let styled_row=row.style.border_width.iter().any(|v|*v>0.)||row.style.bg.is_some();
                                                                let reserve=buttons.iter().enumerate().filter(|(i,button)|row.buttons.contains(i)&&!matches!(button.style.position,Position::Absolute|Position::Fixed)).map(|(_,button)|{
                                                                    let size=button.style.size.unwrap_or(14.);
                                                                    button.style.box_model.width.map(|v|v.resolve(row_width)).unwrap_or(button.label.chars().count() as f32*size*0.55+16.)
                                                                }).sum::<f32>().min(row_width*0.6);
                                                                ui.add_space(metrics.margin[0]);
                                                                let rect=ui.push_id(row_index,|ui|egui::Frame::new()
                                                                    .fill(row.style.bg.unwrap_or(Color32::TRANSPARENT))
                                                                    .corner_radius(row.style.radius)
                                                                    .shadow(row.style.shadow)
                                                                    .inner_margin(egui::Margin{left:(metrics.padding[3]+metrics.border[3]).clamp(0.,127.) as i8,right:(metrics.padding[1]+metrics.border[1]).clamp(0.,127.) as i8,top:(metrics.padding[0]+metrics.border[0]).clamp(0.,127.) as i8,bottom:(metrics.padding[2]+metrics.border[2]).clamp(0.,127.) as i8})
                                                                    .show(ui,|ui|{
                                                                        ui.allocate_ui_with_layout(egui::vec2(row_width,row_height),egui::Layout::left_to_right(egui::Align::Center).with_main_wrap(true).with_main_align(align),|ui|{
                                                                            for (index,f) in fields.iter_mut().enumerate().filter(|(index,f)|row.fields.contains(index)&&!f.hidden){
                                                                            ui.push_id(index,|ui|{
                                                                                match &f.control {
                                                                                    FieldControl::Select(options)=>{
                                                                                        let label=options.iter().find(|(value,_)|*value==f.value).map(|(_,label)|label.as_str()).unwrap_or("");
                                                                                        if f.style.appearance_none||f.style.author_background{
                                                                                            let fill=f.style.bg.unwrap_or(Color32::TRANSPARENT);
                                                                                            ui.visuals_mut().widgets.inactive.weak_bg_fill=fill;
                                                                                            ui.visuals_mut().widgets.inactive.bg_fill=fill;
                                                                                        }
                                                                                        if f.style.appearance_none||f.style.author_border{
                                                                                            ui.visuals_mut().widgets.inactive.bg_stroke=egui::Stroke::new(f.style.border_width[0],f.style.border_color[0].unwrap_or(Color32::TRANSPARENT));
                                                                                        }
                                                                                        egui::ComboBox::from_id_salt("select").width(f.width.clamp(55.,row_width.max(55.))).selected_text(egui::RichText::new(label).size(f.style.size.unwrap_or(14.)).color(f.style.fg.unwrap_or(Color32::BLACK))).show_ui(ui,|ui|{
                                                                                            for (value,label) in options {f.edited|=ui.selectable_value(&mut f.value,value.clone(),label).changed();}
                                                                                        });
                                                                                    }
                                                                                    FieldControl::Checkbox=>{f.edited|=ui.checkbox(&mut f.checked,&f.hint).changed();}
                                                                                    FieldControl::Radio=>{if ui.radio(f.checked,&f.hint).clicked(){selected_radio=Some(index);}}
                                                                                    FieldControl::Text|FieldControl::Password=>{
                                                                                        let style=&f.style;
                                                                                        let custom=author_control(style);
                                                                                        let room=(row_width-reserve).max(1.);
                                                                                        let font=style.size.unwrap_or(14.);
                                                                                        let metrics=crate::css::geometry::box_metrics(style,room);
                                                                                        let size=control_size(style,room,row_height,f.width,font*1.4);
                                                                                        let slot=custom.then(||ui.painter().add(egui::Shape::Noop));
                                                                                        let mut editor=egui::TextEdit::singleline(&mut f.value)
                                                                                            .password(matches!(f.control,FieldControl::Password))
                                                                                            .font(egui::FontId::proportional(font)).text_color_opt(style.fg)
                                                                                            .hint_text(&f.hint).char_limit(4096).align(egui::Align2::LEFT_CENTER)
                                                                                            .desired_width(size.x).min_size(size);
                                                                                        if custom||styled_row{
                                                                                            editor=editor.frame(egui::Frame::NONE);
                                                                                            let margin=metrics.padding;
                                                                                            editor=editor.margin(egui::Margin{
                                                                                                left:(margin[3]+metrics.border[3]).clamp(0.,127.) as i8,right:(margin[1]+metrics.border[1]).clamp(0.,127.) as i8,
                                                                                                top:(margin[0]+metrics.border[0]).clamp(0.,127.) as i8,bottom:(margin[2]+metrics.border[2]).clamp(0.,127.) as i8});
                                                                                        }
                                                                                        let response=ui.add_sized(size,editor);
                                                                                        if let Some(slot)=slot{paint_control_background(ui,slot,response.rect,style,self.textures);}
                                                                                        else if !styled_row{
                                                                                            let color=if response.has_focus(){Color32::from_rgb(82,154,239)}else{Color32::from_rgb(180,184,190)};
                                                                                            ui.painter().rect_stroke(response.rect,3.,egui::Stroke::new(1.,color),egui::StrokeKind::Inside);
                                                                                        }
                                                                                        f.edited|=response.changed();
                                                                                        enter|=response.lost_focus()&&ui.input(|i|i.key_pressed(egui::Key::Enter));
                                                                                    }
                                                                                };
                                                                            });
                                                                        }
                                                                            for (index,button) in buttons.iter().enumerate().filter(|(index,button)|row.buttons.contains(index)&&!matches!(button.style.position,Position::Absolute|Position::Fixed)){
                                                                                if control_button(ui,button,valid,row_width,row_height,self.textures).clicked(){submit=Some(index);}
                                                                            }
                                                                        });
                                                                    })).inner.response.rect;
                                                                for (index,button) in buttons.iter().enumerate().filter(|(index,button)|row.buttons.contains(index)&&matches!(button.style.position,Position::Absolute|Position::Fixed)){
                                                                    let target=positioned_rect(rect,&button.style);
                                                                    let mut overlay=ui.new_child(egui::UiBuilder::new().id_salt(("button-overlay",index)).max_rect(target).layout(egui::Layout::top_down(egui::Align::Center)));
                                                                    if control_button(&mut overlay,button,valid,target.width(),target.height(),self.textures).clicked(){submit=Some(index);}
                                                                }
                                                                draw_border(ui,rect,&row.style);
                                                                ui.add_space(metrics.margin[2]);
                                                            }
                                                        });
                                                        if let Some(index)=selected_radio{
                                                            let key=fields[index].key.clone();
                                                            for (i,f) in fields.iter_mut().enumerate(){if f.key==key&&matches!(f.control,FieldControl::Radio){f.checked=i==index;f.edited=true;}}
                                                        }
                                                        if enter&&valid&&!buttons.is_empty(){submit=Some(0);}
                                                    },
                                                );
                                                frame.add_space(right+br);
                                            });
                                            frame.add_space(bottom+bb);
                                        })
                                },
                            );
                            let rect=response.inner.response.rect;
                            if let Some((painter,slot))=background_slot{
                                let shapes=background_shapes(rect,&s.backgrounds,self.textures,ui.ctx().viewport_rect());
                                painter.set(slot,egui::Shape::Vec(shapes));
                            }
                            draw_border(ui,rect,s);
                            ui.add_space(m.margin[1]);
                        });
                        ui.add_space(m.margin[2]);
                        if let Some(index)=submit&&let Ok(mut target)=url::Url::parse(action){
                            target.set_query(None);
                            for f in fields.iter().filter(|f|!f.key.is_empty()&&(!matches!(f.control,FieldControl::Checkbox|FieldControl::Radio)||f.checked)){
                                target.query_pairs_mut().append_pair(&f.key,&f.value);
                            }
                            let button=&buttons[index];
                            if !button.key.is_empty(){target.query_pairs_mut().append_pair(&button.key,&button.value);}
                            self.clicked=Some(target.into());
                        }
                    }
                    Kind::Text => {
                        let align = b.runs.first().map_or(0, |r| r.style.align);
                        if self.query.is_empty()&&b.runs.iter().all(|run|run.style.link.is_none()&&run.style.opacity.is_none()) {
                            let align=match align{1=>egui::Align::Center,2=>egui::Align::Max,_=>egui::Align::Min};
                            let wrap_mode=if b.runs.iter().all(|run|!run.style.white_space.wraps()){
                                egui::TextWrapMode::Extend
                            }else{egui::TextWrapMode::Wrap};
                            let mut job=egui::text::LayoutJob::default();job.halign=align;
                            for run in &b.runs{rich_run(run).append_to(&mut job,ui.style(),egui::FontSelection::Default,egui::Align::Center);}
                            ui.allocate_ui_with_layout(egui::vec2(ui.available_width(),0.),egui::Layout::top_down(align),|ui|{
                                ui.add(egui::Label::new(job).halign(align).wrap_mode(wrap_mode));
                            });
                            return;
                        }
                        let layout = egui::Layout::left_to_right(egui::Align::Center)
                            .with_main_wrap(wraps_runs(&b.runs))
                            .with_main_align(match align {
                                1 => egui::Align::Center,
                                2 => egui::Align::Max,
                                _ => egui::Align::Min,
                            });
                        ui.allocate_ui_with_layout(
                            egui::vec2(ui.available_width(), 0.),
                            layout,
                            |ui| {
                                ui.spacing_mut().item_spacing.x = 0.;
                                for run in &b.runs {
                                    let st = &run.style;
                                    let mut txt=rich_run(run);
                                    let hit = !self.query.is_empty()
                                        && run.text.to_lowercase().contains(self.query);
                                    let focused = hit && self.matches == self.selected;
                                    if hit {
                                        self.matches += 1;
                                        txt =
                                            txt.color(Color32::BLACK).background_color(if focused {
                                                Color32::from_rgb(255, 175, 72)
                                            } else {
                                                Color32::from_rgb(255, 241, 139)
                                            })
                                    }
                                    let parent_opacity=ui.opacity();
                                    if let Some(opacity)=st.opacity {if b.style.opacity.is_none(){ui.multiply_opacity(opacity);}}
                                    let r = if let Some(url) = &st.link {
                                        let previous_wrap=ui.style().wrap_mode;
                                        ui.style_mut().wrap_mode=Some(run_wrap_mode(st.white_space));
                                        let r=ui.add(egui::Link::new(txt)).on_hover_text(url.as_ref());
                                        ui.style_mut().wrap_mode=previous_wrap;
                                        if r.clicked() {
                                            self.clicked = Some(url.to_string())
                                        }
                                        r
                                    } else {
                                        ui.add(egui::Label::new(txt).wrap_mode(run_wrap_mode(st.white_space)))
                                    };
                                    ui.set_opacity(parent_opacity);
                                    if focused && self.seek {
                                        r.scroll_to_me(Some(egui::Align::Center));
                                        self.seek = false
                                    }
                                }

                            },
                        );
                    }
                }
            });
            if out_of_flow {
                let containing = if position == Position::Fixed {
                    ui.ctx().viewport_rect()
                } else {
                    containing_block
                };
                let rect = positioned_rect(containing, &b.style);
                let mut overlay = ui.new_child(
                    egui::UiBuilder::new()
                        .id_salt(i)
                        .max_rect(rect)
                        .layout(egui::Layout::top_down(egui::Align::Min)),
                );
                draw(&mut overlay);
            } else {
                draw(ui);
            }
            ui.set_clip_rect(old_clip);
            ui.set_opacity(old_opacity);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn object_fit_crops_thumbnails_and_preserves_aspect_ratio(){
        let frame=egui::Rect::from_min_size(egui::Pos2::ZERO,egui::vec2(100.,100.));
        let (visible,uv)=fitted_image(frame,egui::vec2(200.,100.),ObjectFit::Cover,[0.5,0.5]);
        assert_eq!(visible,frame);assert_eq!(uv.min,egui::pos2(0.25,0.));assert_eq!(uv.max,egui::pos2(0.75,1.));
        let (visible,uv)=fitted_image(frame,egui::vec2(200.,100.),ObjectFit::Contain,[0.5,0.5]);
        assert_eq!(visible.min,egui::pos2(0.,25.));assert_eq!(visible.max,egui::pos2(100.,75.));assert_eq!(uv,egui::Rect::from_min_max(egui::Pos2::ZERO,egui::pos2(1.,1.)));
        let style=Style{width:Some(320.),aspect_ratio:Some(16./9.),..Default::default()};
        assert_eq!(replaced_size(&style,egui::vec2(640.,480.),640.),egui::vec2(320.,180.));
    }
    use crate::css::Length;

    fn item(basis:f32,grow:f32,shrink:f32)->Block{
        let mut block=Block::default();
        block.style.flex_basis=Some(Length{px:basis,fraction:0.});
        block.style.flex_grow=grow;
        block.style.flex_shrink=shrink;
        block
    }

    #[test]
    fn flex_items_grow_shrink_and_wrap(){
        let items=[item(100.,1.,1.),item(100.,1.,1.)];
        let grown=flex_rows(&items,300.,10.,false,|_|160.);
        assert_eq!(grown.len(),1);
        assert_eq!(grown[0].1,[145.,145.]);
        let shrunk=flex_rows(&items,150.,0.,false,|_|160.);
        assert_eq!(shrunk[0].1,[75.,75.]);
        let wrapped=flex_rows(&items,150.,0.,true,|_|160.);
        assert_eq!(wrapped.len(),2);
        assert_eq!(wrapped.iter().map(|(indices,_)|indices.len()).collect::<Vec<_>>(),[1,1]);
    }

    #[test]
    fn flex_row_align_items_positions_children_on_cross_axis(){
        fn render(align_items:&str)->(f32,f32){
            let mut page=crate::render::layout::build_page("https://example.org/",&format!(r#"
                <div style="display:flex;align-items:{align_items};width:300px;height:120px">
                    <span style="font-size:10px">small</span><span style="font-size:30px">large</span>
                </div>"#));
            let ctx=egui::Context::default();
            let textures=HashMap::new();
            let mut view=View{
                textures:&textures,query:"",target:None,event:None,interactive:true,clicked:None,media:None,
                matches:0,selected:0,seek:false,
            };
            let mut output=ctx.run_ui(egui::RawInput{
                screen_rect:Some(egui::Rect::from_min_size(egui::Pos2::ZERO,egui::vec2(600.,300.))),
                ..Default::default()
            },|ui|view.show(ui,&mut page));
            let text_y=|text:&str|output.shapes.iter().find_map(|shape|match &shape.shape{
                egui::Shape::Text(glyph) if glyph.galley.job.text==text=>Some(glyph.pos.y),
                _=>None,
            }).expect("flex child text");
            let positions=(text_y("small"),text_y("large"));
            output.textures_delta.clear();
            positions
        }

        let start=render("flex-start");
        let center=render("center");
        let end=render("flex-end");
        assert!((start.0-start.1).abs()<1.,"flex-start should align item tops: {start:?}");
        assert!(center.0>start.0+2.,"center should move the shorter item down: {center:?}");
        assert!(end.0>center.0+2.,"flex-end should move the shorter item below center: {end:?}");
    }

    #[test]
    fn named_grid_areas_place_sidebar_and_article(){
        let style=Style{grid_areas:vec![vec!["header".into(),"header".into()],vec!["side".into(),"article".into()]],..Default::default()};
        let kids=["article","header","side"].map(|area|Block{style:Style{grid_area:Some(area.into()),..Default::default()},..Default::default()});
        assert_eq!(grid_rows(&style,&kids,2),vec![vec![(1,0,2)],vec![(2,0,1),(0,1,1)]]);
    }
    #[test]
    fn grid_auto_fit_respects_minimums(){
        use crate::css::Length;
        let min=Length{px:120.,fraction:0.};
        let style=Style{grid_columns:vec![GridTrack::AutoRepeat(min,1.,true)],gap:10.,..Default::default()};
        assert_eq!(grid_widths(&style,400.,2),[195.,195.]);
        let style=Style{grid_columns:vec![GridTrack::MinFraction(min,1.),GridTrack::Fraction(1.)],..Default::default()};
        assert_eq!(grid_widths(&style,200.,2),[120.,80.]);
    }
    #[test]
    fn grid_fraction_tracks_fill_remaining_space(){
        let style=Style{grid_columns:vec![GridTrack::Fraction(1.),GridTrack::Fraction(2.)],gap:10.,..Default::default()};
        assert_eq!(grid_widths(&style,310.,2),[100.,200.]);
    }

    #[test]
    fn white_space_selects_wrapping_or_unbounded_text_layout(){
        assert_eq!(run_wrap_mode(crate::css::WhiteSpace::Normal),egui::TextWrapMode::Wrap);
        assert_eq!(run_wrap_mode(crate::css::WhiteSpace::PreWrap),egui::TextWrapMode::Wrap);
        assert_eq!(run_wrap_mode(crate::css::WhiteSpace::Nowrap),egui::TextWrapMode::Extend);
        assert_eq!(run_wrap_mode(crate::css::WhiteSpace::Pre),egui::TextWrapMode::Extend);
        let runs=[
            Run{text:"plain".into(),style:Style{white_space:crate::css::WhiteSpace::Nowrap,..Default::default()}},
            Run{text:"preserved".into(),style:Style{white_space:crate::css::WhiteSpace::Pre,..Default::default()}},
        ];
        assert!(!wraps_runs(&runs));
        assert!(wraps_runs(&[Run{text:"wrapped".into(),style:Style::default()}]));
    }

    #[test]
    fn positioned_rect_resolves_offsets_and_explicit_size() {
        let style = Style {
            position: Position::Absolute,
            inset: [
                Some(Length { px: 20., fraction: 0. }),
                Some(Length { px: 0., fraction: 0. }),
                None,
                Some(Length { px: 30., fraction: 0. }),
            ],
            box_model: crate::css::BoxModel {
                width: Some(Length { px: 120., fraction: 0. }),
                height: Some(Length { px: 80., fraction: 0. }),
                ..Default::default()
            },
            ..Default::default()
        };
        let containing = egui::Rect::from_min_size(egui::pos2(100., 200.), egui::vec2(600., 400.));
        let rect = positioned_rect(containing, &style);
        assert_eq!(rect.min, egui::pos2(130., 220.));
        assert_eq!(rect.size(), egui::vec2(120., 80.));
    }

    #[test]
    fn positioned_rect_uses_right_and_bottom_when_leading_insets_are_auto() {
        let style = Style {
            inset: [
                None,
                Some(Length { px: 15., fraction: 0. }),
                Some(Length { px: 25., fraction: 0. }),
                None,
            ],
            box_model: crate::css::BoxModel {
                width: Some(Length { px: 100., fraction: 0. }),
                height: Some(Length { px: 40., fraction: 0. }),
                ..Default::default()
            },
            ..Default::default()
        };
        let containing = egui::Rect::from_min_size(egui::pos2(10., 20.), egui::vec2(500., 300.));
        let rect = positioned_rect(containing, &style);
        assert_eq!(rect.min, egui::pos2(395., 255.));
        assert_eq!(rect.size(), egui::vec2(100., 40.));
    }

    #[test]
    fn centered_form_honors_width_and_auto_margins() {
        let ctx=egui::Context::default();
        let mut page=Page::default();
        page.blocks.push(Block{
            kind:Kind::Form{
                action:"https://example.test/".into(),
                fields:vec![Field{
                    key:"q".into(),hint:"Search".into(),value:String::new(),hidden:false,
                    required:false,control:FieldControl::Text,checked:false,edited:false,width:100.,style:Style::default(),
                }],
                buttons:Vec::new(),rows:Vec::new(),can_submit:true,
            },
            style:Style{
                box_model:crate::css::BoxModel{
                    width:Some(Length{px:200.,fraction:0.}),
                    auto_margin:[false,true,false,true],
                    ..Default::default()
                },
                ..Default::default()
            },
            ..Default::default()
        });
        let textures=HashMap::new();
        let mut view=View{
            textures:&textures,query:"",target:None,event:None,interactive:true,clicked:None,media:None,
            matches:0,selected:0,seek:false,
        };
        let mut output=ctx.run_ui(
            egui::RawInput{
                screen_rect:Some(egui::Rect::from_min_size(egui::Pos2::ZERO,egui::vec2(600.,400.))),
                ..Default::default()
            },
            |ui|view.show(ui,&mut page),
        );
        let input=output.shapes.iter().find_map(|shape|match &shape.shape{
            egui::epaint::Shape::Rect(rect) if (rect.rect.width()-100.).abs()<1.=>Some(rect.rect),
            _=>None,
        }).expect("text input frame");
        output.textures_delta.clear();
        assert!((input.left()-200.).abs()<10.);
    }

    #[test]
    fn fragment_target_inside_group_scrolls_into_view() {
        let body = (0..24)
            .map(|index| format!("<p>Before target {index}</p>"))
            .collect::<String>();
        let html = format!(
            "<main style='width:500px;padding:8px'>{body}<h1 id='article-target'>Article</h1></main>"
        );
        let mut page = crate::render::layout::build_page("https://example.test/", &html);
        let ctx = egui::Context::default();
        let textures = HashMap::new();
        let mut view = View {
            textures: &textures,
            query: "",
            target: Some("article-target".into()),
            event: None,
            interactive: true,
            clicked: None,
            media: None,
            matches: 0,
            selected: 0,
            seek: false,
        };
        fn contains_anchor(blocks: &[Block], target: &str) -> bool {
            blocks.iter().any(|block| {
                block.anchor.as_deref() == Some(target)
                    || matches!(&block.kind, Kind::Group(children) if contains_anchor(children, target))
            })
        }
        assert!(contains_anchor(&page.blocks, "article-target"));
        let mut offset = 0.;
        for _ in 0..2 {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(600., 200.),
                    )),
                    ..Default::default()
                },
                |ui| {
                    let area = egui::ScrollArea::vertical()
                        .id_salt("fragment-target")
                        .auto_shrink([false, false])
                        .show(ui, |ui| view.show(ui, &mut page));
                    offset = area.state.clamped_offset().y;
                },
            );
            output.textures_delta.clear();
        }
        assert!(offset > 0., "the nested fragment target should scroll into view");
    }
}
